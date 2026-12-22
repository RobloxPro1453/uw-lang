//! Which value of a register each operation reads.
//!
//! Native keeps one thing after the other in `reg0`: a ping, then the text that shows it. Those are two values
//! and get two names ([`names`]). The names say what must stay apart: when a modder changes the block,
//! [`strays`] finds the names whose register no longer holds their value where it is read.

use std::collections::{BTreeSet, HashMap, HashSet};

use super::tidy::{axis_set, makes_position, mentioned, register_of, Reg, Registers};
use super::{Arg, Native, Op};

/// Who gave a register its value: 0 is what it held before the block, `n + 1` operation `n`.
type From = BTreeSet<usize>;
type State = HashMap<Reg, From>;

/// What one operation does with registers.
#[derive(Default)]
struct Touch {
    reads: Vec<Reg>,
    /// read by number: by a script, a text of the game or the engine
    foreign: Vec<Reg>,
    gives: Option<Reg>,
    /// gives it a value made of the one it had
    changes: bool,
    /// a script it calls may give these another value
    spoils: Vec<Reg>,
}

#[derive(Default)]
pub(super) struct Flow {
    /// (operation, register it reads) -> who may have set it
    pub uses: HashMap<(usize, Reg), From>,
    /// the same where the block is over
    pub ends: State,
    touches: Vec<Touch>,
}

struct Walk<'x, 'n, 'a> {
    native: &'n Native<'a>,
    ops: &'x [Op],
    flow: Flow,
}

fn join(into: &mut State, from: &State) {
    let start = From::from([0]);
    for (reg, own) in into.iter_mut().filter(|(reg, _)| !from.contains_key(reg)) {
        let _ = reg;
        own.insert(0);
    }
    for (reg, more) in from {
        into.entry(*reg).or_insert_with(|| start.clone()).extend(more);
    }
}

/// `join`, where `into` may be a place nothing has reached yet.
fn meet(into: &mut Option<State>, from: &State) {
    match into {
        Some(state) => join(state, from),
        None => *into = Some(from.clone()),
    }
}

impl Flow {
    pub fn new(native: &Native, ops: &[Op], registers: Option<&Registers>) -> Flow {
        let touches = ops.iter().map(|op| touch(native, op, registers)).collect();
        let mut walk = Walk { native, ops, flow: Flow { touches, ..Flow::default() } };
        let mut stops = None;
        let end = walk.run(0, ops.len(), Some(State::new()), &mut stops);
        for state in [end, stops].into_iter().flatten() {
            join_end(&mut walk.flow.ends, &state);
        }
        walk.flow
    }
}

/// At the end only what the block itself gave is of interest.
fn join_end(into: &mut State, from: &State) {
    for (reg, more) in from {
        into.entry(*reg).or_default().extend(more);
    }
}

impl Walk<'_, '_, '_> {
    /// From `at` up to `end`; `stops` gathers the states an operation may break off with.
    fn run(&mut self, mut at: usize, end: usize, mut state: Option<State>, stops: &mut Option<State>) -> Option<State> {
        let codes = &self.native.codes;
        while at < end {
            let op = &self.ops[at];
            let looped = self.native.op_of(op.code).is_some_and(|info| info.name.starts_with("try_for_"));
            if !looped && op.code != codes.try_begin {
                self.step(at, &mut state, stops);
                at += 1;
                continue;
            }
            let (starts, close) = self.arms(at, end);
            if looped {
                self.step(at, &mut state, stops);
                // round and round until nothing new comes in
                loop {
                    let mut broken = None;
                    let mut out = state.clone();
                    let after = self.run(at + 1, close, state.clone(), &mut broken);
                    for more in [after, broken].into_iter().flatten() {
                        meet(&mut out, &more);
                    }
                    if out == state {
                        break;
                    }
                    state = out;
                }
            } else {
                let mut out = None;
                let mut entry = state;
                for (n, start) in starts.iter().enumerate() {
                    let stop = starts.get(n + 1).map_or(close, |next| next - 1);
                    let mut broken = None;
                    if let Some(after) = self.run(*start, stop, entry.take(), &mut broken) {
                        meet(&mut out, &after);
                    }
                    entry = broken;
                }
                if let Some(rest) = entry {
                    meet(&mut out, &rest);
                }
                state = out;
            }
            at = close + 1;
        }
        state
    }

    /// Where the arms of the block `ops[at]` opens start, and its `try_end`.
    fn arms(&self, at: usize, end: usize) -> (Vec<usize>, usize) {
        let codes = &self.native.codes;
        let (mut depth, mut starts) = (0usize, vec![at + 1]);
        for i in at + 1..end {
            let code = self.ops[i].code;
            if code == codes.try_begin || self.native.op_of(code).is_some_and(|info| info.name.starts_with("try_for_")) {
                depth += 1;
            } else if code == codes.try_end {
                if depth == 0 {
                    return (starts, i);
                }
                depth -= 1;
            } else if code == codes.else_try && depth == 0 {
                starts.push(i + 1);
            }
        }
        (starts, end)
    }

    fn step(&mut self, at: usize, state: &mut Option<State>, stops: &mut Option<State>) {
        let Some(state) = state else { return };
        let op = &self.ops[at];
        let touch = &self.flow.touches[at];
        for reg in touch.reads.iter().chain(&touch.foreign).chain(touch.gives.iter().filter(|_| touch.changes)) {
            let from = state.get(reg).cloned().unwrap_or_else(|| From::from([0]));
            self.flow.uses.entry((at, *reg)).or_default().extend(from);
        }
        let called = op.code == self.native.codes.call_script;
        let fails = match op.args.first() {
            Some(Arg::Str(script)) if called => self.native.can_stop.contains(script),
            _ => self.native.op_of(op.code).is_some_and(|info| info.can_fail),
        };
        if fails {
            meet(stops, state);
        }
        for reg in touch.spoils.iter().chain(&touch.gives) {
            state.insert(*reg, From::from([at + 1]));
        }
        if fails && called {
            // it may have got some way before it stopped
            meet(stops, state);
        }
    }
}

fn touch(native: &Native, op: &Op, registers: Option<&Registers>) -> Touch {
    let mut out = Touch::default();
    let Some(info) = native.op_of(op.code) else { return out };
    let of_texts = info.name.contains("str_") || info.name.contains("string");
    let sets = info.name.starts_with("str_store_") || info.lhs;
    let changes = info.name.starts_with("val_");
    let register = |arg: &Arg| register_of(arg).filter(|reg| matches!(reg, Reg::Number(_)) || of_texts);
    let called = op.code == native.codes.call_script;
    for (n, arg) in op.args.iter().enumerate() {
        match arg {
            Arg::Str(text) if text.starts_with('@') => out.reads.extend(mentioned(text)),
            Arg::Str(text) if text.starts_with([':', '$']) => {}
            Arg::Str(script) if called && n == 0 => {
                if let Some(registers) = registers {
                    out.foreign.extend(registers.needs(script));
                    out.spoils.extend(registers.touches(script));
                }
            }
            Arg::Str(thing) => out.foreign.extend(native.texts_of(thing).iter().flat_map(|text| mentioned(text))),
            arg if n == 0 && sets => {
                out.gives = register(arg);
                out.changes = changes;
            }
            arg => {
                if let Some(reg) = register(arg) {
                    // an operation or script may take the number itself
                    let by_number = called || matches!(reg, Reg::Text(_)) && !info.name.starts_with("str_") && info.name != "display_message";
                    if by_number { out.foreign.push(reg) } else { out.reads.push(reg) }
                }
            }
        }
        if let Arg::Int(k) = arg
            && (0..super::REGISTERS).contains(k)
            && native.takes_position(op.code, n)
        {
            let reg = Reg::Position(*k);
            if n == 0 && makes_position(&info.name) {
                out.gives = Some(reg);
            } else if n == 0 && axis_set(&info.name).is_some() {
                (out.gives, out.changes) = (Some(reg), true);
            } else {
                out.reads.push(reg);
            }
        }
    }
    out
}

/// The values of a block's registers that may have a name of their own.
pub(super) struct Webs {
    /// (operation, register, does it give it?) -> which value
    at: HashMap<(usize, Reg, bool), usize>,
    /// the operations that give the value, for each
    pub made: Vec<(Reg, Vec<usize>)>,
    /// those the record's other blocks have too, with the name all of them say
    pub shared: HashMap<usize, String>,
}

impl Webs {
    pub fn each(&self) -> impl Iterator<Item = ((usize, Reg, bool), usize)> + '_ {
        self.at.iter().map(|(at, web)| (*at, *web))
    }

    pub fn get(&self, op: usize, reg: Reg, gives: bool) -> Option<usize> {
        self.at.get(&(op, reg, gives)).copied()
    }
}

/// `outside`: what something reads after the block, by its number. In a script (`script`) that is what any of its
/// callers may read, mostly by chance: a value the script itself reads has a name all the same.
pub(super) fn webs(native: &Native, ops: &[Op], registers: &Registers, outside: &HashSet<Reg>, shared: &HashMap<Reg, String>, script: bool) -> Webs {
    let flow = Flow::new(native, ops, Some(registers));
    // a position whose number is worked out may be any of them
    let named_positions = !native.any_position(ops)
        && !ops.iter().any(|op| op.code == native.codes.call_script && matches!(op.args.first(), Some(Arg::Str(script)) if registers.any_position(script)));
    let before: HashSet<Reg> = registers.reads_first(native, ops).into_iter().filter(|reg| matches!(reg, Reg::Position(_))).collect();
    let mut group: HashMap<(usize, Reg), (usize, Reg)> = HashMap::new();
    fn top(group: &HashMap<(usize, Reg), (usize, Reg)>, mut node: (usize, Reg)) -> (usize, Reg) {
        while let Some(next) = group.get(&node) {
            node = *next;
        }
        node
    }
    let mut kept: Vec<(usize, Reg)> = Vec::new();
    let mut first: HashMap<(usize, Reg), (usize, Reg)> = HashMap::new();
    for ((op, reg), from) in &flow.uses {
        let touch = &flow.touches[*op];
        let changed = touch.changes && touch.gives == Some(*reg);
        let mut nodes: Vec<(usize, Reg)> = from.iter().filter(|from| **from > 0 || shared.contains_key(reg)).map(|from| (*from, *reg)).collect();
        if changed {
            nodes.push((op + 1, *reg));
        }
        let unset = from.contains(&0) && !shared.contains_key(reg) && (nodes.is_empty() || changed && nodes.len() == 1 && !matches!(reg, Reg::Position(_)) || before.contains(reg));
        let Some(head) = nodes.first().copied() else { continue };
        for node in &nodes[1..] {
            let (a, b) = (top(&group, head), top(&group, *node));
            if a != b {
                group.insert(b, a);
            }
        }
        if unset || touch.foreign.contains(reg) {
            kept.push(head);
        }
        first.insert((*op, *reg), head);
    }
    let read: HashSet<(usize, Reg)> = first.iter().filter(|((op, reg), _)| flow.touches[*op].reads.contains(reg)).map(|(_, node)| top(&group, *node)).collect();
    for reg in shared.keys() {
        for from in flow.ends.get(reg).into_iter().flatten() {
            let (a, b) = (top(&group, (0, *reg)), top(&group, (*from, *reg)));
            if a != b {
                group.insert(b, a);
            }
        }
    }
    // a script answers in `reg0`, whether or not the game asks it
    let answer = Some(Reg::Number(0)).filter(|reg| script && !outside.contains(reg));
    for reg in outside.iter().filter(|reg| !shared.contains_key(reg)).chain(&answer) {
        let by_chance = match reg {
            Reg::Number(0) => answer.is_some(),
            Reg::Position(_) => false,
            _ => script,
        };
        let own = |node: &(usize, Reg)| by_chance && read.contains(&top(&group, *node));
        kept.extend(flow.ends.get(reg).into_iter().flatten().filter(|from| **from > 0).map(|from| (*from, *reg)).filter(|node| !own(node)));
    }
    for (op, touch) in flow.touches.iter().enumerate() {
        kept.extend(touch.spoils.iter().map(|reg| (op + 1, *reg)));
    }
    let kept: HashSet<(usize, Reg)> = kept.into_iter().map(|node| top(&group, node)).collect();
    let mut out = Webs { at: HashMap::new(), made: Vec::new(), shared: HashMap::new() };
    let mut number: HashMap<(usize, Reg), usize> = HashMap::new();
    for (op, touch) in flow.touches.iter().enumerate() {
        let Some(reg) = touch.gives else { continue };
        let web = top(&group, (op + 1, reg));
        if kept.contains(&web) || matches!(reg, Reg::Position(_)) && !named_positions {
            continue;
        }
        let n = *number.entry(web).or_insert_with(|| {
            out.made.push((reg, Vec::new()));
            out.made.len() - 1
        });
        out.made[n].1.push(op);
        out.at.insert((op, reg, true), n);
    }
    let mut known: Vec<(&Reg, &String)> = shared.iter().collect();
    known.sort();
    for (reg, name) in known {
        let web = top(&group, (0, *reg));
        if !kept.contains(&web) {
            let n = *number.entry(web).or_insert_with(|| {
                out.made.push((*reg, Vec::new()));
                out.made.len() - 1
            });
            out.shared.insert(n, name.clone());
        }
    }
    for ((op, reg), node) in first {
        if let Some(n) = number.get(&top(&group, node)) {
            out.at.insert((op, reg, false), *n);
        }
    }
    out
}

/// The register numbers nothing in the game uses, for telling two names of one register apart.
pub(super) const SPARE: std::ops::Range<i64> = 68..128;

/// `ops` is a block as it compiles; `apart` the same block with some names in registers of their own (`names`:
/// that register -> the one the name shares). Which of them do not find their value in the shared one?
/// `kept`: those a reader outside the block knows by their name.
pub(super) fn strays(native: &Native, ops: &[Op], apart: &[Op], names: &HashMap<Reg, Reg>, kept: &HashSet<Reg>, registers: &Registers, outside: &HashSet<Reg>) -> HashSet<Reg> {
    let (shared, own) = (Flow::new(native, ops, Some(registers)), Flow::new(native, apart, Some(registers)));
    let mut out = HashSet::new();
    if ops.len() != apart.len() {
        out.extend(names.keys());
        return out;
    }
    let mut check = |reg: Reg, from: &From, there: Option<&From>| {
        if there == Some(from) {
            return;
        }
        match names.get(&reg) {
            Some(_) => drop(out.insert(reg)),
            None => out.extend(names.iter().filter(|(_, other)| **other == reg).map(|(own, _)| *own)),
        }
    };
    for ((op, reg), from) in &own.uses {
        check(*reg, from, shared.uses.get(&(*op, names.get(reg).copied().unwrap_or(*reg))));
    }
    for reg in outside {
        if let Some(mine) = kept.iter().find(|mine| names.get(mine) == Some(reg)) {
            let there = shared.ends.get(reg);
            match own.ends.get(mine) {
                Some(from) => check(*reg, from, there),
                None if there.is_some() => check(*reg, &From::new(), None),
                None => {}
            }
            continue;
        }
        if let Some(from) = own.ends.get(reg) {
            check(*reg, from, shared.ends.get(reg));
        } else if shared.ends.contains_key(reg) {
            check(*reg, &From::new(), None);
        }
    }
    out
}
