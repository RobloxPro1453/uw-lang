//! SAL-A14 (D3k-c game-experiment prep): the W2 interval-0 map stepping and the
//! mission-bound cancellation, run in `uw_sim` with the exact operation shapes the
//! compiler lowers (`crates/uw_core/tests/golden/flow_map_seconds`, `flow_wait_start`
//! and the D3k-c tests in `crates/uw_core/tests/{flows,flow_run}.rs`).
//!
//! These hand-written lists are a *prep* for the owner game experiments, not a
//! substitute for them: the sim pins what the lowered scripts do when the engine
//! calls them (a mission frame, an interval-0 map turn). Whether the engine really
//! fires an interval-0 simple trigger on the map in pause/menus (W2), and whether a
//! mission-bound flow really dies when the mission ends in the real game, only the
//! owner card in `docs/bilgi/sal-a14-checkup.md` can answer.
//!
//! One-wait flows only: the start script's sentinel is `-2` (state 1 is the single
//! wait state), exactly as in `flow_map_seconds`. UW numbers are thousandths.

use uw_sim::{Arg, Op, Vm};

fn g(name: &str) -> Arg {
    Arg::Global(format!("${name}"))
}

fn l(name: &str) -> Arg {
    Arg::Local(format!(":{name}"))
}

fn op(name: &str, args: Vec<Arg>) -> Op {
    Op::new(name, args)
}

fn try_begin() -> Op {
    Op::new("try_begin", vec![])
}

fn try_end() -> Op {
    Op::new("try_end", vec![])
}

fn call(script: &str) -> Op {
    op("call_script", vec![Arg::Name(format!("script_{script}"))])
}

/// The start script of a one-wait flow (`script_uw_<F>_f` in `flow_map_seconds`):
/// guard `state == 0`, sentinel `-2`, the handle arithmetic, the pre-wait steps, the
/// entry into state 1, the negative-state cleanup, `reg0` gets the handle (or `-1`
/// in the `else_try` when the flow is already running).
fn flow_start(state: &str, gen_global: &str, pre_wait: Vec<Op>, enter_wait: Vec<Op>) -> Vec<Op> {
    let mut ops = vec![
        try_begin(),
        op("eq", vec![g(state), Arg::Int(0)]),
        op("assign", vec![g(state), Arg::Int(-2)]),
        op("val_add", vec![g(gen_global), Arg::Int(1)]),
        op("val_mod", vec![g(gen_global), Arg::Int(32768)]),
        op(
            "store_mul",
            vec![l("_uw_flow_handle"), g(gen_global), Arg::Int(65536)],
        ),
        op("val_add", vec![l("_uw_flow_handle"), Arg::Int(1)]),
        try_begin(),
    ];
    ops.extend(pre_wait);
    ops.push(try_begin());
    ops.push(op("eq", vec![g(state), Arg::Int(-2)]));
    ops.push(op("assign", vec![g(state), Arg::Int(1)]));
    ops.extend(enter_wait);
    ops.extend([
        try_end(),
        try_end(),
        try_begin(),
        op("lt", vec![g(state), Arg::Int(0)]),
        op("assign", vec![g(state), Arg::Int(0)]),
        try_end(),
        op("assign", vec![Arg::Reg(0), l("_uw_flow_handle")]),
        Op::new("else_try", vec![]),
        op("assign", vec![Arg::Reg(0), Arg::Int(-1)]),
        try_end(),
    ]);
    ops
}

/// The step script's tail: a negative state (the branch is running right now)
/// settles back to 0 (not running).
fn step_cleanup(state: &str) -> Vec<Op> {
    vec![
        try_begin(),
        op("lt", vec![g(state), Arg::Int(0)]),
        op("assign", vec![g(state), Arg::Int(0)]),
        try_end(),
    ]
}

/// The mission dispatcher header (`uw_mission_frame` in the goldens): measure the
/// frame from mission timer c (clamped to 0..1000 ms), move `$uw_clock_ms`, write
/// `$uw_in_mission = 1`, then step the flows.
fn mission_frame_script(step_script: &str) -> Vec<Op> {
    vec![
        op("store_mission_timer_c_msec", vec![l("uw_timer")]),
        op("assign", vec![l("uw_frame_ms"), Arg::Int(0)]),
        try_begin(),
        op("ge", vec![g("uw_frame_last"), Arg::Int(0)]),
        op(
            "store_sub",
            vec![l("uw_frame_ms"), l("uw_timer"), g("uw_frame_last")],
        ),
        op(
            "val_clamp",
            vec![l("uw_frame_ms"), Arg::Int(0), Arg::Int(1001)],
        ),
        try_end(),
        op("assign", vec![g("uw_frame_last"), l("uw_timer")]),
        op("val_add", vec![g("uw_clock_ms"), l("uw_frame_ms")]),
        op("assign", vec![g("uw_in_mission"), Arg::Int(1)]),
        call(step_script),
    ]
}

/// A mission-bound flow: `seen = 1; wait 5 seconds; seen = 2` (`flow_map_seconds`
/// `job`, renamed `a14_job`). Its step script is guarded by `$uw_in_mission`, and
/// the mod gets the map prelude `uw_flow_map` (cancel on the first map turn after
/// a mission, clear the flag, then step).
fn mission_bound_vm() -> Vm {
    let mut vm = Vm::new();
    // `ti_before_mission_start` writes -1: the first frame measures from nothing.
    vm.set_global("uw_frame_last", -1);
    vm.add_script("a14_job__step", {
        let mut ops = vec![
            try_begin(),
            op("eq", vec![g("uw_in_mission"), Arg::Int(1)]),
            op("assign", vec![l("_uw_flow_state"), g("uw_a14_job__state")]),
            try_begin(),
            op("eq", vec![l("_uw_flow_state"), Arg::Int(1)]),
            op("ge", vec![g("uw_clock_ms"), g("uw_a14_job__due")]),
            op("assign", vec![g("uw_a14_job__state"), Arg::Int(-1)]),
            op("assign", vec![g("uw_a14_seen_m"), Arg::Int(2000)]),
            try_end(),
        ];
        ops.extend(step_cleanup("uw_a14_job__state"));
        ops.push(try_end());
        ops
    });
    vm.add_script(
        "a14_job",
        flow_start(
            "uw_a14_job__state",
            "uw_a14_job__gen",
            vec![op("assign", vec![g("uw_a14_seen_m"), Arg::Int(1000)])],
            vec![op(
                "store_add",
                vec![g("uw_a14_job__due"), g("uw_clock_ms"), Arg::Int(5000)],
            )],
        ),
    );
    vm.add_script("uw_flow_step", vec![call("a14_job__step")]);
    vm.add_script(
        "uw_flow_map",
        vec![
            try_begin(),
            op("eq", vec![g("uw_in_mission"), Arg::Int(1)]),
            op("assign", vec![g("uw_a14_job__state"), Arg::Int(0)]),
            op("assign", vec![g("uw_in_mission"), Arg::Int(0)]),
            try_end(),
            call("uw_flow_step"),
        ],
    );
    vm.add_script("uw_mission_frame", mission_frame_script("uw_flow_step"));
    vm.add_script("a14_go", vec![call("a14_job")]);
    vm
}

#[test]
fn sal_a14_mission_bound_flow_resumes_in_mission_at_its_due_time() {
    // The positive path the cancellation tests cut off: inside a mission the
    // dispatcher header moves `$uw_clock_ms` by the timer-c delta and the flow
    // resumes in the frame the clock reaches its due time (5 s), not before.
    let mut vm = mission_bound_vm();
    vm.set_global("uw_in_mission", 1);
    assert!(vm.call("a14_go", &[]).unwrap());
    assert_eq!(
        vm.global("uw_a14_seen_m"),
        1000,
        "the pre-wait step ran at start"
    );
    assert_eq!(
        vm.global("uw_a14_job__state"),
        1,
        "waiting on the mission clock"
    );
    assert_eq!(vm.global("uw_a14_job__due"), 5000);
    assert_eq!(
        vm.regs[0], 65537,
        "the first handle: generation 1, copy 0, flow 1"
    );

    // Frame 1 measures from `ti_before_mission_start`'s -1, so it moves the clock
    // by 0; each later 1000 ms frame moves it by 1000. Due at clock 5000 = frame 6.
    for frame in 1..=6 {
        vm.advance_mission_ms(1000);
        assert!(vm.call("uw_mission_frame", &[]).unwrap(), "frame {frame}");
        let clock = i64::from(frame - 1) * 1000;
        assert_eq!(vm.global("uw_clock_ms"), clock, "clock after frame {frame}");
        assert_eq!(
            vm.global("uw_in_mission"),
            1,
            "the dispatcher header writes the flag"
        );
        if frame < 6 {
            assert_eq!(
                vm.global("uw_a14_seen_m"),
                1000,
                "not due yet at frame {frame}"
            );
            assert_eq!(vm.global("uw_a14_job__state"), 1);
        }
    }
    assert_eq!(
        vm.global("uw_a14_seen_m"),
        2000,
        "resumed in the frame the wait ended in"
    );
    assert_eq!(vm.global("uw_a14_job__state"), 0, "finished");
}

#[test]
fn sal_a14_mission_bound_flow_is_cancelled_by_first_map_frame_after_mission() {
    // D3k-c: the mission is over (no dispatcher frame writes the flag any more, so
    // it still reads 1 from the last mission frame). The first interval-0 map turn
    // calls `uw_flow_map`, which cancels the copy and clears the flag; the steps
    // after the wait never run, however far the mission clock later advances.
    let mut vm = mission_bound_vm();
    vm.set_global("uw_in_mission", 1);
    assert!(vm.call("a14_go", &[]).unwrap());
    assert_eq!(vm.global("uw_a14_seen_m"), 1000);

    assert!(
        vm.call("uw_flow_map", &[]).unwrap(),
        "the first map turn after the mission"
    );
    assert_eq!(
        vm.global("uw_a14_job__state"),
        0,
        "the mission-bound copy was cancelled"
    );
    assert_eq!(
        vm.global("uw_in_mission"),
        0,
        "the map stepper cleared the flag"
    );
    assert_eq!(
        vm.global("uw_a14_seen_m"),
        1000,
        "the continuation never ran"
    );

    vm.set_global("uw_clock_ms", 999_999);
    assert!(vm.call("uw_flow_step", &[]).unwrap());
    assert_eq!(
        vm.global("uw_a14_seen_m"),
        1000,
        "a cancelled run does not revive when the clock passes its due"
    );
    assert!(
        vm.call("uw_flow_map", &[]).unwrap(),
        "a second map turn is a clean no-op"
    );
    assert_eq!(vm.global("uw_a14_seen_m"), 1000);
    assert_eq!(vm.global("uw_in_mission"), 0);
}

#[test]
fn sal_a14_step_guard_alone_neither_resumes_nor_cancels_outside_a_mission() {
    // The guard inside the step script is the second line of defence (the map
    // prelude above is the normal map path): stepped directly with the flag at 0,
    // the branch does not run — but nothing is cancelled either, the state stays
    // at the wait, and the run resumes once the flag reads 1 again.
    let mut vm = mission_bound_vm();
    vm.set_global("uw_in_mission", 1);
    assert!(vm.call("a14_go", &[]).unwrap());
    vm.set_global("uw_clock_ms", 999_999);
    vm.set_global("uw_in_mission", 0);
    assert!(vm.call("uw_flow_step", &[]).unwrap());
    assert_eq!(
        vm.global("uw_a14_seen_m"),
        1000,
        "the guard kept the continuation from running on the map"
    );
    assert_eq!(
        vm.global("uw_a14_job__state"),
        1,
        "the guard alone does not cancel: only the map prelude does"
    );
    vm.set_global("uw_in_mission", 1);
    assert!(vm.call("uw_flow_step", &[]).unwrap());
    assert_eq!(
        vm.global("uw_a14_seen_m"),
        2000,
        "back in a mission, the overdue wait resumes at once"
    );
    assert_eq!(vm.global("uw_a14_job__state"), 0);
}

#[test]
fn sal_a14_interval0_map_trigger_steps_a_day_wait_flow_on_the_map() {
    // W2, the map side: a game-clock flow (`wait 1 day`) is not mission-bound, so
    // no `uw_flow_map` prelude is made and the interval-0 simple trigger's body is
    // a plain call of `uw_flow_step`. The day wait's due time is worked out with
    // the `max(current_hours, time_of_day)` the 6-hours-early fix needs: a new
    // game (hour counter 0, time of day 6) is due at 30, not at 24.
    let mut vm = Vm::new();
    vm.add_script("a14_day__step", {
        let mut ops = vec![
            op("assign", vec![l("_uw_flow_state"), g("uw_a14_day__state")]),
            try_begin(),
            op("eq", vec![l("_uw_flow_state"), Arg::Int(1)]),
            op("store_current_hours", vec![l("_uw3")]),
            op("store_time_of_day", vec![l("_uw4")]),
            op("val_max", vec![l("_uw3"), l("_uw4")]),
            op("ge", vec![l("_uw3"), g("uw_a14_day__due")]),
            op("assign", vec![g("uw_a14_day__state"), Arg::Int(-1)]),
            op("assign", vec![g("uw_a14_seen_d"), Arg::Int(1000)]),
            try_end(),
        ];
        ops.extend(step_cleanup("uw_a14_day__state"));
        ops
    });
    vm.add_script(
        "a14_day",
        flow_start(
            "uw_a14_day__state",
            "uw_a14_day__gen",
            vec![],
            vec![
                op("store_current_hours", vec![l("_uw1")]),
                op("store_time_of_day", vec![l("_uw2")]),
                op("val_max", vec![l("_uw1"), l("_uw2")]),
                op(
                    "store_add",
                    vec![g("uw_a14_day__due"), l("_uw1"), Arg::Int(24)],
                ),
            ],
        ),
    );
    vm.add_script("uw_flow_step", vec![call("a14_day__step")]);
    // The interval-0 simple trigger's whole body, as the golden writes it.
    vm.add_script("a14_interval0", vec![call("uw_flow_step")]);
    vm.add_script("a14_go", vec![call("a14_day")]);
    assert!(
        !vm.scripts.contains_key("uw_flow_map"),
        "no mission-bound flow, no map prelude"
    );

    assert_eq!(
        (vm.current_hours, vm.time_of_day),
        (0, 6),
        "a new game, as the engine starts one"
    );
    assert!(vm.call("a14_go", &[]).unwrap());
    assert_eq!(
        vm.global("uw_a14_day__due"),
        30,
        "max(0 hours, 6 of day) + 24"
    );

    vm.advance_game_hours(29);
    assert!(
        vm.call("a14_interval0", &[]).unwrap(),
        "a map turn at hour 29"
    );
    assert_eq!(
        vm.global("uw_a14_seen_d"),
        0,
        "the day is not over at hour 29 (the old bug resumed at 24)"
    );
    assert_eq!(vm.global("uw_a14_day__state"), 1);
    vm.advance_game_hours(1);
    assert!(
        vm.call("a14_interval0", &[]).unwrap(),
        "a map turn at hour 30"
    );
    assert_eq!(
        vm.global("uw_a14_seen_d"),
        1000,
        "resumed on the map by the interval-0 trigger"
    );
    assert_eq!(vm.global("uw_a14_day__state"), 0);
    assert!(vm.call("a14_interval0", &[]).unwrap());
    assert_eq!(
        vm.global("uw_a14_seen_d"),
        1000,
        "a finished flow does not run twice"
    );
}

#[test]
fn sal_a14_interval0_counter_body_counts_every_map_call() {
    // The W2 probe shape itself: an interval-0 simple trigger's body has no
    // condition of its own, so every engine turn that fires it runs the body —
    // here a counter with no gate. The sim pins the body; whether the engine
    // fires it in pause and in menus is the owner experiment (K1 in the card),
    // which no sim run can settle.
    let mut vm = Vm::new();
    vm.add_script(
        "a14_probe_interval0",
        vec![op("val_add", vec![g("uw_a14_probe_count"), Arg::Int(1)])],
    );
    for turn in 1..=5 {
        assert!(
            vm.call("a14_probe_interval0", &[]).unwrap(),
            "map turn {turn}"
        );
        assert_eq!(
            vm.global("uw_a14_probe_count"),
            i64::from(turn),
            "one count per firing"
        );
    }
    assert_eq!(
        vm.steps, 5,
        "the body is one op: firing cost is the trigger's, not the body's"
    );
}

#[test]
fn sal_a14_map_prelude_cancels_mission_bound_and_steps_game_clock_in_one_call() {
    // A mixed mod on one map turn: `uw_flow_map` first cancels the mission-bound
    // copy (flag still 1 from the mission), then steps every flow — so the
    // game-clock flow whose `wait until` opened during the mission resumes in
    // the very same call, and the mission-bound continuation does not.
    let mut vm = mission_bound_vm();
    vm.add_script("a14_tick__step", {
        let mut ops = vec![
            op("assign", vec![l("_uw_flow_state"), g("uw_a14_tick__state")]),
            try_begin(),
            op("eq", vec![l("_uw_flow_state"), Arg::Int(1)]),
            op("eq", vec![g("uw_a14_open"), Arg::Int(0)]),
            op("assign", vec![g("uw_a14_tick__state"), Arg::Int(-1)]),
            op("assign", vec![g("uw_a14_seen_g"), Arg::Int(2000)]),
            try_end(),
        ];
        ops.extend(step_cleanup("uw_a14_tick__state"));
        ops
    });
    vm.add_script(
        "a14_tick",
        flow_start("uw_a14_tick__state", "uw_a14_tick__gen", vec![], vec![]),
    );
    vm.add_script("a14_tick_go", vec![call("a14_tick")]);
    // Both flows step from the one stepper, in declaration order.
    vm.add_script(
        "uw_flow_step",
        vec![call("a14_job__step"), call("a14_tick__step")],
    );
    vm.add_script("a14_go", vec![call("a14_job")]);

    vm.set_global("uw_in_mission", 1);
    vm.set_global("uw_a14_open", 1000); // the until-wait is shut
    assert!(vm.call("a14_go", &[]).unwrap());
    assert!(vm.call("a14_tick_go", &[]).unwrap());
    assert_eq!(vm.global("uw_a14_job__state"), 1);
    assert_eq!(vm.global("uw_a14_tick__state"), 1);

    // The mission ends (flag still 1) and the gate opens on the map side.
    vm.set_global("uw_a14_open", 0);
    assert!(
        vm.call("uw_flow_map", &[]).unwrap(),
        "one interval-0 map turn"
    );
    assert_eq!(
        vm.global("uw_a14_job__state"),
        0,
        "the mission-bound copy was cancelled by the prelude"
    );
    assert_eq!(
        vm.global("uw_a14_seen_m"),
        1000,
        "its continuation never ran"
    );
    assert_eq!(
        vm.global("uw_in_mission"),
        0,
        "the prelude cleared the flag"
    );
    assert_eq!(
        vm.global("uw_a14_seen_g"),
        2000,
        "the game-clock flow stepped in the same call, after the sweep"
    );
    assert_eq!(vm.global("uw_a14_tick__state"), 0);
}

/// An agent-keeping flow (`flow` parameter kept over an `until` wait): mission-bound
/// although it never waits on the mission clock, because the agent dies with the
/// mission (`flows.rs`: `a_flow_keeping_an_agent_is_mission_bound`).
fn agent_bound_vm() -> Vm {
    let mut vm = Vm::new();
    vm.add_script("a14_agent__step", {
        let mut ops = vec![
            try_begin(),
            op("eq", vec![g("uw_in_mission"), Arg::Int(1)]),
            op(
                "assign",
                vec![l("_uw_flow_state"), g("uw_a14_agent__state")],
            ),
            try_begin(),
            op("eq", vec![l("_uw_flow_state"), Arg::Int(1)]),
            op("assign", vec![l("who"), g("uw_a14_agent__l_who")]),
            op("eq", vec![l("who"), Arg::Int(7)]),
            op("assign", vec![g("uw_a14_agent__state"), Arg::Int(-1)]),
            op("assign", vec![g("uw_a14_seen_a"), Arg::Int(1000)]),
            try_end(),
        ];
        ops.extend(step_cleanup("uw_a14_agent__state"));
        ops.push(try_end());
        ops
    });
    vm.add_script("a14_agent", {
        let mut ops = vec![op("store_script_param", vec![l("who"), Arg::Int(1)])];
        ops.extend(flow_start(
            "uw_a14_agent__state",
            "uw_a14_agent__gen",
            vec![],
            vec![op("assign", vec![g("uw_a14_agent__l_who"), l("who")])],
        ));
        ops
    });
    vm.add_script("uw_flow_step", vec![call("a14_agent__step")]);
    vm.add_script(
        "uw_flow_map",
        vec![
            try_begin(),
            op("eq", vec![g("uw_in_mission"), Arg::Int(1)]),
            op("assign", vec![g("uw_a14_agent__state"), Arg::Int(0)]),
            op("assign", vec![g("uw_in_mission"), Arg::Int(0)]),
            try_end(),
            call("uw_flow_step"),
        ],
    );
    vm.add_script(
        "a14_go",
        vec![op(
            "call_script",
            vec![Arg::Name("script_a14_agent".into()), Arg::Int(7)],
        )],
    );
    vm
}

#[test]
fn sal_a14_agent_keeping_flow_is_guarded_and_cancelled_on_the_map() {
    // Guarded like a mission-clockwait flow: outside a mission the step does not
    // run even though its `until` condition (kept agent 7) already holds.
    let mut vm = agent_bound_vm();
    vm.set_global("uw_in_mission", 1);
    assert!(vm.call("a14_go", &[]).unwrap());
    assert_eq!(vm.global("uw_a14_agent__state"), 1);
    assert_eq!(
        vm.global("uw_a14_agent__l_who"),
        7,
        "the agent id is kept over the wait"
    );
    vm.set_global("uw_in_mission", 0);
    assert!(vm.call("uw_flow_step", &[]).unwrap());
    assert_eq!(
        vm.global("uw_a14_seen_a"),
        0,
        "the guard holds the until-continuation off the mission"
    );
    assert_eq!(
        vm.global("uw_a14_agent__state"),
        1,
        "still waiting, not cancelled by the guard"
    );
    vm.set_global("uw_in_mission", 1);
    assert!(vm.call("uw_flow_step", &[]).unwrap());
    assert_eq!(
        vm.global("uw_a14_seen_a"),
        1000,
        "in a mission the held continuation runs"
    );
    assert_eq!(vm.global("uw_a14_agent__state"), 0);

    // And the map prelude cancels it after a mission, like the clock-bound flow.
    let mut vm = agent_bound_vm();
    vm.set_global("uw_in_mission", 1);
    assert!(vm.call("a14_go", &[]).unwrap());
    assert!(vm.call("uw_flow_map", &[]).unwrap());
    assert_eq!(
        vm.global("uw_a14_agent__state"),
        0,
        "cancelled on the first map turn"
    );
    assert_eq!(vm.global("uw_in_mission"), 0);
    assert_eq!(vm.global("uw_a14_seen_a"), 0, "the continuation never ran");
}
