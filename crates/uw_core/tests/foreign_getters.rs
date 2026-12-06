//! A getter whose one object is not its own subject (`store_character_level(<destination>, <troop_id>)`, easy
//! `game.character_level`) is written as a call (`game.character_level(troop.player)`) and, on the whole game, as
//! a word of the object's kind (`troop.player.character_level`, `player.character_level`). Measured over every
//! kit operation of that shape, never one operation by hand.

mod common;

use uw_atlas::Atlas;
use uw_core::lower::kit::kit_ops;
use uw_core::lower::{lower, CoreData};
use uw_core::{Arg, Lowered, Op};

use common::lower_ok;

fn body(lowered: &Lowered) -> Vec<Op> {
    lowered.scripts.iter().flat_map(|(_, ops)| ops.clone()).collect()
}

#[test]
fn the_character_level_is_a_call_and_a_word_of_the_troop() {
    for source in [
        "fn level() {\n  return game.character_level(troop.player)\n}\n",
        "fn level() {\n  return troop.player.character_level\n}\n",
        "fn level() {\n  return player.character_level\n}\n",
    ] {
        let ops = body(&lower_ok(&[("p", source)]));
        let op = ops.iter().find(|op| op.name == "store_character_level").unwrap_or_else(|| panic!("{source}: {ops:?}"));
        assert_eq!(op.args[1], Arg::Name("trp_player".to_owned()), "{source}");
    }
}

#[test]
fn a_getter_of_its_own_subject_is_unchanged() {
    // `troop.gold` is `store_troop_gold` on its own subject: still a word of the troop, not a call
    let ops = body(&lower_ok(&[("p", "fn g() {\n  return troop.player.gold\n}\n")]));
    assert!(ops.iter().any(|op| op.name == "store_troop_gold"), "{ops:?}");
}

/// The first record of the atlas table whose things are `kind` (`troop` → `troop.player`).
fn record(atlas: &Atlas, kind: &str) -> Option<String> {
    let plural = match kind.strip_suffix('y') {
        Some(stem) => format!("{stem}ies"),
        None => format!("{kind}s"),
    };
    let table = atlas.tables.get(&plural)?;
    let name = table.entries.iter().find_map(|entry| entry.name.clone())?;
    Some(format!("{kind}.{name}"))
}

#[test]
fn every_getter_of_a_foreign_object_is_reachable() {
    let atlas_path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/atlas_kit.json");
    let atlas = Atlas::from_path(atlas_path).expect("the kit atlas fixture");
    let data = CoreData::builtin().expect("the committed properties.toml is valid");
    let compiles = |source: &str| {
        let file = uw_core::parse("p", "features/p.uw", source).expect("parses");
        lower(&[file], &atlas, &data).is_ok()
    };
    let (mut total, mut calls, mut words, mut word_total) = (0, 0, 0, 0);
    let mut failed = Vec::new();
    for op in kit_ops() {
        let [dest, object] = op.params.as_slice() else { continue };
        if op.kind != "property_get" || dest != "destination" || atlas.op(&op.native).is_none() {
            continue;
        }
        let stem = object.strip_suffix("_id").or_else(|| object.strip_suffix("_no"));
        let Some(kind) = stem else { continue };
        // its own subject (`agent.horse` on `agent_id`) is the object-property form, tested elsewhere
        if kind == op.subject || kind.starts_with(&format!("{}_", op.subject)) {
            continue;
        }
        let Some(thing) = record(&atlas, kind) else { continue };
        total += 1;
        if compiles(&format!("fn f() {{\n  return {}({thing})\n}}\n", op.easy)) {
            calls += 1;
        } else {
            failed.push(format!("{}({thing})", op.easy));
        }
        if op.subject == "game" {
            word_total += 1;
            let name = op.easy.split_once('.').map_or("", |(_, name)| name);
            if compiles(&format!("fn f() {{\n  return {thing}.{name}\n}}\n")) {
                words += 1;
            } else {
                failed.push(format!("{thing}.{name}"));
            }
        }
    }
    eprintln!("foreign-object getters: calls {calls}/{total}, kind words {words}/{word_total}");
    assert!(total >= 10, "the kit has many getters of this shape, found {total}");
    assert!(failed.is_empty(), "not reachable: {failed:?}");
}
