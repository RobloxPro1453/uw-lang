//! Real-source flow tests through the `uw_core` lowering bridge:
//! golden `on_max_two_wait` (`on x(..) max N`) and `wait_event_when`
//! (`wait olay(..) when`), plus the bridge's unsupported-op error.

mod common;
use common::bridge::{BridgeError, compile_fresh, compile_fresh_vm};

#[test]
fn golden_on_max_two_wait_runs_two_copies_and_drops_the_third_emit() {
    // Same source as crates/uw_core/tests/golden/on_max_two_wait/input.uw.
    let source = "\
var seen = 0
event done(q: number)
on done(q) max 2 {
  seen = seen * 10 + q
  wait 1 hour
  seen = seen * 10 + 9
}
fn go() {
  emit done(3)
  emit done(4)
  emit done(5)
}
";
    let (build, mut vm) = compile_fresh_vm(&[("on_max_two_wait", source)]);
    let entry = build.lock.get("on_max_two_wait", "on_done_1").expect("the listener's unnamed flow is locked");
    assert_eq!(entry.copies, 2, "max 2 is recorded in flows.lock");
    assert_eq!(entry.r#gen, 1);

    assert!(vm.call("uw_on_max_two_wait_go", &[]).unwrap(), "go runs cleanly");
    assert_eq!(
        vm.global("uw_on_max_two_wait_seen"),
        34_000,
        "done(3) and done(4) started the two copies (3 then 4); done(5) found both busy and was dropped"
    );
    assert_eq!(vm.global("uw_on_max_two_wait_on_done_1__copy0__state"), 1);
    assert_eq!(vm.global("uw_on_max_two_wait_on_done_1__copy1__state"), 1);
    assert_eq!(vm.global("uw_on_max_two_wait_on_done_1__copy0__gen"), 1);
    assert_eq!(vm.global("uw_on_max_two_wait_on_done_1__copy1__gen"), 1);

    assert!(vm.call("uw_flow_step", &[]).unwrap());
    assert_eq!(vm.global("uw_on_max_two_wait_seen"), 34_000, "both copies are still waiting before the hour");

    vm.advance_game_hours(1);
    assert!(vm.call("uw_flow_step", &[]).unwrap());
    assert_eq!(
        vm.global("uw_on_max_two_wait_seen"),
        3_499_000,
        "after the hour copy 0 appends 9 then copy 1 appends 9 (34 -> 349 -> 3499); the refused 5 never ran"
    );
    assert_eq!(vm.global("uw_on_max_two_wait_on_done_1__copy0__state"), 0);
    assert_eq!(vm.global("uw_on_max_two_wait_on_done_1__copy1__state"), 0);

    assert!(vm.call("uw_flow_step", &[]).unwrap());
    assert_eq!(vm.global("uw_on_max_two_wait_seen"), 3_499_000, "finished copies do not run again");
}

#[test]
fn on_listener_max_three_runs_three_copies_and_drops_the_fourth() {
    let source = "\
var seen = 0
event done(q: number)
on done(q) max 3 {
  seen = seen * 10 + q
  wait 1 hour
  seen = seen * 10 + 9
}
fn go() {
  emit done(1)
  emit done(2)
  emit done(3)
  emit done(4)
}
";
    let (build, mut vm) = compile_fresh_vm(&[("m", source)]);
    let entry = build.lock.get("m", "on_done_1").expect("listener flow entry");
    assert_eq!(entry.copies, 3);
    assert!(vm.call("uw_m_go", &[]).unwrap());
    assert_eq!(
        vm.global("uw_m_seen"),
        123_000,
        "copies 0..2 took 1, 2 and 3; the fourth emit was dropped"
    );
    assert_eq!(vm.global("uw_m_on_done_1__copy2__state"), 1);
    vm.advance_game_hours(1);
    assert!(vm.call("uw_flow_step", &[]).unwrap());
    assert_eq!(
        vm.global("uw_m_seen"),
        123_999_000,
        "all three copies resumed and appended 9"
    );
    for copy in 0..3 {
        assert_eq!(vm.global(&format!("uw_m_on_done_1__copy{copy}__state")), 0);
    }
}

#[test]
fn golden_wait_event_when_filters_with_when_and_resumes_with_the_event_value() {
    // Same source as crates/uw_core/tests/golden/wait_event_when/input.uw.
    let source = "\
var seen = 0
event done(q: number)
fn f() {
  wait done(q) when q == 3
  seen = q
}
fn go() {
  start f()
  emit done(2)
}
";
    let (_build, mut vm) = compile_fresh_vm(&[("wait_event_when", source)]);
    assert!(vm.call("uw_wait_event_when_go", &[]).unwrap(), "go runs cleanly");
    assert_eq!(vm.global("uw_wait_event_when_seen"), 0, "the emit of done(2) is filtered out by `when q == 3`");
    assert_eq!(vm.global("uw_wait_event_when_f__state"), 1, "f is still waiting for done");

    assert!(vm.call("uw_flow_step", &[]).unwrap());
    assert_eq!(vm.global("uw_wait_event_when_seen"), 0, "the filtered event did not wake the flow");
    assert_eq!(vm.global("uw_wait_event_when_f__state"), 1);

    // A matching emit only pends the value; the continuation runs at the next step.
    assert!(vm.call("uw_wait_event_when_done", &[3000]).unwrap());
    assert_eq!(
        vm.global("uw_wait_event_when__uw_ev_wait_event_when_f_1"),
        1000,
        "the hidden listener stored the matching value"
    );
    assert_eq!(
        vm.global("uw_wait_event_when__uw_ev_wait_event_when_f_1_p0"),
        3000,
        "the event's number value stays in thousandths"
    );
    assert_eq!(vm.global("uw_wait_event_when_seen"), 0, "`emit` itself does not run the continuation");
    assert_eq!(vm.global("uw_wait_event_when_f__state"), 1);

    assert!(vm.call("uw_flow_step", &[]).unwrap());
    assert_eq!(vm.global("uw_wait_event_when_seen"), 3000, "the flow resumed with q = 3");
    assert_eq!(vm.global("uw_wait_event_when_f__state"), 0, "the flow finished");
    assert_eq!(
        vm.global("uw_wait_event_when__uw_ev_wait_event_when_f_1"),
        0,
        "the pending flag was consumed"
    );
}

#[test]
fn wait_event_when_drops_a_second_emit_while_one_is_pending() {
    let source = "\
var seen = 0
event done(q: number)
fn f() {
  wait done(q) when q > 0
  seen = q
}
fn go() {
  start f()
}
";
    let (_build, mut vm) = compile_fresh_vm(&[("m", source)]);
    assert!(vm.call("uw_m_go", &[]).unwrap());
    assert!(vm.call("uw_m_done", &[2000]).unwrap(), "first matching emit pends 2");
    assert!(vm.call("uw_m_done", &[5000]).unwrap(), "second emit while one is pending is dropped");
    assert!(vm.call("uw_flow_step", &[]).unwrap());
    assert_eq!(vm.global("uw_m_seen"), 2000, "the pending value 2 was kept, 5 was dropped");

    // The flow is free again: a new matching emit resumes the fresh run.
    assert!(vm.call("uw_m_go", &[]).unwrap());
    assert_eq!(vm.global("uw_m_f__state"), 1);
    assert!(vm.call("uw_m_done", &[5000]).unwrap());
    assert!(vm.call("uw_flow_step", &[]).unwrap());
    assert_eq!(vm.global("uw_m_seen"), 5000);
}

#[test]
fn bridge_names_the_missing_operation_for_an_unsimulated_engine_op() {
    // V09: every callable kit op is simulated now, so the bridge refusal path is
    // exercised with a lowered script carrying an op outside supported_ops().
    let mut build = compile_fresh(&[("bad", "fn run() {\n  screen.map()\n}\n")]);
    let script = build
        .lowered
        .scripts
        .iter_mut()
        .find(|(name, _)| name == "uw_bad_run")
        .expect("lowered script uw_bad_run");
    script.1.push(uw_core::Op {
        name: "no_such_kit_op".to_owned(),
        args: Vec::new(),
        neg: false,
        this_or_next: false,
    });
    let error = build.vm().expect_err("no_such_kit_op is not simulated by uw_sim");
    assert_eq!(
        error,
        BridgeError::UnsupportedOp {
            script: "uw_bad_run".to_owned(),
            op: "no_such_kit_op".to_owned(),
        }
    );
    let text = error.to_string();
    assert!(text.contains("uw_bad_run"), "the message names the script: {text}");
    assert!(text.contains("no_such_kit_op"), "the message names the missing operation: {text}");
}
