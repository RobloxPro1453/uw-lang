//! A tiny runner of lowered operations, for tests that must show the *values* a construct gives (loops with
//! `break`/`continue`, operators), not only the shape of the operations. It follows the engine's rules for the
//! few operations the core compiler writes here: a failing condition ends the innermost `try_begin` branch (the
//! next `else_try` is tried) or the current loop turn; `try_for_range` reads its upper bound again every turn
//! (Native's `end_cond` idiom); `this_or_next|` ORs a condition with the next one. Any other operation panics, so a
//! test never passes on an operation the runner does not know.
#![allow(dead_code)]

use std::collections::BTreeMap;

use uw_core::{Arg, Op};

#[derive(Debug)]
enum Node {
    Op(Op),
    /// `try_begin … else_try … try_end`: the branches in order.
    Try(Vec<Vec<Node>>),
    /// `try_for_* … try_end`.
    Loop(Op, Vec<Node>),
}

fn tree(ops: &[Op], at: &mut usize) -> Vec<Node> {
    let mut out = Vec::new();
    while *at < ops.len() {
        let op = ops[*at].clone();
        *at += 1;
        match op.name.as_str() {
            "try_end" | "else_try" => {
                *at -= 1;
                return out;
            }
            "try_begin" => {
                let mut branches = vec![tree(ops, at)];
                while ops.get(*at).is_some_and(|o| o.name == "else_try") {
                    *at += 1;
                    branches.push(tree(ops, at));
                }
                assert_eq!(ops.get(*at).map(|o| o.name.as_str()), Some("try_end"), "unclosed try_begin");
                *at += 1;
                out.push(Node::Try(branches));
            }
            name if name.starts_with("try_for_") => {
                let body = tree(ops, at);
                assert_eq!(ops.get(*at).map(|o| o.name.as_str()), Some("try_end"), "unclosed {name}");
                *at += 1;
                out.push(Node::Loop(op, body));
            }
            _ => out.push(Node::Op(op)),
        }
    }
    out
}

#[derive(Default)]
pub struct Sim {
    pub locals: BTreeMap<String, i64>,
    pub globals: BTreeMap<String, i64>,
    pub regs: BTreeMap<u8, i64>,
    /// The agents `try_for_agents` goes over.
    pub agents: Vec<i64>,
    /// Operations run, to catch a loop that never ends.
    pub steps: usize,
}

impl Sim {
    pub fn run(ops: &[Op]) -> Sim {
        let mut sim = Sim::default();
        sim.exec(ops);
        sim
    }

    pub fn exec(&mut self, ops: &[Op]) {
        let mut at = 0;
        let nodes = tree(ops, &mut at);
        assert_eq!(at, ops.len(), "a stray try_end/else_try at {at}: {ops:?}");
        self.block(&nodes);
    }

    pub fn reg0(&self) -> i64 {
        self.regs.get(&0).copied().unwrap_or(0)
    }

    pub fn local(&self, name: &str) -> i64 {
        self.locals.get(name).copied().unwrap_or(0)
    }

    fn get(&self, arg: &Arg) -> i64 {
        match arg {
            Arg::Int(n) => *n,
            Arg::Local(name) => self.locals.get(name).copied().unwrap_or(0),
            Arg::Global(name) => self.globals.get(name).copied().unwrap_or(0),
            Arg::Reg(n) => self.regs.get(n).copied().unwrap_or(0),
            other => panic!("the runner has no value for {other:?}"),
        }
    }

    fn set(&mut self, arg: &Arg, value: i64) {
        match arg {
            Arg::Local(name) => {
                self.locals.insert(name.clone(), value);
            }
            Arg::Global(name) => {
                self.globals.insert(name.clone(), value);
            }
            Arg::Reg(n) => {
                self.regs.insert(*n, value);
            }
            other => panic!("cannot write into {other:?}"),
        }
    }

    /// Runs a block; false when a condition in it failed (the rest of it was skipped).
    fn block(&mut self, nodes: &[Node]) -> bool {
        let mut or_held = false;
        for node in nodes {
            self.steps += 1;
            assert!(self.steps < 1_000_000, "the operations never stop");
            match node {
                Node::Try(branches) => {
                    for branch in branches {
                        if self.block(branch) {
                            break;
                        }
                    }
                }
                Node::Loop(op, body) => self.looped(op, body),
                Node::Op(op) => {
                    let Some(holds) = self.op(op) else { continue };
                    let holds = holds != op.neg;
                    if op.this_or_next {
                        or_held |= holds;
                        continue;
                    }
                    // the group ends here: its `this_or_next|` results never reach the next condition
                    let holds = std::mem::take(&mut or_held) || holds;
                    if !holds {
                        return false;
                    }
                }
            }
        }
        true
    }

    fn looped(&mut self, op: &Op, body: &[Node]) {
        match op.name.as_str() {
            "try_for_range" => {
                let mut n = self.get(&op.args[1]);
                // the bound is read again every turn: setting it ends the loop (Native's `end_cond`)
                while n < self.get(&op.args[2]) {
                    self.set(&op.args[0], n);
                    self.block(body);
                    n += 1;
                }
            }
            "try_for_agents" => {
                for agent in self.agents.clone() {
                    self.set(&op.args[0], agent);
                    self.block(body);
                }
            }
            other => panic!("the runner does not know the loop {other}"),
        }
    }

    /// Runs one operation: `Some(holds)` for a condition, `None` for an action.
    fn op(&mut self, op: &Op) -> Option<bool> {
        let a = &op.args;
        let v = |sim: &Sim, i: usize| sim.get(&a[i]);
        match op.name.as_str() {
            "eq" => return Some(v(self, 0) == v(self, 1)),
            "neq" => return Some(v(self, 0) != v(self, 1)),
            "gt" => return Some(v(self, 0) > v(self, 1)),
            "ge" => return Some(v(self, 0) >= v(self, 1)),
            "lt" => return Some(v(self, 0) < v(self, 1)),
            "le" => return Some(v(self, 0) <= v(self, 1)),
            "is_between" => return Some(v(self, 1) <= v(self, 0) && v(self, 0) < v(self, 2)),
            "assign" => self.set(&a[0], v(self, 1)),
            "store_add" => self.set(&a[0], v(self, 1) + v(self, 2)),
            "store_sub" => self.set(&a[0], v(self, 1) - v(self, 2)),
            "store_mul" => self.set(&a[0], v(self, 1) * v(self, 2)),
            "store_div" => self.set(&a[0], v(self, 1) / v(self, 2)),
            "store_mod" => self.set(&a[0], v(self, 1) % v(self, 2)),
            "store_and" => self.set(&a[0], v(self, 1) & v(self, 2)),
            "store_or" => self.set(&a[0], v(self, 1) | v(self, 2)),
            "val_add" => self.set(&a[0], v(self, 0) + v(self, 1)),
            "val_sub" => self.set(&a[0], v(self, 0) - v(self, 1)),
            "val_mul" => self.set(&a[0], v(self, 0) * v(self, 1)),
            "val_div" => self.set(&a[0], v(self, 0) / v(self, 1)),
            "val_mod" => self.set(&a[0], v(self, 0) % v(self, 1)),
            "val_lshift" => self.set(&a[0], v(self, 0) << v(self, 1)),
            "val_rshift" => self.set(&a[0], v(self, 0) >> v(self, 1)),
            "display_message" => {}
            other => panic!("the runner does not know the operation {other}"),
        }
        None
    }
}
