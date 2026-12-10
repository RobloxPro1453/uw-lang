//! C2.1 (DIL_V1 §10): `when c { on …; every …; when … }` — a system that runs only while `c` holds; and
//! `every D when c { }`. The block's condition joins each listener's own (`and`); an `every` body is guarded.

use uw_core::{Arg, MissionTarget, Op, TriggerWhen};

mod common;
use common::{lower_err, lower_ok};

fn all_ops(lowered: &uw_core::Lowered) -> Vec<Op> {
    let mut out = Vec::new();
    for (_, ops) in &lowered.scripts {
        out.extend(ops.iter().cloned());
    }
    for t in &lowered.mission_triggers {
        out.extend(t.conditions.iter().cloned());
        out.extend(t.body.iter().cloned());
    }
    for t in &lowered.simple_triggers {
        out.extend(t.body.iter().cloned());
    }
    out
}

fn tests_global(ops: &[Op], global: &str) -> bool {
    ops.iter().any(|op| matches!(op.name.as_str(), "gt" | "ge" | "eq" | "neq") && op.args.contains(&Arg::Global(global.into())))
}

fn ops_of<'a>(lowered: &'a uw_core::Lowered, name: &str) -> &'a [Op] {
    &lowered.scripts.iter().find(|(script, _)| script == name).unwrap_or_else(|| panic!("no script {name}")).1
}

#[test]
fn a_when_blocks_condition_is_written_into_the_listeners_own_script_before_its_body() {
    let lowered = lower_ok(&[(
        "w",
        "var open = 0\nvar hits = 0\nevent done(q: number)\nwhen open == 1 {\n  on done(q) when q == 3 {\n    hits += 1\n  }\n}\n",
    )]);
    let ops = ops_of(&lowered, "uwon_w_done_1");
    let names: Vec<&str> = ops.iter().map(|op| op.name.as_str()).collect();
    let try_begin = names.iter().position(|name| *name == "try_begin").expect("a try_begin");
    let block = ops.iter().position(|op| op.name == "eq" && op.args.contains(&Arg::Global("$uw_w_open".into()))).expect("the block's condition");
    let own = ops.iter().position(|op| op.name == "eq" && op.args.contains(&Arg::Local(":q".into()))).expect("the listener's own condition");
    let body = ops.iter().position(|op| op.name == "val_add" && op.args.contains(&Arg::Global("$uw_w_hits".into()))).expect("the listener's body");
    assert!(try_begin < block, "the joined condition is tested inside the try: {names:?}");
    assert!(block < own, "the block's condition comes before the listener's own: {names:?}");
    assert!(own < body, "the body comes after both conditions: {names:?}");
    // a listener with no own `when` takes the block's condition alone, still before its body
    let lowered = lower_ok(&[(
        "w",
        "var open = 0\nvar hits = 0\nevent done(q: number)\nwhen open == 1 {\n  on done(q) {\n    hits += 1\n  }\n}\n",
    )]);
    let ops = ops_of(&lowered, "uwon_w_done_1");
    let block = ops.iter().position(|op| op.name == "eq" && op.args.contains(&Arg::Global("$uw_w_open".into()))).expect("the block's condition");
    let body = ops.iter().position(|op| op.name == "val_add" && op.args.contains(&Arg::Global("$uw_w_hits".into()))).expect("the listener's body");
    assert!(block < body, "the condition guards the body: {ops:?}");
}

#[test]
fn a_when_block_puts_its_condition_before_each_listeners_own() {
    let lowered = lower_ok(&[(
        "w",
        "var sneaking = 0\nvar hits = 0\nwhen sneaking > 0 {\n  on mission.agent_hit(a: agent) when a.is_alive {\n    hits += 1\n  }\n}\n",
    )]);
    let trigger = lowered
        .mission_triggers
        .iter()
        .find(|t| t.when == TriggerWhen::Event("ti_on_agent_hit".to_owned()))
        .expect("trigger");
    let names: Vec<&str> = trigger.conditions.iter().map(|op| op.name.as_str()).collect();
    let block = trigger.conditions.iter().position(|op| op.args.contains(&Arg::Global("$uw_w_sneaking".into()))).expect("block cond");
    let own = names.iter().position(|n| *n == "agent_is_alive").expect("own cond");
    assert!(block < own, "the block's condition comes first: {names:?}");
}

#[test]
fn a_when_block_guards_every_and_nests() {
    let lowered = lower_ok(&[(
        "w",
        "var on_duty = 0\nvar alarm = 0\nvar ticks = 0\nwhen on_duty > 0 {\n  every 1 hour {\n    ticks += 1\n  }\n  when alarm > 0 {\n    every 2 hours {\n      ticks += 2\n    }\n  }\n}\n",
    )]);
    let ops = all_ops(&lowered);
    assert!(tests_global(&ops, "$uw_w_on_duty"), "{ops:?}");
    assert!(tests_global(&ops, "$uw_w_alarm"), "the inner `when` joins with `and`: {ops:?}");
}

#[test]
fn every_takes_a_when_clause() {
    let lowered = lower_ok(&[("w", "var sneaking = 0\nvar n = 0\nevery 1 hour when sneaking > 0 {\n  n += 1\n}\n")]);
    assert!(tests_global(&all_ops(&lowered), "$uw_w_sneaking"));
}

fn parse_err(text: &str) -> String {
    let errors = uw_core::parse("w", "features/w.uw", text).expect_err("a parse error");
    errors.iter().map(|e| e.message.clone()).collect::<Vec<_>>().join(" | ")
}

#[test]
fn only_listeners_go_inside_a_when_block() {
    let err = parse_err("var a = 0\nwhen a > 0 {\n  fn f() {\n    a = 1\n  }\n}\n");
    assert!(err.contains("inside `when … { }` write `on`, `every` or another `when`"), "{err}");
    let err = parse_err("var a = 0\nwhen a > 0 {\n  every 1 hour {\n    a = 1\n  }\n");
    assert!(err.contains("never closed"), "{err}");
}

#[test]
fn a_listener_with_no_own_when_takes_the_blocks() {
    let lowered = lower_ok(&[("w", "var a = 0\nwhen a > 0 {\n  on mission.agent_hit(x: agent) {\n    a = 1\n  }\n}\n")]);
    let trigger = lowered.mission_triggers.iter().find(|t| t.when == TriggerWhen::Event("ti_on_agent_hit".into())).unwrap();
    assert!(tests_global(&trigger.conditions, "$uw_w_a"), "{:?}", trigger.conditions);
    // the listener's own `when` is still checked after the block's is joined to it
    let err = lower_err(&[("w", "var a = 0\nwhen a > 0 {\n  on mission.agent_hit(x: agent) when x.dragon {\n    a = 1\n  }\n}\n")]);
    assert!(err.contains("dragon"), "{err}");
}

#[test]
fn every_frame_is_a_continuous_block_and_replaces_item_level_while() {
    // `when c { every frame { … } }` becomes a continuous block of the frame; the old item-level
    // `while c { … }` (C2.4k) is an error that says so
    let new = lower_ok(&[("w", "var run = 0\nvar n = 0\nwhen run > 0 {\n  every frame {\n    n += 1 per second\n  }\n}\n")]);
    let frame = |l: &uw_core::Lowered| {
        l.scripts.iter().find(|(name, _)| name.ends_with("uw_mission_frame")).map(|(_, ops)| ops.clone()).expect("frame script")
    };
    let new_ops = frame(&new);
    assert!(tests_global(&new_ops, "$uw_w_run"), "{new_ops:?}");
    let adds = new_ops.iter().filter(|op| op.args.contains(&Arg::Global("$uw_w_n".into()))).count();
    assert!(adds > 0, "the work runs each frame: {new_ops:?}");
    let old = lower_err(&[("w", "var run = 0\nvar n = 0\nwhile run > 0 {\n  n += 1 per second\n}\n")]);
    assert!(old.contains("when c { every frame"), "{old}");
}

#[test]
fn an_item_level_while_is_an_error_toward_when_every_frame() {
    let msg = lower_err(&[("w", "var run = 0\nvar n = 0\nwhile run > 0 {\n  n += 1 per second\n}\n")]);
    assert!(msg.contains("when c { every frame"), "{msg}");
    let msg = lower_err(&[("w", "var n = 0\nwhile in mission {\n  n += 1 per second\n}\n")]);
    assert!(msg.contains("`while in mission { … }` is the old form: write `every frame { … }`"), "{msg}");
    let quiet = lower_ok(&[("w", "var run = 0\nvar n = 0\nwhen run > 0 {\n  every frame {\n    n += 1 per second\n  }\n}\n")]);
    assert!(quiet.warnings.is_empty(), "{:?}", quiet.warnings);
}

#[test]
fn a_constant_named_frame_keeps_its_meaning() {
    let lowered = lower_ok(&[("w", "const frame = 2 hours
var n = 0
every frame {
  n += 1
}
")]);
    assert!(!lowered.scripts.iter().any(|(name, _)| name.ends_with("uw_mission_frame")), "a game-clock every, not the frame");
}

#[test]
fn an_import_alias_names_the_files_namespace() {
    // C1.2: `import lib.building as mill` → `mill.cost()` is `building.cost()`, also inside a text hole
    let lowered = lower_ok(&[
        ("building", "fn cost() -> number {\n  return 5\n}\n"),
        ("main", "import lib.building as mill\nvar v = 0\nfn f() {\n  v = mill.cost()\n  display.message(\"{mill.cost()}\")\n}\n"),
    ]);
    let ops = lowered.scripts.iter().find(|(n, _)| n.ends_with("main_f")).unwrap().1.clone();
    let calls = ops.iter().filter(|op| op.name == "call_script" && op.args.first() == Some(&Arg::Name("script_uw_building_cost".into()))).count();
    assert_eq!(calls, 2, "{ops:?}");
    let errors = uw_core::parse("m", "features/m.uw", "import lib.a as x\nimport lib.b as x\n").expect_err("twice");
    assert!(errors[0].message.contains("already names another import"), "{errors:?}");
}

fn agent_hit_trigger(lowered: &uw_core::Lowered) -> &uw_core::MissionTrigger {
    lowered
        .mission_triggers
        .iter()
        .find(|t| t.when == TriggerWhen::Event("ti_on_agent_hit".to_owned()))
        .expect("the agent_hit trigger")
}

#[test]
fn when_mission_template_places_the_trigger_on_that_template_alone() {
    // C2.3: `when mission.template == mission_template.x` is resolved at compile time — the trigger is named
    // to that one template and the conjunct leaves the condition (no runtime check: there is no reader).
    let lowered = lower_ok(&[(
        "w",
        "var hits = 0\nwhen mission.template == mission_template.town_center {\n  on mission.agent_hit(a: agent) {\n    hits += 1\n  }\n}\n",
    )]);
    let trigger = agent_hit_trigger(&lowered);
    assert_eq!(trigger.target, MissionTarget::Named(vec!["town_center".to_owned()]), "{trigger:?}");
    assert!(trigger.conditions.is_empty(), "the template conjunct is not a runtime check: {:?}", trigger.conditions);
    // the inline form, the reversed operands and a const naming the template resolve the same way
    for src in [
        "var hits = 0\non mission.agent_hit(a: agent) when mission.template == mission_template.town_center {\n  hits += 1\n}\n",
        "var hits = 0\non mission.agent_hit(a: agent) when mission_template.town_center == mission.template {\n  hits += 1\n}\n",
        "const HOME = mission_template.town_center\nvar hits = 0\non mission.agent_hit(a: agent) when mission.template == HOME {\n  hits += 1\n}\n",
        "var hits = 0\non mission.agent_hit(a: agent) when mission.template == mission_template.town_center and mission.template == mission_template.town_center {\n  hits += 1\n}\n",
    ] {
        let lowered = lower_ok(&[("w", src)]);
        let trigger = agent_hit_trigger(&lowered);
        assert_eq!(trigger.target, MissionTarget::Named(vec!["town_center".to_owned()]), "{src} -> {trigger:?}");
        assert!(trigger.conditions.is_empty(), "{src} -> {:?}", trigger.conditions);
    }
    // a listener without the template conjunct is unchanged: every template with the player
    let lowered = lower_ok(&[("w", "var hits = 0\non mission.agent_hit(a: agent) {\n  hits += 1\n}\n")]);
    assert_eq!(agent_hit_trigger(&lowered).target, MissionTarget::WithPlayer);
}

#[test]
fn the_rest_of_the_when_stays_in_the_conditions_of_a_named_trigger() {
    // C2.3: only the template conjunct is lifted out; what remains of the `when` (the block's own and the
    // listener's) still guards the trigger, in order, and the block's copy joins before the listener's own.
    let lowered = lower_ok(&[(
        "w",
        "var sneaking = 0\nvar hits = 0\nwhen sneaking > 0 and mission.template == mission_template.town_center {\n  on mission.agent_hit(a: agent) when a.is_alive {\n    hits += 1\n  }\n}\n",
    )]);
    let trigger = agent_hit_trigger(&lowered);
    assert_eq!(trigger.target, MissionTarget::Named(vec!["town_center".to_owned()]), "{trigger:?}");
    let names: Vec<&str> = trigger.conditions.iter().map(|op| op.name.as_str()).collect();
    let block = trigger.conditions.iter().position(|op| op.args.contains(&Arg::Global("$uw_w_sneaking".into()))).expect("block cond");
    let own = names.iter().position(|n| *n == "agent_is_alive").expect("own cond");
    assert!(block < own, "the block's remaining condition comes first: {names:?}");
}

#[test]
fn mission_template_outside_the_resolved_shape_is_an_error() {
    // C3: no runtime reader — `!=`, inside `or`, on an `every`, or an unknown template must not silently
    // become a condition (and an unknown template names the kit's answer, did-you-mean included by lookup).
    let neq = lower_err(&[("w", "var hits = 0\non mission.agent_hit(a: agent) when mission.template != mission_template.town_center {\n  hits += 1\n}\n")]);
    assert!(neq.contains("`mission.template` cannot be read while the game runs"), "{neq}");
    let or = lower_err(&[("w", "var hits = 0\nvar x = 0\non mission.agent_hit(a: agent) when mission.template == mission_template.town_center or x > 0 {\n  hits += 1\n}\n")]);
    assert!(or.contains("`mission.template` cannot be read while the game runs"), "{or}");
    let every = lower_err(&[("w", "var n = 0\nevery 1 second when mission.template == mission_template.town_center {\n  n += 1\n}\n")]);
    assert!(every.contains("`mission.template` cannot be read while the game runs"), "{every}");
    let unknown = lower_err(&[("w", "var hits = 0\non mission.agent_hit(a: agent) when mission.template == mission_template.nope_xyz {\n  hits += 1\n}\n")]);
    assert!(unknown.contains("the kit has no mission_template 'nope_xyz'"), "{unknown}");
}
