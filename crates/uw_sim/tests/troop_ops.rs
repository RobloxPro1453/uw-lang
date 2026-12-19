//! V03: the 43 `troop_*` kit operations added for troop state, inventory,
//! traits, upgrades, face keys, joining and looting.
//!
//! Every operation has normal, boundary and error-path coverage; the driver
//! table at the bottom runs each of the 43 names once, pins the 43 names from
//! `docs/bilgi/SIM_EKSIK.md` §5, and cross-checks `supported_ops()` against
//! every `troop_*` native in `kit-meta/easy/ops.json` (53/53). Rules that the
//! kit does not settle are marked "guess" in `ops.rs` and in the comments here.

#![allow(clippy::field_reassign_with_default)]

use std::collections::BTreeSet;

use uw_sim::{
    op_classes, sim_only_ops, supported_ops, Arg, Op, PartyStack, Seed, SimError, TroopInventorySlot,
    TroopState, Vm, TF_GUARANTEE_HORSE, TF_GUARANTEE_RANGED, TF_MOUNTED, TROOP_EQUIPMENT_SLOTS,
    TROOP_INVENTORY_CAPACITY, TROOP_MAX_INVENTORY_ITEMS,
};

mod common;
use common::{global, guarded, name, op, sreg};

const NEW_OPS: &[&str] = &[
    "troop_add_items",
    "troop_add_merchandise",
    "troop_add_merchandise_with_faction",
    "troop_add_proficiency_points",
    "troop_clear_inventory",
    "troop_ensure_inventory_space",
    "troop_equip_items",
    "troop_get_class",
    "troop_get_inventory_capacity",
    "troop_get_inventory_slot",
    "troop_get_inventory_slot_modifier",
    "troop_get_type",
    "troop_get_upgrade_troop",
    "troop_get_xp",
    "troop_has_item_equipped",
    "troop_inventory_slot_get_item_amount",
    "troop_inventory_slot_get_item_max_amount",
    "troop_inventory_slot_set_item_amount",
    "troop_is_guarantee_horse",
    "troop_is_guarantee_ranged",
    "troop_is_mounted",
    "troop_is_wounded",
    "troop_join",
    "troop_join_as_prisoner",
    "troop_loot_troop",
    "troop_raise_attribute",
    "troop_raise_proficiency",
    "troop_raise_proficiency_linear",
    "troop_raise_skill",
    "troop_remove_item",
    "troop_remove_items",
    "troop_set_age",
    "troop_set_auto_equip",
    "troop_set_class",
    "troop_set_face_key_from_current_profile",
    "troop_set_face_keys",
    "troop_set_health",
    "troop_set_inventory_slot",
    "troop_set_inventory_slot_modifier",
    "troop_set_note_available",
    "troop_set_plural_name",
    "troop_set_type",
    "troop_sort_inventory",
];

const TROOP: i64 = 7;

fn slot(item: i64, modifier: i64, amount: i64, max_amount: i64) -> TroopInventorySlot {
    TroopInventorySlot { item, modifier, amount, max_amount }
}

// ---- defaults -------------------------------------------------------------------

#[test]
fn fresh_troop_reads_documented_defaults_and_creates_no_state() {
    let mut vm = Vm::new();
    let ops = vec![
        op("troop_get_class", vec![Arg::Reg(0), Arg::Int(99)]),
        op("troop_get_type", vec![Arg::Reg(1), Arg::Int(99)]),
        op("troop_get_xp", vec![Arg::Reg(2), Arg::Int(99)]),
        op("troop_get_inventory_capacity", vec![Arg::Reg(3), Arg::Int(99)]),
        op("troop_get_upgrade_troop", vec![Arg::Reg(4), Arg::Int(99), Arg::Int(0)]),
        op("troop_get_upgrade_troop", vec![Arg::Reg(5), Arg::Int(99), Arg::Int(1)]),
        op("troop_get_inventory_slot", vec![Arg::Reg(6), Arg::Int(99), Arg::Int(0)]),
        op("troop_get_inventory_slot_modifier", vec![Arg::Reg(7), Arg::Int(99), Arg::Int(0)]),
        op("troop_inventory_slot_get_item_amount", vec![Arg::Reg(8), Arg::Int(99), Arg::Int(0)]),
        op("troop_inventory_slot_get_item_max_amount", vec![Arg::Reg(9), Arg::Int(99), Arg::Int(0)]),
        op("troop_get_inventory_slot", vec![Arg::Reg(10), Arg::Int(99), Arg::Int(10)]),
        op("troop_get_inventory_slot", vec![Arg::Reg(11), Arg::Int(99), Arg::Int(-1)]),
        op("troop_get_inventory_slot", vec![Arg::Reg(12), Arg::Int(99), Arg::Int(TROOP_INVENTORY_CAPACITY)]),
        op("troop_get_inventory_slot", vec![Arg::Reg(13), Arg::Int(99), Arg::Int(9999)]),
        op("troop_get_upgrade_troop", vec![Arg::Reg(14), Arg::Int(99), Arg::Int(7)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(
        &vm.regs[0..15],
        &[0, 0, 0, 106, -1, -1, -1, 0, 0, 0, -1, -1, -1, -1, -1],
        "class/type/xp 0; capacity 106; upgrade -1; empty slots -1 item / 0 modifier & amounts"
    );
    assert!(vm.troop_states.is_empty(), "reading getters creates no state");
    assert_eq!(vm.troop_state(TROOP), TroopState::default());
    assert_eq!(vm.troop_state(TROOP).inventory_capacity, TROOP_INVENTORY_CAPACITY);
    assert_eq!(vm.troop_state(TROOP).health, 100);
    assert!(vm.troop_state(TROOP).inventory.is_empty());
}

// ---- inventory: add, read, modify, remove, clear, sort --------------------------

#[test]
fn inventory_add_items_getters_writes_and_mirror() {
    let mut vm = Vm::new();
    let ops = vec![
        // add_items puts one stack in the first free backpack slot (10)
        op("troop_add_items", vec![Arg::Int(TROOP), Arg::Int(100), Arg::Int(5)]),
        // add_item adds one copy per call; duplicates take separate slots
        op("troop_add_item", vec![Arg::Int(TROOP), Arg::Int(100), Arg::Int(3)]),
        op("troop_add_item", vec![Arg::Int(TROOP), Arg::Int(101)]),
        // non-positive number / negative item change nothing
        op("troop_add_items", vec![Arg::Int(TROOP), Arg::Int(102), Arg::Int(0)]),
        op("troop_add_items", vec![Arg::Int(TROOP), Arg::Int(102), Arg::Int(-4)]),
        op("troop_add_items", vec![Arg::Int(TROOP), Arg::Int(-1), Arg::Int(2)]),
        op("troop_add_item", vec![Arg::Int(TROOP), Arg::Int(-1)]),
        op("troop_get_inventory_slot", vec![Arg::Reg(0), Arg::Int(TROOP), Arg::Int(10)]),
        op("troop_inventory_slot_get_item_amount", vec![Arg::Reg(1), Arg::Int(TROOP), Arg::Int(10)]),
        op("troop_inventory_slot_get_item_max_amount", vec![Arg::Reg(2), Arg::Int(TROOP), Arg::Int(10)]),
        op("troop_get_inventory_slot", vec![Arg::Reg(3), Arg::Int(TROOP), Arg::Int(11)]),
        op("troop_get_inventory_slot_modifier", vec![Arg::Reg(4), Arg::Int(TROOP), Arg::Int(11)]),
        op("troop_get_inventory_slot", vec![Arg::Reg(5), Arg::Int(TROOP), Arg::Int(12)]),
        op("troop_get_inventory_slot", vec![Arg::Reg(6), Arg::Int(TROOP), Arg::Int(13)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(&vm.regs[0..7], &[100, 5, 5, 100, 3, 101, -1]);
    assert_eq!(vm.troop_items.get(&TROOP), Some(&vec![(100, 0), (100, 3), (101, 0)]));
    let st = vm.troop_state(TROOP);
    assert_eq!(st.inventory.get(&10), Some(&slot(100, 0, 5, 5)));
    assert_eq!(st.inventory.get(&11), Some(&slot(100, 3, 1, 1)));
    assert_eq!(st.inventory.get(&12), Some(&slot(101, 0, 1, 1)));
    assert!(!st.inventory.contains_key(&8), "backpack adds never take equipment slots");

    // amounts: floor at 0, empty/out-of-range slots ignored, item stays at amount 0
    let ops = vec![
        op("troop_inventory_slot_set_item_amount", vec![Arg::Int(TROOP), Arg::Int(10), Arg::Int(2)]),
        op("troop_inventory_slot_get_item_amount", vec![Arg::Reg(0), Arg::Int(TROOP), Arg::Int(10)]),
        op("troop_inventory_slot_get_item_max_amount", vec![Arg::Reg(1), Arg::Int(TROOP), Arg::Int(10)]),
        op("troop_inventory_slot_set_item_amount", vec![Arg::Int(TROOP), Arg::Int(10), Arg::Int(-5)]),
        op("troop_inventory_slot_get_item_amount", vec![Arg::Reg(2), Arg::Int(TROOP), Arg::Int(10)]),
        op("troop_get_inventory_slot", vec![Arg::Reg(3), Arg::Int(TROOP), Arg::Int(10)]),
        op("troop_inventory_slot_set_item_amount", vec![Arg::Int(TROOP), Arg::Int(40), Arg::Int(9)]),
        op("troop_inventory_slot_get_item_amount", vec![Arg::Reg(4), Arg::Int(TROOP), Arg::Int(40)]),
        op("troop_inventory_slot_set_item_amount", vec![Arg::Int(TROOP), Arg::Int(TROOP_INVENTORY_CAPACITY), Arg::Int(9)]),
        op("troop_inventory_slot_set_item_amount", vec![Arg::Int(TROOP), Arg::Int(-1), Arg::Int(9)]),
        // modifiers: occupied slot only, out-of-range / empty ignored
        op("troop_set_inventory_slot_modifier", vec![Arg::Int(TROOP), Arg::Int(11), Arg::Int(4)]),
        op("troop_get_inventory_slot_modifier", vec![Arg::Reg(5), Arg::Int(TROOP), Arg::Int(11)]),
        op("troop_set_inventory_slot_modifier", vec![Arg::Int(TROOP), Arg::Int(40), Arg::Int(9)]),
        op("troop_get_inventory_slot_modifier", vec![Arg::Reg(6), Arg::Int(TROOP), Arg::Int(40)]),
        op("troop_set_inventory_slot_modifier", vec![Arg::Int(TROOP), Arg::Int(TROOP_INVENTORY_CAPACITY), Arg::Int(9)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(&vm.regs[0..7], &[2, 5, 0, 100, 0, 4, 0]);
    assert_eq!(vm.troop_items.get(&TROOP), Some(&vec![(100, 0), (100, 4), (101, 0)]));

    // set_inventory_slot: same id keeps modifier/amount, a new id resets, negative clears,
    // equipment slots (0..10) are writable, out-of-range slots ignored
    let ops = vec![
        op("troop_set_inventory_slot", vec![Arg::Int(TROOP), Arg::Int(11), Arg::Int(100)]),
        op("troop_get_inventory_slot_modifier", vec![Arg::Reg(0), Arg::Int(TROOP), Arg::Int(11)]),
        op("troop_set_inventory_slot", vec![Arg::Int(TROOP), Arg::Int(11), Arg::Int(102)]),
        op("troop_get_inventory_slot", vec![Arg::Reg(1), Arg::Int(TROOP), Arg::Int(11)]),
        op("troop_get_inventory_slot_modifier", vec![Arg::Reg(2), Arg::Int(TROOP), Arg::Int(11)]),
        op("troop_inventory_slot_get_item_amount", vec![Arg::Reg(3), Arg::Int(TROOP), Arg::Int(11)]),
        op("troop_inventory_slot_get_item_max_amount", vec![Arg::Reg(4), Arg::Int(TROOP), Arg::Int(11)]),
        op("troop_set_inventory_slot", vec![Arg::Int(TROOP), Arg::Int(11), Arg::Int(-1)]),
        op("troop_get_inventory_slot", vec![Arg::Reg(5), Arg::Int(TROOP), Arg::Int(11)]),
        op("troop_set_inventory_slot", vec![Arg::Int(TROOP), Arg::Int(0), Arg::Int(200)]),
        op("troop_get_inventory_slot", vec![Arg::Reg(6), Arg::Int(TROOP), Arg::Int(0)]),
        op("troop_set_inventory_slot", vec![Arg::Int(TROOP), Arg::Int(-1), Arg::Int(200)]),
        op("troop_set_inventory_slot", vec![Arg::Int(TROOP), Arg::Int(TROOP_INVENTORY_CAPACITY), Arg::Int(200)]),
        op("troop_get_inventory_slot", vec![Arg::Reg(7), Arg::Int(TROOP), Arg::Int(TROOP_INVENTORY_CAPACITY)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(&vm.regs[0..8], &[4, 102, 0, 1, 1, -1, 200, -1]);
    assert_eq!(vm.troop_items.get(&TROOP), Some(&vec![(200, 0), (100, 0), (101, 0)]));
}

#[test]
fn inventory_backpack_capacity_boundary_refuses_overflow_and_reuses_freed_slot() {
    assert_eq!(TROOP_EQUIPMENT_SLOTS, 10);
    assert_eq!(TROOP_MAX_INVENTORY_ITEMS, 96);
    let mut vm = Vm::new();
    for _ in 0..TROOP_MAX_INVENTORY_ITEMS {
        assert!(vm
            .run_ops(&[op("troop_add_item", vec![Arg::Int(TROOP), Arg::Int(50)])])
            .unwrap());
    }
    let st = vm.troop_state(TROOP);
    assert_eq!(st.inventory.len(), 96, "all 96 backpack slots filled");
    assert_eq!(st.inventory.keys().next(), Some(&10));
    assert_eq!(st.inventory.keys().next_back(), Some(&105));
    assert_eq!(st.inventory_capacity, 106);

    // full backpack: add_item and add_items silently add nothing
    assert!(vm
        .run_ops(&[
            op("troop_add_item", vec![Arg::Int(TROOP), Arg::Int(51)]),
            op("troop_add_items", vec![Arg::Int(TROOP), Arg::Int(52), Arg::Int(3)]),
            op("troop_get_inventory_slot", vec![Arg::Reg(0), Arg::Int(TROOP), Arg::Int(10)]),
        ])
        .unwrap());
    assert_eq!(vm.regs[0], 50);
    assert_eq!(vm.troop_items[&TROOP].len(), 96);

    // freeing a middle slot lets the next add reuse it
    assert!(vm
        .run_ops(&[
            op("troop_set_inventory_slot", vec![Arg::Int(TROOP), Arg::Int(50), Arg::Int(-1)]),
            op("troop_add_item", vec![Arg::Int(TROOP), Arg::Int(53), Arg::Int(2)]),
            op("troop_get_inventory_slot", vec![Arg::Reg(0), Arg::Int(TROOP), Arg::Int(50)]),
            op("troop_get_inventory_slot_modifier", vec![Arg::Reg(1), Arg::Int(TROOP), Arg::Int(50)]),
        ])
        .unwrap());
    assert_eq!(&vm.regs[0..2], &[53, 2]);
    assert_eq!(vm.troop_items[&TROOP].len(), 96);

    // a seeded smaller capacity bounds both reads and writes
    let mut small = Vm::with_seed(
        Seed::new()
            .troop_inventory_capacity(TROOP, 12)
            .troop_inventory_slot(TROOP, 99, 500, 0),
    );
    assert!(small
        .run_ops(&[
            op("troop_get_inventory_slot", vec![Arg::Reg(0), Arg::Int(TROOP), Arg::Int(99)]),
            op("troop_set_inventory_slot", vec![Arg::Int(TROOP), Arg::Int(12), Arg::Int(77)]),
            op("troop_get_inventory_capacity", vec![Arg::Reg(1), Arg::Int(TROOP)]),
            op("troop_add_item", vec![Arg::Int(TROOP), Arg::Int(60)]),
            op("troop_get_inventory_slot", vec![Arg::Reg(2), Arg::Int(TROOP), Arg::Int(10)]),
            op("troop_add_item", vec![Arg::Int(TROOP), Arg::Int(61)]),
            op("troop_add_item", vec![Arg::Int(TROOP), Arg::Int(62)]),
            op("troop_get_inventory_slot", vec![Arg::Reg(3), Arg::Int(TROOP), Arg::Int(11)]),
            op("troop_get_inventory_slot", vec![Arg::Reg(4), Arg::Int(TROOP), Arg::Int(12)]),
        ])
        .unwrap());
    assert_eq!(
        &small.regs[0..5],
        &[-1, 12, 60, 61, -1],
        "slot 99 is beyond capacity 12; two backpack slots 10/11 exist; third add ignored"
    );
}

#[test]
fn remove_item_and_remove_items_remove_units_and_write_reg0_cost() {
    let mut vm = Vm::with_seed(Seed::new().item_value(100, 25).item_value(200, 7).item_value(300, 10));
    // phase A: troop_remove_item takes one unit from the first matching slot
    let ops = vec![
        op("troop_add_items", vec![Arg::Int(TROOP), Arg::Int(100), Arg::Int(3)]), // slot 10 amount 3
        op("troop_add_item", vec![Arg::Int(TROOP), Arg::Int(100)]),                // slot 11 amount 1
        op("troop_add_items", vec![Arg::Int(TROOP), Arg::Int(200), Arg::Int(2)]), // slot 12 amount 2
        op("troop_remove_item", vec![Arg::Int(TROOP), Arg::Int(100)]),
        op("troop_inventory_slot_get_item_amount", vec![Arg::Reg(0), Arg::Int(TROOP), Arg::Int(10)]),
        op("troop_remove_item", vec![Arg::Int(TROOP), Arg::Int(100)]),
        op("troop_remove_item", vec![Arg::Int(TROOP), Arg::Int(100)]),
        op("troop_get_inventory_slot", vec![Arg::Reg(1), Arg::Int(TROOP), Arg::Int(10)]),
        op("troop_get_inventory_slot", vec![Arg::Reg(2), Arg::Int(TROOP), Arg::Int(11)]),
        op("troop_get_inventory_slot", vec![Arg::Reg(3), Arg::Int(TROOP), Arg::Int(12)]),
        op("troop_remove_item", vec![Arg::Int(TROOP), Arg::Int(999)]),
        op("troop_remove_item", vec![Arg::Int(99), Arg::Int(100)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(
        &vm.regs[0..4],
        &[2, -1, 100, 200],
        "slot 10 drained (3 -> 0, removed); slot 11 still holds its single copy; slot 12 untouched"
    );

    // phase B: troop_remove_items writes cost to reg0 and drains across slots
    let ops = vec![
        op("troop_remove_items", vec![Arg::Int(TROOP), Arg::Int(100), Arg::Int(1)]),
        op("troop_get_inventory_slot", vec![Arg::Reg(4), Arg::Int(TROOP), Arg::Int(11)]),
        op("troop_remove_items", vec![Arg::Int(TROOP), Arg::Int(200), Arg::Int(5)]),
        op("troop_get_inventory_slot", vec![Arg::Reg(5), Arg::Int(TROOP), Arg::Int(12)]),
        op("troop_remove_items", vec![Arg::Int(TROOP), Arg::Int(200), Arg::Int(3)]),
        // refill: freed slot 10 is reused first, then slot 11
        op("troop_add_items", vec![Arg::Int(TROOP), Arg::Int(300), Arg::Int(4)]),
        op("troop_add_item", vec![Arg::Int(TROOP), Arg::Int(300)]),
        op("troop_remove_items", vec![Arg::Int(TROOP), Arg::Int(300), Arg::Int(3)]),
        op("troop_get_inventory_slot", vec![Arg::Reg(6), Arg::Int(TROOP), Arg::Int(10)]),
        op("troop_inventory_slot_get_item_amount", vec![Arg::Reg(7), Arg::Int(TROOP), Arg::Int(10)]),
        op("troop_remove_items", vec![Arg::Int(TROOP), Arg::Int(300), Arg::Int(5)]),
        op("troop_get_inventory_slot", vec![Arg::Reg(8), Arg::Int(TROOP), Arg::Int(10)]),
        op("troop_get_inventory_slot", vec![Arg::Reg(9), Arg::Int(TROOP), Arg::Int(11)]),
        op("troop_remove_items", vec![Arg::Int(TROOP), Arg::Int(100), Arg::Int(0)]),
        op("troop_remove_items", vec![Arg::Int(TROOP), Arg::Int(100), Arg::Int(-2)]),
    ];
    assert!(vm.run_ops(&ops[0..4]).unwrap());
    assert_eq!(&vm.regs[4..6], &[-1, -1]);
    assert_eq!(vm.regs[0], 14, "remove_items(200, 5) removed only 2 units: cost 2 * 7");
    assert!(vm.run_ops(&ops[4..]).unwrap());
    assert_eq!(
        &vm.regs[6..10],
        &[300, 1, -1, -1],
        "slot 10 kept 1 unit after taking 3; the next call emptied slots 10 and 11"
    );
    assert_eq!(vm.regs[0], 0, "remove_items with number <= 0 removes nothing and writes cost 0");
    assert_eq!(vm.troop_items.get(&TROOP), None, "all items were drained");

    // intermediate reg0 checks: single-slot cost 1 * 25, then zero on nothing left
    let mut vm2 = Vm::with_seed(Seed::new().item_value(100, 25));
    assert!(vm2
        .run_ops(&[
            op("troop_add_item", vec![Arg::Int(TROOP), Arg::Int(100)]),
            op("troop_remove_items", vec![Arg::Int(TROOP), Arg::Int(100), Arg::Int(1)]),
        ])
        .unwrap());
    assert_eq!(vm2.regs[0], 25);
    assert!(vm2
        .run_ops(&[op("troop_remove_items", vec![Arg::Int(TROOP), Arg::Int(100), Arg::Int(1)])])
        .unwrap());
    assert_eq!(vm2.regs[0], 0, "asking again writes 0 to reg0");
}

#[test]
fn clear_inventory_and_sort_inventory_compact_both_regions() {
    let mut vm = Vm::with_seed(
        Seed::new()
            .troop_inventory_slot(TROOP, 8, 12, 0)
            .troop_inventory_slot(TROOP, 0, 10, 0)
            .troop_inventory_slot(TROOP, 3, 11, 0)
            .troop_inventory_slot(TROOP, 40, 22, 0)
            .troop_inventory_slot(TROOP, 15, 21, 3)
            .troop_inventory_slot(TROOP, 12, 20, 1),
    );
    vm.troop_state_mut(TROOP).inventory.get_mut(&15).unwrap().amount = 9;
    assert!(vm.run_ops(&[op("troop_sort_inventory", vec![Arg::Int(TROOP)])]).unwrap());
    assert_eq!(vm.troop_sort_calls, vec![TROOP]);
    let st = vm.troop_state(TROOP);
    // equipment: 0,3,8 -> 0,1,2 ; backpack: 12,15,40 -> 10,11,12 ; relative order kept
    assert_eq!(st.inventory.get(&0), Some(&slot(10, 0, 1, 1)));
    assert_eq!(st.inventory.get(&1), Some(&slot(11, 0, 1, 1)));
    assert_eq!(st.inventory.get(&2), Some(&slot(12, 0, 1, 1)));
    assert_eq!(st.inventory.get(&10), Some(&slot(20, 1, 1, 1)));
    assert_eq!(st.inventory.get(&11), Some(&TroopInventorySlot { item: 21, modifier: 3, amount: 9, max_amount: 1 }));
    assert_eq!(st.inventory.get(&12), Some(&slot(22, 0, 1, 1)));
    assert_eq!(st.inventory.len(), 6);
    assert!(!st.inventory.contains_key(&8) && !st.inventory.contains_key(&15) && !st.inventory.contains_key(&40));
    assert_eq!(vm.troop_items.get(&TROOP), Some(&vec![(10, 0), (11, 0), (12, 0), (20, 1), (21, 3), (22, 0)]));

    // clearing removes every slot and the mirror entry; capacity stays
    assert!(vm.run_ops(&[op("troop_clear_inventory", vec![Arg::Int(TROOP)])]).unwrap());
    let st = vm.troop_state(TROOP);
    assert!(st.inventory.is_empty());
    assert_eq!(st.inventory_capacity, TROOP_INVENTORY_CAPACITY);
    assert_eq!(vm.troop_items.get(&TROOP), None);

    // unseen troops: sort records the call, clear is a no-op
    assert!(vm
        .run_ops(&[
            op("troop_sort_inventory", vec![Arg::Int(99)]),
            op("troop_clear_inventory", vec![Arg::Int(98)]),
        ])
        .unwrap());
    assert_eq!(vm.troop_sort_calls, vec![TROOP, 99]);
    assert!(!vm.troop_states.contains_key(&99) && !vm.troop_states.contains_key(&98));
}

#[test]
fn ensure_inventory_space_grows_capacity_only_when_short() {
    let mut vm = Vm::with_seed(Seed::new().troop_inventory_capacity(TROOP, 20));
    let mut ops = vec![op("troop_get_inventory_capacity", vec![Arg::Reg(0), Arg::Int(TROOP)])];
    for _ in 0..5 {
        ops.push(op("troop_add_item", vec![Arg::Int(TROOP), Arg::Int(50)]));
    }
    ops.extend([
        // used 5, capacity 20 -> 15 free; asking 10 stays 20
        op("troop_ensure_inventory_space", vec![Arg::Int(TROOP), Arg::Int(10)]),
        op("troop_get_inventory_capacity", vec![Arg::Reg(1), Arg::Int(TROOP)]),
        // asking 20 grows to occupied 5 + 20 = 25
        op("troop_ensure_inventory_space", vec![Arg::Int(TROOP), Arg::Int(20)]),
        op("troop_get_inventory_capacity", vec![Arg::Reg(2), Arg::Int(TROOP)]),
        // zero / negative values never shrink
        op("troop_ensure_inventory_space", vec![Arg::Int(TROOP), Arg::Int(0)]),
        op("troop_ensure_inventory_space", vec![Arg::Int(TROOP), Arg::Int(-7)]),
        op("troop_get_inventory_capacity", vec![Arg::Reg(3), Arg::Int(TROOP)]),
        // unseen troop: 0 used, asking 200 grows default 106 to 200
        op("troop_ensure_inventory_space", vec![Arg::Int(99), Arg::Int(200)]),
        op("troop_get_inventory_capacity", vec![Arg::Reg(4), Arg::Int(99)]),
    ]);
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(&vm.regs[0..5], &[20, 20, 25, 25, 200]);
    assert_eq!(
        vm.troop_ensure_inventory_space_calls,
        vec![(TROOP, 10), (TROOP, 20), (TROOP, 0), (TROOP, -7), (99, 200)]
    );

    // exact boundary: 10 free, ask 10 -> unchanged; ask 11 -> grows
    let mut exact = Vm::with_seed(Seed::new().troop_inventory_capacity(TROOP, 15));
    let mut ops = Vec::new();
    for _ in 0..5 {
        ops.push(op("troop_add_item", vec![Arg::Int(TROOP), Arg::Int(50)]));
    }
    ops.extend([
        op("troop_ensure_inventory_space", vec![Arg::Int(TROOP), Arg::Int(10)]),
        op("troop_get_inventory_capacity", vec![Arg::Reg(0), Arg::Int(TROOP)]),
        op("troop_ensure_inventory_space", vec![Arg::Int(TROOP), Arg::Int(11)]),
        op("troop_get_inventory_capacity", vec![Arg::Reg(1), Arg::Int(TROOP)]),
    ]);
    assert!(exact.run_ops(&ops).unwrap());
    assert_eq!(&exact.regs[0..2], &[15, 16]);
}

#[test]
fn merchandise_equip_and_face_profile_ops_record_dispatch() {
    let mut vm = Vm::new();
    let ops = vec![
        op("troop_add_merchandise", vec![Arg::Int(TROOP), Arg::Int(6), Arg::Int(30)]),
        op("troop_add_merchandise_with_faction", vec![Arg::Int(TROOP), Arg::Int(2), Arg::Int(6), Arg::Int(16)]),
        op("troop_equip_items", vec![Arg::Int(TROOP)]),
        op("troop_equip_items", vec![Arg::Int(8)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.troop_merchandise_adds, vec![(TROOP, 6, 30)]);
    assert_eq!(vm.troop_merchandise_faction_adds, vec![(TROOP, 2, 6, 16)]);
    assert_eq!(vm.troop_equip_calls, vec![TROOP, 8]);
    assert!(!vm.troop_states.contains_key(&TROOP), "dispatch-only ops synthesize no inventory");
    assert!(vm.troop_items.is_empty());
}

// ---- traits & conditions -------------------------------------------------------

#[test]
fn trait_scalars_record_literal_values_and_health_clamps() {
    let mut vm = Vm::new();
    let ops = vec![
        op("troop_set_class", vec![Arg::Int(TROOP), Arg::Int(4)]),
        op("troop_get_class", vec![Arg::Reg(0), Arg::Int(TROOP)]),
        op("troop_set_class", vec![Arg::Int(TROOP), Arg::Int(-3)]),
        op("troop_get_class", vec![Arg::Reg(1), Arg::Int(TROOP)]),
        op("troop_set_type", vec![Arg::Int(TROOP), Arg::Int(1)]),
        op("troop_get_type", vec![Arg::Reg(2), Arg::Int(TROOP)]),
        op("troop_set_type", vec![Arg::Int(TROOP), Arg::Int(2)]),
        op("troop_get_type", vec![Arg::Reg(3), Arg::Int(TROOP)]),
        op("troop_set_age", vec![Arg::Int(TROOP), Arg::Int(35)]),
        op("troop_set_auto_equip", vec![Arg::Int(TROOP), Arg::Int(1)]),
        op("troop_set_note_available", vec![Arg::Int(TROOP), Arg::Int(5)]),
        op("troop_set_health", vec![Arg::Int(TROOP), Arg::Int(37)]),
        op("troop_set_health", vec![Arg::Int(TROOP), Arg::Int(-5)]),
        op("troop_set_health", vec![Arg::Int(TROOP), Arg::Int(150)]),
        op("troop_set_health", vec![Arg::Int(TROOP), Arg::Int(73)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(&vm.regs[0..4], &[4, -3, 1, 2]);
    let st = vm.troop_state(TROOP);
    assert_eq!((st.class, st.gender, st.age_slider, st.health), (-3, 2, 35, 73));
    assert!(st.auto_equip && st.note_available);

    // clamp boundaries and toggles
    let mut seen_health = Vec::new();
    for (v, expected) in [(0, 0), (100, 100), (-1, 0), (101, 100)] {
        assert!(vm.run_ops(&[op("troop_set_health", vec![Arg::Int(TROOP), Arg::Int(v)])]).unwrap());
        seen_health.push(vm.troop_state(TROOP).health);
        assert_eq!(vm.troop_state(TROOP).health, expected);
    }
    assert_eq!(seen_health, vec![0, 100, 0, 100]);
    assert!(vm
        .run_ops(&[
            op("troop_set_auto_equip", vec![Arg::Int(TROOP), Arg::Int(0)]),
            op("troop_set_note_available", vec![Arg::Int(TROOP), Arg::Int(0)]),
        ])
        .unwrap());
    let st = vm.troop_state(TROOP);
    assert!(!st.auto_equip && !st.note_available);
    assert!(vm
        .run_ops(&[
            op("troop_set_auto_equip", vec![Arg::Int(TROOP), Arg::Int(-2)]),
            op("troop_set_note_available", vec![Arg::Int(TROOP), Arg::Int(-2)]),
            op("troop_set_age", vec![Arg::Int(TROOP), Arg::Int(150)]),
        ])
        .unwrap());
    let st = vm.troop_state(TROOP);
    assert!(st.auto_equip && st.note_available, "any non-zero value is true");
    assert_eq!(st.age_slider, 150, "age slider recorded literally (kit only instructs 0..100)");

    // unseen troops read neutral defaults
    let mut plain = Vm::new();
    assert!(plain
        .run_ops(&[
            op("troop_get_class", vec![Arg::Reg(0), Arg::Int(99)]),
            op("troop_get_type", vec![Arg::Reg(1), Arg::Int(99)]),
        ])
        .unwrap());
    assert_eq!(&plain.regs[0..2], &[0, 0]);
    assert!(plain.troop_states.is_empty());
}

#[test]
fn wounded_condition_is_hero_only_and_respects_health() {
    let mut vm = Vm::with_seed(
        Seed::new()
            .hero_troop(1)
            .troop_health(1, 100)
            .hero_troop(2)
            .troop_health(2, 1)
            .hero_troop(3)
            .troop_health(3, 0)
            .troop_health(4, 0),
    );
    let mut ops = guarded(op("troop_is_wounded", vec![Arg::Int(1)]), "h1_wounded");
    ops.extend(guarded(op("troop_is_wounded", vec![Arg::Int(2)]), "h2_wounded"));
    ops.extend(guarded(op("troop_is_wounded", vec![Arg::Int(3)]), "h3_wounded"));
    ops.extend(guarded(op("troop_is_wounded", vec![Arg::Int(4)]), "h4_wounded"));
    ops.extend(guarded(op("troop_is_wounded", vec![Arg::Int(99)]), "unseen_wounded"));
    ops.extend(guarded(Op::neg("troop_is_wounded", vec![Arg::Int(1)]), "h1_not_wounded"));
    // this_or_next OR-chain: healthy hero is not wounded, then wounded hero 3 is
    ops.extend([
        op("try_begin", vec![]),
        Op::or("troop_is_wounded", vec![Arg::Int(1)]),
        op("troop_is_wounded", vec![Arg::Int(3)]),
        op("assign", vec![global("or_chain"), Arg::Int(1)]),
        op("try_end", vec![]),
    ]);
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(
        (
            vm.global("h1_wounded"),
            vm.global("h2_wounded"),
            vm.global("h3_wounded"),
            vm.global("h4_wounded"),
            vm.global("unseen_wounded"),
            vm.global("h1_not_wounded"),
            vm.global("or_chain"),
        ),
        (0, 0, 1, 0, 0, 1, 1),
        "only hero with health <= 0 is wounded; non-hero stays false"
    );

    // ops drive the same state: set_health 0 wounds a hero, 100 heals
    let mut vm = Vm::with_seed(Seed::new().hero_troop(5));
    assert!(vm
        .run_ops(&[
            op("troop_set_health", vec![Arg::Int(5), Arg::Int(0)]),
            op("troop_is_wounded", vec![Arg::Int(5)]),
            op("troop_set_health", vec![Arg::Int(5), Arg::Int(100)]),
            Op::neg("troop_is_wounded", vec![Arg::Int(5)]),
        ])
        .unwrap());
}

#[test]
fn mounted_and_guarantee_conditions_use_seeded_flags_and_condition_flags() {
    let mut vm = Vm::with_seed(
        Seed::new()
            .troop_flags(1, TF_MOUNTED | TF_GUARANTEE_RANGED)
            .troop_flags(2, TF_GUARANTEE_HORSE)
            .troop_flags(3, TF_MOUNTED | TF_GUARANTEE_RANGED | TF_GUARANTEE_HORSE),
    );
    let mut ops = Vec::new();
    for (i, troop) in [1, 2, 3, 4].iter().enumerate() {
        ops.extend(guarded(op("troop_is_mounted", vec![Arg::Int(*troop)]), &format!("m{i}")));
        ops.extend(guarded(op("troop_is_guarantee_ranged", vec![Arg::Int(*troop)]), &format!("r{i}")));
        ops.extend(guarded(op("troop_is_guarantee_horse", vec![Arg::Int(*troop)]), &format!("h{i}")));
    }
    ops.extend(guarded(Op::neg("troop_is_mounted", vec![Arg::Int(2)]), "not_m2"));
    // OR-chain: troop 2 is not mounted, but it does guarantee a horse
    ops.extend([
        op("try_begin", vec![]),
        Op::or("troop_is_mounted", vec![Arg::Int(2)]),
        op("troop_is_guarantee_horse", vec![Arg::Int(2)]),
        op("assign", vec![global("or_chain"), Arg::Int(1)]),
        op("try_end", vec![]),
    ]);
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(
        [
            vm.global("m0"), vm.global("r0"), vm.global("h0"),
            vm.global("m1"), vm.global("r1"), vm.global("h1"),
            vm.global("m2"), vm.global("r2"), vm.global("h2"),
            vm.global("m3"), vm.global("r3"), vm.global("h3"),
            vm.global("not_m2"), vm.global("or_chain"),
        ],
        [1, 1, 0, 0, 0, 1, 1, 1, 1, 0, 0, 0, 1, 1],
        "mounted = tf_mounted; ranged = tf_guarantee_ranged; horse = tf_guarantee_horse"
    );
    // an unseen troop never matches any flag
    assert!(vm
        .run_ops(&[
            Op::neg("troop_is_mounted", vec![Arg::Int(4)]),
            Op::neg("troop_is_guarantee_ranged", vec![Arg::Int(4)]),
            Op::neg("troop_is_guarantee_horse", vec![Arg::Int(4)]),
        ])
        .unwrap());
}

#[test]
fn has_item_equipped_reads_only_equipment_slots() {
    let mut vm = Vm::with_seed(
        Seed::new()
            .troop_inventory_slot(TROOP, 0, 10, 0)
            .troop_inventory_slot(TROOP, 4, 11, 0)
            .troop_inventory_slot(TROOP, 8, 12, 0)
            .troop_inventory_slot(TROOP, 9, 13, 0)
            .troop_inventory_slot(TROOP, 10, 14, 0),
    );
    let mut ops = guarded(op("troop_has_item_equipped", vec![Arg::Int(TROOP), Arg::Int(10)]), "eq_weapon");
    ops.extend(guarded(op("troop_has_item_equipped", vec![Arg::Int(TROOP), Arg::Int(11)]), "eq_head"));
    ops.extend(guarded(op("troop_has_item_equipped", vec![Arg::Int(TROOP), Arg::Int(12)]), "eq_horse"));
    ops.extend(guarded(op("troop_has_item_equipped", vec![Arg::Int(TROOP), Arg::Int(13)]), "eq_food"));
    ops.extend(guarded(op("troop_has_item_equipped", vec![Arg::Int(TROOP), Arg::Int(14)]), "eq_backpack"));
    ops.extend(guarded(op("troop_has_item_equipped", vec![Arg::Int(TROOP), Arg::Int(999)]), "eq_missing"));
    ops.extend(guarded(op("troop_has_item_equipped", vec![Arg::Int(99), Arg::Int(10)]), "eq_unseen"));
    ops.extend(guarded(
        Op::neg("troop_has_item_equipped", vec![Arg::Int(TROOP), Arg::Int(14)]),
        "not_eq_backpack",
    ));
    ops.extend([
        op("try_begin", vec![]),
        Op::or("troop_has_item_equipped", vec![Arg::Int(TROOP), Arg::Int(999)]),
        op("troop_has_item_equipped", vec![Arg::Int(TROOP), Arg::Int(12)]),
        op("assign", vec![global("or_chain"), Arg::Int(1)]),
        op("try_end", vec![]),
    ]);
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(
        (
            vm.global("eq_weapon"),
            vm.global("eq_head"),
            vm.global("eq_horse"),
            vm.global("eq_food"),
            vm.global("eq_backpack"),
            vm.global("eq_missing"),
            vm.global("eq_unseen"),
            vm.global("not_eq_backpack"),
            vm.global("or_chain"),
        ),
        (1, 1, 1, 1, 0, 0, 0, 1, 1),
        "equipment slots 0..10 (ek_*) count; backpack slots do not (guess on ek_food)"
    );

    // clearing slot 8 removes the equipped horse; writing slot 5 makes the item equipped
    let mut vm2 = Vm::with_seed(Seed::new().troop_inventory_slot(TROOP, 8, 12, 0));
    assert!(vm2
        .run_ops(&[
            op("troop_set_inventory_slot", vec![Arg::Int(TROOP), Arg::Int(8), Arg::Int(-1)]),
            Op::neg("troop_has_item_equipped", vec![Arg::Int(TROOP), Arg::Int(12)]),
            op("troop_set_inventory_slot", vec![Arg::Int(TROOP), Arg::Int(5), Arg::Int(15)]),
            op("troop_has_item_equipped", vec![Arg::Int(TROOP), Arg::Int(15)]),
        ])
        .unwrap());
}

// ---- upgrades, xp, raises, names, face keys, joins, loot ---------------------

#[test]
fn seeded_upgrades_and_xp_read_back() {
    let mut vm = Vm::with_seed(
        Seed::new()
            .troop_upgrade(TROOP, 0, 43)
            .troop_upgrade(TROOP, 1, 44)
            .troop_upgrade(8, 1, 50)
            .troop_upgrade(TROOP, 5, 99)
            .troop_xp(TROOP, 750),
    );
    let ops = vec![
        op("troop_get_upgrade_troop", vec![Arg::Reg(0), Arg::Int(TROOP), Arg::Int(0)]),
        op("troop_get_upgrade_troop", vec![Arg::Reg(1), Arg::Int(TROOP), Arg::Int(1)]),
        op("troop_get_upgrade_troop", vec![Arg::Reg(2), Arg::Int(TROOP), Arg::Int(2)]),
        op("troop_get_upgrade_troop", vec![Arg::Reg(3), Arg::Int(TROOP), Arg::Int(-1)]),
        op("troop_get_upgrade_troop", vec![Arg::Reg(4), Arg::Int(TROOP), Arg::Int(5)]),
        op("troop_get_upgrade_troop", vec![Arg::Reg(5), Arg::Int(8), Arg::Int(0)]),
        op("troop_get_upgrade_troop", vec![Arg::Reg(6), Arg::Int(8), Arg::Int(1)]),
        op("troop_get_upgrade_troop", vec![Arg::Reg(7), Arg::Int(99), Arg::Int(0)]),
        op("troop_get_xp", vec![Arg::Reg(8), Arg::Int(TROOP)]),
        op("troop_get_xp", vec![Arg::Reg(9), Arg::Int(99)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(&vm.regs[0..10], &[43, 44, -1, -1, -1, -1, 50, -1, 750, 0]);
    assert!(vm.troop_states.contains_key(&TROOP), "seeded state exists");
}

#[test]
fn raise_ops_accumulate_in_separate_maps_and_points_wrap() {
    let mut vm = Vm::new();
    let ops = vec![
        op("troop_raise_attribute", vec![Arg::Int(TROOP), Arg::Int(0), Arg::Int(5)]),
        op("troop_raise_attribute", vec![Arg::Int(TROOP), Arg::Int(0), Arg::Int(-2)]),
        op("troop_raise_attribute", vec![Arg::Int(TROOP), Arg::Int(3), Arg::Int(1)]),
        op("troop_raise_skill", vec![Arg::Int(TROOP), Arg::Int(5), Arg::Int(3)]),
        op("troop_raise_skill", vec![Arg::Int(TROOP), Arg::Int(5), Arg::Int(4)]),
        op("troop_raise_proficiency", vec![Arg::Int(TROOP), Arg::Int(1), Arg::Int(40)]),
        op("troop_raise_proficiency_linear", vec![Arg::Int(TROOP), Arg::Int(1), Arg::Int(10)]),
        op("troop_raise_proficiency", vec![Arg::Int(TROOP), Arg::Int(1), Arg::Int(-55)]),
        op("troop_add_proficiency_points", vec![Arg::Int(TROOP), Arg::Int(10)]),
        op("troop_add_proficiency_points", vec![Arg::Int(TROOP), Arg::Int(5)]),
        op("troop_add_proficiency_points", vec![Arg::Int(TROOP), Arg::Int(-20)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    let st = vm.troop_state(TROOP);
    assert_eq!(st.attributes.get(&0), Some(&3));
    assert_eq!(st.attributes.get(&3), Some(&1));
    assert_eq!(st.attributes.len(), 2);
    assert_eq!(st.skills.get(&5), Some(&7));
    assert_eq!(st.skills.len(), 1);
    assert_eq!(st.proficiencies.get(&1), Some(&-5), "40 + 10 - 55 = -5, recorded literally (no weapon-master cap)");
    assert_eq!(st.proficiency_points, -5);

    // wrapping add near i64::MAX does not panic
    let mut edge = Vm::with_seed(Seed::new().troop_state(TROOP, TroopState::default()));
    edge.troop_state_mut(TROOP).attributes.insert(0, i64::MAX);
    edge.troop_state_mut(TROOP).proficiency_points = i64::MAX;
    assert!(edge
        .run_ops(&[
            op("troop_raise_attribute", vec![Arg::Int(TROOP), Arg::Int(0), Arg::Int(1)]),
            op("troop_add_proficiency_points", vec![Arg::Int(TROOP), Arg::Int(2)]),
        ])
        .unwrap());
    assert_eq!(edge.troop_state(TROOP).attributes[&0], i64::MIN);
    assert_eq!(edge.troop_state(TROOP).proficiency_points, i64::MIN + 1);
}

#[test]
fn plural_name_and_face_keys_resolve_string_operands() {
    let mut vm = Vm::with_seed(Seed::new().profile_face_keys("0xprofile0", "0xprofile1"));
    let ops = vec![
        op("str_store_string", vec![sreg(5), Arg::Text("@Knights".into())]),
        op("troop_set_plural_name", vec![Arg::Int(TROOP), sreg(5)]),
        op("str_store_troop_name_plural", vec![sreg(6), Arg::Int(TROOP)]),
        op("troop_set_name", vec![Arg::Int(TROOP), Arg::Text("@Knight".into())]),
        op("str_store_troop_name_by_count", vec![sreg(7), Arg::Int(TROOP), Arg::Int(1)]),
        op("str_store_troop_name_by_count", vec![sreg(8), Arg::Int(TROOP), Arg::Int(3)]),
        // quick string and register forms overwrite
        op("troop_set_plural_name", vec![Arg::Int(TROOP), Arg::Text("@Recruits".into())]),
        op("str_store_troop_name_plural", vec![sreg(9), Arg::Int(TROOP)]),
        // face keys: 2-arg form writes pair 0 only
        op("troop_set_face_keys", vec![Arg::Int(TROOP), Arg::Text("@0xface".into())]),
        // alt = 0 keeps pair 1 untouched; alt non-zero writes pair 1
        op("troop_set_face_keys", vec![Arg::Int(TROOP), Arg::Text("@0xalt".into()), Arg::Int(1)]),
        op("troop_set_face_keys", vec![Arg::Int(TROOP), Arg::Text("@0xzero".into()), Arg::Int(0)]),
        op("troop_set_face_keys", vec![Arg::Int(TROOP), sreg(5), Arg::Int(7)]),
        // profile copy overwrites pair 0, leaves pair 1 alone
        op("troop_set_face_keys", vec![Arg::Int(TROOP), Arg::Text("@0xface".into())]),
        op("troop_set_face_key_from_current_profile", vec![Arg::Int(TROOP)]),
        op("troop_set_face_key_from_current_profile", vec![Arg::Int(88)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.strings[6], "Knights");
    assert_eq!(vm.strings[7], "Knight");
    assert_eq!(vm.strings[8], "Knights", "by_count with count 3 read the plural name then in place");
    assert_eq!(vm.strings[9], "Recruits", "quick string overwrite stripped the @ prefix");
    assert_eq!(vm.troop_name_plurals.get(&TROOP).map(String::as_str), Some("Recruits"));
    let st = vm.troop_state(TROOP);
    assert_eq!(st.face_keys[0], "0xprofile0", "pair 0 overwritten from profile");
    assert_eq!(st.face_keys[1], "Knights", "alt non-zero wrote the s5 string into pair 1");
    let st88 = vm.troop_state(88);
    assert_eq!(st88.face_keys[0], "0xprofile0");
    assert_eq!(st88.face_keys[1], "", "profile copy never touches pair 1");

    // without a seeded profile the pair 0 copy is empty
    let mut plain = Vm::new();
    plain.profile_face_keys[0] = "host-face".into();
    assert!(plain
        .run_ops(&[
            op("troop_set_face_keys", vec![Arg::Int(1), Arg::Text("@x".into())]),
            op("troop_set_face_key_from_current_profile", vec![Arg::Int(2)]),
        ])
        .unwrap());
    assert_eq!(plain.troop_state(1).face_keys, ["x".to_owned(), String::new()]);
    assert_eq!(plain.troop_state(2).face_keys[0], "host-face");
}

#[test]
fn troop_join_and_join_as_prisoner_add_to_main_party_and_record() {
    let mut vm = Vm::new();
    let ops = vec![
        op("troop_join", vec![Arg::Int(TROOP)]),
        op("troop_join", vec![Arg::Int(TROOP)]),
        op("troop_join_as_prisoner", vec![Arg::Int(8)]),
        op("party_get_num_prisoners", vec![Arg::Reg(0), Arg::Int(0)]),
        op("party_count_members_of_type", vec![Arg::Reg(1), Arg::Int(0), Arg::Int(TROOP)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(&vm.regs[0..2], &[1, 2]);
    assert_eq!(vm.party_member_stacks.get(&0), Some(&vec![PartyStack { troop: TROOP, count: 2, wounded: 0 }]));
    assert_eq!(vm.party_prisoner_stacks.get(&0), Some(&vec![PartyStack { troop: 8, count: 1, wounded: 0 }]));
    assert_eq!(vm.troop_join_calls, vec![(TROOP, false), (TROOP, false), (8, true)]);
}

#[test]
fn loot_troop_is_deterministic_subset_by_probability_and_seeded_rolls() {
    let source_state = |amount: i64| {
        let mut st = TroopState::default();
        st.inventory.insert(0, slot(100, 0, 1, 1));
        st.inventory.insert(5, slot(101, 3, 1, 1));
        st.inventory.insert(10, slot(102, 0, amount, amount));
        st
    };
    let base_seed = |rng: i64| Seed::new().rng_seed(rng).troop_state(20, source_state(5));

    // probability 0 / negative loots nothing but still records the call and draws no loot
    for prob in [0, -5] {
        let mut vm = Vm::with_seed(base_seed(42));
        assert!(vm
            .run_ops(&[
                op("troop_loot_troop", vec![Arg::Int(21), Arg::Int(20), Arg::Int(prob)]),
                op("troop_get_inventory_slot", vec![Arg::Reg(0), Arg::Int(21), Arg::Int(10)]),
            ])
            .unwrap());
        assert_eq!(vm.regs[0], -1);
        assert!(vm.troop_state(21).inventory.is_empty());
        assert_eq!(vm.troop_loot_calls, vec![(21, 20, prob)]);
    }

    // probability >= 100 loots every source item (one copy each, modifier kept)
    let mut vm = Vm::with_seed(base_seed(42));
    assert!(vm
        .run_ops(&[
            op("troop_loot_troop", vec![Arg::Int(21), Arg::Int(20), Arg::Int(100)]),
            op("troop_loot_troop", vec![Arg::Int(21), Arg::Int(20), Arg::Int(150)]),
        ])
        .unwrap());
    let st21 = vm.troop_state(21);
    assert_eq!(st21.inventory.get(&10), Some(&slot(100, 0, 1, 1)));
    assert_eq!(st21.inventory.get(&11), Some(&slot(101, 3, 1, 1)));
    assert_eq!(st21.inventory.get(&12), Some(&slot(102, 0, 1, 1)));
    assert_eq!(st21.inventory.get(&13), Some(&slot(100, 0, 1, 1)), "second call looted one more copy each");
    assert_eq!(st21.inventory.len(), 6);
    assert_eq!(vm.troop_items.get(&21), Some(&vec![(100, 0), (101, 3), (102, 0), (100, 0), (101, 3), (102, 0)]));
    assert_eq!(vm.troop_state(20).inventory.len(), 3, "source inventory unchanged");
    assert_eq!(vm.troop_state(20).inventory.get(&10), Some(&slot(102, 0, 5, 5)));

    // partial probability: expected subset computed from the documented LCG stream
    fn rolls(mut state: u64, n: usize) -> Vec<i64> {
        let mut out = Vec::new();
        for _ in 0..n {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            out.push(((state >> 11) % 100) as i64);
        }
        out
    }
    let mut seed42 = Vm::with_seed(base_seed(42));
    let initial = 42u64.wrapping_add(0x9E37_79B9_7F4A_7C15);
    seed42.rng_state = initial; // prove the initial state matches the seed derivation
    let expected: Vec<(i64, i64)> = [(100, 0), (101, 3), (102, 0)]
        .into_iter()
        .zip(rolls(initial, 3))
        .filter(|(_, roll)| *roll < 50)
        .map(|(item, _)| item)
        .collect();
    assert!(
        expected.len() < 3 && !expected.is_empty(),
        "seed 42 with p=50 should be a strict partial subset, got {expected:?}"
    );
    assert!(seed42
        .run_ops(&[op("troop_loot_troop", vec![Arg::Int(21), Arg::Int(20), Arg::Int(50)])])
        .unwrap());
    let got: Vec<(i64, i64)> = vm
        .troop_state(21)
        .inventory
        .values()
        .map(|s| (s.item, s.modifier))
        .collect();
    assert_eq!(got.len(), 6);
    let partial: Vec<(i64, i64)> = seed42
        .troop_state(21)
        .inventory
        .values()
        .map(|s| (s.item, s.modifier))
        .collect();
    assert_eq!(partial, expected, "partial loot matches roll < probability over the seeded stream");
    // same seed, same rollout
    let mut other = Vm::with_seed(base_seed(42));
    assert!(other
        .run_ops(&[op("troop_loot_troop", vec![Arg::Int(21), Arg::Int(20), Arg::Int(50)])])
        .unwrap());
    assert_eq!(other.troop_state(21).inventory, seed42.troop_state(21).inventory);

    // target backpack full: stops adding, never panics
    let mut full = Vm::with_seed(
        base_seed(42)
            .troop_inventory_capacity(21, 12)
            .troop_inventory_slot(21, 10, 900, 0)
            .troop_inventory_slot(21, 11, 901, 0),
    );
    assert!(full
        .run_ops(&[op("troop_loot_troop", vec![Arg::Int(21), Arg::Int(20), Arg::Int(100)])])
        .unwrap());
    assert_eq!(full.troop_items.get(&21), Some(&vec![(900, 0), (901, 0)]));

    // unseen source: nothing looted
    let mut none = Vm::new();
    assert!(none
        .run_ops(&[op("troop_loot_troop", vec![Arg::Int(21), Arg::Int(77), Arg::Int(100)])])
        .unwrap());
    assert!(none.troop_items.is_empty());
    assert_eq!(none.troop_loot_calls, vec![(21, 77, 100)]);
}

// ---- driver table, arity, targets, flags, seed -------------------------------

/// One valid call per new op (conditions just need to complete without error).
fn driver_args(name: &str) -> Vec<Arg> {
    let d = Arg::Reg(0);
    let i = |n: i64| Arg::Int(n);
    match name {
        // 1 arg
        "troop_clear_inventory" | "troop_equip_items" | "troop_set_face_key_from_current_profile"
        | "troop_join" | "troop_join_as_prisoner" | "troop_sort_inventory"
        | "troop_is_guarantee_horse" | "troop_is_guarantee_ranged" | "troop_is_mounted"
        | "troop_is_wounded" => vec![i(1)],
        // 2 args, destination first
        "troop_get_class" | "troop_get_inventory_capacity" | "troop_get_type" | "troop_get_xp" => {
            vec![d, i(1)]
        }
        // 2 args, statements / conditions
        "troop_add_proficiency_points" | "troop_remove_item" | "troop_set_age"
        | "troop_set_auto_equip" | "troop_set_class" | "troop_set_health"
        | "troop_set_note_available" | "troop_set_type" | "troop_ensure_inventory_space"
        | "troop_has_item_equipped" => vec![i(1), i(2)],
        "troop_set_plural_name" => vec![i(1), Arg::Text("@Plural".into())],
        "troop_set_face_keys" => vec![i(1), Arg::Text("@Face".into())],
        // 3 args, destination first
        "troop_get_inventory_slot" | "troop_get_inventory_slot_modifier" | "troop_get_upgrade_troop"
        | "troop_inventory_slot_get_item_amount" | "troop_inventory_slot_get_item_max_amount" => {
            vec![d, i(1), i(2)]
        }
        // 3 args, statements
        "troop_add_items" | "troop_add_merchandise" | "troop_inventory_slot_set_item_amount"
        | "troop_loot_troop" | "troop_raise_attribute" | "troop_raise_proficiency"
        | "troop_raise_proficiency_linear" | "troop_raise_skill" | "troop_remove_items"
        | "troop_set_inventory_slot" | "troop_set_inventory_slot_modifier" => vec![i(1), i(2), i(3)],
        // 4 args
        "troop_add_merchandise_with_faction" => vec![i(1), i(2), i(3), i(4)],
        other => panic!("no driver args for {other}"),
    }
}

#[test]
fn all_43_v03_ops_are_supported_classified_and_execute_through_the_driver() {
    assert_eq!(NEW_OPS.len(), 43, "SIM_EKSIK V03 list size");
    let unique: BTreeSet<&str> = NEW_OPS.iter().copied().collect();
    assert_eq!(unique.len(), NEW_OPS.len(), "no duplicate names in the V03 list");
    let mut classified: BTreeSet<&str> = BTreeSet::new();
    for (label, ops) in op_classes() {
        if *label == "troop_state" {
            assert_eq!(ops.len(), 43, "troop_state class size");
        }
        classified.extend(ops.iter().copied());
    }
    for name in NEW_OPS {
        assert!(supported_ops().contains(name), "{name} is in supported_ops()");
        assert!(classified.contains(name), "{name} is classified for uw sim --list");
        let mut vm = Vm::new();
        let result = vm.run_ops(&[op(name, driver_args(name))]);
        assert!(result.is_ok(), "{name} driver call failed: {result:?}");
    }
    // optional third argument of troop_set_face_keys also runs
    let mut vm = Vm::new();
    assert!(vm
        .run_ops(&[op("troop_set_face_keys", vec![Arg::Int(1), Arg::Text("@F".into()), Arg::Int(1)])])
        .unwrap());
}

#[test]
fn every_kit_troop_native_is_now_supported() {
    // Cross-check against kit-meta/easy/ops.json: after V03 there must be no
    // `troop_*` kit native left outside supported_ops() (SIM_EKSIK §5: 53 total,
    // 10 supported before, 43 added).
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../kit-meta/easy/ops.json");
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let mut kit_troop = Vec::new();
    for line in text.lines() {
        let line = line.trim_start();
        if let Some(rest) = line.strip_prefix("\"native\": \"")
            && let Some(end) = rest.find('"') {
                let native = &rest[..end];
                if native.starts_with("troop_") {
                    kit_troop.push(native);
                }
            }
    }
    assert_eq!(kit_troop.len(), 53, "kit has 53 troop_* natives");
    let missing: Vec<&&str> = kit_troop.iter().filter(|n| !supported_ops().contains(n)).collect();
    assert!(missing.is_empty(), "unsupported troop_* kit natives remain: {missing:?}");
    assert_eq!(sim_only_ops(), &["str_store_result_string"]);
}

#[test]
fn wrong_arity_is_refused_for_every_troop_op_and_optional_ranges_are_bounded() {
    for name in NEW_OPS {
        let args = driver_args(name);
        if *name == "troop_set_face_keys" {
            continue;
        }
        let wrong_len = args.len() - 1;
        let wrong: Vec<Arg> = (0..wrong_len).map(|_| Arg::Int(0)).collect();
        let expected = match args.len() {
            1 => "1",
            2 => "2",
            3 => "3",
            _ => "exact",
        };
        let mut vm = Vm::new();
        assert_eq!(
            vm.run_ops(&[op(name, wrong)]),
            Err(SimError::BadArity { op: (*name).to_owned(), expected, got: wrong_len }),
            "{name} wrong arity"
        );
    }
    // troop_set_face_keys takes 2..=3 arguments
    let mut vm = Vm::new();
    assert_eq!(
        vm.run_ops(&[op("troop_set_face_keys", vec![Arg::Int(1)])]),
        Err(SimError::BadArity { op: "troop_set_face_keys".into(), expected: ">=2", got: 1 })
    );
    assert_eq!(
        vm.run_ops(&[op("troop_set_face_keys", vec![Arg::Int(1), Arg::Text("@a".into()), Arg::Int(0), Arg::Int(1)])]),
        Err(SimError::BadArity { op: "troop_set_face_keys".into(), expected: "2..=3", got: 4 })
    );
    assert_eq!(
        vm.run_ops(&[op("troop_set_face_keys", vec![
            Arg::Int(1), Arg::Text("@a".into()), Arg::Int(0), Arg::Int(1), Arg::Int(2),
        ])]),
        Err(SimError::BadArity { op: "troop_set_face_keys".into(), expected: "2..=3", got: 5 })
    );
    // extra arguments on fixed-arity ops are refused too (e.g. 3-arg op with 4 args)
    assert_eq!(
        vm.run_ops(&[op("troop_get_xp", vec![Arg::Reg(0), Arg::Int(1), Arg::Int(2)])]),
        Err(SimError::BadArity { op: "troop_get_xp".into(), expected: "2", got: 3 })
    );
    assert_eq!(
        vm.run_ops(&[op("troop_add_merchandise_with_faction", vec![Arg::Int(1)])]),
        Err(SimError::BadArity { op: "troop_add_merchandise_with_faction".into(), expected: "exact", got: 1 })
    );
}

#[test]
fn getter_destinations_and_condition_ops_refuse_bad_operands_and_flags() {
    let getters = [
        "troop_get_class",
        "troop_get_inventory_capacity",
        "troop_get_inventory_slot",
        "troop_get_inventory_slot_modifier",
        "troop_get_type",
        "troop_get_upgrade_troop",
        "troop_get_xp",
        "troop_inventory_slot_get_item_amount",
        "troop_inventory_slot_get_item_max_amount",
    ];
    for name in getters {
        let mut args = driver_args(name);
        args[0] = Arg::Int(5);
        let mut vm = Vm::new();
        assert_eq!(
            vm.run_ops(&[op(name, args)]),
            Err(SimError::BadTarget { op: name.to_owned(), arg: "Int(5)".to_owned() }),
            "{name} refuses an unwritable destination"
        );
    }
    // Out-of-range register operands are refused before the op runs (read or write).
    let mut vm = Vm::new();
    assert_eq!(
        vm.run_ops(&[op("troop_get_xp", vec![Arg::Reg(128), Arg::Int(1)])]),
        Err(SimError::BadTarget { op: "troop_get_xp".into(), arg: "reg128".into() })
    );
    assert_eq!(
        vm.run_ops(&[op("troop_is_mounted", vec![Arg::Reg(200)])]),
        Err(SimError::BadTarget { op: "troop_is_mounted".into(), arg: "reg200".into() })
    );
    // Conditional-only ops are callable as conditions (return a bool result).
    for name in [
        "troop_has_item_equipped",
        "troop_is_guarantee_horse",
        "troop_is_guarantee_ranged",
        "troop_is_mounted",
        "troop_is_wounded",
    ] {
        let mut vm = Vm::new();
        let result = vm.run_ops(&[op(name, driver_args(name))]);
        assert!(matches!(result, Ok(true) | Ok(false)), "{name} returns a condition result, got {result:?}");
    }
    // neg / this_or_next on unconditional statement ops are refused with a BadTarget.
    let mut vm = Vm::new();
    assert_eq!(
        vm.run_ops(&[Op::neg("troop_set_health", vec![Arg::Int(1), Arg::Int(50)])]),
        Err(SimError::BadTarget { op: "troop_set_health".into(), arg: "neg".into() })
    );
    assert_eq!(
        vm.run_ops(&[Op::or("troop_join", vec![Arg::Int(1)])]),
        Err(SimError::BadTarget { op: "troop_join".into(), arg: "this_or_next".into() })
    );
    assert_eq!(
        vm.run_ops(&[Op::neg("troop_add_items", vec![Arg::Int(1), Arg::Int(2), Arg::Int(3)])]),
        Err(SimError::BadTarget { op: "troop_add_items".into(), arg: "neg".into() })
    );
}

#[test]
fn default_seed_keeps_every_new_troop_state_neutral() {
    let seeded = Vm::with_seed(Seed::default());
    let plain = Vm::new();
    assert_eq!(seeded.troop_states, plain.troop_states);
    assert_eq!(seeded.troop_upgrades, plain.troop_upgrades);
    assert_eq!(seeded.item_values, plain.item_values);
    assert_eq!(seeded.troop_items, plain.troop_items);
    assert_eq!(seeded.profile_face_keys, plain.profile_face_keys);
    assert_eq!(seeded.troop_merchandise_adds, plain.troop_merchandise_adds);
    assert_eq!(seeded.troop_merchandise_faction_adds, plain.troop_merchandise_faction_adds);
    assert_eq!(seeded.troop_equip_calls, plain.troop_equip_calls);
    assert_eq!(seeded.troop_join_calls, plain.troop_join_calls);
    assert_eq!(seeded.troop_loot_calls, plain.troop_loot_calls);
    assert_eq!(seeded.troop_sort_calls, plain.troop_sort_calls);
    assert_eq!(seeded.troop_ensure_inventory_space_calls, plain.troop_ensure_inventory_space_calls);
    assert_eq!(seeded.troop_state(TROOP), Default::default());
    assert_eq!(Seed::new(), Seed::default());
}

#[test]
fn seed_builders_feed_state_and_apply_seed_overwrites_and_mirrors_inventory() {
    let mut st = TroopState::default();
    st.class = 9;
    st.inventory.insert(3, slot(500, 2, 4, 4));
    st.inventory_capacity = 12;
    let mut vm = Vm::with_seed(
        Seed::new()
            .troop_state(TROOP, st)
            .troop_flags(8, TF_MOUNTED)
            .troop_health(9, 0)
            .troop_xp(10, 123)
            .troop_inventory_capacity(11, 30)
            .troop_inventory_slot(11, 10, 600, 5)
            .troop_upgrade(11, 0, 12)
            .item_value(600, 44)
            .profile_face_keys("f0", "f1"),
    );
    assert_eq!(vm.troop_state(TROOP).class, 9);
    assert_eq!(vm.troop_state(TROOP).inventory_capacity, 12);
    assert_eq!(vm.troop_items.get(&TROOP), Some(&vec![(500, 2)]), "seeded inventory syncs the mirror");
    assert_eq!(vm.troop_state(11).inventory.get(&10), Some(&slot(600, 5, 1, 1)));
    assert_eq!(vm.troop_items.get(&11), Some(&vec![(600, 5)]));
    assert_eq!(vm.troop_state(8).flags, TF_MOUNTED);
    assert_eq!(vm.troop_state(9).health, 0);
    assert_eq!(vm.troop_state(10).xp, 123);
    assert_eq!(vm.troop_upgrades.get(&(11, 0)), Some(&12));
    assert_eq!(vm.item_values.get(&600), Some(&44));
    assert_eq!(vm.profile_face_keys, ["f0".to_owned(), "f1".to_owned()]);

    // apply_seed overwrites the map entry for the same troop and resyncs the mirror
    let mut replacement = TroopState::default();
    replacement.inventory.insert(4, slot(700, 1, 1, 1));
    vm.apply_seed(Seed::new().troop_state(TROOP, replacement));
    assert_eq!(vm.troop_state(TROOP).class, 0, "whole state entry replaced");
    assert_eq!(vm.troop_items.get(&TROOP), Some(&vec![(700, 1)]), "mirror follows the replaced inventory");

    // name binding of symbolic troop names behaves like the rest of the sim
    let mut named = Vm::with_seed(Seed::new().troop_state(0, TroopState::default()));
    let trp = named.resolve_name("trp_player");
    assert_eq!(trp, 0);
    assert!(named
        .run_ops(&[
            op("troop_set_class", vec![name("trp_player"), Arg::Int(2)]),
            op("troop_get_class", vec![Arg::Reg(0), name("trp_player")]),
        ])
        .unwrap());
    assert_eq!(named.regs[0], 2);
}
