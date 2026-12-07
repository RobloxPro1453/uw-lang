//! `uw build --debug` (ROADMAP A1.1): each `when` of a menu option, a talk line and an `on` event prints its
//! `and`/`or` parts in game with `yes`/`NO`; without the flag the output is the same to the byte.

use uw_core::lower::{lower_with, CoreData, LowerOptions};
use uw_core::slots::SlotLock;
use uw_core::{Arg, Lowered, Op};

mod common;
use common::{atlas, parse_files};

fn lower(sources: &[(&str, &str)], debug: bool) -> Lowered {
    let data = CoreData::builtin().expect("the committed properties.toml is valid");
    lower_with(&parse_files(sources), &atlas(), &data, &SlotLock::new(), LowerOptions { debug })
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
