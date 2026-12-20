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
    if let Some(registers) = together.registers {
        let order = gathered(native, &original, registers, &together.outside);
        if !order.is_sorted() {
            let moved: Vec<Op> = order.iter().map(|i| original[*i].clone()).collect();
            let plain = write_ordered(native, &original, names, script, together);
            if let Some((text, mut exact)) = write_ordered(native, &moved, &|op, arg| names(order[op], arg), script, together)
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
    for (structured, answers) in [(true, script.is_some() && together.registers.is_some()), (true, false), (false, false)] {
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
        Writer { native, ops, names, script, block: Block::new(native), uses, together, sexes, answers: false, exact: Exact::default(), out: String::new() }
    }

    fn restart(&mut self) {
        self.block = Block::new(self.native);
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
                    self.body(body, stop, depth + 1, tail && close + 1 == end)?;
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
                        self.line(depth, &format!("{head} {{"));
                        self.body(at + 1, close, depth + 1, false)?;
                        self.block.ops.push(self.ops[close].clone());
                        self.line(depth, "}");
                        return Some(close + 1);
                    }
                }
            }
        }
        if let Some((text, next)) = self.condition(at, end) {
            self.line(depth, &wrap_lists(&format!("require {text}"), depth));
            return Some(next);
        }
        if self.together.registers.is_some() {
            if let Some((text, next)) = self.filled_in(at, end).or_else(|| self.worked_out(at, end)) {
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
        for text in self.spellings(at) {
            if self.accepts(&text, at..at + 1) {
                let text = self.answer(text, tail && at + 1 == end);
                self.line(depth, &text);
                return Some(at + 1);
            }
        }
        self.raw(at, depth)?;
        Some(at + 1)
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
        let copies = op.code == self.native.codes.assign || self.native.op_of(op.code).is_some_and(|op| op.name == "str_store_string");
        if op.args.len() == 2 && copies { vec![self.arg(i, 2)] } else { self.carried(i) }
    }

    /// `s4 = center.name` and the line that says `{s4}`, as one line that says `{center.name}`.
    fn filled_in(&mut self, at: usize, end: usize) -> Option<(String, usize)> {
        let mut set: Vec<Reg> = Vec::new();
        let mut user = at;
        loop {
            let op = self.ops.get(user).filter(|_| user < end)?;
            let says: Vec<Reg> =
                op.args.iter().filter_map(|arg| if let Arg::Str(text) = arg { text.strip_prefix('@') } else { None }).flat_map(mentioned).collect();
            if !set.is_empty() && set.iter().all(|reg| says.contains(reg)) {
                break;
            }
            // one more value for the text, worked out by itself
            let info = self.native.op_of(op.code)?;
            let reg = op.args.first().and_then(register_of)?;
            let fits = match reg {
                Reg::Text(_) => info.name.starts_with("str_store_"),
                Reg::Number(_) => info.lhs && !info.name.starts_with("val_"),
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
                let Ok(stmts) = syntax::parse(&format!("{place} = {text}")) else { return false };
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
        for text in self.spellings(user) {
            let text = replace(&text, |reg| values.iter().find(|(known, _)| *known == reg).map(|(_, value)| value.clone()));
            if self.accepts_alike(&text, at..user + 1) {
                return Some((text, user + 1));
            }
        }
        None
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
        let Ok(stmts) = syntax::parse(text) else { return false };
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
            let Ok(stmts) = syntax::parse(&format!("{head} {{ }}")) else { return false };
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
        let Ok(stmts) = syntax::parse(text) else { return false };
        let [stmt] = stmts.as_slice() else { return false };
        let want = &self.ops[range];
        self.block.attempt(|block| block.line(stmt), |got| same(want, got))
    }

    fn accepts_condition(&mut self, text: &str, range: std::ops::Range<usize>) -> bool {
        let Ok(cond) = syntax::parse_condition(text) else { return false };
        let want = &self.ops[range];
        self.block.attempt(|block| block.cond(&cond), |got| same(want, got))
    }

    /// The operation by its own name, flags and all. Nothing can go wrong with this one.
    fn raw(&mut self, i: usize, depth: usize) -> Option<()> {
        let op = &self.ops[i];
        let info = self.native.op_of(op.code)?;
        let args: Vec<String> = (1..=op.args.len()).map(|n| self.arg(i, n).text).collect();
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
        match &self.ops[i].args[n - 1] {
            Arg::Int(value) => {
                if (REG0..REG0 + REGISTERS).contains(value) {
                    return Text::plain(format!("reg{}", value - REG0));
                }
                if let Some(name) = name {
                    let infix = name.contains(['|', '+', '-']);
                    let text = name.replace('|', " | ").replace('+', " + ").replace('-', " - ");
                    if syntax::parse_condition(&text).is_ok_and(|cond| matches!(&cond, syntax::Cond::Test(expr) if self.block.value_of(expr) == Some(*value))) {
                        return Text { text, infix };
                    }
                }
                if n == 2
                    && self.native.op_of(self.ops[i].code).is_some_and(|op| op.name == "eq")
                    && self.ops[i].args.first().and_then(local).is_some_and(|name| self.sexes.contains(name))
                    && let Some(name) = ["tf_male", "tf_female"].into_iter().find(|name| self.native.constant(name) == Some(Arg::Int(*value)))
                {
                    return Text::plain(name.to_owned());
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
                    if self.native.atlas.has_global(global) && word_like(global) && !self.native.words.is_head(global) {
                        global.to_owned()
                    } else {
                        format!("global.{global}")
                    }
                }
                Some(("@", words)) => quote(words),
                _ => match name.filter(|name| self.native.bounds.get(*name) == Some(&self.ops[i].args[n - 1])) {
                    Some(bound) => bound.to_owned(),
                    None => self.reference(text),
                },
            }),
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
        let mut out = self.values(i);
        if out.len() > 1 || self.native.op_of(self.ops[i].code).is_some_and(|op| op.name.ends_with("_get_slot")) {
            out.pop();
        }
        out
    }

    /// `center.lord`: the slot in operand `slot` of the thing in operand `object`.
    fn slot(&self, i: usize, space: &str, object: usize, slot: usize) -> Vec<String> {
        let (object, kind) = (self.arg(i, object), self.native.words.subject_of_space(space));
        let by_number = self.member(&object, kind, &format!("slots[{}]", self.arg(i, slot).text));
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

    /// `x = script(…)`: the call and the line that takes its answer out of `reg0`.
    fn call_with_answer(&mut self, at: usize, end: usize) -> Option<(String, usize)> {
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
            out.extend(self.call(i));
        }
        let mut plain = false;
        if op.args.len() == 2 {
            plain = matches!(info.name.as_str(), "assign" | "str_store_string" | "str_store_string_reg" | "copy_position");
            let (place, value) = (self.arg(i, 1).text, self.arg(i, 2).text);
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
            out.extend(self.slot(i, space, 1, 2).into_iter().map(|place| format!("{place} = {value}")));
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
            let at = usize::from(plain);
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
                let Ok(cond) = syntax::parse_condition(text) else { return false };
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
