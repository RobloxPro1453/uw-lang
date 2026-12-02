//! A0.4 Native range gate ("UW ataması Native aralığında = 0", ROADMAP A0.4 / U9):
//! every UW object field and object list assigned on a Native object must stay strictly above
//! `kit_highest_slot`, every appended hidden troop (`uwstore`, `uwtext_*`, `new troop`) must stay
//! above Native's troop count, and no emitted op may touch Native-reserved `pos63`.

use std::path::Path;

use uw_atlas::Atlas;
use uw_core::lower::{kit_highest_slot, lower_locked, CoreData};
use uw_core::slots::SlotLock;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

fn assert_lock_outside_native(label: &str, lock: &SlotLock, atlas: &Atlas, data: &CoreData) {
    for (kind, name, slot) in lock.fields() {
        if kind.starts_with("new_") || kind.starts_with("list_end_") {
            continue;
        }
        // Feature lists live on UW's own hidden troop (`trp_uwstore`), never on Native troops.
        if kind == "troop" && name.starts_with("uwlist_") {
            continue;
        }
        let native_top = kit_highest_slot(atlas, data, kind);
        assert!(
            slot > native_top,
            "{label}: locked `{kind}.{name} = {slot}` overlaps Native range 0..={native_top}"
        );
    }
}

fn assert_no_pos63(label: &str, lowered: &uw_core::Lowered) {
    let check_ops = |where_name: &str, ops: &[uw_core::Op]| {
        for op in ops {
            for arg in &op.args {
                if let uw_core::Arg::Name(name) = arg {
                    assert_ne!(
                        name, "pos63",
                        "{label}: emitted `{}` in {where_name} touches Native-reserved pos63",
                        op.name
                    );
                }
            }
        }
    };
    for (name, ops) in &lowered.scripts {
        check_ops(name, ops);
    }
    for (name, ops) in &lowered.script_appends {
        check_ops(name, ops);
    }
    for (name, ops) in &lowered.menu_appends {
        check_ops(name, ops);
    }
    for p in &lowered.presentations {
        check_ops(&p.name, &p.on_load);
        check_ops(&p.name, &p.on_run);
        for (_, ops) in &p.others {
            check_ops(&p.name, ops);
        }
    }
}

#[test]
fn multi_object_fixture_never_allocates_inside_native_ranges() {
    let atlas_path = Path::new(ROOT).join("target/uw-staging/atlas.json");
    if !atlas_path.is_file() {
        println!("note: skipping native_ranges test (no {})", atlas_path.display());
        return;
    }
    let atlas = Atlas::from_path(&atlas_path).expect("load real atlas");
    let data = CoreData::builtin().expect("load builtin CoreData");

    let src = r#"
var agent.test_energy = 100
var troop.test_honor
var party.test_supply
var town.test_tax
var village.test_mill
var castle.test_watch
var faction.test_trust
var item.test_wear
var quest.test_stage
var scene.test_visited
var scene_prop.test_hp
var troop.test_bag: list[4]
var scores: list[5]
var banner_note: text = "Ready"

on game.start {
    party.town_6.test_supply = 12
    troop.player.test_honor = 7
    troop.player.test_bag[0] = 3
    scores[0] = 42
    banner_note = "Started"
}
"#;
    let file = uw_core::parse("fixture", "fixture.uw", src).expect("parse fixture");
    let lowered = lower_locked(&[file], &atlas, &data, &SlotLock::new()).expect("lower fixture");

    assert_lock_outside_native("fixture", &lowered.slot_lock, &atlas, &data);
    assert_no_pos63("fixture", &lowered);

    // Explicitly verify troop scalar & object list sit strictly above trp_heroes_end (463),
    // and town/village/castle/party scalars sit strictly above trade good productions (534).
    assert!(lowered.slot_lock.get("troop", "test_honor").unwrap() >= 464);
    assert!(lowered.slot_lock.get("troop", "test_bag").unwrap() >= 464);
    assert!(lowered.slot_lock.get("party", "test_supply").unwrap() >= 535);
    assert!(lowered.slot_lock.get("party", "test_tax").unwrap() >= 535);
    assert!(lowered.slot_lock.get("party", "test_mill").unwrap() >= 535);
    assert!(lowered.slot_lock.get("party", "test_watch").unwrap() >= 535);

    // Every appended troop id must sit beyond the Native troops table (not overwrite any Native id).
    let native_troops = &atlas.tables["troops"].entries;
    for (table, id) in &lowered.appended {
        if table == "troops" {
            assert!(
                !native_troops.iter().any(|e| e.name.as_deref() == Some(id.as_str())),
                "appended troop `{id}` collides with an existing Native troop"
            );
        }
    }
}

#[test]
fn flagship_company_and_alex_locks_stay_outside_native_ranges() {
    let atlas_path = Path::new(ROOT).join("target/uw-staging/atlas.json");
    if !atlas_path.is_file() {
        println!("note: skipping native_ranges example check (no {})", atlas_path.display());
        return;
    }
    let atlas = Atlas::from_path(&atlas_path).expect("load real atlas");
    let data = CoreData::builtin().expect("load builtin CoreData");

    for example in ["examples/company", "examples/alex"] {
        let lock_path = Path::new(ROOT).join(example).join("slots.lock");
        let text = std::fs::read_to_string(&lock_path).expect("read slots.lock");
        let lock = SlotLock::parse(&text).expect("parse slots.lock");
        assert_lock_outside_native(example, &lock, &atlas, &data);
    }
}
