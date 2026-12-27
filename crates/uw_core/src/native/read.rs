//! Text of a Native block -> operations.

use std::collections::{HashMap, HashSet};

use super::syntax::{self, Cond, Expr, Kind, Stmt};
use super::words::{kind_of_name, Part, Role, Word};
use super::answers::{self, Asked, Asks};
use super::flow::{strays, SPARE};
use super::tidy::{alike, Exact, Reg, Registers, FIRST_NUMBER, FIRST_TEXT};
use super::{register, Arg, BARE_REG0, Error, Native, Op, Register, REG0};

mod answer;
mod given;
mod lists;
pub use lists::NOWHERE;
mod own;
mod real;
mod whole;
pub mod woven;

use answer::Answer;
pub use given::{called, is_called, Given};
pub use own::{Field, Is, text_holder, text_runs, texts_taken};

type Res<T> = Result<T, String>;

/// Compiles a block. `script` is the script it is the body of, if it is one.
pub fn read(native: &Native, text: &str, script: Option<&str>) -> Result<Vec<Op>, Error> {
    read_exact(native, text, script, &Exact::default())
}

/// A message says `reg0` as the modder wrote it; `{reg00}` in a text is what they wrote.
fn said_reg0(message: String) -> String {
    if message.contains(&format!("{{{BARE_REG0}}}")) { message } else { message.replace(BARE_REG0, "reg0") }
}

/// The text's lines, with the lists a project has under a name (`const ports = […]`) standing where they are gone over.
fn parse(native: &Native, text: &str) -> Result<Vec<Stmt>, (u32, String)> {
    statements(native, text).map(super::answers::without_marks)
}

fn statements(native: &Native, text: &str) -> Result<Vec<Stmt>, (u32, String)> {
    let lists = &native.const_lists;
    if !lists.keys().any(|name| text.contains(name.as_str())) {
        return syntax::parse(text, native.atlas.speaks());
    }
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let (mut out, mut rest, mut quoted, mut before) = (String::with_capacity(text.len()), text, false, "");
    while let Some(first) = rest.chars().next() {
        let end = if word(first) { rest.find(|c| !word(c)).unwrap_or(rest.len()) } else { first.len_utf8() };
        let (piece, next) = rest.split_at(end);
        match lists.get(piece).filter(|_| !quoted && before == "in") {
            Some(list) => out.push_str(list),
            None => out.push_str(piece),
        }
        match first {
            '\\' if quoted => {
                let escaped = next.chars().next().map_or(0, char::len_utf8);
                out.push_str(&next[..escaped]);
                rest = &next[escaped..];
                continue;
            }
            '"' => quoted = !quoted,
            _ => {}
        }
        if first != ' ' {
            before = piece;
        }
        rest = next;
    }
    syntax::parse(&out, native.atlas.speaks())
}

/// [`read`], with Native's own operations for the lines of `exact` that still stand in the text.
pub fn read_exact(native: &Native, text: &str, script: Option<&str>, exact: &Exact) -> Result<Vec<Op>, Error> {
    let stmts = parse(native, text).map_err(|(line, message)| Error { line, message, judged: false })?;
    let asks = Asks::new(native, text, script, exact);
    let ops = compiled(native, text, &stmts, script, &asks, exact, &exact.names)?;
    if let Some(known) = exact.block(super::answers::unmarked(text)) {
        return Ok(known.to_vec());
    }
    let Some(registers) = &exact.registers else { return Ok(ops) };
    settled(native, text, &stmts, script, &asks, exact, registers).map(|own| {
        let mut ops = own.unwrap_or(ops);
        // words nobody changed are still the game's own text, with its translations
        for arg in ops.iter_mut().flat_map(|op| &mut op.args) {
            if let Arg::Str(text) = arg
                && let Some(name) = exact.texts.get(text)
            {
                *text = name.clone();
            }
        }
        ops
    })
}

fn compiled(native: &Native, text: &str, stmts: &[Stmt], script: Option<&str>, asks: &Asks, exact: &Exact, names: &HashMap<String, Reg>) -> Result<Vec<Op>, Error> {
    compiled_as(native, text, stmts, script, asks, exact, names, false)
}

fn compiled_as(native: &Native, text: &str, stmts: &[Stmt], script: Option<&str>, asks: &Asks, exact: &Exact, names: &HashMap<String, Reg>, units: bool) -> Result<Vec<Op>, Error> {
    if let Some(message) = script.filter(|_| native.is_strict()).and_then(|script| answers::not_a_text(script).or_else(|| answers::not_a_real(script, stmts))) {
        return Err(Error { line: 1, message, judged: true });
    }
    let mut block = Block::new(native);
    block.short_params = script.map(|name| native.short_params(name)).unwrap_or_default();
    block.returning = script.and_then(|name| native.returns.get(&name.to_lowercase()).cloned());
    block.lines = text.lines().collect();
    block.exact = Some(exact);
    block.script = script;
    block.asks = asks.clone();
    block.registers = names.clone();
    block.fractions = native.is_strict() && block.has_fractions(text);
    // scripts that call each other should not reach for the same one first
    let turn = script.map_or(0, |name| name.bytes().fold(0usize, |sum, byte| sum.wrapping_mul(31).wrapping_add(byte.into())));
    block.free.rotate_left(turn % FREE_TEXTS.len());
    let open = |reg: Reg| !exact.avoid.contains(&reg) && !names.values().any(|known| *known == reg);
    block.free.retain(|n| open(Reg::Text(*n)));
    block.free_positions.rotate_left(turn % OWN_POSITIONS.len());
    block.free_positions.retain(|n| open(Reg::Position(*n)));
    block.units = units;
    block.foresee(stmts);
    block.body(stmts, script.is_some())?;
    if let Some(script) = script {
        block.hand_back(script)?;
    }
    block.with_room()?;
    if !units && block.mixed.get() == (true, true) {
        return compiled_as(native, text, stmts, script, asks, exact, names, true);
    }
    let unread = || block.scratch.iter().find(|(op, _)| !answers::is_read_after(native, &block.ops, *op)).cloned();
    if let Some((op, message)) = asks.idle(native, &block.ops).or_else(unread) {
        block.ats.resize(block.ops.len(), block.at);
        return Err(Error { line: block.ats[op], message, judged: true });
    }
    let starts = block.starts(names);
    if let Some(script) = script.filter(|_| native.is_strict()) {
        block.ats.resize(block.ops.len(), block.at);
        block.ops = woven::woven(native, script, text, exact, block.ops, &block.ats).map_err(|message| Error { line: 1, message, judged: true })?;
    }
    block.ops.splice(..0, starts);
    Ok(block.ops)
}

/// Two names Native's text has may stand for one register, one after the other. A changed text may need both at
/// once: then one of them gets a place of its own. `None`: they are fine as they are.
fn settled(native: &Native, text: &str, stmts: &[Stmt], script: Option<&str>, asks: &Asks, exact: &Exact, registers: &Registers) -> Result<Option<Vec<Op>>, Error> {
    let mut names: HashMap<String, Reg> = exact.names.iter().filter(|(name, _)| super::write::says(text, name)).map(|(name, reg)| (name.clone(), *reg)).collect();
    if names.is_empty() {
        return Ok(None);
    }
    let by_lines = exact.bare();
    let mut moved: HashSet<String> = HashSet::new();
    // what the game itself reads before it is set, in whatever register
    let mut as_ever: HashSet<String> = HashSet::new();
    let mut tried: HashMap<String, Vec<Reg>> = HashMap::new();
    loop {
        let shared = compiled(native, text, stmts, script, asks, &by_lines, &names)?;
        let mut stray: Option<String> = None;
        let mut order: Vec<&String> = names.keys().collect();
        order.sort();
        for some in order.chunks((SPARE.end - SPARE.start) as usize) {
            let own = |n: usize, reg: Reg| {
                let spare = SPARE.start + n as i64;
                match reg {
                    Reg::Text(_) => Reg::Text(spare),
                    Reg::Number(_) => Reg::Number(spare),
                    Reg::Position(_) => Reg::Position(spare),
                }
            };
            let mut apart = names.clone();
            let mut back: HashMap<Reg, Reg> = HashMap::new();
            for (n, name) in some.iter().enumerate() {
                let reg = names[*name];
                apart.insert((*name).clone(), own(n, reg));
                back.insert(own(n, reg), reg);
            }
            let kept: HashSet<Reg> = some.iter().enumerate().filter(|(_, name)| exact.kept.contains(**name)).map(|(n, name)| own(n, names[*name])).collect();
            let ops = compiled(native, text, stmts, script, asks, &by_lines, &apart)?;
            let found = strays(native, &shared, &ops, &back, &kept, registers, &exact.outside);
            stray = some.iter().enumerate().find(|(n, name)| !exact.kept.contains(**name) && !as_ever.contains(**name) && found.contains(&own(*n, names[**name]))).map(|(_, name)| (*name).clone());
            if stray.is_some() {
                break;
            }
        }
        let Some(name) = stray else { break };
        let reg = names[&name];
        let before = tried.entry(name.clone()).or_default();
        before.push(reg);
        moved.insert(name.clone());
        let next = match reg {
            // a number needs no register: it is a variable of the block
            Reg::Number(_) => None,
            _ => {
                let kind = std::mem::discriminant(&reg);
                let mut others: Vec<Reg> = names.values().copied().filter(|other| std::mem::discriminant(other) == kind).collect();
                others.sort();
                let free = FREE_TEXTS.map(Reg::Text).into_iter().chain(OWN_POSITIONS.map(Reg::Position)).filter(|other| std::mem::discriminant(other) == kind && !exact.avoid.contains(other));
                let next = free.chain(others).find(|other| !before.contains(other));
                if next.is_none() && native_strays(native, script, exact, registers, &name) {
                    let first = before[0];
                    names.insert(name.clone(), first);
                    moved.remove(&name);
                    as_ever.insert(name);
                    continue;
                }
                let what = if matches!(reg, Reg::Text(_)) { "texts" } else { "positions" };
                Some(next.ok_or_else(|| Error { line: 1, message: format!("too many {what} are kept at once: there is no place left for `{name}`"), judged: false })?)
            }
        };
        match next {
            Some(next) => names.insert(name, next),
            None => names.remove(&name),
        };
    }
    if moved.is_empty() {
        return Ok(None);
    }
    compiled(native, text, stmts, script, asks, &exact.without(&moved), &names).map(Some)
}

/// Does the game's own text of the record already read `name` where it may not have its value? Then a changed one
/// may as well.
fn native_strays(native: &Native, script: Option<&str>, exact: &Exact, registers: &Registers, name: &str) -> bool {
    let by_lines = exact.bare();
    let spare = match exact.names[name] {
        Reg::Text(_) => Reg::Text(SPARE.start),
        Reg::Number(_) => Reg::Number(SPARE.start),
        Reg::Position(_) => Reg::Position(SPARE.start),
    };
    exact.texts_with(name).any(|text| {
        let mut apart = exact.names.clone();
        apart.insert(name.to_owned(), spare);
        let Ok(stmts) = parse(native, text) else { return false };
        let read = |names: &HashMap<String, Reg>| compiled(native, text, &stmts, script, &Asks::default(), &by_lines, names);
        let (Ok(shared), Ok(ops)) = (read(&exact.names), read(&apart)) else { return false };
        let back = HashMap::from([(spare, exact.names[name])]);
        strays(native, &shared, &ops, &back, &HashSet::new(), registers, &exact.outside).contains(&spare)
    })
}

/// The register a called script leaves its text in.
fn script_text(native: &Native, callee: &Expr) -> Option<i64> {
    match callee {
        Expr::Name(name) => native.text_of(name),
        Expr::Dot(object, name) if is_script_head(object) => native.text_of(name),
        _ => None,
    }
}

/// Names a block gives a value that nothing in it reads, and that look like another name: `g_camp_mod = 1`
/// where the game has `g_camp_mode`. The kit would quietly make a new variable of each.
pub fn suspects(native: &Native, text: &str, script: Option<&str>, exact: &Exact) -> Vec<(String, Error)> {
    let Ok(stmts) = parse(native, text) else { return Vec::new() };
    let mut block = Block::new(native);
    block.short_params = script.map(|name| native.short_params(name)).unwrap_or_default();
    block.lines = text.lines().collect();
    block.exact = Some(exact);
    block.script = script;
    block.asks = Asks::new(native, text, script, exact);
    block.registers = exact.names.clone();
    block.foresee(&stmts);
    if block.body(&stmts, script.is_some()).is_err() {
        return Vec::new();
    }
    let digits = |name: &str| name.trim_end_matches(|c: char| c.is_ascii_digit()).to_owned();
    let mut out = Vec::new();
    for (name, line) in block.given.iter().filter(|(name, _)| !block.read.borrow().contains(name)) {
        let others = block.given.iter().map(|(name, _)| name.as_str()).filter(|other| other != name && digits(other) != digits(name) && name.len() > 5);
        let near = uw_nearest(name, native.atlas.globals.iter().map(|name| native.atlas.said_global(name)).chain(others));
        let message = match near {
            Some(near) => format!("nothing reads `{name}`; did you mean `{near}`? (a new variable for the whole game is `global.{name}`)"),
            None if name.starts_with("g_") => format!("the game has no `{name}`; a new variable for the whole game is `global.{name}`"),
            None => continue,
        };
        out.push((name.clone(), Error { line: *line, message, judged: false }));
    }
    out
}

/// A block's operations, each with its line: for what is looked at after it compiled ([`super::traps`]).
pub fn lined(native: &Native, text: &str, script: Option<&str>, exact: &Exact) -> Vec<(u32, Op)> {
    let Ok(stmts) = parse(native, text) else { return Vec::new() };
    let mut block = Block::new(native);
    block.short_params = script.map(|name| native.short_params(name)).unwrap_or_default();
    block.lines = text.lines().collect();
    block.exact = Some(exact);
    block.script = script;
    block.asks = Asks::new(native, text, script, exact);
    block.registers = exact.names.clone();
    block.foresee(&stmts);
    if block.body(&stmts, script.is_some()).is_err() {
        return Vec::new();
    }
    block.ats.resize(block.ops.len(), block.at);
    block.ats.into_iter().zip(block.ops).collect()
}

/// Number registers Native has no use for (`kit-meta/registers.toml`), those `{…}` fills left out.
const FREE_NUMBERS: [i64; 22] = [22, 26, 27, 28, 30, 33, 34, 35, 36, 37, 38, 40, 42, 43, 44, 45, 46, 47, 48, 49, 50, 62];

/// The names `first` (what a menu does when it opens) sets and the rest of the record says: an option's
/// condition, a `{…}` of its text. Each gets a register, which is what the blocks of a record can share.
pub fn kept(native: &Native, first: &str, rest: &str, known: &HashMap<String, Reg>) -> HashMap<String, Reg> {
    fn sets<'s>(stmts: &'s [Stmt], out: &mut Vec<(&'s str, &'s Expr)>) {
        for stmt in stmts {
            match &stmt.kind {
                Kind::Set(Expr::Name(name), value) => out.push((name, value)),
                Kind::Arms(arms) => arms.iter().for_each(|(_, body)| sets(body, out)),
                Kind::For { body, .. } => sets(body, out),
                _ => {}
            }
        }
    }
    let Ok(stmts) = parse(native, first) else { return HashMap::new() };
    let mut given = Vec::new();
    sets(&stmts, &mut given);
    let mut block = Block::new(native);
    block.registers = known.clone();
    let mut out: HashMap<String, Reg> = HashMap::new();
    for (name, _) in &given {
        let own = |line: &str| line.trim_start().strip_prefix(name).is_some_and(|rest| rest.trim_start().starts_with('=') && !rest.trim_start().starts_with("=="));
        let theirs = !reads(rest, name) || rest.lines().any(own);
        if out.contains_key(*name) || block.register(name).is_some() || theirs || native.atlas.global(name).is_some() || native.is_taken(name) || native.constant(name).is_some() {
            continue;
        }
        let text = given.iter().any(|(other, value)| other == name && (matches!(value, Expr::Text(_)) || block.is_text(value)));
        let free = |reg: &Reg| !known.values().chain(out.values()).any(|taken| taken == reg);
        let found = if text { FREE_TEXTS.into_iter().map(Reg::Text).find(free) } else { FREE_NUMBERS.into_iter().map(Reg::Number).find(free) };
        if let Some(reg) = found {
            out.insert((*name).to_owned(), reg);
        }
    }
    out
}

/// What gives the names of [`kept`] a value to start from when the menu may open without giving them one: another
/// menu's may still stand in the register.
pub fn starts(native: &Native, first: &str, kept: &HashMap<String, Reg>) -> Vec<Op> {
    fn sets(stmts: &[Stmt], name: &str) -> bool {
        for stmt in stmts {
            match &stmt.kind {
                Kind::Set(Expr::Name(set), _) if set == name => return true,
                // nothing below it is sure to run
                Kind::Require(_) | Kind::Ask(_) => return false,
                Kind::Arms(arms) if arms.last().is_some_and(|(cond, _)| cond.is_none()) && arms.iter().all(|(_, body)| sets(body, name)) => return true,
                _ => {}
            }
        }
        false
    }
    let Ok(stmts) = parse(native, first) else { return Vec::new() };
    let mut unsure: Vec<Reg> = kept.iter().filter(|(name, _)| !sets(&stmts, name)).map(|(_, reg)| *reg).collect();
    unsure.sort();
    unsure.into_iter().filter_map(|reg| empty(native, reg)).collect()
}

/// The operation that leaves nothing in a register.
fn empty(native: &Native, reg: Reg) -> Option<Op> {
    match reg {
        Reg::Text(n) => Some(Op { code: native.atlas.op("str_clear")?.code, args: vec![Arg::Int(n)] }),
        Reg::Number(n) => Some(Op { code: native.codes.assign, args: vec![Arg::Int(REG0 + n), Arg::Int(0)] }),
        Reg::Position(_) => None,
    }
}

/// The locals `ops` may read before it gave them a value.
fn read_early(native: &Native, ops: &[Op]) -> HashSet<String> {
    let (mut early, mut set): (HashSet<String>, HashSet<String>) = Default::default();
    // of each open block: what was set before it, what every arm of it so far has set, may its last arm be left out
    let mut open: Vec<(HashSet<String>, Option<HashSet<String>>, bool)> = Vec::new();
    for op in ops {
        let Some(info) = native.op_of(op.code) else { continue };
        let own = |arg: &Arg| if let Arg::Str(text) = arg { text.strip_prefix(':').map(str::to_owned) } else { None };
        let gives = info.name.starts_with("try_for_") || info.lhs && !info.name.starts_with("val_");
        early.extend(op.args.iter().skip(usize::from(gives)).filter_map(own).filter(|name| !set.contains(name)));
        let given = op.args.first().filter(|_| gives).and_then(own);
        if op.code == native.codes.try_begin || info.name.starts_with("try_for_") {
            open.push((set.clone(), None, op.code != native.codes.try_begin));
        } else if let (true, Some((before, arms, asks))) = (op.code == native.codes.else_try, open.last_mut()) {
            let arm = std::mem::replace(&mut set, before.clone());
            *arms = Some(arms.take().map_or(arm.clone(), |arms| &arms & &arm));
            *asks = false;
        } else if op.code == native.codes.try_end {
            if let Some((before, arms, asks)) = open.pop() {
                set = if asks { before } else { arms.map_or(set.clone(), |arms| &arms & &set) };
            }
        } else if let (true, Some(last)) = (info.can_fail && !info.lhs, open.last_mut()) {
            last.2 = true;
        }
        set.extend(given);
    }
    early
}

/// A text no code runs before (a quest's description, a `string`): the values between its braces that never change
/// as numbers. `Err`: what stands between braces and cannot be known, and why.
pub fn settle_text(native: &Native, text: &str) -> Result<String, (String, String)> {
    let block = Block::new(native);
    let (mut out, mut rest) = (String::new(), text);
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        rest = &rest[open..];
        let Some(end) = rest[1..].find(['{', '}', '?']).map(|end| end + 1).filter(|end| !rest[*end..].starts_with('{')) else {
            out.push('{');
            rest = &rest[1..];
            continue;
        };
        let inside = &rest[1..end];
        let value = syntax::parse_value(inside, native.atlas.speaks()).filter(|_| !block.is_games(inside));
        match value.as_ref().and_then(|value| block.value_of(value)).filter(|_| rest[end..].starts_with('}') && register(inside).is_none()) {
            Some(number) => {
                out.push_str(&number.to_string());
                rest = &rest[end + 1..];
            }
            None if block.is_games(inside) => {
                out.push_str(&rest[..end]);
                rest = &rest[end..];
            }
            None => return Err((inside.to_owned(), format!("`{{{inside}}}` cannot be worked out here: no code runs before this text is shown, so it can only hold numbers that never change (a `const`)"))),
        }
    }
    Ok(out + rest)
}

/// Does the text say `name` as a value? The word after a dot and the name a value is given by are none.
fn reads(text: &str, name: &str) -> bool {
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    text.match_indices(name).any(|(at, _)| {
        let (before, after) = (&text[..at], &text[at + name.len()..]);
        let given = after.trim_start().strip_prefix('=').is_some_and(|rest| !rest.starts_with('='));
        !before.ends_with(word) && (!before.ends_with('.') || before.ends_with("..")) && !after.starts_with(word) && !given
    })
}

/// The parameter names a script's body opens with (`params center, lord`).
pub fn params(text: &str) -> Vec<String> {
    let first = text.lines().map(str::trim).find(|line| !line.is_empty() && !line.starts_with("//"));
    match first.and_then(|line| line.strip_prefix("params ")) {
        Some(names) => names.split(',').map(|name| name.trim().to_owned()).collect(),
        None => Vec::new(),
    }
}

/// `const Speed = 1.5;` in thousandths.
pub(super) fn real_value(text: &str, lists: bool) -> Option<i64> {
    match syntax::parse_value(text, lists)? {
        Expr::Real(n) => Some(n),
        _ => None,
    }
}

/// The value of a project's `const` line: a number, or a thing of the game (`troop.my_guard`).
pub(super) fn constant_value(native: &Native, text: &str) -> Result<Arg, String> {
    let nothing = || format!("`{text}` is not a value a constant can have: write a number or a thing of the game");
    match syntax::parse_condition(text, native.atlas.speaks()) {
        Ok(Cond::Test(expr)) => {
            let mut block = Block::new(native);
            if let Some(number) = block.value_of(&expr) {
                return Ok(Arg::Int(number));
            }
            let value = block.atom(&expr)?;
            if block.ops.is_empty() { Ok(value) } else { Err(nothing()) }
        }
        _ => Err(nothing()),
    }
}

/// A block being compiled. The writer drives one too, a line at a time.
pub(super) struct Block<'n, 'a> {
    native: &'n Native<'a>,
    exact: Option<&'n Exact>,
    script: Option<&'n str>,
    /// what the game asks the block for
    asks: Asks,
    /// numbers put into `result` where the game asks for none, right only when something reads them: the operation, and
    /// what to say when nothing does
    scratch: Vec<(usize, String)>,
    /// the line was refused for what it gives, not for how it is written
    judged: bool,
    /// locals that hold the number of a text of the game
    text_numbers: HashSet<String>,
    /// the text being read, for `exact`
    lines: Vec<&'n str>,
    pub ops: Vec<Op>,
    /// locals something has set so far
    set: HashSet<String>,
    /// what a local is known to hold (`agent`, `party`)
    kinds: HashMap<String, String>,
    /// and what the modder says they are: `var town = party`
    told: HashMap<String, String>,
    /// those told to be a number
    numbers: HashSet<String>,
    temps: usize,
    /// `{…}` values the line at hand has filled in, as written
    fills: Vec<String>,
    /// parameters Native itself reads with the short operation (`store_script_param_1`)
    short_params: [bool; 2],
    /// the line being read
    at: u32,
    /// the line of each of `ops`, as far as the lines before this one go
    ats: Vec<u32>,
    /// locals a line gives a value, with the first such line
    given: Vec<(String, u32)>,
    /// locals something reads
    read: std::cell::RefCell<HashSet<String>>,
    /// names that stand for a register: a text is nothing a local can hold
    pub registers: HashMap<String, Reg>,
    /// text registers a new name may take
    free: Vec<i64>,
    /// names some text of the block says by themselves: `{who}`
    said: HashSet<String>,
    /// locals that only ever hold yes or no
    pub flags: HashSet<String>,
    /// how many `(x, y)` the block has made so far
    places: usize,
    free_positions: Vec<i64>,
    /// the line at hand is the game's own ([`Exact::own`])
    of_game: bool,
    /// can anything here be a `real`? ([`real`])
    fractions: bool,
    /// locals that hold one, in thousandths
    reals: HashSet<String>,
    /// what the block was told to answer with
    answer: Option<String>,
    /// what the line at hand hands to the game has to be counted in thousandths
    counts: std::cell::Cell<bool>,
    /// the line being written lets the game count otherwise by itself
    counted: bool,
    /// what the modder's own lines set the game to count in
    multiplier: Option<real::Counts>,
    /// with nothing said about it, the block lets the game count in thousandths; and hands it whole numbers too
    mixed: std::cell::Cell<(bool, bool)>,
    /// so those are whole ones of what a fraction is a part of: `p.y := 3` beside `p.x := 2.5`
    units: bool,
    /// the places something comes back to, as they are written
    backs: std::cell::RefCell<Vec<Expr>>,
    /// locals that something may come back to
    handed: HashSet<String>,
    /// the kind of what the block answers with
    returning: Option<String>,
    /// the lists and records of the block itself
    here: lists::Here,
}

/// Text registers Native has no use for (`kit-meta/registers.toml`).
pub(super) const FREE_TEXTS: [i64; 5] = [27, 28, 29, 36, 37];

/// Position registers Native has no use for (`kit-meta/registers.toml`): where `(x, y)` is made.
pub(super) const FREE_POSITIONS: [i64; 7] = [53, 54, 55, 56, 57, 58, 59];

/// More of them: for the positions a block gives a name (`spot = agent(x).position`).
pub(super) const OWN_POSITIONS: [i64; 12] = [40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51];

/// `object.word`: an operation's word, or a slot.
enum Member<'n> {
    Word(&'n Word),
    Slot { space: String, slot: Arg },
    Able(Able),
}

/// Something of a troop that is asked for and raised: how, and which one of its kind it is.
struct Able {
    get: &'static str,
    raise: &'static str,
    what: Option<Arg>,
}

impl<'a> Native<'a> {
    /// What may stand after a troop beside its words, as `able` reads it: `strength`, `one_handed`, `riding`.
    pub fn abilities(&self) -> Vec<String> {
        let constants = self.atlas.constants.iter().filter_map(|constant| {
            let name = constant.name.as_str();
            name.strip_prefix("ca_").or_else(|| name.strip_prefix("wpt_").map(|name| name.strip_suffix("_weapon").unwrap_or(name)))
        });
        let skills = self.atlas.tables.get("skills").into_iter().flat_map(|table| &table.entries).filter_map(|entry| entry.id.as_deref()?.strip_prefix("skl_"));
        constants.chain(skills.filter(|name| !name.starts_with("reserved"))).map(str::to_owned).collect()
    }

    /// `party.town_1`, `troop.player`: a thing of the game by name. `None` when `head` names no table.
    fn reference(&self, head: &str, name: &str) -> Option<Res<Arg>> {
        let atlas = self.atlas;
        let alias = super::words::head_meant(head);
        let table = self.words.heads.get(alias)?;
        let tag = atlas.tables.get(table)?.ref_tag.as_deref()?;
        if alias != head && !self.own.contains(&format!("{tag}_{name}")) && atlas.resolve_ref(&format!("{tag}_{name}")).is_none() {
            return None;
        }
        let direct = format!("{tag}_{name}");
        if self.own.contains(&direct) || atlas.resolve_ref(&direct).is_some() {
            return Some(Ok(Arg::Str(direct)));
        }
        if let Some(reference) = atlas.reference_for(name).filter(|r| r.starts_with(&format!("{tag}_"))) {
            return Some(Ok(Arg::Str(reference.to_owned())));
        }
        let names = atlas.tables[table].entries.iter().filter_map(|entry| entry.name.as_deref());
        Some(Err(match uw_nearest(name, names) {
            Some(near) => format!("there is no {head} called `{name}`; did you mean `{head}.{near}`?"),
            None => format!("there is no {head} called `{name}`"),
        }))
    }

    pub(super) fn reference_of(&self, head: &str, name: &str) -> Option<String> {
        match self.reference(head, name)? {
            Ok(Arg::Str(text)) => Some(text),
            _ => None,
        }
    }

    fn short_params(&self, script: &str) -> [bool; 2] {
        let mut out = [false; 2];
        let entry = self.atlas.entries_named("scripts", script).next();
        let body = entry.and_then(|entry| entry.value.get(1)?.get("list")?.as_array());
        for op in body.into_iter().flatten() {
            let code = op.get(0).and_then(serde_json::Value::as_u64);
            for (i, short) in self.codes.short_params.iter().enumerate() {
                out[i] |= code == Some(*short);
            }
        }
        out
    }
}

/// Where a block stood: operations, temporaries, the locals set and what they are.
pub(super) type Mark = (usize, usize, HashSet<String>, HashMap<String, String>);

/// So many values one line can fill in.
const FILLS: usize = 8;
/// The places there are for them, from [`FIRST_TEXT`] and [`FIRST_NUMBER`] on.
const PLACES: usize = 12;

pub(super) fn is_temp(local: &str) -> bool {
    local.starts_with(":uw_t")
}

impl<'n, 'a> Block<'n, 'a> {
    pub fn new(native: &'n Native<'a>) -> Self {
        Block { native, exact: None, script: None, asks: Asks::default(), scratch: Vec::new(), judged: false, text_numbers: HashSet::new(), lines: Vec::new(), ops: Vec::new(), set: HashSet::new(), kinds: HashMap::new(), told: HashMap::new(), numbers: HashSet::new(), temps: 0, fills: Vec::new(), short_params: [false; 2], at: 0, ats: Vec::new(), given: Vec::new(), read: Default::default(), registers: HashMap::new(), free: FREE_TEXTS.to_vec(), free_positions: OWN_POSITIONS.to_vec(), said: HashSet::new(), flags: HashSet::new(), places: 0, of_game: false, fractions: false, reals: HashSet::new(), answer: None, counts: Default::default(), counted: false, multiplier: None, mixed: Default::default(), units: false, backs: Default::default(), handed: HashSet::new(), returning: None, here: lists::Here::default() }
    }

    /// The register a name stands for.
    fn register(&self, name: &str) -> Option<(Register, i64)> {
        match self.registers.get(name) {
            Some(Reg::Text(n)) => Some((Register::Text, *n)),
            Some(Reg::Number(n)) => Some((Register::Reg, *n)),
            Some(Reg::Position(n)) => Some((Register::Position, *n)),
            None => register(name),
        }
    }

    /// What only the whole block tells: which names its texts say, and which locals are yes or no.
    fn foresee(&mut self, stmts: &[Stmt]) {
        let mut other: HashSet<String> = HashSet::new();
        self.look(stmts, &mut other);
        self.flags.retain(|name| !other.contains(name) && !self.handed.contains(name));
    }

    fn look_cond(&mut self, cond: &Cond) {
        match cond {
            Cond::And(parts) | Cond::Or(parts) => parts.iter().for_each(|part| self.look_cond(part)),
            Cond::Not(inner) => self.look_cond(inner),
            Cond::Compare(_, a, b) | Cond::In(a, b) => {
                self.look_at(a);
                self.look_at(b);
            }
            Cond::Test(expr) => self.look_at(expr),
        }
    }

    fn look(&mut self, stmts: &[Stmt], other: &mut HashSet<String>) {
        for stmt in stmts {
            match &stmt.kind {
                Kind::Set(Expr::Name(name), value) => {
                    self.look_at(value);
                    if is_yes_or_no(value) { self.flags.insert(name.clone()) } else { other.insert(name.clone()) };
                }
                Kind::Change(_, place, value) => {
                    self.look_at(value);
                    if let Expr::Name(name) = place {
                        other.insert(name.clone());
                    }
                }
                Kind::Set(_, value) | Kind::Return(value) => self.look_at(value),
                Kind::Run(expr) | Kind::Ask(expr) => {
                    self.look_at(expr);
                    // an operation may answer into its first place
                    if let Expr::Call(callee, args) = expr
                        && matches!(&**callee, Expr::Name(name) if self.native.atlas.op(name).is_some_and(|op| op.lhs))
                        && let Some((None, Expr::Name(name))) = args.first()
                    {
                        other.insert(name.clone());
                    }
                }
                Kind::Arms(arms) => arms.iter().for_each(|(cond, body)| {
                    if let Some(cond) = cond {
                        self.look_cond(cond);
                    }
                    self.look(body, other);
                }),
                Kind::For { var, body, .. } => {
                    other.insert(var.clone());
                    self.look(body, other);
                }
                Kind::Params(names) => other.extend(names.iter().cloned()),
                Kind::Require(_) | Kind::Continue | Kind::Var(_) => {}
            }
        }
    }

    fn look_at(&mut self, expr: &Expr) {
        match expr {
            Expr::Text(text) => {
                for part in text.split('{').skip(1) {
                    let name = part.split(['}', '?']).next().unwrap_or("");
                    self.said.insert(name.to_owned());
                }
            }
            Expr::Call(callee, args) => {
                if let Expr::Name(script) = &**callee
                    && !self.native.given_of(script).is_empty()
                {
                    self.handed.extend(args.iter().filter_map(|(_, arg)| if let Expr::Name(name) = arg { Some(name.clone()) } else { None }));
                }
                self.look_at(callee);
                args.iter().for_each(|(_, arg)| self.look_at(arg));
            }
            _ => {}
        }
    }

    /// A name that is given a text for the first time gets a register of its own.
    fn new_text(&mut self, name: &str, value: &Expr) -> Res<()> {
        if self.register(name).is_some() || self.is_set(name) || self.native.atlas.global(name).is_some() || self.native.is_taken(name) {
            return Ok(());
        }
        let text = match value {
            Expr::Text(_) => self.said.contains(name),
            Expr::Dot(head, _) if matches!(&**head, Expr::Name(head) if head == "string") => self.said.contains(name),
            Expr::Name(other) => matches!(self.register(other), Some((Register::Text, _))),
            other => self.is_text(other),
        };
        if text {
            if self.free.is_empty() {
                return Err(format!("too many texts are kept at once; say the value where it is shown: `{{{name}}}` can be `{{center.name}}`"));
            }
            self.registers.insert(name.to_owned(), Reg::Text(self.free.remove(0)));
        } else if self.is_position(value) {
            if self.free_positions.is_empty() {
                return Err("too many positions are kept at once".to_owned());
            }
            self.registers.insert(name.to_owned(), Reg::Position(self.free_positions.remove(0)));
        }
        Ok(())
    }

    /// What may be read before the block gave it a value starts from nothing: a text's register may hold another
    /// text, and a variable the modder told of is a 0. The rest is the game's own way to write.
    fn starts(&self, names: &HashMap<String, Reg>) -> Vec<Op> {
        let texts: Vec<Reg> = self.registers.iter().filter(|(name, reg)| matches!(reg, Reg::Text(_)) && !names.contains_key(*name)).map(|(_, reg)| *reg).collect();
        let mut out = Vec::new();
        if !texts.is_empty() {
            let first = Registers::default().reads_first(self.native, &self.ops);
            let mut early: Vec<Reg> = texts.into_iter().filter(|reg| first.contains(reg)).collect();
            early.sort();
            out.extend(early.into_iter().filter_map(|reg| empty(self.native, reg)));
        }
        if !self.told.is_empty() || !self.numbers.is_empty() {
            let known = |name: &String| self.numbers.contains(name) || self.told.get(name).is_some_and(|kind| kind != "pos" && kind != "string");
            let mut early: Vec<String> = read_early(self.native, &self.ops).into_iter().filter(known).collect();
            early.sort();
            out.extend(early.into_iter().map(|name| Op { code: self.native.codes.assign, args: vec![Arg::Str(format!(":{name}")), Arg::Int(0)] }));
        }
        out
    }

    /// Runs `step`; when it fails, or `keep` refuses what it made, nothing of it stays.
    pub fn attempt(&mut self, step: impl FnOnce(&mut Self) -> Res<()>, keep: impl FnOnce(&[Op]) -> bool) -> bool {
        let (ops, temps, set, kinds) = (self.ops.len(), self.temps, self.set.clone(), self.kinds.clone());
        if step(self).is_ok() && keep(&self.ops[ops..]) {
            return true;
        }
        self.ops.truncate(ops);
        (self.temps, self.set, self.kinds) = (temps, set, kinds);
        false
    }

    /// Runs `step` and forgets everything it did.
    pub fn back_to<T>(&mut self, mark: &Mark, step: impl FnOnce(&mut Self) -> T) -> T {
        self.ops.truncate(mark.0);
        (self.temps, self.set, self.kinds) = (mark.1, mark.2.clone(), mark.3.clone());
        step(self)
    }

    pub fn mark(&self) -> Mark {
        (self.ops.len(), self.temps, self.set.clone(), self.kinds.clone())
    }

    /// The next line fills in values of its own.
    pub fn forget_fills(&mut self) {
        self.fills.clear();
    }

    pub fn mark_set(&mut self, local: &str) {
        self.set.insert(local.to_owned());
    }
    pub fn is_set(&self, local: &str) -> bool {
        self.set.contains(local)
    }

    /// Is the one who wrote this line told what the game's own code gets away with?
    fn strict(&self) -> bool {
        !self.of_game && self.native.marks.is_some()
    }

    /// Looks whether the line, counted from 1, is one of the game's.
    fn on_line(&mut self, line: usize) {
        let said = line.checked_sub(1).and_then(|n| self.lines.get(n));
        self.of_game = said.zip(self.exact).is_some_and(|(said, exact)| exact.own.contains(said.trim()));
    }

    /// `tail`: a script is over once this is, so its last line may say what it answers.
    fn body(&mut self, stmts: &[Stmt], tail: bool) -> Result<(), Error> {
        for (i, stmt) in stmts.iter().enumerate() {
            let last = tail && i + 1 == stmts.len();
            self.on_line(stmt.line as usize);
            let joined = if self.strict() { self.texts_joined(stmt) } else { None };
            let stmt = joined.as_ref().unwrap_or(stmt);
            self.fills.clear();
            self.ats.resize(self.ops.len(), self.at);
            self.at = stmt.line;
            self.judged = false;
            let at = |message: String| Error { line: stmt.line, message: said_reg0(message), judged: false };
            if let Some(lines) = self.list_line(&stmt.kind, stmt.line).map_err(at)? {
                self.body(&lines, false)?;
                continue;
            }
            match &stmt.kind {
                Kind::Arms(arms) => {
                    if self.fractions {
                        arms.iter().for_each(|(_, body)| self.may_count_otherwise(body));
                    }
                    for (n, (cond, body)) in arms.iter().enumerate() {
                        let code = if n == 0 { self.native.codes.try_begin } else { self.native.codes.else_try };
                        self.push(code, Vec::new());
                        if n > 0 {
                            // `} else if … {` stands over what is in it
                            let above = body.first().map_or(0, |first| first.line as usize - 1);
                            let head = (1..=above).rev().find(|n| self.lines.get(n - 1).is_some_and(|line| !line.trim().is_empty()));
                            self.on_line(head.unwrap_or(0));
                        }
                        if let Some(cond) = cond {
                            let before = self.ops.len();
                            self.cond_said(cond).map_err(at)?;
                            self.hand_over(before).map_err(at)?;
                        }
                        self.body(body, last)?;
                    }
                    self.push(self.native.codes.try_end, Vec::new());
                    if self.fractions {
                        arms.iter().for_each(|(_, body)| self.may_count_otherwise(body));
                    }
                }
                Kind::For { var, over, backwards, only, body } => {
                    let own = if self.strict() { self.of_each_one(var, only.as_ref(), body) } else { None };
                    let (only, body) = own.as_ref().map_or((only, body), |(only, body)| (only, body));
                    if self.over_what_one_has(var, over, *backwards, only.as_ref(), body, stmt.line)? {
                        continue;
                    }
                    if self.over_a_list(var, over, *backwards, only.as_ref(), body, stmt.line)? {
                        continue;
                    }
                    let mut over = self.own_value(over).map_err(at)?.into_owned();
                    let mut counted = None;
                    if self.fractions && !self.of_game {
                        (over, counted) = self.real_over(var, over).map_err(at)?;
                        if counted == Some(true) {
                            self.reals.insert(var.clone());
                        }
                        self.may_count_otherwise(body);
                    }
                    self.loop_head(var, &over, *backwards).map_err(at)?;
                    let inside = self.is_inside(var, &over, body);
                    if let Some(only) = only {
                        self.cond_said(only).map_err(at)?;
                    }
                    self.repeated(body)?;
                    if inside {
                        self.no_more_inside();
                    }
                    self.push(self.native.codes.try_end, Vec::new());
                    if counted == Some(true) {
                        self.reals.remove(var);
                    }
                    if self.fractions && !self.of_game {
                        self.may_count_otherwise(body);
                    }
                }
                Kind::Continue => {
                    return Err(at("`continue` stands by itself in an `if` right inside a `for`: `if x == 0 { continue }`".to_owned()));
                }
                Kind::Params(_) if i > 0 || !self.ops.is_empty() => {
                    return Err(at("`params` is the first line of a script".to_owned()));
                }
                Kind::Return(_) if !last && matches!(self.asks.what, Some(Asked::Number { .. })) && self.script.is_none() => {
                    return Err(at(format!("the answer to the game is given with `result` here: `result := {};`", self.shown_value(Some(&stmt.kind)))));
                }
                Kind::Return(_) if !last => {
                    return Err(at("`return` is the last thing a script does: nothing can come after it, and only a script has one".to_owned()));
                }
                _ => {
                    let before = self.ops.len();
                    let answer = self.answer_at(&stmt.kind).map_err(|message| Error { judged: true, ..at(message) })?;
                    if matches!(answer, Some(Answer::Done)) {
                        continue;
                    }
                    if let Err(message) = self.line(stmt) {
                        return Err(Error { judged: self.judged, ..at(message) });
                    }
                    let line = self.lines.get(stmt.line as usize - 1);
                    if let Some(want) = line.and_then(|line| self.exact?.line(line))
                        && alike(self.native, want, &self.ops[before..])
                    {
                        self.ops.splice(before.., want.iter().cloned());
                    }
                    self.after_answer(answer, before).map_err(at)?;
                    self.hand_over(before).map_err(at)?;
                }
            }
        }
        Ok(())
    }

    /// The body of a loop, where `if … { continue }` leaves the rest out for this one.
    fn repeated(&mut self, stmts: &[Stmt]) -> Result<(), Error> {
        for stmt in stmts {
            match skipped(stmt) {
                Some(cond) => {
                    self.fills.clear();
                    self.on_line(stmt.line as usize);
                    self.at = stmt.line;
                    let at = |message: String| Error { line: stmt.line, message: said_reg0(message), judged: false };
                    self.cond_said(&negated(cond)).map_err(at)?;
                }
                None => self.body(std::slice::from_ref(stmt), false)?,
            }
        }
        Ok(())
    }

    /// Any statement but the ones that hold a block.
    pub fn line(&mut self, stmt: &Stmt) -> Res<()> {
        let line = self.own_line(&stmt.kind)?;
        let line = self.real_line(line)?;
        let from = self.ops.len();
        self.counted = false;
        self.in_thousandths(|block| block.plain_line(&line))?;
        self.multiplier_said(from);
        Ok(())
    }

    fn plain_line(&mut self, line: &Kind) -> Res<()> {
        match line {
            Kind::Params(names) => self.params(names),
            Kind::Var(told) => {
                for (name, word) in told {
                    if matches!(word.as_str(), "integer" | "number" | "boolean" | "real") {
                        self.numbers.insert(name.clone());
                        continue;
                    }
                    if matches!(word.as_str(), "text" | "string") {
                        self.told.insert(name.clone(), "string".to_owned());
                        continue;
                    }
                    let kind = super::words::type_meant(word);
                    if kind != "pos" && !self.native.words.is_head(kind) {
                        return Err(format!("nothing is a `{word}`; a variable is a troop, a party, a faction, an agent, an item, an integer …"));
                    }
                    self.told.insert(name.clone(), kind.to_owned());
                }
                Ok(())
            }
            Kind::Set(place, value) => self.set(place, value),
            Kind::Change(sign, place, value) => self.change(sign, place, value),
            Kind::Run(expr) => self.run(expr),
            Kind::Require(cond) => self.cond(cond),
            Kind::Ask(call) => {
                let fills = self.fills.clone();
                if self.attempt(|block| block.cond(&Cond::Test(call.clone())), |_| true) {
                    return Ok(());
                }
                self.fills = fills;
                self.run(call)
            }
            Kind::Return(value) => self.set(&Expr::Name("reg0".to_owned()), value),
            Kind::Arms(_) | Kind::For { .. } | Kind::Continue => Err("a block cannot stand here".to_owned()),
        }
    }

    fn push(&mut self, code: u64, args: Vec<Arg>) {
        self.ops.push(Op { code, args });
    }

    fn code(&self, op: &str) -> Res<u64> {
        self.native.atlas.op(op).map(|op| op.code).ok_or_else(|| format!("the kit has no operation `{op}`"))
    }

    fn temp(&mut self) -> Arg {
        self.temps += 1;
        let name = format!(":uw_t{}", self.temps);
        self.set.insert(name[1..].to_owned());
        Arg::Str(name)
    }

    fn params(&mut self, names: &[String]) -> Res<()> {
        for (i, name) in names.iter().enumerate() {
            self.read.borrow_mut().insert(name.clone());
            let local = self.place(&Expr::Name(name.clone()))?;
            if !matches!(&local, Arg::Str(text) if text.starts_with(':')) {
                return Err(format!("`{name}` already means something else; give this parameter another name"));
            }
            match self.short_params.get(i) {
                Some(true) => self.push(self.native.codes.short_params[i], vec![local]),
                _ => self.push(self.native.codes.script_param, vec![local, Arg::Int(i as i64 + 1)]),
            }
        }
        Ok(())
    }

    /// `for place in [Praven, Suno, Tihr] do`: the engine only counts, so each turn takes the thing that stands there.
    fn over_these(&mut self, var: &str, things: &[Expr], backwards: bool) -> Res<()> {
        if things.is_empty() {
            return Err("there is nothing between the `[` and the `]` to go over".to_owned());
        }
        let turn = self.temp();
        let count = self.code(if backwards { "try_for_range_backwards" } else { "try_for_range" })?;
        self.push(count, vec![turn.clone(), Arg::Int(0), Arg::Int(things.len() as i64)]);
        let [begin, otherwise, end, eq] = ["try_begin", "else_try", "try_end", "eq"].map(|op| self.code(op));
        let (begin, otherwise, end, eq) = (begin?, otherwise?, end?, eq?);
        let mut kinds: Vec<Option<String>> = Vec::new();
        // `[sqrt(2), 3]`: each is worked out in its own turn, whatever the lines of the loop count in
        let counts = self.counts.take();
        for (n, thing) in things.iter().enumerate() {
            self.counts.set(counts);
            self.push(if n == 0 { begin } else { otherwise }, vec![]);
            self.push(eq, vec![turn.clone(), Arg::Int(n as i64)]);
            let kind = self.kind(thing);
            self.in_thousandths(|block| {
                let value = block.atom(thing)?;
                kinds.push(kind.or_else(|| block.kind_of_value(&value)));
                let place = block.place(&Expr::Name(var.to_owned()))?;
                block.store(None, place, value)
            })?;
        }
        self.push(end, vec![]);
        self.set.insert(var.to_owned());
        if things.iter().any(|thing| self.holds_text(thing)) { self.text_numbers.insert(var.to_owned()) } else { self.text_numbers.remove(var) };
        match kinds.swap_remove(0).filter(|kind| kinds.iter().all(|other| other.as_ref() == Some(kind))) {
            Some(kind) => self.kinds.insert(var.to_owned(), kind),
            None => self.kinds.remove(var),
        };
        Ok(())
    }

    pub fn loop_head(&mut self, var: &str, over: &Expr, backwards: bool) -> Res<()> {
        if let Expr::List(things) = over {
            self.read.borrow_mut().insert(var.to_owned());
            return self.over_these(var, things, backwards);
        }
        self.read.borrow_mut().insert(var.to_owned());
        let place = self.place(&Expr::Name(var.to_owned()))?;
        let (op, mut args, kind) = match over {
            Expr::Range(lo, hi) => {
                let mut args = Vec::new();
                self.in_thousandths(|block| {
                    args = vec![block.atom(lo)?, block.atom(hi)?];
                    Ok(())
                })?;
                let kind = self.kind_of_value(&args[0]);
                (if backwards { "try_for_range_backwards" } else { "try_for_range" }.to_owned(), args, kind)
            }
            Expr::Name(stem) if self.native.ranges.contains(stem) => {
                let args = self.range(stem);
                let kind = self.kind_of_value(&args[0]);
                (if backwards { "try_for_range_backwards" } else { "try_for_range" }.to_owned(), args, kind)
            }
            Expr::Name(_) | Expr::Call(..) if !backwards => {
                let (name, given) = match over {
                    Expr::Name(name) => (name, &[][..]),
                    Expr::Call(callee, given) => match &**callee {
                        Expr::Name(name) => (name, given.as_slice()),
                        _ => return Err("this is not something `for` can go over".to_owned()),
                    },
                    _ => unreachable!(),
                };
                let name = if name == "props" { "prop_instances" } else { name };
                let op = format!("try_for_{name}");
                if name == "range" {
                    return Err("`for` counts with `0..n`, up to but not including `n`: `for i in 0..10`".to_owned());
                }
                if self.native.atlas.op(&op).is_none() || name.starts_with("range") {
                    return Err(format!(
                        "`for` cannot go over `{name}`: it takes `1..10`, a range of the game (`towns`), `parties`, `agents`, `players` or `prop_instances`"
                    ));
                }
                let args = given.iter().map(|(_, arg)| self.atom(arg)).collect::<Res<Vec<_>>>()?;
                let kind = name.strip_prefix("prop_").map(|_| "prop").or(match name {
                    "agents" => Some("agent"),
                    "parties" => Some("party"),
                    "players" => Some("player"),
                    _ => None,
                });
                (op, args, kind.map(str::to_owned))
            }
            _ => return Err("this is not something `for` can go over".to_owned()),
        };
        args.insert(0, place);
        let code = self.code(&op)?;
        self.push(code, args);
        match kind {
            Some(kind) => self.kinds.insert(var.to_owned(), kind),
            None => self.kinds.remove(var),
        };
        Ok(())
    }

    /// `what in Item`: is the number one of the game's items? `false`: no kind is called that.
    fn is_one_of(&mut self, value: &Arg, kind: &str, negate: bool) -> Res<bool> {
        let codes = &self.native.codes;
        let neg = if negate { codes.neg } else { 0 };
        let (ge, between) = (codes.ge, codes.between);
        let asks = match kind {
            "agent" => Some("agent_is_active"),
            "player" => Some("player_is_active"),
            "party" | "town" | "castle" | "village" => Some("party_is_active"),
            "prop" => Some("prop_instance_is_valid"),
            _ => None,
        };
        if let Some(op) = asks {
            let op = self.code(op)?;
            if !negate {
                self.push(ge, vec![value.clone(), Arg::Int(0)]);
            }
            self.push(op | neg, vec![value.clone()]);
            return Ok(true);
        }
        let many = match kind {
            "boolean" => 2,
            _ => match self.native.atlas.tables.iter().find(|(table, _)| crate::lower::singular(table) == kind) {
                Some((_, table)) => table.entries.len(),
                None => return Ok(false),
            },
        };
        self.push(between | neg, vec![value.clone(), Arg::Int(0), Arg::Int(many as i64)]);
        Ok(true)
    }

    fn range(&self, stem: &str) -> Vec<Arg> {
        ["begin", "end"].iter().map(|side| self.native.bounds[&format!("{stem}_{side}")].clone()).collect()
    }

    // ---- what things are -----------------------------------------------------------------------------

    /// The kind of thing a reference names (`p_town_1` -> `party`).
    fn kind_of_value(&self, value: &Arg) -> Option<String> {
        let Arg::Str(text) = value else { return None };
        if text.starts_with([':', '$', '@']) {
            return None;
        }
        let table = self.native.atlas.table_for_tag(text.split_once('_')?.0)?;
        Some(crate::lower::singular(table))
    }

    fn kind(&self, expr: &Expr) -> Option<String> {
        match expr {
            Expr::Name(name) if name.starts_with("game_key.") || name.starts_with("gk_") && !self.is_set(name) => Some("game_key".to_owned()),
            Expr::Name(name) => match self.register(name) {
                Some((Register::Position, _)) => Some("pos".to_owned()),
                Some(_) => None,
                None => self.told.get(name).or_else(|| self.kinds.get(name)).cloned().or_else(|| kind_of_name(name).map(str::to_owned)),
            },
            Expr::Dot(..) | Expr::Call(..) | Expr::List(_) if self.is_position(expr) => Some("pos".to_owned()),
            Expr::Dot(object, word) => match &**object {
                Expr::Name(head) if head == "script" && !self.is_set(head) => self.native.called_like(word).or_else(|| Some(head.clone())),
                Expr::Name(head) if self.native.words.heads.contains_key(head) && !self.is_set(head) => Some(head.clone()),
                Expr::Name(head) if super::words::head_meant(head) != head && self.reference(head, word).is_some() => Some(super::words::head_meant(head).to_owned()),
                _ => kind_of_name(word).map(str::to_owned),
            },
            Expr::Call(callee, args) => match (&**callee, args.len()) {
                (Expr::Name(kind), 1) if self.is_cast(kind) => Some(super::words::type_meant(kind).to_owned()),
                (Expr::Dot(_, word), _) => super::words::made_gives(word).or_else(|| kind_of_name(word)).map(str::to_owned),
                (Expr::Name(run), _) if given::is_run(run) => given::run_kind(run)?.1.filter(|kind| *kind != "integer").map(str::to_owned),
                (Expr::Name(script), _) => self.native.returns.get(&script.to_lowercase()).cloned(),
                _ => None,
            },
            _ => None,
        }
    }

    /// A value that has words of its own, and what it is. `word` is the one that follows it.
    fn object_before(&mut self, expr: &Expr, word: &str) -> Res<(Arg, Option<String>)> {
        if let Expr::Name(head) = expr {
            let words = &self.native.words;
            if words.is_head(head) && !words.heads.contains_key(head) && !self.is_set(head) && self.native.atlas.global(head).is_none() {
                if self.native.atlas.global(word).is_some() {
                    let word = crate::pascal::camel(word, false);
                    return Err(format!("`{head}` has no `{word}`; it is a variable of the game's own, so `{word}` alone is enough"));
                }
                return Err(match uw_nearest(word, words.plain_words(head)) {
                    Some(near) => format!("`{head}` has no `{word}`; did you mean `{head}.{near}`?"),
                    None => format!("`{head}` has no `{word}` that can stand here"),
                });
            }
        }
        self.object(expr)
    }

    fn object(&mut self, expr: &Expr) -> Res<(Arg, Option<String>)> {
        let kind = self.kind(expr);
        Ok((self.atom(expr)?, kind))
    }

    fn slot_number(&self, slot: &str) -> Option<Arg> {
        self.native.constant(slot)
    }

    fn member(&self, kind: Option<&str>, word: &str, role: Role, given: usize) -> Res<Member<'n>> {
        self.member_there(kind, word, role, given).map_err(|message| message.unwrap_or_else(|| self.native.words.no_such(kind, word) + &self.give_it(kind, word, role, given)))
    }

    /// [`Block::member`]; `None` when nothing is called so. What to say of that takes a look at every word there is,
    /// and most who ask only want to know.
    fn member_there(&self, kind: Option<&str>, word: &str, role: Role, given: usize) -> Result<Member<'n>, Option<String>> {
        let words = &self.native.words;
        let exact = self.native.atlas.constant(word).is_some();
        let found = if exact { Err(Some(String::new())) } else { words.object_word(kind, word, role, given, !self.strict()) };
        if let (Ok(_), None, Role::Run, true) = (&found, kind, role, self.strict()) {
            // `place.jump()` of nobody knows what would be taken for a menu's
            let whose = words.whose(word);
            if whose.len() > 1 {
                let word = crate::pascal::camel(word, false);
                let said: Vec<String> = whose.iter().map(|kind| format!("`{}(…).{word}`", crate::pascal::camel(kind, false))).collect();
                return Err(Some(format!("say whose `.{word}` this is: {}, or tell what the variable holds: `var x: {};`", said.join(" or "), crate::pascal::camel(whose[whose.len() - 1], true))));
            }
        }
        // so does what a troop's card says: `Player.gold` is no gold of someone who plays over the network
        if let (Ok(found), Some(kind), 0) = (&found, kind, given) && found.subject != kind && let Some(able) = self.able(Some(kind), word, role) {
            return Ok(Member::Able(able));
        }
        if let Ok(word) = found {
            // a slot of this very kind of thing comes before another kind's word (`faction.leader`, not `team.leader`)
            let slot = (given == 0 && matches!(role, Role::Get | Role::Set)).then(|| words.slot(kind, &word.word)).flatten();
            match (kind, slot) {
                (Some(kind), Some((space, _))) if word.subject != kind && super::words::space_of_kind(kind) == Some(&space) => {}
                (None, Some((space, _))) => {
                    return Err(Some(format!(
                        "`.{0}` could be a {1}'s or a {space}'s; say which: `{1}(…).{0}` or `{space}(…).{0}`",
                        word.word, word.subject
                    )));
                }
                _ => return Ok(Member::Word(word)),
            }
        }
        if given == 0 && matches!(role, Role::Get | Role::Set) {
            if let Some((space, slot)) = words.slot(kind, word) {
                if let Some(slot) = self.slot_number(&slot) {
                    return Ok(Member::Slot { space, slot });
                }
            }
        }
        if let Some(able) = self.able(kind, word, role).filter(|_| given == 0) {
            return Ok(Member::Able(able));
        }
        Err(match found.err() {
            Some(None) => None,
            Some(Some(message)) if !message.is_empty() => Some(message + &self.give_it(kind, word, role, given)),
            _ => Some(format!("`.{word}` does not fit here")),
        })
    }

    /// `Player.strength`, `Player.riding`, `Player.gold := 500`: what a troop's card says of it by the same name.
    /// The kit asks for these with one operation, and can only raise them with another.
    fn able(&self, kind: Option<&str>, word: &str, role: Role) -> Option<Able> {
        if kind == Some("party") && role == Role::Get {
            // the best of those in it, as the game counts it
            let which = self.reference("skill", word)?.ok()?;
            return Some(Able { get: "party_get_skill_level", raise: "", what: Some(which) });
        }
        if kind != Some("troop") || !matches!(role, Role::Get | Role::Set) {
            return None;
        }
        let of = |get, raise, what| Some(Able { get, raise, what });
        if word == "gold" {
            return of("store_troop_gold", "troop_add_gold", None);
        }
        if let Some(which) = self.native.constant(&format!("ca_{word}")) {
            return of("store_attribute_level", "troop_raise_attribute", Some(which));
        }
        if let Some(which) = self.native.constant(&format!("wpt_{word}")).or_else(|| self.native.constant(&format!("wpt_{word}_weapon"))) {
            return of("store_proficiency_level", "troop_raise_proficiency_linear", Some(which));
        }
        let which = self.reference("skill", word)?.ok()?;
        of("store_skill_level", "troop_raise_skill", Some(which))
    }

    fn ask_able(&mut self, able: &Able, troop: Arg, dest: Arg) -> Res<()> {
        let code = self.code(able.get)?;
        let args = match (&able.what, able.get) {
            (None, _) => vec![dest, troop],
            (Some(skill), "store_skill_level") => vec![dest, skill.clone(), troop],
            (Some(which), _) => vec![dest, troop, which.clone()],
        };
        self.push(code, args);
        Ok(())
    }

    /// Raises it by what is missing; the difference may be below zero.
    fn set_able(&mut self, able: &Able, troop: Arg, value: Arg) -> Res<()> {
        let missing = self.temp();
        self.ask_able(able, troop.clone(), missing.clone())?;
        let (less, raise) = (self.code("store_sub")?, self.code(able.raise)?);
        self.push(less, vec![missing.clone(), value, missing.clone()]);
        if let Some(which) = &able.what {
            self.push(raise, vec![troop, which.clone(), missing]);
            return Ok(());
        }
        // gold is taken with another operation than it is given
        let codes = ["try_begin", "ge", "else_try", "val_mul", "troop_remove_gold", "try_end"].map(|op| self.code(op));
        let [begin, ge, otherwise, mul, take, end] = codes;
        self.push(begin?, vec![]);
        self.push(ge?, vec![missing.clone(), Arg::Int(0)]);
        self.push(raise, vec![troop.clone(), missing.clone()]);
        self.push(otherwise?, vec![]);
        self.push(mul?, vec![missing.clone(), Arg::Int(-1)]);
        self.push(take?, vec![troop, missing]);
        self.push(end?, vec![]);
        Ok(())
    }

    // ---- values --------------------------------------------------------------------------------------

    /// Where something is stored.
    fn place(&mut self, expr: &Expr) -> Res<Arg> {
        match expr {
            Expr::Name(name) => {
                if let Some((kind, n)) = self.register(name) {
                    return Ok(Arg::Int(if kind == Register::Reg { REG0 + n } else { n }));
                }
                if let Some(global) = self.native.atlas.global(name) {
                    return Ok(Arg::Str(format!("${global}")));
                }
                // `value.…` is a path of the kit's, and a very usual name; a name that is set is itself before a dot too
                if self.native.fields.iter().any(|field| field.of.is_none() && field.name == *name) {
                    return Err(format!("`{}` is a variable of the whole mod already; pick another name here", crate::pascal::camel(name, false)));
                }
                if self.native.is_taken(name) && name != "value" {
                    return Err(format!("`{name}` already means something in the game; pick another name"));
                }
                self.set.insert(name.clone());
                if !self.given.iter().any(|(known, _)| known == name) {
                    self.given.push((name.clone(), self.at));
                }
                Ok(Arg::Str(format!(":{name}")))
            }
            Expr::Dot(head, name) => match &**head {
                Expr::Name(head) if head == "global" => Ok(Arg::Str(format!("${name}"))),
                Expr::Name(head) if head == "local" => Ok(Arg::Str(format!(":{name}"))),
                _ => Err("nothing can be stored here".to_owned()),
            },
            _ => Err("nothing can be stored here".to_owned()),
        }
    }

    fn name(&self, name: &str) -> Res<Arg> {
        if let Some((kind, n)) = self.register(name) {
            return Ok(Arg::Int(if kind == Register::Reg { REG0 + n } else { n }));
        }
        if let Some(global) = self.native.atlas.global(name) {
            return Ok(Arg::Str(format!("${global}")));
        }
        if self.is_set(name) {
            self.read.borrow_mut().insert(name.to_owned());
            return Ok(Arg::Str(format!(":{name}")));
        }
        if let Some(value) = self.native.constant(name) {
            return Ok(value);
        }
        match name {
            "true" => return Ok(Arg::Int(1)),
            "false" => return Ok(Arg::Int(0)),
            _ => {}
        }
        let known = self
            .set
            .iter()
            .map(String::as_str)
            .chain(self.native.atlas.globals.iter().map(|name| self.native.atlas.said_global(name)))
            .chain(self.native.atlas.constants.iter().map(|c| self.native.atlas.said(&c.name)));
        if let Some(kind) = self.told.get(name).map(String::as_str).or_else(|| self.numbers.contains(name).then_some("integer")).filter(|_| self.strict()) {
            let begin = if kind == "integer" { "0" } else { "none" };
            let (shown, big) = (crate::pascal::camel(name, false), crate::pascal::camel(kind, kind != "integer"));
            return Err(format!("`{shown}` has no value yet here; give it one where it is told: `{shown}: {big} := {begin};`"));
        }
        // the game keeps the town, the castle and the village the player is in under one name
        if matches!(name, "current_village" | "current_castle" | "current_center") && self.strict() && self.native.atlas.global("current_town").is_some() {
            return Err(format!("nothing is called `{name}` here; the place the player is in is `currentTown`, a village or a castle too"));
        }
        // `scene.spawnProps(…)`: `scene` is right, what stands behind it is not
        let mut own: Vec<&str> = self.native.words.plain_words(name).filter(|word| *word != "slot").collect();
        if self.strict() && !own.is_empty() {
            let shown = crate::pascal::camel(name, false);
            own.sort_unstable();
            own.dedup();
            let few: Vec<String> = own.iter().take(4).map(|word| format!("`{shown}.{}`", crate::pascal::camel(word, false))).collect();
            return Err(format!("`{shown}` has nothing that is called so and is written like this here; it has {}{}", few.join(", "), if own.len() > 4 { format!(" and {} more: `uw words {shown}` tells them all", own.len() - 4) } else { String::new() }));
        }
        // `sound.play(…)` for `play.sound(…)`
        if self.strict() && let Some(head) = self.native.words.all().find(|word| word.word == name && !word.has_object() && word.role == Role::Run).map(|word| &word.subject) {
            let (head, word) = (crate::pascal::camel(head, false), crate::pascal::camel(name, false));
            return Err(format!("nothing is called `{word}` here; did you mean `{head}.{word}(…)`?"));
        }
        Err(match uw_nearest(name, known) {
            Some(near) => format!("nothing is called `{name}` here; did you mean `{near}`?"),
            // `isNight` is `game.isCurrentlyNight`
            None if let Some(word) = self.of_the_game(name) => format!("nothing is called `{name}` here; did you mean `game.{}`?", crate::pascal::camel(word, false)),
            None if self.strict() => format!("nothing is called `{name}` here: no line above sets it (a variable of the whole mod is told outside, `var {}: integer;`)", crate::pascal::camel(name, false)),
            None => format!("nothing is called `{name}` here: no line above sets it (a new global is `global.{name}`)"),
        })
    }

    /// The number an expression of kit names and numbers always has.
    pub fn value_of(&self, expr: &Expr) -> Option<i64> {
        if let Expr::Name(name) = expr
            && let Some((kind, n)) = self.register(name)
        {
            return Some(if kind == Register::Reg { REG0 + n } else { n });
        }
        match (expr, self.fold(expr)) {
            (Expr::Name(name), None) if !self.is_set(name) => match self.native.constant(name) {
                Some(Arg::Int(n)) => Some(n),
                _ => None,
            },
            (_, value) => value,
        }
    }

    fn fold(&self, expr: &Expr) -> Option<i64> {
        match expr {
            Expr::Int(n) => Some(*n),
            Expr::Bin("/~", ..) => None,
            Expr::Name(name) if self.register(name).is_none() && !self.is_set(name) && self.native.atlas.global(name).is_none() => {
                match self.native.constant(name)? {
                    Arg::Int(n) => Some(n),
                    Arg::Str(_) => None,
                }
            }
            Expr::Bin(sign, a, b) => {
                let (a, b) = (self.fold(a)?, self.fold(b)?);
                match *sign {
                    "+" => a.checked_add(b),
                    "-" => a.checked_sub(b),
                    "*" => a.checked_mul(b),
                    "/" => a.checked_div(b),
                    "%" => a.checked_rem(b),
                    "|" => Some(a | b),
                    _ => Some(a & b),
                }
            }
            _ => None,
        }
    }

    fn reference(&self, head: &str, name: &str) -> Option<Res<Arg>> {
        if self.is_set(head) {
            return None;
        }
        self.native.reference(head, name)
    }

    /// An expression as one operand. What has to be worked out first goes into a temporary.
    fn atom(&mut self, expr: &Expr) -> Res<Arg> {
        if let Some(n) = self.fold(expr) {
            return Ok(Arg::Int(n));
        }
        match expr {
            Expr::Int(n) => Ok(Arg::Int(*n)),
            Expr::Real(_) => Err("only a whole number can stand here".to_owned()),
            // the file of texts has no place for one with nothing in it
            Expr::Text(text) if text.is_empty() && self.strict() => {
                let clear = self.code("str_clear")?;
                self.push(clear, vec![Arg::Int(FIRST_TEXT)]);
                self.name(&format!("s{FIRST_TEXT}"))
            }
            Expr::Text(text) => Ok(Arg::Str(format!("@{}", self.text(text)?))),
            Expr::Name(name) => self.name(name),
            Expr::Dot(object, word) => {
                if let Expr::Name(head) = &**object {
                    match head.as_str() {
                        "global" => return Ok(Arg::Str(format!("${word}"))),
                        "local" => return Ok(Arg::Str(format!(":{word}"))),
                        _ => {}
                    }
                    if self.native.words.plain_word(head, word, Role::Get, 0).is_none() {
                        if let Some(reference) = self.reference(head, word) {
                            return reference;
                        }
                    }
                }
                self.compute(expr, None)
            }
            Expr::Call(callee, args) => {
                if let (Expr::Name(name), [(None, only)]) = (&**callee, args.as_slice()) {
                    if name == "kit" {
                        return match only {
                            Expr::Text(text) => Ok(Arg::Str(text.clone())),
                            _ => Err("`kit(…)` takes one text, written as the kit writes it".to_owned()),
                        };
                    }
                    if self.is_cast(name) {
                        return self.atom(only);
                    }
                }
                self.compute(expr, None)
            }
            Expr::Bin(..) | Expr::Slot(..) => self.compute(expr, None),
            Expr::List(items) if (2..=3).contains(&items.len()) => self.place_at(items),
            Expr::Range(..) | Expr::List(_) => Err("a range cannot stand here".to_owned()),
        }
    }

    /// `Party(x)`, `Town(x)`: says what `x` is, and is `x`.
    fn is_cast(&self, name: &str) -> bool {
        (self.native.words.is_head(name) || super::words::type_meant(name) != name) && !self.is_callable(name)
    }

    /// `(x, y)` or `(x, y, z)`: a position of its own at that place, turned nowhere.
    fn place_at(&mut self, items: &[Expr]) -> Res<Arg> {
        let Arg::Int(at) = self.free_position() else { unreachable!("a position is a number") };
        let values = items.iter().map(|item| self.atom(item)).collect::<Res<Vec<Arg>>>()?;
        self.push(self.code("init_position")?, vec![Arg::Int(at)]);
        for (value, axis) in values.into_iter().zip(["x", "y", "z"]) {
            self.push(self.code(&format!("position_set_{axis}"))?, vec![Arg::Int(at), value]);
        }
        Ok(Arg::Int(at))
    }

    fn is_callable(&self, name: &str) -> bool {
        self.native.atlas.op(name).is_some() || self.native.scripts.contains_key(&name.to_lowercase())
    }

    /// Is `first` still safe while `rest` is worked out? A script answers in `reg0`, and the next one overwrites it.
    fn guard(&mut self, first: Arg, rest: &Expr) -> Arg {
        if first != Arg::Int(REG0) || !calls_something(rest) {
            return first;
        }
        let temp = self.temp();
        self.push(self.native.codes.assign, vec![temp.clone(), first]);
        temp
    }

    /// Works `expr` out into `dest`, or a temporary; answers where it is.
    fn compute(&mut self, expr: &Expr, dest: Option<Arg>) -> Res<Arg> {
        match expr {
            Expr::Bin(sign, a, b) => {
                let op = match *sign {
                    "+" => "store_add",
                    "-" => "store_sub",
                    "*" => "store_mul",
                    "/" => "store_div",
                    "%" => "store_mod",
                    "/~" => return Err("whole numbers are divided with `div`".to_owned()),
                    "|" => "store_or",
                    _ => "store_and",
                };
                let in_steps = matches!(*sign, "+" | "-" | "*" | "/" | "%")
                    && self.is_worked_out(a)
                    && !calls_something(b)
                    && !dest.as_ref().is_some_and(|dest| self.mentions(b, dest));
                if in_steps {
                    // one step after the other in the same place
                    let dest = dest.unwrap_or_else(|| self.temp());
                    self.compute(a, Some(dest.clone()))?;
                    let second = self.atom(b)?;
                    let code = self.code(&op.replace("store_", "val_"))?;
                    self.push(code, vec![dest.clone(), second]);
                    return Ok(dest);
                }
                let first = self.atom(a)?;
                let first = self.guard(first, b);
                let second = self.atom(b)?;
                let dest = dest.unwrap_or_else(|| self.temp());
                let code = self.code(op)?;
                self.push(code, vec![dest.clone(), first, second]);
                Ok(dest)
            }
            Expr::Slot(object, slot) => {
                let (space, object, slot) = self.slot(object, slot)?;
                let dest = dest.unwrap_or_else(|| self.temp());
                let code = self.code(&format!("{space}_get_slot"))?;
                self.push(code, vec![dest.clone(), object, slot]);
                Ok(dest)
            }
            Expr::Dot(object, word) => self.get(object, word, &[], dest),
            Expr::Call(callee, args) => match &**callee {
                Expr::Name(name) if name == lists::WITHIN => self.place_within(args, dest),
                Expr::Name(name) if name == own::PLACE_IN => self.unpacked(args, dest),
                Expr::Name(name) if name == own::INTO_PLACE => self.packed(args, dest),
                Expr::Name(name) if name == own::TEXT_AT || name == own::TEXT_TO => self.text_place(args, name == own::TEXT_TO),
                Expr::Dot(object, word) if !is_script_head(object) => self.get(object, word, args, dest),
                Expr::Name(name) if self.native.atlas.op(name).is_some() => {
                    let dest = dest.unwrap_or_else(|| self.temp());
                    let given = self.given(name, 1, args)?;
                    let code = self.code(name)?;
                    self.push(code, std::iter::once(dest.clone()).chain(given).collect());
                    Ok(dest)
                }
                Expr::Name(name) if in_place(name).is_some() => {
                    // the kit changes a value in place: `x = max(x, 1)` is one operation
                    let Some(((_, start), others)) = args.split_first() else { return Err(format!("`{name}` needs a value")) };
                    let dest = dest.unwrap_or_else(|| self.temp());
                    let safe = others.iter().all(|(_, arg)| !calls_something(arg) && !self.mentions(arg, &dest));
                    let rest = if safe && self.is_worked_out(start) {
                        self.compute(start, Some(dest.clone()))?;
                        others.iter().map(|(_, arg)| self.atom(arg)).collect::<Res<Vec<_>>>()?
                    } else {
                        let mut values = args.iter().map(|(_, arg)| self.atom(arg)).collect::<Res<Vec<_>>>()?;
                        let first = values.remove(0);
                        if first != dest {
                            self.push(self.native.codes.assign, vec![dest.clone(), first]);
                        }
                        values
                    };
                    let code = self.code(in_place(name).expect("just looked"))?;
                    self.push(code, std::iter::once(dest.clone()).chain(rest).collect());
                    Ok(dest)
                }
                _ => {
                    self.call(callee, args)?;
                    if let Some(number) = script_text(self.native, callee) {
                        // its text stands in the register its name says
                        let from = Arg::Int(number);
                        let Some(dest) = dest.filter(|dest| *dest != from) else { return Ok(from) };
                        if !self.is_text_register(Some(&dest)) {
                            return Err("this gives a text, and here a number is needed".into());
                        }
                        let code = self.code("str_store_string_reg")?;
                        self.push(code, vec![dest.clone(), from]);
                        return Ok(dest);
                    }
                    let Some(dest) = dest else { return Ok(Arg::Int(REG0)) };
                    self.push(self.native.codes.assign, vec![dest.clone(), Arg::Int(REG0)]);
                    Ok(dest)
                }
            },
            _ => self.atom(expr),
        }
    }

    /// `object.slots[n]`: whose slots, the object and the number.
    fn slot(&mut self, object: &Expr, slot: &Expr) -> Res<(String, Arg, Arg)> {
        let (value, kind) = self.object(object)?;
        let space = kind.as_deref().and_then(super::words::space_of_kind).ok_or(
            "whose slots are these? Say what it is: `troop(x).slots[n]`, `party(x).slots[n]`, `faction(x).slots[n]`",
        )?;
        let value = self.guard(value, slot);
        Ok((space.to_owned(), value, self.atom(slot)?))
    }

    /// `{center.name}` in a text: worked out just before the line, into registers Native leaves alone there.
    /// What the game fills in itself (`{s4}`, `{reg5}`, `{reg5?a:b}`, `{sir/madam}`) stays as it is.
    fn text(&mut self, text: &str) -> Res<String> {
        let mut out = String::new();
        let mut rest = text;
        while let Some(open) = rest.find('{') {
            let Some(len) = rest[open..].find('}') else { break };
            let inside = &rest[open + 1..open + len];
            out.push_str(&rest[..open]);
            // `{troop.player.type?woman:man}` chooses by a value
            let (inside, choice) = inside.split_at(inside.find('?').unwrap_or(inside.len()));
            // what follows the name may hold more braces of ours
            let after = &rest[open + 1 + inside.len()..];
            if let Some(reg) = self.registers.get(inside) {
                // a name that stands for a register is that register
                out.push_str(&format!("{{{}", super::tidy::written(*reg)));
                rest = after;
                continue;
            }
            let found = match syntax::parse_value(inside, self.native.atlas.speaks()) {
                Some(expr) => Some(self.own_value(&expr)?.into_owned()),
                None => None,
            };
            let found = found.filter(|expr| (!inside.contains('/') || inside.contains(" / ") || inside.contains(" /~ ")) && self.is_ours(expr) && inside.chars().all(|c| c.is_ascii_alphanumeric() || "_.(), +-*%/[]~".contains(c)));
            let Some(value) = found else {
                if !self.is_games(inside) {
                    return Err(self.not_known(inside));
                }
                if inside.contains("/~") {
                    // no division: `{man / woman}` is the game's own
                    out.push_str(&format!("{{{}", inside.replace("/~", "/")));
                    rest = after;
                    continue;
                }
                // the game's own; a choice may hold more of ours
                out.push('{');
                rest = &rest[open + 1..];
                continue;
            };
            let (value, real) = if self.fractions && !self.of_game {
                let (value, of) = self.real(&value, false)?;
                (value, of == real::Of::Real && choice.is_empty())
            } else {
                (value, false)
            };
            let value = if choice.is_empty() && !real { self.with_name(value, inside)? } else { value };
            rest = after;
            // `const Hi = 'x';` is shown as it reads
            let words = real || self.is_text(&value) || choice.is_empty() && self.strict() && self.holds_text(&value);
            if words && !choice.is_empty() {
                return Err(format!("`{{{inside}?…}}` chooses by a number, and `{inside}` is a text"));
            }
            let known = self.fills.iter().position(|fill| fill == inside);
            // what another text on the same screen shows stays as it is
            while known.is_none() && self.fills.len() < PLACES && self.is_shown_elsewhere(words) {
                self.fills.push(String::new());
            }
            if known.is_none() && (self.fills.iter().filter(|fill| !fill.is_empty()).count() >= FILLS || self.fills.len() >= PLACES) {
                // more than one line can fill in: what stands so far becomes one value, and its places are free again
                // (Native itself stores `{s1}…` into `s1`: it is filled in before it is stored)
                let code = self.code("str_store_string")?;
                self.push(code, vec![Arg::Int(FIRST_TEXT), Arg::Str(format!("@{out}"))]);
                self.fills = vec!["\n".to_owned()];
                out = format!("{{s{FIRST_TEXT}}}");
            }
            let at = known.unwrap_or(self.fills.len());
            let name = if words { format!("s{}", FIRST_TEXT + at as i64) } else { format!("reg{}", FIRST_NUMBER + at as i64) };
            out.push_str(&format!("{{{name}"));
            if known.is_some() {
                continue;
            }
            self.fills.push(inside.to_owned());
            if real {
                self.write_real(&value, at as i64)?;
                continue;
            }
            if words && let Expr::Call(callee, _) = &value
                && let Some(number) = script_text(self.native, callee)
                && !rest.contains('(')
                && !self.asks_a_script(rest)
            {
                // nothing after it asks another script: the text is read where it stands
                self.compute(&value, None)?;
                let len = out.len() - name.len();
                out.truncate(len);
                out.push_str(&format!("s{number}"));
            } else if words {
                let place = Arg::Int(FIRST_TEXT + at as i64);
                if self.is_told_text(&value) {
                    let value = self.atom(&value)?;
                    self.store(Some(Register::Text), place, value)?;
                } else if matches!(&value, Expr::Dot(object, word) if self.atom_is_plain(object, word)) {
                    let value = self.atom(&value)?;
                    self.store(Some(Register::Text), place, value)?;
                } else if self.holds_text(&value) {
                    let value = self.atom(&value)?;
                    let code = self.code("str_store_string")?;
                    self.push(code, vec![place, value]);
                } else {
                    self.compute(&value, Some(place))?;
                }
            } else {
                let place = Arg::Int(REG0 + FIRST_NUMBER + at as i64);
                if self.is_worked_out(&value) {
                    self.compute(&value, Some(place))?;
                } else {
                    let value = self.atom(&value)?;
                    self.push(self.native.codes.assign, vec![place, value]);
                }
            }
        }
        out.push_str(rest);
        Ok(out)
    }

    /// Does a `{someone.rank}` further on in the text run a script, which may write over what an earlier one left?
    fn asks_a_script(&self, rest: &str) -> bool {
        let inside = rest.split('{').skip(1).filter_map(|part| part.split(['}', '?']).next()).filter(|part| part.contains('.'));
        inside.filter_map(|part| syntax::parse_value(part, self.native.atlas.speaks())).any(|expr| {
            matches!(&expr, Expr::Dot(..)) && self.own_value(&expr).is_ok_and(|value| matches!(&*value, Expr::Call(callee, _) if matches!(&**callee, Expr::Name(name) if self.native.script_params(name).is_some())))
        })
    }

    /// Is what stands between braces a value of the game or the block, and not a mark the game itself reads?
    fn is_shown_elsewhere(&self, words: bool) -> bool {
        let at = self.fills.len() as i64;
        let place = if words { Reg::Text(FIRST_TEXT + at) } else { Reg::Number(FIRST_NUMBER + at) };
        self.exact.is_some_and(|exact| exact.avoid.contains(&place))
    }

    fn is_ours(&self, expr: &Expr) -> bool {
        match expr {
            Expr::Name(name) => self.register(name).is_none() && (self.is_set(name) || self.native.atlas.global(name).is_some() || self.native.constant(name).is_some()),
            Expr::Dot(..) | Expr::Call(..) | Expr::Slot(..) => true,
            // `{man / woman}` is the game's
            Expr::Bin("/", a, b) => [a, b].iter().all(|side| matches!(***side, Expr::Int(_)) || self.is_ours(side) || matches!(&***side, Expr::Name(name) if self.register(name).is_some())),
            Expr::Bin(..) => true,
            _ => false,
        }
    }

    /// Is what stands between braces something the game itself reads? Always, where nobody asked to be told.
    fn is_games(&self, inside: &str) -> bool {
        let Some(marks) = self.native.marks.as_ref().filter(|_| self.strict()) else { return true };
        let of_two = inside.split_once('/').is_some_and(|(_, other)| !other.trim().starts_with(|c: char| c.is_ascii_digit()));
        inside.trim().is_empty() || inside.starts_with('!') || of_two || inside == "playername" || inside != BARE_REG0 && register(inside).is_some() || marks.contains(inside)
    }

    /// Why nothing can stand for `{inside}`.
    fn not_known(&self, inside: &str) -> String {
        if inside.contains('/') {
            return format!("`{{{inside}}}`: whole numbers are divided with `div`");
        }
        let Some(Expr::Name(name)) = syntax::parse_value(inside, self.native.atlas.speaks()) else {
            return format!("`{{{inside}}}` is not a value; the player would read it as it stands");
        };
        if self.told.contains_key(&name) || self.numbers.contains(&name) {
            return format!("no line above gives `{name}` a value, so there is nothing to show for `{{{name}}}`");
        }
        let own = self.set.iter().chain(self.registers.keys()).chain(self.native.own_constants.keys()).map(String::as_str);
        let known = own.chain(self.native.atlas.globals.iter().map(|name| self.native.atlas.said_global(name))).filter(|name| !name.starts_with("uw_t"));
        let near = uw_nearest(&name, known).map(|near| crate::pascal::camel(&near, false));
        let name = crate::pascal::camel(&name, false);
        match near {
            Some(near) => format!("nothing is called `{name}` here, and the player would read `{{{name}}}`; did you mean `{{{near}}}`?"),
            None => format!("nothing is called `{name}` here, and the player would read `{{{name}}}`"),
        }
    }

    /// The one word of `game.` with all that is said in `name`, when only its `game.` or a part was left out.
    fn of_the_game(&self, name: &str) -> Option<&str> {
        let words = || self.native.words.plain_words("game");
        let parts: Vec<&str> = name.split('_').collect();
        let mut near = words().filter(|word| parts.len() > 1 && parts.iter().all(|part| word.split('_').any(|other| other == *part)));
        words().find(|word| *word == name).or_else(|| near.next().filter(|_| near.next().is_none()))
    }

    /// Is it a variable told to be a text? It holds the number of one.
    fn is_told_text(&self, value: &Expr) -> bool {
        matches!(value, Expr::Name(name) if self.register(name).is_none() && self.told.get(name).is_some_and(|kind| kind == "string"))
    }

    /// What a value surely is: a thing of the game, a `string` or an `integer`. A name alone only tells little.
    fn plainly(&self, value: &Expr) -> Option<String> {
        if self.fold(value).is_some() || matches!(value, Expr::Bin(..)) {
            return Some("integer".to_owned());
        }
        match value {
            Expr::Text(_) => Some("string".to_owned()),
            Expr::Name(name) if self.register(name).is_some() || self.native.atlas.global(name).is_some() => None,
            Expr::Name(name) if self.is_set(name) => match self.numbers.contains(name) {
                true => Some("integer".to_owned()),
                false => self.told.get(name).cloned(),
            },
            Expr::Name(name) => self.kind_of_value(self.native.own_constants.get(name)?),
            Expr::Dot(head, word) if self.atom_is_plain(head, word) => match &**head {
                Expr::Name(head) if head != "global" && head != "local" => Some(super::words::head_meant(head).to_owned()),
                _ => None,
            },
            Expr::Call(callee, args) => match &**callee {
                Expr::Name(kind) if args.len() == 1 && self.is_cast(kind) => Some(super::words::type_meant(kind).to_owned()),
                Expr::Name(run) if given::is_run(run) => given::run_kind(run)?.1.map(str::to_owned),
                Expr::Name(script) => self.native.returns.get(&script.to_lowercase()).cloned(),
                _ => None,
            },
            _ => None,
        }
    }

    /// `{Praven}` in a text is his name, not his number.
    fn with_name(&self, value: Expr, inside: &str) -> Res<Expr> {
        let plain = self.plainly(&value).filter(|kind| kind != "integer");
        let sure = plain.is_some();
        let guessed = || if let Expr::Name(name) = &value { self.kinds.get(name).filter(|_| self.is_set(name) && !self.numbers.contains(name)).cloned() } else { None };
        // the game's own variables say in their name what they hold: `{currentTown}`
        let games = || match &value {
            Expr::Name(name) if !self.is_set(name) && !self.numbers.contains(name) && self.native.atlas.global(name).is_some() => kind_of_name(name).map(str::to_owned),
            _ => None,
        };
        let Some(kind) = plain.or_else(guessed).or_else(games).filter(|kind| kind != "string") else { return Ok(value) };
        if !matches!(self.member_there(Some(&kind), "name", Role::Get, 0), Ok(Member::Word(word)) if word.subject == kind) {
            return if sure && self.strict() { Err(format!("`{{{inside}}}` is a {}, and the game knows no name to show for one", said_kind(&kind))) } else { Ok(value) };
        }
        let value = if matches!(value, Expr::Name(_)) { Expr::Call(Box::new(Expr::Name(kind)), vec![(None, value)]) } else { value };
        Ok(Expr::Dot(Box::new(value), "name".to_owned()))
    }

    /// Is the value the number of a text of the game, or one worked out from it: `NoString + 2`?
    fn holds_text(&self, value: &Expr) -> bool {
        // `'a' + 'b'` is no text
        let counts = |value: &Expr| !matches!(value, Expr::Text(_)) && self.holds_text(value);
        match value {
            Expr::Text(_) => true,
            Expr::Name(name) if self.register(name).is_some() => false,
            Expr::Name(name) if self.is_set(name) => self.text_numbers.contains(name),
            Expr::Name(name) => self.is_text_constant(name),
            Expr::Dot(head, word) => matches!(&**head, Expr::Name(head) if super::words::head_meant(head) == "string") && self.atom_is_plain(head, word),
            // how far two of them are apart is a number
            Expr::Bin("+", a, b) => counts(a) || counts(b),
            Expr::Bin("-", a, b) => counts(a) && !self.holds_text(b),
            _ => false,
        }
    }

    /// `const Hi = 'x';`
    fn is_text_constant(&self, name: &str) -> bool {
        !self.is_set(name) && self.register(name).is_none() && self.native.atlas.global(name).is_none() && matches!(self.native.constant(name), Some(Arg::Str(value)) if value.starts_with('@') || value.starts_with("str_"))
    }

    /// Does the value go into a text register?
    fn is_text(&self, value: &Expr) -> bool {
        self.is_told_text(value) || matches!(value, Expr::Call(callee, _) if script_text(self.native, callee).is_some()) || self.is_made_by(value, |op| op.starts_with("str_store"))
    }

    /// Is the value a position: `agent(x).position`, `(10, 20)`, another position's name?
    fn is_position(&self, value: &Expr) -> bool {
        match value {
            Expr::List(items) => (2..=3).contains(&items.len()),
            Expr::Name(name) => matches!(self.register(name), Some((Register::Position, _))),
            value => self.is_made_by(value, super::tidy::makes_position),
        }
    }

    fn is_made_by(&self, value: &Expr, by: impl Fn(&str) -> bool) -> bool {
        let (object, word, given) = match value {
            Expr::Dot(object, word) => (object, word, 0),
            Expr::Call(callee, args) => match &**callee {
                Expr::Dot(object, word) => (object, word, args.len()),
                Expr::Name(name) if name == own::PLACE_IN => return by("copy_position"),
                _ => return false,
            },
            _ => return false,
        };
        if let Expr::Name(head) = &**object {
            if head == "string" && self.atom_is_plain(object, word) {
                return by("str_store_string");
            }
            if let Some(found) = self.native.words.plain_word(head, word, Role::Get, given) {
                return by(&found.op);
            }
        }
        let kind = self.kind(object);
        matches!(self.member_there(kind.as_deref(), word, Role::Get, given), Ok(Member::Word(word)) if by(&word.op))
    }

    /// Does the value take an operation of its own, so that it can go straight where it is wanted?
    fn is_worked_out(&self, value: &Expr) -> bool {
        if self.fold(value).is_some() {
            return false;
        }
        match value {
            Expr::Bin(..) | Expr::Slot(..) => true,
            Expr::Dot(object, word) => !self.atom_is_plain(object, word),
            Expr::Call(callee, _) => !matches!(&**callee, Expr::Name(name) if name == "kit" || self.is_cast(name)),
            _ => false,
        }
    }

    /// Reads `object.word`.
    fn get(&mut self, object: &Expr, word: &str, args: &[(Option<String>, Expr)], dest: Option<Arg>) -> Res<Arg> {
        if let Expr::Name(head) = object {
            if let Some(found) = self.native.words.plain_word(head, word, Role::Get, args.len()) {
                let given = self.labelled(found.given().map(str::to_owned).collect(), args)?;
                let dest = self.dest_of(found, word, dest)?;
                self.emit(found, Some(dest.clone()), None, None, given)?;
                return Ok(dest);
            }
        }
        let (value, kind) = self.object_before(object, word)?;
        match self.member(kind.as_deref(), word, Role::Get, args.len())? {
            Member::Word(found) => {
                if found.op.starts_with("str_store") && !self.is_text_register(dest.as_ref()) {
                    return Err(format!("`.{word}` is a text: store it in a text register first (`s5 = …`)"));
                }
                let given = self.labelled(found.given().map(str::to_owned).collect(), args)?;
                let dest = self.dest_of(found, word, dest)?;
                self.emit(found, Some(dest.clone()), Some(value), None, given)?;
                Ok(dest)
            }
            Member::Slot { space, slot } => {
                let dest = dest.unwrap_or_else(|| self.temp());
                let code = self.code(&format!("{space}_get_slot"))?;
                self.push(code, vec![dest.clone(), value, slot]);
                Ok(dest)
            }
            Member::Able(able) => {
                let dest = dest.unwrap_or_else(|| self.temp());
                self.ask_able(&able, value, dest.clone())?;
                Ok(dest)
            }
        }
    }

    fn free_position(&mut self) -> Arg {
        self.places += 1;
        Arg::Int(FREE_POSITIONS[(self.places - 1) % FREE_POSITIONS.len()])
    }

    /// `ship.position.move(0, 1, 0)`, `camp.x := 5`: what was changed is a copy, so it goes back where it came from.
    fn put_back(&mut self, object: &Expr, at: &Arg) -> Res<()> {
        let Arg::Int(n) = at else { return Ok(()) };
        let changed = Expr::Name(format!("pos{n}"));
        match object {
            Expr::Call(callee, args) if matches!(&**callee, Expr::Name(name) if name == own::PLACE_IN) => {
                let packed = Expr::Call(Box::new(Expr::Name(own::INTO_PLACE.to_owned())), vec![(None, changed)]);
                self.set(&args[0].1, &packed)
            }
            Expr::Dot(..) if self.strict() => {
                let mark = self.ops.len();
                self.set(object, &changed).map_err(|_| {
                    self.ops.truncate(mark);
                    "this changes a copy of the position and nothing else; keep it in a variable first: `var p: Position := …;`".to_owned()
                })
            }
            _ => Ok(()),
        }
    }

    /// Where a word's answer goes: a position only fits a position register.
    fn dest_of(&mut self, found: &Word, word: &str, dest: Option<Arg>) -> Res<Arg> {
        if !super::tidy::makes_position(&found.op) || found.parts.first() != Some(&Part::Dest) {
            return Ok(dest.unwrap_or_else(|| self.temp()));
        }
        match dest {
            Some(Arg::Int(n)) if n < REG0 => Ok(Arg::Int(n)),
            None => Ok(self.free_position()),
            Some(_) => Err(format!("`.{word}` is a position, and only a name of this block's own can keep one; elsewhere keep its `.x` and `.y`")),
        }
    }

    /// A text register is a small plain number in the kit; every other place is a name or a big one.
    fn is_text_register(&self, place: Option<&Arg>) -> bool {
        matches!(place, Some(Arg::Int(n)) if *n < REG0)
    }

    /// The operations of a word that stands for several.
    fn emit_made(&mut self, word: &Word, steps: &'static str, dest: Option<Arg>, object: Option<Arg>, value: Option<Arg>, given: Vec<Arg>) -> Res<()> {
        let names: Vec<&str> = word.given().collect();
        if given.len() > names.len() {
            return Err(format!("`{}` takes fewer values", word.word));
        }
        let mut own: HashMap<&str, Arg> = HashMap::new();
        for (sign, op, args) in super::words::made_steps(steps) {
            let mut all = Vec::with_capacity(args.len());
            for arg in args {
                let (name, tenth) = arg.strip_suffix("/10").map_or((arg, false), |name| (name, true));
                let found = match name {
                    "d" => dest.clone(),
                    "o" => object.clone(),
                    "v" => value.clone(),
                    "reg0" => Some(Arg::Int(REG0)),
                    _ if let Some(at) = names.iter().position(|other| *other == name) => given.get(at).cloned(),
                    _ if let Ok(n) = name.parse() => Some(Arg::Int(n)),
                    _ if let Some(constant) = self.native.constant(name) => Some(constant),
                    _ => Some(match own.get(name) {
                        Some(temp) => temp.clone(),
                        None => own.entry(name).or_insert(self.temp()).clone(),
                    }),
                };
                let found = found.ok_or_else(|| format!("`{}` needs {} values: {}", crate::pascal::camel(&word.word, false), names.len(), said_values(&names)))?;
                all.push(match found {
                    Arg::Int(n) if tenth => Arg::Int(n / 10),
                    found if tenth => {
                        let temp = self.temp();
                        let div = self.code("store_div")?;
                        self.push(div, vec![temp.clone(), found, Arg::Int(10)]);
                        temp
                    }
                    found => found,
                });
            }
            if sign == "?" && all.last() == Some(&Arg::Int(0)) {
                continue;
            }
            let code = self.code(op)? | if sign == "!" { self.native.codes.neg } else { 0 };
            self.push(code, all);
        }
        Ok(())
    }

    fn emit(&mut self, word: &Word, dest: Option<Arg>, object: Option<Arg>, value: Option<Arg>, given: Vec<Arg>) -> Res<()> {
        if let Some(steps) = word.made {
            return self.emit_made(word, steps, dest, object, value, given);
        }
        let mut given = given.into_iter();
        let mut args = Vec::with_capacity(word.parts.len());
        for part in &word.parts {
            let arg = match part {
                Part::Dest => dest.clone(),
                Part::Object => object.clone(),
                Part::Value => value.clone(),
                // the kit's optional operands stand last
                Part::Given(_) => match given.next() {
                    Some(arg) => Some(arg),
                    None => break,
                },
            };
            args.push(arg.ok_or_else(|| format!("`{}` needs more than this", word.word))?);
        }
        if given.next().is_some() {
            return Err(format!("`{}` takes fewer values", word.word));
        }
        let code = self.code(&word.op)?;
        self.push(code, args);
        Ok(())
    }

    /// The values between the parentheses, put where their names say.
    fn labelled(&mut self, names: Vec<String>, args: &[(Option<String>, Expr)]) -> Res<Vec<Arg>> {
        if self.strict() {
            for (name, (label, arg)) in names.iter().zip(args) {
                let got = if label.is_none() && matches!(name.as_str(), "string" | "string_id" | "string_no") { self.plainly(arg) } else { None };
                // the game's own code says -1 for no text
                if let Some(got) = got.filter(|got| got != "string" && !matches!(arg, Expr::Int(-1)) && !matches!(arg, Expr::Bin("-", none, one) if matches!((&**none, &**one), (Expr::Int(0), Expr::Int(1))))) {
                    return Err(format!("a text belongs here, and this is a {}; to show it write it into one: `'{{…}}'`", said_kind(&got)));
                }
            }
        }
        self.placed(names, args)
    }

    fn placed(&mut self, names: Vec<String>, args: &[(Option<String>, Expr)]) -> Res<Vec<Arg>> {
        let mut places: Vec<Option<&Expr>> = Vec::new();
        for (i, (label, arg)) in args.iter().enumerate() {
            let at = match label {
                None => (i..).find(|at| places.get(*at).is_none_or(Option::is_none)).unwrap_or(i),
                Some(label) if names.get(i) == Some(label) => i,
                Some(label) => names.iter().position(|name| name == label).ok_or_else(|| {
                    if names.is_empty() {
                        format!("nothing here is called `{label}`")
                    } else {
                        format!("nothing here is called `{label}`; the names are {}", names.join(", "))
                    }
                })?,
            };
            if places.len() <= at {
                places.resize(at + 1, None);
            }
            if places[at].replace(arg).is_some() {
                return Err(format!("`{}` is given twice", names.get(at).map_or("a value", String::as_str)));
            }
        }
        let mut out: Vec<Arg> = Vec::new();
        for (i, arg) in places.iter().enumerate() {
            let arg = arg.ok_or_else(|| format!("`{}` is missing", names.get(i).map_or("a value", String::as_str)))?;
            for earlier in 0..out.len() {
                out[earlier] = self.guard(out[earlier].clone(), arg);
            }
            out.push(match names.get(i).and_then(|name| self.constant_meant(name, arg)) {
                Some(constant) => constant,
                None => self.atom(arg)?,
            });
        }
        Ok(out)
    }

    /// `team.giveOrder(infantry, follow)`: a name nothing else has is one of what is asked for there.
    fn constant_meant(&self, asked: &str, value: &Expr) -> Option<Arg> {
        let Expr::Name(name) = value else { return None };
        let family = super::words::FAMILIES.iter().find(|(part, _)| *part == asked)?.1;
        let known = self.is_set(name) || self.told.contains_key(name) || self.numbers.contains(name) || self.name(name).is_ok();
        if known { None } else { self.native.constant(&format!("{family}{name}")) }
    }

    /// The operands of an operation called by its own name, the first `skip` aside.
    fn given(&mut self, op: &str, skip: usize, args: &[(Option<String>, Expr)]) -> Res<Vec<Arg>> {
        // `cast_ray(thing, there, eyes)`: what it fills may have no value yet
        if op == "cast_ray"
            && let Some((_, Expr::Name(there))) = args.first()
            && self.told.get(there).is_some_and(|kind| kind == "pos")
            && self.register(there).is_none()
        {
            self.new_text(there, &Expr::List(vec![Expr::Int(0), Expr::Int(0)]))?;
        }
        let names = self.native.words.params.get(op).map(|names| names.iter().skip(skip).cloned().collect());
        self.labelled(names.unwrap_or_default(), args)
    }

    // ---- statements ----------------------------------------------------------------------------------

    fn set(&mut self, place: &Expr, value: &Expr) -> Res<()> {
        if let Expr::Slot(object, slot) = place {
            let (space, object, slot) = self.slot(object, slot)?;
            let (object, slot) = (self.guard(object, value), self.guard(slot, value));
            let value = self.atom(value)?;
            let code = self.code(&format!("{space}_set_slot"))?;
            self.push(code, vec![object, slot, value]);
            return Ok(());
        }
        if let Expr::Dot(object, word) = place {
            if !matches!(&**object, Expr::Name(head) if head == "global" || head == "local") {
                return self.set_member(object, word, value);
            }
        }
        if let Expr::Call(callee, args) = place
            && let Expr::Dot(object, word) = &**callee
        {
            return self.set_between(object, word, args, value);
        }
        if let Expr::Name(name) = place {
            self.new_text(name, value)?;
        }
        if self.strict()
            && let Expr::Name(name) = place
            && matches!(self.register(name), Some((Register::Text, _)))
            && !self.is_text(value)
            && !self.holds_text(value)
            && (self.is_worked_out(value) || self.plainly(value).is_some_and(|kind| kind != "string"))
        {
            self.judged = true;
            return Err(format!("a text is kept here, and this is a number: write it into a text, `'{}'`", answers::quoted(&self.shown_value(None))));
        }
        // the value first: `x = x + 1` reads the old one, and a name is not set by its own line
        let kind = self.kind(value);
        let fresh = matches!(place, Expr::Name(name) if !self.is_set(name));
        let dest = self.place(place)?;
        if let (true, Expr::Name(name)) = (fresh, place) {
            self.set.remove(name);
        }
        let register = match place {
            Expr::Name(name) => self.register(name).map(|(kind, _)| kind),
            _ => None,
        };
        let holds_text = self.holds_text(value);
        match value {
            // `words := n + firstName`: the number of the text is worked out first
            Expr::Bin(..) if holds_text && register == Some(Register::Text) && self.strict() => {
                let value = self.compute(value, None)?;
                self.store(register, dest, value)?;
            }
            Expr::Slot(..) => drop(self.compute(value, Some(dest))?),
            Expr::Bin(..) if self.fold(value).is_none() => drop(self.compute(value, Some(dest))?),
            Expr::Call(callee, _) if !matches!(&**callee, Expr::Name(name) if name == "kit" || self.is_cast(name)) => {
                self.compute(value, Some(dest))?;
            }
            Expr::Dot(object, word) if self.atom_is_plain(object, word) => {
                let value = self.atom(value)?;
                self.store(register, dest, value)?;
            }
            Expr::Dot(..) => drop(self.compute(value, Some(dest))?),
            Expr::Name(name) if register == Some(Register::Text) && matches!(self.register(name), Some((Register::Text, _))) => {
                let value = self.atom(value)?;
                let code = self.code("str_store_string_reg")?;
                self.push(code, vec![dest, value]);
            }
            _ => {
                let value = self.atom(value)?;
                self.store(register, dest, value)?;
            }
        }
        if let Expr::Name(name) = place {
            if register.is_none() && self.native.atlas.global(name).is_none() {
                self.set.insert(name.clone());
                if holds_text { self.text_numbers.insert(name.clone()) } else { self.text_numbers.remove(name) };
                match kind {
                    Some(kind) => self.kinds.insert(name.clone(), kind),
                    None => self.kinds.remove(name),
                };
            }
        }
        Ok(())
    }

    /// Is `object.word` an operand by itself (`troop.player`, `global.gold`)?
    fn atom_is_plain(&self, object: &Expr, word: &str) -> bool {
        let Expr::Name(head) = object else { return false };
        matches!(head.as_str(), "global" | "local")
            || (self.native.words.plain_word(head, word, Role::Get, 0).is_none() && self.reference(head, word).is_some())
    }

    fn store(&mut self, register: Option<Register>, dest: Arg, value: Arg) -> Res<()> {
        let code = match register {
            Some(Register::Text) => self.code("str_store_string")?,
            Some(Register::Position) => self.code("copy_position")?,
            _ => self.native.codes.assign,
        };
        self.push(code, vec![dest, value]);
        Ok(())
    }

    fn set_member(&mut self, object: &Expr, word: &str, value: &Expr) -> Res<()> {
        if let Expr::Name(head) = object {
            if let Some(found) = self.native.words.plain_word(head, word, Role::Set, 0) {
                let value = self.atom(value)?;
                return self.emit(found, None, None, Some(value), Vec::new());
            }
        }
        let (target, kind) = self.object_before(object, word)?;
        let target = self.guard(target, value);
        let member = self.member(kind.as_deref(), word, Role::Set, 0)?;
        if self.strict() && matches!(value, Expr::Text(_)) {
            // the kit calls what takes a text `string_id`, `name` …
            let texts = |names: &[String]| names.iter().any(|name| ["str", "text", "name", "msg", "message", "url"].iter().any(|part| name.contains(part)));
            let takes = match &member {
                Member::Word(found) => found.op.contains("str") || found.op.contains("name") || found.op.contains("text") || self.native.words.params.get(&found.op).is_none_or(|names| texts(names)),
                Member::Slot { .. } => true,
                Member::Able(_) => false,
            };
            if !takes {
                return Err(format!("`.{}` is a number, and this is a text", crate::pascal::camel(word, false)));
            }
        }
        let value = self.atom(value)?;
        match member {
            Member::Word(found) => {
                self.emit(found, None, Some(target.clone()), Some(value), Vec::new())?;
                if found.subject == "pos" && kind.as_deref() == Some("pos") { self.put_back(object, &target) } else { Ok(()) }
            }
            Member::Slot { space, slot } => {
                let code = self.code(&format!("{space}_set_slot"))?;
                self.push(code, vec![target, slot, value]);
                Ok(())
            }
            Member::Able(able) => self.set_able(&able, target, value),
        }
    }

    /// `Swadia.relation(Vaegirs) := 40`: what is asked with a value is given with it, where the kit has the operation for it.
    fn set_between(&mut self, object: &Expr, word: &str, args: &[(Option<String>, Expr)], value: &Expr) -> Res<()> {
        let (target, kind) = self.object_before(object, word)?;
        if word == "slot" && self.strict() {
            return Err("a numbered place is written in brackets: `Wolves[50] := 3;`, but a field of your own needs no number: `record Party; … end;`".to_owned());
        }
        let asked = matches!(self.member_there(kind.as_deref(), word, Role::Get, args.len()), Ok(Member::Word(_)));
        let code = self.code(&format!("set_{word}")).map_err(|_| format!("`.{word}(…)` is only asked for; the game has no way to set it"))?;
        if !asked {
            return Err("nothing can be stored here".to_owned());
        }
        let mut all = vec![self.guard(target, value)];
        for (_, arg) in args {
            let arg = self.atom(arg)?;
            all.push(self.guard(arg, value));
        }
        all.push(self.atom(value)?);
        self.push(code, all);
        Ok(())
    }

    fn change(&mut self, sign: &str, place: &Expr, value: &Expr) -> Res<()> {
        let op = match sign {
            "+" => "val_add",
            "-" => "val_sub",
            "*" => "val_mul",
            "/" => "val_div",
            _ => "val_mod",
        };
        let code = self.code(op)?;
        match place {
            Expr::Slot(object, slot) => {
                let (space, object, slot) = self.slot(object, slot)?;
                let now = self.temp();
                let get = self.code(&format!("{space}_get_slot"))?;
                self.push(get, vec![now.clone(), object.clone(), slot.clone()]);
                let value = self.atom(value)?;
                self.push(code, vec![now.clone(), value]);
                let set = self.code(&format!("{space}_set_slot"))?;
                self.push(set, vec![object, slot, now]);
                Ok(())
            }
            Expr::Call(..) => {
                let now = self.compute(place, None)?;
                let value = self.atom(value)?;
                self.push(code, vec![now.clone(), value]);
                let Arg::Str(now) = now else { return Err("this cannot be changed in place".to_owned()) };
                self.set(place, &Expr::Name(now[1..].to_owned()))
            }
            Expr::Dot(object, word) if !self.atom_is_plain(object, word) => {
                let now = self.compute(place, None)?;
                let value = self.atom(value)?;
                self.push(code, vec![now.clone(), value]);
                let Arg::Str(now) = now else { return Err("this cannot be changed in place".to_owned()) };
                self.set_member(object, word, &Expr::Name(now[1..].to_owned()))
            }
            _ => {
                let now = self.atom(place)?;
                if matches!(&now, Arg::Int(n) if *n < REG0) {
                    return Err("only a number can be changed like this".to_owned());
                }
                let value = self.atom(value)?;
                self.push(code, vec![now, value]);
                Ok(())
            }
        }
    }

    /// Are these the values a procedure asks for: as many, and none of a kind that is plainly another? The game's own
    /// may be called the way the game itself calls them.
    fn fits(&self, script: &str, params: &[String], args: &[(Option<String>, Expr)]) -> Res<()> {
        if !self.strict() {
            return Ok(());
        }
        let key = script.to_lowercase();
        let kinds = self.native.script_kinds.get(&key).map(Vec::as_slice).unwrap_or(&[]);
        let kind = |n: usize| kinds.get(n).and_then(Option::as_deref);
        let called = || crate::pascal::camel(super::text_answer(script).filter(|_| self.native.text_of(script).is_some()).map_or(script, |(name, _)| name), true);
        if args.len() != params.len() && !self.native.calls.get(&key).is_some_and(|known| known.contains(&args.len())) {
            let all: Vec<String> = params.iter().enumerate().map(|(n, name)| format!("{}{}{}", crate::pascal::camel(name, false), kind(n).map(|kind| format!(": {}", said_type(kind))).unwrap_or_default(), self.native.left_out(script, name))).collect();
            let takes = match params.len() {
                0 => "nothing between its parentheses".to_owned(),
                n => {
                    let needs = self.native.needs(script).unwrap_or(n);
                    let many = match (needs, n) {
                        (1, 1) => "one value".to_owned(),
                        (needs, n) if needs == n => format!("{n} values"),
                        (needs, n) => format!("{needs} to {n} values"),
                    };
                    format!("{many} ({})", all.join("; "))
                }
            };
            return Err(format!("`{}` takes {takes}, and here {} given", called(), if args.len() == 1 { "1 is".to_owned() } else { format!("{} are", args.len()) }));
        }
        for (n, (label, arg)) in args.iter().enumerate() {
            let n = label.as_ref().and_then(|label| params.iter().position(|name| name == label)).unwrap_or(n);
            let (Some(told), Some(got)) = (kind(n), self.plainly(Self::unmarked(arg).0)) else { continue };
            let want = match told {
                "integer" | "number" | "boolean" => "integer",
                "text" => "string",
                told => super::words::type_meant(told),
            };
            // a thing is a number to the game, and `-1` is nobody
            if got == want || is_called(want) || want == "integer" && got != "string" || got == "integer" && want != "string" {
                continue;
            }
            return Err(format!("`{}` of `{}` is a {}, and this is a {}", crate::pascal::camel(&params[n], false), called(), said_type(told), said_kind(&got)));
        }
        Ok(())
    }

    fn call(&mut self, callee: &Expr, args: &[(Option<String>, Expr)]) -> Res<()> {
        let name = match callee {
            Expr::Name(name) => name,
            Expr::Dot(head, name) if is_script_head(head) => name,
            _ => return Err("this is not something that can be called".to_owned()),
        };
        if given::is_run(name) {
            let given = self.placed(Vec::new(), args)?;
            self.push(self.native.codes.call_script, given);
            return Ok(());
        }
        let Some(params) = self.native.script_params(name) else {
            let known = self
                .native
                .scripts
                .keys()
                .map(String::as_str)
                .chain(self.native.atlas.ops.iter().map(|op| op.name.as_str()));
            if matches!(name.as_str(), "print" | "println" | "writeln" | "write" | "show" | "echo" | "log" | "display" | "messege" | "mesage" | "massage") {
                return Err("a text is shown with `message('…');`".to_owned());
            }
            if name == "wait" {
                return Err("say how long: `wait 3 seconds;`".to_owned());
            }
            if name == "entry" {
                return Err("the place of an entry point is `entryPoint.position(5)`".to_owned());
            }
            return Err(match uw_nearest(name, known) {
                Some(near) => format!("there is no script called `{name}`; did you mean `{near}`?"),
                None => format!("there is no script called `{name}`"),
            });
        };
        self.fits(name, params, args)?;
        let mut backs = Vec::new();
        let mut plain = Vec::with_capacity(args.len());
        for (n, (label, arg)) in args.iter().enumerate() {
            let (value, back) = Self::unmarked(arg);
            let Some(back) = back else {
                plain.push((label.clone(), value.clone()));
                continue;
            };
            backs.extend(label.clone().or_else(|| params.get(n).cloned()).map(|name| (name, back)));
            plain.push((label.clone(), self.before_it(value)));
        }
        let given = self.placed(params.to_vec(), &plain)?;
        let script = Arg::Str(format!("script_{name}"));
        self.settle_backs(&backs)?;
        self.push(self.native.codes.call_script, std::iter::once(script).chain(given).collect());
        self.take_back(name, &backs)
    }

    fn run(&mut self, expr: &Expr) -> Res<()> {
        // `ChooseTown;`: a procedure that takes nothing is run by its name
        if let Expr::Name(name) = expr
            && !self.is_set(name)
            && self.native.script_params(name).is_some_and(<[String]>::is_empty)
        {
            return self.call(expr, &[]);
        }
        // so is what a thing can do: `BankBook.start;`
        if let Expr::Dot(..) = expr {
            let called = Expr::Call(Box::new(expr.clone()), Vec::new());
            return self.run(&called).map_err(|why| match why {
                why if why.starts_with("say whose") || why.contains("` has no `.") || why.starts_with("this line does nothing") => why,
                _ => "this line does nothing: a call needs `()`".to_owned(),
            });
        }
        let Expr::Call(callee, args) = expr else {
            return Err(match expr {
                Expr::Name(name) if name == "wait" && !self.is_set(name) => "say how long: `wait 3 seconds;`",
                _ => "this line does nothing: a call needs `()`",
            }
            .to_owned());
        };
        match &**callee {
            Expr::Name(name) if name == "neg" || name == "this_or_next" => {
                let [(None, inner)] = args.as_slice() else { return Err(format!("`{name}` takes one operation")) };
                let before = self.ops.len();
                self.run(inner)?;
                if self.ops.len() != before + 1 {
                    return Err(format!("`{name}` takes one operation"));
                }
                let flag = if name == "neg" { self.native.codes.neg } else { self.native.codes.next };
                self.ops[before].code |= flag;
                Ok(())
            }
            Expr::Name(name) if self.native.atlas.op(name).is_some() => {
                let op = self.native.atlas.op(name).expect("just found");
                let mut first = None;
                let mut rest = args.as_slice();
                // the place an operation answers into may be a name nothing has set yet
                if let (true, Some(((None, place @ (Expr::Name(_) | Expr::Dot(..))), tail))) = (op.lhs, args.split_first()) {
                    first = Some(self.place(place)?);
                    rest = tail;
                }
                let given = self.given(name, usize::from(first.is_some()), rest)?;
                self.push(op.code, first.into_iter().chain(given).collect());
                Ok(())
            }
            Expr::Dot(object, word) if !is_script_head(object) => {
                if let Expr::Name(head) = &**object {
                    // `message('It is gone.', red)`
                    if let ("display", [text, (None, Expr::Name(color))]) = (head.as_str(), args.as_slice())
                        && self.name(color).is_err()
                        && let Some((_, color)) = crate::pascal::screens::COLORS.iter().find(|(name, _)| name == color)
                    {
                        let args = vec![text.clone(), (None, Expr::Int(i64::from(*color)))];
                        return self.run(&Expr::Call(callee.clone(), args));
                    }
                    if let Some(found) = self.native.words.plain_word(head, word, Role::Run, args.len()) {
                        let given = self.labelled(found.given().map(str::to_owned).collect(), args)?;
                        return self.emit(found, None, None, None, given);
                    }
                }
                let (target, kind) = self.object_before(object, word)?;
                let Member::Word(found) = self.member(kind.as_deref(), word, Role::Run, args.len())? else {
                    return Err(format!("`.{word}` is not something to do"));
                };
                // `Player.gold;`: gold is a value of a troop, and only another kind of thing has an action of that name
                if let (true, Some(kind)) = (self.strict(), kind.as_deref())
                    && found.subject != kind
                    && [Role::Get, Role::Set].iter().any(|role| self.member_there(Some(kind), word, *role, 0).is_ok_and(|member| !matches!(member, Member::Word(other) if other.subject != kind)))
                {
                    return Err(format!("this line does nothing: `.{}` is a value; give it one with `:=`", crate::pascal::camel(word, false)));
                }
                let given = self.labelled(found.given().map(str::to_owned).collect(), args)?;
                self.emit(found, None, Some(target.clone()), None, given)?;
                if found.subject == "pos" && kind.as_deref() == Some("pos") { self.put_back(object, &target) } else { Ok(()) }
            }
            _ => self.call(callee, args),
        }
    }

    // ---- conditions ----------------------------------------------------------------------------------

    /// Goes on only when `cond` holds.
    pub fn cond(&mut self, cond: &Cond) -> Res<()> {
        match cond {
            Cond::In(value, Expr::List(items)) => self.cond(&one_of(value, items)?),
            Cond::And(parts) => parts.iter().try_for_each(|part| self.cond(part)),
            Cond::Not(inner) => match &**inner {
                Cond::Test(Expr::Call(callee, args)) if is_has(callee) => self.has(args, true),
                Cond::Not(twice) => self.cond(twice),
                Cond::In(value, Expr::List(items)) => self.cond(&Cond::Not(Box::new(one_of(value, items)?))),
                Cond::And(parts) => self.cond(&Cond::Or(parts.iter().map(negated).collect())),
                Cond::Or(parts) => self.cond(&Cond::And(parts.iter().map(negated).collect())),
                other if self.is_script_test(other) => self.by_flag(&Cond::Not(Box::new(other.clone()))),
                other => self.one(other, true),
            },
            Cond::Or(parts) => {
                let mut flat = Vec::new();
                flatten(parts, &mut flat);
                if flat.iter().any(|part| !self.is_one_test(part)) {
                    return self.by_flag(cond);
                }
                let mut tests = Vec::new();
                for part in &flat {
                    self.cond(part)?;
                    tests.extend(self.ops.pop());
                }
                let last = tests.len() - 1;
                for (i, mut test) in tests.into_iter().enumerate() {
                    if i < last {
                        test.code |= self.native.codes.next;
                    }
                    self.ops.push(test);
                }
                Ok(())
            }
            Cond::Test(expr) if self.is_script_test(cond) => {
                let Expr::Call(callee, args) = expr else { unreachable!("is_script_test looked") };
                if is_has(callee) {
                    return self.has(args, false);
                }
                self.call(callee, args)
            }
            other => self.one(other, false),
        }
    }

    /// A condition one `this_or_next` chain cannot hold: worked out into a flag first.
    fn by_flag(&mut self, cond: &Cond) -> Res<()> {
        let flag = self.temp();
        let (codes, no, yes) = (&self.native.codes, Arg::Int(0), Arg::Int(1));
        let (cond, parts) = match cond {
            Cond::Not(inner) => (Some(&**inner), Vec::new()),
            Cond::Or(parts) => (None, parts.clone()),
            other => (Some(other), Vec::new()),
        };
        let (start, found) = if cond.is_some() { (yes, no) } else { (no, yes.clone()) };
        self.push(codes.assign, vec![flag.clone(), start]);
        self.push(codes.try_begin, Vec::new());
        for (i, part) in cond.into_iter().chain(&parts).enumerate() {
            if i > 0 {
                self.push(codes.else_try, Vec::new());
            }
            self.cond(part)?;
            self.push(codes.assign, vec![flag.clone(), found.clone()]);
        }
        self.push(codes.try_end, Vec::new());
        self.push(codes.eq, vec![flag, Arg::Int(1)]);
        Ok(())
    }

    fn is_script_test(&self, cond: &Cond) -> bool {
        let Cond::Test(Expr::Call(callee, _)) = cond else { return false };
        match &**callee {
            Expr::Name(name) => self.native.atlas.op(name).is_none() && !matches!(name.as_str(), "neg" | "this_or_next"),
            Expr::Dot(head, _) => is_script_head(head),
            _ => false,
        }
    }

    /// Goes on with the next one of a loop when `cond` holds.
    pub fn skip_if(&mut self, cond: &Cond) -> Res<()> {
        self.cond(&negated(cond))
    }

    fn is_one_test(&self, cond: &Cond) -> bool {
        match cond {
            Cond::In(_, Expr::List(_)) => false,
            Cond::Compare(..) | Cond::In(..) => true,
            Cond::Test(_) => !self.is_script_test(cond),
            Cond::Not(inner) => !matches!(&**inner, Cond::And(_) | Cond::Or(_)) && self.is_one_test(inner),
            Cond::And(_) | Cond::Or(_) => false,
        }
    }

    fn one(&mut self, cond: &Cond, negate: bool) -> Res<()> {
        let codes = &self.native.codes;
        let neg = |on: bool| if on != negate { codes.neg } else { 0 };
        if let Cond::Test(expr) = cond
            && let Some(op) = self.truth(expr, negate)?
        {
            self.ops.push(op);
            return Ok(());
        }
        match cond {
            Cond::Compare(sign, left, right) => {
                let (slot_op, code, flip) = match *sign {
                    "==" => (Some("eq"), codes.eq, false),
                    "!=" => (Some("eq"), codes.eq, true),
                    ">=" => (Some("ge"), codes.ge, false),
                    "<" => (Some("ge"), codes.ge, true),
                    ">" => (None, codes.gt, false),
                    _ => (None, codes.gt, true),
                };
                if let (Expr::Dot(object, word), Some(slot_op)) = (left, slot_op) {
                    if !self.atom_is_plain(object, word) && !self.is_plain_get(object, word) {
                        let (target, kind) = self.object(object)?;
                        if let Member::Slot { space, slot } = self.member(kind.as_deref(), word, Role::Get, 0)? {
                            let target = self.guard(target, right);
                            let right = self.atom(right)?;
                            let code = self.code(&format!("{space}_slot_{slot_op}"))?;
                            self.push(code | neg(flip), vec![target, slot, right]);
                            return Ok(());
                        }
                    }
                }
                if let (Expr::Slot(object, slot), Some(slot_op)) = (left, slot_op) {
                    let (space, object, slot) = self.slot(object, slot)?;
                    let (object, slot) = (self.guard(object, right), self.guard(slot, right));
                    let right = self.atom(right)?;
                    let code = self.code(&format!("{space}_slot_{slot_op}"))?;
                    self.push(code | neg(flip), vec![object, slot, right]);
                    return Ok(());
                }
                let left = self.atom(left)?;
                let left = self.guard(left, right);
                let right = self.atom(right)?;
                self.push(code | neg(flip), vec![left, right]);
                Ok(())
            }
            Cond::In(value, range) => {
                let value = self.atom(value)?;
                // `Town` is a menu of the game's too
                let kind = match range {
                    Expr::Dot(head, word) if matches!(&**head, Expr::Name(_)) => Some(word),
                    Expr::Name(kind) => Some(kind),
                    _ => None,
                };
                if let Some(kind) = kind
                    && !self.native.ranges.contains(kind)
                    && self.is_one_of(&value, kind, negate)?
                {
                    return Ok(());
                }
                let bounds = match range {
                    Expr::Range(lo, hi) => vec![self.atom(lo)?, self.atom(hi)?],
                    Expr::Name(stem) if self.native.ranges.contains(stem) => self.range(stem),
                    _ => return Err("`in` takes a range: `1..10`, one of the game's (`towns`), or a list: `[a, b]`".to_owned()),
                };
                self.push(codes.between | neg(false), std::iter::once(value).chain(bounds).collect());
                Ok(())
            }
            Cond::Test(expr) => {
                self.test(expr)?;
                let flag = neg(false);
                if let Some(op) = self.ops.last_mut() {
                    op.code ^= flag;
                }
                Ok(())
            }
            Cond::Not(inner) => self.one(inner, !negate),
            Cond::And(_) | Cond::Or(_) => Err("this is too much for one test".to_owned()),
        }
    }

    /// `if town.lord then` would always hold: nobody is -1, and only 0 is a no. What to write instead.
    fn anybody(&self, expr: &Expr) -> Option<String> {
        let (last, kind) = match expr {
            _ if !self.strict() => return None,
            Expr::Dot(_, word) if word.ends_with("_by") => (format!("….{}", crate::pascal::camel(word, false)), "party".to_owned()),
            Expr::Dot(_, word) => (format!("….{}", crate::pascal::camel(word, false)), kind_of_name(word)?.to_owned()),
            Expr::Name(name) => (crate::pascal::camel(name, false), super::words::type_meant(self.told.get(name)?).to_owned()),
            _ => return None,
        };
        // the player is troop 0; the party 0 is only ever left there by nobody
        let sign = match kind.as_str() {
            kind if is_called(kind) => ">= 0",
            "troop" | "faction" => ">= 0",
            "party" | "item" | "scene" | "quest" | "agent" => "> 0",
            _ => return None,
        };
        Some(format!("this always holds, for nobody is -1 and not 0; ask `{last} {sign}`"))
    }

    /// `if found`, `if not quest.x.concluded`: a value of its own as a question. What only ever is yes or no
    /// is asked for that; anything else holds when it is not 0.
    fn truth(&mut self, expr: &Expr, negate: bool) -> Res<Option<Op>> {
        let (one, zero) = (Arg::Int(1), Arg::Int(0));
        let codes = &self.native.codes;
        let (ask, flag) = match expr {
            // always, or never
            Expr::Name(name) if matches!(name.as_str(), "true" | "false") && !self.is_set(name) => {
                let than = if (name == "true") != negate { one } else { zero };
                return Ok(Some(Op { code: codes.eq, args: vec![Arg::Int(1), than] }));
            }
            Expr::Name(name) if matches!(self.register(name), None | Some((Register::Reg, _))) => {
                if let Some(anybody) = self.anybody(expr).filter(|_| self.told.contains_key(name)) {
                    return Err(anybody);
                }
                let value = self.name(name)?;
                ((codes.eq, vec![value]), self.is_flag(name))
            }
            Expr::Dot(head, name) if matches!(&**head, Expr::Name(head) if head == "global") => {
                ((codes.eq, vec![Arg::Str(format!("${name}"))]), self.is_flag(name))
            }
            Expr::Dot(object, word) if !self.atom_is_plain(object, word) && !self.is_plain_get(object, word) => {
                if let Expr::Name(head) = &**object
                    && self.native.words.plain_word(head, word, Role::Test, 0).is_some()
                {
                    return Ok(None);
                }
                let kind = self.kind(object);
                if matches!(self.member_there(kind.as_deref(), word, Role::Test, 0), Ok(Member::Word(_))) {
                    return Ok(None);
                }
                let Ok(Member::Slot { space, slot }) = self.member_there(kind.as_deref(), word, Role::Get, 0) else { return Ok(None) };
                let (target, _) = self.object(object)?;
                let flag = matches!(&slot, Arg::Int(n) if self.native.flags.contains(&format!("{space}.{n}")));
                if let Some(anybody) = self.anybody(expr).filter(|_| !flag) {
                    return Err(anybody);
                }
                ((self.code(&format!("{space}_slot_eq"))?, vec![target, slot]), flag)
            }
            _ => return Ok(None),
        };
        let (code, mut args) = ask;
        let (code, than) = match (flag, negate) {
            (true, false) => (code, one),
            (false, false) => (code | codes.neg, zero),
            (_, true) => (code, zero),
        };
        args.push(than);
        Ok(Some(Op { code, args }))
    }

    /// Does the name only ever hold yes or no?
    pub fn is_flag(&self, name: &str) -> bool {
        match self.native.atlas.global(name) {
            Some(global) => self.native.flags.contains(global),
            None => self.flags.contains(name) || self.native.flags.contains(name),
        }
    }

    fn is_plain_get(&self, object: &Expr, word: &str) -> bool {
        matches!(object, Expr::Name(head) if self.native.words.plain_word(head, word, Role::Get, 0).is_some())
    }

    /// A yes/no question of the game: `agent.is_alive`, `multiplayer.is_server`.
    fn test(&mut self, expr: &Expr) -> Res<()> {
        let (callee, args) = match expr {
            Expr::Call(callee, args) => (&**callee, args.as_slice()),
            other => (other, &[][..]),
        };
        // `Player.hasItem(Beef)`: the kit asks it of the player alone
        if let Expr::Dot(object, word) = callee
            && matches!(&**object, Expr::Dot(head, who) if who == "player" && matches!(&**head, Expr::Name(head) if head == "troop"))
            && self.member_there(Some("troop"), word, Role::Test, args.len()).is_err()
            && let Some(found) = self.native.words.plain_word("player", word, Role::Test, args.len())
        {
            let given = self.labelled(found.given().map(str::to_owned).collect(), args)?;
            return self.emit(found, None, None, None, given);
        }
        match callee {
            Expr::Name(name) if matches!(expr, Expr::Call(..)) => {
                if matches!(name.as_str(), "neg" | "this_or_next") || self.native.atlas.op(name).is_some() {
                    return self.run(expr);
                }
                Err(format!("`{name}` is not a question"))
            }
            Expr::Dot(object, word) => {
                if let Expr::Name(head) = &**object {
                    if let Some(found) = self.native.words.plain_word(head, word, Role::Test, args.len()) {
                        let given = self.labelled(found.given().map(str::to_owned).collect(), args)?;
                        return self.emit(found, None, None, None, given);
                    }
                }
                let (target, kind) = self.object_before(object, word)?;
                match self.member(kind.as_deref(), word, Role::Test, args.len()) {
                    Ok(Member::Word(found)) => {
                        let given = self.labelled(found.given().map(str::to_owned).collect(), args)?;
                        self.emit(found, None, Some(target), None, given)
                    }
                    _ if word == "has" => Err(match kind.as_deref() {
                        Some("party") => "`.has` is not known; ask how many there are: `MainParty.countMembersOfType(SwadianKnight) > 0`".to_owned(),
                        _ => "`.has` is not known; the player is asked `Player.hasItem(Bread)`".to_owned(),
                    }),
                    _ => {
                        self.member(kind.as_deref(), word, Role::Get, args.len())?;
                        if let Some(anybody) = self.anybody(callee) {
                            return Err(anybody);
                        }
                        let sign = if self.native.atlas.speaks() { "= 1" } else { "== 1" };
                        Err(format!("`.{word}` is not a question; compare it with something (`… .{word} {sign}`)"))
                    }
                }
            }
            _ => Err("this is not a question".to_owned()),
        }
    }
}

/// The names of what a word is given, as they are shown: `position, seconds`.
fn said_values(names: &[&str]) -> String {
    let said: Vec<String> = names.iter().map(|name| crate::pascal::camel(name.trim_end_matches("_in_thousandths").trim_end_matches("_fixed_point"), false)).collect();
    said.join(", ")
}

/// A type as the modder writes it.
fn said_type(word: &str) -> String {
    match word {
        "integer" | "number" | "boolean" | "text" | "real" => word.to_owned(),
        word if is_called(word) => given::shown(word).unwrap_or_default(),
        word => crate::pascal::camel(word, true),
    }
}

/// What a value is, in a message.
fn said_kind(kind: &str) -> String {
    match kind {
        "integer" => "number".to_owned(),
        "string" => "text".to_owned(),
        "pos" => "position".to_owned(),
        kind => said_type(super::words::head_said(kind)),
    }
}

fn is_script_head(expr: &Expr) -> bool {
    matches!(expr, Expr::Name(head) if head == "script")
}

/// `x in [a, b]` is `x == a or x == b`.
fn one_of(value: &Expr, items: &[Expr]) -> Res<Cond> {
    if items.is_empty() {
        return Err("nothing can be in an empty list".to_owned());
    }
    Ok(Cond::Or(items.iter().map(|item| Cond::Compare("==", value.clone(), item.clone())).collect()))
}

/// What `max(a, b)` and the like do to the value they start from.
fn in_place(name: &str) -> Option<&'static str> {
    Some(match name {
        "max" => "val_max",
        "min" => "val_min",
        "clamp" => "val_clamp",
        "abs" => "val_abs",
        _ => return None,
    })
}

fn negated(cond: &Cond) -> Cond {
    match cond {
        Cond::Not(inner) => (**inner).clone(),
        other => Cond::Not(Box::new(other.clone())),
    }
}

fn flatten(parts: &[Cond], out: &mut Vec<Cond>) {
    for part in parts {
        match part {
            Cond::Or(inner) => flatten(inner, out),
            other => out.push(other.clone()),
        }
    }
}

fn is_has(callee: &Expr) -> bool {
    matches!(callee, Expr::Name(name) if name == lists::HAS)
}

fn calls_something(expr: &Expr) -> bool {
    match expr {
        Expr::Call(callee, args) if matches!(&**callee, Expr::Name(name) if name == lists::WITHIN) => args.iter().any(|(_, arg)| calls_something(arg)),
        Expr::Call(..) => true,
        Expr::Dot(object, _) => calls_something(object),
        Expr::Bin(_, a, b) | Expr::Range(a, b) | Expr::Slot(a, b) => calls_something(a) || calls_something(b),
        _ => false,
    }
}

fn is_yes_or_no(value: &Expr) -> bool {
    matches!(value, Expr::Int(0 | 1)) || matches!(value, Expr::Name(name) if name == "true" || name == "false")
}

/// The condition of `if … { continue }`.
fn skipped(stmt: &Stmt) -> Option<&Cond> {
    match &stmt.kind {
        Kind::Arms(arms) => match arms.as_slice() {
            [(Some(cond), body)] if matches!(body.as_slice(), [Stmt { kind: Kind::Continue, .. }]) => Some(cond),
            _ => None,
        },
        _ => None,
    }
}

impl Block<'_, '_> {
    /// Does the expression read what is stored at `place`?
    fn mentions(&self, expr: &Expr, place: &Arg) -> bool {
        mentions(expr, place, &|name| self.register(name))
    }
}

fn mentions(expr: &Expr, place: &Arg, register: &dyn Fn(&str) -> Option<(Register, i64)>) -> bool {
    let mentions = |expr: &Expr, place: &Arg| mentions(expr, place, register);
    match expr {
        Expr::Name(name) => match place {
            Arg::Str(text) => text.get(1..) == Some(name),
            Arg::Int(n) => register(name).is_some_and(|(_, at)| at == *n || at + REG0 == *n),
        },
        Expr::Text(_) => true,
        Expr::Real(_) | Expr::Int(_) => false,
        Expr::Dot(object, word) => mentions(object, place) || matches!(place, Arg::Str(text) if text.get(1..) == Some(word)),
        Expr::Call(callee, args) => mentions(callee, place) || args.iter().any(|(_, arg)| mentions(arg, place)),
        Expr::Bin(_, a, b) | Expr::Range(a, b) | Expr::Slot(a, b) => mentions(a, place) || mentions(b, place),
        Expr::List(items) => items.iter().any(|item| mentions(item, place)),
    }
}

/// The closest of `names`, when it is close enough to be what was meant.
fn uw_nearest<'x>(wanted: &str, names: impl Iterator<Item = &'x str>) -> Option<&'x str> {
    let limit = (wanted.len() / 3).clamp(1, 3);
    names
        .filter(|name| name.len().abs_diff(wanted.len()) <= limit)
        .map(|name| (uw_atlas::near::distance(wanted, name, limit), name))
        .filter(|(distance, _)| *distance <= limit)
        .min()
        .map(|(_, name)| name)
}

#[cfg(test)]
mod tests {
    use super::reads;

    /// `town.lord` and `give(lord = 1)` do not read what `lord` holds.
    #[test]
    fn a_word_after_a_dot_and_the_name_of_a_given_value_read_nothing() {
        assert!(!reads("if town.lord == troop.player { give(3, lord = 1) }", "lord"));
        assert!(!reads("landlord = lords", "lord"));
        assert!(reads("lord == troop.player", "lord"));
        assert!(reads("for i in 0..lord { }", "lord"));
        assert!(reads("text \"{lord.name} waits\"", "lord"));
    }
}
