//! Native's blocks in the shape a person would give them, before they are written.
//!
//! In the kit a condition stands anywhere, and what it stops depends on what is around it: the rest of a loop's
//! turn, the rest of an `if`, or the way to the `else`. Here such a condition becomes an `if` of its own where
//! that does the same, so the text has one meaning for one form. The new operations do what the old ones did;
//! the writer keeps the old ones for a block nobody touches.

use std::collections::{HashMap, HashSet};

use super::tidy::{mentioned, register_of, Reg, Registers};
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

/// What to call the values a block keeps in registers: `{hero_name}` says more than `{s4}`. A value something
/// outside the block counts on keeps its register's number, since the number is what the two agree on.
/// By (operation, register, does the operation give the value?).
pub(super) fn nicknames(
    native: &Native,
    ops: &[Op],
    names: super::write::Names,
    registers: &Registers,
    outside: &HashSet<Reg>,
    taken: &HashMap<String, Reg>,
    shared: &HashMap<Reg, String>,
    legal: &dyn Fn(&str) -> bool,
    script: bool,
) -> HashMap<(usize, Reg, bool), String> {
    let webs = super::flow::webs(native, ops, registers, outside, shared, script);
    let mut said: Vec<Option<String>> = Vec::new();
    let mut used: HashMap<String, Reg> = HashMap::new();
    for (n, (reg, made)) in webs.made.iter().enumerate() {
        if let Some(name) = webs.shared.get(&n) {
            used.insert(name.clone(), *reg);
            said.push(Some(name.clone()));
            continue;
        }
        let name = Namer { native, ops, names, webs: &webs, said: &said }.best(*reg, made);
        let free = |name: &String| legal(name) && taken.get(name).is_none_or(|known| known == reg) && used.get(name).is_none_or(|known| known == reg);
        let found = std::iter::once(name.clone()).chain((2..60).map(|n| format!("{name}_{n}"))).find(free);
        if let Some(name) = &found {
            used.insert(name.clone(), *reg);
        }
        said.push(found);
    }
    webs.each().filter_map(|(at, web)| Some((at, said[web].clone()?))).collect()
}

/// Names for what a menu works out before it is shown and its options read: by register. `taken`: what the locals
/// of its blocks are called.
pub fn kept_names(native: &Native, ops: &[Op], names: super::write::Names, registers: &Registers, outside: &HashSet<Reg>, taken: &HashSet<String>) -> HashMap<Reg, String> {
    let wanted: HashMap<Reg, String> = outside.iter().filter(|reg| !matches!(reg, Reg::Position(_))).map(|reg| (*reg, String::new())).collect();
    let webs = super::flow::webs(native, ops, registers, &HashSet::new(), &wanted, false);
    let mut said: Vec<Option<String>> = Vec::new();
    let mut out: HashMap<Reg, String> = HashMap::new();
    for (n, (reg, made)) in webs.made.iter().enumerate() {
        let name = Namer { native, ops, names, webs: &webs, said: &said }.best(*reg, made);
        if !webs.shared.contains_key(&n) || made.is_empty() {
            said.push(Some(name));
            continue;
        }
        let free = |name: &String| !taken.contains(name) && !native.is_taken(name) && super::register(name).is_none() && !matches!(name.as_str(), "result" | "playername") && !out.values().any(|known| known == name);
        let found = std::iter::once(name.clone()).chain((2..60).map(|n| format!("{name}_{n}"))).find(free);
        if let Some(name) = &found {
            out.insert(*reg, name.clone());
        }
        said.push(found);
    }
    out
}

fn plain_name(reg: Reg) -> &'static str {
    match reg {
        Reg::Text(_) => "words",
        Reg::Number(_) => "number",
        Reg::Position(_) => "position",
    }
}

/// `Damage to Player:` -> `damage_to_player`: at most four words.
fn slug(text: &str) -> Option<String> {
    let mut words: Vec<String> = Vec::new();
    for word in text.trim_start_matches("{!}").split(|c: char| !c.is_ascii_alphanumeric()).filter(|word| !word.is_empty()).take(4) {
        words.push(word.to_ascii_lowercase());
    }
    let out = words.join("_");
    (out.len() > 2 && out.len() <= 32 && out.starts_with(|c: char| c.is_ascii_alphabetic()) && !text.contains('{')).then_some(out)
}

/// Finds a name for what an operation puts into a register.
struct Namer<'x, 'n, 'a, 't> {
    native: &'n Native<'a>,
    ops: &'x [Op],
    names: super::write::Names<'t>,
    webs: &'x super::flow::Webs,
    /// what the values before this one are called
    said: &'x [Option<String>],
}

impl Namer<'_, '_, '_, '_> {
    /// The thing operand `n` (from 0) is about: `:cur_troop_no` -> `cur_troop`.
    fn whose(&self, op: usize, n: usize) -> Option<String> {
        match self.ops[op].args.get(n)? {
            Arg::Str(text) if text.starts_with([':', '$']) => {
                let name = if let Some(global) = text.strip_prefix('$') { self.native.atlas.said_global(global) } else { &text[1..] };
                let name = name.trim_start_matches("g_");
                Some(name.strip_suffix("_no").or(name.strip_suffix("_id")).unwrap_or(name).to_owned())
            }
            Arg::Str(text) if text.starts_with('@') => None,
            Arg::Str(text) => self.native.atlas.game_name(text).map(str::to_owned).or_else(|| text.split_once('_').map(|(_, name)| name.to_owned())),
            arg => {
                let reg = register_of(arg)?;
                self.said.get(self.webs.get(op, reg, false)?)?.clone()
            }
        }
    }

    /// The name for a value made by the operations `made`.
    fn best(&self, reg: Reg, made: &[usize]) -> String {
        let given: Vec<String> = made.iter().filter_map(|op| self.name_of(*op, reg)).collect();
        let yes_or_no = |op: &usize| self.ops[*op].code == self.native.codes.assign && matches!(self.ops[*op].args.get(1), Some(Arg::Int(0 | 1)));
        let name = match given.as_slice() {
            [] if made.len() > 1 && made.iter().all(yes_or_no) => Some("flag".to_owned()),
            [] => match made {
                [only] => self.by_words(*only).filter(|_| matches!(reg, Reg::Text(_))),
                _ => None,
            },
            [first, more @ ..] => {
                // a value that is made in several ways: what the ways have in common
                let last = |name: &str| name.rsplit('_').next().unwrap_or(name).to_owned();
                if more.iter().all(|name| name == first) {
                    Some(first.clone())
                } else {
                    Some(last(first)).filter(|end| end.len() > 2 && more.iter().all(|name| last(name) == *end))
                }
            }
        };
        name.filter(|name| name.starts_with(|c: char| c.is_ascii_lowercase())).unwrap_or_else(|| plain_name(reg).to_owned())
    }

    /// The first words of the text operand 2 is, or of the text it names.
    fn by_words(&self, op: usize) -> Option<String> {
        let Arg::Str(text) = self.ops[op].args.get(1)? else { return None };
        match text.strip_prefix('@') {
            Some(words) => slug(words),
            None => self.native.texts_of(text).first().and_then(|words| slug(words)),
        }
        .map(|words| format!("{words}_text"))
    }

    /// `None` when the operation does not tell: a bare number, a bare text.
    fn name_of(&self, at: usize, reg: Reg) -> Option<String> {
        let op = &self.ops[at];
        let info = self.native.op_of(op.code).map_or("", |op| op.name.as_str());
        if let Reg::Position(_) = reg {
            // `agent_get_position` with `:player_agent` -> `player_agent_position`
            let what = info.strip_suffix("_get_position")?;
            return Some(format!("{}_position", self.whose(at, 1).unwrap_or_else(|| what.to_owned())));
        }
        if info.starts_with("str_store_") && info.contains("name") {
            return Some(self.whose(at, 1).map_or("name".to_owned(), |whose| if whose.ends_with("name") { whose } else { format!("{whose}_name") }));
        }
        // `create_text_overlay` -> the words it shows
        if let Some(what) = info.strip_prefix("create_") {
            let kind = match what.split("_overlay").next().unwrap_or(what) {
                "image_button" | "button" | "game_button" | "in_game_button" => "button",
                "listbox" => "list",
                other => other,
            };
            let about = match op.args.get(1) {
                Some(Arg::Str(text)) if text.starts_with('@') => match mentioned(text).as_slice() {
                    [] => slug(&text[1..]),
                    // a text that shows one value: `{reg0}` -> `ping_text`
                    [shown, ..] => self.webs.get(at, *shown, false).and_then(|web| self.said.get(web)?.clone()).filter(|name| !name.starts_with(plain_name(*shown))),
                },
                Some(Arg::Str(text)) if text.starts_with("str_") => self.native.texts_of(text).first().and_then(|words| slug(words)),
                Some(Arg::Str(text)) if text.starts_with("mesh_") => Some(text[5..].to_owned()),
                _ => self.whose(at, 1),
            };
            let about = about.map(|name| name.strip_suffix("_text").or(name.strip_suffix("_shown")).unwrap_or(&name).to_owned());
            return Some(match about.filter(|name| name.len() <= 32) {
                Some(name) if name.ends_with(kind) => name,
                Some(name) => format!("{name}_{kind}"),
                None => format!("{kind}_overlay"),
            });
        }
        if let Reg::Text(_) = reg {
            return info.strip_prefix("str_store_").filter(|what| !what.contains("string") && !what.contains("quick")).map(str::to_owned);
        }
        if op.code == self.native.codes.assign {
            // what a script just answered
            if op.args.get(1) == Some(&Arg::Int(super::REG0))
                && let Some(call) = at.checked_sub(1).map(|n| &self.ops[n]).filter(|call| call.code == self.native.codes.call_script)
                && let Some(Arg::Str(script)) = call.args.first()
            {
                let name = script.trim_start_matches("script_").trim_start_matches("cf_").trim_start_matches("game_");
                return Some(name.strip_prefix("get_").or(name.strip_prefix("calculate_")).unwrap_or(name).to_owned());
            }
            // a copy, made for a text to show
            return self.whose(at, 1).filter(|_| !matches!(op.args.get(1), Some(Arg::Str(text)) if !text.starts_with([':', '$']))).map(|name| if name.ends_with("_shown") { name } else { format!("{name}_shown") });
        }
        if info.contains("_get_slot") {
            let (Some(slot), Some((kind, _))) = ((self.names)(at, 3), info.split_once("_get_slot")) else { return None };
            let slot = slot.strip_prefix("slot_")?;
            return Some(slot.strip_prefix(&format!("{kind}_")).unwrap_or(slot).to_owned());
        }
        if let Some((_, what)) = info.split_once("_get_") {
            return Some(what.to_owned());
        }
        let what = info.strip_prefix("store_").or(info.strip_prefix("get_"))?;
        (!matches!(what, "add" | "sub" | "mul" | "div" | "mod" | "or" | "and" | "pow" | "sin" | "cos" | "tan" | "sqrt" | "asin" | "acos" | "atan" | "atan2")).then(|| match what {
            "random_in_range" => "random".to_owned(),
            other => other.to_owned(),
        })
    }
}
