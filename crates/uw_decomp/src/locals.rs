//! Names for the locals of a compiled module. The game's files number them; here each gets the name of what it
//! holds, from what the engine's operations say they give and take: `:center_no`, `:num_companion_stacks`,
//! `:troop_2`. It goes over the scripts more than once: a parameter that is only handed on is named after the script
//! it goes to.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde_json::Value as Json;
use uw_atlas::Atlas;
use uw_core::native::words::kind_of_name;

use crate::meaning::Code;
use crate::{Block, RawArg};

/// Says how many, not what; such a name is only taken when nothing better is known.
const PLAIN: &[&str] = &["value", "sum", "difference", "product", "share", "rest", "result", "number", "random", "param", "total", "count", "flag", "i"];

/// What the kit's own words for an operand do not tell about it.
const SAYS_NOTHING: &[&str] = &["value", "destination", "number", "lower_bound", "upper_bound", "string", "string_no", "position", "options", "absolute", "destination_fixed_point", "value_fixed_point", "fixed_value", "val", "amount"];

/// `<troop_id>`: the name of operand `n` (from 0) in the kit's words.
fn operand_name(signature: &str, n: usize) -> Option<String> {
    let said = signature.split('<').skip(1).filter_map(|part| part.split_once('>')).nth(n)?.0.trim();
    let said = if said == "destination party_id" { "party_id" } else { said };
    let plain = said.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_') && said.len() > 1;
    if !plain || SAYS_NOTHING.contains(&said) || said.contains("position") || said.contains("register") {
        return None;
    }
    Some(match short(said) {
        "item_kind" | "itm" => "item".to_owned(),
        "scene_prop" if n > 0 || said.ends_with("_id") => "instance".to_owned(),
        "scene_prop_instance" | "prop_instance" | "new_scene_prop" => "instance".to_owned(),
        name => name.trim_end_matches("_fixed_point").to_owned(),
    })
}

fn short(name: &str) -> &str {
    name.strip_suffix("_no").or_else(|| name.strip_suffix("_id")).unwrap_or(name)
}

/// `active_npcs` -> `active_npc`, `kingdom_ladies` -> `kingdom_lady`
fn one_of(many: &str) -> String {
    match many.strip_suffix("ies") {
        Some(stem) => format!("{stem}y"),
        None => many.strip_suffix('s').unwrap_or(many).to_owned(),
    }
}

/// What a kind of record is called: `trp_player` -> `troop`.
fn kind_of(atlas: &Atlas, reference: &str) -> Option<String> {
    let table = atlas.table_for_tag(reference.split_once('_')?.0)?;
    Some(one_of(table))
}

struct Namer<'a> {
    atlas: &'a Atlas,
    /// script -> what its parameters are called
    params: &'a HashMap<String, Vec<String>>,
    code: &'a Code<'a>,
    /// the kit's words for the constants in the block
    said: &'a dyn Fn(usize, usize) -> Option<&'a str>,
}

impl<'a> Namer<'a> {
    fn plain(name: &str) -> bool {
        PLAIN.contains(&name)
    }

    /// What a value is called by itself.
    fn value(&self, arg: &RawArg, named: &HashMap<&'a str, String>) -> Option<String> {
        match arg {
            RawArg::Str(text) => match text.split_at_checked(1)? {
                (":", local) => named.get(local).cloned(),
                ("$", global) => {
                    let name = short(global.trim_start_matches("g_"));
                    (name.len() > 1).then(|| name.to_owned())
                }
                ("@", _) => None,
                _ => kind_of(self.atlas, text),
            },
            RawArg::Int(_) => None,
        }
    }

    /// The slot operation `i` is about: `slot_troop_leaded_party` -> `leaded_party`.
    fn slot(&self, i: usize) -> Option<String> {
        let (space, at) = self.code.slot(i)?;
        let slot = (self.said)(i, at)?.strip_prefix("slot_")?;
        let own = slot.strip_prefix(space).and_then(|rest| rest.strip_prefix('_'));
        Some(own.unwrap_or(match slot.split_once('_') {
            Some(("town" | "center" | "castle" | "village" | "lord" | "lady", rest)) => rest,
            _ => slot,
        }).to_owned())
    }

    /// What operand `n` (from 0) of operation `i` is taken as.
    fn taken(&self, i: usize, n: usize) -> Option<String> {
        let (name, args) = (self.code.names[i], &self.code.ops[i].args);
        match (name, args.first()?) {
            ("call_script", RawArg::Str(script)) => return self.params.get(script)?.get(n - 1).cloned().filter(|name| !Self::plain(name)),
            ("try_for_range" | "try_for_range_backwards", _) => return (n == 2).then(|| "limit".to_owned()),
            _ => {}
        }
        if let Some((_, at)) = self.code.slot(i) {
            return if n == at { self.slot(i) } else { self.operand(i, n) };
        }
        // `troop_add_gold(x, y)`: y is gold
        let given = || ["_set_", "_add_", "_remove_"].iter().find_map(|verb| Some(name.split_once(verb)?.1)).filter(|_| n == 1 && args.len() == 2);
        self.operand(i, n).or_else(|| given().map(str::to_owned))
    }

    fn operand(&self, i: usize, n: usize) -> Option<String> {
        operand_name(&self.atlas.op_for_code(self.code.ops[i].code)?.signature, n)
    }

    /// What operation `i` makes of its first operand; `None` when it does not tell.
    fn made(&self, i: usize, named: &HashMap<&'a str, String>) -> Option<String> {
        let (name, args) = (self.code.names[i], &self.code.ops[i].args);
        if self.code.slot(i).is_some_and(|(_, at)| at == 3) {
            return self.slot(i);
        }
        Some(match name {
            "try_for_range" | "try_for_range_backwards" => match ((self.said)(i, 2).and_then(|name| name.strip_suffix("_begin")), args.get(1)?) {
                (Some(group), _) if !group.starts_with("slot_") => one_of(group),
                (_, from @ RawArg::Str(text)) if !text.starts_with([':', '$']) => self.value(from, named)?,
                _ => {
                    let many = self.value(args.get(2)?, named).unwrap_or_default();
                    let many = many.strip_prefix("num_").or_else(|| many.strip_suffix("_count"));
                    // `num_companion_stacks` counts stacks
                    many.and_then(|many| one_of(many).rsplit('_').next().map(str::to_owned)).unwrap_or("i".to_owned())
                }
            },
            "try_for_parties" => "party".to_owned(),
            "try_for_agents" => "agent".to_owned(),
            "try_for_players" => "player".to_owned(),
            "try_for_prop_instances" => "instance".to_owned(),
            "assign" => match args.get(1)? {
                RawArg::Int(crate::meaning::TAGGED) => {
                    let call = i.checked_sub(1).filter(|at| self.code.names[*at] == "call_script")?;
                    let RawArg::Str(script) = self.code.ops[call].args.first()? else { return None };
                    let name = script.trim_start_matches("script_").trim_start_matches("cf_").trim_start_matches("game_");
                    let after = |verb: &str| name.strip_prefix(verb).or_else(|| Some(name.split_once(&format!("_{verb}"))?.1));
                    let what = |name: &str| name.split("_for_").next().and_then(|name| name.split("_of_").next()).unwrap_or(name).to_owned();
                    match after("count_") {
                        Some(name) => format!("num_{}", what(name)),
                        None => what(["get_", "calculate_"].iter().find_map(|verb| after(verb))?),
                    }
                }
                from => self.value(from, named)?,
            },
            "store_sub" => "difference".to_owned(),
            "store_add" => "sum".to_owned(),
            "store_mul" => "product".to_owned(),
            "store_div" => "share".to_owned(),
            "store_mod" => "rest".to_owned(),
            "store_random_in_range" => match (self.said)(i, 2).and_then(|name| name.strip_suffix("_begin")) {
                Some(group) if !group.starts_with("slot_") => one_of(group),
                _ => "random".to_owned(),
            },
            "store_random" => "random".to_owned(),
            "store_script_param" | "store_script_param_1" | "store_script_param_2" | "store_trigger_param" | "store_trigger_param_1" | "store_trigger_param_2" | "store_trigger_param_3" => return None,
            _ if name.starts_with("store_faction_of_") || name == "store_troop_faction" => "faction".to_owned(),
            _ if name.contains("distance") => "distance".to_owned(),
            _ => {
                let what = name.split_once("_get_").map(|(_, what)| what).or_else(|| name.strip_prefix("store_")).or_else(|| name.strip_prefix("get_"))?;
                short(what).to_owned()
            }
        })
    }

    /// Does operation `i` give its first operand a value?
    fn sets(&self, i: usize) -> bool {
        self.atlas.op_for_code(self.code.ops[i].code).is_some_and(|op| op.lhs && !op.name.starts_with("val_"))
    }

    /// The names of the block's locals, in the order they come.
    fn all(&self) -> Vec<(&'a str, String)> {
        let mut order: Vec<&'a str> = Vec::new();
        // what takes it: name -> how often, and the operations that give it its value
        let mut uses: HashMap<&str, BTreeMap<String, usize>> = HashMap::new();
        let mut makers: HashMap<&str, Vec<usize>> = HashMap::new();
        let mut counted: HashSet<&str> = HashSet::new();
        for (i, op) in self.code.ops.iter().enumerate() {
            for (n, arg) in op.args.iter().enumerate() {
                let Some(local) = Code::local(arg) else { continue };
                if !order.contains(&local) {
                    order.push(local);
                }
                if n == 0 && self.sets(i) {
                    makers.entry(local).or_default().push(i);
                    continue;
                }
                if n == 0 && self.code.names[i].starts_with("val_") {
                    counted.insert(local);
                    continue;
                }
                if let Some(name) = self.taken(i, n) {
                    *uses.entry(local).or_default().entry(name).or_default() += 1;
                }
            }
        }
        let mut named: HashMap<&'a str, String> = HashMap::new();
        let mut used: HashSet<String> = HashSet::new();
        let mut out = Vec::new();
        for local in order {
            let makers = makers.get(local).map(Vec::as_slice).unwrap_or(&[]);
            let taken = uses.get(local).and_then(|names| {
                let kind = |name: &str| kind_of_name(name).map_or_else(|| name.to_owned(), str::to_owned);
                let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
                names.iter().for_each(|(name, times)| *kinds.entry(kind(name)).or_default() += times);
                let most = kinds.iter().rev().max_by_key(|(_, times)| **times)?.0;
                names.iter().rev().filter(|(name, _)| kind(name) == *most).max_by_key(|(_, times)| **times).map(|(name, _)| name.clone())
            });
            let bare = |i: &usize| self.code.names[*i] == "assign" && matches!(self.code.ops[*i].args.get(1), Some(RawArg::Int(n)) if *n < crate::meaning::TAGGED);
            let made: Vec<Option<String>> = makers.iter().filter(|i| !bare(i)).map(|i| self.made(*i, &named)).collect();
            let yes_or_no = makers.iter().all(|i| matches!(self.code.ops[*i].args.get(1), Some(RawArg::Int(0 | 1))));
            let name = Self::best(&made, taken, makers.iter().any(bare), yes_or_no, counted.contains(local));
            let name = self.free(name, &used);
            used.insert(name.clone());
            named.insert(local, short(&name).to_owned());
            out.push((local, name));
        }
        out
    }

    fn best(made: &[Option<String>], taken: Option<String>, bare: bool, yes_or_no: bool, counted: bool) -> String {
        let last = |name: &str| name.rsplit('_').next().unwrap_or(name).to_owned();
        let same = match made {
            [Some(first), more @ ..] if more.iter().all(|name| name.as_ref() == Some(first)) => Some(first.clone()),
            // made in several ways: what they have in common
            [Some(first), more @ ..] if more.iter().all(|name| name.as_ref().is_some_and(|name| last(name) == last(first))) => Some(last(first)).filter(|name| name.len() > 2),
            _ => None,
        };
        // the thing it is used as counts for more than what an operation answers, unless the two agree
        let agrees = |name: &str| taken.as_ref().is_none_or(|taken| kind_of_name(taken).is_none() || kind_of_name(taken) == kind_of_name(name));
        if let Some(name) = same.filter(|name| !Self::plain(name) && agrees(name)) {
            // `ai_object` that is used as a party: the language reads what a thing is off its name
            let kind = taken.as_deref().and_then(kind_of_name).filter(|_| kind_of_name(&name).is_none());
            let name = kind.map_or(name.clone(), |kind| format!("{name}_{}", if kind == "prop" { "instance" } else { kind }));
            // set to a number first and to a thing later on: the one that was looked for
            return if bare && kind_of_name(&name).is_some() && !name.starts_with("chosen_") { format!("chosen_{name}") } else { name };
        }
        if let Some(name) = taken {
            return if bare && !made.is_empty() && kind_of_name(&name).is_some() { format!("chosen_{name}") } else { name };
        }
        let plain = made.iter().flatten().find(|name| Self::plain(name));
        match (plain, made.is_empty()) {
            (Some(name), _) => name.clone(),
            (None, true) if counted => "total".to_owned(),
            (None, true) if bare && yes_or_no => "flag".to_owned(),
            (None, true) if bare => "number".to_owned(),
            _ => "value".to_owned(),
        }
    }

    /// `troop_no`, `troop_2`, `troop_3`: none may be the name of something else.
    fn free(&self, name: String, used: &HashSet<String>) -> String {
        let word: String = name.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
        let word = if word.starts_with(|c: char| c.is_ascii_alphabetic()) { word } else { format!("value_{word}") };
        // a bare kind is a word of the language: the kit says `:troop_no` too
        let first = if kind_of_name(&word) == Some(word.as_str()) { format!("{word}_no") } else { word.clone() };
        let stem = word.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end_matches('_');
        let free = |name: &String| !used.contains(name) && !self.atlas.has_global(name) && self.atlas.constant(name).is_none();
        std::iter::once(first).chain((2..).map(|n| format!("{stem}_{n}"))).find(free).expect("there is always another number")
    }
}

fn numbered(name: &str) -> bool {
    name.strip_prefix('l').is_some_and(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
}

/// Names the locals of every block that only has numbers for them (`:l0`).
pub fn name(atlas: &mut Atlas) {
    let blocks: Vec<Block> = crate::extract::all(atlas);
    let blocks: Vec<Block> = blocks.into_iter().filter(|block| {
        let mut locals = block.ops.iter().flat_map(|op| &op.args).filter_map(Code::local).peekable();
        locals.peek().is_some() && locals.all(numbered)
    }).collect();
    let mut params: HashMap<String, Vec<String>> = HashMap::new();
    for entry in atlas.tables.get("scripts").into_iter().flat_map(|table| &table.entries) {
        let ops = crate::items(&entry.value).and_then(|parts| crate::parse_ops(parts.get(1)?));
        if let (Some(name), Some(ops)) = (&entry.name, ops) {
            let index = entry.index;
            let block = Block { table: "scripts".to_owned(), index, path: vec![1], label: String::new(), ops };
            params.insert(format!("script_{name}"), params_of(&Code::new(atlas, &block)).into_iter().map(str::to_owned).collect());
        }
    }
    // the scripts that are numbered say nothing yet
    params.values_mut().flatten().filter(|name| numbered(name)).for_each(|name| *name = "value".to_owned());
    let mut names: Vec<Vec<(String, String)>> = Vec::new();
    // a parameter only handed on has its name from the script it goes to
    for _ in 0..3 {
        names.clear();
        let mut next = params.clone();
        for block in &blocks {
            let code = Code::new(atlas, block);
            let entry = &atlas.tables[&block.table].entries[block.index];
            let base: String = block.path.iter().map(|step| format!("{step}.")).collect();
            let said = |i: usize, n: usize| entry.names.get(&format!("{base}{i}.{n}")).map(String::as_str);
            let found = Namer { atlas, params: &params, code: &code, said: &said }.all();
            if let Some(script) = code.script {
                let own = |local: &str| found.iter().find(|(known, _)| *known == local).map_or("value".to_owned(), |(_, name)| short(name).to_owned());
                next.insert(format!("script_{script}"), params_of(&code).into_iter().map(own).collect());
            }
            names.push(found.into_iter().map(|(local, name)| (local.to_owned(), name)).collect());
        }
        params = next;
    }
    for (block, names) in blocks.iter().zip(names) {
        let names: HashMap<String, String> = names.into_iter().map(|(local, name)| (format!(":{local}"), format!(":{name}"))).collect();
        let entry = &mut atlas.tables.get_mut(&block.table).expect("a table of the atlas").entries[block.index];
        let value = block.path.iter().try_fold(&mut entry.value, |value, step| crate::items_mut(value)?.get_mut(*step));
        for statement in value.and_then(crate::items_mut).into_iter().flatten() {
            for part in crate::items_mut(statement).into_iter().flatten() {
                if let Some(name) = part.as_str().and_then(|text| names.get(text)) {
                    *part = Json::from(name.clone());
                }
            }
        }
    }
}

/// The locals a script puts its parameters in, in order.
fn params_of<'a>(code: &Code<'a>) -> Vec<&'a str> {
    let mut out: Vec<&str> = Vec::new();
    for (op, name) in code.ops.iter().zip(&code.names) {
        let at = match (*name, op.args.get(1)) {
            ("store_script_param", Some(RawArg::Int(at))) => *at,
            ("store_script_param_1", _) => 1,
            ("store_script_param_2", _) => 2,
            _ => break,
        };
        match op.args.first().and_then(Code::local) {
            Some(local) if at == out.len() as i64 + 1 => out.push(local),
            _ => break,
        }
    }
    out
}
