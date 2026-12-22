//! Operations -> text of a Native block.
//!
//! For each operation the writer proposes spellings, nicest first, and the reader picks: the first one
//! that comes back as that very operation is written. The operation's own name is always the last one.

use std::collections::{HashMap, HashSet};

use super::read::{is_temp, Block};
use super::syntax::{self, quote};
use super::tidy::{alike, gathered, mentioned, register_of, replace, same, Exact, Reg, Registers};
use super::words::{Part, Role, Word};
use super::{first_difference, register, Arg, Native, Op, Register, REG0, REGISTERS};

/// The kit's name for operand `arg` (counted from 1) of operation `op`, where its source wrote a constant.
pub type Names<'t> = &'t dyn Fn(usize, usize) -> Option<&'t str>;

/// A line longer than this is not made longer by writing a value into it.
const WIDE: usize = 100;

/// What the writer may put together, and what it must know for that.
#[derive(Default)]
pub struct Together<'r> {
    /// What the scripts of the game need; without it every operation gets its own line.
    pub registers: Option<&'r Registers>,
    /// Registers something outside the block reads after it.
    pub outside: HashSet<Reg>,
    /// The block ends with a text that stands apart from it, so its locals mean nothing there.
    pub apart: bool,
    /// What the record's other blocks call the registers.
    pub names: HashMap<String, Reg>,
    /// What the record's blocks tell each other, and what all of them call it.
    pub shared: HashMap<Reg, String>,
}

/// The text of a block, or `None` when an operation is not in the kit. The text always reads back as `ops`.
pub fn write(native: &Native, ops: &[Op], names: Names, script: Option<&str>) -> Option<String> {
    write_together(native, ops, names, script, &Together::default()).map(|(text, _)| text)
}

/// [`write`], with lines that hold several operations. The text reads back as `ops` with the [`Exact`] that
/// comes with it, and as code that does the same without it.
pub fn write_together(native: &Native, ops: &[Op], names: Names, script: Option<&str>, together: &Together) -> Option<(String, Exact)> {
    if ops.iter().any(|op| native.op_of(op.code).is_none()) {
        return None;
    }
    let original = clean_locals(native, ops);
    if together.registers.is_some() {
        let (shown, texts) = with_texts(native, &original);
        if !texts.is_empty()
            && let Some((text, mut exact)) = write_clean(native, shown, names, script, together)
        {
            exact.set_block(&text, &original);
            exact.texts = texts;
            return Some((text, exact));
        }
    }
    write_clean(native, original, names, script, together)
}

/// `ops` with the words of the game's texts where Native has their names, and which name each stands for.
fn with_texts(native: &Native, ops: &[Op]) -> (Vec<Op>, HashMap<String, String>) {
    let own: HashSet<&str> = ops.iter().flat_map(|op| &op.args).filter_map(|arg| if let Arg::Str(text) = arg { text.strip_prefix('@') } else { None }).collect();
    let mut texts = HashMap::new();
    let mut out = ops.to_vec();
    for op in &mut out {
        let Some(info) = native.op_of(op.code) else { continue };
        let takes: Vec<bool> = info.signature.split('<').skip(1).map(|part| part.split('>').next().unwrap_or("").contains("string_id")).collect();
        for (n, arg) in op.args.iter_mut().enumerate() {
            if let Arg::Str(name) = arg
                && takes.get(n) == Some(&true)
                && let Some(words) = native.only_text(name)
                && !own.contains(words) && !own.contains(words.trim_start_matches("{!}"))
            {
                let text = format!("@{words}");
                texts.insert(text.clone(), std::mem::replace(name, text));
            }
        }
    }
    (out, texts)
}

fn write_clean(native: &Native, original: Vec<Op>, names: Names, script: Option<&str>, together: &Together) -> Option<(String, Exact)> {
    if let Some(registers) = together.registers {
        let order = gathered(native, &original, registers, &together.outside);
        // in the shape a person would give it, or as it stands
        let written = |order: &[usize]| {
            let ops: Vec<Op> = order.iter().map(|i| original[*i].clone()).collect();
            if let Some(shaped) = super::shape::shaped(native, &ops) {
                let (ops, from): (Vec<Op>, Vec<Option<usize>>) = shaped.into_iter().unzip();
                if let Some((text, mut exact)) = write_ordered(native, &ops, &|op, arg| names(order[from[op]?], arg), script, together) {
                    exact.set_block(&text, &original);
                    return Some((text, exact));
                }
            }
            write_ordered(native, &ops, &|op, arg| names(order[op], arg), script, together)
        };
        if order.is_sorted() {
            return written(&order);
        }
        {
            let plain = written(&(0..original.len()).collect::<Vec<_>>());
            if let Some((text, mut exact)) = written(&order)
                // worth it only where a register went into its text
                && plain.as_ref().is_none_or(|(plain, _)| text.lines().count() < plain.lines().count())
            {
                exact.set_block(&text, &original);
                return Some((text, exact));
            }
            return plain;
        }
    }
    write_ordered(native, &original, names, script, together)
}

fn write_ordered(native: &Native, renamed: &[Op], names: Names, script: Option<&str>, together: &Together) -> Option<(String, Exact)> {
    let mut writer = Writer::new(native, renamed, names, script, together);
    if let Some(registers) = together.registers {
        let locals: HashSet<&str> = renamed.iter().flat_map(|op| &op.args).filter_map(local).collect();
        let legal = |name: &str| !locals.contains(name) && !is_temp(&format!(":{name}")) && register(name).is_none() && !native.is_taken(name) && word_like(name) && name != "playername" && name != "result";
        writer.nicknames = super::shape::nicknames(native, renamed, names, registers, &together.outside, &together.names, &together.shared, &legal, script.is_some());
    }
    // a name for a position that does not read back is left out
    let tries = [(true, script.is_some() && together.registers.is_some()), (true, false), (false, false)];
    let plain = writer.nicknames.keys().any(|(_, reg, _)| matches!(reg, Reg::Position(_)));
    for (n, (structured, answers)) in tries.into_iter().chain(tries.into_iter().filter(|_| plain)).enumerate() {
        if n == tries.len() {
            writer.nicknames.retain(|(_, reg, _), _| !matches!(reg, Reg::Position(_)));
        }
        writer.restart();
        writer.answers = answers;
        if structured {
            writer.body(0, renamed.len(), 0, answers)?;
        } else {
            (0..renamed.len()).try_for_each(|i| writer.raw(i, 0))?;
        }
        let text = std::mem::take(&mut writer.out);
        // an answer set in one place and changed in another reads better by its register's name
        if answers && text.lines().any(|line| line.trim_start().starts_with("reg0 ")) {
            continue;
        }
        let mut exact = std::mem::take(&mut writer.exact);
        exact.outside = together.outside.clone();
        exact.names = writer.nicknames.iter().filter(|(_, name)| says(&text, name)).map(|((_, reg, _), name)| (name.clone(), *reg)).collect();
        match super::read::read_exact(native, &text, script, &exact) {
            Ok(back) if first_difference(renamed, &back).is_none() => {
                exact.add_block(&text, renamed);
                return Some((text, exact));
            }
            _ => {}
        }
    }
    None
}

/// Operations of the screen that Native gives a text's words as well as a register with them in it.
const SHOWN: [&str; 3] = ["create_text_overlay", "create_button_overlay", "overlay_set_text"];

/// The register and the words of `s1 = "…"`.
pub(super) fn kept_text<'o>(native: &Native, op: &'o Op) -> Option<(&'o Arg, &'o Arg)> {
    let ([place, words], true) = (op.args.as_slice(), native.op_of(op.code)?.name == "str_store_string") else { return None };
    matches!(words, Arg::Str(text) if text.starts_with('@')).then_some((place, words))
}

/// The one operand (from 0) through which an operation of the screen takes text register `number`.
pub(super) fn text_taker(native: &Native, op: &Op, number: i64) -> Option<usize> {
    if !SHOWN.contains(&native.op_of(op.code)?.name.as_str()) || op.args.first() == Some(&Arg::Int(number)) {
        return None;
    }
    (op.args.get(1) == Some(&Arg::Int(number)) && op.args[2..].iter().all(|arg| *arg != Arg::Int(number))).then_some(1)
}

/// Does `text` have `name` in it, as a word?
pub(super) fn says(text: &str, name: &str) -> bool {
    let part = |c: char| c.is_ascii_alphanumeric() || c == '_';
    text.match_indices(name).any(|(at, _)| !text[..at].ends_with(part) && !text[at + name.len()..].starts_with(part))
}

/// These take only the x and y of a position.
pub(super) const PLACED: [&str; 5] = ["overlay_set_position", "overlay_set_size", "overlay_set_area_size", "overlay_animate_to_position", "overlay_animate_to_size"];

/// The names a script's parameters get in its text: the same ones [`write`] gives them.
pub fn params(native: &Native, ops: &[Op]) -> Vec<String> {
    param_names(native, &clean_locals(native, ops))
}

/// The run of `store_script_param` lines a script opens with, in order from 1.
fn param_names(native: &Native, ops: &[Op]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for op in ops {
        let n = out.len();
        let name = match op.args.as_slice() {
            [Arg::Str(name), Arg::Int(at)] if op.code == native.codes.script_param && *at == n as i64 + 1 => name,
            [Arg::Str(name)] if native.codes.short_params.get(n) == Some(&op.code) => name,
            _ => break,
        };
        let Some(name) = name.strip_prefix(':') else { break };
        if out.iter().any(|known| known == name) {
            break;
        }
        out.push(name.to_owned());
    }
    out
}

/// `:lord_troop_id` -> `:lord_troop`: the kit's `_no` and `_id` say nothing a reader needs. A name that
/// would mean something else here, or that two locals would share, keeps what tells it apart.
fn clean_locals(native: &Native, ops: &[Op]) -> Vec<Op> {
    let mut order: Vec<&str> = Vec::new();
    let mut seen: HashSet<&str> = HashSet::new();
    for name in ops.iter().flat_map(|op| &op.args).filter_map(local) {
        if seen.insert(name) {
            order.push(name);
        }
    }
    let legal = |name: &str| {
        name.starts_with(|c: char| c.is_ascii_alphabetic())
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            && !is_temp(&format!(":{name}"))
            && !native.is_taken(name)
            // Pascal's word for `reg0`
            && name != "result"
    };
    let mut used: HashSet<String> = HashSet::new();
    let mut new_name: HashMap<&str, String> = HashMap::new();
    for name in &order {
        let short = name.strip_suffix("_no").or_else(|| name.strip_suffix("_id")).unwrap_or(name);
        let plain: String = name.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
        let free = |candidate: &String| legal(candidate) && !used.contains(candidate) && (candidate == name || !seen.contains(candidate.as_str()));
        let chosen = [short.to_owned(), (*name).to_owned(), format!("this_{plain}")]
            .into_iter()
            .chain((2..).map(|n| format!("this_{plain}_{n}")))
            .find(free)
            .expect("there is always another number");
        used.insert(chosen.clone());
        new_name.insert(name, chosen);
    }
    ops.iter()
        .map(|op| Op {
            code: op.code,
            args: op
                .args
                .iter()
                .map(|arg| match local(arg) {
                    Some(name) => Arg::Str(format!(":{}", new_name[name])),
                    None => arg.clone(),
                })
                .collect(),
        })
        .collect()
}

fn local(arg: &Arg) -> Option<&str> {
    match arg {
        Arg::Str(text) => text.strip_prefix(':'),
        Arg::Int(_) => None,
    }
}

/// How tightly a written value holds together: an infix value needs parentheses before a dot.
#[derive(Clone, PartialEq)]
struct Text {
    text: String,
    infix: bool,
}

impl Text {
    fn plain(text: String) -> Text {
        Text { text, infix: false }
    }
    fn held(&self) -> String {
        if self.infix {
            format!("({})", self.text)
        } else {
            self.text.clone()
        }
    }
}

struct Writer<'n, 'a, 'x, 't> {
    native: &'n Native<'a>,
    ops: &'x [Op],
    names: Names<'t>,
    script: Option<&'x str>,
    block: Block<'n, 'a>,
    /// how often each local is mentioned
    uses: HashMap<&'x str, usize>,
    together: &'x Together<'x>,
    /// locals that only ever hold what a troop's `type` is
    sexes: HashSet<&'x str>,
    /// may the last line of a script be a `return`?
    answers: bool,
    exact: Exact,
    out: String,
    /// names for the values only this block uses: by operation, register, and whether the operation gives it
    nicknames: HashMap<(usize, Reg, bool), String>,
    /// registers the line at hand writes the value of instead
    bare: Vec<Reg>,
    /// write `{!}` where a text has it
    marks: bool,
    /// locals that only ever hold yes or no
    flags: HashSet<String>,
    /// does the body being written belong to a loop?
    looped: bool,
}

impl<'n, 'a, 'x, 't> Writer<'n, 'a, 'x, 't> {
    fn new(native: &'n Native<'a>, ops: &'x [Op], names: Names<'t>, script: Option<&'x str>, together: &'x Together<'x>) -> Self {
        let mut uses = HashMap::new();
        for name in ops.iter().flat_map(|op| &op.args).filter_map(local) {
            *uses.entry(name).or_default() += 1;
        }
        let mut sexes: HashSet<&str> = HashSet::new();
        let mut others: HashSet<&str> = HashSet::new();
        for op in ops {
            let Some((info, name)) = native.op_of(op.code).zip(op.args.first().and_then(local)) else { continue };
            if info.name == "troop_get_type" {
                sexes.insert(name);
            } else if info.lhs || info.name.starts_with("try_for_") || info.name.starts_with("store_") {
                others.insert(name);
            }
        }
        sexes.retain(|name| !others.contains(name));
        let (mut flags, mut more): (HashSet<String>, HashSet<&str>) = Default::default();
        for op in ops {
            let Some((info, name)) = native.op_of(op.code).zip(op.args.first().and_then(local)) else { continue };
            if op.code == native.codes.assign && matches!(op.args.get(1), Some(Arg::Int(0 | 1))) {
                flags.insert(name.to_owned());
            } else if info.lhs || ["try_for_", "store_", "val_"].iter().any(|head| info.name.starts_with(head)) {
                more.insert(name);
            }
        }
        flags.retain(|name| !more.contains(name.as_str()));
        Writer { native, ops, names, script, block: Block::new(native), uses, together, sexes, answers: false, exact: Exact::default(), out: String::new(), nicknames: HashMap::new(), bare: Vec::new(), marks: together.registers.is_none(), flags, looped: false }
    }

    fn restart(&mut self) {
        self.block = Block::new(self.native);
        self.block.registers = self.nicknames.iter().map(|((_, reg, _), name)| (name.clone(), *reg)).collect();
        self.block.flags = self.flags.clone();
        self.looped = false;
        self.exact = Exact::default();
        self.out.clear();
    }

    fn line(&mut self, depth: usize, text: &str) {
        self.out.push_str(&"    ".repeat(depth));
        self.out.push_str(text);
        self.out.push('\n');
    }

    // ---- structure -----------------------------------------------------------------------------------

    fn is_loop(&self, i: usize) -> bool {
        self.native.op_of(self.ops[i].code).is_some_and(|op| op.name.starts_with("try_for_"))
    }

    /// The `else_try`s and the `try_end` of the block `ops[at]` opens; `None` when it never closes.
    fn arms(&self, at: usize, end: usize) -> Option<(Vec<usize>, usize)> {
        let codes = &self.native.codes;
        let (mut depth, mut elses) = (0usize, Vec::new());
        for i in at + 1..end {
            let code = self.ops[i].code;
            if code == codes.try_begin || self.is_loop(i) {
                depth += 1;
            } else if code == codes.try_end {
                if depth == 0 {
                    return Some((elses, i));
                }
                depth -= 1;
            } else if code == codes.else_try && depth == 0 {
                elses.push(i);
            }
        }
        None
    }

    fn body(&mut self, mut at: usize, end: usize, depth: usize, tail: bool) -> Option<()> {
        if at == 0 && depth == 0 && self.script.is_some() {
            let params = param_names(self.native, self.ops);
            if !params.is_empty() {
                self.line(0, &format!("params {}", params.join(", ")));
                for name in &params {
                    self.block.mark_set(name);
                }
                self.block.ops.extend_from_slice(&self.ops[..params.len()]);
                at = params.len();
            }
        }
        while at < end {
            at = self.statement(at, end, depth, tail)?;
        }
        Some(())
    }

    /// Writes the statement at `ops[at]`; answers where the next one starts.
    fn statement(&mut self, at: usize, end: usize, depth: usize, tail: bool) -> Option<usize> {
        let code = self.ops[at].code;
        if code == self.native.codes.try_begin {
            if let Some((elses, close)) = self.arms(at, end) {
                let mut starts = vec![at];
                starts.extend(elses);
                for (n, start) in starts.iter().enumerate() {
                    self.block.ops.push(self.ops[*start].clone());
                    let stop = starts.get(n + 1).copied().unwrap_or(close);
                    let (head, body) = self.head(start + 1, stop, depth);
                    let opening = match (n, head) {
                        (0, Some(head)) => format!("if {head} {{"),
                        (0, None) => "attempt {".to_owned(),
                        (_, Some(head)) => format!("}} else if {head} {{"),
                        (_, None) => "} else {".to_owned(),
                    };
                    self.line(depth, &opening);
                    let looped = std::mem::replace(&mut self.looped, false);
                    self.body(body, stop, depth + 1, tail && close + 1 == end)?;
                    self.looped = looped;
                }
                self.block.ops.push(self.ops[close].clone());
                self.line(depth, "}");
                return Some(close + 1);
            }
        }
        if self.is_loop(at) {
            if let Some((elses, close)) = self.arms(at, end) {
                if elses.is_empty() {
                    if let Some(head) = self.loop_head(at) {
                        let (only, body) = self.head(at + 1, close, depth);
                        let only = only.map(|only| format!(" where {only}")).unwrap_or_default();
                        self.line(depth, &format!("{head}{only} {{"));
                        let looped = std::mem::replace(&mut self.looped, true);
                        self.body(body, close, depth + 1, false)?;
                        self.looped = looped;
                        self.block.ops.push(self.ops[close].clone());
                        self.line(depth, "}");
                        return Some(close + 1);
                    }
                }
            }
        }
        let mark = self.block.mark();
        if let Some((text, next)) = self.condition(at, end) {
            if self.looped
                && let Some(text) = self.unless(&mark, &text, at..next)
            {
                let wide = 4 * depth + text.len() > WIDE;
                let body = if wide { format!("{{\n{}continue\n{}}}", "    ".repeat(depth + 1), "    ".repeat(depth)) } else { "{ continue }".to_owned() };
                self.line(depth, &format!("if {} {body}", wrap_lists(&text, depth)));
                return Some(next);
            }
            self.line(depth, &wrap_lists(&format!("require {text}"), depth));
            return Some(next);
        }
        if self.together.registers.is_some() {
            if let Some((text, next)) = self.filled_in(at, end).or_else(|| self.worked_out(at, end)).or_else(|| self.placed(at, end)) {
                let text = self.answer(text, tail && next == end);
                self.exact.add_line(&text, &self.ops[at..next]);
                self.line(depth, &text);
                return Some(next);
            }
        }
        if let Some((text, next)) = self.call_with_answer(at, end) {
            let text = self.answer(text, tail && next == end);
            self.line(depth, &text);
            return Some(next);
        }
        // a text without its `{!}` is the kit's line only together with what `exact` says
        let marked = !self.marks && self.ops[at].args.iter().any(|arg| matches!(arg, Arg::Str(text) if text.strip_prefix("@{!}").is_some_and(|rest| !self.says_too(rest))));
        for text in self.spellings(at) {
            if marked && self.accepts_alike(&text, at..at + 1) {
                self.exact.add_line(&text, &self.ops[at..at + 1]);
                self.line(depth, &text);
                return Some(at + 1);
            }
            if !marked && self.accepts(&text, at..at + 1) {
                let text = self.answer(text, tail && at + 1 == end);
                self.line(depth, &text);
                return Some(at + 1);
            }
        }
        self.raw(at, depth)?;
        Some(at + 1)
    }

    /// The opposite of a condition just written, for the loop that goes on with the next one when it holds.
    fn unless(&mut self, mark: &super::read::Mark, text: &str, range: std::ops::Range<usize>) -> Option<String> {
        let mut tries = Vec::new();
        let simple = !text.contains(" or ") && !text.contains(" and ") && !text.contains('"');
        if let Some(rest) = text.strip_prefix("not ").filter(|_| simple) {
            tries.push(rest.to_owned());
        } else if simple {
            for (sign, other) in [("==", "!="), ("!=", "=="), (">=", "<"), ("<=", ">"), ("<", ">="), (">", "<=")] {
                if let Some((left, right)) = text.split_once(&format!(" {sign} ")) {
                    tries.push(format!("{left} {other} {right}"));
                }
            }
            if let Some((left, right)) = text.split_once(" not in ") {
                tries.push(format!("{left} in {right}"));
            } else if let Some((left, right)) = text.split_once(" in ") {
                tries.push(format!("{left} not in {right}"));
            }
            tries.push(format!("not {text}"));
        }
        tries.push(format!("not ({text})"));
        let want = &self.ops[range];
        let done = self.block.mark();
        let made: Vec<Op> = self.block.ops[mark.0..].to_vec();
        let found = tries.into_iter().find(|text| {
            let Ok(cond) = syntax::parse_condition(text, self.native.atlas.speaks()) else { return false };
            self.block.back_to(mark, |block| block.skip_if(&cond).is_ok() && same(want, &block.ops[mark.0..]))
        });
        if found.is_none() {
            self.block.back_to(mark, |_| ());
            self.block.ops.extend(made);
            self.block.back_to(&done, |_| ());
        }
        found
    }

    /// `reg0 = x` as the last thing a script does is its answer.
    fn answer(&self, text: String, last: bool) -> String {
        match text.strip_prefix("reg0 = ") {
            Some(value) if last && self.answers => format!("return {value}"),
            _ => text,
        }
    }

    // ---- several operations in one line --------------------------------------------------------------

    /// The spellings of the value `ops[i]` stores, whatever it is stored in.
    fn value(&self, i: usize) -> Vec<Text> {
        let op = &self.ops[i];
        if self.text_left(i).is_some() {
            return self.call(i).map(Text::plain).into_iter().collect();
        }
        let copies = op.code == self.native.codes.assign || self.native.op_of(op.code).is_some_and(|op| op.name == "str_store_string");
        if op.args.len() == 2 && copies { vec![self.arg(i, 2)] } else { self.carried(i) }
    }

    /// Where the text `ops[at]` keeps is only for the operation after it (`s1 = "You win."`, `ui.text(s1)`): the
    /// operand there.
    fn text_for_next(&self, at: usize, end: usize) -> Option<usize> {
        let (Arg::Int(number), _) = kept_text(self.native, &self.ops[at])? else { return None };
        let k = text_taker(self.native, self.ops.get(at + 1).filter(|_| at + 1 < end)?, *number)?;
        let reg = Reg::Text(*number);
        let later = self.together.registers?.reads_first(self.native, &self.ops[at + 2..]);
        (!later.contains(&reg) && !self.together.outside.contains(&reg)).then_some(k)
    }

    /// `s4 = center.name` and the line that says `{s4}`, as one line that says `{center.name}`.
    fn filled_in(&mut self, at: usize, end: usize) -> Option<(String, usize)> {
        let mut set: Vec<Reg> = Vec::new();
        let mut user = at;
        loop {
            let op = self.ops.get(user).filter(|_| user < end)?;
            let says: Vec<Reg> =
                op.args.iter().filter_map(|arg| if let Arg::Str(text) = arg { text.strip_prefix('@') } else { None }).flat_map(mentioned).collect();
            if set.iter().all(|reg| says.contains(reg)) && (!set.is_empty() || self.text_for_next(user, end).is_some()) {
                break;
            }
            // one more value for the text, worked out by itself
            let info = self.native.op_of(op.code)?;
            let called = self.text_left(user).map(Reg::Text);
            let reg = called.or_else(|| op.args.first().and_then(register_of))?;
            let fits = called.is_some() || match reg {
                Reg::Text(_) => info.name.starts_with("str_store_"),
                Reg::Number(_) => info.lhs && !info.name.starts_with("val_"),
                Reg::Position(_) => false,
            };
            let leans = !says.is_empty() || op.args[1..].iter().filter_map(register_of).any(|reg| matches!(reg, Reg::Number(_)) || info.name.contains("_reg"));
            let hidden = self.together.apart && op.args[1..].iter().any(|arg| local(arg).is_some());
            if !fits || leans || hidden || set.contains(&reg) || set.len() == 8 {
                return None;
            }
            set.push(reg);
            user += 1;
        }
        let registers = self.together.registers?;
        let later = registers.reads_first(self.native, &self.ops[user + 1..]);
        if set.iter().any(|reg| later.contains(reg) || self.together.outside.contains(reg)) {
            return None;
        }
        let mut values: Vec<(Reg, String)> = Vec::new();
        for (n, reg) in set.iter().enumerate() {
            let place = super::tidy::written(*reg);
            let want = &self.ops[at + n..at + n + 1];
            let fit = self.value(at + n).into_iter().map(|value| value.text).filter(|text| !text.contains(['"', '/', '{', '?', '|', '[', '&'])).find(|text| {
                let Ok(stmts) = syntax::parse(&format!("{place} = {text}"), self.native.atlas.speaks()) else { return false };
                let [stmt] = stmts.as_slice() else { return false };
                let mut fits = false;
                self.block.attempt(|block| block.line(stmt), |got| {
                    fits = same(want, got);
                    false
                });
                fits
            })?;
            values.push((*reg, fit));
        }
        if let Some(k) = self.text_for_next(user, end) {
            self.bare = set.clone();
            let words = self.arg(user, 2).text;
            self.bare.clear();
            let words = replace(&words, |reg| values.iter().find(|(known, _)| *known == reg).map(|(_, value)| value.clone()));
            let place = self.arg(user + 1, k + 1).text;
            for text in self.spellings(user + 1) {
                if text.matches(&place).count() != 1 || !says(&text, &place) {
                    continue;
                }
                let text = text.replacen(&place, &words, 1);
                let known = self.exact.line(&text).is_none_or(|known| same(known, &self.ops[at..user + 2]));
                if known && self.accepts_alike(&text, at..user + 2) {
                    return Some((text, user + 2));
                }
            }
        }
        if set.is_empty() {
            return None;
        }
        self.bare = set.clone();
        let spelled = self.spellings(user);
        self.bare.clear();
        for text in spelled {
            let text = replace(&text, |reg| values.iter().find(|(known, _)| *known == reg).map(|(_, value)| value.clone()));
            if self.accepts_alike(&text, at..user + 1) {
                return Some((text, user + 1));
            }
        }
        None
    }

    /// `pos1.x = 0`, `pos1.y = 500` and the overlay that takes `pos1`, as one line that says `(0, 500)`. Only
    /// where nothing after it reads what those lines left in `pos1`.
    fn placed(&mut self, at: usize, end: usize) -> Option<(String, usize)> {
        let code = |name: &str| self.native.atlas.op(name).map(|op| op.code);
        let axes = [code("position_set_x")?, code("position_set_y")?, code("position_set_z")?];
        // Native's own `pos1.init()` first: then the position is a new one, as `(x, y)` makes it
        let made = self.ops[at].code == code("init_position")? && self.ops[at].args.len() == 1;
        let start = at + usize::from(made);
        let place = self.ops.get(start)?.args.first()?.clone();
        let Arg::Int(number) = place else { return None };
        if !(0..REGISTERS).contains(&number) || made && self.ops[at].args[0] != place {
            return None;
        }
        // x, y and maybe z, in that order: a line says one list of operations, whichever record it is in
        let mut user = start;
        while user < end && user - start < 3 && self.ops[user].code == axes[user - start] && self.ops[user].args.first() == Some(&place) {
            user += 1;
        }
        if user - start < 2 || user >= end {
            return None;
        }
        let order: Vec<usize> = (start..user).collect();
        // what takes only the x and y of a position; a new one, for whatever else takes a position (so that one
        // text never stands for both)
        let taker = &self.ops[user];
        let name = &self.native.op_of(taker.code)?.name;
        let mut at_place = taker.args.iter().enumerate().filter(|(_, arg)| **arg == place).map(|(n, _)| n);
        let (Some(k), None) = (at_place.next(), at_place.next()) else { return None };
        let overlay = PLACED.contains(&name.as_str());
        let fits = if made { !overlay && self.native.takes_position(taker.code, k) && !name.starts_with("position_") } else { overlay && k + 1 == taker.args.len() };
        if !fits {
            return None;
        }
        let values: Vec<&Arg> = order.iter().map(|i| self.ops[*i].args.get(1)).collect::<Option<_>>()?;
        if values.contains(&&place) || !self.place_free(number, at, user + 1, user - start, made) {
            return None;
        }
        self.bare = vec![Reg::Position(number)];
        let word = self.arg(user, k + 1).text;
        let said: Vec<String> = order.iter().map(|i| self.arg(*i, 2).text).collect();
        let spelled = self.spellings(user);
        self.bare.clear();
        if said.iter().any(|text| text.contains([',', '"'])) {
            return None;
        }
        let pair = format!("({})", said.join(", "));
        for text in spelled {
            if text.matches(&word).count() != 1 || !says(&text, &word) {
                continue;
            }
            let text = text.replace(&word, &pair);
            if self.accepts_alike(&text, at..user + 1) {
                return Some((text, user + 1));
            }
        }
        None
    }

    /// Does nothing read position register `number` that the lines `at..from` set the first `axes` axes of (all of
    /// it, when `made`)? A loop
    /// they stand in comes round again; what follows them may set those axes anew.
    fn place_free(&self, number: i64, at: usize, from: usize, axes: usize, made: bool) -> bool {
        if self.native.any_position(self.ops) {
            return false;
        }
        let codes = &self.native.codes;
        let place = Arg::Int(number);
        let takes = |op: &Op| {
            let Some(info) = self.native.op_of(op.code) else { return op.args.contains(&place) };
            let signature: Vec<&str> = info.signature.split('<').skip(1).map(|part| part.split('>').next().unwrap_or("")).collect();
            op.args.iter().enumerate().any(|(n, arg)| *arg == place && signature.get(n).is_none_or(|param| param.contains("pos") || param.contains("destination")))
        };
        // a loop the lines stand in: its lines before them come again after them
        let mut depth = 0usize;
        for (i, op) in self.ops[..at].iter().enumerate().rev() {
            let opens = op.code == codes.try_begin || self.native.op_of(op.code).is_some_and(|info| info.name.starts_with("try_for_"));
            if op.code == codes.try_end {
                depth += 1;
            } else if opens && depth > 0 {
                depth -= 1;
            } else if opens && op.code != codes.try_begin {
                let read = match self.together.registers {
                    Some(registers) => registers.reads_first(self.native, &self.ops[i + 1..at]).contains(&Reg::Position(number)),
                    None => self.ops[i..at].iter().any(|op| op.args.first() == Some(&place) || takes(op)),
                };
                if read {
                    return false;
                }
            }
        }
        let code = |name: &str| self.native.atlas.op(name).map(|op| op.code);
        let set_axes = [code("position_set_x"), code("position_set_y"), code("position_set_z")];
        let whole = [code("init_position"), code("copy_position")];
        // what each open `try` or loop has set anew: an arm or a loop may not run, so what it sets counts
        // only inside it
        // a new position is the same as Native's again only once something makes it anew
        let mut frames: Vec<Vec<bool>> = vec![vec![false; axes + usize::from(made)]];
        for op in &self.ops[from..] {
            if op.code == codes.call_script {
                let reads = |registers: &Registers, script: &str| registers.any_position(script) || registers.needs(script).contains(&Reg::Position(number));
                match (self.together.registers, op.args.first()) {
                    (Some(registers), Some(Arg::Str(script))) if !reads(registers, script) || frames.last().is_some_and(|set| set.iter().all(|done| *done)) => continue,
                    _ => return false,
                }
            }
            let set = frames.last().cloned().unwrap_or_default();
            if op.code == codes.try_begin || self.native.op_of(op.code).is_some_and(|info| info.name.starts_with("try_for_")) {
                frames.push(set);
                continue;
            }
            if op.code == codes.else_try {
                // the arm before it did not run on this way through
                if frames.len() > 1 {
                    frames.pop();
                    let outer = frames.last().cloned().unwrap_or_default();
                    frames.push(outer);
                }
                continue;
            }
            if op.code == codes.try_end {
                if frames.len() > 1 {
                    frames.pop();
                }
                continue;
            }
            let done = set.iter().all(|done| *done);
            if op.args.first() == Some(&place) {
                if let Some(axis) = set_axes.iter().position(|axis| *axis == Some(op.code)) {
                    if let Some(frame) = frames.last_mut().filter(|_| axis < axes) {
                        frame[axis] = true;
                    }
                    continue;
                }
                let gets = self.native.op_of(op.code).is_some_and(|info| info.name.contains("get_position"));
                if (whole.contains(&Some(op.code)) || gets) && !op.args[1..].contains(&place) {
                    if let Some(frame) = frames.last_mut() {
                        frame.iter_mut().for_each(|axis| *axis = true);
                    }
                    continue;
                }
            }
            if takes(op) && !done {
                return false;
            }
            if frames.len() == 1 && done {
                // past this, the position is the same as Native's
                return true;
            }
        }
        !self.together.outside.contains(&Reg::Position(number))
    }

    /// `x = a`, `x *= b`, `x /= 100` as `x = a * b / 100`.
    fn worked_out(&mut self, at: usize, end: usize) -> Option<(String, usize)> {
        let first = &self.ops[at];
        let place = first.args.first()?;
        let info = self.native.op_of(first.code)?;
        let number = matches!(place, Arg::Str(text) if text.starts_with([':', '$'])) || matches!(register_of(place), Some(Reg::Number(_)));
        if !number || !info.lhs || info.name.starts_with("val_") {
            return None;
        }
        let mut last = at;
        while let Some(op) = self.ops.get(last + 1).filter(|_| last + 1 < end) {
            let step = self.native.op_of(op.code).and_then(|op| op.name.strip_prefix("val_"));
            let known = matches!(step, Some("add" | "sub" | "mul" | "div" | "mod" | "min" | "max" | "clamp" | "abs"));
            if !known || op.args.first() != Some(place) || op.args[1..].contains(place) {
                break;
            }
            last += 1;
        }
        let name = self.arg(at, 1).text;
        for start in self.value(at) {
            for stop in (at + 1..=last).rev() {
                // how tightly the text so far holds together: a sum, a product, a single value
                let (mut text, mut holds) = match (start.infix, start.text.contains(['+', '-', '|', '&'])) {
                    (false, _) => (start.text.clone(), 3),
                    (true, true) => (start.text.clone(), 1),
                    (true, false) => (start.text.clone(), 2),
                };
                for i in at + 1..=stop {
                    let step = self.native.op_of(self.ops[i].code)?.name.strip_prefix("val_")?;
                    let given: Vec<Text> = (2..=self.ops[i].args.len()).map(|n| self.arg(i, n)).collect();
                    let sign = match step {
                        "add" => "+",
                        "sub" => "-",
                        "mul" => "*",
                        "div" => "/",
                        "mod" => "%",
                        _ => {
                            let given: String = given.iter().map(|text| format!(", {}", text.text)).collect();
                            (text, holds) = (format!("{step}({text}{given})"), 3);
                            continue;
                        }
                    };
                    let own = if matches!(step, "add" | "sub") { 1 } else { 2 };
                    if holds < own {
                        text = format!("({text})");
                    }
                    (text, holds) = (format!("{text} {sign} {}", given.first()?.held()), own);
                }
                let text = format!("{name} = {text}");
                if text.len() <= WIDE && self.accepts_alike(&text, at..stop + 1) {
                    return Some((text, stop + 1));
                }
            }
        }
        None
    }

    fn accepts_alike(&mut self, text: &str, range: std::ops::Range<usize>) -> bool {
        let Ok(stmts) = syntax::parse(text, self.native.atlas.speaks()) else { return false };
        let [stmt] = stmts.as_slice() else { return false };
        let (native, want) = (self.native, &self.ops[range]);
        self.block.forget_fills();
        self.block.attempt(|block| block.line(stmt), |got| alike(native, want, got))
    }

    /// The conditions an arm opens with, as one `if` head; answers where its body starts.
    fn head(&mut self, mut at: usize, end: usize, depth: usize) -> (Option<String>, usize) {
        let mut parts: Vec<String> = Vec::new();
        while let Some((text, next)) = self.condition(at, end) {
            parts.push(text);
            at = next;
        }
        if parts.is_empty() {
            return (None, at);
        }
        let one_line = parts.iter().map(String::len).sum::<usize>() + 5 * parts.len() + 4 * depth;
        let grouped: Vec<String> =
            if parts.len() > 1 { parts.iter().map(|part| if part.contains(" or ") { format!("({part})") } else { part.clone() }).collect() } else { parts };
        let joint = if one_line > WIDE { format!(" and\n{}", "    ".repeat(depth + 2)) } else { " and ".to_owned() };
        (Some(wrap_lists(&grouped.join(&joint), depth)), at)
    }

    fn loop_head(&mut self, at: usize) -> Option<String> {
        let op = &self.ops[at];
        let name = &self.native.op_of(op.code)?.name;
        let var = local(op.args.first()?)?;
        let over = name.strip_prefix("try_for_")?;
        let mut tries = Vec::new();
        if let (Some(way), [_, _, _]) = (over.strip_prefix("range"), op.args.as_slice()) {
            let way = if way.is_empty() { "" } else { " backwards" };
            if let Some(stem) = self.stem(at, 2) {
                tries.push(format!("for {var} in {stem}{way}"));
            }
            let (lo, hi) = (self.arg(at, 2), self.arg(at, 3));
            tries.push(format!("for {var} in {}..{}{way}", lo.held(), hi.held()));
        } else if op.args.len() == 1 {
            tries.push(format!("for {var} in {over}"));
        } else {
            let given: Vec<String> = (2..=op.args.len()).map(|n| self.arg(at, n).text).collect();
            tries.push(format!("for {var} in {over}({})", given.join(", ")));
        }
        tries.into_iter().find(|head| {
            let want = std::slice::from_ref(&self.ops[at]);
            let Ok(stmts) = syntax::parse(&format!("{head} {{ }}"), self.native.atlas.speaks()) else { return false };
            let [syntax::Stmt { kind: syntax::Kind::For { var, over, backwards, .. }, .. }] = stmts.as_slice() else { return false };
            self.block.attempt(|block| block.loop_head(var, over, *backwards), |got| got == want)
        })
    }

    /// `towns` when operands `at` and `at + 1` are the kit's `towns_begin` and `towns_end`.
    fn stem(&self, i: usize, n: usize) -> Option<&'t str> {
        let stem = (self.names)(i, n)?.strip_suffix("_begin")?;
        ((self.names)(i, n + 1)?.strip_suffix("_end")? == stem && self.native.ranges.contains(stem)).then_some(stem)
    }

    // ---- proving -------------------------------------------------------------------------------------

    fn accepts(&mut self, text: &str, range: std::ops::Range<usize>) -> bool {
        let Ok(stmts) = syntax::parse(text, self.native.atlas.speaks()) else { return false };
        let [stmt] = stmts.as_slice() else { return false };
        let want = &self.ops[range];
        self.block.attempt(|block| block.line(stmt), |got| same(want, got))
    }

    fn accepts_condition(&mut self, text: &str, range: std::ops::Range<usize>) -> bool {
        let Ok(cond) = syntax::parse_condition(text, self.native.atlas.speaks()) else { return false };
        let want = &self.ops[range];
        self.block.attempt(|block| block.cond(&cond), |got| same(want, got))
    }

    /// The operation by its own name, flags and all. Nothing can go wrong with this one.
    fn raw(&mut self, i: usize, depth: usize) -> Option<()> {
        let op = &self.ops[i];
        let info = self.native.op_of(op.code)?;
        let marks = std::mem::replace(&mut self.marks, true);
        let args: Vec<String> = (1..=op.args.len()).map(|n| self.arg(i, n).text).collect();
        self.marks = marks;
        let mut text = format!("{}({})", info.name, args.join(", "));
        if self.native.is_flag(op.code, self.native.codes.neg) {
            text = format!("neg({text})");
        }
        if self.native.is_flag(op.code, self.native.codes.next) {
            text = format!("this_or_next({text})");
        }
        self.accepts(&text, i..i + 1).then(|| self.line(depth, &text))
    }

    // ---- values --------------------------------------------------------------------------------------

    /// Operand `n` (from 1) of `ops[i]`.
    fn arg(&self, i: usize, n: usize) -> Text {
        let name = (self.names)(i, n);
        if let Some(nickname) = self.nickname(i, n, name) {
            return Text::plain(nickname.to_owned());
        }
        match &self.ops[i].args[n - 1] {
            Arg::Int(value) => {
                if (REG0..REG0 + REGISTERS).contains(value) {
                    return Text::plain(format!("reg{}", value - REG0));
                }
                if let Some(name) = name {
                    let infix = name.contains(['|', '+', '-']);
                    let said: Vec<&str> = name.split_inclusive(['|', '+', '-']).collect();
                    let text: String = said
                        .iter()
                        .map(|part| match part.find(['|', '+', '-']) {
                            Some(at) => format!("{} {} ", self.native.atlas.said(part[..at].trim()), &part[at..]),
                            None => self.native.atlas.said(part.trim()).to_owned(),
                        })
                        .collect();
                    if syntax::parse_condition(&text, self.native.atlas.speaks()).is_ok_and(|cond| matches!(&cond, syntax::Cond::Test(expr) if self.block.value_of(expr) == Some(*value))) {
                        return Text { text, infix };
                    }
                }
                if n == 2
                    && self.native.op_of(self.ops[i].code).is_some_and(|op| op.name == "eq")
                    && self.ops[i].args.first().and_then(local).is_some_and(|name| self.sexes.contains(name))
                    && let Some(name) = ["tf_male", "tf_female"].into_iter().find(|name| self.native.constant(name) == Some(Arg::Int(*value)))
                {
                    return Text::plain(self.native.atlas.said(name).to_owned());
                }
                // a text register the source wrote as its bare number
                if n == 1 && (0..REGISTERS).contains(value) && self.native.op_of(self.ops[i].code).is_some_and(|op| op.name.starts_with("str_store_")) {
                    return Text::plain(format!("s{value}"));
                }
                let color = self.param(i, n).is_some_and(|param| param.contains("color") || param.contains("colour"));
                Text::plain(if color && *value > 9 { format!("0x{value:06X}") } else { value.to_string() })
            }
            Arg::Str(text) => Text::plain(match text.split_at_checked(1) {
                Some((":", local)) => {
                    if self.block.is_set(local) || n == 1 && self.native.op_of(self.ops[i].code).is_some_and(|op| op.lhs) {
                        local.to_owned()
                    } else {
                        format!("local.{local}")
                    }
                }
                Some(("$", global)) => {
                    let said = self.native.atlas.said_global(global);
                    if self.native.atlas.has_global(global) && word_like(said) && !self.native.words.is_head(said) {
                        said.to_owned()
                    } else {
                        format!("global.{global}")
                    }
                }
                Some(("@", words)) => {
                    let words = if self.marks { words } else { words.strip_prefix("{!}").filter(|rest| !self.says_too(rest)).unwrap_or(words) };
                    quote(&replace(words, |reg| self.nicknames.get(&(i, reg, false)).filter(|_| !self.bare.contains(&reg)).cloned()))
                }
                _ => match name.filter(|name| self.native.bounds.get(*name) == Some(&self.ops[i].args[n - 1])) {
                    Some(bound) => bound.to_owned(),
                    None => self.reference(text),
                },
            }),
        }
    }

    /// Does the block have this text without a `{!}` as well? Then the mark has to stay.
    fn says_too(&self, words: &str) -> bool {
        self.ops.iter().flat_map(|op| &op.args).any(|arg| matches!(arg, Arg::Str(text) if text.strip_prefix('@') == Some(words)))
    }

    /// The name of the register operand `n` is.
    fn nickname(&self, i: usize, n: usize, name: Option<&str>) -> Option<&str> {
        let arg = &self.ops[i].args[n - 1];
        if let Some((Register::Position, at)) = name.and_then(register)
            && *arg == Arg::Int(at)
        {
            return self.called(i, n, Reg::Position(at));
        }
        let reg = register_of(arg)?;
        if let (Reg::Text(number), Arg::Int(_)) = (reg, arg) {
            let stored = n == 1 && self.native.op_of(self.ops[i].code).is_some_and(|op| op.name.starts_with("str_store_"));
            if !stored && !name.and_then(register).is_some_and(|(kind, at)| kind == Register::Text && at == number) {
                return None;
            }
        }
        self.called(i, n, reg)
    }

    fn called(&self, i: usize, n: usize, reg: Reg) -> Option<&str> {
        let given = self.nicknames.get(&(i, reg, true)).filter(|_| n == 1);
        given.or_else(|| self.nicknames.get(&(i, reg, false))).filter(|_| !self.bare.contains(&reg)).map(String::as_str)
    }

    /// `true` and `false` for a place that only ever is yes or no.
    fn yes_or_no(&self, place: &str, value: &Arg, text: String) -> String {
        match value {
            Arg::Int(0) if self.block.is_flag(place) => "false".to_owned(),
            Arg::Int(1) if self.block.is_flag(place) => "true".to_owned(),
            _ => text,
        }
    }

    fn param(&self, i: usize, n: usize) -> Option<&'n str> {
        let op = self.native.op_of(self.ops[i].code)?;
        self.native.words.params.get(&op.name)?.get(n - 1).map(String::as_str)
    }

    /// `trp_player` -> `troop.player`.
    fn reference(&self, text: &str) -> String {
        let atlas = self.native.atlas;
        let named = text.split_once('_').and_then(|(tag, rest)| {
            let head = crate::lower::singular(atlas.table_for_tag(tag)?);
            let head = if atlas.speaks() { super::words::head_said(&head).to_owned() } else { head };
            [atlas.game_name(text), Some(rest)].into_iter().flatten().find_map(|name| {
                let back = (word_like(name) || register(name).is_some()).then(|| self.native.reference_of(&head, name))??;
                (back == text).then(|| format!("{head}.{name}"))
            })
        });
        named.unwrap_or_else(|| format!("kit({})", quote(text)))
    }

    /// `object.word`, `kind(object).word`.
    fn member(&self, object: &Text, kind: &str, rest: &str) -> Vec<String> {
        let held = object.held();
        let mut out = Vec::new();
        if held.starts_with(|c: char| c.is_ascii_alphabetic() || c == '(') {
            out.push(format!("{held}.{rest}"));
        }
        out.push(format!("{kind}({}).{rest}", object.text));
        out
    }

    /// The spellings of `word` with the operands of `ops[i]`, the place it answers into left out.
    /// `put` replaces operand texts (a value written in place of the local that carried it).
    fn word(&self, i: usize, word: &Word, put: &dyn Fn(usize) -> Option<Text>) -> Vec<String> {
        let count = self.ops[i].args.len();
        if count > word.parts.len() {
            return Vec::new();
        }
        let text = |n: usize| put(n).unwrap_or_else(|| self.arg(i, n));
        let (mut object, mut value, mut given) = (None, None, Vec::new());
        for (n, part) in word.parts.iter().enumerate().take(count) {
            match part {
                Part::Dest => {}
                Part::Object => object = Some(text(n + 1)),
                Part::Value => value = Some(text(n + 1).text),
                Part::Given(_) => given.push(text(n + 1).text),
            }
        }
        if word.has_object() != object.is_some() {
            return Vec::new();
        }
        let call = if given.is_empty() && word.role != Role::Run { word.word.clone() } else { format!("{}({})", word.word, given.join(", ")) };
        let mut out = match object {
            Some(object) => self.member(&object, &word.subject, &call),
            // `message("…")` says it all
            None if word.subject == "display" && word.word == "message" => vec![call],
            None => vec![format!("{}.{call}", word.subject)],
        };
        if word.role == Role::Set {
            let Some(value) = value else { return Vec::new() };
            out.iter_mut().for_each(|text| *text = format!("{text} = {value}"));
        }
        out
    }

    /// The spellings of the value `ops[i]` works out, the nicest first.
    fn values(&self, i: usize) -> Vec<Text> {
        let op = &self.ops[i];
        let Some(info) = self.native.op_of(op.code) else { return Vec::new() };
        let mut out = Vec::new();
        let sign = match info.name.as_str() {
            "store_add" => "+",
            "store_sub" => "-",
            "store_mul" => "*",
            "store_div" => "/",
            "store_mod" => "%",
            "store_or" => "|",
            "store_and" => "&",
            _ => "",
        };
        if !sign.is_empty() && op.args.len() == 3 {
            out.push(Text { text: format!("{} {sign} {}", self.arg(i, 2).held(), self.arg(i, 3).held()), infix: true });
        }
        for word in self.native.words.of_op(&info.name).iter().filter(|word| word.role == Role::Get && word.word != "slot") {
            out.extend(self.word(i, word, &|_| None).into_iter().map(Text::plain));
        }
        if let (Some(space), [_, _, _]) = (info.name.strip_suffix("_get_slot"), op.args.as_slice()) {
            out.extend(self.slot(i, space, 2, 3).into_iter().map(Text::plain));
        }
        if !op.args.is_empty() {
            let given: Vec<String> = (2..=op.args.len()).map(|n| self.arg(i, n).text).collect();
            out.push(Text::plain(format!("{}({})", info.name, given.join(", "))));
        }
        out
    }

    /// [`Self::values`] as another line can hold them: an operation's own name is worth a line of its own.
    fn carried(&self, i: usize) -> Vec<Text> {
        if self.ops[i].code == self.native.codes.assign {
            return Vec::new();
        }
        let mut out = self.values(i);
        if out.len() > 1 || self.native.op_of(self.ops[i].code).is_some_and(|op| op.name.ends_with("_get_slot")) {
            out.pop();
        }
        out
    }

    /// `center.lord`: the slot in operand `slot` of the thing in operand `object`.
    fn slot(&self, i: usize, space: &str, object: usize, slot: usize) -> Vec<String> {
        let (object, kind) = (self.arg(i, object), self.native.words.subject_of_space(space));
        let by_number = self.member(&object, kind, &format!("slots[{}]", self.arg(i, slot).text))
            .into_iter()
            .flat_map(|text| [text.replacen(".slots[", "[", 1), text])
            .collect::<Vec<_>>();
        let Some(name) = (self.names)(i, slot).filter(|name| word_like(name)) else { return by_number };
        let mut out = Vec::new();
        let short = self.native.words.slot_word(name);
        for word in if short == name { vec![name] } else { vec![short, name] } {
            out.extend(self.member(&object, kind, word));
        }
        // `troop(x).occupation` says more than `x.slot_troop_occupation`
        out.sort_by_key(|text| text.ends_with(name) && short != name);
        out.extend(by_number);
        out
    }

    fn call(&self, i: usize) -> Option<String> {
        let op = &self.ops[i];
        let Some(Arg::Str(script)) = op.args.first() else { return None };
        let name = script.strip_prefix("script_")?;
        let params = self.native.script_params(name)?;
        let given: Vec<String> = (2..=op.args.len())
            .map(|n| {
                let text = self.arg(i, n).text;
                let bare = text.trim_start_matches('-').starts_with(|c: char| c.is_ascii_digit());
                match params.get(n - 2) {
                    Some(param) if bare => format!("{param} = {text}"),
                    _ => text,
                }
            })
            .collect();
        let clashes = self.native.atlas.op(name).is_some() || syntax::KEYWORDS.contains(&name);
        Some(format!("{}{name}({})", if clashes { "script." } else { "" }, given.join(", ")))
    }

    /// The register the script `ops[i]` calls leaves its text in.
    fn text_left(&self, i: usize) -> Option<i64> {
        let op = &self.ops[i];
        let Some(Arg::Str(script)) = op.args.first().filter(|_| op.code == self.native.codes.call_script) else { return None };
        self.native.text_of(script)
    }

    /// `words = some_text(…)`, `ui.text(some_text(…))`: the call and the line that takes its text.
    fn call_with_text(&mut self, at: usize, end: usize) -> Option<(String, usize)> {
        let number = self.text_left(at)?;
        let op = self.ops.get(at + 1).filter(|_| at + 1 < end)?;
        let copies = op.args.len() == 2 && op.args[1] == Arg::Int(number) && op.args[0] != Arg::Int(number) && self.native.op_of(op.code)?.name == "str_store_string_reg";
        let call = self.call(at)?;
        if copies {
            let text = format!("{} = {call}", self.arg(at + 1, 1).text);
            return self.accepts(&text, at..at + 2).then_some((text, at + 2));
        }
        let place = self.arg(at + 1, text_taker(self.native, op, number)? + 1).text;
        for text in self.spellings(at + 1) {
            if text.matches(&place).count() == 1 && says(&text, &place) {
                let text = text.replacen(&place, &call, 1);
                if self.accepts(&text, at..at + 2) {
                    return Some((text, at + 2));
                }
            }
        }
        None
    }

    /// `x = script(…)`: the call and the line that takes its answer out of `reg0`.
    fn call_with_answer(&mut self, at: usize, end: usize) -> Option<(String, usize)> {
        if let Some((text, next)) = self.call_with_text(at, end) {
            return Some((text, next));
        }
        let codes = &self.native.codes;
        let next = self.ops.get(at + 1).filter(|_| at + 1 < end)?;
        if self.ops[at].code != codes.call_script || next.code != codes.assign || next.args.get(1) != Some(&Arg::Int(REG0)) {
            return None;
        }
        let text = format!("{} = {}", self.arg(at + 1, 1).text, self.call(at)?);
        self.accepts(&text, at..at + 2).then_some((text, at + 2))
    }

    /// The spellings of the statement `ops[i]`, the nicest first.
    fn spellings(&self, i: usize) -> Vec<String> {
        let op = &self.ops[i];
        let Some(info) = self.native.op_of(op.code) else { return Vec::new() };
        let mut out = Vec::new();
        if op.code == self.native.codes.call_script {
            // what it is for is seen where its text is kept
            out.extend(self.text_left(i).and_then(|number| Some(format!("s{number} = {}", self.call(i)?))));
            out.extend(self.call(i));
        }
        let mut plain = false;
        if op.args.len() == 2 {
            plain = matches!(info.name.as_str(), "assign" | "str_store_string" | "str_store_string_reg" | "copy_position");
            let (place, value) = (self.arg(i, 1).text, self.arg(i, 2).text);
            let value = if info.name == "assign" { self.yes_or_no(&place, &op.args[1], value) } else { value };
            match info.name.as_str() {
                "assign" | "str_store_string" | "str_store_string_reg" | "copy_position" => out.push(format!("{place} = {value}")),
                "val_add" => out.push(format!("{place} += {value}")),
                "val_sub" => out.push(format!("{place} -= {value}")),
                "val_mul" => out.push(format!("{place} *= {value}")),
                "val_div" => out.push(format!("{place} /= {value}")),
                "val_mod" => out.push(format!("{place} %= {value}")),
                _ => {}
            }
        }
        if let Some(name) = info.name.strip_prefix("val_").filter(|name| matches!(*name, "max" | "min" | "clamp" | "abs")) {
            let given: Vec<String> = (1..=op.args.len()).map(|n| self.arg(i, n).text).collect();
            out.push(format!("{} = {name}({})", self.arg(i, 1).text, given.join(", ")));
        }
        if let (Some(space), [_, _, _]) = (info.name.strip_suffix("_set_slot"), op.args.as_slice()) {
            let value = self.arg(i, 3).text;
            let flag = match &op.args[1] {
                Arg::Int(slot) => format!("{space}.{slot}"),
                Arg::Str(_) => String::new(),
            };
            let named = self.yes_or_no(&flag, &op.args[2], value.clone());
            out.extend(self.slot(i, space, 1, 2).into_iter().map(|place| if place.ends_with(']') { format!("{place} = {value}") } else { format!("{place} = {named}") }));
        }
        for word in self.native.words.of_op(&info.name).iter().filter(|word| matches!(word.role, Role::Set | Role::Run)) {
            out.extend(self.word(i, word, &|_| None));
        }
        let to_register = matches!(op.args.first(), Some(Arg::Int(_)))
            && (info.name.starts_with("str_store_") || self.native.words.of_op(&info.name).iter().any(|word| word.parts.first() == Some(&Part::Dest)));
        if info.lhs || to_register {
            let place = self.arg(i, 1).text;
            let reads: Vec<String> = self.values(i).into_iter().map(|value| format!("{place} = {}", value.text)).collect();
            // `s5 = town.name` before what the operation is called
            let at = if info.name.starts_with("val_") { out.len() } else { usize::from(plain) };
            out.splice(at..at, reads.iter().take(reads.len().saturating_sub(1)).cloned());
            out.extend(reads.last().cloned());
        }
        out
    }

    // ---- conditions ----------------------------------------------------------------------------------

    fn is_test(&self, i: usize) -> bool {
        self.native.op_of(self.ops[i].code).is_some_and(|op| op.can_fail && !op.lhs)
    }

    /// One condition from `ops[at]` on: a test, an `or` chain, a script that can fail, each with the
    /// values worked out just for it written in place.
    fn condition(&mut self, at: usize, end: usize) -> Option<(String, usize)> {
        if at < end && self.ops[at].code == self.native.codes.call_script {
            let text = self.call(at)?;
            let can_fail = matches!(self.ops[at].args.first(), Some(Arg::Str(name)) if name.starts_with("script_cf_"));
            if can_fail && self.accepts_condition(&text, at..at + 1) {
                return Some((text, at + 1));
            }
        }
        // values only the test right after them uses
        let mut first = at;
        while first < end && !self.is_test(first) {
            let op = &self.ops[first];
            let carried = op.args.first().and_then(local).is_some_and(|name| self.uses[name] == 2);
            let answers = op.code == self.native.codes.call_script;
            if first - at >= 3 || !(answers || carried && self.native.op_of(op.code).is_some_and(|op| op.lhs) && !self.is_loop(first)) {
                return None;
            }
            first += 1;
        }
        if first >= end {
            return None;
        }
        let next = self.native.codes.next;
        let mut last = first;
        while self.native.is_flag(self.ops[last].code, next) {
            last += 1;
            if last >= end || !self.is_test(last) {
                return None;
            }
        }
        let carried: Vec<Vec<Text>> = (at..first)
            .map(|i| if self.ops[i].code == self.native.codes.call_script { self.call(i).map(Text::plain).into_iter().collect() } else { self.carried(i) })
            .collect();
        // Every carried value has a few spellings; the first that holds for the whole line wins, so each
        // is tried on its own with the others at their best.
        if at == first && last > first {
            let tests: Vec<Vec<String>> = (first..=last).map(|i| self.tests(i, at, first, &[])).collect();
            if let Some(text) = self.chain(first, last, &tests) {
                return Some((text, last + 1));
            }
        }
        let widest = carried.iter().map(Vec::len).max().unwrap_or(1).max(1);
        for pick in 0..widest {
            let chosen: Option<Vec<Text>> =
                carried.iter().map(|texts| texts.get(pick).or(texts.last()).cloned()).collect();
            let Some(chosen) = chosen else { break };
            let tests: Vec<Vec<String>> = (first..=last).map(|i| self.tests(i, at, first, &chosen)).collect();
            let depth = tests.iter().map(Vec::len).max().unwrap_or(0);
            for n in 0..depth {
                let parts: Option<Vec<String>> = tests.iter().map(|texts| texts.get(n).or(texts.last()).cloned()).collect();
                let Some(parts) = parts else { break };
                let text = parts.join(" or ");
                if at < first && text.len() > WIDE {
                    continue;
                }
                if self.accepts_condition(&text, at..last + 1) {
                    return Some((text, last + 1));
                }
            }
        }
        None
    }

    /// An `or` chain, each test chosen by itself. One value against many reads as `x in [a, b, c]`.
    fn chain(&mut self, first: usize, last: usize, tests: &[Vec<String>]) -> Option<String> {
        let mut parts = Vec::new();
        for (texts, i) in tests.iter().zip(first..=last) {
            let want = Op { code: self.ops[i].code & !self.native.codes.next, args: self.ops[i].args.clone() };
            let found = texts.iter().find(|text| {
                let Ok(cond) = syntax::parse_condition(text, self.native.atlas.speaks()) else { return false };
                let mut fits = false;
                self.block.attempt(|block| block.cond(&cond), |got| {
                    fits = got == std::slice::from_ref(&want);
                    false
                });
                fits
            })?;
            parts.push(found.clone());
        }
        let sides: Option<Vec<(&str, &str)>> = parts.iter().map(|part| part.split_once(" == ")).collect();
        if let Some(sides) = sides.filter(|sides| sides.iter().all(|side| side.0 == sides[0].0)) {
            let items: Vec<&str> = sides.iter().map(|side| side.1).collect();
            let text = format!("{} in [{}]", sides[0].0, items.join(", "));
            if self.accepts_condition(&text, first..last + 1) {
                return Some(text);
            }
        }
        let text = parts.join(" or ");
        self.accepts_condition(&text, first..last + 1).then_some(text)
    }

    /// The spellings of the test `ops[i]`; `carried` are the values `ops[from..to]` work out for it.
    fn tests(&self, i: usize, from: usize, to: usize, carried: &[Text]) -> Vec<String> {
        let op = &self.ops[i];
        let Some(info) = self.native.op_of(op.code) else { return Vec::new() };
        let neg = self.native.is_flag(op.code, self.native.codes.neg);
        let put = |n: usize| -> Option<Text> {
            let arg = &op.args[n - 1];
            (from..to).zip(carried).find_map(|(at, text)| {
                let source = &self.ops[at];
                let hit = if source.code == self.native.codes.call_script { *arg == Arg::Int(REG0) } else { source.args.first() == Some(arg) && local(arg).is_some() };
                hit.then(|| text.clone())
            })
        };
        let arg = |n: usize| put(n).unwrap_or_else(|| self.arg(i, n));
        let mut out = Vec::new();
        let compare = |sign: &'static str| match (sign, neg) {
            ("==", true) => "!=",
            (">=", true) => "<",
            (">", true) => "<=",
            (sign, _) => sign,
        };
        let sign = match info.name.as_str() {
            "eq" => "==",
            "ge" => ">=",
            "gt" => ">",
            _ => "",
        };
        if let ("eq", false, [_, Arg::Int(than @ (0 | 1))]) = (info.name.as_str(), neg, op.args.as_slice())
            && put(1).is_none()
        {
            let value = arg(1).text;
            if self.block.is_flag(&value) {
                out.push(if *than == 1 { value } else { format!("not {value}") });
            }
        }
        if let ("eq", false, [Arg::Int(1), Arg::Int(than @ (0 | 1))]) = (info.name.as_str(), neg, op.args.as_slice()) {
            out.push(if *than == 1 { "true" } else { "false" }.to_owned());
        }
        if !sign.is_empty() && op.args.len() == 2 {
            out.push(format!("{} {} {}", arg(1).text, compare(sign), arg(2).text));
        }
        if info.name == "is_between" && op.args.len() == 3 {
            let word = if neg { "not in" } else { "in" };
            if let Some(stem) = self.stem(i, 2) {
                out.push(format!("{} {word} {stem}", arg(1).text));
            }
            out.push(format!("{} {word} {}..{}", arg(1).text, arg(2).held(), arg(3).held()));
        }
        for (ending, sign) in [("_slot_eq", "=="), ("_slot_ge", ">=")] {
            if let (Some(space), [_, _, _]) = (info.name.strip_suffix(ending), op.args.as_slice()) {
                let value = arg(3).text;
                let slots = match put(1) {
                    None => self.slot(i, space, 1, 2),
                    Some(object) => match (self.names)(i, 2) {
                        Some(name) => self.member(&object, self.native.words.subject_of_space(space), self.native.words.slot_word(name)),
                        None => Vec::new(),
                    },
                };
                if let (false, "_slot_eq", Arg::Int(number), Arg::Int(than @ (0 | 1))) = (neg, ending, &op.args[1], &op.args[2])
                    && self.block.is_flag(&format!("{space}.{number}"))
                {
                    out.extend(slots.iter().filter(|slot| !slot.ends_with(']')).map(|slot| if *than == 1 { slot.clone() } else { format!("not {slot}") }));
                }
                out.extend(slots.into_iter().map(|slot| format!("{slot} {} {value}", compare(sign))));
            }
        }
        let not = if neg { "not " } else { "" };
        for word in self.native.words.of_op(&info.name).iter().filter(|word| word.role == Role::Test) {
            out.extend(self.word(i, word, &put).into_iter().map(|text| format!("{not}{text}")));
        }
        if !sign.is_empty() && from < to && op.args.len() == 2 {
            // `eq(x.lord, y)` says less than the two lines it would save
            return out;
        }
        let given: Vec<String> = (1..=op.args.len()).map(|n| arg(n).text).collect();
        out.push(format!("{not}{}({})", info.name, given.join(", ")));
        out
    }
}

/// A long line breaks after a comma of its `[…]` lists, and after `or`.
fn wrap_lists(text: &str, depth: usize) -> String {
    let mut out = String::new();
    let mut width = 4 * depth;
    let (mut in_text, mut in_list) = (false, false);
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        match c {
            '"' => in_text = !in_text,
            '[' if !in_text => in_list = true,
            ']' if !in_text => in_list = false,
            '\n' => width = 0,
            _ => {}
        }
        out.push(c);
        width += 1;
        let after_or = !in_text && c == ' ' && out.ends_with(" or ");
        if !in_text && width > WIDE - 20 && (in_list && c == ',' || after_or) && rest.len() > 24 {
            let end = out.trim_end().len();
            out.truncate(end);
            out.push('\n');
            out.push_str(&"    ".repeat(depth + 2));
            width = 4 * (depth + 2);
            rest = rest[1..].trim_start_matches(' ');
            continue;
        }
        rest = &rest[c.len_utf8()..];
    }
    out
}

fn word_like(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        && !syntax::KEYWORDS.contains(&name)
        && !matches!(register(name), Some((Register::Reg, _)))
}
