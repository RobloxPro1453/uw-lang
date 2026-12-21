//! Native's blocks in the shape a person would give them, before they are written.
//!
//! In the kit a condition stands anywhere, and what it stops depends on what is around it: the rest of a loop's
//! turn, the rest of an `if`, or the way to the `else`. Here such a condition becomes an `if` of its own where
//! that does the same, so the text has one meaning for one form. The new operations do what the old ones did;
//! the writer keeps the old ones for a block nobody touches.

use std::collections::{HashMap, HashSet};

use super::tidy::{axis_set, makes_position, mentioned, register_of, Reg, Registers};
use super::{Arg, Native, Op, REG0};

/// Where an operation stood before; `None` for a `try` this module puts in.
pub(super) type Shaped = Vec<(Op, Option<usize>)>;

/// A loop's last condition makes an `if` of the rest only when the rest is this short; else `continue` reads better.
const SHORT_REST: usize = 8;
/// So deep may `if`s go that were none in Native.
const DEEP: usize = 4;

#[derive(Debug, Clone)]
enum Node {
    One(usize),
    Try(Vec<Vec<Node>>),
    Loop(usize, Vec<Vec<Node>>),
}

struct Shaper<'n, 'a, 'x> {
    native: &'n Native<'a>,
    ops: &'x [Op],
    uses: HashMap<&'x str, usize>,
}

/// `ops` in that shape; `None` when nothing changes or their blocks do not close.
pub(super) fn shaped(native: &Native, ops: &[Op]) -> Option<Shaped> {
    let mut uses = HashMap::new();
    for arg in ops.iter().flat_map(|op| &op.args) {
        if let Arg::Str(text) = arg
            && text.starts_with(':')
        {
            *uses.entry(text.as_str()).or_default() += 1;
        }
    }
    let shaper = Shaper { native, ops, uses };
    let mut at = 0;
    let arms = shaper.parse(&mut at)?;
    let [nodes] = arms.as_slice() else { return None };
    if at != ops.len() {
        return None;
    }
    let mut out = Vec::new();
    for node in nodes {
        shaper.node(node.clone(), 0, &mut out);
    }
    let mut flat = Vec::new();
    shaper.flat(&out, &mut flat);
    let same = flat.len() == ops.len() && flat.iter().enumerate().all(|(n, (_, from))| *from == Some(n));
    (!same).then_some(flat)
}

impl Shaper<'_, '_, '_> {
    fn name(&self, i: usize) -> &str {
        self.native.op_of(self.ops[i].code).map_or("", |op| op.name.as_str())
    }

    /// The arms up to the `try_end` that closes them, or to the end.
    fn parse(&self, at: &mut usize) -> Option<Vec<Vec<Node>>> {
        let codes = &self.native.codes;
        let mut arms = vec![Vec::new()];
        while *at < self.ops.len() {
            let i = *at;
            *at += 1;
            let code = self.ops[i].code;
            if code == codes.try_end {
                *at = i;
                return Some(arms);
            }
            let node = if code == codes.else_try {
                arms.push(Vec::new());
                continue;
            } else if code == codes.try_begin || self.name(i).starts_with("try_for_") {
                let inner = self.parse(at)?;
                if self.ops.get(*at).map(|op| op.code) != Some(codes.try_end) {
                    return None;
                }
                *at += 1;
                if code == codes.try_begin { Node::Try(inner) } else { Node::Loop(i, inner) }
            } else {
                Node::One(i)
            };
            arms.last_mut().expect("there is always one").push(node);
        }
        Some(arms)
    }

    fn is_condition(&self, node: &Node) -> bool {
        let Node::One(i) = node else { return false };
        let op = &self.ops[*i];
        if op.code == self.native.codes.call_script {
            return matches!(op.args.first(), Some(Arg::Str(name)) if name.starts_with("script_cf_"));
        }
        self.native.op_of(op.code).is_some_and(|op| op.can_fail && !op.lhs)
    }

    /// Nothing in it can stop what comes after it.
    fn is_safe(&self, node: &Node) -> bool {
        let Node::One(i) = node else { return true };
        let op = &self.ops[*i];
        if op.code == self.native.codes.call_script {
            return matches!(op.args.first(), Some(Arg::Str(name)) if !self.native.can_stop.contains(name));
        }
        self.native.op_of(op.code).is_some_and(|op| !op.can_fail)
    }

    /// A condition is one with the `or`s it begins.
    fn condition_end(&self, nodes: &[Node], mut at: usize) -> usize {
        while let Some(Node::One(i)) = nodes.get(at)
            && self.native.is_flag(self.ops[*i].code, self.native.codes.next)
        {
            at += 1;
        }
        (at + 1).min(nodes.len())
    }

    /// Where the condition at `at` begins with the values worked out only for it.
    fn condition_start(&self, nodes: &[Node], at: usize, from: usize) -> usize {
        let Node::One(test) = &nodes[at] else { return at };
        let mut start = at;
        while start > from && at - start < 3 {
            let Node::One(i) = &nodes[start - 1] else { break };
            let op = &self.ops[*i];
            let carried = match op.args.first() {
                _ if op.code == self.native.codes.call_script => start == at && self.ops[*test].args.contains(&Arg::Int(REG0)) && !self.is_condition(&nodes[start - 1]),
                Some(Arg::Str(place)) if place.starts_with(':') => {
                    self.uses[place.as_str()] == 2
                        && self.native.op_of(op.code).is_some_and(|op| op.lhs && !op.name.starts_with("val_"))
                        && nodes[start..=at].iter().any(|node| matches!(node, Node::One(i) if self.ops[*i].args.iter().skip(usize::from(*i != *test)).any(|arg| matches!(arg, Arg::Str(text) if text == place))))
                }
                _ => false,
            };
            if !carried {
                break;
            }
            start -= 1;
        }
        start
    }

    /// The conditions a body opens with: where they end.
    fn opening(&self, nodes: &[Node]) -> usize {
        let mut done = 0;
        loop {
            let Some(at) = (done..nodes.len()).find(|at| self.is_condition(&nodes[*at])) else { return done };
            if self.condition_start(nodes, at, done) != done {
                return done;
            }
            done = self.condition_end(nodes, at);
        }
    }

    /// `(start, end)` of every condition after the opening ones.
    fn later(&self, nodes: &[Node]) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        let mut from = self.opening(nodes);
        while let Some(at) = (from..nodes.len()).find(|at| self.is_condition(&nodes[*at])) {
            let end = self.condition_end(nodes, at);
            out.push((self.condition_start(nodes, at, from), end));
            from = end;
        }
        out
    }

    fn body(&self, nodes: Vec<Node>, depth: usize) -> Vec<Node> {
        let mut out = Vec::new();
        for node in nodes {
            self.node(node, depth, &mut out);
        }
        out
    }

    fn node(&self, node: Node, depth: usize, out: &mut Vec<Node>) {
        match node {
            Node::One(_) => out.push(node),
            Node::Loop(head, arms) => {
                // the kit lets a loop have an `else` of its own: the turn is an `if` with one
                let nodes = if arms.len() > 1 { vec![Node::Try(arms)] } else { arms.into_iter().flatten().collect() };
                let nodes = match self.later(&nodes).last() {
                    Some((start, end)) if *end < nodes.len() && nodes.len() - end <= SHORT_REST => self.rest_as_if(nodes, *start),
                    _ => nodes,
                };
                out.push(Node::Loop(head, vec![self.body(nodes, depth)]));
            }
            Node::Try(mut arms) => {
                // what runs before the first condition runs whatever it says
                let first = arms.first_mut().expect("a try has an arm");
                match first.iter().position(|node| self.is_condition(node)) {
                    Some(at) => {
                        let start = self.condition_start(first, at, 0);
                        if start > 0 && first[..start].iter().all(|node| self.is_safe(node)) {
                            for node in first.drain(..start).collect::<Vec<_>>() {
                                self.node(node, depth, out);
                            }
                        }
                    }
                    None if arms.len() == 1 && arms[0].iter().all(|node| self.is_safe(node)) => {
                        for node in arms.remove(0) {
                            self.node(node, depth, out);
                        }
                        return;
                    }
                    None => {}
                }
                // nothing comes after the last arm, so a condition in it stops only the rest of it
                if let Some(last) = arms.pop() {
                    let last = match self.later(&last).first() {
                        Some((start, end)) if *end < last.len() && depth < DEEP => self.rest_as_if(last, *start),
                        _ => last,
                    };
                    arms.push(last);
                }
                out.push(Node::Try(arms.into_iter().map(|arm| self.body(arm, depth + 1)).collect()));
            }
        }
    }

    fn rest_as_if(&self, mut nodes: Vec<Node>, start: usize) -> Vec<Node> {
        let rest = nodes.split_off(start);
        nodes.push(Node::Try(vec![rest]));
        nodes
    }

    fn flat(&self, nodes: &[Node], out: &mut Shaped) {
        let codes = &self.native.codes;
        let mark = |code: u64| (Op { code, args: Vec::new() }, None);
        for node in nodes {
            let arms = match node {
                Node::One(i) => {
                    out.push((self.ops[*i].clone(), Some(*i)));
                    continue;
                }
                Node::Loop(head, arms) => {
                    out.push((self.ops[*head].clone(), Some(*head)));
                    arms
                }
                Node::Try(arms) => {
                    out.push(mark(codes.try_begin));
                    arms
                }
            };
            for (n, arm) in arms.iter().enumerate() {
                if n > 0 {
                    out.push(mark(codes.else_try));
                }
                self.flat(arm, out);
            }
            out.push(mark(codes.try_end));
        }
    }
}

/// What to call the registers a block fills and reads by itself: `{hero_name}` says more than `{s4}`. A register
/// something outside the block counts on keeps its number, since the number is what the two agree on.
pub(super) fn nicknames(
    native: &Native,
    ops: &[Op],
    registers: &Registers,
    outside: &HashSet<Reg>,
    taken: &HashMap<String, Reg>,
    legal: &dyn Fn(&str) -> bool,
    script: bool,
) -> HashMap<Reg, String> {
    let mut mine: HashSet<Reg> = HashSet::new();
    let mut kept: HashSet<Reg> = outside.clone();
    // a script answers in `reg0`
    if script {
        kept.insert(Reg::Number(0));
    }
    // the positions a script it called may have changed
    let mut theirs: HashSet<Reg> = HashSet::new();
    kept.extend(registers.reads_first(native, ops).into_iter().filter(|reg| matches!(reg, Reg::Position(_))));
    // a register whose number is worked out may be any of them
    let name_positions = !native.any_position(ops)
        && !ops.iter().any(|op| op.code == native.codes.call_script && matches!(op.args.first(), Some(Arg::Str(script)) if registers.any_position(script)));
    let mut given: Vec<(Reg, Vec<String>)> = Vec::new();
    for op in ops {
        let Some(info) = native.op_of(op.code) else { continue };
        let of_texts = info.name.contains("str_") || info.name.contains("string");
        let sets = info.name.starts_with("str_store_") || info.lhs;
        let changes = info.name.starts_with("val_");
        let register = |arg: &Arg| register_of(arg).filter(|reg| matches!(reg, Reg::Number(_)) || of_texts);
        let called = op.code == native.codes.call_script;
        for (n, arg) in op.args.iter().enumerate() {
            let mut read = |reg: Reg| {
                if !mine.contains(&reg) {
                    kept.insert(reg);
                }
            };
            match arg {
                Arg::Str(text) if text.starts_with('@') => mentioned(text).into_iter().for_each(&mut read),
                Arg::Str(text) if text.starts_with([':', '$']) => {}
                Arg::Str(script) if called && n == 0 => kept.extend(registers.needs(script)),
                Arg::Str(thing) => kept.extend(native.texts_of(thing).iter().flat_map(|text| mentioned(text))),
                _ if n == 0 && sets && !changes => {}
                arg => {
                    if let Some(reg) = register(arg) {
                        read(reg);
                        // an operation or script may take the number itself
                        if called || matches!(reg, Reg::Text(_)) && !info.name.starts_with("str_") && info.name != "display_message" {
                            kept.insert(reg);
                        }
                    }
                }
            }
        }
        if called && let Some(Arg::Str(script)) = op.args.first() {
            for reg in registers.touches(script) {
                mine.remove(&reg);
            }
        }
        // a position is named where the block makes it itself, and nothing it calls has a hand in it
        if name_positions {
            let makes = makes_position(&info.name);
            for (n, arg) in op.args.iter().enumerate() {
                if let Arg::Int(k) = arg
                    && !(n == 0 && makes)
                    && native.takes_position(op.code, n)
                    && theirs.contains(&Reg::Position(*k))
                {
                    kept.insert(Reg::Position(*k));
                }
            }
            if called && let Some(Arg::Str(script)) = op.args.first() {
                theirs.extend(registers.touches(script).into_iter().filter(|reg| matches!(reg, Reg::Position(_))));
            }
            if (makes || axis_set(&info.name).is_some())
                && let Some(Arg::Int(k)) = op.args.first()
                && (0..super::REGISTERS).contains(k)
            {
                let reg = Reg::Position(*k);
                if makes {
                    theirs.remove(&reg);
                }
                let name = name_of(native, op, reg);
                match given.iter_mut().find(|(known, _)| *known == reg) {
                    // an axis changed is still the same position
                    Some(_) if !makes => {}
                    Some((_, names)) => names.push(name),
                    None => given.push((reg, vec![name])),
                }
            }
        }
        if sets && !changes
            && let Some(reg) = op.args.first().and_then(register)
        {
            mine.insert(reg);
            let name = name_of(native, op, reg);
            match given.iter_mut().find(|(known, _)| *known == reg) {
                Some((_, names)) => names.push(name),
                None => given.push((reg, vec![name])),
            }
        }
    }
    let mut out: HashMap<Reg, String> = HashMap::new();
    for (reg, names) in given.into_iter().filter(|(reg, _)| !kept.contains(reg)) {
        // a register used for one thing after the other has no name that fits them all
        let name = if names.iter().all(|name| *name == names[0]) {
            names[0].clone()
        } else if names.iter().all(|name| name.ends_with("name")) {
            "name".to_owned()
        } else if names.iter().all(|name| name.ends_with("_overlay")) {
            "overlay".to_owned()
        } else if matches!(reg, Reg::Position(_)) && names.iter().all(|name| name.ends_with("agent_position")) {
            "agent_position".to_owned()
        } else {
            plain_name(reg).to_owned()
        };
        let free = |name: &String| legal(name) && taken.get(name).is_none_or(|known| *known == reg) && !out.values().any(|known| known == name);
        let found = std::iter::once(name.clone()).chain((2..40).map(|n| format!("{name}_{n}"))).find(free);
        if let Some(name) = found {
            out.insert(reg, name);
        }
    }
    out
}

fn plain_name(reg: Reg) -> &'static str {
    match reg {
        Reg::Text(_) => "text",
        Reg::Number(_) => "number",
        Reg::Position(_) => "position",
    }
}

/// A name for what `op` puts into `reg`.
fn name_of(native: &Native, op: &Op, reg: Reg) -> String {
    let info = native.op_of(op.code).map_or("", |op| op.name.as_str());
    let whose = match op.args.get(1) {
        Some(Arg::Str(text)) if text.starts_with([':', '$']) => {
            let name = text[1..].trim_start_matches("g_");
            Some(name.strip_suffix("_no").or(name.strip_suffix("_id")).unwrap_or(name).to_owned())
        }
        Some(Arg::Str(text)) if !text.starts_with('@') => {
            native.atlas.game_name(text).map(str::to_owned).or_else(|| text.split_once('_').map(|(_, name)| name.to_owned()))
        }
        _ => None,
    };
    if let Reg::Position(_) = reg {
        // `agent_get_position` with `:player_agent` -> `player_agent_position`
        return match info.strip_suffix("_get_position") {
            Some(what) => format!("{}_position", whose.as_deref().filter(|_| matches!(op.args.get(1), Some(Arg::Str(_)))).unwrap_or(what)),
            None => plain_name(reg).to_owned(),
        };
    }
    if info.starts_with("str_store_") && info.contains("name") {
        return whose.map_or("name".to_owned(), |whose| format!("{whose}_name"));
    }
    // `create_text_overlay` -> `text_overlay`
    if let Some(what) = info.strip_prefix("create_").filter(|what| what.ends_with("_overlay")) {
        return what.to_owned();
    }
    if matches!(reg, Reg::Number(_))
        && let Some((_, what)) = info.split_once("_get_")
        && !what.contains("slot")
    {
        return what.to_owned();
    }
    plain_name(reg).to_owned()
}
