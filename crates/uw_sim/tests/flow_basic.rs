//! ROADMAP D7 (basic single-copy flow): a `wait 1 hour` flow on the game
//! clock, cancellation through its handle, and a stale handle's harmless
//! cancel — run in `uw_sim` without the game.
//!
//! The op lists are transcribed from the exact shapes `uw_core` lowers
//! (`crates/uw_core/src/lower/flow.rs`, pinned by the compiler-side
//! `crates/uw_core/tests/flow_run.rs`, `flows.rs` and the `flow_wait_start` /
//! `flow_map_seconds` goldens). `uw_sim` has no dependency on `uw_core`, so the
//! tests here spell them out; an unknown/missing op would make `Vm::call` fail
//! loudly rather than pass silently.

use uw_sim::{Arg, Op, Vm};

mod common;
use common::{call, global, local, op, try_begin, try_end};

const FID: i64 = 1;
/// Generation shifts one handle by 256 (copy byte) * 256 (flow byte).
const GENERATION: i64 = 65536;
const STATE: &str = "uw_m_f__state";
const GEN: &str = "uw_m_f__gen";
const DUE: &str = "uw_m_f__due";
const SEEN: &str = "uw_m_seen";

/// Start script of `fn f() { wait 1 hour; seen = 1 }` (single copy, fid 1).
fn hour_wait_start() -> Vec<Op> {
    let state = global(STATE);
    let generation = global(GEN);
    let due = global(DUE);
    let handle = local("_uw_flow_handle");
    vec![
        try_begin(),
        op("eq", vec![state.clone(), Arg::Int(0)]),
        op("assign", vec![state.clone(), Arg::Int(-2)]),
        op("val_add", vec![generation.clone(), Arg::Int(1)]),
        op("val_mod", vec![generation.clone(), Arg::Int(32768)]),
        op("store_mul", vec![handle.clone(), generation, Arg::Int(GENERATION)]),
        op("val_add", vec![handle.clone(), Arg::Int(FID)]),
        try_begin(),
        try_begin(),
        op("eq", vec![state.clone(), Arg::Int(-2)]),
        op("assign", vec![state.clone(), Arg::Int(1)]),
        // Game clock: due = max(current_hours, time_of_day) + 1 hour.
        op("store_current_hours", vec![local("_uw1")]),
        op("store_time_of_day", vec![local("_uw2")]),
        op("val_max", vec![local("_uw1"), local("_uw2")]),
        op("store_add", vec![due, local("_uw1"), Arg::Int(1)]),
        try_end(),
        try_end(),
        try_begin(),
        op("lt", vec![state.clone(), Arg::Int(0)]),
        op("assign", vec![state, Arg::Int(0)]),
        try_end(),
        op("assign", vec![Arg::Reg(0), handle]),
        op("else_try", vec![]),
        op("assign", vec![Arg::Reg(0), Arg::Int(-1)]),
        try_end(),
    ]
}

/// Step script of the same flow: one state-1 branch that resumes once the
/// game clock reaches `due`, then the negative-state cleanup.
fn hour_wait_step() -> Vec<Op> {
    let state = global(STATE);
    let due = global(DUE);
    vec![
        op("assign", vec![local("_uw_flow_state"), state.clone()]),
        try_begin(),
        op("eq", vec![local("_uw_flow_state"), Arg::Int(1)]),
        op("store_current_hours", vec![local("_uw3")]),
        op("store_time_of_day", vec![local("_uw4")]),
        op("val_max", vec![local("_uw3"), local("_uw4")]),
        op("ge", vec![local("_uw3"), due]),
        op("assign", vec![state.clone(), Arg::Int(-1)]),
        op("assign", vec![global(SEEN), Arg::Int(1000)]),
        try_end(),
        try_begin(),
        op("lt", vec![state.clone(), Arg::Int(0)]),
        op("assign", vec![state, Arg::Int(0)]),
        try_end(),
    ]
}

/// `h.cancel()` for a single-copy mod: decode number/generation, match this
/// flow's fid and current generation, then clear the state to 0.
fn cancel_ops(handle: Arg) -> Vec<Op> {
    let number = local("_uw_num");
    let generation = local("_uw_gen");
    vec![
        op("store_mod", vec![number.clone(), handle.clone(), Arg::Int(GENERATION)]),
        op("store_div", vec![generation.clone(), handle, Arg::Int(GENERATION)]),
        try_begin(),
        op("eq", vec![number, Arg::Int(FID)]),
        op("eq", vec![generation, global(GEN)]),
        op("assign", vec![global(STATE), Arg::Int(0)]),
        try_end(),
    ]
}

fn basic_vm() -> Vm {
    let mut vm = Vm::new();
    vm.add_script("uw_m_f", hour_wait_start());
    vm.add_script("uw_m_f__step", hour_wait_step());
    vm.add_script("uw_flow_step", vec![call("uw_m_f__step")]);
    vm.add_script("cancel_h", cancel_ops(global("uw_m_h")));
    vm
}

fn start(vm: &mut Vm) -> i64 {
    assert!(vm.call("uw_m_f", &[]).unwrap(), "the start script runs cleanly");
    vm.regs[0]
}

fn cancel(vm: &mut Vm, handle: i64) {
    vm.set_global("uw_m_h", handle);
    assert!(vm.call("cancel_h", &[]).unwrap(), "the cancel script runs cleanly");
}

fn step(vm: &mut Vm) {
    assert!(vm.call("uw_flow_step", &[]).unwrap(), "the flow step runs cleanly");
}

#[test]
fn wait_one_hour_resumes_only_when_the_game_clock_reaches_due_time() {
    let mut vm = basic_vm();
    assert_eq!((vm.current_hours, vm.time_of_day), (0, 6), "a new game's clock");
    let handle = start(&mut vm);
    assert_eq!(handle, 1 * GENERATION + FID, "generation 1, fid 1");
    assert_eq!(vm.global(STATE), 1, "waiting at state 1");
    assert_eq!(vm.global(GEN), 1);
    assert_eq!(vm.global(DUE), 7, "max(0 hours, 6 of day) + 1 hour");
    assert_eq!(vm.global(SEEN), 0, "steps after the wait have not run");

    step(&mut vm);
    assert_eq!(vm.global(SEEN), 0, "not due yet at max(0, 6) = 6 < 7");
    assert_eq!(vm.global(STATE), 1);

    vm.advance_game_hours(1);
    assert_eq!((vm.current_hours, vm.time_of_day), (1, 7));
    step(&mut vm);
    assert_eq!(vm.global(SEEN), 1000, "resumed at the due hour");
    assert_eq!(vm.global(STATE), 0, "finished and the place is free");

    step(&mut vm);
    assert_eq!(vm.global(SEEN), 1000, "a finished flow does not run again");
}

#[test]
fn cancel_after_start_prevents_the_waiting_continuation() {
    let mut vm = basic_vm();
    let handle = start(&mut vm);
    assert_eq!(vm.global(STATE), 1);
    cancel(&mut vm, handle);
    assert_eq!(vm.global(STATE), 0, "cancel cleared the waiting copy");

    vm.advance_game_hours(1);
    step(&mut vm);
    assert_eq!(vm.global(SEEN), 0, "the continuation never ran after cancel");
    assert_eq!(vm.global(STATE), 0);
}

#[test]
fn stale_handle_cancel_is_harmless_to_the_new_run() {
    let mut vm = basic_vm();
    let old = start(&mut vm);
    cancel(&mut vm, old);
    assert_eq!(vm.global(STATE), 0);

    let fresh = start(&mut vm);
    assert_eq!(fresh, 2 * GENERATION + FID, "the new run is generation 2");
    assert_eq!(vm.global(GEN), 2);
    assert_eq!(vm.global(STATE), 1);

    // The cancelled run's handle has the same fid and copy byte, but generation 1
    // no longer matches generation 2: cancel must touch nothing.
    cancel(&mut vm, old);
    assert_eq!(vm.global(STATE), 1, "the stale handle leaves the fresh run waiting");
    assert_eq!(vm.global(GEN), 2);

    vm.advance_game_hours(1);
    step(&mut vm);
    assert_eq!(vm.global(SEEN), 1000, "the fresh run still resumes at its due hour");
    assert_eq!(vm.global(STATE), 0);
}
