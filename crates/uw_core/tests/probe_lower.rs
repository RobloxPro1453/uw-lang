//! B-fnv probe (ROADMAP B3.6): `examples/probes/fn_value` must lower so the
//! experiment actually reaches the engine — the target script's number goes
//! into a local through the raw `ms { }` hatch, and `call_script` takes that
//! local as its operand (never the script's name, never a bare number, which
//! the kit builder refuses). The direct-call control leg and the observable
//! `display_message` lines are pinned too, so a future lowering change that
//! silently rewrites the probe's shape fails here instead of in the game.

mod common;

use common::lower_ok;
use uw_core::Arg;

fn probe_sources() -> (String, String) {
    let root = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/probes/fn_value"
    );
    let main = std::fs::read_to_string(format!("{root}/main.uw")).expect("probe main.uw reads");
    let probe = std::fs::read_to_string(format!("{root}/features/probe.uw"))
        .expect("probe features/probe.uw reads");
    (main, probe)
}

fn script<'a>(lowered: &'a uw_core::Lowered, tail: &str) -> &'a Vec<uw_core::Op> {
    &lowered
        .scripts
        .iter()
        .find(|(name, _)| name.ends_with(tail))
        .unwrap_or_else(|| {
            panic!(
                "script …{tail} exists: {:?}",
                lowered.scripts.iter().map(|(n, _)| n).collect::<Vec<_>>()
            )
        })
        .1
}

#[test]
fn fn_value_probe_lowers_to_a_variable_operand_call() {
    let (main, probe) = probe_sources();
    let lowered = lower_ok(&[("main", &main), ("probe", &probe)]);

    // The control leg: a plain UW call of the target by name.
    let run = script(&lowered, "_run");
    let direct = run
        .iter()
        .find(|op| {
            op.name == "call_script"
                && matches!(op.args.first(), Some(Arg::Name(n)) if n.contains("double"))
        })
        .expect("the direct control call of double");
    assert_eq!(
        direct.args.get(1),
        Some(&Arg::Int(21000)),
        "direct passes 21 in thousandths: {direct:?}"
    );

    // The experiment: the baked script number lands in :target_id, and the
    // raw call_script takes that local — the exact shape B-fnv asks about.
    assert!(
        run.iter().any(|op| op.name == "assign"
            && op.args.first() == Some(&Arg::Local(":target_id".into()))
            && op.args.get(1) == Some(&Arg::Int(610))),
        "the target number is stored in :target_id: {run:?}"
    );
    let indirect = run
        .iter()
        .find(|op| {
            op.name == "call_script" && op.args.first() == Some(&Arg::Local(":target_id".into()))
        })
        .expect("the indirect call_script through :target_id");
    // Round 2 passes the parameter at true milli scale (21000), so a delivered
    // parameter prints "21 doubled is 42" instead of the ambiguous 0 of round 1.
    assert_eq!(
        indirect.args.get(1),
        Some(&Arg::Int(21000)),
        "the raw operand is at true scale: {indirect:?}"
    );

    // The slice-1 leg: `apply(double, 21)` written in UW itself - the direct
    // call of apply carries double's script index (610 in this build's list,
    // resolved by the bridge) and the scaled argument.
    let slice1 = run
        .iter()
        .find(|op| {
            op.name == "call_script"
                && matches!(op.args.first(), Some(Arg::Name(n)) if n.contains("apply"))
        })
        .expect("the slice-1 UW-form call of apply");
    assert!(
        matches!(slice1.args.get(1), Some(Arg::ScriptIndex(n)) if n.contains("double")),
        "the fn argument travels as a script index: {slice1:?}"
    );
    assert_eq!(
        slice1.args.get(2),
        Some(&Arg::Int(21000)),
        "the slice-1 argument is scaled: {slice1:?}"
    );

    // Observable lines: the run script announces start/finish, and the target
    // prints its own line — that third line appearing is the PASS signal.
    let shown = run.iter().filter(|op| op.name == "display_message").count();
    assert!(
        shown >= 2,
        "run prints its start and finished lines: {run:?}"
    );
    let double = script(&lowered, "_double");
    assert!(
        double.iter().any(|op| op.name == "display_message"),
        "the target prints its own line: {double:?}"
    );
}
