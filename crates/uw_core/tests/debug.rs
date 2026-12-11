//! `uw build --debug` (ROADMAP A1.1): each `when` of a menu option, a talk line and an `on` event prints its
//! `and`/`or` parts in game with `yes`/`NO`; without the flag the output is the same to the byte.

use uw_core::lower::{lower_with, CoreData, LowerOptions};
use uw_core::slots::SlotLock;
use uw_core::{Arg, Lowered, Op};

mod common;
use common::{atlas, parse_files};

fn lower(sources: &[(&str, &str)], debug: bool) -> Lowered {
    let data = CoreData::builtin().expect("the committed properties.toml is valid");
    lower_with(&parse_files(sources), &atlas(), &data, &SlotLock::new(), LowerOptions { debug, ..Default::default() })
        .unwrap_or_else(|errors| panic!("lowering failed: {errors:?}"))
}

/// The texts of every `display_message` in `ops`.
fn messages(ops: &[Op]) -> Vec<String> {
    ops.iter()
        .filter(|op| op.name == "display_message")
        .filter_map(|op| match op.args.first() {
            Some(Arg::Text(text)) => Some(text.clone()),
            _ => None,
        })
        .collect()
}

const MENU: &str = "var gold = 0\nvar nights = 0\nmenu site {\n  text = \"Camp\"\n  option rest \"Rest\" when gold >= 500 and nights < 10 {\n    nights += 1\n  }\n}\n";

#[test]
fn debug_option_split() {
    let plain = lower(&[("camp", MENU)], false);
    let debug = lower(&[("camp", MENU)], true);
    let condition = &debug.menus[0].options[0].condition;
    let shown = messages(condition);
    // two parts, each with a NO and a yes line, naming the file, the line and the option
    assert_eq!(shown.len(), 4, "{shown:?}");
    assert!(shown[0].starts_with("@[uw features/camp.uw:5] option rest: gold >= 500 -> NO ("), "{shown:?}");
    assert!(shown[0].contains("{reg"), "the left side's value is shown: {shown:?}");
    assert!(shown[1].contains("gold >= 500 -> yes ("), "{shown:?}");
    assert!(shown[2].contains("nights < 10 -> NO ("), "{shown:?}");
    // the real condition still follows the printing, untouched
    let real = &plain.menus[0].options[0].condition;
    assert!(condition.ends_with(real), "debug ops go in front of the real condition:\n{condition:?}\n{real:?}");
    assert!(messages(real).is_empty());
}

#[test]
fn debug_off_changes_nothing() {
    let plain = lower(&[("camp", MENU)], false);
    let default = common::lower_ok(&[("camp", MENU)]);
    assert_eq!(plain, default);
    assert!(plain.warnings.is_empty());
}

#[test]
fn debug_when_split_in_talk_and_events() {
    let src = "var met = 0\ntalk start -> lord_start \"Hello\" when met > 0 or met == 0 {\n  met += 1\n}\n\
               on mission.agent_hit(a: agent) when a.is_alive and met > 2 {\n  met += 1\n}\n";
    let lowered = lower(&[("f", src)], true);
    let talk = messages(&lowered.dialog_lines[0].condition);
    assert_eq!(talk.len(), 4, "{talk:?}");
    assert!(talk[0].starts_with("@[uw features/f.uw:2] talk start -> lord_start: met > 0 -> NO"), "{talk:?}");
    let event = lowered.mission_triggers.iter().find(|t| !messages(&t.conditions).is_empty()).expect("event prints");
    let printed = messages(&event.conditions);
    assert!(printed.iter().any(|m| m.contains("on mission.agent_hit: a.is_alive -> yes")), "{printed:?}");
    // an event can fire many times a second: printing waits 2 s of mission time on a hidden global
    assert!(
        event.conditions.iter().any(|op| op.args.iter().any(|a| matches!(a, Arg::Global(g) if g == "$uw_dbg_0"))),
        "{:?}",
        event.conditions
    );
}

#[test]
fn debug_impure_not_split() {
    let src = "var n = 0\nfn bump() {\n  n += 1\n  return n\n}\nfn twice(x) {\n  return x * 2\n}\n\
               menu m {\n  text = \"M\"\n  option a \"A\" when bump() > 3 {\n  }\n  option b \"B\" when twice(n) > 3 {\n  }\n}\n";
    let lowered = lower(&[("g", src)], true);
    let options = &lowered.menus[0].options;
    assert!(messages(&options[0].condition).is_empty(), "a `when` that changes things runs once: {:?}", options[0].condition);
    assert!(
        lowered.warnings.iter().any(|w| w.message.contains("--debug") && w.message.contains("uw_g_bump") && w.line == 11),
        "{:?}",
        lowered.warnings
    );
    // a function that only computes is split like any other part
    assert_eq!(messages(&options[1].condition).len(), 2, "{:?}", options[1].condition);
}

#[test]
fn debug_leaves_kit_scripts_and_constants_that_call_whole() {
    // a kit script may change the game; a constant is written out at each use, so its call would run again too
    let src = "var n = 0\nfn bump() {\n  n += 1\n  return n\n}\nconst NEXT = bump() + 1\n\
               menu m {\n  text = \"M\"\n  option a \"A\" when script.game_start() > 0 {\n  }\n  option b \"B\" when NEXT > 3 {\n  }\n}\n";
    let lowered = lower(&[("h", src)], true);
    for option in &lowered.menus[0].options {
        assert!(messages(&option.condition).is_empty(), "{} must stay whole: {:?}", option.id, option.condition);
    }
    let notes: Vec<&str> = lowered.warnings.iter().map(|w| w.message.as_str()).filter(|m| m.contains("--debug")).collect();
    assert!(notes.iter().any(|m| m.contains("`game_start`")), "{notes:?}");
    assert!(notes.iter().any(|m| m.contains("`uw_h_bump`")), "{notes:?}");
}

/// B1.3: a class field read or written through `none` says so in game with `--debug`; without it nothing is added.
#[test]
fn debug_class_field_on_none() {
    let src = "class Camp max 4 {\n  nights = 0\n}\nvar n = 0\nfn f(c: Camp) {\n  n = c.nights\n  c.nights = 2\n}\n";
    let plain = lower(&[("camp", src)], false);
    let debug = lower(&[("camp", src)], true);
    let script = |l: &Lowered| l.scripts.iter().find(|(name, _)| name == "uw_camp_f").map(|(_, ops)| ops.clone()).expect("f is built");
    assert!(messages(&script(&plain)).is_empty());
    let shown: Vec<String> = messages(&script(&debug)).into_iter().filter(|m| m.contains("on none")).collect();
    assert_eq!(shown.len(), 2, "{shown:?}");
    assert!(shown[0].contains("Camp.nights on none: read as 0") && shown[0].contains(":6]"), "{shown:?}");
    assert!(shown[1].contains("Camp.nights on none: not written"), "{shown:?}");
}

const CLASS: &str = "class Camp max 2 {\n  nights = 0\n}\nvar v = 0\nfn f() {\n  let k = Camp()\n  k.nights = 3\n  v = k.nights\n}\n";

fn all_messages(lowered: &Lowered) -> Vec<String> {
    lowered.scripts.iter().flat_map(|(_, ops)| messages(ops)).collect()
}

/// The script of the one function `name` builds.
fn script(lowered: &Lowered, name: &str) -> Vec<Op> {
    lowered.scripts.iter().find(|(script, _)| script == name).map(|(_, ops)| ops.clone()).unwrap_or_else(|| {
        let names: Vec<&str> = lowered.scripts.iter().map(|(script, _)| script.as_str()).collect();
        panic!("{name} is not built; the scripts are {names:?}")
    })
}

/// Every message naming field `C.<field>` (the notes of one field, both the free-instance and the `none` line).
fn notes_of(ops: &[Op], field: &str) -> Vec<String> {
    let named = format!("C.{field} ");
    messages(ops).into_iter().filter(|m| m.contains(&named)).collect()
}

/// The messages that say the instance a field was used through is free (freed, or never taken).
fn free_notes(ops: &[Op], field: &str) -> Vec<String> {
    notes_of(ops, field).into_iter().filter(|m| m.contains("on a free instance")).collect()
}

/// C3.2: with `--debug` a constructor that finds no free row, and a field of a free instance, say so in game.
#[test]
fn debug_class_full_constructor_and_free_instance_say_so() {
    let on = all_messages(&lower(&[("c", CLASS)], true));
    assert!(on.iter().any(|m| m.contains("no free row (max 2), gives none")), "{on:?}");
    assert!(on.iter().any(|m| m.contains("Camp.nights written on a free instance")), "{on:?}");
    assert!(on.iter().any(|m| m.contains("Camp.nights read on a free instance")), "{on:?}");
    let off = all_messages(&lower(&[("c", CLASS)], false));
    assert!(off.is_empty(), "no debug, no messages: {off:?}");
}

/// C3.3: a `text` field is one hidden troop per reserved row, so the guard is the row's: a read and a write of a
/// free instance say so once each, and `none` reads empty and writes nothing.
#[test]
fn debug_text_field_notes_a_free_instance_once_per_access() {
    let src = "class C max 2 {\n  title: text\n}\nfn f(c: C) {\n  let t = c.title\n  c.title = \"x\"\n  let u = c.title\n}\n";
    let ops = script(&lower(&[("c", src)], true), "uw_c_f");
    let free = free_notes(&ops, "title");
    // a read, a write, a read: three accesses, three notes, each with its own line
    assert_eq!(free.len(), 3, "{free:?}");
    assert!(free[0].contains("C.title read on a free instance") && free[0].contains(":5]"), "{free:?}");
    assert!(free[1].contains("C.title written on a free instance") && free[1].contains(":6]"), "{free:?}");
    assert!(free[2].contains("C.title read on a free instance") && free[2].contains(":7]"), "{free:?}");
    let none: Vec<String> = notes_of(&ops, "title").into_iter().filter(|m| m.contains(" on none: ")).collect();
    assert_eq!(none.len(), 3, "{none:?}");
    assert!(none[0].contains("C.title on none: read as an empty text"), "{none:?}");
    assert!(none[1].contains("C.title on none: not written"), "{none:?}");
}

/// C3.3: a `list` field is reached through its row once, however many elements are read or written: one note per
/// access, never one per element.
#[test]
fn debug_list_field_notes_the_row_once_not_each_element() {
    let src = "class C max 2 {\n  items: list[3]\n}\nfn f(c: C) {\n  c.items[0] = 1\n  c.items[1] = 2\n  let a = c.items[0]\n}\n";
    let ops = script(&lower(&[("c", src)], true), "uw_c_f");
    let free = free_notes(&ops, "items");
    // three accesses (`items[0] =`, `items[1] =`, `items[0]` read): one note each, not one per slot walked
    assert_eq!(free.len(), 3, "{free:?}");
    for (note, line) in free.iter().zip([5, 6, 7]) {
        assert!(note.contains("C.items accessed on a free instance"), "{free:?}");
        assert!(note.contains(&format!(":{line}]")), "{free:?}");
    }
    // a list says nothing "on none": its length stays 0 there, so the index guard already silences the access
    assert!(notes_of(&ops, "items").iter().all(|m| !m.contains(" on none: ")), "{free:?}");
}

/// C3.3: a `pos` field is four columns but one value: a read and a write of a free instance say so once each, not
/// once per column (the bug CHECKUP listed).
#[test]
fn debug_pos_field_notes_a_free_instance_once_not_per_column() {
    let src = "class C max 2 {\n  home: pos\n}\nfn f(c: C) {\n  let p = c.home\n  c.home = (1, 2)\n}\n";
    let ops = script(&lower(&[("c", src)], true), "uw_c_f");
    let free = free_notes(&ops, "home");
    assert_eq!(free.len(), 2, "one read, one write, one note each: {free:?}");
    assert!(free[0].contains("C.home read on a free instance") && free[0].contains(":5]"), "{free:?}");
    assert!(free[1].contains("C.home written on a free instance") && free[1].contains(":6]"), "{free:?}");
    // the four columns are one value on `none` too
    let none = notes_of(&ops, "home").into_iter().filter(|m| m.contains(" on none: ")).collect::<Vec<_>>();
    assert_eq!(none.len(), 2, "{none:?}");
    assert!(none[0].contains("C.home on none: read as (0, 0, 0)"), "{none:?}");
    assert!(none[1].contains("C.home on none: not written"), "{none:?}");
    // the columns are still guarded as before (four reads, one row guard around the write); only the note is single
    let guards = ops.iter().filter(|op| op.name == "is_between" && op.args[2] == Arg::Int(2)).count();
    assert_eq!(guards, 5, "four columns read, one row written: {ops:?}");
}

/// C3.3: the three field kinds together, and the same source without `--debug` says nothing at all.
#[test]
fn debug_text_list_and_pos_fields_silent_without_the_flag() {
    let src = "class C max 2 {\n  title: text\n  items: list[2]\n  home: pos\n}\n\
               fn f(c: C) {\n  let t = c.title\n  c.title = \"x\"\n  c.items[0] = 1\n  let p = c.home\n  c.home = (1, 2)\n}\n";
    let plain = lower(&[("c", src)], false);
    let ops = script(&plain, "uw_c_f");
    assert!(messages(&ops).is_empty(), "{:?}", messages(&ops));
    let debug = script(&lower(&[("c", src)], true), "uw_c_f");
    assert_eq!(free_notes(&debug, "title").len(), 2, "{:?}", free_notes(&debug, "title"));
    assert_eq!(free_notes(&debug, "items").len(), 1, "{:?}", free_notes(&debug, "items"));
    assert_eq!(free_notes(&debug, "home").len(), 2, "{:?}", free_notes(&debug, "home"));
}
