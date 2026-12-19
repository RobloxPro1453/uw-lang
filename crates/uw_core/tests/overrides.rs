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
    // a plain number parameter comes as a whole number: it is scaled to a UW number (× 1000) once
    assert_eq!((ops[1].name.as_str(), &ops[1].args), ("val_mul", &vec![Arg::Local(":center".into()), Arg::Int(1000)]));
    assert_eq!(ops[2].args, vec![Arg::Local(":lord".into()), Arg::Int(2)]);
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
    let err = lower_err(&[("m", "override script.game_get_money_text(amount) -> number {\n  return 1\n}\n")]);
    assert!(err.contains("result_string") && err.contains("-> text"), "{err}");
    let err = lower_err(&[("m", "override script.game_get_troop_wage(troop, party) -> text {\n  return \"x\"\n}\n")]);
    assert!(err.contains("trigger_result") && err.contains("-> number"), "{err}");
    let err = lower_err(&[("m", "override script.game_start() -> number {\n  return 1\n}\n")]);
    assert!(err.contains("nothing the kit shows"), "{err}");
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
fn a_menu_texts_holes_are_filled_after_its_enter_block() {
    let lowered = lower_ok(&[("m", "var seen = 0\noverride menu.camp \"Seen {seen} times.\" {\n  seen += 1\n}\n")]);
    let edits = edits_at(&lowered, &menu("camp"));
    assert!(names(ops_at(&edits, &[4], BlockEdit::Replace)).contains(&"val_add"));
    // the hole reads `seen` after the new body raised it
    assert!(!ops_at(&edits, &[4], BlockEdit::Append).is_empty(), "{edits:?}");
    assert!(!edits.iter().any(|e| matches!(e.change, EditChange::Ops { how: BlockEdit::Prepend, .. })), "{edits:?}");
}

#[test]
fn only_a_script_takes_an_answer_kind() {
    for src in ["override menu.camp -> number {\n  return 1\n}\n", "override dialog.start[0] -> text {\n  return \"x\"\n}\n"] {
        let errors = uw_core::parse("m", "features/m.uw", src).expect_err(src);
        assert!(errors.iter().any(|e| e.message.contains("gives back nothing")), "{errors:?}");
    }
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

#[test]
fn an_entry_has_one_name_so_one_owner_cannot_be_dodged() {
    // the kit's prefixed ids are not other names for the same entry: one written name per entry, so the
    // one-owner check (keyed by the entry itself) cannot be passed by spelling it another way
    for (src, want) in [
        ("override script.script_give_center_to_lord when false\n", "no script"),
        ("override menu.menu_camp when false\n", "no menu"),
        ("override menu.camp.mno_camp_action when false\n", "no option"),
    ] {
        let err = lower_err(&[("m", src)]);
        assert!(err.contains(want), "{src}: {err}");
    }
    // a menu's `when` and its option are different entries: both may be owned
    lower_ok(&[(
        "m",
        "var n = 0\noverride menu.camp when n == 1 {\n  n += 1\n}\noverride menu.camp.camp_action when false\n",
    )]);
    let err = lower_err(&[(
        "m",
        "var n = 0\noverride menu.camp when n == 1 {\n  n += 1\n}\noverride menu.camp when false\n",
    )]);
    assert!(err.contains("already overridden"), "{err}");
}

// ROADMAP E10: the hook's other answer channels (kit-meta/hooks.toml, from the kit's `OUTPUT:` comments).

fn op_line(op: &Op) -> (String, Vec<Arg>) {
    (op.name.clone(), op.args.clone())
}

/// The string register a `-> text` answer function leaves its answer in (`s<n>`), from the ops.
fn text_reg(ops: &[Op], sink: &str) -> Arg {
    let op = ops.iter().find(|op| op.name == sink).unwrap_or_else(|| panic!("no {sink}: {:?}", names(ops)));
    let reg = op.args.last().cloned().unwrap();
    assert!(matches!(&reg, Arg::Name(n) if n.starts_with('s')), "{reg:?}");
    reg
}

#[test]
fn a_text_answer_goes_to_the_result_string() {
    let lowered = lower_ok(&[("m", "override script.game_get_money_text(amount) -> text {\n  return \"{amount} coins\"\n}\n")]);
    let ops = replaced(&lowered, "game_get_money_text");
    assert!(names(ops).contains(&"call_script"), "{:?}", names(ops));
    let reg = text_reg(ops, "set_result_string");
    assert_eq!(op_line(ops.last().unwrap()), ("set_result_string".into(), vec![reg]));
    assert!(!names(ops).contains(&"set_trigger_result"), "{:?}", names(ops));
}

#[test]
fn a_text_answer_goes_to_s0_and_a_note_says_it_has_one() {
    let lowered = lower_ok(&[("m", "override script.game_get_scene_name(scene) -> text {\n  return \"A field\"\n}\n")]);
    let ops = replaced(&lowered, "game_get_scene_name");
    let reg = text_reg(ops, "str_store_string_reg");
    assert_eq!(op_line(ops.last().unwrap()), ("str_store_string_reg".into(), vec![Arg::Name("s0".into()), reg]));
    // the note hooks answer trigger_result 1 where Native gives a note (module_scripts.py:4613)
    let lowered = lower_ok(&[("m", "override script.game_get_troop_note(troop, note) -> text {\n  return \"A note\"\n}\n")]);
    let ops = replaced(&lowered, "game_get_troop_note");
    let n = names(ops);
    assert_eq!(&n[n.len() - 2..], ["str_store_string_reg", "set_trigger_result"], "{n:?}");
    assert_eq!(ops.last().unwrap().args, vec![Arg::Int(1)]);
    // item extra text: trigger_result is its colour, 0 for the default
    let lowered = lower_ok(&[("m", "override script.game_get_item_extra_text(item, n, extra) -> text {\n  return \"Fine\"\n}\n")]);
    let ops = replaced(&lowered, "game_get_item_extra_text");
    let n = names(ops);
    assert_eq!(&n[n.len() - 2..], ["set_result_string", "set_trigger_result"], "{n:?}");
    assert_eq!(ops.last().unwrap().args, vec![Arg::Int(0)]);
}

#[test]
fn a_text_hook_can_be_turned_off() {
    lower_ok(&[("m", "override script.game_get_scene_name(scene) -> text when false\n")]);
}

#[test]
fn a_text_answer_must_return_on_every_path() {
    let err = lower_err(&[("m", "override script.game_get_scene_name(scene) -> text {\n  let x = 1\n}\n")]);
    assert!(err.contains("return a text on every path"), "{err}");
    let err = lower_err(&[("m", "fn f() -> text {\n  let x = 1\n}\n")]);
    assert!(err.contains("return a text on every path"), "{err}");
    let partial = "override script.game_get_money_text(amount) -> text {\n  if amount > 0 {\n    return \"{amount} coins\"\n  }\n}\n";
    let err = lower_err(&[("m", partial)]);
    assert!(err.contains("return a text on every path"), "{err}");
    let err = lower_err(&[("m", "fn f() -> text {\n  return\n}\n")]);
    assert!(err.contains("write `return"), "{err}");
    lower_ok(&[("m", "fn f(c) -> text {\n  if c {\n    return \"a\"\n  } else {\n    return \"b\"\n  }\n}\n")]);
    lower_ok(&[("m", "fn f(c) -> text {\n  if c {\n    return \"a\"\n  } else {\n    return \"b\"\n  }\n  let unreachable = 1\n}\n")]);
}

#[test]
fn a_multi_register_hook_rejects_single_number_answer() {
    // module_scripts.py:11523: Output: reg0:first type, reg1:type count (two registers, not one number)
    let err = lower_err(&[("m", "override script.game_get_multiplayer_game_type_enum() -> number {\n  return 3\n}\n")]);
    assert!(err.contains("reg0 + reg1"), "{err}");
}

// ROADMAP E11k: `override script.x when c { … }`, the new body when `c` holds, Native's own otherwise.

fn script_part<'a>(parts: &'a [(String, Vec<Op>)], script: &str) -> &'a [Op] {
    parts.iter().find(|(n, _)| n == script).map(|(_, ops)| ops.as_slice()).unwrap_or_else(|| panic!("no part for {script}: {parts:?}"))
}

fn script_at(name: &str) -> EditAt {
    EditAt::Entry { table: "scripts".into(), name: name.into() }
}

fn conditional_at<'a>(edits: &[&'a NativeEdit], want: &[usize]) -> (&'a [Op], &'a [Op]) {
    edits
        .iter()
        .find_map(|e| match &e.change {
            EditChange::Conditional { path, cond, body, .. } if path == want => Some((cond.as_slice(), body.as_slice())),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no Conditional at {want:?}: {edits:?}"))
}

#[test]
fn when_runs_the_new_body_if_its_condition_holds_else_natives() {
    let lowered = lower_ok(&[("m", "var n = 0\noverride script.give_center_to_lord(center) when center == 5 {\n  n += 1\n}\n")]);
    assert!(lowered.overrides.is_empty(), "Native's body is kept: {:?}", lowered.overrides);
    let edits = edits_at(&lowered, &script_at("give_center_to_lord"));
    let (cond, body) = conditional_at(&edits, &[1]);
    assert_eq!(names(cond), ["store_script_param", "val_mul", "eq"]);
    let eq = cond.iter().find(|op| op.name == "eq").unwrap();
    assert_eq!(eq.args, vec![Arg::Local(":center".into()), Arg::Int(5000)], "the number compared as a UW number");
    assert!(names(body).contains(&"val_add"), "{:?}", names(body));
    // the hook answer takes it too: Native's own answer when the condition fails
    let lowered = lower_ok(&[("m", "override script.game_get_troop_wage(troop, party) -> number when troop == troop.player {\n  return 0\n}\n")]);
    let edits = edits_at(&lowered, &script_at("game_get_troop_wage"));
    let (cond, body) = conditional_at(&edits, &[1]);
    assert_eq!(names(cond), ["store_script_param", "store_script_param", "eq"]);
    assert!(names(body).contains(&"set_trigger_result"), "{:?}", names(body));
}

#[test]
fn a_wrap_runs_around_both_branches_of_when() {
    for order in [["w", "c"], ["c", "w"]] {
        let file = |f: &str| match f {
            "w" => ("w", "var a = 0\noverride script.give_center_to_lord {\n  a += 1\n  native()\n  a += 2\n}\n"),
            _ => ("c", "var b = 0\noverride script.give_center_to_lord(center) when center == 5 {\n  b += 1\n}\n"),
        };
        let lowered = lower_ok(&[file(order[0]), file(order[1])]);
        // conditional split is its own Conditional edit; wrap parts sit in script_prepends / script_appends
        let edits = edits_at(&lowered, &script_at("give_center_to_lord"));
        let (cond, body) = conditional_at(&edits, &[1]);
        assert!(names(cond).contains(&"eq") && names(body).contains(&"val_add"), "{order:?}");
        let before = names(script_part(&lowered.script_prepends, "give_center_to_lord"));
        let after = names(script_part(&lowered.script_appends, "give_center_to_lord"));
        assert_eq!((before.first(), before.last()), (Some(&"try_begin"), Some(&"try_end")), "{order:?} {before:?}");
        assert_eq!((after.first(), after.last()), (Some(&"try_begin"), Some(&"try_end")), "{order:?} {after:?}");
    }
}

#[test]
fn when_on_a_script_says_where_it_cannot_go() {
    let err = lower_err(&[("m", "override script.give_center_to_lord when true\n")]);
    assert!(err.contains("needs the body"), "{err}");
    let err = lower_err(&[("m", "override script.give_center_to_lord when true {\n  native()\n}\n")]);
    assert!(err.contains("no `native()`"), "{err}");
    let err = lower_err(&[("m", "var n = 0\noverride script.game_character_screen_requested when n == 1 {\n  n += 1\n}\n")]);
    assert!(err.contains("no Native body"), "{err}");
    let err = lower_err(&[("m", "var n = 0\noverride script.cf_multiplayer_evaluate_poll when n == 1 {\n  n += 1\n}\n")]);
    assert!(err.contains("condition script"), "{err}");
    let err = lower_err(&[(
        "m",
        "var n = 0\noverride script.give_center_to_lord when n == 1 {\n  n += 1\n}\noverride script.give_center_to_lord {\n  n += 2\n}\n",
    )]);
    assert!(err.contains("already overridden"), "{err}");
}

#[test]
fn a_when_override_condition_only_reads() {
    let script = "var hits = 0\nfn counted() -> bool {\n  hits += 1\n  return true\n}\n";
    let on_script = format!("{script}override script.give_center_to_lord when counted() {{\n  hits = 0\n}}\n");
    let err = lower_err(&[("m", on_script.as_str())]);
    assert!(err.contains("must only read"), "{err}");
    assert!(err.contains("script.give_center_to_lord"), "{err}");

    let on_menu = format!("{script}override menu.camp when counted() {{\n  hits = 0\n}}\n");
    let err = lower_err(&[("m", on_menu.as_str())]);
    assert!(err.contains("must only read"), "{err}");
}

#[test]
fn when_chooses_a_menus_enter_block() {
    let lowered = lower_ok(&[("m", "var n = 0\noverride menu.camp when n == 1 {\n  n += 1\n}\n")]);
    let edits = edits_at(&lowered, &menu("camp"));
    let (cond, body) = conditional_at(&edits, &[4]);
    assert_eq!(names(cond), ["eq"]);
    assert!(names(body).contains(&"val_add"), "{:?}", names(body));
    assert!(!edits.iter().any(|e| matches!(e.change, EditChange::Ops { how: BlockEdit::Replace, .. })), "{edits:?}");
    // a wrap of the same menu (in a file before it) is separate from the Conditional edit; the build applies Conditional first
    let lowered = lower_ok(&[
        ("w", "var a = 0\noverride menu.camp {\n  a += 1\n  native()\n}\n"),
        ("c", "var n = 0\noverride menu.camp when n == 1 {\n  n += 1\n}\n"),
    ]);
    let edits = edits_at(&lowered, &menu("camp"));
    assert_eq!(names(conditional_at(&edits, &[4]).0), ["eq"]);
    assert_eq!(names(ops_at(&edits, &[4], BlockEdit::Prepend)).first(), Some(&"try_begin"));
    let err = lower_err(&[("m", "var n = 0\noverride menu.camp when n == 1\n")]);
    assert!(err.contains("needs the body"), "{err}");
    let err = lower_err(&[("m", "var n = 0\noverride menu.camp \"Hi\" when n == 1 {\n  n += 1\n}\n")]);
    assert!(err.contains("enter block only"), "{err}");
}

#[test]
fn std_functions_called_from_native_edits_are_kept() {
    for src in [
        "import std.math\nvar n = 0\noverride menu.camp {\n  n = math.clamp(1, 0, 10)\n}\n",
        "import std.math\nvar n = 0\noverride menu.camp.camp_action {\n  n = math.clamp(1, 0, 10)\n}\n",
        "import std.math\nvar n = 0\noverride dialog.start[0] {\n  n = math.clamp(1, 0, 10)\n}\n",
        "import std.math\nvar n = 0\noverride menu.camp when math.clamp(1, 0, 10) > 0 {\n  n = 1\n}\n",
        "import std.math\nvar n = 0\noverride script.give_center_to_lord when math.clamp(1, 0, 10) > 0 {\n  n = 1\n}\n",
    ] {
        let lowered = lower_ok(&[("m", src)]);
        assert!(
            lowered.scripts.iter().any(|(name, _)| name == "uw_math_clamp"),
            "std function dropped for:\n{src}\nkept: {:?}",
            lowered.scripts.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>()
        );
    }
}

#[test]
fn override_when_conditions_must_only_read() {
    let impure = "var n = 0\nfn bump() -> bool {\n  n += 1\n  return true\n}\n";
    for target in [
        "override script.give_center_to_lord when bump() {\n  n = 2\n}\n",
        "override menu.camp when bump() {\n  n = 2\n}\n",
        "override menu.camp.camp_action when bump() {\n  n = 2\n}\n",
        "override dialog.start[0] when bump() {\n  n = 2\n}\n",
    ] {
        let err = lower_err(&[("m", &format!("{impure}{target}"))]);
        assert!(err.contains("must only read"), "{target}: {err}");
    }
    // pure `-> bool` function is allowed in all four override forms
    let pure = "var n = 0\nfn ready() -> bool {\n  return n > 0\n}\n";
    for target in [
        "override script.give_center_to_lord when ready() {\n  n = 2\n}\n",
        "override menu.camp when ready() {\n  n = 2\n}\n",
        "override menu.camp.camp_action when ready() {\n  n = 2\n}\n",
        "override dialog.start[0] when ready() {\n  n = 2\n}\n",
    ] {
        lower_ok(&[("m", &format!("{pure}{target}"))]);
    }
}

#[test]
fn script_when_rejects_kit_script_calls_directly_and_transitively() {
    let direct = "\
var n = 0
override script.give_center_to_lord when script.game_get_troop_wage(troop.player, party.main_party) > 0 {
  n = 1
}
";
    let err = lower_err(&[("m", direct)]);
    assert!(err.contains("kit script") && err.contains("reg0"), "{err}");

    let transitive = "\
var n = 0
fn check_via_kit() -> bool {
  return script.game_get_troop_wage(troop.player, party.main_party) > 0
}
override script.give_center_to_lord when check_via_kit() {
  n = 1
}
";
    let err = lower_err(&[("m", transitive)]);
    assert!(err.contains("kit script") && err.contains("reg0"), "{err}");
}

#[test]
fn text_answer_must_return_on_every_path() {
    for bad in [
        "override script.game_get_money_text(amount) -> text {\n}\n",
        "override script.game_get_money_text(amount) -> text {\n  if amount > 10 {\n    return \"big\"\n  }\n}\n",
        "override script.game_get_money_text(amount) -> text {\n  if amount > 10 {\n    return \"big\"\n  } else {\n    let x = 1\n  }\n}\n",
        "override script.game_get_money_text(amount) -> text {\n  if amount > 10 {\n    return\n  }\n  return \"ok\"\n}\n",
        "override script.game_get_money_text(amount) -> text {\n  for i in 0..2 {\n    return \"loop\"\n  }\n}\n",
        "override script.game_get_money_text(amount) -> text when amount >= 100 {\n  if amount > 500 {\n    return \"huge\"\n  }\n}\n",
        "fn label(n) -> text {\n  if n > 0 {\n    return \"yes\"\n  }\n}\n",
    ] {
        let err = lower_err(&[("m", bad)]);
        assert!(err.contains("-> text") && err.contains("every path"), "{bad}: {err}");
    }
    for good in [
        "override script.game_get_money_text(amount) -> text {\n  if amount > 10 {\n    return \"big\"\n  } else {\n    return \"small\"\n  }\n}\n",
        "override script.game_get_money_text(amount) -> text {\n  if amount > 100 {\n    return \"huge\"\n  } else if amount > 10 {\n    return \"big\"\n  } else {\n    return \"small\"\n  }\n}\n",
        "override script.game_get_money_text(amount) -> text {\n  if amount > 10 {\n    return \"big\"\n  }\n  return \"small\"\n}\n",
        "override script.game_get_money_text(amount) -> text when amount >= 100 {\n  if amount > 500 {\n    return \"huge\"\n  } else {\n    return \"rich\"\n  }\n}\n",
    ] {
        lower_ok(&[("m", good)]);
    }
}

#[test]
fn option_and_dialog_support_conditional_native_or_new() {
    let src = "\
var mode = 0
override menu.camp.camp_action {
    if mode == 1 {
        mode = 2
    } else {
        native()
    }
}
override dialog.start[0] {
    if mode == 0 {
        native()
    } else {
        mode = 3
    }
}
";
    let lowered = lower_ok(&[("m", src)]);
    let conds: Vec<_> = lowered
        .native_edits
        .iter()
        .filter(|e| matches!(e.change, uw_core::EditChange::Conditional { .. }))
        .collect();
    assert_eq!(conds.len(), 2, "both option and dialog emit EditChange::Conditional: {:?}", lowered.native_edits);
    assert!(
        matches!(
            &conds[0].at,
            uw_core::EditAt::Entry { table, name } if table == "menus" && name == "camp"
        ),
        "{:?}",
        conds[0]
    );
    assert!(
        matches!(
            &conds[1].at,
            uw_core::EditAt::Line { state, n } if state == "start" && *n == 0
        ),
        "{:?}",
        conds[1]
    );
    // Impure condition in `if ... else { native() }` is rejected by when_cond.
    let err = lower_err(&[(
        "m",
        "var x = 0\nfn bump() -> bool {\n  x += 1\n  return true\n}\n\
         override menu.camp.camp_action {\n  if bump() {\n    x = 2\n  } else {\n    native()\n  }\n}\n",
    )]);
    assert!(err.contains("only read") || err.contains("changes"), "{err}");
}

#[test]
fn duplicate_entry_override_uses_hash_occurrence_and_rejects_ambiguous_bare_name() {
    let mut atlas = common::atlas();
    let troops = atlas.tables.get_mut("troops").expect("troops table");
    let sample = troops.entries[0].clone();
    let mut dup1 = sample.clone();
    dup1.name = Some("dup_spear".into());
    dup1.id = Some("trp_dup_spear".into());
    dup1.dup = Some(1);
    let mut dup2 = sample;
    dup2.name = Some("dup_spear".into());
    dup2.id = Some("trp_dup_spear".into());
    dup2.dup = Some(2);
    troops.entries.push(dup1);
    troops.entries.push(dup2);

    let data = uw_core::lower::CoreData::builtin().unwrap();
    let bad = uw_core::parse("m", "features/m.uw", "override troop.dup_spear {\n  level 22\n}\n").unwrap();
    let err = uw_core::lower::lower(&[bad], &atlas, &data).expect_err("ambiguous bare duplicate must fail");
    assert!(
        err[0].message.contains("dup_spear#1") && err[0].message.contains("dup_spear#2"),
        "{err:?}"
    );

    let good = uw_core::parse("m", "features/m.uw", "override troop.dup_spear#2 {\n  level 22\n}\n").unwrap();
    let lowered = uw_core::lower::lower(&[good], &atlas, &data).expect("explicit #2 must succeed");
    assert!(
        lowered.native_edits.iter().any(|e| matches!(
            &e.at,
            uw_core::EditAt::Entry { table, name } if table == "troops" && name == "dup_spear#2"
        )),
        "{:?}",
        lowered.native_edits
    );
}

#[test]
fn triggers_simple_triggers_and_mission_template_triggers_can_be_overridden() {
    let mut atlas = common::atlas();
    atlas.tables.insert(
        "triggers".into(),
        uw_atlas::Table {
            module: "module_triggers".into(),
            var: "triggers".into(),
            id_file: None,
            id_prefix: None,
            ref_tag: None,
            entries: vec![uw_atlas::Entry {
                index: 0,
                name: None,
                id: None,
                dup: None,
                names: Default::default(),
                line: Some(1),
                value: serde_json::json!([1.0, 0.0, 0.0, [], []]),
            }],
        },
    );
    atlas.tables.insert(
        "simple_triggers".into(),
        uw_atlas::Table {
            module: "module_simple_triggers".into(),
            var: "simple_triggers".into(),
            id_file: None,
            id_prefix: None,
            ref_tag: None,
            entries: vec![
                uw_atlas::Entry {
                    index: 0,
                    name: None,
                    id: None,
                    dup: None,
                    names: Default::default(),
                    line: Some(1),
                    value: serde_json::json!([24.0, []]),
                },
                uw_atlas::Entry {
                    index: 1,
                    name: None,
                    id: None,
                    dup: None,
                    names: Default::default(),
                    line: Some(2),
                    value: serde_json::json!([1.0, []]),
                },
            ],
        },
    );
    atlas.tables.insert(
        "mission_templates".into(),
        uw_atlas::Table {
            module: "module_mission_templates".into(),
            var: "mission_templates".into(),
            id_file: Some("ID_mission_templates".into()),
            id_prefix: Some("mt_".into()),
            ref_tag: Some("mt".into()),
            entries: vec![uw_atlas::Entry {
                index: 0,
                name: Some("town_default".into()),
                id: Some("mt_town_default".into()),
                dup: None,
                names: Default::default(),
                line: Some(1),
                value: serde_json::json!(["town_default", 0, -1, "Default", [], [[0.0, 0.0, 0.0, [], []], [1.0, 0.0, 0.0, [], []]]]),
            }],
        },
    );

    let src = "\
var flag = 0
override simple_trigger[0] when flag == 1 {
    flag = 2
}
override simple_trigger[1] when false
override trigger[0] when false
override mission_template.town_default[0] {
    if flag == 1 {
        flag = 3
    } else {
        native()
    }
}
override mission_template.town_default[1] when false
";
    let data = uw_core::lower::CoreData::builtin().unwrap();
    let parsed = uw_core::parse("m", "features/m.uw", src).expect("parses");
    let lowered = uw_core::lower::lower(&[parsed], &atlas, &data).expect("lowers");
    assert_eq!(lowered.native_edits.len(), 5, "{:?}", lowered.native_edits);
    assert!(
        lowered.native_edits.iter().any(|e| matches!(
            (&e.at, &e.change),
            (uw_core::EditAt::Indexed { table, index: 0 }, uw_core::EditChange::Conditional { path, .. })
                if table == "simple_triggers" && path == &[1]
        )),
        "{:?}",
        lowered.native_edits
    );
    assert!(
        lowered.native_edits.iter().any(|e| matches!(
            (&e.at, &e.change),
            (uw_core::EditAt::Entry { table, name }, uw_core::EditChange::Conditional { path, .. })
                if table == "mission_templates" && name == "town_default" && path == &[5, 0, 4]
        )),
        "{:?}",
        lowered.native_edits
    );
}

#[test]
fn multi_channel_hooks_support_tuple_returns_for_color_notes_and_registers() {
    // game_get_item_extra_text -> (text, color): result_string + raw RGB set_trigger_result (NOT divided by 1000!)
    let lowered = lower_ok(&[(
        "m",
        "override script.game_get_item_extra_text(item, idx, modifier) -> (text, color) {\n\
           if idx == 0 {\n\
             return (\"+5 morale\", #4444FF)\n\
           } else {\n\
             return (\"\", 0)\n\
           }\n\
         }\n",
    )]);
    let ops = replaced(&lowered, "game_get_item_extra_text");
    let n = names(ops);
    assert_eq!(&n[n.len() - 2..], ["set_result_string", "set_trigger_result"], "{n:?}");
    let fn_ops = &lowered.scripts.iter().find(|(s, _)| s == "uw_m_override__game_get_item_extra_text").unwrap().1;
    assert!(
        fn_ops.iter().any(|op| op.args.contains(&Arg::Int(0x4444FF))),
        "raw RGB 0x4444FF must not be scaled or divided: {fn_ops:?}"
    );
    assert!(
        !ops.iter().any(|op| op.name == "store_div" || op.name == "val_div"),
        "color channel must not be divided by 1000: {ops:?}"
    );

    // game_get_troop_note -> (text, bool): s0 + whole 0/1 trigger_result
    let lowered = lower_ok(&[(
        "m",
        "override script.game_get_troop_note(t, idx) -> (text, bool) {\n\
           if idx == 0 {\n\
             return (\"Trusted ally\", t.is_hero)\n\
           } else {\n\
             return (\"\", false)\n\
           }\n\
         }\n",
    )]);
    let ops = replaced(&lowered, "game_get_troop_note");
    let n = names(ops);
    assert_eq!(&n[n.len() - 3..], ["str_store_string_reg", "store_div", "set_trigger_result"], "{n:?}");

    // game_get_multiplayer_server_option_for_mission_template -> (number, number):
    // available through trigger_result, the option value whole in reg0 (Native body
    // module_scripts.py:11047 sets both in every branch).
    let lowered = lower_ok(&[(
        "m",
        "override script.game_get_multiplayer_server_option_for_mission_template(m, o) -> (number, number) {\n  return (1, 7)\n}\n",
    )]);
    let ops = replaced(&lowered, "game_get_multiplayer_server_option_for_mission_template");
    let n = names(ops);
    assert_eq!(&n[n.len() - 3..], ["store_div", "store_div", "set_trigger_result"], "{n:?}");
    assert!(ops.iter().any(|op| op.name == "store_div" && op.args.first() == Some(&Arg::Reg(0))), "{ops:?}");

    // game_get_multiplayer_game_type_enum -> (number, number): whole reg0 + reg1 (with or without parens)
    for src in [
        "override script.game_get_multiplayer_game_type_enum() -> (number, number) {\n  return (0, 7)\n}\n",
        "override script.game_get_multiplayer_game_type_enum -> (number, number) {\n  return (0, 7)\n}\n",
    ] {
        let lowered = lower_ok(&[("m", src)]);
        let ops = replaced(&lowered, "game_get_multiplayer_game_type_enum");
        assert!(ops.iter().any(|op| op.name == "store_div" && op.args.first() == Some(&Arg::Reg(0))), "{ops:?}");
        assert!(ops.iter().any(|op| op.name == "store_div" && op.args.first() == Some(&Arg::Reg(1))), "{ops:?}");
    }

    // Empty body without `when false` emits a warning (K2/W1).
    let lowered = lower_ok(&[("m", "override script.give_center_to_lord {\n}\n")]);
    assert!(
        lowered.warnings.iter().any(|w| w.message.contains("when false")),
        "empty script override should warn to use `when false`: {:?}",
        lowered.warnings
    );
}

#[test]
fn a_hook_name_matches_without_case_and_the_canonical_name_is_used() {
    // `script.Game_Get_Troop_Wage` is the same hook: its kit comment (`param1: troop_id, param2: party-id`)
    // types the parameters, and the build names the canonical `game_get_troop_wage`. `t` and `p` are no kinds,
    // so only the hook's comment says they are objects.
    let lowered = lower_ok(&[("m", "override script.Game_Get_Troop_Wage(t, p) -> number {\n  return 10\n}\n")]);
    let ops = replaced(&lowered, "game_get_troop_wage");
    let n = names(ops);
    assert_eq!(&n[..2], ["store_script_param", "store_script_param"], "{n:?}");
    // both parameters are objects (a troop, a party): neither is scaled like a plain number
    for param in [":t", ":p"] {
        assert!(
            !ops.iter().any(|op| op.name == "val_mul" && op.args.first() == Some(&Arg::Local(param.into()))),
            "{param} took the number path: {n:?}"
        );
    }
    assert!(n.contains(&"set_trigger_result"), "{n:?}");

    // the same holds for an engine-only hook and for `when false`: the script the build makes keeps the
    // canonical name (`script.Game_Character_Screen_Requested` is `game_character_screen_requested`)
    let lowered = lower_ok(&[("m", "override script.Game_Character_Screen_Requested when false\n")]);
    assert!(
        lowered.scripts.iter().any(|(s, ops)| s == "game_character_screen_requested" && ops.is_empty()),
        "{:?}",
        lowered.scripts
    );
    assert!(!lowered.scripts.iter().any(|(s, _)| s.contains("Character")), "{:?}", lowered.scripts);
}

#[test]
fn number_hook_override_must_return_on_every_path() {
    // Partial return in `override script.game_* -> number` would hand back stale reg0
    let err = lower_err(&[(
        "m",
        "override script.game_get_troop_wage(troop, party) -> number {\n  if troop == 0 {\n    return 5\n  }\n}\n",
    )]);
    assert!(err.contains("-> number") && err.contains("every path"), "{err}");

    // Bare return in `-> number` override is rejected
    let err = lower_err(&[(
        "m",
        "override script.game_get_troop_wage(troop, party) -> number {\n  if troop == 0 {\n    return\n  }\n  return 10\n}\n",
    )]);
    assert!(err.contains("-> number") && err.contains("return 0"), "{err}");

    // Full if/else return passes
    lower_ok(&[(
        "m",
        "override script.game_get_troop_wage(troop, party) -> number {\n  if troop == 0 {\n    return 5\n  } else {\n    return 10\n  }\n}\n",
    )]);
}
