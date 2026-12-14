//! D5 text with values: `"Gold: {gold}"` (CORE-v0 §2). Numbers go through the compiler's own
//! registers as whole units; text values are inlined or referenced by their string register.

use uw_core::{Arg, Lowered, Op};

mod common;
use common::{lower_err, lower_ok};

fn script<'a>(lowered: &'a Lowered, name: &str) -> &'a [Op] {
    let found: Vec<_> = lowered.scripts.iter().filter(|(script, _)| script.ends_with(name)).collect();
    assert_eq!(found.len(), 1, "script {name} once in {:?}", lowered.scripts.iter().map(|s| &s.0).collect::<Vec<_>>());
    &found[0].1
}

fn texts(ops: &[Op]) -> Vec<String> {
    ops.iter()
        .flat_map(|op| op.args.iter())
        .filter_map(|arg| if let Arg::Text(text) = arg { Some(text.clone()) } else { None })
        .collect()
}

#[test]
fn number_goes_through_a_hidden_register_as_whole_units() {
    let lowered = lower_ok(&[("a", "var gold = 0\nfn show() {\n  troop.player.name = \"Gold: {gold} coins\"\n}\n")]);
    let ops = script(&lowered, "show");
    assert!(texts(ops).contains(&"@Gold: {reg52} coins".to_owned()), "{ops:?}");
    let assign = ops.iter().position(|op| op.name == "assign" && op.args.first() == Some(&Arg::Reg(52)));
    let store = ops.iter().position(|op| op.name == "str_store_string");
    assert!(assign.is_some() && store.is_some() && assign < store, "register filled before the text is used: {ops:?}");
    // thousandths → whole units before the engine shows the number
    assert!(ops.iter().any(|op| op.name == "store_div" && op.args.last() == Some(&Arg::Int(1000))), "{ops:?}");
}

#[test]
fn constants_fold_and_several_numbers_take_their_own_registers() {
    let lowered = lower_ok(&[(
        "a",
        "var a = 1\nvar b = 2\nfn show() {\n  troop.player.name = \"{a} + {b} = {a + b}, seven {7}\"\n}\n",
    )]);
    let ops = script(&lowered, "show");
    assert!(texts(ops).contains(&"@{reg52} + {reg53} = {reg54}, seven {reg55}".to_owned()), "{ops:?}");
    assert!(ops.iter().any(|op| op.name == "assign" && op.args == vec![Arg::Reg(55), Arg::Int(7)]), "7 folds to whole units");
}

#[test]
fn nested_text_is_inlined() {
    let lowered = lower_ok(&[("a", "const WHO = \"Alex\"\nfn show() {\n  troop.player.name = \"Sir {WHO}\"\n}\n")]);
    assert!(texts(script(&lowered, "show")).contains(&"@Sir Alex".to_owned()));
}

#[test]
fn too_many_numbers_is_an_error_not_a_collision() {
    let err = lower_err(&[(
        "a",
        "var n = 1\nfn show() {\n  troop.player.name = \"{n}{n}{n}{n}{n}{n}{n}{n}{n}\"\n}\n",
    )]);
    assert!(err.contains("at most 8 numbers"), "{err}");
}

#[test]
fn registers_rotate_so_two_texts_never_share_one() {
    let lowered = lower_ok(&[(
        "a",
        "var a = 1\nvar b = 2\nfn show() {\n  troop.player.name = \"{a}\"\n  troop.player.name = \"{b}\"\n}\n",
    )]);
    let found = texts(script(&lowered, "show"));
    assert!(found.contains(&"@{reg52}".to_owned()) && found.contains(&"@{reg53}".to_owned()), "{found:?}");
}

fn op<'a>(ops: &'a [Op], name: &str) -> &'a Op {
    ops.iter().find(|op| op.name == name).unwrap_or_else(|| panic!("no {name} in {ops:?}"))
}

#[test]
fn a_things_name_reads_into_a_string_register() {
    let lowered = lower_ok(&[("a", "fn show() {\n  party.main_party.name = \"{troop.player.name}'s band\"\n}\n")]);
    let ops = script(&lowered, "show");
    let store = op(ops, "str_store_troop_name");
    let Arg::Name(reg) = &store.args[0] else { panic!("register: {store:?}") };
    assert!(reg.starts_with('s'), "{store:?}");
    assert_eq!(store.args[1], Arg::Name("trp_player".to_owned()));
    assert!(texts(ops).contains(&format!("@{{{reg}}}'s band")), "{ops:?}");
}

#[test]
fn kit_text_operations_are_values_by_their_kit_names() {
    let lowered = lower_ok(&[("a", "fn show() {\n  troop.player.name = \"{text.store_party_name(party.main_party)} / {text.store_date(24)}\"\n}\n")]);
    let ops = script(&lowered, "show");
    let party = op(ops, "str_store_party_name");
    let date = op(ops, "str_store_date");
    assert_eq!(party.args[1], Arg::Name("p_main_party".to_owned()));
    assert_eq!(date.args[1], Arg::Int(24), "hours go in as whole units");
    assert_ne!(party.args[0], date.args[0], "two texts, two registers");
}

#[test]
fn a_text_is_not_a_number() {
    let err = lower_err(&[("a", "var n = 0\nfn f() {\n  n = troop.player.name + 1\n}\n")]);
    assert!(!err.is_empty());
}

/// Every operation of a lowering, wherever it went.
fn all_ops(lowered: &Lowered) -> Vec<&Op> {
    lowered
        .scripts
        .iter()
        .chain(&lowered.script_appends)
        .flat_map(|(_, ops)| ops.iter())
        .chain(lowered.presentations.iter().flat_map(|p| p.on_load.iter().chain(&p.on_run)))
        .collect()
}

#[test]
fn an_empty_text_is_an_emptied_register_never_an_empty_quick_string() {
    // "@" is saved by the kit as a line with no text; the next step drops it and shifts every later quick string.
    let lowered = lower_ok(&[("a", "fn show() {\n  troop.player.name = \"\"\n  display.message(\"\")\n}\n")]);
    let ops = script(&lowered, "show");
    assert!(!texts(ops).iter().any(|t| t == "@"), "{ops:?}");
    assert!(ops.iter().filter(|op| op.name == "str_clear").count() >= 2, "{ops:?}");
}

#[test]
fn a_text_variable_lives_in_a_hidden_troops_name() {
    let lowered = lower_ok(&[(
        "notes",
        "var title: text = \"Notes\"\nvar log = \"\"\nfn add() {\n  log += \", more\"\n  display.message(\"{title}: {log}\")\n}\n",
    )]);
    let troops: Vec<&str> = lowered.appended.iter().map(|(_, id)| id.as_str()).collect();
    assert_eq!(troops, ["uwtext_notes_title", "uwtext_notes_log"]);
    let title = Arg::Name("trp_uwtext_notes_title".into());
    let log = Arg::Name("trp_uwtext_notes_log".into());
    let all = all_ops(&lowered);
    assert!(all.iter().any(|op| op.name == "troop_set_name" && op.args[0] == title), "start value: {all:?}");
    let ops = script(&lowered, "add");
    // `+=` reads the old text, joins and writes it back
    assert!(ops.iter().any(|op| op.name == "str_store_troop_name" && op.args[1] == log), "{ops:?}");
    assert!(ops.iter().any(|op| op.name == "troop_set_name" && op.args[0] == log), "{ops:?}");
    assert!(ops.iter().any(|op| op.name == "str_store_troop_name" && op.args[1] == title), "read for the message: {ops:?}");
}

#[test]
fn a_text_compares_only_with_empty() {
    let lowered = lower_ok(&[("a", "var log = \"\"\nfn f() {\n  if log == \"\" {\n    log = \"x\"\n  }\n  if log != \"\" {\n    log = \"y\"\n  }\n}\n")]);
    let ops = script(&lowered, "f");
    let tests: Vec<bool> = ops.iter().filter(|op| op.name == "str_is_empty").map(|op| op.neg).collect();
    assert_eq!(tests, [false, true], "{ops:?}");
    let err = lower_err(&[("a", "var a = \"x\"\nvar b = \"y\"\nfn f() {\n  if a == b {\n    a = \"z\"\n  }\n}\n")]);
    assert!(err.contains("cannot compare two texts"), "{err}");
    let err = lower_err(&[("a", "var a: text\nfn f() {\n  a = 5\n}\n")]);
    assert!(err.contains("holds text"), "{err}");
}

#[test]
fn text_records_keep_their_lock_order_and_a_removed_one_stays() {
    let mut lock = uw_core::slots::SlotLock::parse("[new_troops]\nuwtext_a_old = 0\nuwtext_a_title = 1\n").unwrap();
    let files = common::parse_files(&[("a", "var fresh: text\nvar title: text\n")]);
    let data = uw_core::lower::CoreData::builtin().unwrap();
    let lowered = uw_core::lower::lower_locked(&files, &common::atlas(), &data, &lock).unwrap();
    let troops: Vec<&str> = lowered.appended.iter().map(|(_, id)| id.as_str()).collect();
    assert_eq!(troops, ["uwtext_a_old", "uwtext_a_title", "uwtext_a_fresh"]);
    assert!(lowered.warnings.iter().any(|w| w.message.contains("'uwtext_a_old' (troops) is no longer")), "{:?}", lowered.warnings);
    lock = lowered.slot_lock;
    assert_eq!(lock.get("new_troops", "uwtext_a_fresh"), Some(2));
}

#[test]
fn new_records_and_text_troops_share_one_order_and_code_names_the_new_one() {
    let mut lock = uw_core::slots::SlotLock::parse("[new_troops]\nuwtext_a_note = 0\n").unwrap();
    let files = common::parse_files(&[(
        "a",
        "new troop guard like player {\n  name \"Guard\"\n}\nvar note: text\nvar later: text\nfn f() {\n  troop.guard.name = \"G\"\n}\n",
    )]);
    let data = uw_core::lower::CoreData::builtin().unwrap();
    let lowered = uw_core::lower::lower_locked(&files, &common::atlas(), &data, &lock).unwrap();
    let order: Vec<&str> = lowered.appended.iter().map(|(_, id)| id.as_str()).collect();
    assert_eq!(order, ["uwtext_a_note", "guard", "uwtext_a_later"], "the lock keeps the first, the rest by place in the source");
    assert_eq!(lowered.new_records[0].table, "troops");
    assert!(lowered.new_records[0].body.contains("name \"Guard\""), "{:?}", lowered.new_records[0].body);
    let (_, f) = lowered.scripts.iter().find(|(name, _)| name.ends_with("_f")).unwrap();
    assert!(f.iter().any(|op| op.args.contains(&uw_core::Arg::Name("trp_guard".into()))), "{f:?}");
    lock = lowered.slot_lock;
    assert_eq!(lock.get("new_troops", "guard"), Some(1));
}

#[test]
fn a_text_given_to_a_function_is_an_error_not_another_text() {
    // Found in the flagship mod: `add_button(0, "Pay")` arrived as the quick string's number and the button
    // showed an unrelated game text. A text cannot be a script parameter yet.
    let err = lower_err(&[("a", "fn label(t) {\n  troop.player.name = t\n}\nfn go() {\n  label(\"Pay\")\n}\n")]);
    assert!(err.contains("a text cannot be passed to 'label'"), "{err}");
    let err = lower_err(&[("a", "fn label(n, t) {\n  troop.player.name = t\n}\nfn go() {\n  label(1, \"Gold {7}\")\n}\n")]);
    assert!(err.contains("a text cannot be passed"), "{err}");
    // a number argument still works
    lower_ok(&[("a", "fn twice(n) {\n  return n * 2\n}\nfn go() {\n  let x = twice(3)\n}\n")]);
}

// B2.3: kept texts in numbers (`list[N] of text`, `var party.nick: text max N`).

#[test]
fn a_list_of_texts_is_a_run_of_hidden_troops_and_a_known_index_names_one() {
    let lowered = lower_ok(&[("a", "var log: list[3] of text\nfn f() {\n  log[2] = \"last\"\n}\n")]);
    let lock = lowered.slot_lock.to_text();
    for i in 0..3 {
        assert!(lock.contains(&format!("uwtext_a_log_{i} = {i}")), "{lock}");
    }
    let ops = script(&lowered, "f");
    let set = ops.iter().find(|op| op.name == "troop_set_name").expect("a name is set");
    assert_eq!(set.args[0], Arg::Name("trp_uwtext_a_log_2".into()), "{ops:?}");
    assert!(!ops.iter().any(|op| op.name == "is_between"), "a written index needs no guard: {ops:?}");
}

#[test]
fn an_index_known_only_in_game_is_guarded() {
    let lowered = lower_ok(&[("a", "var log: list[3] of text\nfn f(i: number) {\n  log[i] = \"x\"\n  let t = log[i]\n}\n")]);
    let ops = script(&lowered, "f");
    let guards = ops.iter().filter(|op| op.name == "is_between" && op.args[2] == Arg::Int(3)).count();
    assert_eq!(guards, 2, "read and write both check 0..3: {ops:?}");
    // a read outside the list is an empty text
    assert!(ops.iter().any(|op| op.name == "str_clear"), "{ops:?}");
    assert!(ops.iter().any(|op| op.name == "store_add" && op.args[2] == Arg::Name("trp_uwtext_a_log_0".into())), "{ops:?}");
}

#[test]
fn a_written_index_outside_the_list_is_an_error() {
    let err = lower_err(&[("a", "var log: list[3] of text\nfn f() {\n  log[3] = \"x\"\n}\n")]);
    assert!(err.contains("index 3 is outside the list (0 to 2)"), "{err}");
}

#[test]
fn a_text_field_on_a_kind_needs_max_and_never_lives_on_an_agent() {
    let err = lower_err(&[("a", "var party.nick: text\n")]);
    assert!(err.contains("text max 256"), "{err}");
    let err = lower_err(&[("a", "var agent.nick: text max 8\n")]);
    assert!(err.contains("agents end with their mission"), "{err}");
    let err = lower_err(&[("a", "var title: text max 8\n")]);
    assert!(err.contains("one text needs no `max`"), "{err}");
}

#[test]
fn a_text_field_reads_the_troop_of_the_objects_id() {
    let lowered = lower_ok(&[("a", "var party.nick: text max 4\nfn f(p: party) {\n  p.nick = \"Camp\"\n}\n")]);
    let ops = script(&lowered, "f");
    assert!(ops.iter().any(|op| op.name == "is_between" && op.args[2] == Arg::Int(4)), "{ops:?}");
    assert!(ops.iter().any(|op| op.name == "store_add" && op.args[2] == Arg::Name("trp_uwtextof_party_nick_0".into())), "{ops:?}");
}

#[test]
fn two_texts_never_share_a_hidden_troop() {
    let err = lower_err(&[("a", "var log: list[2] of text\nvar log_1: text\n")]);
    assert!(err.contains("already another text's"), "{err}");
}
