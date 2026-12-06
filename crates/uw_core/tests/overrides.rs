//! `override script.<name>` (DIL_V1 §14, ROADMAP E): a Native script changed by its name — replaced, turned off,
//! wrapped around Native's own body with `native()`, or (on an engine hook) answered with `-> number`.

use uw_core::{Arg, Op};

mod common;
use common::{lower_err, lower_ok};

fn names(ops: &[Op]) -> Vec<&str> {
    ops.iter().map(|op| op.name.as_str()).collect()
}

fn replaced<'a>(lowered: &'a uw_core::Lowered, script: &str) -> &'a [Op] {
    lowered
        .overrides
        .iter()
        .find(|(table, id, _)| table == "scripts" && id == script)
        .and_then(|(_, _, ops)| ops.as_deref())
        .unwrap_or_else(|| panic!("no override of {script}: {:?}", lowered.overrides))
}

#[test]
fn a_body_replaces_the_native_script_and_reads_its_parameters() {
    let lowered = lower_ok(&[("m", "var last = 0\noverride script.give_center_to_lord(center, lord) {\n  last = lord\n}\n")]);
    let ops = replaced(&lowered, "give_center_to_lord");
    assert_eq!(ops[0].name, "store_script_param");
    assert_eq!(ops[0].args, vec![Arg::Local(":center".into()), Arg::Int(1)]);
    assert_eq!(ops[1].args, vec![Arg::Local(":lord".into()), Arg::Int(2)]);
    assert!(ops.iter().any(|op| op.name == "assign" && op.args.contains(&Arg::Local(":lord".into()))), "{:?}", names(ops));
}

#[test]
fn when_false_empties_the_script() {
    let lowered = lower_ok(&[("m", "override script.give_center_to_lord when false\n")]);
    assert!(replaced(&lowered, "give_center_to_lord").is_empty());
}

#[test]
fn native_call_splits_the_body_around_natives_own() {
    let lowered = lower_ok(&[(
        "m",
        "var before = 0\nvar after = 0\noverride script.give_center_to_lord(center) {\n  before += 1\n  native()\n  after += 1\n}\n",
    )]);
    assert!(lowered.overrides.is_empty(), "a wrap does not replace Native: {:?}", lowered.overrides);
    let (_, pre) = lowered.script_prepends.iter().find(|(s, _)| s == "give_center_to_lord").expect("before part");
    let (_, post) = lowered.script_appends.iter().find(|(s, _)| s == "give_center_to_lord").expect("after part");
    // each part is its own block, so a failing condition in it never skips Native's body
    assert_eq!((pre.first().unwrap().name.as_str(), pre.last().unwrap().name.as_str()), ("try_begin", "try_end"));
    assert_eq!((post.first().unwrap().name.as_str(), post.last().unwrap().name.as_str()), ("try_begin", "try_end"));
    assert!(names(pre).contains(&"val_add") && names(post).contains(&"val_add"));
}

#[test]
fn a_hook_answer_is_a_function_whose_result_the_hook_gives_back() {
    let lowered = lower_ok(&[(
        "m",
        "override script.game_get_troop_wage(troop, party) -> number {\n  if troop == 0 {\n    return 5\n  }\n  return 10\n}\n",
    )]);
    let ops = replaced(&lowered, "game_get_troop_wage");
    let n = names(ops);
    assert_eq!(&n[..2], ["store_script_param", "store_script_param"], "{n:?}");
    let call = ops.iter().find(|op| op.name == "call_script").expect("calls the answer function");
    assert_eq!(call.args[0], Arg::Name("script_uw_m_override__game_get_troop_wage".into()));
    assert!(n.contains(&"set_trigger_result"), "{n:?}");
    // Native's callers read the answer from reg0: the same whole number goes there last
    let set = ops.iter().find(|op| op.name == "set_trigger_result").unwrap();
    let last = ops.last().unwrap();
    assert_eq!((last.name.as_str(), &last.args[0], &last.args[1]), ("assign", &Arg::Reg(0), &set.args[0]));
    assert!(lowered.scripts.iter().any(|(name, _)| name == "uw_m_override__game_get_troop_wage"));
}

#[test]
fn one_owner_per_script_but_wraps_chain() {
    let err = lower_err(&[
        ("a", "override script.give_center_to_lord when false\n"),
        ("b", "override script.give_center_to_lord {\n  let x = 1\n}\n"),
    ]);
    assert!(err.contains("already overridden"), "{err}");
    let lowered = lower_ok(&[(
        "a",
        "var n = 0\noverride script.give_center_to_lord {\n  n += 1\n  native()\n}\noverride script.give_center_to_lord {\n  native()\n  n += 2\n}\n",
    )]);
    assert!(lowered.script_prepends.iter().any(|(s, _)| s == "give_center_to_lord"));
    assert!(lowered.script_appends.iter().any(|(s, _)| s == "give_center_to_lord"));
}

#[test]
fn wrong_uses_say_what_to_write() {
    let err = lower_err(&[("m", "override script.no_such_script when false\n")]);
    assert!(err.contains("no script 'no_such_script'"), "{err}");
    let err = lower_err(&[("m", "override script.give_center_to_lord() -> number {\n  return 1\n}\n")]);
    assert!(err.contains("plain script"), "{err}");
    let err = lower_err(&[("m", "override script.game_get_multiplayer_game_type_enum() -> number {\n  return 1\n}\n")]);
    assert!(err.contains("reg0"), "{err}");
    let err = lower_err(&[("m", "override menu.camp when false\n")]);
    assert!(err.contains("only `override script.<name>`"), "{err}");
    let err = lower_err(&[("m", "override script.give_center_to_lord {\n  native()\n  native()\n}\n")]);
    assert!(err.contains("once"), "{err}");
}

#[test]
fn hook_parameters_take_their_kind_from_the_kit_or_their_name() {
    // game test 2026-12-06: an untyped `troop` was a number, divided by 1000, and every troop became the player
    let lowered = lower_ok(&[(
        "m",
        "override script.game_get_troop_wage(troop, party) -> number {
  if troop.is_hero {
    return 0
  }
  return 1
}
",
    )]);
    let (_, body) = lowered.scripts.iter().find(|(n, _)| n == "uw_m_override__game_get_troop_wage").expect("answer fn");
    let hero = body.iter().find(|op| op.name == "troop_is_hero").expect("reads is_hero");
    assert_eq!(hero.args[0], Arg::Local(":troop".into()), "{:?}", names(body));
    assert!(!names(body).contains(&"store_div"), "an object is not divided: {:?}", names(body));
}

#[test]
fn a_name_made_before_native_is_read_after_it() {
    // CodeRabbit 2026-12-06: each half had its own scope, so `saved` was unknown after `native()`
    let lowered = lower_ok(&[(
        "m",
        "var kept = 0
override script.give_center_to_lord(center) {
  let saved = kept
  native()
  kept = saved
}
",
    )]);
    let (_, post) = lowered.script_appends.iter().find(|(s, _)| s == "give_center_to_lord").expect("after part");
    assert!(post.iter().any(|op| op.args.contains(&Arg::Local(":saved".into()))), "{:?}", names(post));
}

#[test]
fn an_engine_only_hook_overridden_with_a_body_or_off_is_made_by_the_build() {
    let lowered = lower_ok(&[("m", "var n = 0
override script.game_character_screen_requested {
  n += 1
}
")]);
    assert!(lowered.scripts.iter().any(|(s, _)| s == "game_character_screen_requested"));
    assert!(lowered.overrides.is_empty(), "{:?}", lowered.overrides);
    let lowered = lower_ok(&[("m", "override script.game_character_screen_requested when false
")]);
    assert!(lowered.scripts.iter().any(|(s, ops)| s == "game_character_screen_requested" && ops.is_empty()));
}
