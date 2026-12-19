//! V07: the 21 `faction_*`, `quest_*` and `scene_*` kit operations from
//! `docs/bilgi/SIM_EKSIK.md` §9 (four faction, five quest, twelve scene).
//!
//! Every operation is exercised on its normal path, boundaries and error
//! paths; a driver table runs all 21 once, pins the §9 list, and cross-checks
//! `supported_ops()` against every `faction_*` / `quest_*` / `scene_*` native
//! in `kit-meta/easy/ops.json` (42/42). Rules the kit does not settle are
//! marked "guess" in `ops.rs` and here:
//! - statically placed scene items and spawned scene items are host-seeded
//!   placements (`Seed::scene_item` / `scene_spawned_item`) whose handles are
//!   ordinary prop instances tagged with [`PropOrigin`];
//! - `scene_item_get_instance` is a can-fail condition that leaves its
//!   destination unwritten on failure; `scene_spawned_item_get_instance` is a
//!   property getter that writes 0 (never a minted handle) when absent;
//! - `scene_prop_enable_after_time` records `(raw value, due_ms)` where the
//!   due time assumes 1/100 s units (`module_scripts.py:7450`, 400 = 4 s);
//! - `scene_prop_has_agent_on_it` compares the recorded agent and prop
//!   positions (x/y/z equal, rotation ignored);
//! - `scene_allows_mounted_units` is false when no current scene is loaded and
//!   otherwise reads the current scene's seeded `sf_*` flags (`sf_no_horses`).

use std::collections::BTreeSet;

use uw_sim::{
    op_classes, sim_only_ops, supported_ops, Arg, Op, Pos, PropOrigin, Seed, SimError, Vm,
    SF_NO_HORSES,
};

mod common;
use common::{global, local, name, op};

const NEW_OPS: &[&str] = &[
    "faction_get_color", "faction_set_color", "faction_set_name", "faction_set_note_available",
    "quest_get_slot", "quest_set_note_available", "quest_set_slot", "quest_slot_eq", "quest_slot_ge",
    "scene_allows_mounted_units", "scene_item_get_instance", "scene_item_get_num_instances",
    "scene_prop_enable_after_time", "scene_prop_get_slot", "scene_prop_has_agent_on_it",
    "scene_prop_set_slot", "scene_prop_slot_eq", "scene_prop_slot_ge", "scene_set_day_time",
    "scene_spawned_item_get_instance", "scene_spawned_item_get_num_instances",
];

const STATEMENT_OPS: &[&str] = &[
    "faction_get_color", "faction_set_color", "faction_set_name", "faction_set_note_available",
    "quest_get_slot", "quest_set_note_available", "quest_set_slot", "scene_item_get_num_instances",
    "scene_prop_enable_after_time", "scene_prop_get_slot", "scene_prop_set_slot",
    "scene_set_day_time", "scene_spawned_item_get_instance", "scene_spawned_item_get_num_instances",
];

const CONDITION_OPS: &[&str] = &[
    "quest_slot_eq", "quest_slot_ge", "scene_allows_mounted_units", "scene_item_get_instance",
    "scene_prop_has_agent_on_it", "scene_prop_slot_eq", "scene_prop_slot_ge",
];

/// Exact arity of every V07 op from `kit-meta/easy/ops.json` (`params.len()`).
const ARITIES: &[(&str, usize)] = &[
    ("faction_get_color", 2), ("faction_set_color", 2), ("faction_set_name", 2),
    ("faction_set_note_available", 2), ("quest_get_slot", 3), ("quest_set_note_available", 2),
    ("quest_set_slot", 3), ("quest_slot_eq", 3), ("quest_slot_ge", 3),
    ("scene_allows_mounted_units", 0), ("scene_item_get_instance", 3),
    ("scene_item_get_num_instances", 2), ("scene_prop_enable_after_time", 2),
    ("scene_prop_get_slot", 3), ("scene_prop_has_agent_on_it", 2), ("scene_prop_set_slot", 3),
    ("scene_prop_slot_eq", 3), ("scene_prop_slot_ge", 3), ("scene_set_day_time", 1),
    ("scene_spawned_item_get_instance", 3), ("scene_spawned_item_get_num_instances", 2),
];

const ITEM_A: i64 = 80;
const ITEM_B: i64 = 81;
const PROP_KIND: i64 = 42;
const AGENT_ON: i64 = 7;
const AGENT_OFF: i64 = 8;

fn i(v: i64) -> Arg {
    Arg::Int(v)
}

fn pos(x: i64, y: i64, z: i64) -> Pos {
    Pos { x_um: x, y_um: y, z_um: z, rot_z_deg: 0 }
}

fn run_ok(vm: &mut Vm, ops: &[Op]) {
    assert!(vm.run_ops(ops).expect("ops run cleanly"), "the block completes");
}

fn cond(vm: &mut Vm, name_: &str, args: Vec<Arg>) -> bool {
    vm.run_ops(&[op(name_, args)]).expect("condition runs cleanly")
}

fn prop_pos() -> Pos {
    pos(5_000_000, 6_000_000, 7_000)
}

fn rich_seed() -> Seed {
    Seed::new()
        .faction_color(3, 0xEE7744)
        .faction_note_available(3, true)
        .quest_note_available(11, true)
        .scene_day_time(13)
        .scene_flags(5, 0)
        .scene_flags(6, SF_NO_HORSES)
        .scene_flags(7, SF_NO_HORSES | 0x1)
        .scene_item(ITEM_A, pos(1_000_000, 2_000_000, 0))
        .scene_item(ITEM_A, pos(3_000_000, 4_000_000, 0))
        .scene_item(ITEM_B, pos(9_000_000, 8_000_000, 0))
        .scene_spawned_item(ITEM_B, pos(11_000_000, 12_000_000, 0))
        .scene_spawned_item(ITEM_B, pos(13_000_000, 14_000_000, 0))
        .prop_instance_position(PROP_KIND, 0, prop_pos())
        .agent_position(AGENT_ON, Pos { rot_z_deg: 90, ..prop_pos() })
        .agent_position(AGENT_OFF, pos(5_001_000, 6_000_000, 7_000))
}

/// A seeded Vm with the slot/scene setup the driver and condition tables need.
fn rich_vm() -> Vm {
    let mut vm = Vm::with_seed(rich_seed());
    let handle = vm.prop_instance_handles.get(&(PROP_KIND, 0)).copied().expect("seeded prop handle");
    vm.set_global("ph", handle);
    run_ok(
        &mut vm,
        &[
            op("quest_set_slot", vec![i(11), i(4), i(30)]),
            op("scene_prop_set_slot", vec![i(9), i(2), i(7)]),
            op("jump_to_scene", vec![i(5), i(0)]),
        ],
    );
    vm
}

/// Driver arguments: every row runs cleanly on [`rich_vm`].
fn driver_args(op_name: &str) -> Vec<Arg> {
    match op_name {
        "faction_get_color" => vec![global("fac_color"), i(3)],
        "faction_set_color" => vec![i(3), i(0x112233)],
        "faction_set_name" => vec![i(3), Arg::Text("@Rebels".into())],
        "faction_set_note_available" => vec![i(3), i(1)],
        "quest_get_slot" => vec![global("qslot"), i(11), i(4)],
        "quest_set_note_available" => vec![i(11), i(0)],
        "quest_set_slot" => vec![i(11), i(4), i(30)],
        "quest_slot_eq" => vec![i(11), i(4), i(30)],
        "quest_slot_ge" => vec![i(11), i(4), i(30)],
        "scene_allows_mounted_units" => vec![],
        "scene_item_get_instance" => vec![global("item_handle"), i(ITEM_A), i(0)],
        "scene_item_get_num_instances" => vec![global("item_count"), i(ITEM_A)],
        "scene_prop_enable_after_time" => vec![global("ph"), i(400)],
        "scene_prop_get_slot" => vec![global("pslot"), i(9), i(2)],
        "scene_prop_has_agent_on_it" => vec![global("ph"), i(AGENT_ON)],
        "scene_prop_set_slot" => vec![i(9), i(2), i(7)],
        "scene_prop_slot_eq" => vec![i(9), i(2), i(7)],
        "scene_prop_slot_ge" => vec![i(9), i(2), i(7)],
        "scene_set_day_time" => vec![i(15)],
        "scene_spawned_item_get_instance" => vec![global("spawned_handle"), i(ITEM_B), i(0)],
        "scene_spawned_item_get_num_instances" => vec![global("spawned_count"), i(ITEM_B)],
        other => panic!("no driver args for {other}"),
    }
}

/// Destination-writing ops with a valid destination-shaped arg list.
fn dest_args(op_name: &str, dest: Arg) -> Vec<Arg> {
    match op_name {
        "faction_get_color" => vec![dest, i(3)],
        "quest_get_slot" => vec![dest, i(11), i(4)],
        "scene_item_get_num_instances" => vec![dest, i(ITEM_A)],
        "scene_item_get_instance" => vec![dest, i(ITEM_A), i(0)],
        "scene_spawned_item_get_num_instances" => vec![dest, i(ITEM_B)],
        "scene_spawned_item_get_instance" => vec![dest, i(ITEM_B), i(0)],
        "scene_prop_get_slot" => vec![dest, i(9), i(2)],
        other => panic!("no destination args for {other}"),
    }
}

// ---- defaults, seed & apply_seed -----------------------------------------------------

#[test]
fn default_seed_keeps_new_state_neutral_and_unseen_ids_read_defaults() {
    let seeded = Vm::with_seed(Seed::default());
    let mut vm = Vm::new();
    assert_eq!(Seed::new(), Seed::default());
    assert_eq!(seeded.faction_colors, vm.faction_colors);
    assert_eq!(seeded.faction_note_available, vm.faction_note_available);
    assert_eq!(seeded.quest_note_available, vm.quest_note_available);
    assert_eq!(seeded.scene_flags, vm.scene_flags);
    assert_eq!(seeded.scene_item_positions, vm.scene_item_positions);
    assert_eq!(seeded.scene_spawned_item_positions, vm.scene_spawned_item_positions);
    assert_eq!((seeded.scene_day_time, vm.scene_day_time), (0, 0));
    assert!(vm.scene_item_handles.is_empty());
    assert!(vm.scene_spawned_item_handles.is_empty());

    // Unseen/invalid ids read neutral defaults: color 0, slots 0, counts 0.
    for id in [999i64, -5] {
        run_ok(
            &mut vm,
            &[
                op("faction_get_color", vec![global("fc"), i(id)]),
                op("quest_get_slot", vec![global("qs"), i(id), i(0)]),
                op("scene_prop_get_slot", vec![global("ps"), i(id), i(0)]),
                op("scene_item_get_num_instances", vec![global("ic"), i(id)]),
                op("scene_spawned_item_get_num_instances", vec![global("sc"), i(id)]),
                op("scene_spawned_item_get_instance", vec![global("sh"), i(id), i(0)]),
            ],
        );
        assert_eq!(vm.global("fc"), 0, "unseen faction {id} color");
        assert_eq!(vm.global("qs"), 0, "unseen quest {id} slot");
        assert_eq!(vm.global("ps"), 0, "unseen prop {id} slot");
        assert_eq!(vm.global("ic"), 0, "unseen item {id} count");
        assert_eq!(vm.global("sc"), 0, "unseen spawned item {id} count");
        assert_eq!(vm.global("sh"), 0, "missing spawned instance writes handle 0");
    }
    // Missing static scene item instance: condition fails, destination untouched.
    vm.set_global("sentinel", 777);
    assert!(!cond(&mut vm, "scene_item_get_instance", vec![global("sentinel"), i(999), i(0)]));
    assert_eq!(vm.global("sentinel"), 777);
    assert_eq!(vm.global("sentinel"), 777);
    // Unseen slot comparisons follow the slot model (0 == 0, 0 >= 0, not >= 1).
    assert!(cond(&mut vm, "quest_slot_eq", vec![i(999), i(0), i(0)]));
    assert!(cond(&mut vm, "quest_slot_ge", vec![i(999), i(0), i(0)]));
    assert!(!cond(&mut vm, "quest_slot_ge", vec![i(999), i(0), i(1)]));
    assert!(cond(&mut vm, "scene_prop_slot_eq", vec![i(999), i(0), i(0)]));
    assert!(cond(&mut vm, "scene_prop_slot_ge", vec![i(999), i(0), i(0)]));
    assert!(!cond(&mut vm, "scene_prop_slot_ge", vec![i(999), i(0), i(1)]));
    // No current scene / no prop instance / no agent position: false.
    assert!(!cond(&mut vm, "scene_allows_mounted_units", vec![]));
    assert!(!cond(&mut vm, "scene_prop_has_agent_on_it", vec![i(999), i(1)]));
}

#[test]
fn seed_builders_and_apply_seed_cover_faction_quest_scene_state() {
    let p0 = pos(10, 20, 30);
    let p1 = pos(40, 50, 60);
    let seed = Seed::new()
        .faction_color(600, 0x123456)
        .faction_note_available(600, true)
        .quest_note_available(700, true)
        .scene_day_time(21)
        .scene_flags(800, SF_NO_HORSES)
        .scene_item(900, p0)
        .scene_item(900, p1)
        .scene_spawned_item(901, p1)
        .prop_instance_position(902, 0, p0);
    let mut vm = Vm::with_seed(seed);
    assert_eq!(vm.faction_colors.get(&600), Some(&0x123456));
    assert_eq!(vm.faction_note_available.get(&600), Some(&true));
    assert_eq!(vm.quest_note_available.get(&700), Some(&true));
    assert_eq!(vm.scene_day_time, 21);
    assert_eq!(vm.scene_flags.get(&800), Some(&SF_NO_HORSES));
    // Repeated scene_item calls append in instance order.
    assert_eq!(vm.scene_item_positions.get(&900), Some(&vec![p0, p1]));
    assert_eq!(vm.scene_spawned_item_positions.get(&901), Some(&vec![p1]));
    // Handles are minted for every seeded placement and tagged by origin.
    let i0 = vm.scene_item_handles[&(900, 0)];
    let i1 = vm.scene_item_handles[&(900, 1)];
    let s0 = vm.scene_spawned_item_handles[&(901, 0)];
    let pr = vm.prop_instance_handles[&(902, 0)];
    assert!(i0 > 0 && i1 > 0 && s0 > 0 && pr > 0);
    assert_eq!([i0, i1, s0, pr].into_iter().collect::<BTreeSet<_>>().len(), 4, "distinct handles");
    let rec = &vm.prop_instances[&i0];
    assert_eq!(rec.origin, PropOrigin::SceneItem);
    assert_eq!((rec.kind, rec.instance_no, rec.position, rec.starting_position), (900, 0, p0, p0));
    let rec = &vm.prop_instances[&i1];
    assert_eq!((rec.instance_no, rec.position), (1, p1));
    assert_eq!(vm.prop_instances[&s0].origin, PropOrigin::SpawnedItem);
    assert_eq!(vm.prop_instances[&pr].origin, PropOrigin::SceneProp);
    // A scene item whose id equals a prop kind is not counted as a prop instance.
    run_ok(
        &mut vm,
        &[
            op("scene_prop_get_num_instances", vec![global("props"), i(900)]),
            op("scene_item_get_num_instances", vec![global("items"), i(900)]),
        ],
    );
    assert_eq!(vm.global("props"), 0, "scene item 900 is not a scene prop kind 900");
    assert_eq!(vm.global("items"), 2);

    // apply_seed overwrites map entries like the other seeded families.
    vm.apply_seed(
        Seed::new()
            .faction_color(600, 0xABCDEF)
            .faction_note_available(600, false)
            .quest_note_available(700, false)
            .scene_flags(800, 0)
            .scene_item(900, p1),
    );
    assert_eq!(vm.faction_colors.get(&600), Some(&0xABCDEF));
    assert_eq!(vm.faction_note_available.get(&600), Some(&false));
    assert_eq!(vm.quest_note_available.get(&700), Some(&false));
    assert_eq!(vm.scene_flags.get(&800), Some(&0));
    assert_eq!(vm.scene_item_positions.get(&900), Some(&vec![p1]));
}

// ---- faction, quest & scene statements -----------------------------------------------

#[test]
fn faction_color_name_and_note_ops_round_trip_and_overwrite() {
    let mut vm = Vm::with_seed(
        Seed::new().faction_color(3, 0xEE7744).faction_note_available(3, true),
    );
    run_ok(
        &mut vm,
        &[
            // Destination forms: local, global, reg and named reg.
            op("faction_get_color", vec![local("lc"), i(3)]),
            op("assign", vec![Arg::Reg(1), local("lc")]),
            op("faction_get_color", vec![global("gc"), i(3)]),
            op("faction_get_color", vec![Arg::Reg(3), i(3)]),
            op("faction_get_color", vec![name("reg4"), i(3)]),
            // Overwrite; color words are stored literally (0, max, negative).
            op("faction_set_color", vec![i(3), i(0x112233)]),
            op("faction_get_color", vec![global("gc2"), i(3)]),
            op("faction_set_color", vec![i(3), i(0)]),
            op("faction_get_color", vec![global("gc_zero"), i(3)]),
            op("faction_set_color", vec![i(-4), i(-1)]),
            op("faction_get_color", vec![global("gc_neg_id"), i(-4)]),
            // Names: quick text with interpolation, string register, overwrite.
            op("str_clear", vec![name("s1")]),
            op("str_store_string", vec![name("s1"), Arg::Text("@Swadia".into())]),
            op("faction_set_name", vec![i(3), Arg::Text("@{s1} Rebels".into())]),
            op("str_store_faction_name", vec![name("s10"), i(3)]),
            op("str_store_string", vec![name("s2"), Arg::Text("@Nordmen".into())]),
            op("faction_set_name", vec![i(3), name("s2")]),
            op("str_store_faction_name", vec![name("s11"), i(3)]),
            op("faction_set_name", vec![i(500), Arg::Text("@Fresh".into())]),
            // Note visibility: 1 = available, 0 = unavailable, other non-zero = true.
            op("faction_set_note_available", vec![i(3), i(0)]),
            op("faction_set_note_available", vec![i(9), i(7)]),
            op("faction_set_note_available", vec![i(10), i(-1)]),
        ],
    );
    assert_eq!((vm.regs[1], vm.global("gc"), vm.regs[3], vm.regs[4]), (0xEE7744, 0xEE7744, 0xEE7744, 0xEE7744));
    assert_eq!(vm.global("gc2"), 0x112233);
    assert_eq!(vm.global("gc_zero"), 0);
    assert_eq!(vm.global("gc_neg_id"), -1);
    assert_eq!(vm.faction_names.get(&3).map(String::as_str), Some("Nordmen"));
    assert_eq!(vm.strings[10], "Swadia Rebels", "quick text interpolated and updated before overwrite");
    assert_eq!(vm.strings[11], "Nordmen", "str_store_faction_name reads the new name");
    assert_eq!(vm.faction_names.get(&500).map(String::as_str), Some("Fresh"));
    assert_eq!(vm.faction_note_available.get(&3), Some(&false));
    assert_eq!(vm.faction_note_available.get(&9), Some(&true));
    assert_eq!(vm.faction_note_available.get(&10), Some(&true));
    assert_eq!(vm.faction_note_available.get(&999), None, "unseen faction note stays default false");
}

#[test]
fn quest_slots_and_note_flag_work_in_their_own_space() {
    let mut vm = Vm::with_seed(Seed::new().quest_note_available(11, true));
    run_ok(
        &mut vm,
        &[
            op("quest_set_slot", vec![i(11), i(4), i(30)]),
            op("quest_set_slot", vec![i(11), i(4), i(-5)]),
            op("quest_get_slot", vec![global("q"), i(11), i(4)]),
            op("quest_set_slot", vec![i(11), i(0), i(100)]),
            op("quest_get_slot", vec![local("q0"), i(11), i(0)]),
            op("quest_get_slot", vec![Arg::Reg(3), i(11), i(999)]),
            op("quest_get_slot", vec![name("reg4"), i(11), i(4)]),
            // Slot spaces are independent for the same numeric entity/slot.
            op("faction_set_slot", vec![i(11), i(4), i(1)]),
            op("scene_set_slot", vec![i(11), i(4), i(2)]),
            op("scene_prop_set_slot", vec![i(11), i(4), i(3)]),
            // Note visibility toggles.
            op("quest_set_note_available", vec![i(11), i(0)]),
            op("quest_set_note_available", vec![i(12), i(3)]),
            op("quest_set_note_available", vec![i(13), i(-2)]),
        ],
    );
    let q_local = vm.globals.get("$q").copied().unwrap();
    assert_eq!(q_local, -5);
    assert_eq!(vm.global("q"), -5);
    assert_eq!(vm.globals.len(), 1, "only $q written; no other quest global");
    assert_eq!(vm.regs[3], 0, "unseen quest slot reads 0");
    assert_eq!(vm.regs[4], -5);
    assert_eq!(vm.slot(uw_sim::SlotSpace::Quest, 11, 4), -5);
    assert_eq!(vm.slot(uw_sim::SlotSpace::Faction, 11, 4), 1);
    assert_eq!(vm.slot(uw_sim::SlotSpace::Scene, 11, 4), 2);
    assert_eq!(vm.slot(uw_sim::SlotSpace::SceneProp, 11, 4), 3);
    assert_eq!(vm.quest_note_available.get(&11), Some(&false));
    assert_eq!(vm.quest_note_available.get(&12), Some(&true));
    assert_eq!(vm.quest_note_available.get(&13), Some(&true));
    // Comparisons: eq exact, ge equal/greater/less, negative values included.
    assert!(cond(&mut vm, "quest_slot_eq", vec![i(11), i(4), i(-5)]));
    assert!(!cond(&mut vm, "quest_slot_eq", vec![i(11), i(4), i(-4)]));
    assert!(!cond(&mut vm, "quest_slot_eq", vec![i(11), i(999), i(1)]));
    assert!(cond(&mut vm, "quest_slot_eq", vec![i(11), i(999), i(0)]));
    assert!(cond(&mut vm, "quest_slot_ge", vec![i(11), i(4), i(-5)]));
    assert!(cond(&mut vm, "quest_slot_ge", vec![i(11), i(4), i(-6)]));
    assert!(!cond(&mut vm, "quest_slot_ge", vec![i(11), i(4), i(-4)]));
    assert!(cond(&mut vm, "quest_slot_ge", vec![i(11), i(999), i(0)]));
    assert!(!cond(&mut vm, "quest_slot_ge", vec![i(11), i(999), i(1)]));
}

#[test]
fn scene_prop_slots_day_time_and_mounted_condition_work() {
    let mut vm = Vm::new();
    assert_eq!(vm.scene_day_time, 0, "default scene day hour");
    run_ok(
        &mut vm,
        &[
            op("scene_prop_set_slot", vec![i(9), i(2), i(7)]),
            op("scene_prop_set_slot", vec![i(9), i(2), i(-3)]),
            op("scene_prop_set_slot", vec![i(9), i(0), i(44)]),
            op("scene_prop_get_slot", vec![global("p"), i(9), i(2)]),
            op("scene_prop_get_slot", vec![local("p0"), i(9), i(0)]),
            op("scene_prop_get_slot", vec![Arg::Reg(3), i(9), i(77)]),
            op("scene_prop_get_slot", vec![name("reg4"), i(9), i(2)]),
            // Same numeric entity/slot in another space stays untouched.
            op("scene_set_slot", vec![i(9), i(2), i(66)]),
            // Day time boundaries 0 and 23, then out-of-range stored literally.
            op("scene_set_day_time", vec![i(0)]),
            op("scene_set_day_time", vec![i(23)]),
        ],
    );
    assert_eq!(vm.global("p"), -3);
    assert_eq!(vm.regs[3], 0);
    assert_eq!(vm.regs[4], -3);
    assert_eq!(vm.slot(uw_sim::SlotSpace::SceneProp, 9, 2), -3);
    assert_eq!(vm.slot(uw_sim::SlotSpace::Scene, 9, 2), 66);
    assert_eq!(vm.scene_day_time, 23);
    run_ok(&mut vm, &[op("scene_set_day_time", vec![i(24)])]);
    assert_eq!(vm.scene_day_time, 24, "out-of-range value stored literally (guess)");
    run_ok(&mut vm, &[op("scene_set_day_time", vec![i(-1)])]);
    assert_eq!(vm.scene_day_time, -1);
    // Slot comparisons.
    assert!(cond(&mut vm, "scene_prop_slot_eq", vec![i(9), i(2), i(-3)]));
    assert!(!cond(&mut vm, "scene_prop_slot_eq", vec![i(9), i(2), i(7)]));
    assert!(cond(&mut vm, "scene_prop_slot_ge", vec![i(9), i(2), i(-3)]));
    assert!(cond(&mut vm, "scene_prop_slot_ge", vec![i(9), i(2), i(-4)]));
    assert!(!cond(&mut vm, "scene_prop_slot_ge", vec![i(9), i(2), i(-2)]));
    assert!(cond(&mut vm, "scene_prop_slot_eq", vec![i(9), i(999), i(0)]));
    assert!(cond(&mut vm, "scene_prop_slot_ge", vec![i(9), i(999), i(0)]));

    // Mounted condition: no scene -> false; scene flags lacking sf_no_horses ->
    // true; flags with sf_no_horses -> false; unseeded scene reads flags 0.
    let mut vm = Vm::with_seed(rich_seed());
    assert!(!cond(&mut vm, "scene_allows_mounted_units", vec![]));
    run_ok(&mut vm, &[op("jump_to_scene", vec![i(5), i(0)])]);
    assert!(cond(&mut vm, "scene_allows_mounted_units", vec![]), "flags 0 allows horses");
    run_ok(&mut vm, &[op("jump_to_scene", vec![i(6), i(0)])]);
    assert!(!cond(&mut vm, "scene_allows_mounted_units", vec![]), "sf_no_horses forbids");
    run_ok(&mut vm, &[op("jump_to_scene", vec![i(7), i(0)])]);
    assert!(!cond(&mut vm, "scene_allows_mounted_units", vec![]), "other flags do not cancel");
    run_ok(&mut vm, &[op("jump_to_scene", vec![i(999), i(0)])]);
    assert!(cond(&mut vm, "scene_allows_mounted_units", vec![]), "unseeded scene flags 0");
    // neg flips the condition result: scene 6 is false -> negated true;
    // scene 5 is true -> negated false.
    run_ok(&mut vm, &[op("jump_to_scene", vec![i(6), i(0)])]);
    assert!(vm.run_ops(&[Op::neg("scene_allows_mounted_units", vec![])]).unwrap());
    run_ok(&mut vm, &[op("jump_to_scene", vec![i(5), i(0)])]);
    assert!(!vm.run_ops(&[Op::neg("scene_allows_mounted_units", vec![])]).unwrap());
}

// ---- scene items, spawned items & prop timer/on-it -----------------------------------

#[test]
fn scene_items_and_spawned_items_mint_prop_handles_and_read_positions() {
    let mut vm = Vm::with_seed(rich_seed());
    let h_a0 = vm.scene_item_handles[&(ITEM_A, 0)];
    let h_a1 = vm.scene_item_handles[&(ITEM_A, 1)];
    let h_s0 = vm.scene_spawned_item_handles[&(ITEM_B, 0)];
    let h_s1 = vm.scene_spawned_item_handles[&(ITEM_B, 1)];
    assert!(h_a0 > 0 && h_a1 > 0 && h_s0 > 0 && h_s1 > 0, "minted handles are positive");
    // Counts are per item id and static/spawned are counted apart.
    run_ok(
        &mut vm,
        &[
            op("scene_item_get_num_instances", vec![global("a"), i(ITEM_A)]),
            op("scene_item_get_num_instances", vec![global("b"), i(ITEM_B)]),
            op("scene_item_get_num_instances", vec![global("s_a"), i(ITEM_A)]),
            op("scene_spawned_item_get_num_instances", vec![global("sp_a"), i(ITEM_A)]),
            op("scene_spawned_item_get_num_instances", vec![global("sp_b"), i(ITEM_B)]),
            op("scene_spawned_item_get_instance", vec![global("missing"), i(ITEM_B), i(2)]),
            op("scene_spawned_item_get_instance", vec![global("neg"), i(ITEM_B), i(-1)]),
            op("scene_spawned_item_get_instance", vec![global("unseen"), i(999), i(0)]),
        ],
    );
    assert_eq!((vm.global("a"), vm.global("b"), vm.global("sp_a"), vm.global("sp_b")), (2, 1, 0, 2));
    assert_eq!(vm.global("missing"), 0, "property getter writes 0 for a missing instance (guess)");
    assert_eq!(vm.global("neg"), 0);
    assert_eq!(vm.global("unseen"), 0);
    assert_eq!(vm.scene_spawned_item_handles.len(), 2, "missing reads mint nothing");

    // Static get_instance is a can-fail condition; success writes the handle.
    let mut setup = rich_vm();
    run_ok(
        &mut setup,
        &[
            op("scene_item_get_instance", vec![global("i0"), i(ITEM_A), i(0)]),
            op("scene_item_get_instance", vec![global("i1"), i(ITEM_A), i(1)]),
        ],
    );
    assert_eq!((setup.global("i0"), setup.global("i1")), (h_a0, h_a1));
    run_ok(
        &mut setup,
        &[
            op("set_fixed_point_multiplier", vec![i(1000)]),
            op("prop_instance_get_position", vec![name("pos1"), global("i0")]),
            op("position_get_x", vec![global("x0"), name("pos1")]),
            op("position_get_y", vec![global("y0"), name("pos1")]),
            op("scene_spawned_item_get_instance", vec![global("s0"), i(ITEM_B), i(0)]),
            op("scene_spawned_item_get_instance", vec![global("s1"), i(ITEM_B), i(1)]),
            op("prop_instance_get_position", vec![name("pos2"), global("s0")]),
            op("position_get_x", vec![global("sx0"), name("pos2")]),
            op("position_get_y", vec![global("sy0"), name("pos2")]),
        ],
    );
    assert_eq!(setup.global("s0"), h_s0);
    assert_eq!(setup.global("s1"), h_s1);
    // At x1000 position registers read meters * 1000 (1 m = 1_000_000 µm).
    assert_eq!((setup.global("x0"), setup.global("y0")), (1000, 2000));
    assert_eq!((setup.global("sx0"), setup.global("sy0")), (11_000, 12_000));
    assert_eq!(setup.prop_instances[&h_s0].position, pos(11_000_000, 12_000_000, 0));
    assert_eq!(setup.prop_instances[&h_s1].position, pos(13_000_000, 14_000_000, 0));
    assert_eq!(setup.prop_instances[&h_a0].kind, ITEM_A);
    assert_eq!(setup.prop_instances[&h_s0].origin, PropOrigin::SpawnedItem);

    // Missing static instance: condition fails; destination stays untouched.
    let mut vm = rich_vm();
    vm.set_global("dst", 555);
    assert!(!cond(&mut vm, "scene_item_get_instance", vec![global("dst"), i(ITEM_A), i(2)]));
    assert_eq!(vm.global("dst"), 555);
    assert!(!cond(&mut vm, "scene_item_get_instance", vec![global("dst"), i(ITEM_A), i(-1)]));
    assert_eq!(vm.global("dst"), 555);
    assert!(!cond(&mut vm, "scene_item_get_instance", vec![global("dst"), i(999), i(0)]));
    assert_eq!(vm.global("dst"), 555);
}

#[test]
fn scene_prop_enable_after_time_records_timer_and_saturates() {
    let mut vm = Vm::with_seed(rich_seed());
    let ph = vm.prop_instance_handles[&(PROP_KIND, 0)];
    // Default mission clock 0: 400 (1/100 s) -> due 4000 ms.
    run_ok(&mut vm, &[op("scene_prop_enable_after_time", vec![i(ph), i(400)])]);
    assert_eq!(vm.prop_instances[&ph].enable_after, Some((400, 4000)));
    // Advance the mission clock: the due time is relative to the call time.
    vm.advance_mission_ms(1500);
    run_ok(&mut vm, &[op("scene_prop_enable_after_time", vec![i(ph), i(0)])]);
    assert_eq!(vm.prop_instances[&ph].enable_after, Some((0, 1500)));
    // Negative values move the due time back; saturation never panics.
    run_ok(&mut vm, &[op("scene_prop_enable_after_time", vec![i(ph), i(-50)])]);
    assert_eq!(vm.prop_instances[&ph].enable_after, Some((-50, 1000)));
    run_ok(&mut vm, &[op("scene_prop_enable_after_time", vec![i(ph), i(i64::MAX)])]);
    assert_eq!(vm.prop_instances[&ph].enable_after, Some((i64::MAX, i64::MAX)));
    // Recorded dispatch only: visible stays true across clock advances.
    vm.advance_mission_ms(100_000);
    assert!(vm.prop_instances[&ph].visible);
    // Setter on an unseen handle creates its record (like other prop setters).
    assert_eq!(vm.mission_clock_ms, 101_500);
    run_ok(&mut vm, &[op("scene_prop_enable_after_time", vec![i(1234), i(250)])]);
    assert_eq!(vm.prop_instances[&1234].enable_after, Some((250, 101_500 + 2500)));
}

#[test]
fn scene_prop_has_agent_on_it_compares_recorded_positions() {
    let mut vm = Vm::with_seed(rich_seed());
    let ph = vm.prop_instance_handles[&(PROP_KIND, 0)];
    // Rotation is ignored: agent at the prop x/y/z with rot 90 is on it.
    assert!(cond(&mut vm, "scene_prop_has_agent_on_it", vec![i(ph), i(AGENT_ON)]));
    // Shifted x -> not on it.
    assert!(!cond(&mut vm, "scene_prop_has_agent_on_it", vec![i(ph), i(AGENT_OFF)]));
    // Missing agent / missing prop -> false, even for unseen (zero) positions.
    assert!(!cond(&mut vm, "scene_prop_has_agent_on_it", vec![i(ph), i(999)]));
    assert!(!cond(&mut vm, "scene_prop_has_agent_on_it", vec![i(999), i(AGENT_ON)]));
    let mut zero = Vm::with_seed(
        Seed::new().prop_instance_position(50, 0, pos(0, 0, 0)),
    );
    let zph = zero.prop_instance_handles[&(50, 0)];
    assert!(!cond(&mut zero, "scene_prop_has_agent_on_it", vec![i(zph), i(123)]), "unseen agent has no position");
    zero.apply_seed(Seed::new().agent_position(123, pos(0, 0, 0)));
    assert!(cond(&mut zero, "scene_prop_has_agent_on_it", vec![i(zph), i(123)]), "seeded zero position matches");
    // Difference only in z breaks the match.
    vm.apply_seed(Seed::new().agent_position(77, pos(5_000_000, 6_000_000, 0)));
    assert!(!cond(&mut vm, "scene_prop_has_agent_on_it", vec![i(ph), i(77)]));
    // Moving the prop onto the agent's position flips the condition.
    run_ok(
        &mut vm,
        &[
            op("set_fixed_point_multiplier", vec![i(1000)]),
            op("init_position", vec![name("pos0")]),
            op("position_set_x", vec![name("pos0"), i(5_001)]),
            op("position_set_y", vec![name("pos0"), i(6_000)]),
            op("position_set_z", vec![name("pos0"), i(7)]),
            op("prop_instance_set_position", vec![i(ph), name("pos0")]),
        ],
    );
    assert!(cond(&mut vm, "scene_prop_has_agent_on_it", vec![i(ph), i(AGENT_OFF)]));
    assert!(!cond(&mut vm, "scene_prop_has_agent_on_it", vec![i(ph), i(AGENT_ON)]));
}

// ---- condition flags: neg / this_or_next ---------------------------------------------

#[test]
fn condition_ops_honor_neg_and_this_or_next_short_circuit() {
    let mut vm = rich_vm();
    let rows: &[(&str, Vec<Arg>, Vec<Arg>)] = &[
        ("quest_slot_eq", vec![i(11), i(4), i(30)], vec![i(11), i(4), i(31)]),
        ("quest_slot_ge", vec![i(11), i(4), i(30)], vec![i(11), i(4), i(31)]),
        ("scene_prop_slot_eq", vec![i(9), i(2), i(7)], vec![i(9), i(2), i(8)]),
        ("scene_prop_slot_ge", vec![i(9), i(2), i(7)], vec![i(9), i(2), i(8)]),
        ("scene_prop_has_agent_on_it", vec![global("ph"), i(AGENT_ON)], vec![global("ph"), i(AGENT_OFF)]),
        ("scene_item_get_instance", vec![global("tmp_item"), i(ITEM_A), i(0)], vec![global("tmp_item"), i(ITEM_A), i(9)]),
    ];
    for (condition, true_args, false_args) in rows {
        let condition = *condition;
        assert_eq!(vm.run_ops(&[op(condition, true_args.clone())]), Ok(true), "{condition} true");
        assert_eq!(vm.run_ops(&[Op::neg(condition, true_args.clone())]), Ok(false), "{condition} neg true");
        assert_eq!(vm.run_ops(&[Op::neg(condition, false_args.clone())]), Ok(true), "{condition} neg false");
        // OR-chain: first true skips the second false operand and runs the body.
        let mut ops = vec![op("try_begin", vec![]), Op::or(condition, true_args.clone())];
        ops.push(op(condition, false_args.clone()));
        ops.push(op("assign", vec![global("or_body"), i(1)]));
        ops.push(op("try_end", vec![]));
        run_ok(&mut vm, &ops);
        assert_eq!(vm.global("or_body"), 1, "{condition} this_or_next short-circuit");
        // First false, second true: body still runs.
        let mut ops = vec![op("try_begin", vec![]), Op::or(condition, false_args.clone())];
        ops.push(op(condition, true_args.clone()));
        ops.push(op("assign", vec![global("or_second"), i(1)]));
        ops.push(op("try_end", vec![]));
        run_ok(&mut vm, &ops);
        assert_eq!(vm.global("or_second"), 1, "{condition} this_or_next second operand");
        // Both false: body skipped.
        let mut ops = vec![op("try_begin", vec![]), Op::or(condition, false_args.clone())];
        ops.push(op(condition, false_args.clone()));
        ops.push(op("assign", vec![global("or_skipped"), i(1)]));
        ops.push(op("try_end", vec![]));
        run_ok(&mut vm, &ops);
        assert_eq!(vm.global("or_skipped"), 0, "{condition} this_or_next both false");
    }
}

// ---- errors: destination, arity, statement flags, reg128 -----------------------------

#[test]
fn destination_writers_reject_bad_targets_and_reg128_for_every_writer_op() {
    let writers = [
        "faction_get_color",
        "quest_get_slot",
        "scene_item_get_num_instances",
        "scene_item_get_instance",
        "scene_spawned_item_get_num_instances",
        "scene_spawned_item_get_instance",
        "scene_prop_get_slot",
    ];
    for writer in writers {
        let mut vm = Vm::with_seed(rich_seed());
        for bad in [i(1), name("s1"), Arg::Text("@dst".into())] {
            let args = dest_args(writer, bad);
            assert!(
                matches!(vm.run_ops(&[op(writer, args)]), Err(SimError::BadTarget { ref op, .. }) if op == writer),
                "{writer} refuses non-writable destination"
            );
        }
        let args = dest_args(writer, Arg::Reg(200));
        assert_eq!(
            vm.run_ops(&[op(writer, args)]),
            Err(SimError::BadTarget { op: writer.to_owned(), arg: "reg200".into() }),
            "{writer} refuses reg200"
        );
        let args = dest_args(writer, Arg::Reg(128));
        assert_eq!(
            vm.run_ops(&[op(writer, args)]),
            Err(SimError::BadTarget { op: writer.to_owned(), arg: "reg128".into() }),
            "{writer} refuses reg128"
        );
    }
    // Reading a reg past reg127 in an item/source operand is refused too.
    let mut vm = Vm::with_seed(rich_seed());
    assert_eq!(
        vm.run_ops(&[op("faction_get_color", vec![Arg::Reg(0), Arg::Reg(128)])]),
        Err(SimError::BadTarget { op: "faction_get_color".into(), arg: "reg128".into() })
    );
    assert_eq!(
        vm.run_ops(&[op("scene_item_get_num_instances", vec![Arg::Reg(0), Arg::Reg(128)])]),
        Err(SimError::BadTarget { op: "scene_item_get_num_instances".into(), arg: "reg128".into() })
    );
    // Every writable destination form works (local, global, reg, named reg).
    let mut vm = rich_vm();
    run_ok(
        &mut vm,
        &[
            op("faction_get_color", vec![local("c"), i(3)]),
            op("assign", vec![Arg::Reg(1), local("c")]),
            op("quest_get_slot", vec![global("qs"), i(11), i(4)]),
            op("quest_get_slot", vec![Arg::Reg(2), i(11), i(4)]),
            op("quest_get_slot", vec![name("reg3"), i(11), i(4)]),
        ],
    );
    assert_eq!((vm.regs[1], vm.global("qs"), vm.regs[2], vm.regs[3]), (0xEE7744, 30, 30, 30));
}

#[test]
fn every_new_op_rejects_wrong_arity() {
    for (op_name, arity) in ARITIES {
        let expected = match arity {
            0 => "exact",
            1 => "1",
            2 => "2",
            3 => "3",
            _ => unreachable!(),
        };
        let mut vm = Vm::new();
        if *arity > 0 {
            let too_few: Vec<Arg> = (0..arity - 1).map(|_| i(0)).collect();
            assert_eq!(
                vm.run_ops(&[op(op_name, too_few)]),
                Err(SimError::BadArity { op: (*op_name).to_owned(), expected, got: arity - 1 }),
                "{op_name} denies too few args"
            );
        }
        let too_many: Vec<Arg> = (0..arity + 1).map(|_| i(0)).collect();
        assert_eq!(
            vm.run_ops(&[op(op_name, too_many)]),
            Err(SimError::BadArity { op: (*op_name).to_owned(), expected, got: arity + 1 }),
            "{op_name} denies too many args"
        );
    }
}

#[test]
fn statement_ops_refuse_neg_and_this_or_next_flags() {
    assert_eq!(STATEMENT_OPS.len(), 14);
    assert_eq!(CONDITION_OPS.len(), 7);
    assert_eq!(STATEMENT_OPS.len() + CONDITION_OPS.len(), 21);
    for stmt in STATEMENT_OPS {
        let mut vm = rich_vm();
        let res = vm.run_ops(&[Op::neg(*stmt, driver_args(stmt))]);
        assert_eq!(
            res,
            Err(SimError::BadTarget { op: (*stmt).to_owned(), arg: "neg".into() }),
            "{stmt} refuses neg"
        );
        let mut vm = rich_vm();
        let res = vm.run_ops(&[Op::or(*stmt, driver_args(stmt))]);
        assert_eq!(
            res,
            Err(SimError::BadTarget { op: (*stmt).to_owned(), arg: "this_or_next".into() }),
            "{stmt} refuses this_or_next"
        );
    }
}

// ---- driver, arity table & coverage cross-checks -------------------------------------

#[test]
fn driver_runs_every_v07_op_and_classes_cover_them() {
    assert_eq!(NEW_OPS.len(), 21);
    assert_eq!(ARITIES.len(), 21);
    for name_ in NEW_OPS {
        assert!(STATEMENT_OPS.contains(name_) || CONDITION_OPS.contains(name_), "{name_} is listed once");
        assert!(ARITIES.iter().any(|(n, _)| n == name_), "{name_} has an arity row");
        assert!(!STATEMENT_OPS.contains(name_) || !CONDITION_OPS.contains(name_), "{name_} only one kind");
    }
    let mut classified: BTreeSet<&str> = BTreeSet::new();
    let mut class_ops: Option<&[&str]> = None;
    for (label, ops) in op_classes() {
        if *label == "faction_quest_scene" {
            class_ops = Some(ops);
            assert_eq!(ops.len(), 21, "faction_quest_scene class size");
        }
        classified.extend(ops.iter().copied());
    }
    let class_ops = class_ops.expect("faction_quest_scene class exists");
    let class_set: BTreeSet<&str> = class_ops.iter().copied().collect();
    let new_set: BTreeSet<&str> = NEW_OPS.iter().copied().collect();
    assert_eq!(class_set, new_set, "faction_quest_scene class == SIM_EKSIK §9 list");
    assert_eq!(op_classes().len(), 35, "35 classes");
    assert_eq!(classified.len(), 1061, "the 35 classes classify 1061 names");
    assert_eq!(supported_ops().len(), 1062, "1058 kit natives + 3 aliases + 1 sim-only");
    assert_eq!(sim_only_ops(), &["str_store_result_string"]);

    let mut vm = rich_vm();
    for name_ in NEW_OPS {
        assert!(supported_ops().contains(name_), "{name_} is in supported_ops()");
        assert!(classified.contains(name_), "{name_} is classified for uw sim --list");
        let result = vm.run_ops(&[op(name_, driver_args(name_))]);
        assert_eq!(result, Ok(true), "{name_} driver call: {result:?}");
    }
    // Spot-check observable results of the driver rows.
    assert_eq!(vm.global("fac_color"), 0xEE7744);
    assert_eq!(vm.global("qslot"), 30);
    assert_eq!(vm.global("item_count"), 2);
    assert_eq!(vm.global("spawned_count"), 2);
    assert!(vm.global("item_handle") > 0 && vm.global("spawned_handle") > 0);
    assert_eq!(vm.scene_day_time, 15);
    assert_eq!(vm.quest_note_available.get(&11), Some(&false));
    assert_eq!(vm.faction_note_available.get(&3), Some(&true));
    assert_eq!(vm.faction_names.get(&3).map(String::as_str), Some("Rebels"));
}

#[test]
fn new_ops_match_sim_eksik_section_9_exactly() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/bilgi/SIM_EKSIK.md");
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let section = text
        .split_once("## 9. V07")
        .and_then(|(_, rest)| rest.split_once("\n## 10."))
        .map(|(sec, _)| sec)
        .expect("SIM_EKSIK section 9");
    assert!(section.contains("21 eksik / 42 toplam"), "section 9 header states 21 missing / 42 total");
    let in_block = section
        .split_once("```text")
        .and_then(|(_, rest)| rest.split_once("```"))
        .map(|(b, _)| b)
        .expect("code block");
    let listed: BTreeSet<&str> = in_block
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .filter_map(|l| l.split(':').next())
        .collect();
    let ours: BTreeSet<&str> = NEW_OPS.iter().copied().collect();
    assert_eq!(listed.len(), 21, "SIM_EKSIK §9 lists 21 missing ops");
    assert_eq!(listed, ours, "the implemented V07 list equals SIM_EKSIK §9");
}

#[test]
fn every_kit_faction_quest_scene_native_is_supported() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../kit-meta/easy/ops.json");
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let mut kit_natives: Vec<String> = Vec::new();
    for line in text.lines() {
        let line = line.trim_start();
        if let Some(rest) = line.strip_prefix("\"native\": \"") {
            if let Some(end) = rest.find('"') {
                kit_natives.push(rest[..end].to_owned());
            }
        }
    }
    assert_eq!(kit_natives.len(), 1060, "kit ops.json lists 1060 natives");
    let kit_faction: Vec<&String> =
        kit_natives.iter().filter(|n| n.starts_with("faction_")).collect();
    let kit_quest: Vec<&String> = kit_natives.iter().filter(|n| n.starts_with("quest_")).collect();
    let kit_scene: Vec<&String> = kit_natives.iter().filter(|n| n.starts_with("scene_")).collect();
    assert_eq!((kit_faction.len(), kit_quest.len(), kit_scene.len()), (8, 5, 29), "42 family natives");
    let missing_faction: Vec<&&String> =
        kit_faction.iter().filter(|n| !supported_ops().contains(&n.as_str())).collect();
    let missing_quest: Vec<&&String> =
        kit_quest.iter().filter(|n| !supported_ops().contains(&n.as_str())).collect();
    let missing_scene: Vec<&&String> =
        kit_scene.iter().filter(|n| !supported_ops().contains(&n.as_str())).collect();
    assert!(missing_faction.is_empty(), "unsupported faction_* kit natives: {missing_faction:?}");
    assert!(missing_quest.is_empty(), "unsupported quest_* kit natives: {missing_quest:?}");
    assert!(missing_scene.is_empty(), "unsupported scene_* kit natives: {missing_scene:?}");
    for n in NEW_OPS {
        assert!(kit_natives.iter().any(|k| k == n), "{n} is a kit native (not sim-only)");
    }
    let kit_set: BTreeSet<&str> = kit_natives.iter().map(String::as_str).collect();
    let kit_supported = supported_ops().iter().filter(|n| kit_set.contains(**n)).count();
    assert_eq!(kit_supported, 1058, "1058 callable kit natives supported");
    assert_eq!(kit_natives.len() - kit_supported, 2, "only the neg/this_or_next prefix flags stay unlisted as callable ops");
    assert_eq!(sim_only_ops(), &["str_store_result_string"]);
}
