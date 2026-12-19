//! V06: the 28 `item_*` item-record reader and condition kit operations.
//!
//! Every operation has normal, boundary and error-path coverage; the driver
//! table runs each of the 28 names once, pins the 28 names from
//! `docs/bilgi/SIM_EKSIK.md` §8, and cross-checks `supported_ops()` against
//! every `item_*` native in `kit-meta/easy/ops.json` (32/32; the kit has no
//! `inventory_*` prefix — inventory ops are `troop_*`). Rules the kit does
//! not settle are marked "guess" in `ops.rs` and here.

use std::collections::BTreeSet;

use uw_sim::{op_classes, sim_only_ops, supported_ops, Arg, ItemStats, Op, Seed, SimError, Vm};

mod common;
use common::{global, local, name, op};

const NEW_OPS: &[&str] = &[
    "item_get_abundance", "item_get_accuracy", "item_get_body_armor",
    "item_get_difficulty", "item_get_food_quality", "item_get_head_armor",
    "item_get_hit_points", "item_get_horse_charge_damage", "item_get_horse_maneuver",
    "item_get_horse_scale", "item_get_horse_speed", "item_get_leg_armor",
    "item_get_max_ammo", "item_get_missile_speed", "item_get_shield_height",
    "item_get_speed_rating", "item_get_swing_damage", "item_get_swing_damage_type",
    "item_get_thrust_damage", "item_get_thrust_damage_type", "item_get_type",
    "item_get_value", "item_get_weapon_length", "item_get_weight",
    "item_has_capability", "item_has_faction", "item_has_modifier", "item_has_property",
];

const GETTER_OPS: &[&str] = &[
    "item_get_abundance", "item_get_accuracy", "item_get_body_armor",
    "item_get_difficulty", "item_get_food_quality", "item_get_head_armor",
    "item_get_hit_points", "item_get_horse_charge_damage", "item_get_horse_maneuver",
    "item_get_horse_scale", "item_get_horse_speed", "item_get_leg_armor",
    "item_get_max_ammo", "item_get_missile_speed", "item_get_shield_height",
    "item_get_speed_rating", "item_get_swing_damage", "item_get_swing_damage_type",
    "item_get_thrust_damage", "item_get_thrust_damage_type", "item_get_type",
    "item_get_value", "item_get_weapon_length", "item_get_weight",
];

const CONDITION_OPS: &[&str] =
    &["item_has_capability", "item_has_faction", "item_has_modifier", "item_has_property"];

/// `(name, exact arity)` for every new V06 op: the kit signatures all take
/// two arguments (`header_operations.py:638`, `:1378-1404`).
const ARITIES: &[(&str, usize)] = &[
    ("item_get_abundance", 2), ("item_get_accuracy", 2), ("item_get_body_armor", 2),
    ("item_get_difficulty", 2), ("item_get_food_quality", 2), ("item_get_head_armor", 2),
    ("item_get_hit_points", 2), ("item_get_horse_charge_damage", 2),
    ("item_get_horse_maneuver", 2), ("item_get_horse_scale", 2), ("item_get_horse_speed", 2),
    ("item_get_leg_armor", 2), ("item_get_max_ammo", 2), ("item_get_missile_speed", 2),
    ("item_get_shield_height", 2), ("item_get_speed_rating", 2), ("item_get_swing_damage", 2),
    ("item_get_swing_damage_type", 2), ("item_get_thrust_damage", 2),
    ("item_get_thrust_damage_type", 2), ("item_get_type", 2),
    ("item_get_value", 2), ("item_get_weapon_length", 2), ("item_get_weight", 2),
    ("item_has_capability", 2), ("item_has_faction", 2), ("item_has_modifier", 2),
    ("item_has_property", 2),
];

const ITEM: i64 = 501;

fn i(v: i64) -> Arg {
    Arg::Int(v)
}

fn run_ok(vm: &mut Vm, ops: &[Op]) {
    assert!(vm.run_ops(ops).expect("ops run cleanly"), "the block completes");
}

fn cond(vm: &mut Vm, name: &str, args: Vec<Arg>) -> bool {
    vm.run_ops(&[op(name, args)]).expect("condition runs cleanly")
}

fn rich_stats() -> ItemStats {
    ItemStats {
        head_armor: 16,
        body_armor: 20,
        leg_armor: 6,
        weight_quarters: 6,
        difficulty: 10,
        hit_points: 480,
        swing_damage: 24,
        swing_damage_type: 0,
        thrust_damage: 27,
        thrust_damage_type: 1,
        weapon_length: 90,
        speed_rating: 103,
        shoot_speed: 49,
        max_ammo: 80,
        abundance: 60,
    }
}

fn rich_seed() -> Seed {
    Seed::new()
        .item_value(ITEM, 250)
        .item_type(ITEM, 8)
        .item_flags(ITEM, 8 | 0x1000)
        .item_capabilities(ITEM, 0x1000 | 0x2000)
        .item_modifier_bits(ITEM, (1 << 1) | (1 << 42))
        .item_faction(ITEM, 3)
        .item_faction(ITEM, 6)
        .item_stats(ITEM, rich_stats())
}

/// Driver arguments: getters write reg0 for seeded item `ITEM`; condition rows
/// use arguments that are true on [`rich_seed`].
fn driver_args(op_name: &str) -> Vec<Arg> {
    match op_name {
        "item_has_capability" => vec![i(ITEM), i(0x1000)],
        "item_has_property" => vec![i(ITEM), i(0x1000)],
        "item_has_modifier" => vec![i(ITEM), i(1)],
        "item_has_faction" => vec![i(ITEM), i(6)],
        _ => vec![Arg::Reg(0), i(ITEM)],
    }
}

// ---- defaults, seed & apply_seed -----------------------------------------------------

#[test]
fn default_seed_keeps_item_state_neutral_and_unseeded_items_read_defaults() {
    let seeded = Vm::with_seed(Seed::default());
    let mut vm = Vm::new();
    assert_eq!(seeded.item_values, vm.item_values);
    assert_eq!(seeded.item_types, vm.item_types);
    assert_eq!(seeded.item_flags, vm.item_flags);
    assert_eq!(seeded.item_capabilities, vm.item_capabilities);
    assert_eq!(seeded.item_modifier_bits, vm.item_modifier_bits);
    assert_eq!(seeded.item_factions, vm.item_factions);
    assert_eq!(seeded.item_stats, vm.item_stats);
    assert_eq!(Seed::new(), Seed::default());
    // Every getter reads an unseen or negative item as 0 except abundance,
    // whose stored 0 is read as 100 by header_items.py:266-270.
    for item in [999i64, -5] {
        let mut ops = vec![op("set_fixed_point_multiplier", vec![i(1000)])];
        for getter in GETTER_OPS {
            ops.push(op(getter, vec![global(&format!("u_{getter}")), i(item)]));
        }
        run_ok(&mut vm, &ops);
        for getter in GETTER_OPS {
            let expected = if *getter == "item_get_abundance" { 100 } else { 0 };
            assert_eq!(vm.global(&format!("u_{getter}")), expected, "{getter} on item {item}");
        }
    }
    // A seeded explicit zero abundance also reads 100; 1 and 255 read back as written.
    for (abundance, expected) in [(0, 100), (1, 1), (100, 100), (255, 255)] {
        let mut seeded = Vm::with_seed(
            Seed::new().item_stats(700, ItemStats { abundance, ..ItemStats::default() }),
        );
        run_ok(&mut seeded, &[op("item_get_abundance", vec![Arg::Reg(0), i(700)])]);
        assert_eq!(seeded.regs[0], expected, "abundance field {abundance}");
    }
    // Conditions on an unseen item are false.
    for condition in CONDITION_OPS {
        let args = match *condition {
            "item_has_capability" => vec![i(999), i(0x1000)],
            "item_has_property" => vec![i(999), i(0x1000)],
            "item_has_modifier" => vec![i(999), i(1)],
            _ => vec![i(999), i(6)],
        };
        assert!(!cond(&mut vm, condition, args), "{condition} on an unseen item");
    }
}

#[test]
fn seed_builders_feed_item_fields_and_apply_seed_overwrites_maps() {
    let mut vm = Vm::with_seed(
        Seed::new()
            .item_value(600, 44)
            .item_type(600, 12)
            .item_flags(600, 12 | 0x1000)
            .item_capabilities(600, 0x1000 | 0x2)
            .item_modifier_bits(600, 1 | (1 << 17))
            .item_factions(600, vec![3, 6])
            .item_stats(600, rich_stats()),
    );
    assert_eq!(vm.item_values.get(&600), Some(&44));
    assert_eq!(vm.item_types.get(&600), Some(&12));
    assert_eq!(vm.item_flags.get(&600), Some(&(12 | 0x1000)));
    assert_eq!(vm.item_capabilities.get(&600), Some(&(0x1000 | 0x2)));
    assert_eq!(vm.item_modifier_bits.get(&600), Some(&(1 | (1 << 17))));
    assert_eq!(vm.item_factions.get(&600).map(Vec::as_slice), Some(&[3i64, 6][..]));
    assert_eq!(vm.item_stats.get(&600), Some(&rich_stats()));
    // item_faction appends in call order.
    assert_eq!(
        Seed::new().item_faction(7, 1).item_faction(7, 2).item_faction(7, 3).item_factions.get(&7),
        Some(&vec![1i64, 2, 3])
    );
    // apply_seed overwrites existing entries like the other item maps.
    let replacement = ItemStats { head_armor: 99, weight_quarters: 4, ..ItemStats::default() };
    vm.apply_seed(
        Seed::new()
            .item_value(600, 55)
            .item_type(600, 1)
            .item_flags(600, 0x2000)
            .item_capabilities(600, 0)
            .item_modifier_bits(600, 0)
            .item_factions(600, vec![9])
            .item_stats(600, replacement),
    );
    assert_eq!(vm.item_values.get(&600), Some(&55));
    assert_eq!(vm.item_types.get(&600), Some(&1));
    assert_eq!(vm.item_flags.get(&600), Some(&0x2000));
    assert_eq!(vm.item_capabilities.get(&600), Some(&0));
    assert_eq!(vm.item_modifier_bits.get(&600), Some(&0));
    assert_eq!(vm.item_factions.get(&600).map(Vec::as_slice), Some(&[9i64][..]));
    assert_eq!(vm.item_stats.get(&600), Some(&replacement));
}

// ---- getters: normal / boundary / masking --------------------------------------------

#[test]
fn raw_stat_getters_read_every_field_type_and_value_with_max_boundaries() {
    let max = ItemStats {
        head_armor: 255,
        body_armor: 128,
        leg_armor: 255,
        weight_quarters: 255,
        difficulty: 255,
        hit_points: 65535,
        swing_damage: 255,
        swing_damage_type: 3,
        thrust_damage: 254,
        thrust_damage_type: 2,
        weapon_length: 1023,
        speed_rating: 255,
        shoot_speed: 1023,
        max_ammo: 255,
        abundance: 255,
    };
    let mut vm = Vm::with_seed(
        Seed::new()
            .item_value(601, 1_000_000)
            .item_type(601, 20)
            .item_flags(601, 0x4000)
            .item_stats(601, max),
    );
    let getters = [
        "item_get_weight", "item_get_value", "item_get_difficulty", "item_get_head_armor",
        "item_get_body_armor", "item_get_leg_armor", "item_get_hit_points",
        "item_get_weapon_length", "item_get_speed_rating", "item_get_missile_speed",
        "item_get_max_ammo", "item_get_accuracy", "item_get_shield_height",
        "item_get_horse_scale", "item_get_horse_speed", "item_get_horse_maneuver",
        "item_get_food_quality", "item_get_abundance", "item_get_thrust_damage",
        "item_get_thrust_damage_type", "item_get_swing_damage", "item_get_swing_damage_type",
        "item_get_horse_charge_damage", "item_get_type",
    ];
    let mut ops = vec![op("set_fixed_point_multiplier", vec![i(1000)])];
    for getter in getters {
        ops.push(op(getter, vec![global(getter), i(601)]));
    }
    run_ok(&mut vm, &ops);
    let expected = [
        ("item_get_weight", 63_750), // 255 quarters * 1000 / 4
        ("item_get_value", 1_000_000),
        ("item_get_difficulty", 255),
        ("item_get_head_armor", 255),
        ("item_get_body_armor", 128),
        ("item_get_leg_armor", 255),
        ("item_get_hit_points", 65_535),
        ("item_get_weapon_length", 1023),
        ("item_get_speed_rating", 255),
        ("item_get_missile_speed", 1023),
        ("item_get_max_ammo", 255),
        ("item_get_accuracy", 255),       // leg_armor
        ("item_get_shield_height", 1_023_000), // shoot_speed * multiplier
        ("item_get_horse_scale", 1_023_000),   // weapon_length * multiplier
        ("item_get_horse_speed", 1023),
        ("item_get_horse_maneuver", 255),
        ("item_get_food_quality", 255),   // head_armor
        ("item_get_abundance", 255),
        ("item_get_thrust_damage", 254),
        ("item_get_thrust_damage_type", 2),
        ("item_get_swing_damage", 255),
        ("item_get_swing_damage_type", 3),
        ("item_get_horse_charge_damage", 254), // thrust_damage
        ("item_get_type", 20),
    ];
    for (getter, value) in expected {
        assert_eq!(vm.global(getter), value, "{getter}");
    }
    // Out-of-width parts wrap to the kit field masks (&0xff, &0xffff, &0x3ff, &0x3).
    let wide = ItemStats {
        head_armor: 0x1ff,
        body_armor: 0x100,
        leg_armor: 300,
        weight_quarters: 0x104,
        difficulty: 260,
        hit_points: 0x1_0000,
        swing_damage: 300,
        swing_damage_type: 7,
        thrust_damage: 260,
        thrust_damage_type: 5,
        weapon_length: 1024 + 7,
        speed_rating: 300,
        shoot_speed: 1024 + 9,
        max_ammo: 260,
        abundance: 100,
    };
    let mut vm = Vm::with_seed(Seed::new().item_stats(602, wide));
    let mut ops = vec![op("set_fixed_point_multiplier", vec![i(1000)])];
    for getter in getters {
        ops.push(op(getter, vec![global(getter), i(602)]));
    }
    run_ok(&mut vm, &ops);
    assert_eq!(vm.global("item_get_head_armor"), 255);
    assert_eq!(vm.global("item_get_body_armor"), 0);
    assert_eq!(vm.global("item_get_leg_armor"), 300 & 0xff);
    assert_eq!(vm.global("item_get_weight"), (0x104 & 0xff) * 250);
    assert_eq!(vm.global("item_get_difficulty"), 4);
    assert_eq!(vm.global("item_get_hit_points"), 0);
    assert_eq!(vm.global("item_get_swing_damage"), 44);
    assert_eq!(vm.global("item_get_swing_damage_type"), 3);
    assert_eq!(vm.global("item_get_thrust_damage"), 4);
    assert_eq!(vm.global("item_get_thrust_damage_type"), 1);
    assert_eq!(vm.global("item_get_weapon_length"), 7);
    assert_eq!(vm.global("item_get_speed_rating"), 44);
    assert_eq!(vm.global("item_get_missile_speed"), 9);
    assert_eq!(vm.global("item_get_max_ammo"), 4);
    assert_eq!(vm.global("item_get_abundance"), 100);
    assert_eq!(vm.global("item_get_shield_height"), 9_000);
    assert_eq!(vm.global("item_get_horse_scale"), 7_000);
    assert_eq!(vm.global("item_get_horse_speed"), 9);
    assert_eq!(vm.global("item_get_horse_maneuver"), 44);
}

#[test]
fn fixed_point_weight_and_dimensions_follow_the_multiplier() {
    let stats = ItemStats { weight_quarters: 6, shoot_speed: 49, weapon_length: 90, ..ItemStats::default() };
    let mut vm = Vm::with_seed(Seed::new().item_stats(603, stats));
    let run = |vm: &mut Vm| -> (i64, i64, i64) {
        run_ok(
            vm,
            &[
                op("item_get_weight", vec![Arg::Reg(1), i(603)]),
                op("item_get_shield_height", vec![Arg::Reg(2), i(603)]),
                op("item_get_horse_scale", vec![Arg::Reg(3), i(603)]),
            ],
        );
        (vm.regs[1], vm.regs[2], vm.regs[3])
    };
    // Default multiplier is 1: weight truncates 6/4 -> 1 (guess).
    assert_eq!(run(&mut vm), (1, 49, 90));
    run_ok(&mut vm, &[op("set_fixed_point_multiplier", vec![i(1000)])]);
    assert_eq!(run(&mut vm), (1500, 49_000, 90_000));
    run_ok(&mut vm, &[op("set_fixed_point_multiplier", vec![i(100)])]);
    assert_eq!(run(&mut vm), (150, 4_900, 9_000));
    // Direct zero multiplier (the setter refuses 0) scales everything to 0, no panic.
    vm.fixed_point_multiplier = 0;
    assert_eq!(run(&mut vm), (0, 0, 0));
    // One quarter (0.25 kg) at x1000 is exactly 250; at x1 truncates to 0.
    let mut vm = Vm::with_seed(Seed::new().item_stats(603, ItemStats { weight_quarters: 1, ..Default::default() }));
    assert_eq!(run(&mut vm).0, 0);
    run_ok(&mut vm, &[op("set_fixed_point_multiplier", vec![i(1000)])]);
    assert_eq!(run(&mut vm).0, 250);
}

#[test]
fn value_and_type_read_seeded_maps_with_flags_fallback_and_negative_ids() {
    let mut vm = Vm::with_seed(
        Seed::new()
            .item_value(10, 1234)
            .item_value(14, -50)
            .item_type(10, 13)
            .item_flags(11, 8 | 0x1000) // type byte only in item_flags
            .item_flags(12, 0x1000)     // no type byte, no item_types
            .item_type(13, 9)           // type map only, no flags
            .item_type(15, 4)
            .item_flags(15, 8)          // item_types wins over flags low byte
            .item_type(-1, 3),
    );
    let get = |vm: &mut Vm, op_name: &str, item: i64| -> i64 {
        run_ok(vm, &[op(op_name, vec![Arg::Reg(0), i(item)])]);
        vm.regs[0]
    };
    assert_eq!(get(&mut vm, "item_get_value", 10), 1234);
    assert_eq!(get(&mut vm, "item_get_value", 14), -50);
    assert_eq!(get(&mut vm, "item_get_value", 999), 0);
    assert_eq!(get(&mut vm, "item_get_type", 10), 13);
    assert_eq!(get(&mut vm, "item_get_type", 11), 8, "low byte of item_flags fallback");
    assert_eq!(get(&mut vm, "item_get_type", 12), 0, "flags without a low byte read 0");
    assert_eq!(get(&mut vm, "item_get_type", 13), 9);
    assert_eq!(get(&mut vm, "item_get_type", 15), 4, "item_types wins when both are seeded");
    assert_eq!(get(&mut vm, "item_get_type", -1), 3);
    assert_eq!(get(&mut vm, "item_get_type", 999), 0);
}

// ---- conditions: normal / boundary / neg / this_or_next -----------------------------

#[test]
fn capability_property_modifier_and_faction_conditions_cover_boundaries() {
    let mut vm = Vm::with_seed(
        Seed::new()
            .item_type(701, 12) // only type byte seeded; property 12 must match via fallback
            .item_capabilities(700, 0x1000 | 0x2000 | i64::MIN)
            .item_flags(700, 8 | 0x1000)
            .item_modifier_bits(700, (1 << 0) | (1 << 1) | (1 << 42))
            .item_factions(700, vec![3, 6])
            .item_factions(702, vec![])
            .item_factions(703, vec![5, 5]),
    );
    // capability: single bits, high 64-bit bit, combined mask (any-bit guess), zero/negative item.
    assert!(cond(&mut vm, "item_has_capability", vec![i(700), i(0x1000)]));
    assert!(cond(&mut vm, "item_has_capability", vec![i(700), i(0x2000)]));
    assert!(!cond(&mut vm, "item_has_capability", vec![i(700), i(0x4000)]));
    assert!(cond(&mut vm, "item_has_capability", vec![i(700), i(i64::MIN)]), "itcf_force_64_bits");
    assert!(cond(&mut vm, "item_has_capability", vec![i(700), i(0x1000 | 0x4000)]), "combined mask any bit");
    assert!(!cond(&mut vm, "item_has_capability", vec![i(700), i(0)]));
    assert!(!cond(&mut vm, "item_has_capability", vec![i(999), i(0x1000)]));
    // property: seeded flags, low-byte type, fallback from item_type, combined mask.
    assert!(cond(&mut vm, "item_has_property", vec![i(700), i(0x1000)]));
    assert!(cond(&mut vm, "item_has_property", vec![i(700), i(8)]), "itp_type_bow in the low byte");
    assert!(!cond(&mut vm, "item_has_property", vec![i(700), i(0x2000)]));
    assert!(cond(&mut vm, "item_has_property", vec![i(700), i(0x1000 | 0x2000)]), "combined mask any bit");
    assert!(!cond(&mut vm, "item_has_property", vec![i(700), i(0)]));
    assert!(cond(&mut vm, "item_has_property", vec![i(701), i(12)]), "type-only seed answers itp_type_*");
    // Type 12 (0b1100) shares bit 8 with itp_type_bow (8): the property test is a
    // raw bitmask AND, so bit 8 matches; a bit not in 12 (itp_type_horse = 1) does not.
    assert!(cond(&mut vm, "item_has_property", vec![i(701), i(8)]), "raw bitmask shares type bit 8");
    assert!(!cond(&mut vm, "item_has_property", vec![i(701), i(1)]));
    // modifier: imod_* index -> 1 << index; 0, 42 boundaries; invalid indexes false.
    assert!(cond(&mut vm, "item_has_modifier", vec![i(700), i(0)]));
    assert!(cond(&mut vm, "item_has_modifier", vec![i(700), i(1)]));
    assert!(cond(&mut vm, "item_has_modifier", vec![i(700), i(42)]), "imod_large_bag bit 42");
    assert!(!cond(&mut vm, "item_has_modifier", vec![i(700), i(2)]));
    assert!(!cond(&mut vm, "item_has_modifier", vec![i(700), i(41)]));
    assert!(!cond(&mut vm, "item_has_modifier", vec![i(700), i(43)]));
    assert!(!cond(&mut vm, "item_has_modifier", vec![i(700), i(-1)]));
    assert!(!cond(&mut vm, "item_has_modifier", vec![i(700), i(64)]));
    assert!(!cond(&mut vm, "item_has_modifier", vec![i(700), i(1 << 42)]), "imodbit_* value is not an index");
    assert!(!cond(&mut vm, "item_has_modifier", vec![i(999), i(0)]));
    // faction: membership in sold_in; empty/duplicate/unseen lists.
    assert!(cond(&mut vm, "item_has_faction", vec![i(700), i(3)]));
    assert!(cond(&mut vm, "item_has_faction", vec![i(700), i(6)]));
    assert!(!cond(&mut vm, "item_has_faction", vec![i(700), i(9)]));
    assert!(!cond(&mut vm, "item_has_faction", vec![i(700), i(-1)]));
    assert!(!cond(&mut vm, "item_has_faction", vec![i(702), i(3)]));
    assert!(cond(&mut vm, "item_has_faction", vec![i(703), i(5)]));
    assert!(!cond(&mut vm, "item_has_faction", vec![i(999), i(3)]));
    // neg works on every condition op: true args negate to a failed condition
    // (run_ops returns false at top level), false args negate to a pass.
    let rows: &[(&str, Vec<Arg>, Vec<Arg>)] = &[
        ("item_has_capability", vec![i(700), i(0x1000)], vec![i(700), i(0x4000)]),
        ("item_has_property", vec![i(700), i(0x1000)], vec![i(700), i(0x2000)]),
        ("item_has_modifier", vec![i(700), i(1)], vec![i(700), i(2)]),
        ("item_has_faction", vec![i(700), i(3)], vec![i(700), i(9)]),
    ];
    for (condition, true_args, false_args) in rows {
        let condition = *condition;
        assert_eq!(vm.run_ops(&[op(condition, true_args.clone())]), Ok(true), "{condition} true");
        assert_eq!(vm.run_ops(&[Op::neg(condition, true_args.clone())]), Ok(false), "{condition} neg true");
        assert_eq!(vm.run_ops(&[Op::neg(condition, false_args.clone())]), Ok(true), "{condition} neg false");
        // this_or_next: an OR-chain whose first operand is true skips the
        // second operand even when that operand is false and runs the body.
        let or_true = vec![
            op("try_begin", vec![]),
            Op::or(condition, true_args.clone()),
            op(condition, false_args.clone()),
            op("assign", vec![global("or_body"), i(1)]),
            op("try_end", vec![]),
        ];
        run_ok(&mut vm, &or_true);
        assert_eq!(vm.global("or_body"), 1, "{condition} this_or_next short-circuit");
        // First false, second true: the body still runs.
        let or_second = vec![
            op("try_begin", vec![]),
            Op::or(condition, false_args.clone()),
            op(condition, true_args.clone()),
            op("assign", vec![global("or_second"), i(1)]),
            op("try_end", vec![]),
        ];
        run_ok(&mut vm, &or_second);
        assert_eq!(vm.global("or_second"), 1, "{condition} this_or_next second operand");
        // Both false: the body is skipped.
        let or_false = vec![
            op("try_begin", vec![]),
            Op::or(condition, false_args.clone()),
            op(condition, false_args.clone()),
            op("assign", vec![global("or_skipped"), i(1)]),
            op("try_end", vec![]),
        ];
        run_ok(&mut vm, &or_false);
        assert_eq!(vm.global("or_skipped"), 0, "{condition} this_or_next both false");
    }
}

// ---- errors: destination, arity, statement flags -------------------------------------

#[test]
fn getters_reject_bad_destination_and_wrong_arity_for_every_op() {
    for getter in GETTER_OPS {
        let mut vm = Vm::new();
        // Bad destination: a literal, a string register name, and a register past reg127.
        for bad in [i(1), name("s1"), Arg::Text("@dst".into())] {
            assert!(
                matches!(
                    vm.run_ops(&[op(getter, vec![bad, i(ITEM)])]),
                    Err(SimError::BadTarget { ref op, .. }) if op == getter
                ),
                "{getter} refuses non-writable destination"
            );
        }
        assert_eq!(
            vm.run_ops(&[op(getter, vec![Arg::Reg(200), i(ITEM)])]),
            Err(SimError::BadTarget { op: (*getter).to_owned(), arg: "reg200".into() }),
            "{getter} refuses reg200"
        );
        // Wrong arity: too few, too many.
        assert_eq!(
            vm.run_ops(&[op(getter, vec![i(0)])]),
            Err(SimError::BadArity { op: (*getter).to_owned(), expected: "2".into(), got: 1 }),
            "{getter} too few args"
        );
        assert_eq!(
            vm.run_ops(&[op(getter, vec![Arg::Reg(0), i(ITEM), i(0)])]),
            Err(SimError::BadArity { op: (*getter).to_owned(), expected: "2".into(), got: 3 }),
            "{getter} too many args"
        );
        // Reading a register past reg127 in the item operand is also refused.
        assert_eq!(
            vm.run_ops(&[op(getter, vec![Arg::Reg(0), Arg::Reg(128)])]),
            Err(SimError::BadTarget { op: (*getter).to_owned(), arg: "reg128".into() }),
            "{getter} refuses reg128 item operand"
        );
    }
    // Every writable destination form works: local, global, reg and named reg.
    let mut vm = Vm::with_seed(Seed::new().item_value(ITEM, 77));
    run_ok(
        &mut vm,
        &[
            op("item_get_value", vec![local("v"), i(ITEM)]),
            op("assign", vec![Arg::Reg(1), local("v")]),
            op("item_get_value", vec![global("g"), i(ITEM)]),
            op("item_get_value", vec![Arg::Reg(3), i(ITEM)]),
            op("item_get_value", vec![name("reg4"), i(ITEM)]),
        ],
    );
    assert_eq!((vm.regs[1], vm.global("g"), vm.regs[3], vm.regs[4]), (77, 77, 77, 77));
    // Condition ops enforce arity too.
    for condition in CONDITION_OPS {
        let mut vm = Vm::new();
        assert_eq!(
            vm.run_ops(&[op(condition, vec![i(ITEM)])]),
            Err(SimError::BadArity { op: (*condition).to_owned(), expected: "2".into(), got: 1 }),
            "{condition} too few args"
        );
        assert_eq!(
            vm.run_ops(&[op(condition, vec![i(ITEM), i(0), i(0)])]),
            Err(SimError::BadArity { op: (*condition).to_owned(), expected: "2".into(), got: 3 }),
            "{condition} too many args"
        );
    }
}

#[test]
fn neg_and_this_or_next_are_refused_on_every_item_get_statement_op() {
    assert_eq!(GETTER_OPS.len(), 24);
    for getter in GETTER_OPS {
        let mut vm = Vm::new();
        assert_eq!(
            vm.run_ops(&[Op::neg(*getter, driver_args(getter))]),
            Err(SimError::BadTarget { op: (*getter).to_owned(), arg: "neg".into() }),
            "{getter} refuses neg"
        );
        let mut vm = Vm::new();
        assert_eq!(
            vm.run_ops(&[Op::or(*getter, driver_args(getter))]),
            Err(SimError::BadTarget { op: (*getter).to_owned(), arg: "this_or_next".into() }),
            "{getter} refuses this_or_next"
        );
    }
}

// ---- driver, arity table & coverage cross-checks -------------------------------------

#[test]
fn driver_runs_every_v06_item_op_and_classes_cover_them() {
    assert_eq!(NEW_OPS.len(), 28);
    assert_eq!(GETTER_OPS.len(), 24);
    assert_eq!(CONDITION_OPS.len(), 4);
    assert_eq!(ARITIES.len(), 28);
    for name in NEW_OPS {
        assert!(ARITIES.iter().any(|(n, arity)| n == name && *arity == 2), "{name} arity row");
    }
    let mut classified: BTreeSet<&str> = BTreeSet::new();
    let mut item_class: Option<&[&str]> = None;
    for (label, ops) in op_classes() {
        if *label == "item_records" {
            item_class = Some(ops);
            assert_eq!(ops.len(), 28, "item_records class size");
        }
        classified.extend(ops.iter().copied());
    }
    let item_class = item_class.expect("item_records class exists");
    let class_set: BTreeSet<&str> = item_class.iter().copied().collect();
    let new_set: BTreeSet<&str> = NEW_OPS.iter().copied().collect();
    assert_eq!(class_set, new_set, "item_records class == SIM_EKSIK §8 list");
    assert_eq!(op_classes().len(), 35, "35 classes");
    assert_eq!(classified.len(), 1061, "the 35 classes classify 1061 names");
    assert_eq!(supported_ops().len(), 1062, "1058 kit natives + 3 aliases + 1 sim-only");
    assert_eq!(sim_only_ops(), &["str_store_result_string"]);
    let mut vm = Vm::with_seed(rich_seed());
    for name in NEW_OPS {
        assert!(supported_ops().contains(name), "{name} is in supported_ops()");
        assert!(classified.contains(name), "{name} is classified for uw sim --list");
        let result = vm.run_ops(&[op(name, driver_args(name))]);
        assert_eq!(result, Ok(true), "{name} driver call: {result:?}");
    }
    // The last getter in NEW_OPS order is item_get_weight (default x1: 6/4 -> 1);
    // the four trailing conditions do not write reg0.
    assert_eq!(vm.regs[0], 1, "last getter wrote item_get_weight into reg0");
}

#[test]
fn every_kit_item_native_is_supported_and_no_inventory_prefix_exists() {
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
    let kit_item: Vec<&String> = kit_natives.iter().filter(|n| n.starts_with("item_")).collect();
    assert_eq!(kit_item.len(), 32, "kit has 32 item_* natives");
    let missing_item: Vec<&&String> =
        kit_item.iter().filter(|n| !supported_ops().contains(&n.as_str())).collect();
    assert!(missing_item.is_empty(), "unsupported item_* kit natives remain: {missing_item:?}");
    assert_eq!(kit_natives.iter().filter(|n| n.starts_with("inventory_")).count(), 0);
    for n in NEW_OPS {
        assert!(kit_natives.iter().any(|k| k == n), "{n} is a kit native (not sim-only)");
    }
    let kit_set: BTreeSet<&str> = kit_natives.iter().map(String::as_str).collect();
    let kit_supported = supported_ops().iter().filter(|n| kit_set.contains(**n)).count();
    assert_eq!(kit_supported, 1058, "1058 callable kit natives supported");
    assert_eq!(kit_natives.len() - kit_supported, 2, "only the neg/this_or_next prefix flags stay unlisted as callable ops");
    assert_eq!(sim_only_ops(), &["str_store_result_string"]);
}

#[test]
fn new_ops_match_sim_eksik_section_8_exactly() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/bilgi/SIM_EKSIK.md");
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let section = text
        .split_once("## 8. V06")
        .and_then(|(_, rest)| rest.split_once("\n## 9."))
        .map(|(sec, _)| sec)
        .expect("SIM_EKSIK section 8");
    assert!(section.contains("28 eksik / 32 toplam"), "section 8 header states 28 missing / 32 total");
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
    assert_eq!(listed.len(), 28, "SIM_EKSIK §8 lists 28 missing ops");
    assert_eq!(listed, ours, "the implemented V06 list equals SIM_EKSIK §8");
}

#[test]
fn item_stats_packed_round_trip_matches_header_items_bits() {
    // Shield-like record: hit points set, swing/thrust damage zero, so the
    // kit's hit-points (shift 40, width 16) and swing-damage (shift 50) overlap
    // is not exercised; every other field takes a distinct value.
    let packed: u128 = 0x12
        | (0x34 << 8)
        | (0x56 << 16)
        | (6 << 24)
        | (0x78 << 32)
        | (0x1e0 << 40)
        | (0x33 << 60)
        | (2 << 68)
        | (0x155 << 70)
        | (0x67 << 80)
        | (0x2aa << 90)
        | (0x55 << 100)
        | (0x66 << 110);
    let stats = ItemStats::from_packed(packed);
    assert_eq!(stats.head_armor, 0x12);
    assert_eq!(stats.body_armor, 0x34);
    assert_eq!(stats.leg_armor, 0x56);
    assert_eq!(stats.weight_quarters, 6);
    assert_eq!(stats.difficulty, 0x78);
    assert_eq!(stats.hit_points, 480);
    assert_eq!(stats.swing_damage, 0);
    assert_eq!(stats.swing_damage_type, 0);
    assert_eq!(stats.thrust_damage, 0x33);
    assert_eq!(stats.thrust_damage_type, 2);
    assert_eq!(stats.weapon_length, 0x155);
    assert_eq!(stats.speed_rating, 0x67);
    assert_eq!(stats.shoot_speed, 0x2aa);
    assert_eq!(stats.max_ammo, 0x55);
    assert_eq!(stats.abundance, 0x66);
    assert_eq!(stats.to_packed(), packed);
    assert_eq!(ItemStats::default().to_packed(), 0);
    // Kit quirk: a weapon's swing damage starts at bit 50, inside the 16-bit
    // hit-points window (header_items.py:143,147,201-202,241-242), so the
    // kit's own get_hit_points reads `(swing & 0x3f) << 10` for it (e.g.
    // practice_sword -> 22528; no_item swing 16 -> 16384 in item_kinds1.txt).
    let weapon = ItemStats::from_packed((0x2a << 50) | (1 << 58));
    assert_eq!((weapon.swing_damage, weapon.swing_damage_type), (0x2a, 1));
    assert_eq!(weapon.hit_points, (0x2a & 0x3f) << 10);
    assert_eq!(weapon.to_packed(), (0x2a << 50) | (1 << 58));
    // to_packed masks each part to its field width.
    let wide = ItemStats {
        head_armor: 0x1ff,
        body_armor: 0x100,
        leg_armor: 300,
        weight_quarters: 0x104,
        difficulty: 260,
        hit_points: 0x1_0000,
        swing_damage: 300,
        swing_damage_type: 7,
        thrust_damage: 260,
        thrust_damage_type: 5,
        weapon_length: 1024 + 7,
        speed_rating: 300,
        shoot_speed: 1024 + 9,
        max_ammo: 260,
        abundance: 300,
    };
    let round = ItemStats::from_packed(wide.to_packed());
    assert_eq!(round.head_armor, 255);
    assert_eq!(round.body_armor, 0);
    // swing_damage 300 masks to 44 (0x2c); its low 6 bits sit inside the
    // 16-bit hit-points window at shift 40, so hit_points reads 44 << 10.
    assert_eq!(round.hit_points, (44 & 0x3f) << 10);
    assert_eq!(round.swing_damage, 44);
    assert_eq!(round.swing_damage_type, 3);
    assert_eq!(round.thrust_damage_type, 1);
    assert_eq!(round.weapon_length, 7);
    assert_eq!(round.shoot_speed, 9);
    assert_eq!(round.abundance, 44);
}
