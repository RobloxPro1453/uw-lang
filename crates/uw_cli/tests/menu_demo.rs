//! E13: `examples/menu_demo` is a core project (`main.uw`, no `lib/core.uw` words): it parses and
//! lowers through `uw_core` to the menu edits and the new `uw_rich` option its old frontend wrote
//! (menu text, town_1 renamed, town_6 hidden, a one-shot option placed right after town_1).
//! The lowered operations are asserted by name and argument, in order, below.
//!
//! Atlas: the stripped kit atlas of `uw_core`'s goldens carries the whole kit vocabulary but drops
//! menu records (`value: null`), which a menu `override` needs to find an option's place; the
//! `start_phase_2` record (its six town options, in kit order) is therefore taken from this crate's
//! `atlas_golden.json` fixture, also stripped from the kit.

use std::fs;

use uw_atlas::Atlas;
use uw_core::lower::{lower_locked, CoreData};
use uw_core::slots::SlotLock;
use uw_core::{Arg, BlockEdit, EditAt, EditChange, Op, OptionPlace};

const DEMO: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/menu_demo/main.uw");
const KIT_ATLAS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../uw_core/tests/fixtures/atlas_kit.json");
const GOLDEN_ATLAS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/atlas_golden.json");

const MENU_TEXT: &str = "UW demo: where do you want to start your journey?";
const TOWN_1_TEXT: &str = "join a caravan to Praven (changed by UW).";
const RICH_TEXT: &str = "Start rich: 1000 denars, next to Praven.";
const SAY_TEXT: &str = "@UW: player.gold, renown and honor work.";

/// The kit atlas with the `start_phase_2` menu record put back (see the module note).
fn atlas() -> Atlas {
    let mut atlas = Atlas::from_path(KIT_ATLAS).expect("the stripped kit atlas loads");
    let golden = Atlas::from_path(GOLDEN_ATLAS).expect("the golden fixture atlas loads");
    let record = golden
        .tables["menus"]
        .entries
        .iter()
        .find(|e| e.name.as_deref() == Some("start_phase_2"))
        .expect("the fixture has start_phase_2")
        .value
        .clone();
    let entry = atlas.tables.get_mut("menus").expect("menus table").entries.iter_mut().find(|e| e.name.as_deref() == Some("start_phase_2")).expect("kit atlas has start_phase_2");
    entry.value = record;
    atlas
}

/// One operation as the goldens dump it: `name arg arg`, names of kit references bare.
fn line(op: &Op) -> String {
    let args: Vec<String> = op
        .args
        .iter()
        .map(|a| match a {
            Arg::Int(n) => n.to_string(),
            Arg::Local(s) | Arg::Global(s) | Arg::Name(s) | Arg::Text(s) | Arg::ScriptIndex(s) => s.clone(),
            Arg::Reg(n) => format!("reg{n}"),
        })
        .collect();
    if args.is_empty() {
        op.name.clone()
    } else {
        format!("{} {}", op.name, args.join(" "))
    }
}

fn lines(ops: &[Op]) -> Vec<String> {
    ops.iter().map(line).collect()
}

/// The place of the first operation whose line starts with `head`.
fn pos_of(lines: &[String], head: &str) -> usize {
    lines
        .iter()
        .position(|l| l == head || l.starts_with(&format!("{head} ")))
        .unwrap_or_else(|| panic!("no `{head} …` operation in:\n{}", lines.join("\n")))
}

#[test]
fn the_menu_demo_example_lowers_to_the_same_menu_in_core_words() {
    let text = fs::read_to_string(DEMO).unwrap_or_else(|e| panic!("{DEMO}: {e}"));
    let file = uw_core::parse("main", "main.uw", &text).unwrap_or_else(|errors| panic!("{errors:?}"));
    let data = CoreData::builtin().expect("the committed core data is valid");
    let lowered = lower_locked(&[file], &atlas(), &data, &SlotLock::new()).unwrap_or_else(|errors| panic!("{errors:?}"));

    // The one-shot flag is a saved global (`$uw_main_rich_used`), cleared at game start.
    let init = lowered.script_appends.iter().find(|(name, _)| name == "game_start").expect("game_start append");
    assert!(lines(&init.1).iter().any(|l| l.contains("rich_used") && l.ends_with(" 0")), "init:\n{}", lines(&init.1).join("\n"));

    // The three Native edits of start_phase_2, and nothing else: the menu's text (field 2),
    // town_1's text (options field 5, option 0, text field 2) and town_6 hidden (option 5,
    // condition field 1 replaced by `(eq, 1, 0)`).
    let menu_at = EditAt::Entry { table: "menus".into(), name: "start_phase_2".into() };
    let edits: Vec<_> = lowered.native_edits.iter().filter(|e| e.at == menu_at).collect();
    assert_eq!(edits.len(), 3, "edits: {:?}", lowered.native_edits);
    assert!(
        edits.iter().any(|e| e.change == EditChange::Text { path: vec![2], text: MENU_TEXT.into() }),
        "menu text edit missing: {edits:?}"
    );
    assert!(
        edits.iter().any(|e| e.change == EditChange::Text { path: vec![5, 0, 2], text: TOWN_1_TEXT.into() }),
        "town_1 text edit missing: {edits:?}"
    );
    let hidden = edits
        .iter()
        .find_map(|e| match &e.change {
            EditChange::Ops { path, how: BlockEdit::Replace, ops } if path == &[5, 5, 1] => Some(ops),
            _ => None,
        })
        .expect("town_6 condition edit");
    assert_eq!(hidden.len(), 1, "{hidden:?}");
    assert_eq!((hidden[0].name.as_str(), &hidden[0].args), ("eq", &vec![Arg::Int(1), Arg::Int(0)]));

    // The new option: added to start_phase_2, right after town_1, shown only while unused.
    let (menu, rich) = lowered
        .menu_options
        .iter()
        .find(|(_menu, o)| o.id.ends_with("uw_rich"))
        .unwrap_or_else(|| panic!("no uw_rich option: {:?}", lowered.menu_options));
    assert_eq!(menu, "start_phase_2");
    assert_eq!(rich.text, RICH_TEXT);
    assert_eq!(rich.place, OptionPlace::After("town_1".into()), "uw_rich must sit right after town_1");
    let condition = lines(&rich.condition);
    assert!(condition.iter().any(|l| l.starts_with("eq ") && l.contains("rich_used") && l.ends_with(" 0")), "condition:\n{}", condition.join("\n"));

    // Its consequence, in the old example's order: +1000 gold, mark used, and while the purse
    // holds at least 100: -50 fee, +10 renown, +1 honor, the message; then to Praven and the map.
    let body = lines(&rich.consequence);
    let dump = body.join("\n");
    let gold_read = body.iter().position(|l| l.starts_with("store_troop_gold ")).expect("the gold read");
    assert!(body[gold_read].contains("trp_player"), "{dump}");
    assert!(body[gold_read + 1].starts_with("val_mul ") && body[gold_read + 1].ends_with(" 1000"), "{dump}");
    let ge = pos_of(&body, "ge");
    assert!(body[ge].ends_with(" 100000"), "100 denars at the UW scale (x1000):\n{dump}");

    let marked = body.iter().position(|l| l.starts_with("assign ") && l.contains("rich_used")).expect("rich_used = 1");
    assert!(body[marked].ends_with(" 1000"), "1 at the UW scale:\n{dump}");

    assert_eq!(body[pos_of(&body, "troop_add_gold")], "troop_add_gold trp_player 1000", "{dump}");
    assert_eq!(body[pos_of(&body, "troop_remove_gold")], "troop_remove_gold trp_player 50", "{dump}");
    let renown = body.iter().position(|l| l.contains("script_change_troop_renown")).expect("the renown call");
    assert_eq!(body[renown], "call_script script_change_troop_renown trp_player 10", "{dump}");
    let honor = body.iter().position(|l| l.contains("script_change_player_honor")).expect("the honor call");
    assert_eq!(body[honor], "call_script script_change_player_honor 1", "{dump}");
    let stored = body.iter().position(|l| l.starts_with("str_store_string ")).expect("the message string");
    assert!(body[stored].contains(SAY_TEXT), "{dump}");
    let shown = pos_of(&body, "display_message");
    assert_eq!(body[shown].rsplit(' ').next(), body[stored].split(' ').nth(1), "the stored string is shown:\n{dump}");
    assert_eq!(body[pos_of(&body, "party_relocate_near_party")], "party_relocate_near_party p_main_party p_town_6 1", "{dump}");
    assert_eq!(body[pos_of(&body, "change_screen_map")], "change_screen_map", "{dump}");

    // The sequence above, in source order (the gold read and its `ge` guard the fee block).
    let sequence = [pos_of(&body, "troop_add_gold"), marked, gold_read, ge, pos_of(&body, "troop_remove_gold"), renown, honor, stored, shown, pos_of(&body, "party_relocate_near_party"), pos_of(&body, "change_screen_map")];
    assert!(sequence.windows(2).all(|w| w[0] < w[1]), "consequence out of order:\n{dump}\n{sequence:?}");
}
