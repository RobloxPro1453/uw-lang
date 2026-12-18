//! ROADMAP D7 (`max N` copies and handle generations): a `max 2` flow with one
//! `wait 1 hour`, started three times (only two copies run), one handle's
//! cancel leaving the other copy alone, and a per-copy generation bump making
//! the old handle inert — run in `uw_sim` without the game.
//!
//! The op lists follow `crates/uw_core/src/lower/flow.rs`: each copy has its
//! own `$uw_m_f__copy<i>__state`/`__gen`/`__due`/`__l_who` globals, the handle
//! is `((gen * 256) + copy) * 256 + fid`, the start script tries copies 0 and 1
//! in order (nested `try/else_try` chain), and the cancel script decodes
//! number/copy/generation before matching one copy's generation. The lists
//! are transcribed because `uw_sim` cannot depend on `uw_core` (the compiler
//! crate dev-depends on `uw_sim`), exactly like the existing `tests/flow_run.rs`.

use uw_sim::{Arg, Op, Vm};

mod common;
use common::{call, global, local, op, try_begin, try_end};

const FID: i64 = 1;
const GENERATION: i64 = 65536;
const COPY_STRIDE: i64 = 256;
const SEEN: &str = "uw_m_seen";
const WHO: &str = "who";

fn copy_state(copy: i64) -> Arg {
    global(&format!("uw_m_f__copy{copy}__state"))
}

fn copy_gen(copy: i64) -> Arg {
    global(&format!("uw_m_f__copy{copy}__gen"))
}

fn copy_due(copy: i64) -> Arg {
    global(&format!("uw_m_f__copy{copy}__due"))
}

fn copy_kept_who(copy: i64) -> Arg {
    global(&format!("uw_m_f__copy{copy}__l_who"))
}

/// One copy's half of the nested start script: the found guard, the free
/// state check, generation bump, handle stamp, entry-to-wait transition,
/// negative-state cleanup, handle answer and its `else_try` for the next
/// copy. The matching `try_end`s are emitted once by [`max_two_start`].
fn start_branch(copy: i64) -> Vec<Op> {
    let state = copy_state(copy);
    let generation = copy_gen(copy);
    let due = copy_due(copy);
    let kept = copy_kept_who(copy);
    let handle = local("_uw_flow_handle");
    let mut ops = vec![
        try_begin(),
        op("eq", vec![local("_uw_flow_found"), Arg::Int(0)]),
        op("eq", vec![state.clone(), Arg::Int(0)]),
        op("assign", vec![local("_uw_flow_found"), Arg::Int(1000)]),
        op("assign", vec![state.clone(), Arg::Int(-2)]),
        op("val_add", vec![generation.clone(), Arg::Int(1)]),
        op("val_mod", vec![generation.clone(), Arg::Int(32768)]),
        op("store_mul", vec![handle.clone(), generation, Arg::Int(GENERATION)]),
    ];
    if copy > 0 {
        ops.push(op("val_add", vec![handle.clone(), Arg::Int(copy * COPY_STRIDE)]));
    }
    ops.extend([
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
        op("assign", vec![kept, local(WHO)]),
        try_end(),
        try_end(),
        try_begin(),
        op("lt", vec![state.clone(), Arg::Int(0)]),
        op("assign", vec![state, Arg::Int(0)]),
        try_end(),
        op("assign", vec![Arg::Reg(0), handle]),
        op("else_try", vec![]),
    ]);
    ops
}

/// Start script of `fn f(who: number) max 2 { wait 1 hour; ... }`.
fn max_two_start() -> Vec<Op> {
    let mut ops = vec![op("store_script_param", vec![local(WHO), Arg::Int(1)])];
    ops.push(op("assign", vec![local("_uw_flow_found"), Arg::Int(0)]));
    ops.extend(start_branch(0));
    ops.extend(start_branch(1));
    ops.push(op("assign", vec![Arg::Reg(0), Arg::Int(-1)]));
    ops.push(try_end());
    ops.push(try_end());
    ops
}

/// One copy's branch set of the step script (both copies run sequentially in
/// the single step script, copy 0 then copy 1). The continuation appends the
/// kept `who` to `seen` in decimal (`seen = seen * 10 + who`).
fn step_branch(copy: i64) -> Vec<Op> {
    let state = copy_state(copy);
    let due = copy_due(copy);
    let kept = copy_kept_who(copy);
    vec![
        op("assign", vec![local("_uw_flow_state"), state.clone()]),
        try_begin(),
        op("eq", vec![local("_uw_flow_state"), Arg::Int(1)]),
        op("store_current_hours", vec![local("_uw3")]),
        op("store_time_of_day", vec![local("_uw4")]),
        op("val_max", vec![local("_uw3"), local("_uw4")]),
        op("ge", vec![local("_uw3"), due]),
        op("assign", vec![state.clone(), Arg::Int(-1)]),
        op("assign", vec![local(WHO), kept]),
        op("store_mul", vec![local("_uw_tmp"), global(SEEN), Arg::Int(10)]),
        op("val_add", vec![local("_uw_tmp"), local(WHO)]),
        op("assign", vec![global(SEEN), local("_uw_tmp")]),
        try_end(),
        try_begin(),
        op("lt", vec![state.clone(), Arg::Int(0)]),
        op("assign", vec![state, Arg::Int(0)]),
        try_end(),
    ]
}

fn max_two_step() -> Vec<Op> {
    let mut ops = step_branch(0);
    ops.extend(step_branch(1));
    ops
}

/// `h.cancel()` in a mod with a multi-copy flow: decode number, copy byte and
/// generation, then match each copy's own generation before clearing its state.
fn cancel_ops(handle: Arg) -> Vec<Op> {
    let number = local("_uw_num");
    let copy_index = local("_uw_copy");
    let generation = local("_uw_gen");
    let mut ops = vec![
        op("store_mod", vec![number.clone(), handle.clone(), Arg::Int(256)]),
        op("store_div", vec![copy_index.clone(), handle.clone(), Arg::Int(256)]),
        op("store_mod", vec![copy_index.clone(), copy_index.clone(), Arg::Int(256)]),
        op("store_div", vec![generation.clone(), handle, Arg::Int(GENERATION)]),
    ];
    for copy in 0..2 {
        ops.extend([
            try_begin(),
            op("eq", vec![number.clone(), Arg::Int(FID)]),
            op("eq", vec![copy_index.clone(), Arg::Int(copy)]),
            op("eq", vec![generation.clone(), copy_gen(copy)]),
            op("assign", vec![copy_state(copy), Arg::Int(0)]),
            try_end(),
        ]);
    }
    ops
}

fn copies_vm() -> Vm {
    let mut vm = Vm::new();
    vm.add_script("uw_m_f", max_two_start());
    vm.add_script("uw_m_f__step", max_two_step());
    vm.add_script("uw_flow_step", vec![call("uw_m_f__step")]);
    vm.add_script("cancel_h", cancel_ops(global("uw_m_h")));
    vm
}

fn start(vm: &mut Vm, who: i64) -> i64 {
    assert!(vm.call("uw_m_f", &[who]).unwrap(), "the start script runs cleanly");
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
fn max_two_starts_only_two_copies_and_a_third_is_none() {
    let mut vm = copies_vm();
    let first = start(&mut vm, 7);
    let second = start(&mut vm, 8);
    assert_eq!(first, 1 * GENERATION + 0 * COPY_STRIDE + FID, "copy 0, gen 1");
    assert_eq!(second, 1 * GENERATION + 1 * COPY_STRIDE + FID, "copy 1, gen 1");
    assert_eq!(vm.global("uw_m_f__copy0__state"), 1);
    assert_eq!(vm.global("uw_m_f__copy1__state"), 1);
    assert_eq!(vm.global("uw_m_f__copy0__gen"), 1);
    assert_eq!(vm.global("uw_m_f__copy1__gen"), 1);
    assert_eq!(vm.global("uw_m_f__copy0__l_who"), 7);
    assert_eq!(vm.global("uw_m_f__copy1__l_who"), 8);

    let third = start(&mut vm, 9);
    assert_eq!(third, -1, "both copies are busy, a third start gives none");
    assert_eq!(vm.global("uw_m_f__copy0__gen"), 1, "the refused start bumps no generation");
    assert_eq!(vm.global("uw_m_f__copy1__gen"), 1);
    assert_eq!(vm.global("uw_m_f__copy0__l_who"), 7, "the refused start keeps no parameter");
    assert_eq!(vm.global("uw_m_f__copy1__l_who"), 8);
    assert_eq!(vm.global(SEEN), 0);

    step(&mut vm);
    assert_eq!(vm.global(SEEN), 0, "both copies are still waiting before the hour");

    vm.advance_game_hours(1);
    step(&mut vm);
    assert_eq!(vm.global(SEEN), 78, "copy 0 ran with 7, copy 1 with 8; the refused 9 never ran");
    assert_eq!(vm.global("uw_m_f__copy0__state"), 0);
    assert_eq!(vm.global("uw_m_f__copy1__state"), 0);

    step(&mut vm);
    assert_eq!(vm.global(SEEN), 78, "finished copies do not run again");
}

#[test]
fn generation_bump_makes_the_old_handle_and_old_run_inert() {
    let mut vm = copies_vm();
    let old_copy0 = start(&mut vm, 7);
    let _copy1 = start(&mut vm, 8);
    assert_eq!(old_copy0, 1 * GENERATION + FID, "copy 0, generation 1");

    // Free copy 0, then reuse its row: the row's generation becomes 2.
    cancel(&mut vm, old_copy0);
    assert_eq!(vm.global("uw_m_f__copy0__state"), 0);
    assert_eq!(vm.global("uw_m_f__copy1__state"), 1);

    let fresh_copy0 = start(&mut vm, 9);
    assert_eq!(
        fresh_copy0,
        2 * GENERATION + FID,
        "row 0 reused: generation 2, copy byte 0"
    );
    assert_eq!(vm.global("uw_m_f__copy0__gen"), 2);
    assert_eq!(vm.global("uw_m_f__copy1__gen"), 1, "copy 1's generation is its own");
    assert_eq!(vm.global("uw_m_f__copy0__state"), 1);
    assert_eq!(vm.global("uw_m_f__copy1__state"), 1);
    assert_eq!(vm.global("uw_m_f__copy0__l_who"), 9);

    // The old generation-1 handle of row 0 must not cancel the new row-0 copy
    // (its copy byte and fid match, its generation does not).
    cancel(&mut vm, old_copy0);
    assert_eq!(vm.global("uw_m_f__copy0__state"), 1);
    assert_eq!(vm.global("uw_m_f__copy1__state"), 1);
    assert_eq!(vm.global("uw_m_f__copy0__gen"), 2);

    vm.advance_game_hours(1);
    step(&mut vm);
    assert_eq!(vm.global(SEEN), 98, "fresh copy 0 resumes with 9, copy 1 with 8; old 7 never runs");
    assert_eq!(vm.global("uw_m_f__copy0__state"), 0);
    assert_eq!(vm.global("uw_m_f__copy1__state"), 0);
}

#[test]
fn cancelling_one_copy_handle_leaves_the_other_copy_running() {
    let mut vm = copies_vm();
    let first = start(&mut vm, 7);
    let second = start(&mut vm, 8);
    assert_eq!(second, 1 * GENERATION + COPY_STRIDE + FID);

    cancel(&mut vm, first);
    assert_eq!(vm.global("uw_m_f__copy0__state"), 0, "only copy 0 was cancelled");
    assert_eq!(vm.global("uw_m_f__copy1__state"), 1);

    vm.advance_game_hours(1);
    step(&mut vm);
    assert_eq!(vm.global(SEEN), 8, "copy 1 resumed; cancelled copy 0 did not");
    assert_eq!(vm.global("uw_m_f__copy0__state"), 0);
    assert_eq!(vm.global("uw_m_f__copy1__state"), 0);
}
