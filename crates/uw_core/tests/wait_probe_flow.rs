//! D3k-c + wait_probe regression: cancelling a mission-bound flow clears both its state and its pending
//! `due` timer, both on the first map turn after a mission and in the next mission's
//! `ti_before_mission_start` trigger (so no map turn between two missions can let a stale copy resume).
//! Also pins `std.time.now_hours` to the same `max(store_current_hours, store_time_of_day)` clock the
//! compiler's `wait`/`after` use: a new game's raw hour counter reads 0 while the day's hour is 6.

use uw_core::{Arg, Lowered, Op, TriggerWhen};

mod common;
use common::lower_ok;

fn to_sim_arg(arg: &Arg) -> uw_sim::Arg {
    match arg {
        Arg::Int(n) => uw_sim::Arg::Int(*n),
        Arg::Local(s) => uw_sim::Arg::Local(s.clone()),
        Arg::Global(s) => uw_sim::Arg::Global(s.clone()),
        Arg::Reg(r) => uw_sim::Arg::Reg(*r),
        Arg::Name(s) => uw_sim::Arg::Name(s.clone()),
        Arg::ScriptIndex(s) => uw_sim::Arg::Name(s.clone()),
        Arg::Text(s) => uw_sim::Arg::Text(s.clone()),
    }
}

fn to_sim_ops(ops: &[Op]) -> Vec<uw_sim::Op> {
    ops.iter()
        .map(|op| uw_sim::Op {
            name: op.name.clone(),
            args: op.args.iter().map(to_sim_arg).collect(),
            neg: op.neg,
            this_or_next: op.this_or_next,
        })
        .collect()
}

fn vm(lowered: &Lowered) -> uw_sim::Vm {
    let mut vm = uw_sim::Vm::new();
    for (name, ops) in &lowered.scripts {
        vm.add_script(name.clone(), to_sim_ops(ops));
    }
    for (name, ops) in &lowered.script_appends {
        if name == "game_start" {
            vm.run_ops(&to_sim_ops(ops)).expect("game_start appends run cleanly");
        }
    }
    vm
}

fn script<'a>(lowered: &'a Lowered, name: &str) -> &'a [Op] {
    &lowered
        .scripts
        .iter()
        .find(|(script, _)| script == name)
        .unwrap_or_else(|| panic!("no script {name}"))
        .1
}

fn assigns(ops: &[Op], global: &str, value: i64) -> bool {
    ops.iter().any(|op| {
        op.name == "assign" && op.args == vec![Arg::Global(global.to_owned()), Arg::Int(value)]
    })
}

fn wait_probe_lowered() -> Lowered {
    // The inline test atlas has key_q but not key_k: the probe's key name is the only substitution.
    let source = include_str!("../../../examples/probes/wait_probe/main.uw").replace("key.pressed(k)", "key.pressed(q)");
    lower_ok(&[("main", &source)])
}

#[test]
fn wait_probe_cancels_state_and_pending_due_on_map_and_at_the_next_mission_start() {
    let lowered = wait_probe_lowered();
    let map = script(&lowered, "uw_flow_map");
    assert!(assigns(map, "$uw_main_countdown__state", 0), "map prelude clears the state: {map:?}");
    assert!(assigns(map, "$uw_main_countdown__due", 0), "map prelude deletes the pending timer: {map:?}");
    assert!(assigns(map, "$uw_in_mission", 0), "map prelude clears the flag: {map:?}");

    let before_start = lowered
        .mission_triggers
        .iter()
        .find(|t| matches!(&t.when, TriggerWhen::Event(e) if e == "ti_before_mission_start"))
        .expect("ti_before_mission_start trigger");
    assert!(
        assigns(&before_start.body, "$uw_main_countdown__state", 0),
        "the next mission's first trigger clears a stale state: {:?}",
        before_start.body
    );
    assert!(
        assigns(&before_start.body, "$uw_main_countdown__due", 0),
        "the next mission's first trigger deletes the stale pending timer: {:?}",
        before_start.body
    );

    // Run the lowered start/step scripts in uw_sim inside a mission (the dispatcher's flag is 1):
    // the first step prints "1 of 3" and waits 2 s.
    let mut vm = vm(&lowered);
    vm.set_global("uw_in_mission", 1);
    assert!(vm.call("uw_main_countdown", &[]).unwrap());
    assert_eq!(vm.global("uw_main_countdown__state"), 2, "waiting at the 2-second state");
    assert_eq!(vm.global("uw_main_countdown__due"), 2000, "pending timer armed");
    let due = 2000;

    // Path 1: mission ends and the first map turn runs the prelude (flag still 1 from the mission).
    assert!(vm.call("uw_flow_map", &[]).unwrap());
    assert_eq!(vm.global("uw_main_countdown__state"), 0, "copy cancelled on the map");
    assert_eq!(vm.global("uw_main_countdown__due"), 0, "pending timer deleted on the map");
    assert_eq!(vm.global("uw_in_mission"), 0, "mission flag cleared");

    // Path 2: no map turn happens before the next mission starts (e.g. paused map / menu path).
    vm.set_global("uw_in_mission", 1);
    assert!(vm.call("uw_main_countdown", &[]).unwrap());
    assert_ne!(vm.global("uw_main_countdown__state"), 0, "a fresh copy waits again");
    assert_eq!(vm.global("uw_main_countdown__due"), due, "fresh copy arms the same wait");
    assert!(vm.run_ops(&to_sim_ops(&before_start.body)).unwrap());
    assert_eq!(vm.global("uw_main_countdown__state"), 0, "stale copy cancelled at mission start");
    assert_eq!(vm.global("uw_main_countdown__due"), 0, "stale pending timer deleted at mission start");
    assert_eq!(vm.global("uw_frame_last"), -1);
    // The mission dispatcher's flow step cannot resume the cancelled copy even with the flag set.
    vm.set_global("uw_in_mission", 1);
    assert!(vm.call("uw_flow_step", &[]).unwrap());
    assert_eq!(vm.global("uw_main_countdown__state"), 0, "cancelled copy never resumes");
    assert_eq!(vm.global("uw_main_countdown__due"), 0);
}

#[test]
fn std_now_hours_reads_the_max_of_the_raw_counter_and_the_hour_of_day() {
    let lowered = lower_ok(&[(
        "m",
        "var hours = 0\nvar of_day = 0\nfn go() {\n  hours = time.now_hours()\n  of_day = time.hour_of_day()\n}\n",
    )]);
    // `now_hours` is the compiler's own game-clock shape: current hours raised to the time of day.
    let now = script(&lowered, "uw_time_now_hours");
    assert!(
        now.iter().any(|op| op.name == "store_current_hours")
            && now.iter().any(|op| op.name == "store_time_of_day")
            && now.iter().any(|op| op.name == "gt"),
        "now_hours matches clock_now: {now:?}"
    );
    // `hour_of_day` reads `store_time_of_day` only: an hour within the day, not a day count.
    let tod = script(&lowered, "uw_time_hour_of_day");
    assert!(tod.iter().any(|op| op.name == "store_time_of_day"));
    assert!(!tod.iter().any(|op| op.name == "store_current_day"), "hour of day is not a day count: {tod:?}");

    let mut vm = vm(&lowered);
    assert!(vm.call("uw_m_go", &[]).unwrap());
    // A fresh uw_sim VM is a new game: raw hours 0, hour of day 6 -> the clock is 6, not 0.
    assert_eq!(vm.global("uw_m_hours"), 6000, "now_hours = max(0, 6) = 6");
    assert_eq!(vm.global("uw_m_of_day"), 6000);
}
