//! ROADMAP D3k/D4k remaining flow work (DIL_V1 §11): a started/after flow's handle kept in a
//! variable and queried/cancelled, mission-bound `$uw_in_mission` stepping + post-mission map
//! cancellation, the state-structure fingerprint used by `flows.lock`, and English errors with help
//! for the wrong spellings. The `baseline_*` tests pin the behaviour that was already true before
//! the D3k/D4k follow-up fixes in this file's wave; the new `flow_value_*` and `flow_mission_*`
//! tests then lock the changed/guarded behaviour in place.

use uw_core::flows_lock::{FlowChange, FlowsLock};
use uw_core::{Arg, Lowered, Op};

mod common;
use common::{lower_ok, try_lower};

fn script<'a>(lowered: &'a Lowered, name: &str) -> &'a [Op] {
    &lowered
        .scripts
        .iter()
        .find(|(script, _)| script == name)
        .unwrap_or_else(|| panic!("no script {name}: {:?}", lowered.scripts.iter().map(|(n, _)| n).collect::<Vec<_>>()))
        .1
}

fn has_op(ops: &[Op], name: &str) -> bool {
    ops.iter().any(|op| op.name == name)
}

// ---- a tiny uw_sim bridge, as in sim_core.rs, for running lowered flows end to end ---------------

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

fn run_go(source: &str) -> uw_sim::Vm {
    let lowered = lower_ok(&[("m", source)]);
    let mut vm = vm(&lowered);
    assert!(vm.call("uw_m_go", &[]).unwrap_or_else(|e| panic!("go failed: {e}")));
    vm
}

// ---- ORTA 1 (D4k): flow values, handles of start and after ---------------------------------------

#[test]
fn baseline_today_start_as_value_is_a_handle_checked_by_running_and_cancel() {
    // Characterization at HEAD: `h = start f()` gives a handle; `h.running` tests that run's
    // generation, `f.count` counts running copies, and `h.cancel()` stops it.
    let source = "var seen = 0\nvar hold: flow\nfn job(add: number) {\n  seen = add\n  wait 1 hour\n  seen += add\n}\nfn go() {\n  hold = start job(5)\n  if hold.running {\n    seen += 100\n  }\n  seen += job.count\n  hold.cancel()\n  if not hold.running {\n    seen += 10000\n  }\n}\n";
    let m = run_go(source);
    // 5 + 100 + 1 + 10000 = 10106, stored in thousandths.
    assert_eq!(m.global("uw_m_seen"), 10_106_000);
    assert_eq!(m.global("uw_m_job__state"), 0, "cancel cleared the single copy");
}

#[test]
fn flow_value_let_handle_is_typed_flow_for_running_and_cancel() {
    let source = "var seen = 0\nfn job() {\n  wait 1 hour\n  seen = 1\n}\nfn go() {\n  let h = start job()\n  if h.running {\n    seen += 10\n  }\n  h.cancel()\n  if not h.running {\n    seen += 100\n  }\n}\n";
    let lowered = lower_ok(&[("m", source)]);
    // `let h = start job()` declares `h` with the flow kind: `h.running`/`h.cancel()` lower to
    // handle generation + copy byte checks, not to an unknown kit property.
    let go = script(&lowered, "uw_m_go");
    assert!(has_op(go, "store_mod") && has_op(go, "store_div"), "{go:?}");
    let mut m = vm(&lowered);
    assert!(m.call("uw_m_go", &[]).unwrap());
    assert_eq!(m.global("uw_m_seen"), 110_000, "running before cancel, not running after");
}

#[test]
fn baseline_today_after_as_value_reports_running_and_cancel_stops_the_timer() {
    // `h = after 1 hour { … }` is a hidden once-only flow whose handle is a `flow` value:
    // while armed, `h.running` is true; `h.cancel()` leaves the body unrun when its hour comes.
    let source = "var fired = 0\nvar hold: flow\nfn arm() {\n  hold = after 1 hour {\n    fired = 1\n  }\n  if hold.running {\n    fired += 10\n  }\n}\nfn off() {\n  hold.cancel()\n}\nfn go() {\n  arm()\n}\n";
    let lowered = lower_ok(&[("m", source)]);
    assert!(
        lowered
            .scripts
            .iter()
            .any(|(name, _)| name.contains("__after") && name.ends_with("__step")),
        "the after value is a hidden flow: {:?}",
        lowered.scripts.iter().map(|(n, _)| n).collect::<Vec<_>>()
    );
    let mut m = vm(&lowered);
    assert!(m.call("uw_m_go", &[]).unwrap());
    assert_eq!(m.global("uw_m_fired"), 10_000, "armed and running after the assignment");
    assert!(m.call("uw_m_off", &[]).unwrap());
    m.advance_game_hours(1);
    assert!(m.call("uw_flow_step", &[]).unwrap());
    assert_eq!(m.global("uw_m_fired"), 10_000, "cancelled after-flow never fires");
}

#[test]
fn flow_value_after_captures_a_shadowed_outer_local() {
    // Regression for the Expr::After scoping bug: inside a flow whose block shadows `id`, the
    // after body's `id` is the inner binding the writer sees at the site (9), not the outer one (7).
    let source = "var fired = 0\nvar seen = 0\nvar hold: flow\nvar flag = 1\nfn arm() {\n  let id = 7\n  if flag == 1 {\n    let id = 9\n    hold = after 1 hour {\n      fired = id\n    }\n    if hold.running {\n      seen = 1\n    }\n    wait 1 second\n  }\n  if flag == 2 {\n    seen += id\n  }\n}\nfn go() {\n  start arm()\n}\n";
    let lowered = lower_ok(&[("m", source)]);
    let mut m = vm(&lowered);
    assert!(m.call("uw_m_go", &[]).unwrap());
    assert_eq!(m.global("uw_m_seen"), 1_000, "the after handle reports running");
    assert_eq!(m.global("uw_m_fired"), 0);
    m.advance_game_hours(1);
    assert!(m.call("uw_flow_step", &[]).unwrap());
    assert_eq!(m.global("uw_m_fired"), 9_000, "captured the inner shadowed `id` (9), not the outer (7)");
}

// ---- ORTA 2 (D3k/D4k): mission-bound flows, `$uw_in_mission`, post-mission cancellation --------

#[test]
fn baseline_today_mission_bound_dispatch_contract_is_unchanged() {
    // Characterization at HEAD: a mission-clock flow's step script is guarded by
    // `$uw_in_mission == 1`, the mission dispatcher writes that flag before stepping, and the
    // interval-0 map simple trigger calls `uw_flow_map`, which cancels bound copies and clears it.
    let source = "var seen = 0\nfn timed() {\n  seen = 1\n  wait 1 second\n  seen = 2\n}\nfn go() {\n  start timed()\n}\n";
    let lowered = lower_ok(&[("m", source)]);
    let step = script(&lowered, "uw_m_timed__step");
    assert_eq!(step.first().map(|op| op.name.as_str()), Some("try_begin"));
    assert!(
        step.iter().any(|op| op.name == "eq"
            && op.args == vec![Arg::Global("$uw_in_mission".into()), Arg::Int(1)]),
        "the step entry tests `$uw_in_mission`: {step:?}"
    );
    let frame = script(&lowered, "uw_mission_frame");
    let writes_flag = frame
        .iter()
        .position(|op| op.name == "assign"
            && op.args == vec![Arg::Global("$uw_in_mission".into()), Arg::Int(1)])
        .expect("mission dispatcher writes `$uw_in_mission = 1`");
    let steps = frame
        .iter()
        .position(|op| op.name == "call_script"
            && op.args == vec![Arg::Name("script_uw_flow_step".into())])
        .expect("mission dispatcher steps flows");
    assert!(writes_flag < steps, "the flag is set before the step call: {frame:?}");
    let map = script(&lowered, "uw_flow_map");
    assert!(
        map.iter().any(|op| op.name == "assign"
            && op.args == vec![Arg::Global("$uw_m_timed__state".into()), Arg::Int(0)]),
        "the map prelude cancels the mission-bound copy: {map:?}"
    );
    assert!(
        map.iter().any(|op| op.name == "assign"
            && op.args == vec![Arg::Global("$uw_in_mission".into()), Arg::Int(0)]),
        "the map prelude clears the flag: {map:?}"
    );
    let map_trigger = lowered
        .simple_triggers
        .iter()
        .find(|t| t.event.is_none() && t.interval == 0.0)
        .expect("interval-0 map simple trigger");
    assert!(
        map_trigger.body.iter().any(|op| op.name == "call_script"
            && op.args == vec![Arg::Name("script_uw_flow_map".into())]),
        "{:?}",
        map_trigger.body
    );
}

#[test]
fn flow_mission_bound_and_plain_flows_step_and_cancel_by_kind() {
    // `timed` waits on the mission clock and `holding` keeps an agent -> both bound;
    // `watcher` only waits on a global `wait until` -> not bound, so it survives on the map.
    let source = "var seen = 0\nvar open = 1\nfn timed() {\n  seen += 1\n  wait 1 second\n  seen += 10\n}\nfn waiting() {\n  wait until open == 0\n  seen += 100\n}\nfn go() {\n  start timed()\n  start waiting()\n}\n";
    let lowered = lower_ok(&[("m", source)]);
    assert!(
        script(&lowered, "uw_m_timed__step").iter().any(|op| op.name == "eq"
            && op.args == vec![Arg::Global("$uw_in_mission".into()), Arg::Int(1)]),
        "timed is mission-bound"
    );
    assert!(
        !script(&lowered, "uw_m_waiting__step").iter().any(|op| op.name == "eq"
            && op.args == vec![Arg::Global("$uw_in_mission".into()), Arg::Int(1)]),
        "waiting is not mission-bound"
    );
    let mut m = vm(&lowered);
    assert!(m.call("uw_m_go", &[]).unwrap());
    assert_eq!(m.global("uw_m_seen"), 1_000);
    assert_eq!(m.global("uw_m_timed__state"), 1);
    assert_eq!(m.global("uw_m_waiting__state"), 1);
    // Two mission frames move the captured clock by 1000 ms (the first measures from -1).
    m.set_global("uw_frame_last", -1);
    m.advance_mission_ms(1000);
    assert!(m.call("uw_mission_frame", &[]).unwrap());
    m.advance_mission_ms(1000);
    assert!(m.call("uw_mission_frame", &[]).unwrap());
    assert_eq!(m.global("uw_in_mission"), 1);
    assert_eq!(m.global("uw_m_timed__state"), 0, "timed resumed in the mission");
    assert_eq!(m.global("uw_m_seen"), 11_000, "1 then 10");
    // Re-arm timed while waiting keeps waiting; then the mission is over (the dispatcher stopped
    // writing the flag, which still reads 1): the first map turn cancels timed, clears the flag
    // and still steps the non-bound `waiting` to its end.
    assert!(m.call("uw_m_go", &[]).unwrap());
    assert_eq!(m.global("uw_m_timed__state"), 1);
    assert_eq!(m.global("uw_m_waiting__state"), 1);
    assert_eq!(m.global("uw_m_seen"), 12_000, "the re-armed timed ran its first step again");
    m.set_global("uw_m_open", 0);
    assert!(m.call("uw_flow_map", &[]).unwrap());
    assert_eq!(m.global("uw_in_mission"), 0, "map prelude cleared the mission flag");
    assert_eq!(m.global("uw_m_timed__state"), 0, "mission-bound copy cancelled at mission end");
    assert_eq!(m.global("uw_m_waiting__state"), 0, "non-bound flow finished on the map");
    assert_eq!(m.global("uw_m_seen"), 112_000, "timed never ran its post-wait 10; waiting added 100");
}

#[test]
fn flow_mission_bound_keeps_scene_prop_kinds_bound_too() {
    // M1-wait §1: a state that carries a scene prop instance local is mission-bound just like
    // one carrying an agent. Both spellings of the type (`prop_instance` and `prop`) count.
    for kind in ["prop_instance", "prop"] {
        let source = format!(
            "var n = 0\nvar ready = 0\nfn hold(p: {kind}) {{\n  wait until ready == 1\n  if p == p {{\n    n = 1\n  }}\n}}\nfn go() {{\n  start hold(none)\n}}\n"
        );
        let lowered = lower_ok(&[("m", &source)]);
        let step = script(&lowered, "uw_m_hold__step");
        assert!(
            step.iter().any(|op| op.name == "eq"
                && op.args == vec![Arg::Global("$uw_in_mission".into()), Arg::Int(1)]),
            "{kind}: a kept scene prop instance must guard its steps: {step:?}"
        );
        let map = script(&lowered, "uw_flow_map");
        assert!(
            map.iter().any(|op| op.name == "assign"
                && op.args == vec![Arg::Global("$uw_m_hold__state".into()), Arg::Int(0)]),
            "{kind}: the map prelude cancels the scene-prop-bound copy"
        );
    }
}

#[test]
fn flow_mission_bound_multi_copy_cancels_every_copy_on_the_map() {
    let source = "var seen = 0\nfn patrol(n: number) max 2 {\n  seen += n\n  wait 1 second\n  seen += 10\n}\nfn go() {\n  start patrol(1)\n  start patrol(2)\n}\n";
    let lowered = lower_ok(&[("m", source)]);
    let step = script(&lowered, "uw_m_patrol__step");
    assert!(
        step.iter().any(|op| op.name == "eq"
            && op.args == vec![Arg::Global("$uw_in_mission".into()), Arg::Int(1)]),
        "multi-copy mission-bound flow guards its step set"
    );
    let map = script(&lowered, "uw_flow_map");
    for copy in [0, 1] {
        assert!(
            map.iter().any(|op| op.name == "assign"
                && op.args == vec![
                    Arg::Global(format!("$uw_m_patrol__copy{copy}__state")),
                    Arg::Int(0)
                ]),
            "copy {copy} is cancelled by the map prelude: {map:?}"
        );
    }
}

// ---- ORTA 3 (D3k): deterministic state-structure fingerprint feeding flows.lock ---------------

fn fingerprints(lowered: &Lowered) -> Vec<(String, String, String)> {
    lowered
        .flows
        .iter()
        .map(|meta| {
            (
                meta.feature.clone(),
                meta.name.clone(),
                format!("{:016x}", meta.fingerprint),
            )
        })
        .collect()
}

fn grow_pairs(lock: &mut FlowsLock, lowered: &Lowered) -> Vec<FlowChange> {
    let pairs = fingerprints(lowered);
    let current: Vec<(&str, &str, &str)> = pairs
        .iter()
        .map(|(feature, name, fp)| (feature.as_str(), name.as_str(), fp.as_str()))
        .collect();
    lock.grow(&current)
}

#[test]
fn baseline_today_fingerprint_is_deterministic_and_body_edits_keep_the_gen() {
    // Characterization at HEAD: two lowerings of the same source produce byte-identical flow
    // metadata; a body-only edit keeps the fingerprint (so `FlowsLock::grow` returns no change and
    // the gen stays 1); a structural edit changes the fingerprint and bumps the gen to 2.
    let base = "var n = 0\nvar done = 0\nfn f(a: number) {\n  let kept = a\n  wait until done == 1\n  n = kept\n}\nfn go() {\n  start f(1)\n}\n";
    let body = "var n = 0\nvar done = 0\nfn f(a: number) {\n  let renamed = a\n  wait until done == 1\n  n = renamed + 2\n}\nfn go() {\n  start f(1)\n}\n";
    let shape = "var n = 0\nvar done = 0\nfn f(a: number) {\n  let kept = a\n  wait until done == 1\n  wait 1 second\n  n = kept\n}\nfn go() {\n  start f(1)\n}\n";
    let a = lower_ok(&[("m", base)]);
    let b = lower_ok(&[("m", base)]);
    assert_eq!(a.flows, b.flows, "same source -> identical flow metadata");
    assert_eq!(fingerprints(&a), fingerprints(&b));

    let mut lock = FlowsLock::new();
    let first = grow_pairs(&mut lock, &a);
    assert!(matches!(&first[..], [FlowChange::Started { fid: 1, r#gen: 1, .. }]), "{first:?}");
    let fingerprint_before = lock.get("m", "f").unwrap().fingerprint.clone();
    assert_eq!(fingerprint_before, format!("{:016x}", a.flows[0].fingerprint));

    let changed_body = lower_ok(&[("m", body)]);
    assert_eq!(changed_body.flows[0].fingerprint, a.flows[0].fingerprint, "body-only edit keeps the shape");
    assert!(grow_pairs(&mut lock, &changed_body).is_empty(), "no lock change on a body-only edit");
    assert_eq!(lock.get("m", "f").unwrap().r#gen, 1, "the saved copy resumes with the new body");

    let changed_shape = lower_ok(&[("m", shape)]);
    assert_ne!(changed_shape.flows[0].fingerprint, a.flows[0].fingerprint);
    assert_eq!(changed_shape.flows[0].states, a.flows[0].states + 1);
    let change = grow_pairs(&mut lock, &changed_shape);
    assert!(
        matches!(&change[..], [FlowChange::GenBumped { old_gen: 1, new_gen: 2, .. }]),
        "{change:?}"
    );
    let entry = lock.get("m", "f").unwrap();
    assert_eq!((entry.fid, entry.r#gen), (1, 2), "the fid is forever, the gen bumped once");
    assert_eq!(entry.fingerprint, format!("{:016x}", changed_shape.flows[0].fingerprint));
}

#[test]
fn fingerprint_tracks_wait_kind_clock_keeps_copies_and_reports_clocks() {
    let flow = |head: &str, body: &str| {
        lower_ok(&[("m", &format!("var n = 0\nfn f(a: number) {{\n{body}}}\nfn go() {{\n  start f(1)\n}}\n"))])
            .flows
            .into_iter()
            .find(|meta| meta.name == "f")
            .unwrap_or_else(|| panic!("flow f missing for {head}"))
    };
    let until = flow("until", "  wait until n == 1\n  n = a\n");
    let second = flow("second", "  wait 1 second\n  n = a\n");
    let hour = flow("hour", "  wait 1 hour\n  n = a\n");
    let kept = flow("kept", "  let k = a + 1\n  wait until n == 1\n  n = k\n");
    assert_eq!(until.clocks.len(), 0);
    assert!(second.clocks.contains(&uw_core::ast::Clock::Mission), "{:?}", second.clocks);
    assert!(hour.clocks.contains(&uw_core::ast::Clock::Game), "{:?}", hour.clocks);
    assert_ne!(until.fingerprint, second.fingerprint, "wait kind changes the shape");
    assert_ne!(until.fingerprint, hour.fingerprint);
    assert_ne!(second.fingerprint, hour.fingerprint, "literal clock changes the shape");
    assert_ne!(until.fingerprint, kept.fingerprint, "one more kept local changes the shape");
    assert_eq!(until.states, 1);
    assert_eq!(second.states, 1);

    // `max N` is part of the saved shape too: one fingerprint per copy count; changing max bumps
    // the lock's gen as a shape change (never renumbering the fid).
    let one = lower_ok(&[("m", "fn f() max 1 {\n  wait 1 second\n}\nfn go() {\n  start f()\n}\n")]);
    let two = lower_ok(&[("m", "fn f() max 2 {\n  wait 1 second\n}\nfn go() {\n  start f()\n}\n")]);
    assert_eq!(one.flows[0].name, "f");
    assert_eq!(two.flows[0].name, "f");
    assert_ne!(
        one.flows[0].fingerprint, two.flows[0].fingerprint,
        "a different copy count is a different saved-state shape"
    );
    let mut lock = FlowsLock::new();
    grow_pairs(&mut lock, &one);
    let change = grow_pairs(&mut lock, &two);
    assert!(
        matches!(&change[..], [FlowChange::GenBumped { old_gen: 1, new_gen: 2, .. }]),
        "{change:?}"
    );
}

#[test]
fn fingerprint_is_stable_for_a_ms_after_hidden_flow_and_orders_flows_by_fid() {
    let source = "var n = 0\nvar hold: flow\nfn go() {\n  hold = after 3 hours {\n    n += 1\n  }\n}\n";
    let a = lower_ok(&[("m", source)]);
    let b = lower_ok(&[("m", source)]);
    assert_eq!(a.flows, b.flows);
    assert_eq!(a.flows.len(), 1, "one hidden after flow");
    assert!(a.flows[0].name.starts_with("__after_"), "{:?}", a.flows[0]);
    assert_eq!(a.flows[0].states, 1);
    assert!(a.flows[0].clocks.contains(&uw_core::ast::Clock::Game));
    let mut sorted = a.flows.clone();
    sorted.sort_by_key(|meta| meta.fid);
    assert_eq!(a.flows, sorted, "Lowered::flows is in fid order");
}

// ---- KÜÇÜK 1: English errors with help for wrong uses -------------------------------------------

#[test]
fn flow_wrong_uses_give_english_errors_with_help() {
    let cases = [
        ("plain flow call", "fn f() {\n  wait 1 second\n}\nfn go() {\n  f()\n}\n".to_owned()),
        ("start plain fn", "fn g() {\n  let a = 1\n}\nfn go() {\n  start g()\n}\n".to_owned()),
        ("start non-fn local", "fn go() {\n  let h = 1\n  start h()\n}\n".to_owned()),
        ("start in every", "every frame {\n  start f()\n}\nfn f() {\n  wait 1 second\n}\n".to_owned()),
        ("wait flow with when", "var n = 0\nfn f() {\n  wait 1 second\n}\nfn go() {\n  wait f() when n == 1\n}\n".to_owned()),
        ("wait event as value", "event done(q: number)\nfn go() {\n  let x = wait done(q)\n}\n".to_owned()),
        ("wait plain fn", "fn g() {\n  n = 1\n}\nvar n = 0\nfn go() {\n  wait g()\n}\n".to_owned()),
    ];
    for (label, source) in cases {
        let errors = try_lower(&[("m", &source)]).expect_err(label);
        let message = &errors[0].message;
        assert!(message.contains("help:"), "{label}: no help in {message:?}");
        assert!(
            message.contains("write") || message.contains("use") || message.contains("call") || message.contains("start"),
            "{label}: help is not actionable: {message:?}"
        );
    }

    // The old D4k spellings are hard errors that show the flow-handle spelling (`parse.rs`).
    for source in [
        "var truce = 0\nfn go() {\n  cancel truce\n}\n",
        "var x = 0\nfn go() {\n  after 3 days as timer {\n    x = 1\n  }\n}\n",
    ] {
        let errors = uw_core::parse("m", "features/m.uw", source).expect_err("old spelling");
        let text: String = errors.iter().map(|e| e.message.clone()).collect::<Vec<_>>().join("\n");
        assert!(text.contains("old spelling") && text.contains("help:") && text.contains(".cancel()"), "{text}");
    }
}
