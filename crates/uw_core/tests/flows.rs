//! ROADMAP D (DIL_V1 §11): flows — `wait`, `start`, `flow` handles — and the errors around them.
//! The full operation dump of a flow is the golden case `tests/golden/flow_wait_start`.

use uw_core::ast::{Expr, Item, Stmt, Wait};
use uw_core::lower::time::MISSION_FRAME;
use uw_core::{Arg, Op};

mod common;
use common::{lower_err, lower_ok, parse_files};

fn script<'a>(lowered: &'a uw_core::Lowered, name: &str) -> &'a [Op] {
    &lowered.scripts.iter().find(|(script, _)| script == name).unwrap_or_else(|| panic!("no script {name}")).1
}

fn fn_body(source: &str) -> Vec<Stmt> {
    let files = parse_files(&[("a", source)]);
    match &files[0].items[0] {
        Item::Fn { body, .. } => body.clone(),
        other => panic!("not a fn: {other:?}"),
    }
}

#[test]
fn every_wait_form_parses() {
    let body = fn_body(
        "fn f() {\n  wait 2 seconds\n  wait until n == 3\n  wait g(1)\n  wait quest_done(q) when q == 3\n  wait delay\n}\n",
    );
    assert!(matches!(&body[0], Stmt::Wait { what: Wait::Time(Expr::Duration { .. }), .. }));
    assert!(matches!(&body[1], Stmt::Wait { what: Wait::Until(_), .. }));
    assert!(matches!(&body[2], Stmt::Wait { what: Wait::On { when: None, .. }, .. }));
    assert!(matches!(&body[3], Stmt::Wait { what: Wait::On { when: Some(_), .. }, .. }));
    assert!(matches!(&body[4], Stmt::Wait { what: Wait::Time(Expr::Path(_)), .. }));
}

#[test]
fn start_emit_event_and_max_parse() {
    let files = parse_files(&[(
        "a",
        "event quest_done(q: number)\nfn f() max 4 {\n  wait 1 second\n}\nfn g() {\n  start f()\n  let h = start f()\n  emit quest_done(3)\n}\n",
    )]);
    assert!(matches!(&files[0].items[0], Item::Event { params, .. } if params.len() == 1));
    assert!(matches!(&files[0].items[1], Item::Fn { max: Some(_), .. }));
    let Item::Fn { body, .. } = &files[0].items[2] else { panic!() };
    assert!(matches!(&body[0], Stmt::Start { .. }));
    assert!(matches!(&body[1], Stmt::Let { value: Expr::Start { .. }, .. }));
    assert!(matches!(&body[2], Stmt::Emit { .. }));
}

#[test]
fn the_words_stay_free_as_names() {
    // `wait`, `start`, `event`, `emit` are words only where the grammar puts them
    lower_ok(&[("a", "var wait = 1\nvar m = 0\nfn g() {\n  let wait = wait * (wait + 1)\n  m = wait\n}\n")]);
    lower_ok(&[("a", "var wait = 1\nvar start = 2\nvar event = 3\nfn f() {\n  wait = start + event\n}\n")]);
}

#[test]
fn a_flow_runs_from_both_clocks() {
    let lowered = lower_ok(&[("a", "var n = 0\nfn f() {\n  wait 1 second\n  n = 1\n}\nfn g() {\n  start f()\n}\n")]);
    let step = Op { name: "call_script".into(), args: vec![Arg::Name("script_uw_flow_step".into())], neg: false, this_or_next: false };
    assert!(script(&lowered, MISSION_FRAME).contains(&step), "the mission dispatcher steps the flows");
    // D3k-c: `wait 1 second` is mission-bound, so the map trigger calls `uw_flow_map` (which
    // cancels mission-bound copies after a mission, then steps) rather than the stepper itself.
    let map_step = Op { name: "call_script".into(), args: vec![Arg::Name("script_uw_flow_map".into())], neg: false, this_or_next: false };
    assert!(lowered.simple_triggers.iter().any(|t| t.interval == 0.0 && t.body == vec![map_step.clone()]), "and the map");
    assert!(script(&lowered, "uw_flow_map").contains(&step), "the map prelude then steps the flows");
    assert!(script(&lowered, "uw_flow_step").iter().any(|op| op.args == vec![Arg::Name("script_uw_a_f__step".into())]));
}

#[test]
fn a_flow_keeping_an_agent_is_mission_bound() {
    // D3k-c: no mission-clock wait here, but the kept local is an `agent`, which dies with the
    // mission — so the step script is still guarded by `$uw_in_mission` and the map prelude cancels it.
    let lowered = lower_ok(&[("a", "var n = 0\nvar done = 0\nfn f(who: agent) {\n  wait until done == 1\n  if who == player.agent {\n    n = 1\n  }\n}\nfn g() {\n  start f(player.agent)\n}\n")]);
    let step_ops = script(&lowered, "uw_a_f__step");
    assert_eq!(step_ops.first().map(|op| op.name.as_str()), Some("try_begin"));
    assert!(step_ops.iter().any(|op| op.args == vec![Arg::Global("$uw_in_mission".into()), Arg::Int(1)]), "the step entry tests $uw_in_mission: {step_ops:?}");
    assert!(lowered.scripts.iter().any(|(name, _)| name == "uw_flow_map"), "and the map prelude exists");
}

#[test]
fn no_flow_no_stepper() {
    let lowered = lower_ok(&[("a", "var n = 0\nfn f() {\n  n = 1\n}\n")]);
    assert!(lowered.simple_triggers.is_empty());
    assert!(!lowered.scripts.iter().any(|(name, _)| name == "uw_flow_step"));
}

#[test]
fn a_flow_is_not_called_plainly() {
    let message = lower_err(&[("a", "fn f() {\n  wait 1 second\n}\nfn g() {\n  f()\n}\n")]);
    assert!(message.contains("`f` waits, so it cannot be called like a normal function"), "{message}");
    assert!(message.contains("start f(..)"), "{message}");
}

#[test]
fn start_needs_a_flow() {
    let message = lower_err(&[("a", "var n = 0\nfn f() {\n  n = 1\n}\nfn g() {\n  start f()\n}\n")]);
    assert!(message.contains("`f` has no `wait`, so it is not a flow"), "{message}");
}

#[test]
fn text_does_not_cross_a_wait() {
    let message = lower_err(&[("a", "fn f() {\n  let line = \"Hello\"\n  wait 1 second\n  display_message(line)\n}\n")]);
    assert!(message.contains("`line` holds text across a `wait`, which v1 does not allow"), "{message}");
    // Tur6-T23: the text-after-wait refusal carries the E5 register-lifetime code.
    let errors = common::try_lower(&[("a", "fn f() {\n  let line = \"Hello\"\n  wait 1 second\n  display_message(line)\n}\n")])
        .expect_err("text across a wait must be refused");
    assert!(
        errors.iter().any(|e| e.code == "E5" && e.message.contains("holds text across a `wait`")),
        "the refusal must carry E5, got {errors:?}"
    );
}

#[test]
fn max_is_checked() {
    let message = lower_err(&[("a", "fn f() max 300 {\n  wait 1 second\n}\n")]);
    assert!(message.contains("at most 255 copies"), "{message}");
    // D3k-b: `max 2` is built (one global set per copy); only the range is refused.
    lower_ok(&[("a", "fn f() max 2 {\n  wait 1 second\n}\n")]);
    let message = lower_err(&[("a", "var n = 0\nfn f() max 1 {\n  n = 1\n}\n")]);
    assert!(message.contains("has no `wait`"), "{message}");
}

#[test]
fn wait_outside_a_function_or_in_part_hours_is_an_error() {
    let message = lower_err(&[("a", "var n = 0\nevery 1 hour {\n  wait 1 second\n  n = 1\n}\n")]);
    assert!(message.contains("`wait` belongs in a function's own steps"), "{message}");
    let message = lower_err(&[("a", "fn f() {\n  wait 2.5 hours\n}\n")]);
    assert!(message.contains("whole hours"), "{message}");
}

#[test]
fn wait_for_an_event_gets_a_hidden_listener_and_resumes_with_its_value() {
    // D5k-a: `wait done(q) when q == 3` is a state. A hidden listener of `done` stores the event's value in a
    // pending global and sets its flag (only while `f` is at that state and nothing is pending -- an event that
    // arrives while the flow is busy elsewhere, or while an event is already pending, is dropped); the step
    // branch polls the flag, fills `q` from the pending global and clears it.
    let lowered = lower_ok(&[("a", "event done(q: number)\nfn f() {\n  wait done(q) when q == 3\n}\n")]);
    let flag = "$uw_a__uw_ev_a_f_1";
    let pending = "$uw_a__uw_ev_a_f_1_p0";
    let listener = script(&lowered, "uwon_a_done_1");
    let writes = |ops: &[Op], global: &str, value: &Arg| {
        ops.iter().any(|op| op.name == "assign" && op.args == vec![Arg::Global(global.into()), value.clone()])
    };
    assert!(writes(listener, pending, &Arg::Local(":q".into())), "{listener:?}");
    assert!(writes(listener, flag, &Arg::Int(1000)), "{listener:?}");
    assert!(
        listener.iter().any(|op| op.name == "eq" && op.args == vec![Arg::Global("$uw_a_f__state".into()), Arg::Int(1)]),
        "only an event that arrives while `f` waits counts: {listener:?}"
    );
    assert!(
        listener.iter().any(|op| op.name == "eq" && op.args == vec![Arg::Global(flag.into()), Arg::Int(0)]),
        "busy rule: a second event while one is pending is dropped: {listener:?}"
    );
    let step = script(&lowered, "uw_a_f__step");
    assert!(
        step.iter().any(|op| op.name == "neq" && op.args == vec![Arg::Global(flag.into()), Arg::Int(0)]),
        "the step branch polls the flag: {step:?}"
    );
    assert!(
        step.iter().any(|op| op.name == "assign" && op.args == vec![Arg::Local(":q".into()), Arg::Global(pending.into())]),
        "`q` is filled from the stored event value: {step:?}"
    );
    assert!(writes(step, flag, &Arg::Int(0)), "the flag is consumed on resume: {step:?}");
    assert!(writes(script(&lowered, "uw_a_f"), flag, &Arg::Int(0)), "entering the wait starts empty: {:?}",
        script(&lowered, "uw_a_f"));
}

#[test]
fn wait_for_a_mission_event_forwards_the_trigger_param_to_a_hidden_listener() {
    // D5k-a (engine waits): `wait mission.agent_hit(a) when a == 7` is a state like a user-event wait. One
    // forwarding trigger on the kit's `ti_on_agent_hit` reads the trigger's first parameter and calls the
    // synthetic event's dispatch script (`uw_mission_agent_hit`); its hidden listener stores `a` in the same
    // pending global a user event would (`$uw_a__uw_ev_a_f_1_p0`, behind the `state == 1 && flag == 0`
    // guard), and the step branch resumes from it. A flow that waits for nothing else keeps the trigger.
    let lowered = lower_ok(&[("a", "var n = 0\nfn f() {\n  wait mission.agent_hit(a) when a == 7\n  n = a\n}\n")]);
    let trigger = lowered
        .mission_triggers
        .iter()
        .find(|t| t.when == uw_core::TriggerWhen::Event("ti_on_agent_hit".to_owned()))
        .expect("the forwarding trigger");
    assert_eq!(trigger.body.len(), 2, "{trigger:?}");
    assert_eq!(trigger.body[0].name, "store_trigger_param_1");
    assert_eq!(trigger.body[1].name, "call_script");
    assert_eq!(trigger.body[1].args[0], Arg::Name("script_uw_mission_agent_hit".into()));
    let dispatch = script(&lowered, "uw_mission_agent_hit");
    assert_eq!(dispatch[0].name, "store_script_param", "{dispatch:?}");
    assert!(dispatch.iter().any(|op| op.args.first() == Some(&Arg::Name("script_uwon_mission_agent_hit_1".into()))), "{dispatch:?}");
    let flag = "$uw_a__uw_ev_a_f_1";
    let pending = "$uw_a__uw_ev_a_f_1_p0";
    let listener = script(&lowered, "uwon_mission_agent_hit_1");
    let writes = |ops: &[Op], global: &str, value: &Arg| {
        ops.iter().any(|op| op.name == "assign" && op.args == vec![Arg::Global(global.into()), value.clone()])
    };
    assert!(writes(listener, pending, &Arg::Local(":a".into())), "{listener:?}");
    assert!(writes(listener, flag, &Arg::Int(1000)), "{listener:?}");
    assert!(
        listener.iter().any(|op| op.name == "eq" && op.args == vec![Arg::Global("$uw_a_f__state".into()), Arg::Int(1)]),
        "only an event that arrives while `f` waits counts: {listener:?}"
    );
    assert!(
        listener.iter().any(|op| op.name == "eq" && op.args == vec![Arg::Global(flag.into()), Arg::Int(0)]),
        "busy rule: a second event while one is pending is dropped: {listener:?}"
    );
    let step = script(&lowered, "uw_a_f__step");
    assert!(
        step.iter().any(|op| op.name == "neq" && op.args == vec![Arg::Global(flag.into()), Arg::Int(0)]),
        "the step branch polls the flag: {step:?}"
    );
    assert!(
        step.iter().any(|op| op.name == "assign" && op.args == vec![Arg::Local(":a".into()), Arg::Global(pending.into())]),
        "`a` is filled from the stored trigger parameter: {step:?}"
    );
    assert!(writes(step, flag, &Arg::Int(0)), "the flag is consumed on resume: {step:?}");
    // no value: the wait as a value, a wrong name count, an unknown trigger and a non-mission engine
    // event are errors (the last still with the old workaround)
    let message = lower_err(&[("a", "fn f() {\n  let x = wait mission.agent_hit(a)\n}\n")]);
    assert!(message.contains("is an event, and waiting for it gives no value"), "{message}");
    let message = lower_err(&[("a", "fn f() {\n  wait mission.agent_hit(a, b)\n}\n")]);
    assert!(message.contains("gives 1 value(s) (value), but 2 name(s)"), "{message}");
    let message = lower_err(&[("a", "fn f() {\n  wait mission.dragon_flies(a)\n}\n")]);
    assert!(message.contains("the kit has no mission event `ti_on_dragon_flies`"), "{message}");
    // `wait key.pressed(q)` is built now (the key family has its own test below)
}

#[test]
fn wait_for_a_game_hook_forwards_the_script_param_to_a_hidden_listener() {
    // D5k-a (game family): `wait game.event_party_encounter(p) when p > 0` is a state like a
    // user-event wait. One forwarding block appended to the kit hook's script
    // (`game_event_party_encounter`) reads the hook's first script parameter and calls the synthetic
    // event's dispatch (`uw_game_event_party_encounter`); its hidden listener stores `p` in the same
    // pending global a user event would (`$uw_a__uw_ev_a_f_1_p0`, behind the `state == 1 && flag == 0`
    // guard), and the step branch resumes from it.
    let lowered = lower_ok(&[("a", "var n = 0\nfn f() {\n  wait game.event_party_encounter(p) when p > 0\n  n = p\n}\n")]);
    let (_, appends) = lowered
        .script_appends
        .iter()
        .find(|(script, _)| script == "game_event_party_encounter")
        .expect("the forwarding block appended to the kit hook");
    let at = appends
        .iter()
        .position(|op| op.name == "store_script_param")
        .expect("the hook's first script parameter is read");
    assert_eq!(appends[at].args, vec![Arg::Local(":uw_game_value".into()), Arg::Int(1)], "{appends:?}");
    let call = appends[at + 1].clone();
    assert_eq!(call.name, "call_script", "{appends:?}");
    assert_eq!(
        call.args,
        vec![Arg::Name("script_uw_game_event_party_encounter".into()), Arg::Local(":uw_game_value".into())],
        "{appends:?}"
    );
    let dispatch = script(&lowered, "uw_game_event_party_encounter");
    assert_eq!(dispatch[0].name, "store_script_param", "{dispatch:?}");
    assert!(dispatch.iter().any(|op| op.args.first() == Some(&Arg::Name("script_uwon_game_event_party_encounter_1".into()))), "{dispatch:?}");
    let flag = "$uw_a__uw_ev_a_f_1";
    let pending = "$uw_a__uw_ev_a_f_1_p0";
    let listener = script(&lowered, "uwon_game_event_party_encounter_1");
    let writes = |ops: &[Op], global: &str, value: &Arg| {
        ops.iter().any(|op| op.name == "assign" && op.args == vec![Arg::Global(global.into()), value.clone()])
    };
    assert!(writes(listener, pending, &Arg::Local(":p".into())), "{listener:?}");
    assert!(writes(listener, flag, &Arg::Int(1000)), "{listener:?}");
    assert!(
        listener.iter().any(|op| op.name == "eq" && op.args == vec![Arg::Global("$uw_a_f__state".into()), Arg::Int(1)]),
        "only a hook call while `f` waits counts: {listener:?}"
    );
    assert!(
        listener.iter().any(|op| op.name == "eq" && op.args == vec![Arg::Global(flag.into()), Arg::Int(0)]),
        "busy rule: a second call while one is pending is dropped: {listener:?}"
    );
    let step = script(&lowered, "uw_a_f__step");
    assert!(
        step.iter().any(|op| op.name == "assign" && op.args == vec![Arg::Local(":p".into()), Arg::Global(pending.into())]),
        "`p` is filled from the stored hook parameter: {step:?}"
    );
    assert!(writes(step, flag, &Arg::Int(0)), "the flag is consumed on resume: {step:?}");
    // an engine-only hook forwards from the script the build makes for it, not from appends
    let lowered = lower_ok(&[("a", "var n = 0\nfn f() {\n  wait game.character_screen_requested(p)\n  n = p\n}\n")]);
    let hook = script(&lowered, "game_character_screen_requested");
    assert!(
        hook.iter().any(|op| op.name == "call_script" && op.args.first() == Some(&Arg::Name("script_uw_game_character_screen_requested".into()))),
        "the forwarding block is in the engine-only hook's own script: {hook:?}"
    );
    assert!(!lowered.script_appends.iter().any(|(s, _)| s == "game_character_screen_requested"), "not appended anywhere");
    // a hook answering in reg0 keeps reg0 around the forwarding block, as around an `on` listener
    let lowered = lower_ok(&[("a", "var n = 0\nfn f() {\n  wait game.get_multiplayer_game_type_enum(p)\n  n = p\n}\n")]);
    let (_, appends) = lowered
        .script_appends
        .iter()
        .find(|(script, _)| script == "game_get_multiplayer_game_type_enum")
        .expect("appended");
    assert_eq!(appends.first().map(|op| (op.name.as_str(), op.args.get(1))), Some(("assign", Some(&Arg::Reg(0)))), "{appends:?}");
    assert_eq!(appends.last().map(|op| (op.name.as_str(), op.args.first())), Some(("assign", Some(&Arg::Reg(0)))), "{appends:?}");
    // errors: the wait as a value, a wrong name count, an unknown hook, and a bound `game.start`
    let message = lower_err(&[("a", "fn f() {\n  let x = wait game.event_party_encounter(p)\n}\n")]);
    assert!(message.contains("is an event, and waiting for it gives no value"), "{message}");
    let message = lower_err(&[("a", "fn f() {\n  wait game.event_party_encounter(p, q)\n}\n")]);
    assert!(message.contains("gives 1 value(s) (value), but 2 name(s)"), "{message}");
    let message = lower_err(&[("a", "fn f() {\n  wait game.dragon_flies(p)\n}\n")]);
    assert!(message.contains("`game.dragon_flies` is not an engine hook"), "{message}");
    let message = lower_err(&[("a", "fn f() {\n  wait game.start(p)\n}\n")]);
    assert!(message.contains("`game.start` takes no bound object"), "{message}");
}

#[test]
fn wait_for_a_scene_prop_event_forwards_the_trigger_param_to_a_hidden_listener() {
    // D5k-a (scene-prop family): `wait scene_prop.cuttable_tree.hit(p)` is a state like a user-event
    // wait. One forwarding block in that prop's trigger list, on `ti_on_scene_prop_hit`, reads the
    // trigger's first parameter and calls the synthetic event's dispatch
    // (`uw_scene_prop_cuttable_tree_hit`); its hidden listener stores `p` in the same pending global
    // a user event would, behind the `state == 1 && flag == 0` guard.
    let lowered = lower_ok(&[("a", "var n = 0\nfn f() {\n  wait scene_prop.cuttable_tree.hit(p) when p > 0\n  n = p\n}\n")]);
    let (_, _, ops) = lowered
        .scene_prop_triggers
        .iter()
        .find(|(prop, constant, _)| prop == "cuttable_tree" && constant == "ti_on_scene_prop_hit")
        .expect("the forwarding block in the prop's trigger list");
    assert_eq!(ops.len(), 2, "{ops:?}");
    assert_eq!(ops[0].name, "store_trigger_param_1", "{ops:?}");
    assert_eq!(ops[0].args, vec![Arg::Local(":uw_scene_prop_value".into())], "{ops:?}");
    assert_eq!(ops[1].name, "call_script", "{ops:?}");
    assert_eq!(
        ops[1].args,
        vec![Arg::Name("script_uw_scene_prop_cuttable_tree_hit".into()), Arg::Local(":uw_scene_prop_value".into())],
        "{ops:?}"
    );
    let dispatch = script(&lowered, "uw_scene_prop_cuttable_tree_hit");
    assert_eq!(dispatch[0].name, "store_script_param", "{dispatch:?}");
    assert!(dispatch.iter().any(|op| op.args.first() == Some(&Arg::Name("script_uwon_scene_prop_cuttable_tree_hit_1".into()))), "{dispatch:?}");
    let flag = "$uw_a__uw_ev_a_f_1";
    let pending = "$uw_a__uw_ev_a_f_1_p0";
    let listener = script(&lowered, "uwon_scene_prop_cuttable_tree_hit_1");
    let writes = |ops: &[Op], global: &str, value: &Arg| {
        ops.iter().any(|op| op.name == "assign" && op.args == vec![Arg::Global(global.into()), value.clone()])
    };
    assert!(writes(listener, pending, &Arg::Local(":p".into())), "{listener:?}");
    assert!(writes(listener, flag, &Arg::Int(1000)), "{listener:?}");
    assert!(
        listener.iter().any(|op| op.name == "eq" && op.args == vec![Arg::Global("$uw_a_f__state".into()), Arg::Int(1)]),
        "only a trigger while `f` waits counts: {listener:?}"
    );
    assert!(
        listener.iter().any(|op| op.name == "eq" && op.args == vec![Arg::Global(flag.into()), Arg::Int(0)]),
        "busy rule: a second trigger while one is pending is dropped: {listener:?}"
    );
    let step = script(&lowered, "uw_a_f__step");
    assert!(
        step.iter().any(|op| op.name == "assign" && op.args == vec![Arg::Local(":p".into()), Arg::Global(pending.into())]),
        "`p` is filled from the stored trigger parameter: {step:?}"
    );
    assert!(writes(step, flag, &Arg::Int(0)), "the flag is consumed on resume: {step:?}");
    // errors: an unknown trigger, an unknown prop, and the wait as a value
    let message = lower_err(&[("a", "fn f() {\n  wait scene_prop.cuttable_tree.explodes(p)\n}\n")]);
    assert!(message.contains("the kit has no scene prop event `ti_on_scene_prop_explodes`"), "{message}");
    let message = lower_err(&[("a", "fn f() {\n  wait scene_prop.no_such_prop.hit(p)\n}\n")]);
    assert!(message.contains("the kit has no scene prop 'no_such_prop'"), "{message}");
    let message = lower_err(&[("a", "fn f() {\n  let x = wait scene_prop.cuttable_tree.hit(p)\n}\n")]);
    assert!(message.contains("is an event, and waiting for it gives no value"), "{message}");
}

#[test]
fn wait_for_a_key_edge_polls_the_dispatcher_and_forwards_to_a_hidden_listener() {
    // D5k-a (key family): a key edge has no trigger to forward from, so one polling block in the
    // mission dispatcher (`uw_mission_frame`, ahead of the flow-step call) reads the key's held
    // state every frame, keeps it in the key's one prev-state global, and on the rising/falling
    // edge calls that edge's synthetic dispatch (`uw_key_pressed`/`uw_key_released`) with the key
    // constant's number. `wait key.pressed(q, k)`: `q` is the selector (as in `on key.pressed(q)`),
    // the optional second name `k` is the binding and gets that number through the same hidden
    // listener a user-event wait has (pending global behind the `state == 1 && flag == 0` guard,
    // `when` tested there at the dispatch).
    let lowered = lower_ok(&[("a", "var n = 0\nfn f() {\n  wait key.pressed(q, k) when k > 0\n  n = k\n}\n")]);
    let frame = script(&lowered, MISSION_FRAME);
    let previous = "$uw_key__uw_keyprev_key_q";
    assert!(
        frame.iter().any(|op| op.name == "key_is_down" && op.args == vec![Arg::Name("key_q".into())]),
        "the key is polled held, every frame: {frame:?}"
    );
    let saved = frame
        .iter()
        .position(|op| op.name == "assign" && op.args == vec![Arg::Global(previous.into()), Arg::Local(":uw_key_down".into())])
        .expect("this frame's state is remembered in the prev-state global");
    let pressed = frame
        .iter()
        .position(|op| {
            op.name == "call_script"
                && op.args == vec![Arg::Name("script_uw_key_pressed".into()), Arg::Int(16)]
        })
        .expect("the rising edge dispatches `key.pressed` with `key_q`'s number (16)");
    let released = frame
        .iter()
        .position(|op| {
            op.name == "call_script"
                && op.args == vec![Arg::Name("script_uw_key_released".into()), Arg::Int(16)]
        })
        .expect("the falling edge dispatches `key.released` with the same number");
    assert!(saved < pressed && pressed < released, "state first, then pressed, then released: {frame:?}");
    let steps = frame
        .iter()
        .position(|op| op.name == "call_script" && op.args == vec![Arg::Name("script_uw_flow_step".into())])
        .expect("the dispatcher ends by stepping the flows");
    assert!(released < steps, "the poll runs ahead of the flow steps in the same frame: {frame:?}");
    assert!(
        lowered.schedule.iter().any(|s| s.what == "wait key edge poll (q)"),
        "the poll is one scheduled dispatcher item: {:?}",
        lowered.schedule
    );
    let dispatch = script(&lowered, "uw_key_pressed");
    assert_eq!(dispatch[0].name, "store_script_param", "{dispatch:?}");
    assert!(dispatch.iter().any(|op| op.args.first() == Some(&Arg::Name("script_uwon_key_pressed_1".into()))), "{dispatch:?}");
    let flag = "$uw_a__uw_ev_a_f_1";
    let pending = "$uw_a__uw_ev_a_f_1_p0";
    let listener = script(&lowered, "uwon_key_pressed_1");
    let writes = |ops: &[Op], global: &str, value: &Arg| {
        ops.iter().any(|op| op.name == "assign" && op.args == vec![Arg::Global(global.into()), value.clone()])
    };
    assert!(writes(listener, pending, &Arg::Local(":k".into())), "the selector `q` is dropped, `k` binds: {listener:?}");
    assert!(writes(listener, flag, &Arg::Int(1000)), "{listener:?}");
    assert!(
        listener.iter().any(|op| op.name == "eq" && op.args == vec![Arg::Global("$uw_a_f__state".into()), Arg::Int(1)]),
        "only an edge while `f` waits counts: {listener:?}"
    );
    assert!(
        listener.iter().any(|op| op.name == "eq" && op.args == vec![Arg::Global(flag.into()), Arg::Int(0)]),
        "busy rule: a second edge while one is pending is dropped: {listener:?}"
    );
    assert!(
        listener.iter().any(|op| op.name == "gt" && op.args == vec![Arg::Local(":k".into()), Arg::Int(0)]),
        "the `when` is tested in the listener at the dispatch, over the bound name: {listener:?}"
    );
    let step = script(&lowered, "uw_a_f__step");
    assert!(
        step.iter().any(|op| op.name == "assign" && op.args == vec![Arg::Local(":k".into()), Arg::Global(pending.into())]),
        "`k` is filled from the stored key number: {step:?}"
    );
    assert!(writes(step, flag, &Arg::Int(0)), "the flag is consumed on resume: {step:?}");
    // no bound name: the selector alone waits (`n` is never the event's value)
    let lowered = lower_ok(&[("a", "var n = 0\nfn f() {\n  wait key.released(alt)\n  n = 1\n}\n")]);
    let frame = script(&lowered, MISSION_FRAME);
    assert!(
        frame.iter().any(|op| op.name == "key_is_down" && op.args == vec![Arg::Name("key_left_alt".into())]),
        "the `alt` alias resolves as in `on key.*`: {frame:?}"
    );
    assert!(
        frame.iter().any(|op| op.name == "assign" && op.args.first() == Some(&Arg::Global("$uw_key__uw_keyprev_key_left_alt".into()))),
        "one prev-state global per key: {frame:?}"
    );
    // a game control (`gk_*`) polls through `game_key_is_down` and carries its constant (38)
    let lowered = lower_ok(&[("a", "var n = 0\nfn f() {\n  wait key.pressed(kick, k)\n  n = k\n}\n")]);
    let frame = script(&lowered, MISSION_FRAME);
    assert!(
        frame.iter().any(|op| op.name == "game_key_is_down" && op.args == vec![Arg::Name("gk_kick".into())]),
        "a rebindable control: {frame:?}"
    );
    assert!(
        frame.iter().any(|op| op.name == "call_script" && op.args == vec![Arg::Name("script_uw_key_pressed".into()), Arg::Int(38)]),
        "the control's constant is the dispatched value: {frame:?}"
    );
    // both edges of one key share the single poll block (one prev-state global, polled once)
    let lowered = lower_ok(&[("a", "var n = 0\nfn f() {\n  wait key.pressed(q)\n  wait key.released(q)\n  n = 1\n}\n")]);
    let frame = script(&lowered, MISSION_FRAME);
    assert_eq!(
        frame.iter().filter(|op| op.name == "key_is_down").count(),
        1,
        "one poll for both edges: {frame:?}"
    );
    // errors: no key, an unknown key, too many names, a path as the key, and the wait as a value
    let message = lower_err(&[("a", "fn f() {\n  wait key.pressed()\n}\n")]);
    assert!(message.contains("which key?"), "{message}");
    let message = lower_err(&[("a", "fn f() {\n  wait key.pressed(nothing)\n}\n")]);
    assert!(message.contains("neither `key_nothing` nor `gk_nothing`"), "{message}");
    let message = lower_err(&[("a", "fn f() {\n  wait key.pressed(q, k, extra)\n}\n")]);
    assert!(message.contains("one key and at most one bound name"), "{message}");
    let message = lower_err(&[("a", "fn f() {\n  wait key.pressed(some.key)\n}\n")]);
    assert!(message.contains("is not a key name: write the key plain"), "{message}");
    let message = lower_err(&[("a", "fn f() {\n  let x = wait key.pressed(q)\n}\n")]);
    assert!(message.contains("is an event, and waiting for it gives no value"), "{message}");
}

#[test]
fn kept_locals_never_touch_the_control_globals() {
    // a parameter called `state` or `due` must not overwrite the flow's own state or deadline (CodeRabbit)
    let lowered = lower_ok(&[("a", "var n = 0\nfn job(state: number, due: number) {\n  wait 1 second\n  n = state + due\n}\nfn g() {\n  start job(7, 8)\n}\n")]);
    let start = script(&lowered, "uw_a_job");
    let writes = |name: &str| start.iter().any(|op| op.name == "assign" && op.args.first() == Some(&Arg::Global(name.into())));
    assert!(writes("$uw_a_job__l_state") && writes("$uw_a_job__l_due"));
    assert!(!start.iter().any(|op| op.args == vec![Arg::Global("$uw_a_job__state".into()), Arg::Local(":state".into())]));
}

#[test]
fn a_flow_handle_starts_as_none() {
    let lowered = lower_ok(&[("a", "var h: flow\nfn f() {\n  wait 1 second\n}\nfn g() {\n  h = start f()\n  if h == none {\n    h.cancel()\n  }\n}\n")]);
    let start = &lowered.script_appends.iter().find(|(name, _)| name == "game_start").expect("game_start").1;
    assert!(start.iter().any(|op| op.name == "assign" && op.args == vec![Arg::Global("$uw_a_h".into()), Arg::Int(-1)]));
}

/// E-M1-02: a hook's answer is wanted at once.
#[test]
fn wait_in_an_answer_to_the_engine_is_an_error() {
    let message = lower_err(&[("a", "override script.game_get_troop_wage(t, p) -> number {\n  wait 1 hour\n  return 1\n}\n")]);
    assert!(message.contains("gives its answer to the engine at once"), "{message}");
}

/// E-M1-04: seconds do not pass on the map.
#[test]
fn a_flow_that_waits_seconds_and_only_starts_on_the_map_warns() {
    let flow = "var n = 0\nfn job() {\n  wait 5 seconds\n  n = 1\n}\nfn go() {\n  start job()\n}\n";
    let warned = |rest: &str| {
        let lowered = lower_ok(&[("a", &format!("{flow}{rest}"))]);
        let found: Vec<_> = lowered.warnings.iter().filter(|w| w.message.contains("only started on the map")).collect();
        assert!(found.iter().all(|w| w.line == 3 && w.span.is_some()), "{found:?}");
        found.len()
    };
    assert_eq!(warned("every 2 hours {\n  go()\n}\n"), 1, "through a function");
    assert_eq!(warned("every 2 hours {\n  start job()\n}\n"), 1);
    assert_eq!(warned("every 2 seconds {\n  go()\n}\n"), 0, "in a mission");
    assert_eq!(warned("every 2 hours {\n  go()\n}\nevery 2 seconds {\n  go()\n}\n"), 0, "both");
    assert_eq!(warned("every 2 hours {\n  go()\n  screen.mission()\n}\n"), 0, "the block opens the scene itself");
    assert_eq!(warned(""), 0, "never started");
    let other = |flow: &str| {
        let lowered = lower_ok(&[("a", &format!("{flow}every 2 hours {{
  start job()
}}
"))]);
        lowered.warnings.iter().filter(|w| w.message.contains("`job` waits on mission time")).count()
    };
    assert_eq!(other("const PAUSE = 5 seconds
fn job() {
  wait PAUSE
}
"), 1, "a constant duration");
    assert_eq!(other("fn inner() {
  wait 5 seconds
}
fn job() {
  wait inner()
}
"), 1, "a waited flow's seconds");
    assert_eq!(other("const PAUSE = 5 hours
fn job() {
  wait PAUSE
}
"), 0, "game time");
}
