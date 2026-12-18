//! Small shared helpers for `uw_sim` integration tests.
//!
//! These only build [`Arg`]/[`Op`] values and the compiler's guard shape; they
//! carry no simulator semantics of their own. [`bridge`] is the real
//! `.uw` -> `uw_core` lowering -> `Vm` loader for tests that start from source.

#![allow(dead_code)]

pub mod bridge;

use uw_sim::{Arg, Op};

pub fn op(name: &str, args: Vec<Arg>) -> Op {
    Op::new(name, args)
}

pub fn global(name: &str) -> Arg {
    Arg::Global(format!("${name}"))
}

pub fn local(name: &str) -> Arg {
    Arg::Local(format!(":{name}"))
}

pub fn name(s: &str) -> Arg {
    Arg::Name(s.into())
}

pub fn sreg(n: u8) -> Arg {
    Arg::Name(format!("s{n}"))
}

pub fn pos_reg(n: u8) -> Arg {
    Arg::Name(format!("pos{n}"))
}

pub fn call(script: &str) -> Op {
    op("call_script", vec![Arg::Name(format!("script_{script}"))])
}

pub fn try_begin() -> Op {
    op("try_begin", vec![])
}

pub fn try_end() -> Op {
    op("try_end", vec![])
}

/// The compiler's guard shape: the assign runs only when the condition holds.
pub fn guarded(condition: Op, flag: &str) -> Vec<Op> {
    vec![
        op("try_begin", vec![]),
        condition,
        op("assign", vec![global(flag), Arg::Int(1)]),
        op("try_end", vec![]),
    ]
}
