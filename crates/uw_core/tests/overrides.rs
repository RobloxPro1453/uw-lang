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
    let err = lower_err(&[("m", "override quest.x.y { a 1 }\n")]);
    assert!(err.contains("is not a kind of record") || err.contains("named `<kind>.<name>`"), "{err}");
    let err = lower_err(&[("m", "override menu.camp.camp_action.x when false\n")]);
    assert!(err.contains("write `menu.<menu>`"), "{err}");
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

// ROADMAP E11: the same verb on menus, menu options, dialog lines and records.

use uw_core::{BlockEdit, EditAt, EditChange, NativeEdit};

fn edits_at<'a>(lowered: &'a uw_core::Lowered, at: &EditAt) -> Vec<&'a NativeEdit> {
    lowered.native_edits.iter().filter(|e| &e.at == at).collect()
}

fn menu(name: &str) -> EditAt {
    EditAt::Entry { table: "menus".into(), name: name.into() }
}

fn ops_at<'a>(edits: &[&'a NativeEdit], want: &[usize], want_how: BlockEdit) -> &'a [Op] {
    edits
        .iter()
        .find_map(|e| match &e.change {
            EditChange::Ops { path, how, ops } if path == want && *how == want_how => Some(ops.as_slice()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no {want_how:?} at {want:?}: {edits:?}"))
}

#[test]
fn a_menu_override_replaces_its_enter_block_and_text() {
    let lowered = lower_ok(&[("m", "var seen = 0\noverride menu.camp \"A quiet camp.\" {\n  seen += 1\n}\n")]);
    let edits = edits_at(&lowered, &menu("camp"));
    assert!(edits.iter().any(|e| e.change == EditChange::Text { path: vec![2], text: "A quiet camp.".into() }), "{edits:?}");
    let enter = ops_at(&edits, &[4], BlockEdit::Replace);
    assert!(names(enter).contains(&"val_add"), "{:?}", names(enter));
    assert_eq!(edits[0].origin, "m:2");
}

#[test]
fn a_menu_wrap_keeps_natives_enter_block() {
    let lowered = lower_ok(&[("m", "var a = 0\noverride menu.camp {\n  a += 1\n  native()\n  a += 2\n}\n")]);
    let edits = edits_at(&lowered, &menu("camp"));
    let before = ops_at(&edits, &[4], BlockEdit::Prepend);
    let after = ops_at(&edits, &[4], BlockEdit::Append);
    assert_eq!((before[0].name.as_str(), after[0].name.as_str()), ("try_begin", "try_begin"));
    assert!(!edits.iter().any(|e| matches!(e.change, EditChange::Ops { how: BlockEdit::Replace, .. })), "{edits:?}");
}

#[test]
fn when_false_empties_a_menus_enter_block() {
    let lowered = lower_ok(&[("m", "override menu.camp when false\n")]);
    assert!(ops_at(&edits_at(&lowered, &menu("camp")), &[4], BlockEdit::Replace).is_empty());
}

#[test]
fn an_option_override_changes_text_condition_and_consequence_at_its_place() {
    let lowered = lower_ok(&[(
        "m",
        "var n = 0\noverride menu.camp.camp_wait_here \"Rest a while.\" when n > 2 {\n  n = 0\n}\n",
    )]);
    let edits = edits_at(&lowered, &menu("camp"));
    // camp_wait_here is the 2nd option of the kit's camp menu: field 5, place 1
    assert!(edits.iter().any(|e| e.change == EditChange::Text { path: vec![5, 1, 2], text: "Rest a while.".into() }), "{edits:?}");
    let condition = ops_at(&edits, &[5, 1, 1], BlockEdit::Replace);
    assert!(names(condition).contains(&"gt"), "{:?}", names(condition));
    let consequence = ops_at(&edits, &[5, 1, 3], BlockEdit::Replace);
    assert!(names(consequence).contains(&"assign"), "{:?}", names(consequence));
}

#[test]
fn when_false_hides_an_option() {
    let lowered = lower_ok(&[("m", "override menu.camp.camp_action when false\n")]);
    let edits = edits_at(&lowered, &menu("camp"));
    let condition = ops_at(&edits, &[5, 0, 1], BlockEdit::Replace);
    assert_eq!(condition.len(), 1, "{condition:?}");
    assert_eq!((condition[0].name.as_str(), &condition[0].args), ("eq", &vec![Arg::Int(1), Arg::Int(0)]));
    assert_eq!(edits.len(), 1, "only the condition changes: {edits:?}");
}

#[test]
fn a_dialog_line_is_named_by_its_state_and_place() {
    let lowered = lower_ok(&[("m", "var talks = 0\noverride dialog.start[1] \"What now?\" {\n  native()\n  talks += 1\n}\n")]);
    let at = EditAt::Line { state: "start".into(), n: 1 };
    let edits = edits_at(&lowered, &at);
    assert!(edits.iter().any(|e| e.change == EditChange::Text { path: vec![3], text: "What now?".into() }), "{edits:?}");
    let after = ops_at(&edits, &[5], BlockEdit::Append);
    assert!(names(after).contains(&"val_add"), "{:?}", names(after));
}

#[test]
fn when_false_hides_a_dialog_line() {
    let lowered = lower_ok(&[("m", "override dialog.member_chat[0] when false\n")]);
    let edits = edits_at(&lowered, &EditAt::Line { state: "member_chat".into(), n: 0 });
    assert_eq!(names(ops_at(&edits, &[2], BlockEdit::Replace)), vec!["eq"]);
}

#[test]
fn a_record_override_keeps_its_layout_for_the_record_layer() {
    let lowered = lower_ok(&[("m", "override troop.player { level 5 }\n")]);
    let edits = edits_at(&lowered, &EditAt::Entry { table: "troops".into(), name: "player".into() });
    assert_eq!(edits.len(), 1);
    let EditChange::Record { kind, body } = &edits[0].change else { panic!("{edits:?}") };
    assert_eq!((kind.as_str(), body.trim()), ("troop", "level 5"));
}

#[test]
fn names_the_kit_does_not_have_are_errors_with_a_suggestion() {
    let message = lower_err(&[("m", "override menu.cmap when false\n")]);
    assert!(message.contains("no menu 'cmap'") && message.contains("menu.camp"), "{message}");
    let message = lower_err(&[("m", "override menu.camp.camp_wait \"x\"\n")]);
    assert!(message.contains("no option 'camp_wait'") && message.contains("menu.camp.camp_wait_here"), "{message}");
    let message = lower_err(&[("m", "override dialog.strat[0] when false\n")]);
    assert!(message.contains("no dialog line in state 'strat'") && message.contains("dialog.start[0]"), "{message}");
    let message = lower_err(&[("m", "override dialog.start[2] when false\n")]);
    assert!(message.contains("has 2 Native line(s)"), "{message}");
    let message = lower_err(&[("m", "override dialog.start when false\n")]);
    assert!(message.contains("say which"), "{message}");
    let message = lower_err(&[("m", "override troop.nobody { level 5 }\n")]);
    assert!(message.contains("no troop 'nobody'"), "{message}");
    let message = lower_err(&[("m", "var x = 0\noverride menu.camp when x > 0 {\n  x = 1\n}\n")]);
    assert!(message.contains("a menu has no condition"), "{message}");
    let message = lower_err(&[("m", "override script.give_center_to_lord \"x\"\n")]);
    assert!(message.contains("a script override takes a body"), "{message}");
}

#[test]
fn an_entry_has_one_owner_but_wraps_add() {
    let message = lower_err(&[("a", "override menu.camp.camp_action when false\n"), ("b", "override menu.camp.camp_action \"x\"\n")]);
    assert!(message.contains("already overridden"), "{message}");
    let lowered = lower_ok(&[
        ("a", "override menu.camp.camp_action when false\n"),
        ("b", "var k = 0\noverride menu.camp.camp_action {\n  native()\n  k = 1\n}\n"),
    ]);
    assert_eq!(edits_at(&lowered, &menu("camp")).len(), 2);
}
