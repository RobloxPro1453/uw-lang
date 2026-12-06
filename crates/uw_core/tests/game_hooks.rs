//! `on game.<hook>` (DIL_V1 §14): one rule for every engine hook. A kit hook gets the listener at the end of its
//! Native body; an engine-only hook (`kit-meta/engine_hooks.toml`, names from the engine's log) gets a new script.
//! Each listener is its own `try_begin … try_end`, so a failing `when` stops neither Native nor another listener.

use uw_core::{Arg, Op};

mod common;
use common::{lower_err, lower_ok};

fn names(ops: &[Op]) -> Vec<&str> {
    ops.iter().map(|op| op.name.as_str()).collect()
}

#[test]
fn a_kit_hook_listener_is_appended_to_the_native_script() {
    let lowered = lower_ok(&[("w", "var seen = 0\non game.event_party_encounter {\n  seen += 1\n}\n")]);
    let (_, ops) = lowered
        .script_appends
        .iter()
        .find(|(script, _)| script == "game_event_party_encounter")
        .expect("appended to the kit's hook script");
    assert_eq!(ops.first().map(|op| op.name.as_str()), Some("try_begin"), "{:?}", names(ops));
    assert_eq!(ops.last().map(|op| op.name.as_str()), Some("try_end"));
    assert!(!lowered.scripts.iter().any(|(name, _)| name == "game_event_party_encounter"), "a kit hook is not remade");
}

#[test]
fn two_listeners_with_when_each_get_their_own_try_block() {
    let lowered = lower_ok(&[(
        "w",
        "var a = 0\nvar b = 0\non game.event_party_encounter when a > 1 {\n  a += 1\n}\non game.event_party_encounter when b > 1 {\n  b += 1\n}\n",
    )]);
    let (_, ops) = lowered.script_appends.iter().find(|(s, _)| s == "game_event_party_encounter").expect("appended");
    let n = names(ops);
    assert_eq!(n.iter().filter(|name| **name == "try_begin").count(), 2, "{n:?}");
    // the first listener's condition sits inside its own block: it closes before the second one opens
    let first_end = n.iter().position(|name| *name == "try_end").expect("first try_end");
    let second_begin = n.iter().rposition(|name| *name == "try_begin").expect("second try_begin");
    assert!(first_end < second_begin, "{n:?}");
    assert!(n[..first_end].contains(&"gt"), "{n:?}");
}

#[test]
fn a_game_start_listener_with_when_does_not_stop_the_next_one() {
    let lowered = lower_ok(&[("w", "var a = 0\non game.start when a > 1 {\n  a += 1\n}\non game.start {\n  a += 2\n}\n")]);
    let (_, ops) = lowered.script_appends.iter().find(|(s, _)| s == "game_start").expect("game_start");
    let n = names(ops);
    let gt = n.iter().position(|name| *name == "gt").expect("the when");
    let close = n.iter().position(|name| *name == "try_end").expect("closed");
    assert!(n[..gt].contains(&"try_begin") && gt < close, "{n:?}");
}

#[test]
fn a_hook_answering_in_reg0_keeps_reg0_around_the_listener() {
    // game_get_troop_wage answers through trigger_result (hooks.toml): no reg0 keeping
    let lowered = lower_ok(&[("w", "var n = 0\non game.get_troop_wage(t) {\n  n += 1\n}\n")]);
    let (_, ops) = lowered.script_appends.iter().find(|(s, _)| s == "game_get_troop_wage").expect("appended");
    assert!(!ops.iter().any(|op| op.args.contains(&Arg::Reg(0))), "{:?}", names(ops));
    // the bound name gets the hook's first parameter
    assert!(ops.iter().any(|op| op.name == "store_script_param" && op.args == [Arg::Local(":t".into()), Arg::Int(1)]), "{:?}", names(ops));
    // game_get_multiplayer_game_type_enum answers in reg0: the listener keeps it
    let lowered = lower_ok(&[("w", "var n = 0
on game.get_multiplayer_game_type_enum {
  n += 1
}
")]);
    let (_, ops) = lowered.script_appends.iter().find(|(s, _)| s == "game_get_multiplayer_game_type_enum").expect("appended");
    assert_eq!(ops.first().map(|op| (op.name.as_str(), op.args.get(1))), Some(("assign", Some(&Arg::Reg(0)))));
    assert_eq!(ops.last().map(|op| (op.name.as_str(), op.args.first())), Some(("assign", Some(&Arg::Reg(0)))));
}

#[test]
fn an_engine_only_hook_makes_its_script() {
    let lowered = lower_ok(&[(
        "w",
        "var pressed = 0\non game.character_screen_requested {\n  pressed += 1\n}\non game.character_screen_requested {\n  pressed += 1\n}\n",
    )]);
    let (_, ops) = lowered
        .scripts
        .iter()
        .find(|(name, _)| name == "game_character_screen_requested")
        .expect("the engine-only hook becomes a script of its own name");
    assert_eq!(names(ops).iter().filter(|n| **n == "try_begin").count(), 2, "both listeners in one script");
    assert!(!lowered.script_appends.iter().any(|(s, _)| s == "game_character_screen_requested"));
}

#[test]
fn an_unknown_hook_says_where_names_come_from() {
    let err = lower_err(&[("w", "on game.dragon_flies {\n}\n")]);
    assert!(err.contains("not an engine hook") && err.contains("hooks.toml"), "{err}");
    let err = lower_err(&[("w", "on game.troop_wage {\n}\n")]);
    assert!(err.contains("game.get_troop_wage"), "{err}");
}

#[test]
fn every_kit_hook_in_hooks_toml_and_engine_hook_is_known() {
    let hooks = uw_core::lower::kit::engine_hooks();
    let kit = hooks.iter().filter(|h| h.source == uw_core::lower::kit::HookSource::Kit).count();
    assert_eq!(kit, 49, "hooks.toml lists the kit's 49 game_* scripts");
    assert!(hooks.iter().any(|h| h.script == "game_character_screen_requested"));
    let wage = uw_core::lower::kit::engine_hook("game_get_troop_wage").expect("in hooks.toml");
    assert_eq!(wage.channels, ["trigger_result"]);
}
