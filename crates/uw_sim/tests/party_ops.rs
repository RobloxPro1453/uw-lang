//! V02: the 59 `party_*` kit operations (party state, templates, attachments,
//! battles, capacity, XP/upgrades and no-arg join/conditions).
//!
//! Every operation has normal, boundary and error-path coverage; the driver
//! table at the bottom runs each of the 59 names once, pins the 59 names from
//! `docs/bilgi/SIM_EKSIK.md` §4, and cross-checks `supported_ops()` against
//! every `party_*` native in `kit-meta/easy/ops.json`. Semantics that the kit
//! does not settle are marked "guess" in `ops.rs` and in the comments here.

use std::collections::BTreeSet;

use uw_sim::{
    supported_ops, Arg, Op, PartyExtraIcon, PartyStack, Pos, Seed, SimError, SlotSpace, Vm,
};

mod common;
use common::{global, guarded, op, sreg};

const PARTY: i64 = 42;

const NEW_OPS: &[&str] = &[
    "party_add_particle_system",
    "party_add_template",
    "party_add_xp",
    "party_add_xp_to_stack",
    "party_attach_to_party",
    "party_can_join",
    "party_can_join_as_prisoner",
    "party_can_join_party",
    "party_clear_particle_systems",
    "party_collect_attachments_to_party",
    "party_detach",
    "party_end_battle",
    "party_get_attached_party_with_rank",
    "party_get_attached_to",
    "party_get_battle_opponent",
    "party_get_cur_town",
    "party_get_current_terrain",
    "party_get_free_companions_capacity",
    "party_get_free_prisoners_capacity",
    "party_get_helpfulness",
    "party_get_icon",
    "party_get_ignore_with_player_party",
    "party_get_morale",
    "party_get_num_attached_parties",
    "party_get_skill_level",
    "party_get_template_id",
    "party_ignore_player",
    "party_is_active",
    "party_is_in_any_town",
    "party_is_in_town",
    "party_join",
    "party_join_as_prisoner",
    "party_leave_cur_battle",
    "party_prisoner_stack_get_troop_dna",
    "party_quick_attach_to_current_battle",
    "party_relocate_near_party",
    "party_remove_members_wounded_first",
    "party_set_aggressiveness",
    "party_set_bandit_attraction",
    "party_set_banner_icon",
    "party_set_courage",
    "party_set_extra_icon",
    "party_set_extra_text",
    "party_set_faction",
    "party_set_flags",
    "party_set_helpfulness",
    "party_set_icon",
    "party_set_ignore_with_player_party",
    "party_set_marshall",
    "party_set_morale",
    "party_set_name",
    "party_set_next_battle_simulation_time",
    "party_set_note_available",
    "party_stack_get_troop_dna",
    "party_template_get_slot",
    "party_template_set_slot",
    "party_template_slot_eq",
    "party_template_slot_ge",
    "party_upgrade_with_xp",
];

fn stack(troop: i64, count: i64, wounded: i64) -> PartyStack {
    PartyStack { troop, count, wounded }
}

fn placed(x_um: i64, y_um: i64) -> Pos {
    Pos { x_um, y_um, z_um: 0, rot_z_deg: 0 }
}

// ---- state fields, defaults and string operands ------------------------------------

#[test]
fn fresh_party_reads_documented_defaults() {
    let mut vm = Vm::new();
    let ops = vec![
        op("party_get_current_terrain", vec![Arg::Reg(0), Arg::Int(99)]),
        op("party_get_template_id", vec![Arg::Reg(1), Arg::Int(99)]),
        op("party_get_cur_town", vec![Arg::Reg(2), Arg::Int(99)]),
        op("party_get_battle_opponent", vec![Arg::Reg(3), Arg::Int(99)]),
        op("party_get_morale", vec![Arg::Reg(4), Arg::Int(99)]),
        op("party_get_helpfulness", vec![Arg::Reg(5), Arg::Int(99)]),
        op("party_get_icon", vec![Arg::Reg(6), Arg::Int(99)]),
        op("party_get_free_companions_capacity", vec![Arg::Reg(7), Arg::Int(99)]),
        op("party_get_free_prisoners_capacity", vec![Arg::Reg(8), Arg::Int(99)]),
        op("party_get_skill_level", vec![Arg::Reg(9), Arg::Int(99), Arg::Int(5)]),
        op("party_get_attached_to", vec![Arg::Reg(10), Arg::Int(99)]),
        op("party_get_num_attached_parties", vec![Arg::Reg(11), Arg::Int(99)]),
        op("party_get_attached_party_with_rank", vec![Arg::Reg(12), Arg::Int(99), Arg::Int(0)]),
        op("party_get_ignore_with_player_party", vec![Arg::Int(99)]),
        op("party_stack_get_troop_dna", vec![Arg::Reg(13), Arg::Int(99), Arg::Int(0)]),
        op("party_prisoner_stack_get_troop_dna", vec![Arg::Reg(14), Arg::Int(99), Arg::Int(0)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(
        &vm.regs[0..15],
        &[0, 0, -1, -1, 0, 100, 0, 0, 0, 0, -1, 0, -1, 0, 0],
        "terrain/template/morale/icon/capacity/skill/DNA 0; cur_town/battle/attached -1; helpfulness 100"
    );
    assert_eq!(vm.regs[0], 0, "party_get_ignore_with_player_party wrote reg0");
    assert!(vm.party_states.is_empty(), "reading getters creates no state");
}

#[test]
fn state_setters_record_literal_values_and_getters_read_them_back() {
    let mut vm = Vm::new();
    vm.current_hours = 100;
    let ops = vec![
        // flags: bit 1 set, bit 3 set, bit 1 cleared
        op("party_set_flags", vec![Arg::Int(PARTY), Arg::Int(0b0010), Arg::Int(1)]),
        op("party_set_flags", vec![Arg::Int(PARTY), Arg::Int(0b1000), Arg::Int(5)]),
        op("party_set_flags", vec![Arg::Int(PARTY), Arg::Int(0b0010), Arg::Int(0)]),
        op("party_set_marshall", vec![Arg::Int(PARTY), Arg::Int(1)]),
        op("party_set_extra_text", vec![Arg::Int(PARTY), Arg::Text("@Camp".into())]),
        op("party_set_aggressiveness", vec![Arg::Int(PARTY), Arg::Int(15)]),
        op("party_set_courage", vec![Arg::Int(PARTY), Arg::Int(7)]),
        op("party_set_bandit_attraction", vec![Arg::Int(PARTY), Arg::Int(150)]),
        op("party_set_faction", vec![Arg::Int(PARTY), Arg::Int(3)]),
        op("party_set_helpfulness", vec![Arg::Int(PARTY), Arg::Int(12345)]),
        op("party_get_helpfulness", vec![Arg::Reg(2), Arg::Int(PARTY)]),
        op("party_set_ignore_with_player_party", vec![Arg::Int(PARTY), Arg::Int(-2)]),
        op("party_get_ignore_with_player_party", vec![Arg::Int(PARTY)]),
        op("party_ignore_player", vec![Arg::Int(PARTY), Arg::Int(24)]),
        op("party_set_next_battle_simulation_time", vec![Arg::Int(PARTY), Arg::Int(-1)]),
        op("party_set_note_available", vec![Arg::Int(PARTY), Arg::Int(1)]),
        op("party_set_icon", vec![Arg::Int(PARTY), Arg::Int(4)]),
        op("party_set_banner_icon", vec![Arg::Int(PARTY), Arg::Int(9)]),
        op("party_get_icon", vec![Arg::Reg(1), Arg::Int(PARTY)]),
        op("party_add_particle_system", vec![Arg::Int(PARTY), Arg::Int(8)]),
        op("party_add_particle_system", vec![Arg::Int(PARTY), Arg::Int(9)]),
        op("party_set_extra_icon", vec![
            Arg::Int(PARTY), Arg::Int(3), Arg::Int(1000), Arg::Int(2000), Arg::Int(3000), Arg::Int(4000),
        ]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.regs[2], 12345, "party_get_helpfulness reads the set value");
    assert_eq!(vm.regs[1], 9, "banner icon overwrote the map icon party_get_icon reads");
    assert_eq!(vm.regs[0], -2, "party_get_ignore_with_player_party wrote reg0");
    let st = vm.party_state(PARTY);
    assert_eq!(st.flags, 0b1000, "flag 0b0010 was set, 0b1000 set with non-zero 5, then 0b0010 cleared");
    assert_eq!(st.marshall, 1);
    assert_eq!(st.extra_text, "Camp", "@ quick-string prefix stripped");
    assert_eq!((st.aggressiveness, st.courage, st.bandit_attraction), (15, 7, 150), "recorded literally, not clamped");
    assert_eq!(st.faction, 3);
    assert_eq!(st.ignore_with_player_party, -2);
    assert_eq!(st.ignore_player_until_hours, 124, "current_hours 100 + 24");
    assert_eq!(st.next_battle_simulation_time, -1);
    assert!(st.note_available);
    assert_eq!(st.extra_icon, Some(PartyExtraIcon {
        map_icon_id: 3,
        up_down_distance_fp: 1000,
        up_down_frequency_fp: 2000,
        rotate_frequency_fp: 3000,
        fade_in_out_frequency_fp: 4000,
    }));
    assert_eq!(st.particle_systems, vec![8, 9]);

    // extra icon overwrite, particle clear, note off, morale clamp at both ends
    let ops = vec![
        op("party_set_extra_icon", vec![
            Arg::Int(PARTY), Arg::Int(4), Arg::Int(-1), Arg::Int(0), Arg::Int(0), Arg::Int(0),
        ]),
        op("party_clear_particle_systems", vec![Arg::Int(PARTY)]),
        op("party_set_note_available", vec![Arg::Int(PARTY), Arg::Int(0)]),
        op("party_set_morale", vec![Arg::Int(PARTY), Arg::Int(-40)]),
        op("party_get_morale", vec![Arg::Reg(0), Arg::Int(PARTY)]),
        op("party_set_morale", vec![Arg::Int(PARTY), Arg::Int(150)]),
        op("party_get_morale", vec![Arg::Reg(1), Arg::Int(PARTY)]),
        op("party_set_morale", vec![Arg::Int(PARTY), Arg::Int(73)]),
        op("party_get_morale", vec![Arg::Reg(2), Arg::Int(PARTY)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(&vm.regs[0..3], &[0, 100, 73], "morale clamped to [0, 100]");
    let st = vm.party_state(PARTY);
    assert_eq!(st.extra_icon.unwrap().map_icon_id, 4);
    assert!(st.particle_systems.is_empty());
    assert!(!st.note_available);
    assert_eq!(st.morale, 73);
}

#[test]
fn party_name_and_extra_text_resolve_string_registers_and_quick_strings() {
    let mut vm = Vm::new();
    let ops = vec![
        op("assign", vec![Arg::Reg(3), Arg::Int(42)]),
        op("str_store_string", vec![sreg(5), Arg::Text("@{reg3} men".into())]),
        op("party_set_name", vec![Arg::Int(PARTY), sreg(5)]),
        op("party_set_extra_text", vec![Arg::Int(PARTY), Arg::Name("s5".into())]),
        op("str_store_party_name", vec![sreg(6), Arg::Int(PARTY)]),
        op("str_store_string", vec![sreg(7), Arg::Text("@Extra {reg3}".into())]),
        op("party_set_extra_text", vec![Arg::Int(PARTY), sreg(7)]),
        op("party_set_name", vec![Arg::Int(77), Arg::Text("@Company".into())]),
        op("party_set_extra_text", vec![Arg::Int(78), Arg::Name("str_empty_string".into())]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.strings[6], "42 men", "party_set_name filled party_names for str_store_party_name");
    assert_eq!(vm.party_state(PARTY).extra_text, "Extra 42");
    assert_eq!(vm.party_names.get(&77).map(String::as_str), Some("Company"));
    assert_eq!(
        vm.party_state(78).extra_text, "str_empty_string",
        "symbolic string id has no table in the sim and stays its own text"
    );
    // A later extra_text write replaces the earlier one; name still reads back.
    assert!(vm.run_ops(&[op("party_set_extra_text", vec![Arg::Int(PARTY), Arg::Text("@Looted".into())])]).unwrap());
    assert_eq!(vm.party_state(PARTY).extra_text, "Looted");
    assert_eq!(vm.party_names.get(&PARTY).map(String::as_str), Some("42 men"));
}

// ---- seeded host truth getters -----------------------------------------------------

#[test]
fn seeded_getters_read_template_town_terrain_skill_and_battle_truth() {
    let mut vm = Vm::with_seed(
        Seed::new()
            .party_template(PARTY, 7)
            .party_cur_town(PARTY, 12)
            .party_terrain(PARTY, 3)
            .party_skill(PARTY, 9, 4)
            .party_skill(PARTY, 10, 0)
            .party_battle_opponent(PARTY, 77)
            .party_battle_opponent(77, PARTY),
    );
    let ops = vec![
        op("party_get_template_id", vec![Arg::Reg(0), Arg::Int(PARTY)]),
        op("party_get_cur_town", vec![Arg::Reg(1), Arg::Int(PARTY)]),
        op("party_get_current_terrain", vec![Arg::Reg(2), Arg::Int(PARTY)]),
        op("party_get_skill_level", vec![Arg::Reg(3), Arg::Int(PARTY), Arg::Int(9)]),
        op("party_get_skill_level", vec![Arg::Reg(4), Arg::Int(PARTY), Arg::Int(10)]),
        op("party_get_skill_level", vec![Arg::Reg(5), Arg::Int(PARTY), Arg::Int(99)]),
        op("party_get_battle_opponent", vec![Arg::Reg(6), Arg::Int(PARTY)]),
        op("party_get_battle_opponent", vec![Arg::Reg(7), Arg::Int(77)]),
        op("party_get_battle_opponent", vec![Arg::Reg(8), Arg::Int(88)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(&vm.regs[0..9], &[7, 12, 3, 4, 0, 0, 77, PARTY, -1]);
    // Seeding overwrites the existing state entry for that party.
    vm.apply_seed(Seed::new().party_template(PARTY, 11));
    assert_eq!(vm.party_state(PARTY).template_id, 11);
    assert_eq!(vm.party_state(PARTY).cur_town, -1, "whole state entry overwritten by the new seed entry");
}

// ---- template slots and conditions -------------------------------------------------

#[test]
fn template_slots_use_their_own_space_and_condition_flags_work() {
    let mut vm = Vm::new();
    let ops = vec![
        op("party_template_set_slot", vec![Arg::Int(3), Arg::Int(5), Arg::Int(10)]),
        op("party_template_get_slot", vec![Arg::Reg(0), Arg::Int(3), Arg::Int(5)]),
        op("party_template_get_slot", vec![Arg::Reg(1), Arg::Int(3), Arg::Int(6)]),
        op("party_template_set_slot", vec![Arg::Int(3), Arg::Int(6), Arg::Int(-5)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(&vm.regs[0..2], &[10, 0], "unseen slot reads 0");
    assert_eq!(vm.slot(SlotSpace::PartyTemplate, 3, 5), 10);
    assert_eq!(vm.slot(SlotSpace::PartyTemplate, 3, 6), -5);
    assert_eq!(vm.slot(SlotSpace::Party, 3, 5), 0, "template slot is not shared with party slots");

    let mut checks = guarded(op("party_template_slot_eq", vec![Arg::Int(3), Arg::Int(5), Arg::Int(10)]), "eq_ok");
    checks.extend(guarded(op("party_template_slot_ge", vec![Arg::Int(3), Arg::Int(5), Arg::Int(10)]), "ge_eq"));
    checks.extend(guarded(Op::neg("party_template_slot_eq", vec![Arg::Int(3), Arg::Int(5), Arg::Int(9)]), "neg_eq"));
    checks.extend(guarded(Op::neg("party_template_slot_ge", vec![Arg::Int(3), Arg::Int(5), Arg::Int(11)]), "neg_ge"));
    checks.extend(guarded(op("party_template_slot_ge", vec![Arg::Int(3), Arg::Int(6), Arg::Int(-5)]), "neg_slot_ge"));
    assert!(vm.run_ops(&checks).unwrap());
    for flag in ["eq_ok", "ge_eq", "neg_eq", "neg_ge", "neg_slot_ge"] {
        assert_eq!(vm.global(flag), 1, "{flag}");
    }
    // this_or_next chain: first false, second false, final true -> passes.
    let mut or_ops = vec![op("try_begin", vec![])];
    or_ops.push(Op::or("party_template_slot_eq", vec![Arg::Int(3), Arg::Int(5), Arg::Int(99)]));
    or_ops.push(Op::or("party_template_slot_ge", vec![Arg::Int(3), Arg::Int(5), Arg::Int(11)]));
    or_ops.push(op("party_template_slot_eq", vec![Arg::Int(3), Arg::Int(5), Arg::Int(10)]));
    or_ops.push(op("assign", vec![global("or_pass"), Arg::Int(1)]));
    or_ops.push(op("try_end", vec![]));
    assert!(vm.run_ops(&or_ops).unwrap());
    assert_eq!(vm.global("or_pass"), 1);
}

// ---- capacities and join conditions ------------------------------------------------

#[test]
fn capacities_subtract_roster_totals_and_floor_at_zero() {
    let mut vm = Vm::with_seed(
        Seed::new()
            .party_capacity(PARTY, 5, 2)
            .party_members(PARTY, vec![stack(9, 3, 1)])
            .party_prisoners(PARTY, vec![stack(6, 1, 0)])
            .party_capacity(7, 3, 0)
            .party_members(7, vec![stack(9, 5, 0)]),
    );
    let ops = vec![
        op("party_get_free_companions_capacity", vec![Arg::Reg(0), Arg::Int(PARTY)]),
        op("party_get_free_prisoners_capacity", vec![Arg::Reg(1), Arg::Int(PARTY)]),
        op("party_get_free_companions_capacity", vec![Arg::Reg(2), Arg::Int(7)]),
        op("party_get_free_prisoners_capacity", vec![Arg::Reg(3), Arg::Int(7)]),
        op("party_get_free_companions_capacity", vec![Arg::Reg(4), Arg::Int(99)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(&vm.regs[0..5], &[2, 1, 0, 0, 0], "5-3, 2-1, over-capacity floors at 0, unseen 0");
    // Adding a member lowers the free count; force adding beyond capacity keeps 0.
    let ops = vec![
        op("party_add_members", vec![Arg::Int(PARTY), Arg::Int(9), Arg::Int(2)]),
        op("party_get_free_companions_capacity", vec![Arg::Reg(0), Arg::Int(PARTY)]),
        op("party_force_add_members", vec![Arg::Int(PARTY), Arg::Int(9), Arg::Int(10)]),
        op("party_get_free_companions_capacity", vec![Arg::Reg(1), Arg::Int(PARTY)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(&vm.regs[0..2], &[10, 0], "force-add reports 10 added in reg0; free capacity stays 0");
}

#[test]
fn join_conditions_no_arg_defaults_flip_and_condition_flags() {
    // Fresh Vm: main party (0) has no capacity -> both zero-arg joins are false.
    let mut vm = Vm::new();
    let mut checks = guarded(Op::neg("party_can_join", vec![]), "no_join");
    checks.extend(guarded(Op::neg("party_can_join_as_prisoner", vec![]), "no_prisoner_join"));
    assert!(vm.run_ops(&checks).unwrap());
    assert_eq!((vm.global("no_join"), vm.global("no_prisoner_join")), (1, 1));

    // Seed main party capacity 3/1 with 2 members -> free 1/1: both true.
    let mut vm = Vm::with_seed(
        Seed::new()
            .party_capacity(0, 3, 1)
            .party_members(0, vec![stack(10, 2, 0)])
            // host 5: free companions 2 (5-3), free prisoners 1 (2-1)
            .party_capacity(5, 5, 2)
            .party_members(5, vec![stack(10, 3, 0)])
            .party_prisoners(5, vec![stack(11, 1, 0)])
            // joiner 6: 2 members, 0 prisoners
            .party_members(6, vec![stack(12, 2, 0)])
            // joiner 8: 0 members, 2 prisoners -> normal fails prisoners (1<2)
            .party_prisoners(8, vec![stack(13, 2, 0)])
            // host 9: exactly 0 free (2 members of capacity 2, 0 prisoners)
            .party_capacity(9, 2, 0)
            .party_members(9, vec![stack(10, 2, 0)]),
    );
    vm.parties = vec![5];
    let mut checks = guarded(op("party_can_join", vec![]), "join");
    checks.extend(guarded(op("party_can_join_as_prisoner", vec![]), "join_prisoner"));
    checks.extend(guarded(op("party_can_join_party", vec![Arg::Int(6), Arg::Int(5)]), "normal_ok"));
    checks.extend(guarded(Op::neg("party_can_join_party", vec![Arg::Int(6), Arg::Int(5), Arg::Int(1)]), "flip_fails"));
    checks.extend(guarded(Op::neg("party_can_join_party", vec![Arg::Int(8), Arg::Int(5)]), "prisoners_fail"));
    checks.extend(guarded(Op::neg("party_can_join_party", vec![Arg::Int(6), Arg::Int(9)]), "host_full_fails"));
    checks.extend(guarded(op("party_can_join_party", vec![Arg::Int(8), Arg::Int(5), Arg::Int(1)]), "flip_ok"));
    checks.extend(guarded(op("party_is_active", vec![Arg::Int(5)]), "active"));
    checks.extend(guarded(Op::neg("party_is_active", vec![Arg::Int(6)]), "inactive"));
    assert!(vm.run_ops(&checks).unwrap());
    for flag in [
        "join", "join_prisoner", "normal_ok", "flip_fails", "prisoners_fail", "host_full_fails",
        "flip_ok", "active", "inactive",
    ] {
        assert_eq!(vm.global(flag), 1, "{flag}");
    }
    // this_or_next chain: inactive 01 OR active 5 (true via the second condition).
    let mut or_ops = vec![op("try_begin", vec![])];
    or_ops.push(Op::or("party_is_active", vec![Arg::Int(6)]));
    or_ops.push(op("party_is_active", vec![Arg::Int(5)]));
    or_ops.push(op("assign", vec![global("or_active"), Arg::Int(1)]));
    or_ops.push(op("try_end", vec![]));
    assert!(vm.run_ops(&or_ops).unwrap());
    assert_eq!(vm.global("or_active"), 1);
}

#[test]
fn town_conditions_read_the_recorded_cur_town() {
    let mut vm = Vm::with_seed(Seed::new().party_cur_town(5, 12).party_cur_town(6, -1));
    let mut checks = guarded(op("party_is_in_town", vec![Arg::Int(5), Arg::Int(12)]), "in_town");
    checks.extend(guarded(Op::neg("party_is_in_town", vec![Arg::Int(5), Arg::Int(11)]), "other_town"));
    checks.extend(guarded(Op::neg("party_is_in_town", vec![Arg::Int(6), Arg::Int(12)]), "unplaced_town"));
    checks.extend(guarded(Op::neg("party_is_in_town", vec![Arg::Int(6), Arg::Int(-1)]), "minus_one_not_a_town"));
    checks.extend(guarded(op("party_is_in_any_town", vec![Arg::Int(5)]), "any_yes"));
    checks.extend(guarded(Op::neg("party_is_in_any_town", vec![Arg::Int(6)]), "any_no"));
    assert!(vm.run_ops(&checks).unwrap());
    for flag in ["in_town", "other_town", "unplaced_town", "minus_one_not_a_town", "any_yes", "any_no"] {
        assert_eq!(vm.global(flag), 1, "{flag}");
    }
    // this_or_next chain: party 6 not in town 12 OR party 5 is in town 12.
    let mut or_ops = vec![op("try_begin", vec![])];
    or_ops.push(Op::or("party_is_in_town", vec![Arg::Int(6), Arg::Int(12)]));
    or_ops.push(op("party_is_in_town", vec![Arg::Int(5), Arg::Int(12)]));
    or_ops.push(op("assign", vec![global("or_town"), Arg::Int(1)]));
    or_ops.push(op("try_end", vec![]));
    assert!(vm.run_ops(&or_ops).unwrap());
    assert_eq!(vm.global("or_town"), 1);
}

// ---- attachments -------------------------------------------------------------------

#[test]
fn attach_detach_rank_count_and_collect() {
    let mut vm = Vm::new();
    let ops = vec![
        op("party_get_attached_to", vec![Arg::Reg(0), Arg::Int(7)]),
        op("party_get_num_attached_parties", vec![Arg::Reg(1), Arg::Int(PARTY)]),
        op("party_get_attached_party_with_rank", vec![Arg::Reg(2), Arg::Int(PARTY), Arg::Int(0)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(&vm.regs[0..3], &[-1, 0, -1], "unseen reads no parent, count 0, rank -1");

    let ops = vec![
        op("party_attach_to_party", vec![Arg::Int(7), Arg::Int(PARTY)]),
        op("party_attach_to_party", vec![Arg::Int(8), Arg::Int(PARTY)]),
        op("party_attach_to_party", vec![Arg::Int(9), Arg::Int(PARTY)]),
        op("party_get_attached_to", vec![Arg::Reg(0), Arg::Int(7)]),
        op("party_get_num_attached_parties", vec![Arg::Reg(1), Arg::Int(PARTY)]),
        op("party_get_attached_party_with_rank", vec![Arg::Reg(2), Arg::Int(PARTY), Arg::Int(0)]),
        op("party_get_attached_party_with_rank", vec![Arg::Reg(3), Arg::Int(PARTY), Arg::Int(1)]),
        op("party_get_attached_party_with_rank", vec![Arg::Reg(4), Arg::Int(PARTY), Arg::Int(2)]),
        op("party_get_attached_party_with_rank", vec![Arg::Reg(5), Arg::Int(PARTY), Arg::Int(3)]),
        op("party_get_attached_party_with_rank", vec![Arg::Reg(6), Arg::Int(PARTY), Arg::Int(-1)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(&vm.regs[0..7], &[PARTY, 3, 7, 8, 9, -1, -1], "attach order ranks; out-of-range/negative -> -1");

    // Re-attaching 7 moves it from 42 to 77 (no duplicate, old host shrinks).
    let ops = vec![
        op("party_attach_to_party", vec![Arg::Int(7), Arg::Int(77)]),
        op("party_get_num_attached_parties", vec![Arg::Reg(0), Arg::Int(PARTY)]),
        op("party_get_attached_party_with_rank", vec![Arg::Reg(1), Arg::Int(PARTY), Arg::Int(0)]),
        op("party_get_attached_party_with_rank", vec![Arg::Reg(2), Arg::Int(PARTY), Arg::Int(1)]),
        op("party_get_num_attached_parties", vec![Arg::Reg(3), Arg::Int(77)]),
        op("party_get_attached_party_with_rank", vec![Arg::Reg(4), Arg::Int(77), Arg::Int(0)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(&vm.regs[0..5], &[2, 8, 9, 1, 7]);
    assert_eq!(vm.party_attached_to.get(&7), Some(&77));

    // collect moves direct children 8, 9 of 42 to 99 in order; self-collect no-ops.
    let ops = vec![
        op("party_collect_attachments_to_party", vec![Arg::Int(PARTY), Arg::Int(99)]),
        op("party_get_num_attached_parties", vec![Arg::Reg(0), Arg::Int(99)]),
        op("party_get_attached_party_with_rank", vec![Arg::Reg(1), Arg::Int(99), Arg::Int(0)]),
        op("party_get_attached_party_with_rank", vec![Arg::Reg(2), Arg::Int(99), Arg::Int(1)]),
        op("party_get_attached_to", vec![Arg::Reg(3), Arg::Int(8)]),
        op("party_get_num_attached_parties", vec![Arg::Reg(4), Arg::Int(PARTY)]),
        op("party_collect_attachments_to_party", vec![Arg::Int(99), Arg::Int(99)]),
        op("party_get_num_attached_parties", vec![Arg::Reg(5), Arg::Int(99)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(&vm.regs[0..6], &[2, 8, 9, 99, 0, 2], "self-collect leaves children in place");

    // Collect 99 into 77 appends after existing child 7; detach removes only 8.
    let ops = vec![
        op("party_collect_attachments_to_party", vec![Arg::Int(99), Arg::Int(77)]),
        op("party_get_num_attached_parties", vec![Arg::Reg(0), Arg::Int(77)]),
        op("party_get_attached_party_with_rank", vec![Arg::Reg(1), Arg::Int(77), Arg::Int(0)]),
        op("party_get_attached_party_with_rank", vec![Arg::Reg(2), Arg::Int(77), Arg::Int(1)]),
        op("party_get_attached_party_with_rank", vec![Arg::Reg(3), Arg::Int(77), Arg::Int(2)]),
        op("party_detach", vec![Arg::Int(8)]),
        op("party_get_num_attached_parties", vec![Arg::Reg(4), Arg::Int(77)]),
        op("party_get_attached_to", vec![Arg::Reg(5), Arg::Int(8)]),
        op("party_detach", vec![Arg::Int(8)]),
        op("party_get_num_attached_parties", vec![Arg::Reg(6), Arg::Int(77)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(&vm.regs[0..7], &[3, 7, 8, 9, 2, -1, 2], "collect appends; detach is idempotent");
    assert_eq!(vm.party_attachments.get(&77), Some(&vec![7, 9]));
    assert_eq!(vm.party_attached_to.get(&7), Some(&77));
}

#[test]
fn seeded_attachment_links_are_rebuilt_and_re_seeding_moves_them() {
    let mut vm = Vm::with_seed(Seed::new().party_attachment(7, 42).party_attachment(8, 42));
    assert_eq!(vm.party_attachments.get(&42), Some(&vec![7, 8]));
    assert_eq!(vm.party_attached_to.get(&7), Some(&42));
    vm.apply_seed(Seed::new().party_attachment(7, 77));
    assert_eq!(vm.party_attached_to.get(&7), Some(&77));
    assert_eq!(vm.party_attachments.get(&42), Some(&vec![8]));
    assert_eq!(vm.party_attachments.get(&77), Some(&vec![7]));
}

// ---- battles, joins and DNA --------------------------------------------------------

#[test]
fn battle_opponent_quick_attach_leave_and_end_battle() {
    let mut vm = Vm::new();
    assert_eq!(vm.party_state(PARTY).battle_opponent, -1, "fresh party has no opponent");
    vm.apply_seed(
        Seed::new()
            .party_battle_opponent(PARTY, 77)
            .party_battle_opponent(77, PARTY)
            .party_battle_opponent(5, 6)
            .party_battle_opponent(6, 5),
    );
    let ops = vec![
        op("party_get_battle_opponent", vec![Arg::Reg(0), Arg::Int(PARTY)]),
        op("party_get_battle_opponent", vec![Arg::Reg(1), Arg::Int(77)]),
        op("party_quick_attach_to_current_battle", vec![Arg::Int(PARTY), Arg::Int(0)]),
        op("party_quick_attach_to_current_battle", vec![Arg::Int(77), Arg::Int(1)]),
        op("party_get_battle_opponent", vec![Arg::Reg(2), Arg::Int(PARTY)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(&vm.regs[0..3], &[77, PARTY, 77], "quick attach records the side, opponent unchanged");
    assert_eq!(vm.party_state(PARTY).battle_side, Some(0));
    assert_eq!(vm.party_state(77).battle_side, Some(1));

    let ops = vec![
        op("party_leave_cur_battle", vec![Arg::Int(77)]),
        op("party_get_battle_opponent", vec![Arg::Reg(0), Arg::Int(PARTY)]),
        op("party_get_battle_opponent", vec![Arg::Reg(1), Arg::Int(77)]),
        op("party_get_battle_opponent", vec![Arg::Reg(2), Arg::Int(5)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(&vm.regs[0..3], &[-1, -1, 6], "leave clears the pair and its side records, not another battle");
    assert_eq!(vm.party_state(PARTY).battle_side, None);
    assert_eq!((vm.party_state(77).battle_side, vm.party_state(77).battle_opponent), (None, -1));

    // end_battle on 5 clears 5<->6; get on 77 stays no-battle.
    vm.apply_seed(Seed::new().party_battle_opponent(5, 6).party_battle_opponent(6, 5));
    assert!(vm.run_ops(&[op("party_quick_attach_to_current_battle", vec![Arg::Int(5), Arg::Int(0)]),
                         op("party_end_battle", vec![Arg::Int(5)])]).unwrap());
    assert_eq!(vm.party_state(5).battle_opponent, -1);
    assert_eq!(vm.party_state(6).battle_opponent, -1, "reciprocal link cleared");
    assert_eq!(vm.party_state(5).battle_side, None);
    // Unseen party end/leave is a harmless no-op.
    assert!(vm.run_ops(&[op("party_end_battle", vec![Arg::Int(404)])]).unwrap());
    assert!(vm.run_ops(&[op("party_leave_cur_battle", vec![Arg::Int(404)])]).unwrap());
}

#[test]
fn dna_getters_always_write_zero_and_join_ops_record_dispatch_only() {
    let mut vm = Vm::with_seed(Seed::new().party_members(PARTY, vec![stack(9, 4, 0)]));
    vm.regs[0] = 123;
    vm.regs[1] = 456;
    vm.regs[2] = 846;
    let ops = vec![
        op("party_stack_get_troop_dna", vec![Arg::Reg(0), Arg::Int(PARTY), Arg::Int(0)]),
        op("party_prisoner_stack_get_troop_dna", vec![Arg::Reg(1), Arg::Int(PARTY), Arg::Int(0)]),
        op("party_stack_get_troop_dna", vec![Arg::Reg(2), Arg::Int(PARTY), Arg::Int(99)]),
        op("party_prisoner_stack_get_troop_dna", vec![Arg::Reg(3), Arg::Int(PARTY), Arg::Int(-1)]),
        op("party_join", vec![]),
        op("party_join_as_prisoner", vec![]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(&vm.regs[0..4], &[0, 0, 0, 0], "DNA deterministic default 0 for existing/missing stacks");
    assert_eq!(vm.party_join_calls, vec![false, true]);
    assert!(vm.party_attached_to.is_empty() && vm.party_states.is_empty(), "join dispatch changed no party state");
}

// ---- wounded-first removal, XP, upgrades, templates, relocate -----------------------

#[test]
fn remove_members_wounded_first_takes_wounded_before_healthy_and_reports_reg0() {
    let mut vm = Vm::with_seed(Seed::new().party_members(PARTY, vec![stack(9, 10, 4), stack(10, 2, 0)]));
    // Capture reg0 after each call; prefill it to prove the op overwrites it.
    let run = |vm: &mut Vm, number: i64, troop: i64| -> i64 {
        vm.regs[0] = 777;
        assert!(vm.run_ops(&[op("party_remove_members_wounded_first", vec![Arg::Int(PARTY), Arg::Int(troop), Arg::Int(number)])]).unwrap());
        vm.regs[0]
    };
    assert_eq!(run(&mut vm, 0, 9), 0, "zero removes nothing");
    assert_eq!(run(&mut vm, -5, 9), 0, "negative removes nothing");
    assert_eq!(vm.party_member_stacks[&PARTY][0], stack(9, 10, 4));
    assert_eq!(run(&mut vm, 3, 9), 3, "3 wounded leave first");
    assert_eq!(vm.party_member_stacks[&PARTY][0], stack(9, 7, 1));
    assert_eq!(run(&mut vm, 6, 9), 6, "last wounded + 5 healthy");
    assert_eq!(vm.party_member_stacks[&PARTY][0], stack(9, 1, 0));
    assert_eq!(run(&mut vm, 5, 9), 1, "asks 5, only 1 existed");
    assert!(vm.party_member_stacks[&PARTY].iter().all(|s| s.troop != 9), "empty stack removed");
    assert_eq!(run(&mut vm, 1, 9), 0, "absent stack removes nothing");
    assert_eq!(run(&mut vm, 1, 10), 1, "other stack untouched");
    assert_eq!(run(&mut vm, 1, 404), 0, "absent troop removes nothing");
}

#[test]
fn xp_accumulates_per_party_and_per_existing_stack_and_upgrade_records_path() {
    let mut vm = Vm::with_seed(Seed::new().party_members(PARTY, vec![stack(9, 4, 0), stack(10, 2, 0)]));
    let ops = vec![
        op("party_add_xp", vec![Arg::Int(PARTY), Arg::Int(10)]),
        op("party_add_xp", vec![Arg::Int(PARTY), Arg::Int(-3)]),
        op("party_add_xp_to_stack", vec![Arg::Int(PARTY), Arg::Int(0), Arg::Int(15)]),
        op("party_add_xp_to_stack", vec![Arg::Int(PARTY), Arg::Int(0), Arg::Int(5)]),
        op("party_add_xp_to_stack", vec![Arg::Int(PARTY), Arg::Int(1), Arg::Int(-2)]),
        op("party_add_xp_to_stack", vec![Arg::Int(PARTY), Arg::Int(9), Arg::Int(100)]),
        op("party_add_xp_to_stack", vec![Arg::Int(PARTY), Arg::Int(-1), Arg::Int(100)]),
        op("party_upgrade_with_xp", vec![Arg::Int(PARTY), Arg::Int(50), Arg::Int(1)]),
        op("party_upgrade_with_xp", vec![Arg::Int(PARTY), Arg::Int(7), Arg::Int(2)]),
        op("party_upgrade_with_xp", vec![Arg::Int(PARTY), Arg::Int(0), Arg::Int(0)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    let st = vm.party_state(PARTY);
    assert_eq!(st.xp, 10 - 3 + 50 + 7, "party_add_xp and upgrade_with_xp both add to the total");
    assert_eq!(st.stack_xp.get(&0), Some(&20));
    assert_eq!(st.stack_xp.get(&1), Some(&-2));
    assert_eq!(st.stack_xp.len(), 2, "absent/negative stack indexes are no-ops");
    assert_eq!(vm.party_upgrade_calls, vec![(PARTY, 50, 1), (PARTY, 7, 2), (PARTY, 0, 0)]);
    // Wrapping boundary: max + 1 does not panic; roster stacks are never rewritten.
    let mut vm = Vm::with_seed(Seed::new().party_members(PARTY, vec![stack(9, 4, 0)]));
    assert!(vm.run_ops(&[
        op("party_add_xp", vec![Arg::Int(PARTY), Arg::Int(i64::MAX)]),
        op("party_add_xp", vec![Arg::Int(PARTY), Arg::Int(1)]),
    ]).unwrap());
    assert_eq!(vm.party_state(PARTY).xp, i64::MIN);
    assert_eq!(vm.party_member_stacks[&PARTY][0], stack(9, 4, 0), "upgrade never rewrites roster stacks");
}

#[test]
fn add_template_and_relocate_record_dispatch_and_move_to_target_position() {
    let mut vm = Vm::new();
    let ops = vec![
        op("party_add_template", vec![Arg::Int(PARTY), Arg::Int(9)]),
        op("party_add_template", vec![Arg::Int(PARTY), Arg::Int(9), Arg::Int(1)]),
        op("party_add_template", vec![Arg::Int(PARTY), Arg::Int(9), Arg::Int(0)]),
        op("party_add_template", vec![Arg::Int(PARTY), Arg::Int(9), Arg::Int(7)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.party_template_adds, vec![(PARTY, 9, 0), (PARTY, 9, 1), (PARTY, 9, 0), (PARTY, 9, 7)]);
    assert!(vm.party_member_stacks.is_empty(), "no template composition table in the sim: roster unchanged");

    vm.apply_seed(Seed::new().party_position(1, placed(1_000_000, 2_000_000)));
    let ops = vec![
        op("party_relocate_near_party", vec![Arg::Int(2), Arg::Int(1), Arg::Int(3)]),
        op("party_get_position", vec![Arg::Name("pos0".into()), Arg::Int(2)]),
        op("party_relocate_near_party", vec![Arg::Int(3), Arg::Int(99), Arg::Int(0)]),
        op("party_get_position", vec![Arg::Name("pos1".into()), Arg::Int(3)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.party_position(2), placed(1_000_000, 2_000_000));
    assert_eq!(vm.positions[0], placed(1_000_000, 2_000_000));
    assert_eq!(vm.party_position(3), Pos::default(), "unseen target has the zero position");
    assert_eq!(vm.party_relocate_calls, vec![(2, 1, 3), (3, 99, 0)]);
}

// ---- driver table, arity, targets and flags ----------------------------------------

/// One valid call per new op (for condition ops the result is a bool; these
/// args make every call complete without error).
fn driver_args(name: &str) -> Vec<Arg> {
    let d = Arg::Reg(0);
    let i = |n: i64| Arg::Int(n);
    match name {
        // 0 args
        "party_can_join" | "party_can_join_as_prisoner" | "party_join"
        | "party_join_as_prisoner" => vec![],
        // 1 arg
        "party_detach" | "party_clear_particle_systems" | "party_leave_cur_battle"
        | "party_end_battle" | "party_is_active" | "party_is_in_any_town"
        | "party_get_ignore_with_player_party" => vec![i(1)],
        // 2 args, destination first
        "party_get_attached_to" | "party_get_battle_opponent" | "party_get_cur_town"
        | "party_get_current_terrain" | "party_get_free_companions_capacity"
        | "party_get_free_prisoners_capacity" | "party_get_helpfulness" | "party_get_icon"
        | "party_get_morale" | "party_get_num_attached_parties" | "party_get_template_id" => {
            vec![d, i(1)]
        }
        // 2 args, statements / conditions
        "party_add_particle_system" | "party_set_faction" | "party_set_marshall"
        | "party_set_aggressiveness" | "party_set_courage" | "party_set_bandit_attraction"
        | "party_set_helpfulness" | "party_set_ignore_with_player_party" | "party_set_icon"
        | "party_set_banner_icon" | "party_set_name" | "party_add_xp" | "party_set_morale"
        | "party_set_next_battle_simulation_time" | "party_set_note_available"
        | "party_set_extra_text" | "party_attach_to_party" | "party_ignore_player"
        | "party_quick_attach_to_current_battle" | "party_add_template"
        | "party_can_join_party" | "party_collect_attachments_to_party"
        | "party_is_in_town" => vec![i(1), i(2)],
        // 3 args
        "party_set_flags" => vec![i(1), i(2), i(3)],
        "party_remove_members_wounded_first" => vec![i(1), i(2), i(3)],
        "party_relocate_near_party" => vec![i(1), i(2), i(3)],
        "party_add_xp_to_stack" => vec![i(1), i(0), i(5)],
        "party_upgrade_with_xp" => vec![i(1), i(10), i(0)],
        "party_get_skill_level" | "party_get_attached_party_with_rank"
        | "party_template_get_slot" | "party_template_slot_eq" | "party_template_slot_ge" => {
            vec![d, i(1), i(2)]
        }
        "party_stack_get_troop_dna" | "party_prisoner_stack_get_troop_dna" => vec![d, i(1), i(0)],
        "party_template_set_slot" => vec![i(1), i(1), i(2)],
        // 6 args
        "party_set_extra_icon" => vec![i(1), i(2), i(3), i(4), i(5), i(6)],
        other => panic!("no driver args for {other}"),
    }
}

#[test]
fn all_59_v02_ops_are_supported_classified_and_execute_through_the_driver() {
    assert_eq!(NEW_OPS.len(), 59, "SIM_EKSIK V02 list size");
    let unique: BTreeSet<&str> = NEW_OPS.iter().copied().collect();
    assert_eq!(unique.len(), NEW_OPS.len(), "no duplicate names in the V02 list");
    let mut supported: BTreeSet<&str> = BTreeSet::new();
    for (_, ops) in uw_sim::op_classes() {
        supported.extend(ops.iter().copied());
    }
    for name in NEW_OPS {
        assert!(supported_ops().contains(name), "{name} is in supported_ops()");
        assert!(supported.contains(name), "{name} is classified for uw sim --list");
        let mut vm = Vm::new();
        let result = vm.run_ops(&[op(name, driver_args(name))]);
        assert!(result.is_ok(), "{name} driver call failed: {result:?}");
    }
}

#[test]
fn every_kit_party_native_is_now_supported() {
    // Cross-check against kit-meta/easy/ops.json: after V02 there must be no
    // `party_*` kit native left outside supported_ops().
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../kit-meta/easy/ops.json");
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let mut kit_party = Vec::new();
    for line in text.lines() {
        let line = line.trim_start();
        if let Some(rest) = line.strip_prefix("\"native\": \"")
            && let Some(end) = rest.find('"') {
                let native = &rest[..end];
                if native.starts_with("party_") {
                    kit_party.push(native);
                }
            }
    }
    assert_eq!(kit_party.len(), 93, "kit has 93 party_* natives (SIM_EKSIK §4: 93 total, 59 added)");
    let missing: Vec<&&str> = kit_party.iter().filter(|n| !supported_ops().contains(n)).collect();
    assert!(missing.is_empty(), "unsupported party_* kit natives remain: {missing:?}");
    assert_eq!(uw_sim::sim_only_ops(), &["str_store_result_string"]);
}

#[test]
fn wrong_arity_is_refused_for_every_party_op_and_optional_ranges_are_bounded() {
    for name in NEW_OPS {
        let args = driver_args(name);
        let optional = matches!(*name, "party_add_template" | "party_can_join_party");
        if optional {
            // explicit tests below
            continue;
        }
        let wrong_len = if args.is_empty() { 1 } else { args.len() - 1 };
        let wrong: Vec<Arg> = (0..wrong_len).map(|_| Arg::Int(0)).collect();
        let expected = match args.len() {
            0 => "exact",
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
    for name in ["party_add_template", "party_can_join_party"] {
        let mut vm = Vm::new();
        assert_eq!(
            vm.run_ops(&[op(name, vec![Arg::Int(1)])]),
            Err(SimError::BadArity { op: name.to_owned(), expected: ">=2", got: 1 }),
            "{name} too few"
        );
        assert_eq!(
            vm.run_ops(&[op(name, vec![Arg::Int(1), Arg::Int(2), Arg::Int(3), Arg::Int(4)])]),
            Err(SimError::BadArity { op: name.to_owned(), expected: "2..=3", got: 4 }),
            "{name} too many"
        );
    }
}

#[test]
fn getter_destinations_and_condition_ops_refuse_bad_operands_and_flags() {
    let getters = [
        "party_get_attached_party_with_rank",
        "party_get_attached_to",
        "party_get_battle_opponent",
        "party_get_cur_town",
        "party_get_current_terrain",
        "party_get_free_companions_capacity",
        "party_get_free_prisoners_capacity",
        "party_get_helpfulness",
        "party_get_icon",
        "party_get_morale",
        "party_get_num_attached_parties",
        "party_get_skill_level",
        "party_get_template_id",
        "party_stack_get_troop_dna",
        "party_prisoner_stack_get_troop_dna",
        "party_template_get_slot",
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
    // Out-of-range register operand is refused before the op runs.
    let mut vm = Vm::new();
    assert_eq!(
        vm.run_ops(&[op("party_get_morale", vec![Arg::Reg(128), Arg::Int(1)])]),
        Err(SimError::BadTarget { op: "party_get_morale".into(), arg: "reg128".into() })
    );
    // Conditional-only ops must be callable as conditions (they return bool).
    for name in [
        "party_can_join", "party_can_join_as_prisoner", "party_can_join_party",
        "party_is_active", "party_is_in_any_town", "party_is_in_town",
        "party_template_slot_eq", "party_template_slot_ge",
    ] {
        let mut vm = Vm::new();
        let result = vm.run_ops(&[op(name, driver_args(name))]);
        assert!(matches!(result, Ok(true) | Ok(false)), "{name} returns a condition result, got {result:?}");
    }
    // neg / this_or_next on unconditional statement ops are refused.
    let mut vm = Vm::new();
    assert_eq!(
        vm.run_ops(&[Op::neg("party_set_name", vec![Arg::Int(1), Arg::Text("@x".into())])]),
        Err(SimError::BadTarget { op: "party_set_name".into(), arg: "neg".into() })
    );
    assert_eq!(
        vm.run_ops(&[Op::or("party_detach", vec![Arg::Int(1)])]),
        Err(SimError::BadTarget { op: "party_detach".into(), arg: "this_or_next".into() })
    );
}

#[test]
fn companion_counts_and_companion_stacks_include_regular_troops() {
    // The kit meanings: companions are the party's non-prisoner member stacks of
    // any troop type; companion stacks are every member stack (heroes and regulars).
    let mut vm = Vm::with_seed(Seed::new().party_members(
        PARTY,
        vec![
            PartyStack { troop: 5, count: 1, wounded: 0 },
            PartyStack { troop: 9, count: 10, wounded: 0 },
        ],
    ));
    let ops = vec![
        op("party_get_num_companions", vec![global("n"), Arg::Int(PARTY)]),
        op("party_get_num_companion_stacks", vec![global("stacks"), Arg::Int(PARTY)]),
        op("party_count_companions_of_type", vec![global("regular"), Arg::Int(PARTY), Arg::Int(9)]),
        op("party_count_companions_of_type", vec![global("hero"), Arg::Int(PARTY), Arg::Int(5)]),
        op("party_count_members_of_type", vec![global("members"), Arg::Int(PARTY), Arg::Int(9)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.global("n"), 11, "1 hero + 10 regular members");
    assert_eq!(vm.global("stacks"), 2, "two member stacks");
    assert_eq!(
        (vm.global("regular"), vm.global("hero"), vm.global("members")),
        (10, 1, 10),
        "companions of a type counts regular troops too, not only seeded heroes"
    );
}

#[test]
fn default_seed_keeps_every_new_party_state_neutral() {
    let seeded = Vm::with_seed(Seed::default());
    let plain = Vm::new();
    assert_eq!(seeded.party_states, plain.party_states);
    assert_eq!(seeded.party_attached_to, plain.party_attached_to);
    assert_eq!(seeded.party_attachments, plain.party_attachments);
    assert_eq!(seeded.party_join_calls, plain.party_join_calls);
    assert_eq!(seeded.party_template_adds, plain.party_template_adds);
    assert_eq!(seeded.party_relocate_calls, plain.party_relocate_calls);
    assert_eq!(seeded.party_upgrade_calls, plain.party_upgrade_calls);
    assert_eq!(seeded.party_state(PARTY), Default::default());
}


/// The room in the player's own party is what the module's script answers; nothing the script uses is left behind.
#[test]
fn the_players_party_holds_what_the_module_says() {
    let mut vm = Vm::new();
    vm.add_script("game_get_party_companion_limit", vec![op("assign", vec![Arg::Reg(0), Arg::Int(30)]), op("set_trigger_result", vec![Arg::Reg(0)])]);
    let ask = |party: i64| op("party_get_free_companions_capacity", vec![Arg::Reg(7), Arg::Int(party)]);
    vm.regs[0] = 5;
    assert!(vm.run_ops(&[ask(0)]).unwrap());
    assert_eq!((vm.regs[7], vm.regs[0], vm.trigger_result), (30, 5, 0));
    assert!(vm.run_ops(&[op("party_add_members", vec![Arg::Int(0), Arg::Int(9), Arg::Int(4)]), ask(0)]).unwrap());
    assert_eq!(vm.regs[7], 26);
    // another party's is what the host has set
    assert!(vm.run_ops(&[ask(99)]).unwrap());
    assert_eq!(vm.regs[7], 0);
}
