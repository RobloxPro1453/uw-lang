//! Saved-game flow load simulation (ROADMAP D4k-c/D7): real lowered builds
//! through the bridge and a real grown `flows.lock`. A body-only edit keeps the
//! lock `gen`, so a saved waiting copy survives the load and resumes with the
//! new body; a state-structure edit bumps `gen`, so saved copies are cancelled
//! on load. Multi-copy and removed flows are covered too.

use uw_sim::{CancelReason, FlowSpec};

mod common;
use common::bridge::{compile, compile_fresh};

const SIMPLE_V1: &str = "\
var hits = 0
fn f() {
  wait 1 hour
  hits = hits + 1
}
fn go() {
  start f()
}
";

const SIMPLE_BODY_V2: &str = "\
var hits = 0
fn f() {
  wait 1 hour
  hits = hits + 2
}
fn go() {
  start f()
}
";

const SIMPLE_STATE_V2: &str = "\
var hits = 0
fn f() {
  wait 1 hour
  wait 1 hour
  hits = hits + 1
}
fn go() {
  start f()
}
";

#[test]
fn body_only_change_keeps_gen_and_the_saved_waiting_copy_resumes_with_the_new_body() {
    let build1 = compile_fresh(&[("m", SIMPLE_V1)]);
    let lock1 = &build1.lock;
    let entry1 = lock1.get("m", "f").expect("f is locked");
    assert_eq!((entry1.fid, entry1.r#gen, entry1.copies), (1, 1, 1));

    let mut vm = build1.vm().expect("build 1 runs in uw_sim");
    assert!(vm.call("uw_m_go", &[]).unwrap());
    assert_eq!(vm.global("uw_m_f__state"), 1, "f is waiting at its first wait");
    assert_eq!(vm.global("uw_m_f__due"), 7, "due one hour after max(0, 6 am)");
    assert_eq!(vm.global("uw_m_hits"), 0);
    let save = vm.save_flows(&build1.specs());

    let build2 = compile(&[("m", SIMPLE_BODY_V2)], lock1);
    let entry2 = build2.lock.get("m", "f").expect("f is still locked");
    assert_eq!(entry2.fid, 1, "the fid is never renumbered");
    assert_eq!(entry2.r#gen, 1, "a body-only edit keeps the fingerprint and gen");
    assert_eq!(entry2.copies, 1);

    let mut loaded = build2.vm().expect("build 2 runs in uw_sim");
    let report = loaded.load_flows(&save, &build2.specs());
    assert!(report.cancelled.is_empty(), "no saved copy was cancelled: {report:?}");
    assert_eq!(report.continued.len(), 1, "the waiting copy survives the body edit: {report:?}");
    let kept = &report.continued[0];
    assert_eq!((kept.feature.as_str(), kept.name.as_str(), kept.fid, kept.copy), ("m", "f", 1, 0));
    assert_eq!((kept.state, kept.generation), (1, 1));

    assert_eq!(loaded.global("uw_m_hits"), 0, "the saved mod variable is restored");
    assert_eq!(loaded.global("uw_m_f__state"), 1);
    assert_eq!(loaded.global("uw_m_f__due"), 7);
    assert_eq!((loaded.current_hours, loaded.time_of_day), (0, 6));

    loaded.advance_game_hours(1);
    assert!(loaded.call("uw_flow_step", &[]).unwrap());
    assert_eq!(
        loaded.global("uw_m_hits"),
        2000,
        "the same waiting copy continued through the new build's body (`hits + 2`), not the old `+ 1`"
    );
    assert_eq!(loaded.global("uw_m_f__state"), 0, "the continued copy finished");
}

#[test]
fn state_change_bumps_gen_and_cancels_the_saved_copy_on_load() {
    let build1 = compile_fresh(&[("m", SIMPLE_V1)]);
    let lock1 = &build1.lock;
    let entry1 = lock1.get("m", "f").expect("f is locked");
    assert_eq!((entry1.fid, entry1.r#gen), (1, 1));

    let mut vm = build1.vm().expect("build 1 runs in uw_sim");
    assert!(vm.call("uw_m_go", &[]).unwrap());
    assert_eq!(vm.global("uw_m_f__state"), 1);
    let save = vm.save_flows(&build1.specs());

    let build2 = compile(&[("m", SIMPLE_STATE_V2)], lock1);
    let entry2 = build2.lock.get("m", "f").expect("f is still locked");
    assert_eq!(entry2.fid, 1, "the fid stays the same across the shape change");
    assert_eq!(entry2.r#gen, 2, "the extra wait changes the shape fingerprint and bumps gen");

    let mut loaded = build2.vm().expect("build 2 runs in uw_sim");
    let report = loaded.load_flows(&save, &build2.specs());
    assert!(report.continued.is_empty(), "no saved copy continues after the shape change: {report:?}");
    assert_eq!(report.cancelled.len(), 1, "the saved waiting copy is cancelled on load: {report:?}");
    let cancelled = &report.cancelled[0];
    assert_eq!(
        (cancelled.feature.as_str(), cancelled.name.as_str(), cancelled.fid, cancelled.copy),
        ("m", "f", 1, 0)
    );
    assert_eq!(cancelled.old_state, 1);
    assert_eq!(
        cancelled.reason,
        CancelReason::StaleGeneration { saved_gen: 1, current_gen: 2 },
        "the cancellation reason names both lock generations"
    );
    assert_eq!(loaded.global("uw_m_f__state"), 0, "the stale copy's state global is cleared");
    assert_eq!(loaded.global("uw_m_hits"), 0, "mod variables still come from the save");

    // Even long after the old due time, the cancelled copy's continuation never runs.
    loaded.advance_game_hours(5);
    assert!(loaded.call("uw_flow_step", &[]).unwrap());
    assert_eq!(loaded.global("uw_m_hits"), 0, "the stale continuation did not run in the new build");
    assert_eq!(loaded.global("uw_m_f__state"), 0);

    // The new build's flow is usable again: starting it runs the new two-wait shape.
    assert!(loaded.call("uw_m_go", &[]).unwrap());
    assert_eq!(loaded.global("uw_m_f__state"), 1, "a fresh start takes the new flow");
    assert_eq!(loaded.global("uw_m_f__due"), 12, "due = max(5 hours, 11 of day) + 1");
    loaded.advance_game_hours(7); // current 12, time of day 18
    assert!(loaded.call("uw_flow_step", &[]).unwrap());
    assert_eq!(loaded.global("uw_m_hits"), 0, "the first wait finished; the new second wait is pending");
    assert_eq!(loaded.global("uw_m_f__state"), 2);
    loaded.advance_game_hours(1); // current 13, time of day 19
    assert!(loaded.call("uw_flow_step", &[]).unwrap());
    assert_eq!(loaded.global("uw_m_hits"), 1000, "the restarted flow completed after both waits");
    assert_eq!(loaded.global("uw_m_f__state"), 0);
}

#[test]
fn state_change_on_max_two_cancels_both_saved_copies() {
    let v1 = "\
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
}
";
    let v2 = "\
var seen = 0
event done(q: number)
on done(q) max 2 {
  seen = seen * 10 + q
  wait 1 hour
  wait 1 hour
  seen = seen * 10 + 9
}
fn go() {
  emit done(3)
  emit done(4)
}
";
    let build1 = compile_fresh(&[("m", v1)]);
    let entry1 = build1.lock.get("m", "on_done_1").expect("listener flow locked");
    assert_eq!((entry1.r#gen, entry1.copies), (1, 2));
    let mut vm = build1.vm().expect("build 1 runs in uw_sim");
    assert!(vm.call("uw_m_go", &[]).unwrap());
    assert_eq!(vm.global("uw_m_on_done_1__copy0__state"), 1);
    assert_eq!(vm.global("uw_m_on_done_1__copy1__state"), 1);
    assert_eq!(vm.global("uw_m_seen"), 34_000);
    let save = vm.save_flows(&build1.specs());

    let build2 = compile(&[("m", v2)], &build1.lock);
    let entry2 = build2.lock.get("m", "on_done_1").expect("listener flow still locked");
    assert_eq!((entry2.r#gen, entry2.copies), (2, 2), "shape change bumps gen, copies stay 2");

    let mut loaded = build2.vm().expect("build 2 runs in uw_sim");
    let report = loaded.load_flows(&save, &build2.specs());
    assert!(report.continued.is_empty(), "{report:?}");
    assert_eq!(report.cancelled.len(), 2, "both saved copies of the max 2 flow are cancelled: {report:?}");
    assert_eq!(report.cancelled[0].copy, 0);
    assert_eq!(report.cancelled[1].copy, 1);
    for cancelled in &report.cancelled {
        assert_eq!(cancelled.old_state, 1);
        assert_eq!(
            cancelled.reason,
            CancelReason::StaleGeneration { saved_gen: 1, current_gen: 2 }
        );
    }
    assert_eq!(loaded.global("uw_m_on_done_1__copy0__state"), 0);
    assert_eq!(loaded.global("uw_m_on_done_1__copy1__state"), 0);
    assert_eq!(loaded.global("uw_m_seen"), 34_000, "saved variables survive cancellation");

    loaded.advance_game_hours(1);
    assert!(loaded.call("uw_flow_step", &[]).unwrap());
    assert_eq!(loaded.global("uw_m_seen"), 34_000, "neither cancelled copy's continuation ran");
}

#[test]
fn a_removed_flow_cancels_its_saved_copy_on_load() {
    let build1 = compile_fresh(&[("m", SIMPLE_V1)]);
    let mut vm = build1.vm().expect("build 1 runs in uw_sim");
    assert!(vm.call("uw_m_go", &[]).unwrap());
    assert_eq!(vm.global("uw_m_f__state"), 1);
    let save = vm.save_flows(&build1.specs());

    let build2 = compile(&[("m", "var hits = 0\n")], &build1.lock);
    let retired = build2.lock.get("m", "f").expect("removed flow keeps its lock line");
    assert!(retired.retired, "flows.lock marks the removed flow retired");
    assert!(build2.specs().is_empty(), "the current build has no live flow to load");

    let mut loaded = build2.vm().expect("build 2 runs in uw_sim");
    let report = loaded.load_flows(&save, &build2.specs());
    assert!(report.continued.is_empty(), "{report:?}");
    assert_eq!(report.cancelled.len(), 1, "the removed flow's saved copy is cancelled: {report:?}");
    assert_eq!(report.cancelled[0].reason, CancelReason::Removed);
    assert_eq!(report.cancelled[0].old_state, 1);
    assert_eq!(loaded.global("uw_m_f__state"), 0);
}

#[test]
fn flow_spec_constructor_uses_the_feature_and_flow_prefix() {
    let spec = FlowSpec::new("m", "f", 2, 3, 1);
    assert_eq!(spec.state_global(0), "$uw_m_f__state");
    let multi = FlowSpec::new("m", "f", 2, 3, 2);
    assert_eq!(multi.state_global(1), "$uw_m_f__copy1__state");
}
