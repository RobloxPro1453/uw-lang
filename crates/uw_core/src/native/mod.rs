//! Native as text you can read and change: the bodies `uw new <mod>` writes and `uw build` compiles.
//!
//! One statement is one Native operation, so a body nobody touched compiles back to the very same
//! operations; [`write`] proves that for every block before it hands the text out. [`read`] accepts more
//! than the writer makes: nested sums, `a.b.c`, a call inside a call. Those take temporaries, like any
//! compiler's.
//!
//! The words come from the kit ([`words`]); the reader is the only judge of what a line means. The writer
//! only proposes spellings, nicest first, and keeps the first one the reader turns back into the operation.

use std::collections::{HashMap, HashSet};

use uw_atlas::Atlas;

pub mod answers;
pub mod flow;
pub mod read;
pub mod shape;
pub mod syntax;
pub mod tidy;
pub mod traps;
pub mod words;
pub mod write;

pub use write::says;

use words::Words;

/// One operand as the kit holds it: a number, or a text (`":local"`, `"$global"`, `"trp_player"`, `"@Hello"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Arg {
    Int(i64),
    Str(String),
}

/// One operation: its code with the `neg` / `this_or_next` bits, and its operands.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Op {
    pub code: u64,
    pub args: Vec<Arg>,
}

/// What is wrong, and on which line of the block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    pub line: u32,
    pub message: String,
    /// The line could be read, and what it gives the game is wrong: reading it in another way would only hide that.
    pub judged: bool,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

/// The kit writes `regN` as this number plus N (`header_common.py`: `opmask_register`).
const REG0: i64 = 1 << 56;
const REGISTERS: i64 = 128;

struct Codes {
    neg: u64,
    next: u64,
    try_begin: u64,
    try_end: u64,
    else_try: u64,
    call_script: u64,
    assign: u64,
    script_param: u64,
    short_params: [u64; 2],
    eq: u64,
    ge: u64,
    gt: u64,
    between: u64,
}

pub struct Native<'a> {
    atlas: &'a Atlas,
    words: Words,
    codes: Codes,
    /// script -> its parameter names, from its own header
    scripts: HashMap<String, Vec<String>>,
    /// `towns` where the kit has both `towns_begin` and `towns_end`
    ranges: HashSet<String>,
    bounds: HashMap<String, Arg>,
    /// what the project itself adds: `trp_my_guard`, and its `const`s
    own: HashSet<String>,
    own_constants: HashMap<String, Arg>,
    /// those of them with a fraction, kept in thousandths
    real_constants: HashSet<String>,
    /// `const ports = [party.town_1, party.town_2]`, as written
    const_lists: HashMap<String, String>,
    /// what only ever is yes or no: globals by name, slots as `quest.12`
    flags: HashSet<String>,
    /// scripts that may stop before their end (`script_cf_…` and those like them)
    can_stop: HashSet<String>,
    /// the texts of the game no other one is equal to: `str_you_win` -> `You win.`
    texts: HashMap<String, String>,
    /// scripts that are called like one that answers with a text, and answer with a number too
    numbers: HashSet<String>,
    /// what the game's own texts have between braces, registers aside. With it the reader is strict: what else
    /// stands there must have a value, and a call must give what the procedure asks for
    marks: Option<HashSet<String>>,
    /// procedure -> what its parameters were told to be
    script_kinds: HashMap<String, Vec<Option<String>>>,
    /// function -> the thing of the game it was told to answer with
    returns: HashMap<String, String>,
    /// procedure -> those of its values that may be left out or come back
    given: HashMap<String, Vec<read::Given>>,
    /// functions of the mod: they answer
    answering: HashSet<String>,
    /// script -> with how many values the game itself calls it
    calls: HashMap<String, HashSet<usize>>,
    /// what the modder gives the things of the game, and the mod's own lists
    fields: Vec<read::Field>,
    /// the records of the modder's own, with what each holds
    pub records: Vec<crate::pascal::types::Record>,
    /// operation -> which of its operands take a position register, and which a text, a bit each ([`tidy`])
    takes: std::sync::OnceLock<HashMap<u64, (u32, u32)>>,
    /// what the game's own code calls its variables, as they are written here
    game_calls: std::sync::OnceLock<HashSet<String>>,
}

/// What a project adds to the game's own names, kept aside: an editor lays an unsaved file over it and takes it off.
#[derive(Clone)]
pub struct Added {
    scripts: HashMap<String, Vec<String>>,
    own: HashSet<String>,
    own_constants: HashMap<String, Arg>,
    /// those of them with a fraction, kept in thousandths
    real_constants: HashSet<String>,
    const_lists: HashMap<String, String>,
    script_kinds: HashMap<String, Vec<Option<String>>>,
    returns: HashMap<String, String>,
    fields: Vec<read::Field>,
    given: HashMap<String, Vec<read::Given>>,
    answering: HashSet<String>,
}

/// A script called `…_to_s50` answers with the text it leaves in `s50`: the name without that, and the register.
/// One that may stop before its end is a question first.
pub fn text_answer(script: &str) -> Option<(&str, i64)> {
    let (name, number) = script.strip_prefix("script_").unwrap_or(script).rsplit_once("_to_s")?;
    let number = number.parse().ok().filter(|n| (0..REGISTERS).contains(n))?;
    (!name.starts_with("cf_") && !name.is_empty()).then_some((name, number))
}

/// Does the code of a script put something into `reg0`?
fn gives_number(atlas: &Atlas, value: &serde_json::Value) -> bool {
    match value {
        serde_json::Value::Array(items) => {
            let gives = matches!(items.as_slice(), [code, place, ..] if place.as_i64() == Some(REG0) && atlas.ops.iter().any(|op| op.lhs && Some(op.code) == code.as_u64()));
            gives || items.iter().any(|item| gives_number(atlas, item))
        }
        serde_json::Value::Object(map) => map.values().any(|item| gives_number(atlas, item)),
        _ => false,
    }
}

impl<'a> Native<'a> {
    /// The register a script leaves the text in that it answers with, when that is all it answers.
    fn text_of(&self, script: &str) -> Option<i64> {
        let name = script.strip_prefix("script_").unwrap_or(script).to_lowercase();
        text_answer(&name).filter(|_| !self.numbers.contains(&name)).map(|(_, number)| number)
    }

    pub fn words(&self) -> &words::Words {
        &self.words
    }

    pub fn atlas(&self) -> &'a Atlas {
        self.atlas
    }

    /// `None` when the atlas has not the operations every block is built from (a hand-made test atlas).
    pub fn new(atlas: &'a Atlas) -> Option<Native<'a>> {
        let code = |name: &str| atlas.op(name).map(|op| op.code);
        let codes = Codes {
            neg: code("neg")?,
            next: code("this_or_next")?,
            try_begin: code("try_begin")?,
            try_end: code("try_end")?,
            else_try: code("else_try")?,
            call_script: code("call_script")?,
            assign: code("assign")?,
            script_param: code("store_script_param")?,
            short_params: [code("store_script_param_1")?, code("store_script_param_2")?],
            eq: code("eq")?,
            ge: code("ge")?,
            gt: code("gt")?,
            between: code("is_between")?,
        };
        let bounds: HashMap<String, Arg> = atlas
            .ranges
            .iter()
            .filter_map(|range| {
                let value = match &range.value {
                    serde_json::Value::String(text) => Arg::Str(text.clone()),
                    number => Arg::Int(number.as_i64()?),
                };
                Some((range.name.clone(), value))
            })
            .collect();
        let ranges = bounds
            .keys()
            .filter_map(|name| name.strip_suffix("_begin"))
            .filter(|stem| bounds.contains_key(&format!("{stem}_end")))
            .map(str::to_owned)
            .collect();
        let mut native = Native { atlas, const_lists: HashMap::new(), words: Words::new(atlas), codes, scripts: HashMap::new(), ranges, bounds, own: HashSet::new(), own_constants: HashMap::new(), real_constants: HashSet::new(), flags: HashSet::new(), can_stop: HashSet::new(), texts: HashMap::new(), numbers: HashSet::new(), marks: None, script_kinds: HashMap::new(), returns: HashMap::new(), given: HashMap::new(), answering: HashSet::new(), calls: HashMap::new(), fields: Vec::new(), records: Vec::new(), takes: Default::default(), game_calls: Default::default() };
        native.texts = own_texts(atlas);
        for entry in atlas.tables.get("scripts").map(|table| table.entries.as_slice()).unwrap_or(&[]) {
            if let Some(name) = &entry.name {
                native.scripts.entry(name.to_lowercase()).or_default();
                if text_answer(name).is_some() && gives_number(atlas, &entry.value) {
                    native.numbers.insert(name.to_lowercase());
                }
            }
        }
        Some(native)
    }

    /// The words of a text of the game, when they are its alone.
    fn only_text(&self, name: &str) -> Option<&str> {
        self.texts.get(name).map(String::as_str)
    }

    /// Tells what a script's parameters are called, so a call can write (and check) their names.
    pub fn set_script(&mut self, name: &str, params: Vec<String>) {
        // a line that calls it says them as they were written
        let params = params.into_iter().map(|param| crate::pascal::names::as_said(&param).into()).collect();
        self.scripts.insert(name.to_lowercase(), params);
    }

    /// Tells what a script's parameters are, by name: `who = troop`; `result = troop` is its answer.
    pub fn set_script_kinds(&mut self, name: &str, told: &[(String, String)]) {
        match told.iter().find(|(name, _)| name == "result") {
            Some((_, kind)) => drop(self.returns.insert(name.to_lowercase(), words::type_meant(kind).to_owned())),
            None => drop(self.returns.remove(&name.to_lowercase())),
        }
        let Some(params) = self.script_params(name) else { return };
        let kinds = params.iter().map(|param| told.iter().find(|(name, _)| crate::pascal::names::as_said(name) == *param).map(|(_, kind)| kind.clone())).collect();
        self.script_kinds.insert(name.to_lowercase(), kinds);
    }

    /// Is a modder told what the game's own code gets away with?
    pub fn is_strict(&self) -> bool {
        self.marks.is_some()
    }

    /// From here on a modder's text is read: what would silently go wrong in it is an error. `blocks`: the game's own.
    pub fn be_strict<'o>(&mut self, blocks: impl Iterator<Item = &'o [Op]>) {
        fn walk(value: &serde_json::Value, out: &mut HashSet<String>) {
            match value {
                serde_json::Value::String(text) => out.extend(text.split('{').skip(1).filter_map(|part| Some(part[..part.find(['}', '?'])?].to_owned()))),
                serde_json::Value::Array(items) => items.iter().for_each(|item| walk(item, out)),
                serde_json::Value::Object(map) => map.values().for_each(|item| walk(item, out)),
                _ => {}
            }
        }
        let mut marks = HashSet::new();
        self.atlas.tables.values().flat_map(|table| &table.entries).for_each(|entry| walk(&entry.value, &mut marks));
        self.marks = Some(marks);
        for op in blocks.flatten().filter(|op| op.code == self.codes.call_script) {
            if let Some(Arg::Str(script)) = op.args.first() {
                let name = script.strip_prefix("script_").unwrap_or(script).to_lowercase();
                self.calls.entry(name).or_default().insert(op.args.len() - 1);
            }
        }
    }

    /// What the project has added up to now.
    pub fn added(&self) -> Added {
        Added {
            scripts: self.scripts.clone(),
            own: self.own.clone(),
            own_constants: self.own_constants.clone(),
            real_constants: self.real_constants.clone(),
            const_lists: self.const_lists.clone(),
            script_kinds: self.script_kinds.clone(),
            returns: self.returns.clone(),
            fields: self.fields.clone(),
            given: self.given.clone(),
            answering: self.answering.clone(),
        }
    }

    /// Back to what was added then.
    pub fn set_added(&mut self, then: Added) {
        let Added { scripts, own, own_constants, real_constants, const_lists, script_kinds, returns, fields, given, answering } = then;
        (self.given, self.answering) = (given, answering);
        self.real_constants = real_constants;
        (self.scripts, self.own, self.own_constants, self.const_lists) = (scripts, own, own_constants, const_lists);
        (self.script_kinds, self.returns, self.fields) = (script_kinds, returns, fields);
    }

    /// Finds the globals and slots the game only ever gives 0 or 1, from all its code.
    pub fn set_flags<'o>(&mut self, blocks: impl Iterator<Item = &'o [Op]>) {
        let (mut yes, mut other) = (HashSet::new(), HashSet::new());
        for op in blocks.flatten() {
            let Some(info) = self.op_of(op.code) else { continue };
            let (name, value) = match op.args.as_slice() {
                [Arg::Str(global), rest @ ..] if global.starts_with('$') && (info.lhs || info.name.starts_with("val_")) => {
                    (global[1..].to_owned(), (op.code == self.codes.assign).then(|| rest.first()).flatten())
                }
                [_, Arg::Int(slot), value] => match info.name.strip_suffix("_set_slot") {
                    Some(space) => (format!("{space}.{slot}"), Some(value)),
                    None => continue,
                },
                _ => continue,
            };
            match value {
                Some(Arg::Int(1)) => drop(yes.insert(name)),
                Some(Arg::Int(0)) => {}
                _ => drop(other.insert(name)),
            }
        }
        self.flags = yes.into_iter().filter(|name| !other.contains(name)).collect();
    }

    /// Finds the scripts a condition of their own can end early, from `(script, its operations)`.
    pub fn set_stops(&mut self, scripts: &[(String, Vec<Op>)]) {
        loop {
            let before = self.can_stop.len();
            for (name, ops) in scripts {
                let mut depth = 0i32;
                let stops = ops.iter().any(|op| {
                    let Some(info) = self.op_of(op.code) else { return true };
                    if op.code == self.codes.try_begin || info.name.starts_with("try_for_") {
                        depth += 1;
                    } else if op.code == self.codes.try_end {
                        depth -= 1;
                    } else if depth == 0 {
                        let calls = matches!(op.args.first(), Some(Arg::Str(script)) if op.code == self.codes.call_script && !self.can_stop.contains(script));
                        return info.can_fail && !calls;
                    }
                    false
                });
                if stops {
                    self.can_stop.insert(format!("script_{name}"));
                }
            }
            if self.can_stop.len() == before {
                return;
            }
        }
    }

    /// A record the project adds to the game, by its kit name (`trp_my_guard`).
    pub fn add_record(&mut self, reference: &str) {
        self.own.insert(reference.to_owned());
    }

    /// Does the project add this record?
    pub fn is_own(&self, reference: &str) -> bool {
        self.own.contains(reference)
    }

    /// `const guard_wage = 12`: a name of the project's own. Refused when it already means something.
    pub fn add_constant(&mut self, name: &str, value: &str) -> Result<(), String> {
        if self.is_taken(name) || self.own_constants.contains_key(name) || self.const_lists.contains_key(name) {
            return Err(format!("`{name}` already means something in the game; pick another name"));
        }
        if let Some(items) = value.trim().strip_prefix('[').and_then(|value| value.strip_suffix(']')) {
            for item in items.split(',').map(str::trim).filter(|item| !item.is_empty()) {
                read::constant_value(self, item)?;
            }
            self.const_lists.insert(name.to_owned(), format!("[{}]", items.trim()));
            return Ok(());
        }
        self.real_constants.remove(name);
        let value = match read::real_value(value, self.atlas.speaks()) {
            Some(parts) => {
                self.real_constants.insert(name.to_owned());
                Arg::Int(parts)
            }
            None => {
                // what stands in a text is no name
                let words = || value.split('"').step_by(2).flat_map(|said| said.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')));
                if self.real_constants.contains(value.trim()) {
                    // `const Copy = Rate;`
                    self.real_constants.insert(name.to_owned());
                } else if let Some(real) = words().find(|word| self.real_constants.contains(*word)) {
                    return Err(format!("`{}` has a fraction, and a constant is not worked out with one: write the number itself, or a variable, `var {}: real;`", crate::pascal::camel(real, true), crate::pascal::camel(name, false)));
                }
                match read::constant_value(self, value) {
                    Ok(value) => value,
                    Err(error) => {
                        self.real_constants.remove(name);
                        return Err(error);
                    }
                }
            }
        };
        self.own_constants.insert(name.to_owned(), value);
        Ok(())
    }

    fn is_real_constant(&self, name: &str) -> bool {
        self.real_constants.contains(name)
    }

    /// Does anything the project tells hold a number with a fraction?
    fn has_reals(&self) -> bool {
        let told = |kind: &Option<String>| kind.as_deref() == Some("real");
        !self.real_constants.is_empty() || self.fields.iter().any(|field| field.is == read::Is::Real) || self.returns.values().any(|kind| kind == "real") || self.script_kinds.values().flatten().any(told)
    }

    /// The same for one the project had before, with another value; it keeps the old one when the new one is refused.
    pub fn change_constant(&mut self, name: &str, value: &str) -> Result<(), String> {
        let (one, list) = (self.own_constants.remove(name), self.const_lists.remove(name));
        let real = self.real_constants.contains(name);
        self.add_constant(name, value).inspect_err(|_| {
            if real {
                self.real_constants.insert(name.to_owned());
            }
            self.own_constants.extend(one.map(|value| (name.to_owned(), value)));
            self.const_lists.extend(list.map(|items| (name.to_owned(), items)));
        })
    }

    pub fn script_params(&self, name: &str) -> Option<&[String]> {
        // the game's own lines, once a mod has put others in their place, are given the same
        self.scripts.get(&name.to_lowercase()).or_else(|| self.scripts.get(&read::woven::once_called(&name.to_lowercase())?)).map(Vec::as_slice)
    }

    fn is_flag(&self, code: u64, flag: u64) -> bool {
        code & flag != 0
    }

    /// The operation behind a code, its flags aside.
    fn op_of(&self, code: u64) -> Option<&'a uw_atlas::Op> {
        self.atlas.op_for_code(code & !(self.codes.neg | self.codes.next))
    }

    /// A name the kit gives a value: a constant, a range bound, a register, a table number (`itm_bread`).
    fn constant(&self, name: &str) -> Option<Arg> {
        if let Some((kind, n)) = register(name) {
            return Some(Arg::Int(if kind == Register::Reg { REG0 + n } else { n }));
        }
        if let Some(own) = self.own_constants.get(name) {
            return Some(own.clone());
        }
        if let Some(bound) = self.bounds.get(name) {
            return Some(bound.clone());
        }
        // no troop, no party: what the game itself answers with then
        if name == "none" {
            return Some(Arg::Int(-1));
        }
        if let Some(value) = self.atlas.constant(name).and_then(|c| c.value.as_i64()) {
            return Some(Arg::Int(value));
        }
        // `key.leftMouse` is `key.leftMouseButton`
        if name.starts_with("key") && name.ends_with("_mouse") {
            return self.constant(&format!("{name}_button"));
        }
        let (_, entry) = self.atlas.entry_by_id(name)?;
        (entry.id.as_deref() == Some(name) && !name.contains(':')).then(|| Arg::Int(entry.index as i64))
    }

    /// A name a block cannot give one of its own variables, because it already means something in the game.
    /// A project's `const` is not such a name: a block that sets its own `wage` means that one, as in Python.
    fn is_taken(&self, name: &str) -> bool {
        self.is_the_games(name) || self.fields.iter().any(|field| field.of.is_none() && field.name == name)
    }

    /// What a name means in the game's own code, wherever it stands.
    pub fn means(&self, name: &str) -> Option<crate::pascal::names::Means> {
        use crate::pascal::names::Means;
        match () {
            () if register(name).is_some() => Some(Means::Register),
            () if self.atlas.global(name).is_some() => Some(Means::Variable),
            () => self.is_the_games(name).then_some(Means::Other),
        }
    }

    /// Does the game have such a thing (`menu`, `camp`)?
    pub fn has_thing(&self, kind: &str, name: &str) -> bool {
        self.reference_of(kind, name).is_some()
    }

    /// The same without the variables of the mod.
    fn is_the_games(&self, name: &str) -> bool {
        syntax::KEYWORDS.contains(&name)
            || self.words.is_head(name)
            || self.atlas.global(name).is_some()
            || self.atlas.speaks() && uw_atlas::speech::is_list(name)
            || self.ranges.contains(name)
            || !self.own_constants.contains_key(name) && self.constant(name).is_some()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Register {
    Reg,
    Text,
    Position,
}

/// `reg0` as the modder writes it in Pascal. `result` is the same register and becomes `reg0`; only that one is an answer.
pub const BARE_REG0: &str = "reg00";

/// `reg5`, `s12`, `pos1`.
fn register(name: &str) -> Option<(Register, i64)> {
    if name == BARE_REG0 {
        return Some((Register::Reg, 0));
    }
    let digits = name.find(|c: char| c.is_ascii_digit())?;
    let kind = match &name[..digits] {
        "reg" => Register::Reg,
        "s" => Register::Text,
        "pos" => Register::Position,
        _ => return None,
    };
    let number = &name[digits..];
    if number.len() > 1 && number.starts_with('0') {
        return None;
    }
    number.parse::<i64>().ok().filter(|n| (0..REGISTERS).contains(n)).map(|n| (kind, n))
}

/// Gives the atlas UW's names for the kit's variables and numbers, none of which Native's own code means
/// something else by.
pub fn speak(atlas: &mut Atlas, blocks: &[Vec<Op>]) {
    let locals: HashSet<&str> = blocks
        .iter()
        .flatten()
        .flat_map(|op| &op.args)
        .filter_map(|arg| match arg {
            Arg::Str(text) => text.strip_prefix(':'),
            Arg::Int(_) => None,
        })
        .flat_map(|name| [name.strip_suffix("_no"), name.strip_suffix("_id"), Some(name)])
        .flatten()
        .collect();
    let Some(native) = Native::new(atlas) else { return };
    let shorts = atlas.globals.iter().filter_map(|name| name.strip_prefix("g_")).flat_map(|name| [name.to_owned(), format!("the_{name}")]);
    let taken: HashSet<String> = shorts.filter(|name| locals.contains(name.as_str()) || native.is_taken(name)).collect();
    atlas.speak(&|name| taken.contains(name));
}

/// Are the two blocks the same but for the names of their locals? The kit numbers locals in the order it
/// meets them, so their names never reach the game.
pub fn first_difference(want: &[Op], got: &[Op]) -> Option<String> {
    let mut there: HashMap<&str, &str> = HashMap::new();
    let mut back: HashMap<&str, &str> = HashMap::new();
    for (i, (a, b)) in want.iter().zip(got).enumerate() {
        let same = a.code == b.code
            && a.args.len() == b.args.len()
            && a.args.iter().zip(&b.args).all(|(x, y)| match (x, y) {
                (Arg::Str(x), Arg::Str(y)) if x.starts_with(':') && y.starts_with(':') => {
                    *there.entry(x).or_insert(y) == y && *back.entry(y).or_insert(x) == x
                }
                _ => x == y,
            });
        if !same {
            return Some(format!("operation {}: {a:?} became {b:?}", i + 1));
        }
    }
    (want.len() != got.len()).then(|| format!("{} operations became {}", want.len(), got.len()))
}

fn own_texts(atlas: &Atlas) -> HashMap<String, String> {
    let mut by_words: HashMap<&str, Vec<&str>> = HashMap::new();
    for entry in atlas.tables.get("strings").map(|table| table.entries.as_slice()).unwrap_or(&[]) {
        if let (Some(id), Some(words)) = (&entry.id, entry.value.get(1).and_then(serde_json::Value::as_str)) {
            by_words.entry(words.trim_start_matches("{!}")).or_default().push(id);
            if words.trim_start_matches("{!}").trim().is_empty() || words.contains('\n') {
                by_words.entry(words.trim_start_matches("{!}")).or_default().push("");
            }
        }
    }
    let ids: Vec<&str> = by_words.values().filter(|ids| ids.len() == 1).map(|ids| ids[0]).collect();
    ids.into_iter().filter_map(|id| Some((id.to_owned(), atlas.resolve_ref(id)?.1.value.get(1)?.as_str()?.to_owned()))).collect()
}
