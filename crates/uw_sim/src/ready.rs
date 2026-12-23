//! A script made ready to run. What an operation is, where its variables lie and where its block ends do not
//! change, so they are looked up once and not every time it runs.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use crate::known::Known;
use crate::{globals, host, SimError};

/// The values of a script's local variables; an operand holds its variable's place here.
pub(crate) type Locals = [i64];

/// A variable of a script: its name, and its place among the script's locals or in [`crate::Globals`].
#[derive(Clone)]
pub(crate) struct Var {
    pub name: Arc<str>,
    pub place: usize,
}

/// Only the name, so that an error message reads as the operand is written.
impl fmt::Debug for Var {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.name.fmt(f)
    }
}

/// [`crate::Arg`] with its variables found.
#[derive(Debug, Clone)]
pub(crate) enum Arg {
    Int(i64),
    Local(Var),
    Global(Var),
    Reg(u8),
    Name(String),
    Text(String),
}

/// [`crate::Op`] with everything about it that is the same on every run.
#[derive(Debug, Clone)]
pub(crate) struct Op {
    pub known: Known,
    pub neg: bool,
    pub this_or_next: bool,
    /// It is in [`host::RECORDED_ONLY`].
    pub recorded_only: bool,
    /// It works on a rough model.
    pub rough: bool,
    /// Its first operand outside reg0..reg127.
    pub bad_register: Option<u8>,
    /// Where it takes a string id.
    pub string_at: Option<usize>,
    /// For `try_begin` and `else_try`: the next `else_try` of the block.
    pub next_else: Option<usize>,
    /// For what opens or parts a block: its `try_end`.
    pub end: usize,
    pub args: Vec<Arg>,
    pub name: String,
}

#[derive(Debug)]
pub(crate) struct Script {
    pub ops: Vec<Op>,
    /// How many local variables it has.
    pub locals: usize,
}

/// The scripts that ran before, by where their operations lie; shared by every copy of a game.
/// The operations are kept with them, so that no other script can come to lie there.
#[derive(Debug, Clone, Default)]
pub(crate) struct Scripts(Arc<Mutex<HashMap<usize, Kept>>>);

type Kept = (Arc<Vec<crate::Op>>, Arc<Script>);

impl Scripts {
    pub(crate) fn of(&self, ops: &Arc<Vec<crate::Op>>, hosted: bool) -> Result<Arc<Script>, SimError> {
        let mut known = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, script)) = known.get(&(Arc::as_ptr(ops) as usize)) {
            return Ok(Arc::clone(script));
        }
        let script = Arc::new(Script::new(ops, hosted)?);
        known.insert(Arc::as_ptr(ops) as usize, (Arc::clone(ops), Arc::clone(&script)));
        Ok(script)
    }
}

impl Script {
    pub(crate) fn new(ops: &[crate::Op], hosted: bool) -> Result<Script, SimError> {
        let mut places: HashMap<&str, Var> = HashMap::new();
        let mut ready: Vec<Op> = ops.iter().map(|op| Op::new(op, &mut places)).collect();
        // Stack entries: (is_try, list of branch header pcs)
        let mut stack: Vec<(bool, Vec<usize>)> = Vec::new();

        for pc in 0..ready.len() {
            match ready[pc].known {
                Known::try_begin => stack.push((true, vec![pc])),
                Known::try_for_range
                | Known::try_for_range_backwards
                | Known::try_for_agents
                | Known::try_for_parties
                | Known::try_for_players
                | Known::try_for_prop_instances => stack.push((false, vec![pc])),
                Known::else_try | Known::else_try_begin => {
                    let Some((is_try, headers)) = stack.last_mut() else {
                        return Err(SimError::UnbalancedBlock { op: ready[pc].name.clone(), pc });
                    };
                    if !*is_try && hosted {
                        // Native itself has this; see the `else_try` arm of `exec_with`.
                        continue;
                    }
                    if !*is_try {
                        return Err(SimError::UnbalancedBlock { op: ready[pc].name.clone(), pc });
                    }
                    if let Some(&prev) = headers.last() {
                        ready[prev].next_else = Some(pc);
                    }
                    headers.push(pc);
                }
                Known::try_end | Known::end_try => {
                    let Some((_, headers)) = stack.pop() else {
                        return Err(SimError::UnbalancedBlock { op: ready[pc].name.clone(), pc });
                    };
                    for h in headers {
                        ready[h].end = pc;
                    }
                }
                _ => {}
            }
        }
        if let Some((_, headers)) = stack.pop() {
            let pc = headers[0];
            return Err(SimError::UnbalancedBlock { op: ready[pc].name.clone(), pc });
        }
        Ok(Script { locals: places.len(), ops: ready })
    }
}

impl Op {
    fn new<'a>(op: &'a crate::Op, places: &mut HashMap<&'a str, Var>) -> Op {
        let args: Vec<Arg> = op.args.iter().map(|arg| Arg::new(arg, places)).collect();
        Op {
            known: Known::of(&op.name),
            neg: op.neg,
            this_or_next: op.this_or_next,
            rough: crate::fidelity::fidelity(&op.name) == crate::fidelity::Fidelity::Rough,
            recorded_only: host::RECORDED_ONLY.contains(&op.name.as_str()),
            bad_register: args.iter().find_map(|arg| match arg {
                Arg::Reg(r) if *r >= 128 => Some(*r),
                _ => None,
            }),
            string_at: host::string_position(&op.name),
            next_else: None,
            end: 0,
            args,
            name: op.name.clone(),
        }
    }
}

impl Arg {
    fn new<'a>(arg: &'a crate::Arg, places: &mut HashMap<&'a str, Var>) -> Arg {
        match arg {
            crate::Arg::Int(n) => Arg::Int(*n),
            crate::Arg::Local(name) => {
                let next = places.len();
                Arg::Local(places.entry(name).or_insert_with(|| Var { name: name.as_str().into(), place: next }).clone())
            }
            crate::Arg::Global(name) => {
                let (name, place) = globals::place(name);
                Arg::Global(Var { name, place })
            }
            crate::Arg::Reg(r) => Arg::Reg(*r),
            crate::Arg::Name(name) => Arg::Name(name.clone()),
            crate::Arg::Text(text) => Arg::Text(text.clone()),
        }
    }
}
