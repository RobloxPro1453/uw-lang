//! SAL-C07 (ROADMAP H5): `uw_sim` coverage list, class by class.
//!
//! The classes are the comment groups of `supported_ops()` in
//! `crates/uw_sim/src/ops.rs` (1061 classified names after V09: 1058 callable
//! kit natives from `kit-meta/easy/ops.json` plus the macro aliases
//! `neq`/`lt`/`le`; the kit prefix flags `neg`/`this_or_next` are not
//! callable ops). Per class there is
//! one scenario test: a small program shaped like lowered mod code, chaining
//! the class's ops and asserting only the state they leave behind. The
//! inventory test at the bottom pins the class lists as a partition of
//! `supported_ops()` — with exactly one documented exception: the sim-only
//! inverse `str_store_result_string` (no kit native; it loads
//! `Vm.result_string` into a string register for the caller side of a
//! `-> text` hook) may appear in `supported_ops()` from the text-windows
//! lane. It is the only unclassified name allowed, pending its own class
//! scenario; any other unclassified op fails the inventory loudly. The
//! same classification lives in `uw_sim::op_classes()` for `uw sim --list`;
//! the inventory test pins the library lists to the constants below.
//!
//! | # | class (supported_ops group) | ops | scenario test |
//! |---|---|---:|---|
//! | 1 | Assignment & arithmetic | 33 | `class01_arithmetic_...` |
//! | 2 | Control flow & scripts | 15 | `class02_control_...` (x2) |
//! | 3 | Conditions | 12 | `class03_conditions_...` |
//! | 4 | Slots (6 spaces x set/get/eq/ge) | 24 | `class04_slots_...` |
//! | 5 | Strings | 17 | `class05_strings_...` |
//! | 6 | Positions | 35 | `class06_positions_...` |
//! | 7 | Party map AI | 9 | `class07_party_ai_...` |
//! | 8 | Factions, relations & troop gear | 6 | `class08_factions_...` |
//! | 9 | Quest lifecycle | 7 | `class09_quest_lifecycle_...` |
//! | 10 | Menus & screens | 14 | `class10_menus_screens_...` |
//! | 11 | Time & messages | 14 | `class11_time_messages_...` |
//! | 12 | Party rosters | 21 | `class12_party_roster_...` |
//! | 13 | Character level & gold | 6 | `class13_character_...` |
//! | 14 | Presentation overlays | 45 | `class14_overlays_...` |
//! | 15 | Tableau cursor | 26 | `class15_tableau_...` |
//! | 16 | Scene-prop instances | 42 | `class16_scene_props_...` |
//! | 17 | Party state, templates, attachments & battles | 59 | `class17_party_state_...` |
//! | 18 | Troop state, inventory & traits | 43 | `class18_troop_state_...` |
//! | 19 | Agent state, combat, AI & equipment | 112 | `class19_agent_state_...` |
//! | 20 | Mission talk, time speed, camera & template overrides | 21 | `class20_mission_state_...` |
//! | 21 | Text stores, dialogs, tutorial messages & talk info | 28 | `class21_text_messages_...` |
//! | 22 | Item record readers, properties & capability conditions | 28 | `class22_item_records_...` |
//! | 23 | Faction, quest & scene records and instance access | 21 | `class23_faction_quest_scene_...` |
//!
//! V09 completed the remaining 421 callable kit natives (new `v09_*` classes,
//! pins and driver tests in `tests/v09_ops.rs`); only the two prefix flags
//! `neg`/`this_or_next` stay outside `supported_ops()` by design. The historic
//! `#[ignore]` tests below remain as desired-scenario notes (see V09 tests):
//! scene-prop record
//! properties and the V09 troop XP/health readers (`store_troop_health`),
//! screen/face/player property
//! classes (`change_screen_map`, `face_keys_get_age`),
//! multiplayer/server/team (game-owned; `[DENEY]` per ROADMAP H risks),
//! random beyond the seeded channel (`store_random_in_range` reads the
//! seeded stream; engine-stream parity is not claimed), position extras
//! (`position_get_distance_to_terrain`), spawn (`spawn_around_party`), the unevidenced
//! quest pair (`check_quest_finished`, `setup_quest_text` — finished vs
//! concluded is not distinguished in the repo docs, `ops.rs`) and party movement
//! over time (speed/pathing are engine-owned; the current-pair getters read the
//! recorded dispatch — divergence rules have no kit evidence).
//! This file proves the supported classes only; it does not raise the
//! 1060-op coverage number.

#![allow(clippy::field_reassign_with_default)]

use uw_sim::{
    supported_ops, AgentState, Arg, ItemStats, Op, PartyExtraIcon, PartyStack, Pos, Seed, SimError,
    SlotSpace, Vm, SF_NO_HORSES, TF_GUARANTEE_HORSE, TF_GUARANTEE_RANGED, TF_MOUNTED,
};

mod common;
use common::{global, guarded, local, name, op, pos_reg, sreg};

fn run_ok(vm: &mut Vm, ops: &[Op]) {
    assert!(vm.run_ops(ops).expect("the scenario runs cleanly"), "the whole block completes");
}

// ---- class 1: assignment & arithmetic ------------------------------------

#[test]
fn class01_arithmetic_scenario_price_chain_with_fixed_point_and_bit_flags() {
    let mut vm = Vm::new();
    let ops = vec![
        // store_* forms: each result kept in its own global
        op("assign", vec![Arg::Reg(0), Arg::Int(20)]),
        op("store_add", vec![global("add"), Arg::Reg(0), Arg::Int(7)]),
        op("store_sub", vec![global("sub"), Arg::Reg(0), Arg::Int(8)]),
        op("store_mul", vec![global("mul"), Arg::Reg(0), Arg::Int(3)]),
        op("store_div", vec![global("div"), Arg::Int(23), Arg::Int(5)]),
        op("store_mod", vec![global("mod"), Arg::Int(23), Arg::Int(5)]),
        op("store_and", vec![global("and"), Arg::Int(0b1101), Arg::Int(0b1011)]),
        op("store_or", vec![global("or"), Arg::Int(0b1100), Arg::Int(0b0011)]),
        // The trig ops use the current fixed point multiplier: declare the
        // ×1000 precision these milli-degree inputs are written in first
        // (at the engine default ×1, 90_000 would be ninety thousand degrees).
        op("set_fixed_point_multiplier", vec![Arg::Int(1000)]),
        // trig store_* (fixed point degrees): sin90=1000, atan2(0,-1)=180000
        op("store_sin", vec![global("sin90"), Arg::Int(90_000)]),
        op("store_cos", vec![global("cos180"), Arg::Int(180_000)]),
        op("store_tan", vec![global("tan45"), Arg::Int(45_000)]),
        op("store_asin", vec![global("asin_half"), Arg::Int(500)]),
        op("store_acos", vec![global("acos_half"), Arg::Int(500)]),
        op("store_atan", vec![global("atan1"), Arg::Int(1000)]),
        op("store_atan2", vec![global("atan2_neg"), Arg::Int(0), Arg::Int(-1000)]),
        // seeded stream (default seed): first draws are pinned by the unit test in ops.rs
        op("store_random_in_range", vec![global("rnd_a"), Arg::Int(10), Arg::Int(20)]),
        op("store_random", vec![global("rnd_b"), Arg::Int(100)]),
        // val_* chain on $wage: 100 +50 -30 x2 /4 %50 -> clamp, min/max in between
        op("assign", vec![global("wage"), Arg::Int(100)]),
        op("val_add", vec![global("wage"), Arg::Int(50)]),
        op("val_sub", vec![global("wage"), Arg::Int(30)]),
        op("val_mul", vec![global("wage"), Arg::Int(2)]),
        op("val_div", vec![global("wage"), Arg::Int(4)]),
        op("val_mod", vec![global("wage"), Arg::Int(50)]),
        op("val_min", vec![global("wage"), Arg::Int(20)]),
        op("val_max", vec![global("wage"), Arg::Int(33)]),
        op("val_clamp", vec![global("wage"), Arg::Int(0), Arg::Int(40)]),
        // clamp's upper bound is exclusive: 99 in [0,10) lands on 9
        op("assign", vec![global("hi"), Arg::Int(99)]),
        op("val_clamp", vec![global("hi"), Arg::Int(0), Arg::Int(10)]),
        // abs + the bit family (eligibility flags a mod script packs into one int)
        op("assign", vec![global("neg"), Arg::Int(-42)]),
        op("val_abs", vec![global("neg")]),
        op("assign", vec![global("bits"), Arg::Int(0b1010)]),
        op("val_and", vec![global("bits"), Arg::Int(0b1100)]),
        op("val_or", vec![global("bits"), Arg::Int(1)]),
        op("val_lshift", vec![global("bits"), Arg::Int(2)]),
        op("val_rshift", vec![global("bits"), Arg::Int(1)]),
        // fixed point: the UW thousandths shape (x1000 in, back out whole)
        op("set_fixed_point_multiplier", vec![Arg::Int(1000)]),
        op("assign", vec![Arg::Reg(1), Arg::Int(7)]),
        op("convert_to_fixed_point", vec![Arg::Reg(1)]),
        op("assign", vec![Arg::Reg(2), Arg::Reg(1)]),
        op("convert_from_fixed_point", vec![Arg::Reg(2)]),
    ];
    run_ok(&mut vm, &ops);
    assert_eq!(vm.global("add"), 27);
    assert_eq!(vm.global("sub"), 12);
    assert_eq!(vm.global("mul"), 60);
    assert_eq!(vm.global("div"), 4);
    assert_eq!(vm.global("mod"), 3);
    assert_eq!(vm.global("and"), 0b1001);
    assert_eq!(vm.global("or"), 0b1111);
    assert_eq!(vm.global("sin90"), 1000);
    assert_eq!(vm.global("cos180"), -1000);
    assert_eq!(vm.global("tan45"), 1000);
    assert_eq!(vm.global("asin_half"), 30_000);
    assert_eq!(vm.global("acos_half"), 60_000);
    assert_eq!(vm.global("atan1"), 45_000);
    assert_eq!(vm.global("atan2_neg"), 180_000);
    assert_eq!(vm.global("rnd_a"), 14);
    assert_eq!(vm.global("rnd_b"), 20);
    assert_eq!(vm.global("wage"), 33, "100+50-30=120, x2=240, /4=60, %50=10, min(20)=10, max(33)=33, clamp[0,40)=33");
    assert_eq!(vm.global("hi"), 9, "upper-exclusive clamp");
    assert_eq!(vm.global("neg"), 42);
    assert_eq!(vm.global("bits"), 18, "((0b1010 & 0b1100) | 1) << 2 >> 1 = 18");
    assert_eq!(&vm.regs[1..3], &[7000, 7], "fixed-point round trip at x1000");
    assert_eq!(vm.fixed_point_multiplier, 1000);
}

// ---- class 2: control flow & scripts --------------------------------------

#[test]
fn class02_control_scenario_loops_over_roster_then_branch_on_the_total() {
    let mut vm = Vm::new();
    vm.agents = vec![10, 20, 30];
    vm.parties = vec![100, 200];
    let ops = vec![
        op("assign", vec![global("total"), Arg::Int(0)]),
        op("assign", vec![global("turns"), Arg::Int(0)]),
        // range 1..4 -> 1+2+3
        op("try_for_range", vec![local("n"), Arg::Int(1), Arg::Int(4)]),
        op("val_add", vec![global("total"), local("n")]),
        op("val_add", vec![global("turns"), Arg::Int(1)]),
        Op::new("try_end", vec![]),
        // backwards 0..3 -> 2+1+0
        op("try_for_range_backwards", vec![local("m"), Arg::Int(0), Arg::Int(3)]),
        op("val_add", vec![global("total"), local("m")]),
        Op::new("try_end", vec![]),
        // roster-shaped loops
        op("try_for_agents", vec![local("a")]),
        op("val_add", vec![global("total"), local("a")]),
        Op::new("try_end", vec![]),
        op("try_for_parties", vec![local("p")]),
        op("val_add", vec![global("total"), local("p")]),
        Op::new("try_end", vec![]),
        // branch on the accumulated total
        Op::new("try_begin", vec![]),
        op("eq", vec![global("total"), Arg::Int(369)]),
        op("assign", vec![global("branch"), Arg::Int(1)]),
        Op::new("else_try", vec![]),
        op("assign", vec![global("branch"), Arg::Int(2)]),
        Op::new("try_end", vec![]),
    ];
    run_ok(&mut vm, &ops);
    assert_eq!(vm.global("total"), 369, "6 (range) + 3 (backwards) + 60 (agents) + 300 (parties)");
    assert_eq!(vm.global("turns"), 3);
    assert_eq!(vm.global("branch"), 1);
}

#[test]
fn class02_control_scenario_script_params_trigger_params_and_result_channels() {
    let mut vm = Vm::new();
    vm.trigger_params = vec![5, 6, 7];
    vm.add_script(
        "quote",
        vec![
            op("store_script_param_1", vec![local("a")]),
            op("store_script_param_2", vec![local("b")]),
            op("store_script_param", vec![local("c"), Arg::Int(3)]),
            op("store_trigger_param_1", vec![local("t1")]),
            op("store_trigger_param", vec![local("t2"), Arg::Int(2)]),
            op("store_add", vec![Arg::Reg(0), local("a"), local("b")]),
            op("val_add", vec![Arg::Reg(0), local("c")]),
            op("val_add", vec![Arg::Reg(0), local("t1")]),
            op("val_add", vec![Arg::Reg(0), local("t2")]),
            op("str_store_string", vec![sreg(37), Arg::Text("@{reg0}".into())]),
            op("set_result_string", vec![sreg(37)]),
            op("set_trigger_result", vec![Arg::Reg(0)]),
        ],
    );
    vm.add_script(
        "is_positive",
        vec![
            op("store_script_param_1", vec![local("n")]),
            op("gt", vec![local("n"), Arg::Int(0)]),
        ],
    );
    let ops = vec![
        op("call_script", vec![name("script_quote"), Arg::Int(100), Arg::Int(20), Arg::Int(3)]),
        op("assign", vec![global("answer"), Arg::Reg(0)]),
        // a can-fail script as a condition: the -3 call sends to else_try
        Op::new("try_begin", vec![]),
        op("call_script", vec![name("script_is_positive"), Arg::Int(-3)]),
        op("assign", vec![global("cf"), Arg::Int(1)]),
        Op::new("else_try", vec![]),
        op("call_script", vec![name("script_is_positive"), Arg::Int(3)]),
        op("assign", vec![global("cf"), Arg::Int(2)]),
        Op::new("try_end", vec![]),
    ];
    run_ok(&mut vm, &ops);
    assert_eq!(vm.global("answer"), 134, "100+20+3 script params plus trigger params 5+6");
    assert_eq!(vm.trigger_result, 134, "the `-> number` hook channel");
    assert_eq!(vm.result_string, "134", "the `-> text` hook channel");
    assert_eq!(vm.global("cf"), 2, "call_script failure routed to else_try, success stayed");
}

// ---- class 3: conditions ---------------------------------------------------

#[test]
fn class03_conditions_scenario_reward_eligibility_guards() {
    let mut vm = Vm::with_seed(
        Seed::new()
            .hero_troop(42)
            .active_quest(10)
            .succeeded_quest(11)
            .concluded_quest(12),
    );
    let mut ops = Vec::new();
    ops.extend(guarded(op("eq", vec![Arg::Int(5), Arg::Int(5)]), "eq_ok"));
    ops.extend(guarded(op("eq", vec![Arg::Int(5), Arg::Int(6)]), "eq_bad"));
    ops.extend(guarded(op("neq", vec![Arg::Int(5), Arg::Int(6)]), "neq_ok"));
    ops.extend(guarded(op("neq", vec![Arg::Int(5), Arg::Int(5)]), "neq_bad"));
    ops.extend(guarded(op("gt", vec![Arg::Int(7), Arg::Int(6)]), "gt_ok"));
    ops.extend(guarded(op("gt", vec![Arg::Int(7), Arg::Int(7)]), "gt_bad"));
    ops.extend(guarded(op("ge", vec![Arg::Int(7), Arg::Int(7)]), "ge_ok"));
    ops.extend(guarded(op("lt", vec![Arg::Int(6), Arg::Int(7)]), "lt_ok"));
    ops.extend(guarded(op("lt", vec![Arg::Int(7), Arg::Int(7)]), "lt_bad"));
    ops.extend(guarded(op("le", vec![Arg::Int(7), Arg::Int(7)]), "le_ok"));
    ops.extend(guarded(op("is_between", vec![Arg::Int(5), Arg::Int(5), Arg::Int(6)]), "between_lo_ok"));
    ops.extend(guarded(op("is_between", vec![Arg::Int(6), Arg::Int(5), Arg::Int(6)]), "between_hi_bad"));
    ops.extend(guarded(op("troop_is_hero", vec![Arg::Int(42)]), "hero_ok"));
    ops.extend(guarded(Op::neg("troop_is_hero", vec![Arg::Int(7)]), "not_hero_ok"));
    ops.extend(guarded(op("check_quest_active", vec![Arg::Int(10)]), "q_active"));
    ops.extend(guarded(op("check_quest_succeeded", vec![Arg::Int(11)]), "q_succeeded"));
    ops.extend(guarded(op("check_quest_failed", vec![Arg::Int(11)]), "q_failed_bad"));
    ops.extend(guarded(op("check_quest_concluded", vec![Arg::Int(12)]), "q_concluded"));
    run_ok(&mut vm, &ops);
    for flag in ["eq_ok", "neq_ok", "gt_ok", "ge_ok", "lt_ok", "le_ok", "between_lo_ok", "hero_ok", "not_hero_ok", "q_active", "q_succeeded", "q_concluded"] {
        assert_eq!(vm.global(flag), 1, "{flag} must hold");
    }
    for flag in ["eq_bad", "neq_bad", "gt_bad", "lt_bad", "between_hi_bad", "q_failed_bad"] {
        assert_eq!(vm.global(flag), 0, "{flag} must not hold (boundaries are as strict as the kit's)");
    }
}

// ---- class 4: slots --------------------------------------------------------

#[test]
fn class04_slots_scenario_same_entity_and_slot_in_six_spaces() {
    let mut vm = Vm::new();
    // entity 4, slot 2 in every space: the space alone separates the values.
    let mut ops = vec![
        op("troop_set_slot", vec![Arg::Int(4), Arg::Int(2), Arg::Int(11)]),
        op("party_set_slot", vec![Arg::Int(4), Arg::Int(2), Arg::Int(22)]),
        op("agent_set_slot", vec![Arg::Int(4), Arg::Int(2), Arg::Int(33)]),
        op("faction_set_slot", vec![Arg::Int(4), Arg::Int(2), Arg::Int(44)]),
        op("item_set_slot", vec![Arg::Int(4), Arg::Int(2), Arg::Int(55)]),
        op("scene_set_slot", vec![Arg::Int(4), Arg::Int(2), Arg::Int(66)]),
        op("troop_get_slot", vec![Arg::Reg(0), Arg::Int(4), Arg::Int(2)]),
        op("party_get_slot", vec![Arg::Reg(1), Arg::Int(4), Arg::Int(2)]),
        op("agent_get_slot", vec![Arg::Reg(2), Arg::Int(4), Arg::Int(2)]),
        op("faction_get_slot", vec![Arg::Reg(3), Arg::Int(4), Arg::Int(2)]),
        op("item_get_slot", vec![Arg::Reg(4), Arg::Int(4), Arg::Int(2)]),
        op("scene_get_slot", vec![Arg::Reg(5), Arg::Int(4), Arg::Int(2)]),
    ];
    // *_slot_eq at the exact written value, *_slot_ge at the boundary value:
    // both rotations of every space are exercised by guard flags.
    ops.extend(guarded(op("troop_slot_eq", vec![Arg::Int(4), Arg::Int(2), Arg::Int(11)]), "eq_troop"));
    ops.extend(guarded(op("party_slot_eq", vec![Arg::Int(4), Arg::Int(2), Arg::Int(22)]), "eq_party"));
    ops.extend(guarded(op("agent_slot_eq", vec![Arg::Int(4), Arg::Int(2), Arg::Int(33)]), "eq_agent"));
    ops.extend(guarded(op("faction_slot_eq", vec![Arg::Int(4), Arg::Int(2), Arg::Int(44)]), "eq_faction"));
    ops.extend(guarded(op("item_slot_eq", vec![Arg::Int(4), Arg::Int(2), Arg::Int(55)]), "eq_item"));
    ops.extend(guarded(op("scene_slot_eq", vec![Arg::Int(4), Arg::Int(2), Arg::Int(66)]), "eq_scene"));
    ops.extend(guarded(op("troop_slot_ge", vec![Arg::Int(4), Arg::Int(2), Arg::Int(11)]), "ge_troop"));
    ops.extend(guarded(op("party_slot_ge", vec![Arg::Int(4), Arg::Int(2), Arg::Int(22)]), "ge_party"));
    ops.extend(guarded(op("agent_slot_ge", vec![Arg::Int(4), Arg::Int(2), Arg::Int(33)]), "ge_agent"));
    ops.extend(guarded(op("faction_slot_ge", vec![Arg::Int(4), Arg::Int(2), Arg::Int(44)]), "ge_faction"));
    ops.extend(guarded(op("item_slot_ge", vec![Arg::Int(4), Arg::Int(2), Arg::Int(55)]), "ge_item"));
    ops.extend(guarded(op("scene_slot_ge", vec![Arg::Int(4), Arg::Int(2), Arg::Int(66)]), "ge_scene"));
    // and the two refusals: wrong value, and one above the stored one.
    ops.extend(guarded(op("troop_slot_eq", vec![Arg::Int(4), Arg::Int(2), Arg::Int(12)]), "bad_eq"));
    ops.extend(guarded(op("agent_slot_ge", vec![Arg::Int(4), Arg::Int(2), Arg::Int(34)]), "bad_ge"));
    run_ok(&mut vm, &ops);
    assert_eq!(&vm.regs[0..6], &[11, 22, 33, 44, 55, 66], "each space read its own value back");
    assert_eq!(vm.slot(SlotSpace::Troop, 4, 2), 11);
    assert_eq!(vm.slot(SlotSpace::Party, 4, 2), 22);
    assert_eq!(vm.slot(SlotSpace::Agent, 4, 2), 33);
    assert_eq!(vm.slot(SlotSpace::Faction, 4, 2), 44);
    assert_eq!(vm.slot(SlotSpace::Item, 4, 2), 55);
    assert_eq!(vm.slot(SlotSpace::Scene, 4, 2), 66);
    for flag in ["eq_troop", "eq_party", "eq_agent", "eq_faction", "eq_item", "eq_scene", "ge_troop", "ge_party", "ge_agent", "ge_faction", "ge_item", "ge_scene"] {
        assert_eq!(vm.global(flag), 1, "{flag} must hold");
    }
    assert_eq!(vm.global("bad_eq"), 0);
    assert_eq!(vm.global("bad_ge"), 0);
}

// ---- class 5: strings -------------------------------------------------------

#[test]
fn class05_strings_scenario_recruit_notice_built_from_every_name_kind() {
    let mut vm = Vm::new();
    vm.party_names.insert(5, "Praven".into());
    vm.agent_names.insert(9, "Guard".into());
    vm.faction_names.insert(7, "Swadia".into());
    let mut ops = vec![
        op("assign", vec![Arg::Reg(0), Arg::Int(42)]),
        op("str_store_string", vec![sreg(1), Arg::Text("@{reg0} recruits".into())]),
        op("str_store_string_reg", vec![sreg(2), sreg(1)]),
        op("troop_set_name", vec![name("trp_recruit"), sreg(2)]),
        op("str_store_troop_name", vec![sreg(3), name("trp_recruit")]),
        op("str_store_party_name", vec![sreg(4), Arg::Int(5)]),
        op("str_store_agent_name", vec![sreg(5), Arg::Int(9)]),
        op("str_store_faction_name", vec![sreg(6), Arg::Int(7)]),
        op("str_store_string", vec![sreg(7), Arg::Text("@{s4} of {s6}: {s3} meets {s5}".into())]),
    ];
    // an untouched register is empty; the built notice is not; after clear it is again.
    ops.extend(guarded(op("str_is_empty", vec![sreg(8)]), "untouched_empty"));
    ops.extend(guarded(op("str_is_empty", vec![sreg(7)]), "notice_empty_bad"));
    ops.push(op("str_clear", vec![sreg(7)]));
    ops.extend(guarded(op("str_is_empty", vec![sreg(7)]), "cleared_empty"));
    run_ok(&mut vm, &ops);
    assert_eq!(vm.strings[1], "42 recruits");
    assert_eq!(vm.strings[2], "42 recruits", "the reg-to-reg copy");
    assert_eq!(vm.strings[3], "42 recruits", "troop name read back through str_store_troop_name");
    assert_eq!(vm.strings[4], "Praven");
    assert_eq!(vm.strings[5], "Guard");
    assert_eq!(vm.strings[6], "Swadia");
    assert_eq!(vm.strings[7], "", "cleared at the end");
    let recruit = vm.resolve_name("trp_recruit");
    assert_eq!(vm.troop_names.get(&recruit).map(String::as_str), Some("42 recruits"));
    assert_eq!((vm.global("untouched_empty"), vm.global("notice_empty_bad"), vm.global("cleared_empty")), (1, 0, 1));
}

// ---- class 6: positions ------------------------------------------------------

#[test]
fn class06_positions_scenario_patrol_point_copy_move_rotate_and_distance() {
    let seeded_agent = Pos { x_um: 1_000_000, y_um: 2_000_000, z_um: 0, rot_z_deg: 0 };
    let mut vm = Vm::with_seed(Seed::new().agent_position(7, seeded_agent));
    let ops = vec![
        op("set_fixed_point_multiplier", vec![Arg::Int(100)]), // position values in cm
        op("init_position", vec![pos_reg(1)]),
        op("position_set_x", vec![pos_reg(1), Arg::Int(300)]), // 3 m
        op("position_set_y", vec![pos_reg(1), Arg::Int(400)]), // 4 m
        op("position_set_z", vec![pos_reg(1), Arg::Int(0)]),
        op("copy_position", vec![pos_reg(2), pos_reg(1)]),
        op("position_move_x", vec![pos_reg(2), Arg::Int(300)]), // +3 m on the copy only
        op("position_move_y", vec![pos_reg(2), Arg::Int(400)]), // +4 m on the copy only
        op("position_get_x", vec![Arg::Reg(0), pos_reg(2)]),
        op("position_get_y", vec![Arg::Reg(1), pos_reg(2)]),
        op("position_get_x", vec![Arg::Reg(2), pos_reg(1)]),
        op("get_distance_between_positions", vec![Arg::Reg(3), pos_reg(1), pos_reg(2)]),
        op("position_move_z", vec![pos_reg(2), Arg::Int(100)]), // +1 m up
        op("position_get_z", vec![Arg::Reg(4), pos_reg(2)]),
        op("position_rotate_z", vec![pos_reg(2), Arg::Int(90)]),
        op("position_get_rotation_around_z", vec![Arg::Reg(5), pos_reg(2)]),
        // x/y rotation (milli-degrees) + scale (fixed-point meters at x100).
        // The floating form takes degrees × the current multiplier (×100 here),
        // so 45_500 is 455° = 95° once wrapped — get returns 95_000 milli-degrees.
        op("position_rotate_x", vec![pos_reg(2), Arg::Int(30)]),
        op("position_rotate_y_floating", vec![pos_reg(2), Arg::Int(45_500)]),
        op("position_get_rotation_around_x", vec![Arg::Reg(6), pos_reg(2)]),
        op("position_get_rotation_around_y", vec![Arg::Reg(7), pos_reg(2)]),
        op("position_set_scale_x", vec![pos_reg(2), Arg::Int(250)]),
        op("position_get_scale_x", vec![Arg::Reg(8), pos_reg(2)]),
        op("position_get_scale_y", vec![Arg::Reg(9), pos_reg(2)]),
        op("position_copy_origin", vec![pos_reg(7), pos_reg(2)]),
        op("position_get_x", vec![Arg::Reg(10), pos_reg(7)]),
        // host-seeded agent position into a register; an unseen agent reads zero
        op("agent_get_position", vec![pos_reg(4), Arg::Int(7)]),
        op("agent_get_position", vec![pos_reg(5), Arg::Int(99)]),
        // party position round trip is a snapshot of the register at call time
        op("party_set_position", vec![Arg::Int(42), pos_reg(1)]),
        op("position_move_x", vec![pos_reg(1), Arg::Int(1000)]),
        op("party_get_position", vec![pos_reg(6), Arg::Int(42)]),
    ];
    run_ok(&mut vm, &ops);
    assert_eq!(&vm.regs[0..6], &[600, 800, 300, 500, 100, 90], "copy ends 3-4-5 past the source; moving registers afterwards moves nothing stored");
    assert_eq!(&vm.regs[6..11], &[30_000, 95_000, 250, 100, 600], "x/y rotation milli-degrees (floating 455° wraps to 95°), scale round-trip at x100, copy_origin x");
    assert_eq!(vm.positions[4], seeded_agent, "agent 7 hands over its seeded position");
    assert_eq!(vm.positions[5], Pos::default(), "an unseen agent hands over zero");
    let expect_party = Pos { x_um: 3_000_000, y_um: 4_000_000, z_um: 0, rot_z_deg: 0 };
    assert_eq!(vm.positions[6], expect_party, "party 42 kept the snapshot, not the later register move");
    assert_eq!(vm.party_position(42), expect_party);
}

// ---- class 7: party map AI ----------------------------------------------------

#[test]
fn class07_party_ai_scenario_dispatch_one_party_and_read_the_other_neutral() {
    let mut vm = Vm::new();
    vm.positions[3] = Pos { x_um: 5_000_000, y_um: 6_000_000, z_um: 0, rot_z_deg: 0 };
    let ops = vec![
        // behavior 6 = ai_bhvr_travel_to_point (header_parties.py:52-64)
        op("party_set_ai_behavior", vec![Arg::Int(42), Arg::Int(6)]),
        op("party_set_ai_object", vec![Arg::Int(42), Arg::Int(7)]),
        op("party_set_ai_target_position", vec![Arg::Int(42), pos_reg(3)]),
        op("party_set_ai_patrol_radius", vec![Arg::Int(42), Arg::Int(3)]),
        op("party_set_ai_initiative", vec![Arg::Int(42), Arg::Int(55)]),
        op("get_party_ai_behavior", vec![Arg::Reg(0), Arg::Int(42)]),
        op("get_party_ai_object", vec![Arg::Reg(1), Arg::Int(42)]),
        op("party_get_ai_initiative", vec![Arg::Reg(2), Arg::Int(42)]),
        op("party_get_ai_target_position", vec![pos_reg(4), Arg::Int(42)]),
        // the current pair reads the recorded dispatch (module_simple_triggers.py:2192
        // shape: eq the current behavior against an ai_bhvr_* constant)
        op("get_party_ai_current_behavior", vec![Arg::Reg(6), Arg::Int(42)]),
        op("get_party_ai_current_object", vec![Arg::Reg(7), Arg::Int(42)]),
        // an unseen party reads the neutral default through the same getters
        op("get_party_ai_behavior", vec![Arg::Reg(3), Arg::Int(99)]),
        op("get_party_ai_object", vec![Arg::Reg(4), Arg::Int(99)]),
        op("party_get_ai_initiative", vec![Arg::Reg(5), Arg::Int(99)]),
        op("party_get_ai_target_position", vec![pos_reg(5), Arg::Int(99)]),
        op("get_party_ai_current_behavior", vec![Arg::Reg(8), Arg::Int(99)]),
        op("get_party_ai_current_object", vec![Arg::Reg(9), Arg::Int(99)]),
    ];
    run_ok(&mut vm, &ops);
    assert_eq!(&vm.regs[0..6], &[6, 7, 55, 0, 0, 0]);
    assert_eq!(&vm.regs[6..10], &[6, 7, 0, 0], "current pair mirrors the recorded dispatch; unseen party reads neutral");
    assert_eq!(
        vm.party_ai_state(42),
        uw_sim::PartyAi { behavior: 6, object: 7, target_position: Pos { x_um: 5_000_000, y_um: 6_000_000, z_um: 0, rot_z_deg: 0 }, patrol_radius_km: 3, initiative: 55 },
        "the whole recorded dispatch (patrol radius has no getter op)"
    );
    assert_eq!(vm.positions[4].x_um, 5_000_000, "the target position snapshot reads back");
    assert_eq!(vm.party_ai_state(99), uw_sim::PartyAi::default(), "hold / no target");
    assert_eq!(vm.party_position(42), Pos::default(), "dispatch is recorded, movement is the engine's — never simulated here");
}

// ---- class 8: factions, relations & troop gear ---------------------------------

#[test]
fn class08_factions_scenario_relation_write_and_read_back_plus_troop_outfit() {
    let mut vm = Vm::new();
    let swadia = vm.resolve_name("fac_kingdom_1");
    let vaegirs = vm.resolve_name("fac_kingdom_2");
    let bow = vm.resolve_name("itm_hunting_bow");
    let knight = vm.resolve_name("trp_knight_1_1");
    let ops = vec![
        op("troop_set_faction", vec![name("trp_knight_1_1"), name("fac_kingdom_1")]),
        op("store_troop_faction", vec![Arg::Reg(0), name("trp_knight_1_1")]),
        op("store_faction_of_troop", vec![Arg::Reg(1), name("trp_knight_1_1")]),
        op("set_relation", vec![name("fac_kingdom_1"), name("fac_kingdom_2"), Arg::Int(30)]),
        op("store_relation", vec![Arg::Reg(2), name("fac_kingdom_1"), name("fac_kingdom_2")]),
        op("store_relation", vec![Arg::Reg(3), name("fac_kingdom_2"), name("fac_kingdom_1")]),
        // troop_add_item: modifier defaults to 0; the 3-arg form records it
        op("troop_add_item", vec![name("trp_player"), name("itm_hunting_bow")]),
        op("troop_add_item", vec![name("trp_player"), name("itm_hunting_bow"), Arg::Int(5)]),
    ];
    run_ok(&mut vm, &ops);
    assert_eq!(&vm.regs[0..4], &[swadia, swadia, 30, 0], "both faction store names agree; the relation is the ordered pair as written (no evidenced mirroring)");
    assert_eq!(vm.troop_faction(knight), swadia);
    assert_eq!(vm.relation(swadia, vaegirs), 30);
    assert_eq!(vm.relation(vaegirs, swadia), 0);
    assert_eq!(vm.troop_items.get(&0), Some(&vec![(bow, 0), (bow, 5)]), "trp_player (id 0) carries both bows in order");
}

// ---- class 9: quest lifecycle ---------------------------------------------------

#[test]
fn class09_quest_lifecycle_scenario_five_quests_end_five_different_ways() {
    let mut vm = Vm::new();
    let start_all = vec![
        op("start_quest", vec![Arg::Int(10)]),
        op("set_quest_progression", vec![Arg::Int(10), Arg::Int(50)]),
        op("start_quest", vec![Arg::Int(11)]),
        op("start_quest", vec![Arg::Int(12)]),
        op("start_quest", vec![Arg::Int(13)]),
        op("start_quest", vec![Arg::Int(14)]),
    ];
    run_ok(&mut vm, &start_all);
    let end_all = vec![
        op("succeed_quest", vec![Arg::Int(10)]),
        op("fail_quest", vec![Arg::Int(11)]),
        op("complete_quest", vec![Arg::Int(12)]),
        op("cancel_quest", vec![Arg::Int(13)]),
        op("conclude_quest", vec![Arg::Int(14)]),
    ];
    run_ok(&mut vm, &end_all);
    // host-visible state, read the way the check_* conditions read it
    assert!(vm.quest_succeeded.contains(&10) && vm.quest_concluded.contains(&10), "succeed also concludes");
    assert!(vm.quest_failed.contains(&11) && vm.quest_concluded.contains(&11), "fail also concludes");
    assert!(!vm.quest_succeeded.contains(&12) && !vm.quest_concluded.contains(&12), "complete marks neither succeeded nor concluded");
    assert!(!vm.quest_failed.contains(&13) && !vm.quest_concluded.contains(&13), "cancel marks neither failed nor concluded");
    assert!(vm.quest_concluded.contains(&14) && !vm.quest_succeeded.contains(&14) && !vm.quest_failed.contains(&14), "conclude alone touches no outcome");
    for q in [10, 11, 12, 13, 14] {
        assert!(!vm.quest_active.contains(&q), "quest {q} is no longer active");
    }
    assert_eq!(vm.quest_progression_value(10), 50, "ending a quest does not wipe its progression");
    // and the condition class reads the same end state back through ops
    let mut checks = guarded(op("check_quest_succeeded", vec![Arg::Int(10)]), "s_ok");
    checks.extend(guarded(op("check_quest_failed", vec![Arg::Int(11)]), "f_ok"));
    checks.extend(guarded(Op::neg("check_quest_active", vec![Arg::Int(12)]), "c_not_active"));
    run_ok(&mut vm, &checks);
    assert_eq!((vm.global("s_ok"), vm.global("f_ok"), vm.global("c_not_active")), (1, 1, 1));
}

// ---- class 10: menus & screens ----------------------------------------------------

#[test]
fn class10_menus_screens_scenario_from_camp_menu_to_mission_camera() {
    let mut vm = Vm::new();
    vm.positions[3] = Pos { x_um: 65_000_000, y_um: 30_000_000, z_um: 170_000_000, rot_z_deg: 90 };
    let menu = vm.resolve_name("mnu_uw_camp");
    let scene = vm.resolve_name("sc_village_1");
    let template = vm.resolve_name("mst_village_center");
    let farmer = vm.resolve_name("trp_farmer");
    let tableau = vm.resolve_name("tableau_center_note_mesh");
    let presentation = vm.resolve_name("prsnt_vn_box");
    let ops = vec![
        op("jump_to_menu", vec![name("mnu_uw_camp")]),
        op("change_screen_return", vec![]),
        op("jump_to_menu", vec![Arg::Int(3)]),
        op("set_game_menu_tableau_mesh", vec![name("tableau_center_note_mesh"), Arg::Int(7), pos_reg(3)]),
        op("modify_visitors_at_site", vec![name("sc_village_1")]),
        op("set_visitor", vec![Arg::Int(11), name("trp_farmer"), Arg::Text("dna-x".into())]),
        op("set_visitor", vec![Arg::Int(12), name("trp_player")]), // dna defaults to ""
        op("set_jump_mission", vec![name("mst_village_center")]),
        op("jump_to_scene", vec![name("sc_village_1"), Arg::Int(4)]),
        op("change_screen_mission", vec![]),
        op("start_presentation", vec![name("prsnt_vn_box")]),
        op("presentation_set_duration", vec![Arg::Int(250)]),
        op("is_presentation_active", vec![name("prsnt_vn_box")]),
        op("start_background_presentation", vec![name("prsnt_vn_bg")]),
        op("presentation_set_duration", vec![Arg::Int(250)]),
        op("mission_cam_set_mode", vec![Arg::Int(1), Arg::Int(0), Arg::Int(0)]),
        op("mission_cam_animate_to_position", vec![pos_reg(3), Arg::Int(3000), Arg::Int(0)]),
    ];
    run_ok(&mut vm, &ops);
    assert_eq!(menu, vm.resolve_name("mnu_uw_camp"));
    assert_eq!(vm.current_menu, Some(3), "the second jump replaced the camp menu; the return marker cleared");
    assert!(!vm.screen_returned);
    assert_eq!(vm.menu_tableau_material, tableau);
    assert_eq!(vm.menu_tableau_value, 7);
    assert_eq!(vm.menu_tableau_position_register, 3);
    assert_eq!(vm.mission_cam_target_position, vm.menu_tableau_position, "both recorded the same pos3 snapshot");
    assert_eq!(vm.modified_visitor_scene, Some(scene));
    assert_eq!(vm.visitors.get(&11), Some(&(farmer, "dna-x".to_string())));
    assert_eq!(vm.visitors.get(&12), Some(&(0, String::new())), "trp_player is id 0 and the omitted dna is empty");
    assert_eq!(vm.jump_mission_template, Some(template));
    assert_eq!(vm.current_scene, Some(scene));
    assert_eq!(vm.scene_entry, 4);
    assert!(vm.mission_screen);
    let background = vm.resolve_name("prsnt_vn_bg");
    assert_eq!(vm.current_presentation, Some(background), "the background start replaced the foreground slot");
    assert!(vm.presentation_background);
    assert!(!vm.is_presentation_active(presentation));
    assert_eq!(vm.presentation_duration, 250);
    assert_eq!(vm.mission_cam_mode, 1);
    assert_eq!((vm.mission_cam_target_register, vm.mission_cam_animate_duration, vm.mission_cam_animate_value), (3, 3000, 0));
}

// ---- class 11: time & messages -----------------------------------------------------

#[test]
fn class11_time_messages_scenario_hourly_tick_and_the_three_mission_timers() {
    let mut vm = Vm::new();
    vm.advance_game_hours(30); // host frame passing: hours 30, time of day wraps 6 -> 12
    vm.advance_mission_ms(2_500);
    let ops = vec![
        op("display_message", vec![Arg::Text("@Dawn patrol".into()), Arg::Int(0x00FF00)]),
        op("display_message", vec![Arg::Text("@Plain".into())]), // colour defaults to white
        op("display_log_message", vec![Arg::Text("@Logged".into()), Arg::Int(0x0000FF)]),
        op("store_current_hours", vec![Arg::Reg(0)]),
        op("store_time_of_day", vec![Arg::Reg(1)]),
        op("store_mission_timer_a_msec", vec![Arg::Reg(2)]),
        op("store_mission_timer_b_msec", vec![Arg::Reg(3)]),
        op("store_mission_timer_c_msec", vec![Arg::Reg(4)]),
        op("store_mission_timer_a", vec![Arg::Reg(5)]),
        op("store_mission_timer_b", vec![Arg::Reg(6)]),
        op("store_mission_timer_c", vec![Arg::Reg(7)]),
        op("reset_mission_timer_b", vec![]),
        op("store_mission_timer_b_msec", vec![Arg::Reg(8)]),
        op("store_mission_timer_a_msec", vec![Arg::Reg(9)]),
        op("reset_mission_timer_a", vec![]),
        op("reset_mission_timer_c", vec![]),
        op("store_mission_timer_a", vec![Arg::Reg(10)]),
        op("store_mission_timer_c_msec", vec![Arg::Reg(11)]),
    ];
    run_ok(&mut vm, &ops);
    assert_eq!(
        vm.messages,
        vec![("Dawn patrol".to_owned(), 0x00FF00), ("Plain".to_owned(), 0xFFFFFF)],
        "on-screen channel, explicit colour then the default"
    );
    assert_eq!(vm.log_messages, vec![("Logged".to_owned(), 0x0000FF)], "the log window is its own channel");
    assert_eq!(&vm.regs[0..12], &[30, 12, 2500, 2500, 2500, 2, 2, 2, 0, 2500, 0, 0], "game clock, msec readings, truncated seconds, per-timer resets");
    assert_eq!((vm.mission_timer_a_msec, vm.mission_timer_b_msec, vm.mission_timer_c_msec), (0, 0, 0));
    assert_eq!(vm.current_hours, 30, "reading the clock does not advance it");
}

// ---- inventory: the coverage list itself -------------------------------------------

// ---- class 12: party rosters ------------------------------------------------

#[test]
fn class12_party_roster_scenario_add_remove_count_and_stacks() {
    let mut vm = Vm::with_seed(
        Seed::new()
            .hero_troop(5)
            .party_members(42, vec![PartyStack { troop: 5, count: 1, wounded: 0 }, PartyStack { troop: 9, count: 10, wounded: 0 }]),
    );
    let ops = vec![
        op("party_add_members", vec![Arg::Int(42), Arg::Int(9), Arg::Int(5)]),
        op("party_add_prisoners", vec![Arg::Int(42), Arg::Int(9), Arg::Int(3)]),
        op("party_wound_members", vec![Arg::Int(42), Arg::Int(9), Arg::Int(4)]),
        op("party_count_members_of_type", vec![Arg::Reg(10), Arg::Int(42), Arg::Int(9)]),
        op("party_count_companions_of_type", vec![Arg::Reg(11), Arg::Int(42), Arg::Int(9)]),
        op("party_count_companions_of_type", vec![Arg::Reg(12), Arg::Int(42), Arg::Int(5)]),
        op("party_get_num_companions", vec![Arg::Reg(13), Arg::Int(42)]),
        op("party_get_num_prisoners", vec![Arg::Reg(14), Arg::Int(42)]),
        op("party_stack_get_size", vec![Arg::Reg(15), Arg::Int(42), Arg::Int(1)]),
        op("party_stack_get_num_wounded", vec![Arg::Reg(16), Arg::Int(42), Arg::Int(1)]),
        op("party_prisoner_stack_get_troop_id", vec![Arg::Reg(17), Arg::Int(42), Arg::Int(0)]),
        op("party_add_leader", vec![Arg::Int(42), Arg::Int(5)]),
        op("party_force_add_prisoners", vec![Arg::Int(42), Arg::Int(9), Arg::Int(2)]),
        op("party_count_companions_of_type", vec![Arg::Reg(20), Arg::Int(42), Arg::Int(5)]),
        op("party_get_num_prisoners", vec![Arg::Reg(21), Arg::Int(42)]),
        op("party_remove_members", vec![Arg::Int(42), Arg::Int(9), Arg::Int(20)]),
        op("party_count_members_of_type", vec![Arg::Reg(18), Arg::Int(42), Arg::Int(9)]),
        op("party_clear", vec![Arg::Int(42)]),
        op("party_get_num_prisoners", vec![Arg::Reg(19), Arg::Int(42)]),
    ];
    run_ok(&mut vm, &ops);
    assert_eq!(vm.regs[0], 15, "remove reports only what existed (reg0 left by the remove)");
    assert_eq!(
        &vm.regs[10..20],
        &[15, 15, 1, 16, 3, 15, 4, 9, 0, 0],
        "companions of a type counts member stacks of any troop (hero or not); \
         party_get_num_companions sums every member stack (1 hero + 15 regular = 16)"
    );
    assert!(vm.party_member_stacks.get(&42).is_none_or(|l| l.is_empty()));
    assert!(vm.party_prisoner_stacks.get(&42).is_none_or(|l| l.is_empty()));
    assert_eq!(&vm.regs[20..22], &[2, 5], "leader merged into the hero stack; force-add bypassed capacity");
    assert!(!vm.party_leaders.contains_key(&42), "party_clear forgets the leader too");
}

// ---- class 13: character level & gold ---------------------------------------

#[test]
fn class13_character_scenario_level_and_gold_purse() {
    let mut vm = Vm::with_seed(Seed::new().troop_level(5, 9).troop_gold(5, 120));
    let ops = vec![
        op("store_character_level", vec![global("lvl"), Arg::Int(5)]),
        op("player_get_gold", vec![global("gold"), Arg::Int(5)]),
        op("troop_add_gold", vec![Arg::Int(5), Arg::Int(30)]),
        op("store_troop_gold", vec![global("gold2"), Arg::Int(5)]),
        op("troop_remove_gold", vec![Arg::Int(5), Arg::Int(200)]),
        op("player_set_gold", vec![Arg::Int(5), Arg::Int(75), Arg::Int(0)]),
    ];
    run_ok(&mut vm, &ops);
    assert_eq!(vm.global("lvl"), 9);
    assert_eq!(vm.global("gold"), 120);
    assert_eq!(vm.global("gold2"), 150);
    assert_eq!(
        vm.troop_gold.get(&5),
        Some(&75),
        "remove clamped at 0, then the uncapped set wrote 75"
    );
}

// ---- class 14: presentation overlays -----------------------------------------

#[test]
fn class14_overlays_scenario_create_set_animate_and_container() {
    // The module_presentations.py credits shape: store the line into a
    // string register, create the text overlay (with its tf_* flags word),
    // then place/size it and read the position back.
    let mut vm = Vm::new();
    vm.positions[1] = Pos { x_um: 100_000, y_um: 200_000, z_um: 0, rot_z_deg: 0 };
    let ops = vec![
        op("str_store_string", vec![Arg::Name("s1".into()), Arg::Text("@Hatirlanma".into())]),
        op("create_text_overlay", vec![global("credits"), Arg::Name("s1".into()), Arg::Int(7)]),
        op("overlay_set_position", vec![global("credits"), Arg::Name("pos1".into())]),
        op("overlay_set_color", vec![global("credits"), Arg::Int(0xFF_FF00)]),
        op("create_slider_overlay", vec![global("vol"), Arg::Int(0), Arg::Int(100)]),
        op("overlay_set_val", vec![global("vol"), Arg::Int(42)]),
        op("overlay_set_boundaries", vec![global("vol"), Arg::Int(0), Arg::Int(10)]),
        op("create_combo_label_overlay", vec![global("combo")]),
        op("overlay_add_item", vec![global("combo"), Arg::Name("s1".into())]),
        op("set_container_overlay", vec![global("credits")]),
        op("overlay_animate_to_alpha", vec![global("credits"), Arg::Int(250), Arg::Int(128)]),
        op("show_object_details_overlay", vec![Arg::Int(1)]),
    ];
    run_ok(&mut vm, &ops);
    let credits = vm.global("credits");
    assert_eq!(credits, 1, "first minted overlay id");
    let rec = &vm.overlays[&credits];
    assert_eq!(rec.kind, "text");
    assert_eq!(rec.text, "Hatirlanma");
    assert_eq!(rec.flags, 7);
    assert_eq!((rec.position.x_um, rec.position.y_um), (100_000, 200_000));
    assert_eq!(rec.color, 0xFF_FF00);
    assert_eq!(rec.animate, Some(("alpha".to_owned(), 250, 128, 0)));
    assert_eq!(rec.container, -1, "minted before set_container_overlay: no container yet");
    let vol = vm.global("vol");
    assert_eq!(vol, 2);
    let slider = &vm.overlays[&vol];
    assert_eq!((slider.value, slider.boundaries), (42, (0, 10)));
    assert!(slider.items.is_empty());
    assert_eq!(slider.container, -1, "also minted before the container was set");
    let combo = vm.global("combo");
    assert_eq!(combo, 3);
    assert_eq!(vm.overlays[&combo].items, vec!["Hatirlanma".to_owned()]);
    assert_eq!(vm.container_overlay, credits);
    assert!(vm.object_details_visible);
}

// ---- class 15: tableau cursor --------------------------------------------------

#[test]
fn class15_tableau_scenario_item_init_and_portrait_calls_record_in_order() {
    // The ti_on_init_item shape: set the item's tableau material, then the
    // tableau script fills a portrait — background, camera, a troop mesh,
    // a light — all recorded dispatch, nothing drawn.
    let mut vm = Vm::new();
    vm.positions[1] = Pos { x_um: 0, y_um: 0, z_um: 100_000, rot_z_deg: 0 };
    vm.positions[2] = Pos { x_um: 0, y_um: 0, z_um: 0, rot_z_deg: 180 };
    let ops = vec![
        op("cur_item_set_tableau_material", vec![Arg::Int(4), Arg::Int(2)]),
        op("cur_tableau_set_background_color", vec![Arg::Int(0x202020)]),
        op("cur_tableau_set_camera_position", vec![Arg::Name("pos1".into())]),
        op("cur_tableau_set_camera_parameters", vec![Arg::Int(1), Arg::Int(400), Arg::Int(400), Arg::Int(10), Arg::Int(100000)]),
        op("cur_tableau_add_troop", vec![Arg::Int(5), Arg::Name("pos2".into()), Arg::Int(3), Arg::Int(0)]),
        op("cur_tableau_add_point_light", vec![Arg::Int(0), Arg::Name("pos1".into()), Arg::Int(1000), Arg::Int(900), Arg::Int(800)]),
        op("add_troop_note_tableau_mesh", vec![Arg::Int(5), Arg::Int(4)]),
    ];
    run_ok(&mut vm, &ops);
    assert_eq!(vm.tableau_materials_set, vec![("item".to_owned(), 4, 2)]);
    assert_eq!(vm.tableau_background_color, 0x202020);
    assert_eq!(vm.tableau_camera_parameters, (1, 400, 400, 10, 100000));
    assert_eq!(vm.tableau_camera_position.z_um, 100_000);
    assert_eq!(vm.note_tableau_meshes.get(&("troop".to_owned(), 5)), Some(&4));
    let recorded: Vec<&str> = vm.tableau_calls.iter().map(|c| c.op.as_str()).collect();
    assert_eq!(recorded, [
        "cur_item_set_tableau_material",
        "cur_tableau_set_background_color",
        "cur_tableau_set_camera_position",
        "cur_tableau_set_camera_parameters",
        "cur_tableau_add_troop",
        "cur_tableau_add_point_light",
    ]);
    let troop_call = &vm.tableau_calls[4];
    assert_eq!(troop_call.args, vec![5, 3, 0]);
    assert_eq!(troop_call.position.map(|p| p.rot_z_deg), Some(180));
}

// ---- class 16: scene-prop instances ---------------------------------------------

#[test]
fn class16_scene_props_scenario_door_instance_lifecycle() {
    // The sally-door shape (module_scene_props.py): resolve the placed
    // instance, read its pool, take damage, refill, hide it.
    let mut vm = Vm::with_seed(Seed::new().prop_instance_position(
        41,
        0,
        Pos { x_um: 2000, y_um: 0, z_um: 0, rot_z_deg: 0 },
    ));
    let ops = vec![
        op("scene_prop_get_instance", vec![global("door"), Arg::Int(41), Arg::Int(0)]),
        op("scene_prop_set_hit_points", vec![global("door"), Arg::Int(1600)]),
        op("prop_instance_receive_damage", vec![global("door"), Arg::Int(0), Arg::Int(600)]),
        op("scene_prop_get_hit_points", vec![global("hp"), global("door")]),
        op("scene_prop_get_max_hit_points", vec![global("maxhp"), global("door")]),
        op("prop_instance_refill_hit_points", vec![global("door")]),
        op("scene_prop_get_hit_points", vec![global("hp2"), global("door")]),
        op("prop_instance_get_position", vec![Arg::Name("pos1".into()), global("door")]),
        op("scene_prop_set_visibility", vec![global("door"), Arg::Int(0)]),
        op("scene_prop_get_visibility", vec![global("vis"), global("door")]),
    ];
    run_ok(&mut vm, &ops);
    assert_eq!(vm.global("door"), 1, "seeded instance minted handle 1");
    assert_eq!(vm.global("hp"), 1000, "1600 pool minus 600 damage");
    assert_eq!(vm.global("maxhp"), 1600);
    assert_eq!(vm.global("hp2"), 1600, "refill restored the pool");
    assert_eq!(vm.positions[1].x_um, 2000, "seeded starting position is the position");
    assert_eq!(vm.global("vis"), 0);
}

// ---- class 17: party state, templates, attachments & battles (V02) ---------------

#[test]
fn class17_party_state_scenario_company_property_attachments_and_battle_lifecycle() {
    let placed = Pos { x_um: 1_000_000, y_um: 2_000_000, z_um: 0, rot_z_deg: 0 };
    let mut vm = Vm::with_seed(
        Seed::new()
            .party_members(42, vec![PartyStack { troop: 9, count: 10, wounded: 4 }])
            .party_members(77, vec![PartyStack { troop: 5, count: 3, wounded: 0 }])
            .party_prisoners(77, vec![PartyStack { troop: 6, count: 2, wounded: 0 }])
            .party_template(42, 5)
            .party_cur_town(42, 12)
            .party_terrain(42, 3)
            .party_skill(42, 7, 4)
            .party_capacity(42, 12, 5)
            .party_battle_opponent(42, 77)
            .party_battle_opponent(77, 42)
            .party_position(42, placed),
    );
    vm.parties = vec![42, 77];
    let ops = vec![
        op("party_set_flags", vec![Arg::Int(42), Arg::Int(0b1010), Arg::Int(1)]),
        op("party_set_flags", vec![Arg::Int(42), Arg::Int(0b0010), Arg::Int(0)]),
        op("party_set_marshall", vec![Arg::Int(42), Arg::Int(1)]),
        op("party_set_extra_text", vec![Arg::Int(42), Arg::Text("@Camp".into())]),
        op("party_set_aggressiveness", vec![Arg::Int(42), Arg::Int(7)]),
        op("party_set_courage", vec![Arg::Int(42), Arg::Int(11)]),
        op("party_get_current_terrain", vec![Arg::Reg(19), Arg::Int(42)]),
        op("party_get_template_id", vec![Arg::Reg(1), Arg::Int(42)]),
        op("party_set_faction", vec![Arg::Int(42), Arg::Int(2)]),
        op("party_relocate_near_party", vec![Arg::Int(77), Arg::Int(42), Arg::Int(2)]),
        op("party_set_ignore_with_player_party", vec![Arg::Int(42), Arg::Int(9)]),
        op("party_get_ignore_with_player_party", vec![Arg::Int(42)]),
        op("assign", vec![global("ign"), Arg::Reg(0)]),
        op("party_remove_members_wounded_first", vec![Arg::Int(42), Arg::Int(9), Arg::Int(3)]),
        op("party_get_free_companions_capacity", vec![Arg::Reg(2), Arg::Int(42)]),
        op("party_get_free_prisoners_capacity", vec![Arg::Reg(3), Arg::Int(42)]),
        op("party_ignore_player", vec![Arg::Int(42), Arg::Int(24)]),
        op("party_set_bandit_attraction", vec![Arg::Int(42), Arg::Int(50)]),
        op("party_get_helpfulness", vec![Arg::Reg(4), Arg::Int(42)]),
        op("party_set_helpfulness", vec![Arg::Int(42), Arg::Int(250)]),
        op("party_stack_get_troop_dna", vec![Arg::Reg(5), Arg::Int(42), Arg::Int(0)]),
        op("party_prisoner_stack_get_troop_dna", vec![Arg::Reg(6), Arg::Int(42), Arg::Int(0)]),
        op("party_attach_to_party", vec![Arg::Int(77), Arg::Int(42)]),
        op("party_get_attached_to", vec![Arg::Reg(7), Arg::Int(77)]),
        op("party_get_num_attached_parties", vec![Arg::Reg(8), Arg::Int(42)]),
        op("party_get_attached_party_with_rank", vec![Arg::Reg(9), Arg::Int(42), Arg::Int(0)]),
        op("party_collect_attachments_to_party", vec![Arg::Int(42), Arg::Int(55)]),
        op("party_detach", vec![Arg::Int(77)]),
        op("party_get_attached_to", vec![Arg::Reg(17), Arg::Int(77)]),
        op("party_get_num_attached_parties", vec![Arg::Reg(18), Arg::Int(42)]),
        op("party_quick_attach_to_current_battle", vec![Arg::Int(77), Arg::Int(1)]),
        op("party_get_battle_opponent", vec![Arg::Reg(12), Arg::Int(42)]),
        op("party_leave_cur_battle", vec![Arg::Int(77)]),
        op("party_get_battle_opponent", vec![Arg::Reg(13), Arg::Int(42)]),
        op("party_get_battle_opponent", vec![Arg::Reg(21), Arg::Int(77)]),
        op("party_end_battle", vec![Arg::Int(42)]),
        op("party_set_next_battle_simulation_time", vec![Arg::Int(42), Arg::Int(-1)]),
        op("party_set_name", vec![Arg::Int(42), Arg::Text("@Company".into())]),
        op("party_add_xp_to_stack", vec![Arg::Int(42), Arg::Int(0), Arg::Int(15)]),
        op("party_get_morale", vec![Arg::Reg(11), Arg::Int(42)]),
        op("party_set_morale", vec![Arg::Int(42), Arg::Int(150)]),
        op("party_upgrade_with_xp", vec![Arg::Int(42), Arg::Int(30), Arg::Int(1)]),
        op("party_add_xp", vec![Arg::Int(42), Arg::Int(20)]),
        op("party_add_template", vec![Arg::Int(42), Arg::Int(9)]),
        op("party_set_icon", vec![Arg::Int(42), Arg::Int(4)]),
        op("party_set_banner_icon", vec![Arg::Int(42), Arg::Int(5)]),
        op("party_add_particle_system", vec![Arg::Int(42), Arg::Int(8)]),
        op("party_add_particle_system", vec![Arg::Int(42), Arg::Int(9)]),
        op("party_clear_particle_systems", vec![Arg::Int(42)]),
        op("party_get_icon", vec![Arg::Reg(14), Arg::Int(42)]),
        op("party_set_extra_icon", vec![
            Arg::Int(42), Arg::Int(3), Arg::Int(1000), Arg::Int(2000), Arg::Int(3000), Arg::Int(4000),
        ]),
        op("party_get_skill_level", vec![Arg::Reg(15), Arg::Int(42), Arg::Int(7)]),
        op("party_template_set_slot", vec![Arg::Int(9), Arg::Int(2), Arg::Int(77)]),
        op("party_template_get_slot", vec![Arg::Reg(16), Arg::Int(9), Arg::Int(2)]),
        op("party_template_slot_eq", vec![Arg::Int(9), Arg::Int(2), Arg::Int(77)]),
        op("party_template_slot_ge", vec![Arg::Int(9), Arg::Int(2), Arg::Int(70)]),
        op("party_can_join_party", vec![Arg::Int(77), Arg::Int(42)]),
        Op::neg("party_can_join", vec![]),
        Op::neg("party_can_join_as_prisoner", vec![]),
        op("party_is_active", vec![Arg::Int(42)]),
        op("party_is_in_town", vec![Arg::Int(42), Arg::Int(12)]),
        op("party_is_in_any_town", vec![Arg::Int(42)]),
        op("party_set_note_available", vec![Arg::Int(42), Arg::Int(1)]),
        op("party_join", vec![]),
        op("party_join_as_prisoner", vec![]),
        op("party_get_cur_town", vec![Arg::Reg(10), Arg::Int(42)]),
    ];
    run_ok(&mut vm, &ops);
    assert_eq!(
        &vm.regs[0..11],
        &[3, 5, 5, 5, 100, 0, 0, 42, 1, 77, 12],
        "removed report, capacities, default helpfulness/morale/DNA, attachment reads, cur town"
    );
    assert_eq!(
        &vm.regs[11..22],
        &[0, 77, -1, 5, 4, 77, -1, 0, 3, 0, -1],
        "morale default, battle before/after leave, icon, skill, slot, detach reads, terrain"
    );
    assert_eq!(vm.global("ign"), 9, "party_get_ignore_with_player_party wrote reg0");
    let st = vm.party_state(42);
    assert_eq!((st.flags, st.marshall, st.faction), (0b1000, 1, 2));
    assert_eq!((st.aggressiveness, st.courage, st.bandit_attraction), (7, 11, 50));
    assert_eq!((st.helpfulness, st.ignore_with_player_party, st.ignore_player_until_hours), (250, 9, 24));
    assert_eq!((st.next_battle_simulation_time, st.morale, st.note_available), (-1, 100, true));
    assert_eq!((st.template_id, st.cur_town, st.current_terrain, st.icon), (5, 12, 3, 5));
    assert_eq!(
        st.extra_icon,
        Some(PartyExtraIcon {
            map_icon_id: 3,
            up_down_distance_fp: 1000,
            up_down_frequency_fp: 2000,
            rotate_frequency_fp: 3000,
            fade_in_out_frequency_fp: 4000,
        })
    );
    assert_eq!(st.extra_text, "Camp");
    assert_eq!(st.skills.get(&7), Some(&4));
    assert_eq!((st.xp, st.stack_xp.get(&0)), (50, Some(&15)));
    assert!(st.particle_systems.is_empty(), "clear removed both particle systems");
    assert_eq!((st.battle_opponent, st.battle_side), (-1, None));
    assert_eq!(vm.party_state(77).battle_opponent, -1, "leave cleared the reciprocal opponent");
    assert_eq!(
        vm.party_member_stacks[&42][0],
        PartyStack { troop: 9, count: 7, wounded: 1 },
        "wounded members left first (4 -> 1) and six healthy stayed"
    );
    assert_eq!(vm.party_names.get(&42).map(String::as_str), Some("Company"));
    assert_eq!(vm.party_position(77), placed, "relocate moved party 77 onto target 42");
    assert!(vm.party_attached_to.is_empty() && vm.party_attachments.is_empty(), "detach after collect left no links");
    assert_eq!(vm.party_relocate_calls, vec![(77, 42, 2)]);
    assert_eq!(vm.party_template_adds, vec![(42, 9, 0)]);
    assert_eq!(vm.party_upgrade_calls, vec![(42, 30, 1)]);
    assert_eq!(vm.party_join_calls, vec![false, true]);
}

// ---- class 18: troop state, inventory & traits (V03) --------------------------

#[test]
fn class18_troop_state_scenario_company_recruit_gear_traits_and_roster() {
    let mut vm = Vm::with_seed(
        Seed::new()
            .hero_troop(42)
            .troop_flags(42, TF_MOUNTED | TF_GUARANTEE_HORSE | TF_GUARANTEE_RANGED)
            .troop_xp(42, 750)
            .troop_upgrade(42, 0, 43)
            .troop_upgrade(42, 1, 44)
            .item_value(101, 25)
            .troop_inventory_slot(42, 8, 501, 0)
            .profile_face_keys("0x0000000000000001", "0x0000000000000002"),
    );
    let ops = vec![
        op("troop_get_type", vec![Arg::Reg(0), Arg::Int(42)]),
        op("troop_set_type", vec![Arg::Int(42), Arg::Int(1)]),
        op("troop_get_type", vec![Arg::Reg(1), Arg::Int(42)]),
        op("troop_get_class", vec![Arg::Reg(2), Arg::Int(42)]),
        op("troop_set_class", vec![Arg::Int(42), Arg::Int(4)]),
        op("troop_get_class", vec![Arg::Reg(3), Arg::Int(42)]),
        op("troop_get_xp", vec![Arg::Reg(4), Arg::Int(42)]),
        op("troop_get_upgrade_troop", vec![Arg::Reg(5), Arg::Int(42), Arg::Int(0)]),
        op("troop_get_upgrade_troop", vec![Arg::Reg(6), Arg::Int(42), Arg::Int(1)]),
        op("troop_get_upgrade_troop", vec![Arg::Reg(7), Arg::Int(42), Arg::Int(2)]),
        op("troop_set_health", vec![Arg::Int(42), Arg::Int(0)]),
        op("troop_is_wounded", vec![Arg::Int(42)]),
        op("troop_set_health", vec![Arg::Int(42), Arg::Int(100)]),
        Op::neg("troop_is_wounded", vec![Arg::Int(42)]),
        op("troop_set_age", vec![Arg::Int(42), Arg::Int(35)]),
        op("troop_set_auto_equip", vec![Arg::Int(42), Arg::Int(1)]),
        op("troop_set_note_available", vec![Arg::Int(42), Arg::Int(1)]),
        op("troop_is_mounted", vec![Arg::Int(42)]),
        op("troop_is_guarantee_ranged", vec![Arg::Int(42)]),
        op("troop_is_guarantee_horse", vec![Arg::Int(42)]),
        op("troop_get_inventory_capacity", vec![Arg::Reg(8), Arg::Int(42)]),
        op("troop_add_items", vec![Arg::Int(42), Arg::Int(101), Arg::Int(5)]),
        op("troop_get_inventory_slot", vec![Arg::Reg(9), Arg::Int(42), Arg::Int(10)]),
        op("troop_inventory_slot_set_item_amount", vec![Arg::Int(42), Arg::Int(10), Arg::Int(3)]),
        op("troop_set_inventory_slot_modifier", vec![Arg::Int(42), Arg::Int(10), Arg::Int(2)]),
        op("troop_get_inventory_slot_modifier", vec![Arg::Reg(10), Arg::Int(42), Arg::Int(10)]),
        op("troop_inventory_slot_get_item_amount", vec![Arg::Reg(11), Arg::Int(42), Arg::Int(10)]),
        op("troop_inventory_slot_get_item_max_amount", vec![Arg::Reg(12), Arg::Int(42), Arg::Int(10)]),
        op("troop_set_inventory_slot", vec![Arg::Int(42), Arg::Int(11), Arg::Int(102)]),
        op("troop_has_item_equipped", vec![Arg::Int(42), Arg::Int(501)]),
        op("troop_remove_item", vec![Arg::Int(42), Arg::Int(102)]),
        op("troop_remove_items", vec![Arg::Int(42), Arg::Int(101), Arg::Int(2)]),
        op("troop_sort_inventory", vec![Arg::Int(42)]),
        op("troop_ensure_inventory_space", vec![Arg::Int(42), Arg::Int(200)]),
        op("troop_add_merchandise", vec![Arg::Int(42), Arg::Int(7), Arg::Int(30)]),
        op("troop_add_merchandise_with_faction", vec![Arg::Int(42), Arg::Int(3), Arg::Int(7), Arg::Int(16)]),
        op("troop_equip_items", vec![Arg::Int(42)]),
        op("troop_set_plural_name", vec![Arg::Int(42), Arg::Text("@Recruits".into())]),
        op("str_store_troop_name_plural", vec![sreg(3), Arg::Int(42)]),
        op("troop_set_face_keys", vec![Arg::Int(42), Arg::Text("@0xface".into()), Arg::Int(0)]),
        op("troop_set_face_keys", vec![Arg::Int(42), Arg::Text("@0xalt".into()), Arg::Int(1)]),
        op("troop_set_face_key_from_current_profile", vec![Arg::Int(42)]),
        op("troop_raise_attribute", vec![Arg::Int(42), Arg::Int(0), Arg::Int(2)]),
        op("troop_raise_skill", vec![Arg::Int(42), Arg::Int(5), Arg::Int(3)]),
        op("troop_raise_proficiency", vec![Arg::Int(42), Arg::Int(1), Arg::Int(40)]),
        op("troop_raise_proficiency_linear", vec![Arg::Int(42), Arg::Int(1), Arg::Int(10)]),
        op("troop_add_proficiency_points", vec![Arg::Int(42), Arg::Int(7)]),
        op("troop_join", vec![Arg::Int(43)]),
        op("troop_join_as_prisoner", vec![Arg::Int(44)]),
        op("troop_loot_troop", vec![Arg::Int(45), Arg::Int(42), Arg::Int(100)]),
        op("troop_clear_inventory", vec![Arg::Int(45)]),
    ];
    run_ok(&mut vm, &ops);
    assert_eq!(
        &vm.regs[1..13],
        &[1, 0, 4, 750, 43, 44, -1, 106, 101, 2, 3, 5],
        "gender/class/xp/upgrades/capacity/slot items after the run"
    );
    assert_eq!(vm.regs[0], 50, "troop_remove_items wrote 2 * 25 to reg0");
    assert_eq!(vm.strings[3], "Recruits", "troop_set_plural_name fed str_store_troop_name_plural");
    let st = vm.troop_state(42);
    assert_eq!((st.gender, st.class, st.xp, st.health), (1, 4, 750, 100));
    assert_eq!((st.age_slider, st.auto_equip, st.note_available), (35, true, true));
    assert_eq!(st.flags, TF_MOUNTED | TF_GUARANTEE_HORSE | TF_GUARANTEE_RANGED);
    assert_eq!((st.attributes.get(&0), st.skills.get(&5), st.proficiencies.get(&1)), (Some(&2), Some(&3), Some(&50)));
    assert_eq!(st.proficiency_points, 7);
    assert_eq!(st.face_keys[0], "0x0000000000000001", "profile face keys copied into pair 0");
    assert_eq!(st.face_keys[1], "0xalt");
    assert_eq!(st.inventory_capacity, 202, "ensure_inventory_space grew capacity to occupied 2 + 200");
    assert_eq!(st.inventory.get(&0).map(|s| (s.item, s.max_amount)), Some((501, 1)), "sort compacted equipment slot 8 to slot 0");
    assert_eq!(st.inventory.get(&10).map(|s| (s.item, s.modifier, s.amount, s.max_amount)), Some((101, 2, 1, 5)));
    assert!(!st.inventory.contains_key(&11), "troop_remove_item cleared the single copy in slot 11");
    assert!(vm.troop_state(45).inventory.is_empty(), "troop_clear_inventory emptied the loot target");
    assert_eq!(vm.troop_items.get(&42), Some(&vec![(501, 0), (101, 2)]));
    assert_eq!((vm.party_member_stacks[&0][0].troop, vm.party_member_stacks[&0][0].count), (43, 1));
    assert_eq!((vm.party_prisoner_stacks[&0][0].troop, vm.party_prisoner_stacks[&0][0].count), (44, 1));
    assert_eq!(vm.troop_merchandise_adds, vec![(42, 7, 30)]);
    assert_eq!(vm.troop_merchandise_faction_adds, vec![(42, 3, 7, 16)]);
    assert_eq!(vm.troop_equip_calls, vec![42]);
    assert_eq!(vm.troop_join_calls, vec![(43, false), (44, true)]);
    assert_eq!(vm.troop_loot_calls, vec![(45, 42, 100)]);
    assert_eq!(vm.troop_sort_calls, vec![42]);
    assert_eq!(vm.troop_ensure_inventory_space_calls, vec![(42, 200)]);
}

// ---- class 19: agent state, combat, AI & equipment (V04) ---------------------

#[test]
fn class19_agent_state_scenario_soldier_gear_animation_damage_and_ai() {
    let mut initial = AgentState::default();
    initial.troop = 77;
    initial.team = 1;
    initial.simple_behavior = 4; // aisb_melee
    initial.ai_behavior_target = 9;
    initial.cached_enemies = vec![9];
    initial.kill_count = 3;
    initial.wounded_count = 1;
    let spawned = Pos { x_um: 12_000_000, y_um: -3_000_000, z_um: 500_000, rot_z_deg: 90 };
    let mut vm = Vm::with_seed(
        Seed::new()
            .agent_state(7, initial)
            .agent_state(9, AgentState::default())
            .agent_position(7, spawned)
            // itp_type_head_armor = 12 (kit-meta/easy/constants.json)
            .item_type(201, 12)
            .all_agents_spawned(true),
    );
    let ops = vec![
        op("agent_get_troop_id", vec![Arg::Reg(0), Arg::Int(7)]),
        op("agent_get_position", vec![pos_reg(1), Arg::Int(7)]),
        op("agent_get_team", vec![Arg::Reg(1), Arg::Int(7)]),
        op("agent_set_team", vec![Arg::Int(7), Arg::Int(2)]),
        op("agent_get_team", vec![Arg::Reg(2), Arg::Int(7)]),
        op("agent_is_alive", vec![Arg::Int(7)]),
        op("agent_is_human", vec![Arg::Int(7)]),
        op("agent_is_non_player", vec![Arg::Int(7)]),
        op("agent_is_active", vec![Arg::Int(7)]),
        op("agent_get_damage_modifier", vec![Arg::Reg(3), Arg::Int(7)]),
        op("agent_set_damage_modifier", vec![Arg::Int(7), Arg::Int(150)]),
        op("agent_get_damage_modifier", vec![Arg::Reg(4), Arg::Int(7)]),
        op("agent_equip_item", vec![Arg::Int(7), Arg::Int(101)]),
        op("agent_equip_item", vec![Arg::Int(7), Arg::Int(201)]),
        op("agent_get_item_slot", vec![Arg::Reg(5), Arg::Int(7), Arg::Int(0)]),
        op("agent_get_item_slot", vec![Arg::Reg(6), Arg::Int(7), Arg::Int(4)]),
        op("agent_has_item_equipped", vec![Arg::Int(7), Arg::Int(101)]),
        Op::neg("agent_has_item_equipped", vec![Arg::Int(7), Arg::Int(999)]),
        op("agent_set_wielded_item", vec![Arg::Int(7), Arg::Int(101)]),
        op("agent_get_wielded_item", vec![Arg::Reg(7), Arg::Int(7), Arg::Int(0)]),
        op("agent_set_ammo", vec![Arg::Int(7), Arg::Int(101), Arg::Int(30)]),
        op("agent_get_ammo", vec![Arg::Reg(8), Arg::Int(7), Arg::Int(1)]),
        op("agent_get_ammo_for_slot", vec![Arg::Reg(9), Arg::Int(7), Arg::Int(0)]),
        op("agent_get_item_cur_ammo", vec![Arg::Reg(10), Arg::Int(7), Arg::Int(0)]),
        op("agent_set_animation", vec![Arg::Int(7), Arg::Int(5)]),
        op("agent_set_animation", vec![Arg::Int(7), Arg::Int(9), Arg::Int(1)]),
        op("agent_get_animation", vec![Arg::Reg(11), Arg::Int(7), Arg::Int(0)]),
        op("agent_get_animation", vec![Arg::Reg(12), Arg::Int(7), Arg::Int(1)]),
        op("agent_set_attack_action", vec![Arg::Int(7), Arg::Int(1), Arg::Int(1)]),
        op("agent_get_attack_action", vec![Arg::Reg(13), Arg::Int(7)]),
        op("agent_get_action_dir", vec![Arg::Reg(14), Arg::Int(7)]),
        op("agent_set_defend_action", vec![Arg::Int(7), Arg::Int(0), Arg::Int(500)]),
        op("agent_get_defend_action", vec![Arg::Reg(15), Arg::Int(7)]),
        op("init_position", vec![pos_reg(3)]),
        op("position_set_x", vec![pos_reg(3), Arg::Int(100)]),
        op("agent_set_scripted_destination", vec![Arg::Int(7), pos_reg(3), Arg::Int(1)]),
        op("agent_get_scripted_destination", vec![pos_reg(4), Arg::Int(7)]),
        op("agent_start_running_away", vec![Arg::Int(7), pos_reg(3)]),
        op("agent_is_routed", vec![Arg::Int(7)]),
        op("agent_stop_running_away", vec![Arg::Int(7)]),
        op("agent_add_offer_with_timeout", vec![Arg::Int(7), Arg::Int(9), Arg::Int(5000)]),
        op("agent_check_offer_from_agent", vec![Arg::Int(7), Arg::Int(9)]),
        op("agent_deliver_damage_to_agent", vec![Arg::Int(9), Arg::Int(7), Arg::Int(30)]),
        op("agent_add_relation_with_agent", vec![Arg::Int(7), Arg::Int(9), Arg::Int(1)]),
        op("agent_deliver_damage_to_agent_advanced", vec![Arg::Reg(16), Arg::Int(7), Arg::Int(9), Arg::Int(5)]),
        op("agent_clear_relations_with_agents", vec![Arg::Int(7)]),
        op("agent_deliver_damage_to_agent_advanced", vec![Arg::Reg(17), Arg::Int(7), Arg::Int(9), Arg::Int(5)]),
        op("agent_set_scripted_destination_no_attack", vec![Arg::Int(7), pos_reg(3)]),
        op("agent_clear_scripted_mode", vec![Arg::Int(7)]),
        op("agent_get_scripted_destination", vec![pos_reg(5), Arg::Int(7)]),
        op("agent_ai_get_behavior_target", vec![Arg::Reg(18), Arg::Int(7)]),
        op("agent_ai_get_num_cached_enemies", vec![Arg::Reg(19), Arg::Int(7)]),
        op("agent_ai_get_cached_enemy", vec![Arg::Reg(20), Arg::Int(7), Arg::Int(0)]),
        op("agent_get_kill_count", vec![Arg::Reg(21), Arg::Int(7), Arg::Int(0)]),
        op("agent_get_kill_count", vec![Arg::Reg(22), Arg::Int(7), Arg::Int(1)]),
        op("agent_is_in_line_of_sight", vec![Arg::Int(7), pos_reg(1)]),
        op("agent_set_no_dynamics", vec![Arg::Int(7), Arg::Int(1)]),
        op("agent_set_no_death_knock_down_only", vec![Arg::Int(7), Arg::Int(1)]),
    ];
    run_ok(&mut vm, &ops);
    assert_eq!(&vm.regs[0..5], &[77, 1, 2, 100, 150], "troop, team before/after set, damage modifier");
    assert_eq!(vm.positions[1], spawned, "agent_get_position read the seeded position");
    assert_eq!(&vm.regs[5..7], &[101, 201], "weapon slot 0 and armor slot 4");
    assert_eq!(&vm.regs[7..11], &[101, 30, 30, 30], "wielded item and the three ammo getters");
    assert_eq!(&vm.regs[11..16], &[5, 9, 1, 1, 2], "lower/upper anim, attack readying state/dir, blocking");
    assert_eq!(vm.positions[4].x_um, 100_000_000, "scripted destination snapshotted pos3");
    assert_eq!(vm.positions[5], Pos::default(), "clear_scripted_mode reset the destination");
    let after = vm.agent_state(7);
    assert_eq!(after.team, 2);
    assert_eq!(after.hp, 65, "30 damage from agent_deliver_damage_to_agent, then 5 reflected while ally");
    assert_eq!(vm.agent_state(9).hp, 95, "after clear_relations the second advanced damage hit the target");
    assert_eq!(&vm.regs[16..18], &[5, 5], "advanced damage returns the delivered amount");
    assert_eq!(&vm.regs[18..23], &[9, 1, 9, 3, 1], "AI targets, cache and kill/wounded counts");
    assert!(after.no_dynamics && after.no_death_knock_down_only);
    assert!(after.offers.contains_key(&9), "offer stored for offerer 9");
    vm.advance_mission_ms(5000);
    let expired = vm.run_ops(&[op("agent_check_offer_from_agent", vec![Arg::Int(7), Arg::Int(9)])]).unwrap();
    assert!(!expired, "the timed offer expired at its deadline");
    assert!(!after.routed, "stop_running_away cleared routed");
}

// ---- class 20: mission talk, time speed, camera & template overrides (V04) ---

#[test]
fn class20_mission_state_scenario_camera_time_talk_and_template_overrides() {
    let mut vm = Vm::with_seed(Seed::new().all_agents_spawned(true));
    run_ok(
        &mut vm,
        &[
            op("init_position", vec![pos_reg(1)]),
            op("position_set_x", vec![pos_reg(1), Arg::Int(1)]),
        ],
    );
    let ops = vec![
        op("mission_enable_talk", vec![]),
        op("mission_tpl_entry_set_override_flags", vec![Arg::Int(3), Arg::Int(1), Arg::Int(0x2F)]),
        op("mission_tpl_entry_add_override_item", vec![Arg::Int(3), Arg::Int(1), Arg::Int(101)]),
        op("mission_tpl_entry_add_override_item", vec![Arg::Int(3), Arg::Int(1), Arg::Int(102)]),
        op("mission_tpl_entry_clear_override_items", vec![Arg::Int(3), Arg::Int(1)]),
        op("mission_tpl_are_all_agents_spawned", vec![]),
        op("mission_set_time_speed", vec![Arg::Int(2000)]),
        op("mission_get_time_speed", vec![Arg::Reg(0)]),
        op("mission_time_speed_move_to_value", vec![Arg::Int(500), Arg::Int(1000)]),
        op("mission_get_time_speed", vec![Arg::Reg(1)]),
        op("mission_set_duel_mode", vec![Arg::Int(1)]),
        op("mission_cam_set_screen_color", vec![Arg::Int(0x00FF_FFFF)]),
        op("mission_cam_animate_to_screen_color", vec![Arg::Int(0xFF00_0000), Arg::Int(500)]),
        op("mission_cam_set_aperture", vec![Arg::Int(45)]),
        op("mission_cam_get_aperture", vec![Arg::Reg(2)]),
        op("mission_cam_animate_to_aperture", vec![Arg::Int(60), Arg::Int(1000), Arg::Int(1)]),
        op("mission_cam_set_position", vec![pos_reg(1)]),
        op("mission_cam_get_position", vec![pos_reg(2)]),
        op("mission_cam_animate_to_position_and_aperture", vec![pos_reg(1), Arg::Int(50), Arg::Int(3000), Arg::Int(0)]),
        op("mission_cam_set_target_agent", vec![Arg::Int(7), Arg::Int(1)]),
        op("mission_cam_set_animation", vec![Arg::Int(77)]),
        op("mission_cam_clear_target_agent", vec![]),
        op("mission_disable_talk", vec![]),
    ];
    run_ok(&mut vm, &ops);
    assert_eq!(&vm.regs[0..3], &[2000, 500, 45], "time speed set/moved and aperture read");
    assert_eq!(vm.mission_cam_screen_color, 0x00FF_FFFF);
    assert_eq!(vm.mission_cam_animate_screen_color, Some((0xFF00_0000, 500)));
    assert_eq!(vm.mission_cam_animate_aperture, Some((60, 1000, 1)));
    assert_eq!(vm.positions[2], vm.positions[1], "camera position round-tripped through pos2");
    assert_eq!(vm.positions[2].x_um, 1_000_000);
    assert!(vm.mission_cam_animate_position_and_aperture.is_some());
    assert_eq!(vm.mission_cam_animation, 77);
    assert_eq!(vm.mission_cam_target_agent, -1, "clear_target_agent reset the target");
    assert!(!vm.mission_cam_target_agent_use_rotation);
    assert_eq!(vm.mission_template_entry(3, 1).override_flags, 0x2F);
    assert!(vm.mission_template_entry(3, 1).override_items.is_empty(), "items cleared");
    assert!(!vm.mission_talk_enabled, "disable_talk after enable_talk");
    assert!(vm.mission_duel_mode);
    assert_eq!(vm.mission_time_speed_move, Some((500, 1000)));
}

// ---- class 21: text stores, dialogs, tutorial messages & talk info -------------

#[test]
fn class21_text_messages_scenario_links_date_faces_dialogs_and_talk_info() {
    let mut vm = Vm::with_seed(
        Seed::new()
            .player_username(2, "Kaan")
            .player_face_keys(2, "pf2", "pf2b")
            .profile_face_keys("pf0", "pf0b")
            .server_name("Calradia Server")
            .server_password("secret")
            .welcome_message("Hos geldin")
            .quest_name(3, "Gorev")
            .info_page_name(4, "Sayfa"),
    );
    vm.troop_names.insert(5, "Lord".into());
    vm.party_names.insert(6, "Koy".into());
    vm.faction_names.insert(7, "Krallik".into());
    vm.advance_game_hours(24);
    let ops = vec![
        op("str_store_troop_name_link", vec![sreg(1), Arg::Int(5)]),
        op("str_store_party_name_link", vec![sreg(2), Arg::Int(6)]),
        op("str_store_faction_name_link", vec![sreg(3), Arg::Int(7)]),
        op("str_store_quest_name_link", vec![sreg(4), Arg::Int(3)]),
        op("str_store_info_page_name_link", vec![sreg(5), Arg::Int(4)]),
        op("str_store_date", vec![sreg(6), Arg::Int(0)]),
        op("troop_set_face_keys", vec![Arg::Int(5), Arg::Text("@face1".into()), Arg::Int(1)]),
        op("str_store_troop_face_keys", vec![sreg(7), Arg::Int(5), Arg::Int(1)]),
        op("str_store_player_username", vec![sreg(8), Arg::Int(2)]),
        op("str_store_server_name", vec![sreg(9)]),
        op("str_store_server_password", vec![sreg(10)]),
        op("str_store_welcome_message", vec![sreg(11)]),
        op("str_store_player_face_keys", vec![sreg(12), Arg::Int(0)]),
        op("str_store_string", vec![sreg(13), Arg::Text("@a b/ü".into())]),
        op("str_encode_url", vec![sreg(13)]),
        op("dialog_box", vec![Arg::Text("@Merhaba {s1}".into()), Arg::Text("@Baslik".into())]),
        op("tutorial_box", vec![Arg::Text("@Eski".into()), Arg::Text("@Egitim".into())]),
        op("question_box", vec![
            Arg::Text("@Emin misin?".into()),
            Arg::Text("@Evet".into()),
            Arg::Text("@Hayir".into()),
        ]),
        op("tutorial_message", vec![Arg::Text("@Ipucu".into()), Arg::Int(0xFFFFFF), Arg::Int(5)]),
        op("tutorial_message_set_position", vec![Arg::Int(500), Arg::Int(650)]),
        op("tutorial_message_set_size", vec![Arg::Int(17), Arg::Int(17)]),
        op("tutorial_message_set_center_justify", vec![Arg::Int(1)]),
        op("tutorial_message_set_background", vec![Arg::Int(1)]),
        op("display_debug_message", vec![Arg::Text("@Debug".into()), Arg::Int(0xFF0000)]),
        op("set_show_messages", vec![Arg::Int(0)]),
        op("set_tooltip_text", vec![Arg::Text("@Ipucu".into())]),
        op("send_message_to_url", vec![Arg::Text("@http://x".into()), Arg::Int(0)]),
        op("talk_info_show", vec![Arg::Int(1)]),
        op("talk_info_set_relation_bar", vec![Arg::Int(50)]),
        op("talk_info_set_line", vec![Arg::Int(0), sreg(1)]),
    ];
    run_ok(&mut vm, &ops);
    assert_eq!(&vm.strings[1..6], &["Lord", "Koy", "Krallik", "Gorev", "Sayfa"]);
    assert_eq!(vm.string_links.len(), 5);
    assert_eq!((vm.string_links[0].kind, vm.string_links[0].target_id), ("troop", 5));
    assert_eq!((vm.string_links[4].kind, vm.string_links[4].target_id), ("info_page", 4));
    assert_eq!(vm.strings[6], "March 24, 1257", "one day after the 1257-03-23 start");
    assert_eq!(vm.strings[7], "face1", "second face-key pair via alt != 0");
    assert_eq!(&vm.strings[8..12], &["Kaan", "Calradia Server", "secret", "Hos geldin"]);
    assert_eq!(vm.strings[12], "pf0", "player 0 falls back to the profile face keys");
    assert_eq!(vm.strings[13], "a%20b%2F%C3%BC", "in-place percent encoding");
    assert_eq!(vm.dialog_boxes.len(), 2);
    assert_eq!(vm.dialog_boxes[0].text, "Merhaba Lord");
    assert_eq!(vm.dialog_boxes[0].title, "Baslik");
    assert_eq!(vm.dialog_boxes[1].text, "Eski");
    let question = &vm.question_boxes[0];
    assert_eq!(
        (question.text.as_str(), question.yes.as_deref(), question.no.as_deref()),
        ("Emin misin?", Some("Evet"), Some("Hayir"))
    );
    let tutorial = vm.tutorial_message.as_ref().expect("shown");
    assert_eq!((tutorial.text.as_str(), tutorial.color, tutorial.auto_close_time), ("Ipucu", 0xFFFFFF, 5));
    assert_eq!(vm.tutorial_message_position, (500, 650));
    assert_eq!(vm.tutorial_message_size, (17, 17));
    assert!(vm.tutorial_message_center_justify && vm.tutorial_message_background);
    assert_eq!(vm.debug_messages, vec![("Debug".to_owned(), 0xFF0000)]);
    assert!(!vm.show_messages);
    assert_eq!(vm.tooltip_text.as_deref(), Some("Ipucu"));
    assert_eq!(vm.url_requests, vec![("http://x".to_owned(), false)]);
    assert!(vm.talk_info_visible);
    assert_eq!(vm.talk_info_relation_bar, Some(50));
    assert_eq!(vm.talk_info_lines.get(&0).map(String::as_str), Some("Lord"));
}

// ---- class 22: item record readers, properties & capability conditions -------

#[test]
fn class22_item_records_scenario_stats_properties_and_capabilities() {
    let stats = ItemStats {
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
    };
    let mut vm = Vm::with_seed(
        Seed::new()
            .item_value(501, 250)
            .item_type(501, 8)
            .item_flags(501, 8 | 0x1000)
            .item_capabilities(501, 0x1000 | 0x2000)
            .item_modifier_bits(501, (1 << 1) | (1 << 42))
            .item_factions(501, vec![3, 6])
            .item_stats(501, stats),
    );
    let mut ops = vec![
        op("set_fixed_point_multiplier", vec![Arg::Int(1000)]),
        op("item_get_weight", vec![global("weight"), Arg::Int(501)]),
        op("item_get_value", vec![global("value"), Arg::Int(501)]),
        op("item_get_difficulty", vec![global("difficulty"), Arg::Int(501)]),
        op("item_get_head_armor", vec![global("head_armor"), Arg::Int(501)]),
        op("item_get_body_armor", vec![global("body_armor"), Arg::Int(501)]),
        op("item_get_leg_armor", vec![global("leg_armor"), Arg::Int(501)]),
        op("item_get_hit_points", vec![global("hit_points"), Arg::Int(501)]),
        op("item_get_weapon_length", vec![global("weapon_length"), Arg::Int(501)]),
        op("item_get_speed_rating", vec![global("speed_rating"), Arg::Int(501)]),
        op("item_get_missile_speed", vec![global("missile_speed"), Arg::Int(501)]),
        op("item_get_max_ammo", vec![global("max_ammo"), Arg::Int(501)]),
        op("item_get_accuracy", vec![global("accuracy"), Arg::Int(501)]),
        op("item_get_shield_height", vec![global("shield_height"), Arg::Int(501)]),
        op("item_get_horse_scale", vec![global("horse_scale"), Arg::Int(501)]),
        op("item_get_horse_speed", vec![global("horse_speed"), Arg::Int(501)]),
        op("item_get_horse_maneuver", vec![global("horse_maneuver"), Arg::Int(501)]),
        op("item_get_food_quality", vec![global("food_quality"), Arg::Int(501)]),
        op("item_get_abundance", vec![global("abundance"), Arg::Int(501)]),
        op("item_get_thrust_damage", vec![global("thrust_damage"), Arg::Int(501)]),
        op("item_get_thrust_damage_type", vec![global("thrust_type"), Arg::Int(501)]),
        op("item_get_swing_damage", vec![global("swing_damage"), Arg::Int(501)]),
        op("item_get_swing_damage_type", vec![global("swing_type"), Arg::Int(501)]),
        op("item_get_horse_charge_damage", vec![global("horse_charge"), Arg::Int(501)]),
        op("item_get_type", vec![global("item_type"), Arg::Int(501)]),
    ];
    ops.extend(guarded(
        op("item_has_capability", vec![Arg::Int(501), Arg::Int(0x1000)]),
        "has_capability",
    ));
    ops.extend(guarded(
        op("item_has_property", vec![Arg::Int(501), Arg::Int(0x1000)]),
        "has_property",
    ));
    ops.extend(guarded(
        op("item_has_modifier", vec![Arg::Int(501), Arg::Int(1)]),
        "has_modifier",
    ));
    ops.extend(guarded(
        op("item_has_faction", vec![Arg::Int(501), Arg::Int(6)]),
        "has_faction",
    ));
    run_ok(&mut vm, &ops);
    assert_eq!(vm.global("weight"), 1500, "6 quarters = 1.5 kg at x1000");
    assert_eq!(vm.global("value"), 250);
    assert_eq!(vm.global("difficulty"), 10);
    assert_eq!((vm.global("head_armor"), vm.global("body_armor"), vm.global("leg_armor")), (16, 20, 6));
    assert_eq!(vm.global("hit_points"), 480);
    assert_eq!(vm.global("weapon_length"), 90);
    assert_eq!((vm.global("speed_rating"), vm.global("missile_speed"), vm.global("max_ammo")), (103, 49, 80));
    assert_eq!(vm.global("accuracy"), 6, "accuracy shares the leg-armor field");
    assert_eq!(vm.global("shield_height"), 49_000, "shoot_speed x multiplier");
    assert_eq!(vm.global("horse_scale"), 90_000, "weapon_length x multiplier");
    assert_eq!(vm.global("horse_speed"), 49);
    assert_eq!(vm.global("horse_maneuver"), 103);
    assert_eq!(vm.global("food_quality"), 16, "food_quality shares the head-armor field");
    assert_eq!(vm.global("abundance"), 60);
    assert_eq!(vm.global("thrust_damage"), 27);
    assert_eq!(vm.global("thrust_type"), 1);
    assert_eq!(vm.global("swing_damage"), 24);
    assert_eq!(vm.global("swing_type"), 0);
    assert_eq!(vm.global("horse_charge"), 27, "horse_charge shares the thrust-damage field");
    assert_eq!(vm.global("item_type"), 8);
    for flag in ["has_capability", "has_property", "has_modifier", "has_faction"] {
        assert_eq!(vm.global(flag), 1, "{flag} condition passed");
    }
}

// ---- class 23: faction, quest & scene records ---------------------------------

#[test]
fn class23_faction_quest_scene_scenario_records_slots_and_scene_items() {
    let on_prop = Pos { x_um: 5_000_000, y_um: 6_000_000, z_um: 7_000, rot_z_deg: 0 };
    let mut vm = Vm::with_seed(
        Seed::new()
            .faction_color(3, 0xEE7744)
            .quest_note_available(11, true)
            .scene_day_time(13)
            .scene_flags(5, 0)
            .scene_flags(6, SF_NO_HORSES)
            .scene_item(80, Pos { x_um: 1_000_000, y_um: 2_000_000, z_um: 0, rot_z_deg: 0 })
            .scene_spawned_item(81, Pos { x_um: 3_000_000, y_um: 4_000_000, z_um: 0, rot_z_deg: 0 })
            .prop_instance_position(42, 0, on_prop)
            .agent_position(7, Pos { rot_z_deg: 90, ..on_prop }),
    );
    let mut ops = vec![
        // Faction color/name/note; the color reads back into a global.
        op("faction_get_color", vec![global("fac_color"), Arg::Int(3)]),
        op("faction_set_color", vec![Arg::Int(3), Arg::Int(0x112233)]),
        op("faction_get_color", vec![global("fac_color2"), Arg::Int(3)]),
        op("faction_set_name", vec![Arg::Int(3), Arg::Text("@Rebels".into())]),
        op("faction_set_note_available", vec![Arg::Int(3), Arg::Int(1)]),
        // Quest slots (set/get/eq/ge) and note flag.
        op("quest_set_slot", vec![Arg::Int(11), Arg::Int(4), Arg::Int(30)]),
        op("quest_get_slot", vec![global("qslot"), Arg::Int(11), Arg::Int(4)]),
        op("quest_set_note_available", vec![Arg::Int(11), Arg::Int(0)]),
    ];
    ops.extend(guarded(op("quest_slot_eq", vec![Arg::Int(11), Arg::Int(4), Arg::Int(30)]), "eq"));
    ops.extend(guarded(op("quest_slot_ge", vec![Arg::Int(11), Arg::Int(4), Arg::Int(30)]), "ge"));
    // Scene slots, prop slots, day time, scene items & spawned items.
    ops.extend([
        op("scene_set_slot", vec![Arg::Int(4), Arg::Int(2), Arg::Int(66)]),
        op("scene_prop_set_slot", vec![Arg::Int(9), Arg::Int(2), Arg::Int(7)]),
        op("scene_prop_get_slot", vec![global("pslot"), Arg::Int(9), Arg::Int(2)]),
        op("scene_set_day_time", vec![Arg::Int(15)]),
        op("scene_item_get_num_instances", vec![global("items"), Arg::Int(80)]),
        op("scene_item_get_instance", vec![global("item_handle"), Arg::Int(80), Arg::Int(0)]),
        op("scene_spawned_item_get_num_instances", vec![global("spawned"), Arg::Int(81)]),
        op("scene_spawned_item_get_instance", vec![global("spawned_handle"), Arg::Int(81), Arg::Int(0)]),
        op("scene_prop_enable_after_time", vec![Arg::Int(9), Arg::Int(400)]),
        op("jump_to_scene", vec![Arg::Int(5), Arg::Int(0)]),
    ]);
    ops.extend(guarded(op("scene_allows_mounted_units", vec![]), "mounted"));
    ops.extend(guarded(op("scene_prop_slot_eq", vec![Arg::Int(9), Arg::Int(2), Arg::Int(7)]), "peq"));
    ops.extend(guarded(op("scene_prop_slot_ge", vec![Arg::Int(9), Arg::Int(2), Arg::Int(7)]), "pge"));
    // A prop and an agent at the same recorded position: "on it" passes.
    ops.extend(guarded(
        op("scene_prop_has_agent_on_it", vec![global("on_prop_handle"), Arg::Int(7)]),
        "on_it",
    ));
    // Fetch the seeded prop instance handle before the guarded condition.
    let handle_pos = ops.iter().position(|o| o.name == "scene_prop_has_agent_on_it").unwrap();
    ops.insert(handle_pos - 1, op("scene_prop_get_instance", vec![global("on_prop_handle"), Arg::Int(42), Arg::Int(0)]));
    run_ok(&mut vm, &ops);
    assert_eq!(vm.global("fac_color"), 0xEE7744);
    assert_eq!(vm.global("fac_color2"), 0x112233);
    assert_eq!(vm.faction_names.get(&3).map(String::as_str), Some("Rebels"));
    assert_eq!(vm.faction_note_available.get(&3), Some(&true));
    assert_eq!(vm.global("qslot"), 30);
    assert_eq!(vm.quest_note_available.get(&11), Some(&false));
    assert_eq!((vm.global("eq"), vm.global("ge")), (1, 1));
    assert_eq!(vm.slot(SlotSpace::Scene, 4, 2), 66);
    assert_eq!(vm.slot(SlotSpace::SceneProp, 9, 2), 7);
    assert_eq!(vm.global("pslot"), 7);
    assert_eq!(vm.scene_day_time, 15);
    assert_eq!(vm.global("items"), 1);
    assert_eq!(vm.global("spawned"), 1);
    assert!(vm.global("item_handle") > 0);
    assert!(vm.global("spawned_handle") > 0);
    assert_eq!(vm.prop_instances.get(&9).and_then(|p| p.enable_after), Some((400, 4000)));
    assert_eq!(vm.global("mounted"), 1, "scene 5 has no sf_no_horses");
    assert_eq!((vm.global("peq"), vm.global("pge")), (1, 1));
    assert_eq!(vm.global("on_it"), 1);
    assert!(vm.prop_instances.contains_key(&vm.global("item_handle")));
}

const CLASS_ARITHMETIC: &[&str] = &[
    "assign", "store_add", "store_sub", "store_mul", "store_div", "store_mod", "store_and", "store_or",
    "val_add", "val_sub", "val_mul", "val_div", "val_mod", "val_min", "val_max", "val_clamp", "val_abs",
    "val_and", "val_or", "val_lshift", "val_rshift", "set_fixed_point_multiplier", "convert_to_fixed_point",
    "convert_from_fixed_point", "store_sin", "store_cos", "store_tan", "store_asin", "store_acos", "store_atan",
    "store_atan2", "store_random", "store_random_in_range",
];
const CLASS_CONTROL: &[&str] = &[
    "try_begin", "else_try", "try_end", "try_for_range", "try_for_range_backwards", "try_for_agents",
    "try_for_parties", "call_script", "store_script_param", "store_script_param_1", "store_script_param_2",
    "set_trigger_result", "store_trigger_param", "store_trigger_param_1", "set_result_string",
];
const CLASS_CONDITIONS: &[&str] = &[
    "eq", "neq", "gt", "ge", "lt", "le", "is_between", "troop_is_hero", "check_quest_active",
    "check_quest_succeeded", "check_quest_failed", "check_quest_concluded",
];
const CLASS_SLOTS: &[&str] = &[
    "troop_set_slot", "troop_get_slot", "troop_slot_eq", "troop_slot_ge", "party_set_slot", "party_get_slot",
    "party_slot_eq", "party_slot_ge", "agent_set_slot", "agent_get_slot", "agent_slot_eq", "agent_slot_ge",
    "faction_set_slot", "faction_get_slot", "faction_slot_eq", "faction_slot_ge", "item_set_slot",
    "item_get_slot", "item_slot_eq", "item_slot_ge", "scene_set_slot", "scene_get_slot", "scene_slot_eq",
    "scene_slot_ge",
];
const CLASS_STRINGS: &[&str] = &[
    "str_clear", "str_store_string", "str_store_string_reg", "str_store_troop_name", "str_store_party_name",
    "str_store_agent_name", "str_store_faction_name", "str_store_troop_name_plural",
    "str_store_troop_name_by_count", "str_store_item_name", "str_store_item_name_plural",
    "str_store_item_name_by_count", "str_store_quest_name", "str_store_info_page_name",
    "str_store_class_name", "str_is_empty", "troop_set_name",
];
const CLASS_POSITIONS: &[&str] = &[
    "init_position", "copy_position", "position_set_x", "position_set_y", "position_set_z", "position_get_x",
    "position_get_y", "position_get_z", "position_move_x", "position_move_y", "position_move_z",
    "position_get_rotation_around_z", "position_rotate_z", "get_distance_between_positions",
    "agent_get_position", "party_get_position", "party_set_position", "position_copy_origin",
    "position_copy_rotation", "position_transform_position_to_parent",
    "position_transform_position_to_local", "position_rotate_z_floating",
    "position_normalize_origin", "position_get_rotation_around_x", "position_get_rotation_around_y",
    "position_rotate_x", "position_rotate_y", "position_rotate_x_floating", "position_rotate_y_floating",
    "position_get_scale_x", "position_get_scale_y", "position_get_scale_z", "position_set_scale_x",
    "position_set_scale_y", "position_set_scale_z",
];
const CLASS_PARTY_AI: &[&str] = &[
    "party_set_ai_behavior", "get_party_ai_behavior", "get_party_ai_current_behavior",
    "party_set_ai_object", "get_party_ai_object", "get_party_ai_current_object",
    "party_set_ai_target_position", "party_get_ai_target_position", "party_set_ai_patrol_radius",
    "party_set_ai_initiative", "party_get_ai_initiative",
];
const CLASS_PARTY_ROSTER: &[&str] = &[
    "party_add_members", "party_add_prisoners", "party_force_add_members", "party_force_add_prisoners",
    "party_add_leader", "party_remove_members", "party_remove_prisoners",
    "party_wound_members", "party_clear", "party_count_members_of_type", "party_count_prisoners_of_type",
    "party_count_companions_of_type", "party_get_num_companions", "party_get_num_companion_stacks",
    "party_get_num_prisoners", "party_get_num_prisoner_stacks", "party_stack_get_troop_id",
    "party_stack_get_size", "party_stack_get_num_wounded", "party_prisoner_stack_get_troop_id",
    "party_prisoner_stack_get_size",
];
const CLASS_PARTY_STATE: &[&str] = &[
    "party_set_flags", "party_set_marshall", "party_set_extra_text", "party_set_aggressiveness",
    "party_set_courage", "party_get_current_terrain", "party_get_template_id",
    "party_remove_members_wounded_first", "party_set_faction", "party_relocate_near_party",
    "party_get_free_companions_capacity", "party_get_free_prisoners_capacity", "party_ignore_player",
    "party_set_bandit_attraction", "party_get_helpfulness", "party_set_helpfulness",
    "party_set_ignore_with_player_party", "party_get_ignore_with_player_party",
    "party_stack_get_troop_dna", "party_prisoner_stack_get_troop_dna", "party_attach_to_party",
    "party_detach", "party_collect_attachments_to_party", "party_quick_attach_to_current_battle",
    "party_get_cur_town", "party_leave_cur_battle", "party_set_next_battle_simulation_time",
    "party_set_note_available", "party_set_name", "party_add_xp_to_stack", "party_get_morale",
    "party_set_morale",
    "party_upgrade_with_xp", "party_add_xp", "party_add_template", "party_set_icon",
    "party_set_banner_icon", "party_add_particle_system", "party_clear_particle_systems",
    "party_get_battle_opponent", "party_get_icon", "party_set_extra_icon", "party_get_skill_level",
    "party_get_attached_to", "party_get_num_attached_parties", "party_get_attached_party_with_rank",
    "party_template_set_slot", "party_template_get_slot", "party_template_slot_eq",
    "party_template_slot_ge", "party_can_join", "party_can_join_as_prisoner", "party_can_join_party",
    "party_end_battle", "party_is_in_town", "party_is_in_any_town", "party_is_active", "party_join",
    "party_join_as_prisoner",
];
const CLASS_FACTIONS_GEAR: &[&str] = &[
    "store_relation", "set_relation", "store_troop_faction", "store_faction_of_troop", "troop_set_faction",
    "troop_add_item",
];
const CLASS_QUEST_LIFECYCLE: &[&str] = &[
    "start_quest", "complete_quest", "succeed_quest", "fail_quest", "cancel_quest", "conclude_quest",
    "set_quest_progression",
];
const CLASS_MENUS_SCREENS: &[&str] = &[
    "jump_to_menu", "change_screen_return", "set_game_menu_tableau_mesh", "change_screen_mission",
    "jump_to_scene", "set_jump_mission", "modify_visitors_at_site", "set_visitor", "start_presentation",
    "start_background_presentation", "presentation_set_duration", "is_presentation_active",
    "mission_cam_set_mode", "mission_cam_animate_to_position",
];
const CLASS_TIME_MESSAGES: &[&str] = &[
    "display_message", "display_log_message", "store_current_hours", "store_time_of_day",
    "store_current_day",
    "store_mission_timer_a_msec", "store_mission_timer_b_msec", "store_mission_timer_c_msec",
    "store_mission_timer_a", "store_mission_timer_b", "store_mission_timer_c", "reset_mission_timer_a",
    "reset_mission_timer_b", "reset_mission_timer_c",
];
const CLASS_CHARACTER: &[&str] = &[
    "store_character_level", "player_get_gold", "player_set_gold", "store_troop_gold",
    "troop_add_gold", "troop_remove_gold",
];
const CLASS_OVERLAYS: &[&str] = &[
    "create_text_overlay", "create_mesh_overlay", "create_button_overlay",
    "create_image_button_overlay", "create_slider_overlay", "create_progress_overlay",
    "create_combo_button_overlay", "create_text_box_overlay", "create_check_box_overlay",
    "create_simple_text_box_overlay", "create_game_button_overlay", "create_in_game_button_overlay",
    "create_number_box_overlay", "create_listbox_overlay", "create_combo_label_overlay",
    "create_image_button_overlay_with_tableau_material", "create_mesh_overlay_with_tableau_material",
    "create_mesh_overlay_with_item_id",
    "overlay_set_text", "overlay_set_color", "overlay_set_alpha", "overlay_set_hilight_color",
    "overlay_set_hilight_alpha", "overlay_set_size", "overlay_set_position", "overlay_set_val",
    "overlay_set_boundaries", "overlay_set_area_size", "overlay_set_mesh_rotation",
    "overlay_add_item", "overlay_set_display", "overlay_set_tooltip",
    "overlay_set_container_overlay", "overlay_set_additional_render_height",
    "overlay_set_material", "overlay_obtain_focus", "overlay_get_position",
    "overlay_animate_to_color", "overlay_animate_to_alpha", "overlay_animate_to_highlight_color",
    "overlay_animate_to_highlight_alpha", "overlay_animate_to_size", "overlay_animate_to_position",
    "set_container_overlay", "show_object_details_overlay",
];
const CLASS_TABLEAU: &[&str] = &[
    "cur_tableau_add_tableau_mesh", "cur_item_set_tableau_material",
    "cur_scene_prop_set_tableau_material", "cur_map_icon_set_tableau_material",
    "cur_tableau_render_as_alpha_mask", "cur_tableau_set_background_color",
    "cur_agent_set_banner_tableau_material", "cur_tableau_set_ambient_light",
    "cur_tableau_set_camera_position", "cur_tableau_set_camera_parameters",
    "cur_tableau_add_point_light", "cur_tableau_add_sun_light", "cur_tableau_add_mesh",
    "cur_tableau_add_mesh_with_vertex_color", "cur_tableau_add_map_icon", "cur_tableau_add_troop",
    "cur_tableau_add_horse", "cur_tableau_set_override_flags", "cur_tableau_clear_override_items",
    "cur_tableau_add_override_item", "cur_tableau_add_mesh_with_scale_and_vertex_color",
    "add_troop_note_tableau_mesh", "add_faction_note_tableau_mesh", "add_party_note_tableau_mesh",
    "add_quest_note_tableau_mesh", "add_info_page_note_tableau_mesh",
];
const CLASS_SCENE_PROPS: &[&str] = &[
    "scene_prop_get_num_instances", "scene_prop_get_instance", "scene_prop_get_visibility",
    "scene_prop_set_visibility", "scene_prop_set_hit_points", "scene_prop_get_hit_points",
    "scene_prop_get_max_hit_points", "scene_prop_get_team", "scene_prop_set_team",
    "scene_prop_set_prune_time", "scene_prop_set_cur_hit_points", "scene_prop_fade_out",
    "scene_prop_fade_in", "prop_instance_is_valid", "prop_instance_get_variation_id",
    "prop_instance_get_variation_id_2", "prop_instance_get_position",
    "prop_instance_get_starting_position", "prop_instance_get_scale",
    "prop_instance_get_scene_prop_kind", "prop_instance_set_scale", "prop_instance_set_position",
    "prop_instance_animate_to_position", "prop_instance_stop_animating", "prop_instance_is_animating",
    "prop_instance_get_animation_target_position", "prop_instance_enable_physics",
    "prop_instance_rotate_to_position", "prop_instance_initialize_rotation_angles",
    "prop_instance_refill_hit_points", "prop_instance_dynamics_set_properties",
    "prop_instance_dynamics_set_velocity", "prop_instance_dynamics_set_omega",
    "prop_instance_dynamics_apply_impulse", "prop_instance_receive_damage",
    "prop_instance_play_sound", "prop_instance_stop_sound", "prop_instance_clear_attached_missiles",
    "prop_instance_add_particle_system", "prop_instance_stop_all_particle_systems",
    "replace_prop_instance", "replace_scene_props",
];
const CLASS_TROOP_STATE: &[&str] = &[
    "troop_add_items", "troop_add_merchandise", "troop_add_merchandise_with_faction",
    "troop_add_proficiency_points", "troop_clear_inventory", "troop_ensure_inventory_space",
    "troop_equip_items", "troop_get_class", "troop_get_inventory_capacity",
    "troop_get_inventory_slot", "troop_get_inventory_slot_modifier", "troop_get_type",
    "troop_get_upgrade_troop", "troop_get_xp", "troop_has_item_equipped",
    "troop_inventory_slot_get_item_amount", "troop_inventory_slot_get_item_max_amount",
    "troop_inventory_slot_set_item_amount", "troop_is_guarantee_horse",
    "troop_is_guarantee_ranged", "troop_is_mounted", "troop_is_wounded", "troop_join",
    "troop_join_as_prisoner", "troop_loot_troop", "troop_raise_attribute",
    "troop_raise_proficiency", "troop_raise_proficiency_linear", "troop_raise_skill",
    "troop_remove_item", "troop_remove_items", "troop_set_age", "troop_set_auto_equip",
    "troop_set_class", "troop_set_face_key_from_current_profile", "troop_set_face_keys",
    "troop_set_health", "troop_set_inventory_slot", "troop_set_inventory_slot_modifier",
    "troop_set_note_available", "troop_set_plural_name", "troop_set_type",
    "troop_sort_inventory",
];
const CLASS_AGENT_STATE: &[&str] = &[
    "agent_add_offer_with_timeout", "agent_add_relation_with_agent",
    "agent_ai_get_behavior_target", "agent_ai_get_cached_enemy", "agent_ai_get_look_target",
    "agent_ai_get_move_target", "agent_ai_get_num_cached_enemies", "agent_ai_set_aggressiveness",
    "agent_ai_set_always_attack_in_melee", "agent_ai_set_can_crouch",
    "agent_ai_set_interact_with_player", "agent_check_offer_from_agent",
    "agent_clear_relations_with_agents", "agent_clear_scripted_mode",
    "agent_deliver_damage_to_agent", "agent_deliver_damage_to_agent_advanced",
    "agent_equip_item", "agent_fade_out", "agent_force_rethink",
    "agent_get_accuracy_modifier", "agent_get_action_dir", "agent_get_ammo",
    "agent_get_ammo_for_slot", "agent_get_animation", "agent_get_attached_scene_prop",
    "agent_get_attack_action", "agent_get_bone_position", "agent_get_class",
    "agent_get_combat_state", "agent_get_crouch_mode", "agent_get_damage_modifier",
    "agent_get_defend_action", "agent_get_division", "agent_get_entry_no", "agent_get_group",
    "agent_get_horse", "agent_get_item_cur_ammo", "agent_get_item_id", "agent_get_item_slot",
    "agent_get_kill_count", "agent_get_look_position", "agent_get_number_of_enemies_following",
    "agent_get_party_id", "agent_get_player_id", "agent_get_reload_speed_modifier",
    "agent_get_rider", "agent_get_scripted_destination", "agent_get_simple_behavior",
    "agent_get_speed", "agent_get_speed_modifier", "agent_get_team",
    "agent_get_time_elapsed_since_removed", "agent_get_troop_id", "agent_get_use_speed_modifier",
    "agent_get_wielded_item", "agent_has_item_equipped", "agent_is_active", "agent_is_alarmed",
    "agent_is_alive", "agent_is_ally", "agent_is_defender", "agent_is_human",
    "agent_is_in_line_of_sight", "agent_is_in_parried_animation", "agent_is_in_special_mode",
    "agent_is_non_player", "agent_is_routed", "agent_is_wounded", "agent_play_sound",
    "agent_refill_ammo", "agent_refill_wielded_shield_hit_points",
    "agent_set_accuracy_modifier", "agent_set_ammo", "agent_set_animation",
    "agent_set_animation_progress", "agent_set_attached_scene_prop",
    "agent_set_attached_scene_prop_x", "agent_set_attached_scene_prop_y",
    "agent_set_attached_scene_prop_z", "agent_set_attack_action", "agent_set_crouch_mode",
    "agent_set_damage_modifier", "agent_set_defend_action", "agent_set_division",
    "agent_set_group", "agent_set_hit_points", "agent_set_horse_speed_factor",
    "agent_set_invulnerable_shield", "agent_set_is_alarmed", "agent_set_kick_allowed",
    "agent_set_look_target_agent", "agent_set_look_target_position", "agent_set_max_hit_points",
    "agent_set_no_death_knock_down_only", "agent_set_no_dynamics", "agent_set_position",
    "agent_set_ranged_damage_modifier", "agent_set_reload_speed_modifier",
    "agent_set_scripted_destination", "agent_set_scripted_destination_no_attack",
    "agent_set_speed_limit", "agent_set_speed_modifier", "agent_set_stand_animation",
    "agent_set_team", "agent_set_use_speed_modifier", "agent_set_visibility",
    "agent_set_walk_forward_animation", "agent_set_wielded_item", "agent_start_running_away",
    "agent_stop_running_away", "agent_stop_sound", "agent_unequip_item",
];
const CLASS_MISSION_STATE: &[&str] = &[
    "mission_cam_animate_to_aperture", "mission_cam_animate_to_position_and_aperture",
    "mission_cam_animate_to_screen_color", "mission_cam_clear_target_agent",
    "mission_cam_get_aperture", "mission_cam_get_position", "mission_cam_set_animation",
    "mission_cam_set_aperture", "mission_cam_set_position", "mission_cam_set_screen_color",
    "mission_cam_set_target_agent", "mission_disable_talk", "mission_enable_talk",
    "mission_get_time_speed", "mission_set_duel_mode", "mission_set_time_speed",
    "mission_time_speed_move_to_value", "mission_tpl_are_all_agents_spawned",
    "mission_tpl_entry_add_override_item", "mission_tpl_entry_clear_override_items",
    "mission_tpl_entry_set_override_flags",
];
const CLASS_TEXT_MESSAGES: &[&str] = &[
    "dialog_box", "display_debug_message", "question_box", "send_message_to_url",
    "set_show_messages", "set_tooltip_text", "str_encode_url", "str_store_date",
    "str_store_faction_name_link", "str_store_info_page_name_link", "str_store_party_name_link",
    "str_store_player_face_keys", "str_store_player_username", "str_store_quest_name_link",
    "str_store_server_name", "str_store_server_password", "str_store_troop_face_keys",
    "str_store_troop_name_link", "str_store_welcome_message", "talk_info_set_line",
    "talk_info_set_relation_bar", "talk_info_show", "tutorial_box", "tutorial_message",
    "tutorial_message_set_background", "tutorial_message_set_center_justify",
    "tutorial_message_set_position", "tutorial_message_set_size",
];
const CLASS_ITEM_RECORDS: &[&str] = &[
    "item_get_abundance", "item_get_accuracy", "item_get_body_armor", "item_get_difficulty",
    "item_get_food_quality", "item_get_head_armor", "item_get_hit_points",
    "item_get_horse_charge_damage", "item_get_horse_maneuver", "item_get_horse_scale",
    "item_get_horse_speed", "item_get_leg_armor", "item_get_max_ammo",
    "item_get_missile_speed", "item_get_shield_height", "item_get_speed_rating",
    "item_get_swing_damage", "item_get_swing_damage_type", "item_get_thrust_damage",
    "item_get_thrust_damage_type", "item_get_type", "item_get_value", "item_get_weapon_length",
    "item_get_weight", "item_has_capability", "item_has_faction", "item_has_modifier",
    "item_has_property",
];
const CLASS_FACTION_QUEST_SCENE: &[&str] = &[
    "faction_get_color", "faction_set_color", "faction_set_name", "faction_set_note_available",
    "quest_get_slot", "quest_set_note_available", "quest_set_slot", "quest_slot_eq", "quest_slot_ge",
    "scene_allows_mounted_units", "scene_item_get_instance", "scene_item_get_num_instances",
    "scene_set_day_time", "scene_spawned_item_get_instance", "scene_spawned_item_get_num_instances",
    "scene_prop_enable_after_time", "scene_prop_get_slot", "scene_prop_has_agent_on_it",
    "scene_prop_set_slot", "scene_prop_slot_eq", "scene_prop_slot_ge",
];

const CLASS_MAP_MATH_CORE: &[&str] = &[
    "else_try_begin", "end_try", "map_free", "map_get_land_position_around_position", "map_get_random_position_around_position",
    "map_get_water_position_around_position", "shuffle_range", "store_pow", "store_sqrt", "store_trigger_param_2",
    "store_trigger_param_3", "try_for_players", "try_for_prop_instances",
];

const CLASS_SCREEN_INPUT: &[&str] = &[
    "change_screen_buy_mercenaries", "change_screen_controls", "change_screen_equip_other", "change_screen_exchange_members", "change_screen_exchange_with_party",
    "change_screen_give_members", "change_screen_loot", "change_screen_map", "change_screen_map_conversation", "change_screen_notes",
    "change_screen_options", "change_screen_quit", "change_screen_trade", "change_screen_trade_prisoners", "change_screen_training",
    "change_screen_view_character", "clear_omitted_keys", "close_item_details", "close_order_menu", "context_menu_add_item",
    "conversation_screen_is_active", "cur_item_add_mesh", "cur_item_set_material", "disable_menu_option", "face_keys_get_age",
    "face_keys_get_beard", "face_keys_get_face_texture", "face_keys_get_hair", "face_keys_get_hair_color", "face_keys_get_hair_texture",
    "face_keys_get_morph_key", "face_keys_get_skin_color", "face_keys_set_age", "face_keys_set_beard", "face_keys_set_face_texture",
    "face_keys_set_hair", "face_keys_set_hair_color", "face_keys_set_hair_texture", "face_keys_set_morph_key", "face_keys_set_skin_color",
    "game_key_clicked", "game_key_get_mapped_key_name", "game_key_is_down", "is_zoom_disabled", "key_clicked",
    "key_is_down", "mouse_get_position", "mouse_get_world_projection", "omit_key_once", "position_get_screen_projection",
    "set_background_mesh", "set_conversation_speaker_agent", "set_conversation_speaker_troop", "set_current_color", "set_passage_menu",
    "set_zoom_amount", "show_item_details", "show_item_details_with_modifier", "show_troop_details", "store_conversation_agent",
    "store_conversation_troop", "store_repeat_object", "store_zoom_amount",
];

const CLASS_PLAYER_PROFILE: &[&str] = &[
    "player_add_spawn_item", "player_control_agent", "player_get_agent_id", "player_get_banner_id", "player_get_death_count",
    "player_get_gender", "player_get_is_muted", "player_get_item_id", "player_get_kill_count", "player_get_ping",
    "player_get_score", "player_get_slot", "player_get_team_no", "player_get_troop_id", "player_get_unique_id",
    "player_get_value_of_original_items", "player_has_item", "player_is_active", "player_is_admin", "player_is_busy_with_menus",
    "player_item_slot_is_picked_up", "player_save_picked_up_items_for_next_spawn", "player_set_death_count", "player_set_face_keys", "player_set_is_admin",
    "player_set_is_muted", "player_set_kill_count", "player_set_score", "player_set_slot", "player_set_team_no",
    "player_set_troop_id", "player_slot_eq", "player_slot_ge", "player_spawn_new_agent", "profile_get_banner_id",
    "profile_set_banner_id", "set_player_troop",
];

const CLASS_MULTIPLAYER_SERVER_TEAM: &[&str] = &[
    "ban_player", "ban_player_using_saved_ban_info", "get_max_players", "kick_player", "multiplayer_clear_scene",
    "multiplayer_find_spawn_point", "multiplayer_get_my_gold", "multiplayer_get_my_player", "multiplayer_get_my_team", "multiplayer_get_my_troop",
    "multiplayer_is_dedicated_server", "multiplayer_is_server", "multiplayer_make_everyone_enemy", "multiplayer_send_2_int_to_player", "multiplayer_send_2_int_to_server",
    "multiplayer_send_3_int_to_player", "multiplayer_send_3_int_to_server", "multiplayer_send_4_int_to_player", "multiplayer_send_4_int_to_server", "multiplayer_send_int_to_player",
    "multiplayer_send_int_to_server", "multiplayer_send_message_to_player", "multiplayer_send_message_to_server", "multiplayer_send_string_to_player", "multiplayer_send_string_to_server",
    "multiplayer_set_my_troop", "num_active_teams_le", "save_ban_info_of_player", "select_enemy", "server_add_message_to_log",
    "server_get_add_to_game_servers_list", "server_get_anti_cheat", "server_get_changing_game_type_allowed", "server_get_combat_speed", "server_get_control_block_dir",
    "server_get_friendly_fire", "server_get_friendly_fire_damage_friend_ratio", "server_get_friendly_fire_damage_self_ratio", "server_get_ghost_mode", "server_get_max_num_players",
    "server_get_melee_friendly_fire", "server_get_renaming_server_allowed", "server_set_add_to_game_servers_list", "server_set_anti_cheat", "server_set_combat_speed",
    "server_set_control_block_dir", "server_set_friendly_fire", "server_set_friendly_fire_damage_friend_ratio", "server_set_friendly_fire_damage_self_ratio", "server_set_ghost_mode",
    "server_set_max_num_players", "server_set_melee_friendly_fire", "server_set_name", "server_set_password", "server_set_welcome_message",
    "store_normalized_team_count", "store_remaining_team_no", "team_get_bot_death_count", "team_get_bot_kill_count", "team_get_faction",
    "team_get_gap_distance", "team_get_hold_fire_order", "team_get_kill_count", "team_get_leader", "team_get_movement_order",
    "team_get_order_position", "team_get_riding_order", "team_get_score", "team_get_slot", "team_get_weapon_usage_order",
    "team_give_order", "team_set_bot_death_count", "team_set_bot_kill_count", "team_set_faction", "team_set_leader",
    "team_set_order_listener", "team_set_order_position", "team_set_relation", "team_set_score", "team_set_slot",
    "team_slot_eq", "team_slot_ge", "teams_are_enemies",
];

const CLASS_OPTIONS: &[&str] = &[
    "allow_ironman", "auto_save", "auto_set_meta_mission_at_end_commited", "game_get_reduce_campaign_ai", "game_in_multiplayer_mode",
    "get_average_game_difficulty", "in_meta_mission", "is_edit_mode_enabled", "is_trial_version", "options_get_battle_size",
    "options_get_campaign_ai", "options_get_combat_ai", "options_get_combat_speed", "options_get_damage_to_friends", "options_get_damage_to_player",
    "options_set_battle_size", "options_set_campaign_ai", "options_set_combat_ai", "options_set_combat_speed", "options_set_damage_to_friends",
    "options_set_damage_to_player",
];

const CLASS_GEOMETRY_TIME: &[&str] = &[
    "cast_ray", "get_angle_between_positions", "get_distance_between_positions_in_meters", "get_level_boundary", "get_operation_set_version",
    "get_scene_boundaries", "get_sq_distance_between_position_heights", "get_sq_distance_between_positions", "get_sq_distance_between_positions_in_meters", "get_trigger_object_position",
    "is_currently_night", "position_get_distance_to_ground_level", "position_get_distance_to_terrain", "position_has_line_of_sight_to_position", "position_is_behind_position",
    "position_set_z_to_ground_level", "rest_for_hours", "rest_for_hours_interactive", "set_physics_delta_time", "set_position_delta",
    "store_current_scene",
];

const CLASS_SOUND: &[&str] = &[
    "music_set_culture", "music_set_situation", "play_cue_track", "play_sound", "play_sound_at_position",
    "play_track", "stop_all_sounds", "stop_sound_channel", "store_last_sound_channel",
];

const CLASS_GRAPHICS_PARTICLES: &[&str] = &[
    "add_point_light", "add_point_light_to_entity", "get_global_cloud_amount", "get_global_haze_amount", "get_startup_ambient_light",
    "get_startup_ground_ambient_light", "get_startup_sun_light", "particle_system_add_new", "particle_system_burst", "particle_system_burst_no_sync",
    "particle_system_emit", "rebuild_shadow_map", "set_fog_distance", "set_global_cloud_amount", "set_global_haze_amount",
    "set_postfx", "set_rain", "set_river_shader_to_mud", "set_shader_param_float", "set_shader_param_float4",
    "set_shader_param_float4x4", "set_shader_param_int", "set_skybox", "set_startup_ambient_light", "set_startup_ground_ambient_light",
    "set_startup_sun_light",
];

const CLASS_PROP_DEFORM: &[&str] = &[
    "prop_instance_deform_in_cycle_loop", "prop_instance_deform_in_range", "prop_instance_deform_to_time", "prop_instance_get_current_deform_frame", "prop_instance_get_current_deform_progress",
    "prop_instance_intersects_with_prop_instance", "prop_instance_set_material",
];

const CLASS_SPAWN_BATTLE: &[&str] = &[
    "add_missile", "add_reinforcements_to_entry", "add_troop_to_site", "add_visitors_to_current_scene", "ai_mesh_face_group_show_hide",
    "all_enemies_defeated", "end_current_battle", "entry_point_get_position", "entry_point_is_auto_generated", "entry_point_set_position",
    "finish_mission", "finish_party_battle_mode", "get_battle_advantage", "get_player_agent_kill_count", "get_player_agent_no",
    "get_player_agent_own_troop_kill_count", "inflict_casualties_to_party_group", "is_camera_in_first_person", "main_hero_fallen", "remove_agent",
    "remove_troop_from_site", "replace_scene_items_with_scene_props", "reset_visitors", "set_battle_advantage", "set_camera_follow_party",
    "set_camera_in_first_person", "set_cheer_at_no_enemy", "set_jump_entry", "set_mission_result", "set_party_battle_mode",
    "set_spawn_effector_scene_prop_id", "set_spawn_effector_scene_prop_kind", "set_spawn_position", "set_spawn_radius", "set_visitors",
    "spawn_agent", "spawn_around_party", "spawn_horse", "spawn_item", "spawn_item_without_refill",
    "spawn_scene_prop", "start_multiplayer_mission", "store_agent_hit_points", "store_ally_count", "store_attacker_count",
    "store_defender_count", "store_enemy_count", "store_friend_count", "store_troop_health",
];

const CLASS_QUEST_ENCOUNTER: &[&str] = &[
    "add_faction_note_from_dialog", "add_faction_note_from_sreg", "add_gold_as_xp", "add_info_page_note_from_dialog", "add_info_page_note_from_sreg",
    "add_party_note_from_dialog", "add_party_note_from_sreg", "add_quest_note_from_dialog", "add_quest_note_from_sreg", "add_troop_note_from_dialog",
    "add_troop_note_from_sreg", "add_xp_as_reward", "add_xp_to_troop", "check_quest_finished", "encounter_attack",
    "encountered_party_is_attacker", "entering_town", "get_achievement_stat", "leave_encounter", "race_completed_by_player",
    "set_achievement_stat", "set_encountered_party", "setup_quest_giver", "setup_quest_text", "start_encounter",
    "start_map_conversation", "start_mission_conversation", "store_encountered_party", "store_encountered_party2", "store_partner_quest",
    "store_quest_item", "store_quest_number", "store_quest_troop", "unlock_achievement",
];

const CLASS_ECONOMY_HELPERS: &[&str] = &[
    "add_companion_party", "add_gold_to_party", "class_is_listening_order", "class_set_name", "disable_party",
    "distribute_party_among_party_group", "enable_party", "heal_party", "hero_can_join", "hero_can_join_as_prisoner",
    "main_party_has_troop", "remove_member_from_party", "remove_party", "remove_regular_prisoners", "remove_troops_from_companions",
    "remove_troops_from_prisoners", "reset_item_probabilities", "reset_price_rates", "set_item_probability_in_merchandise", "set_mercenary_source_party",
    "set_merchandise_max_value", "set_merchandise_modifier_quality", "set_party_creation_random_limits", "set_price_rate_for_item", "set_price_rate_for_item_type",
    "store01_random_parties_in_range", "store_attribute_level", "store_distance_to_party_from_party", "store_faction_of_party", "store_free_inventory_capacity",
    "store_item_kind_count", "store_item_value", "store_num_free_prisoner_stacks", "store_num_free_stacks", "store_num_parties_created",
    "store_num_parties_destroyed", "store_num_parties_destroyed_by_player", "store_num_parties_of_template", "store_num_regular_prisoners", "store_partner_faction",
    "store_party_size", "store_party_size_wo_prisoners", "store_proficiency_level", "store_random_armor", "store_random_equipment",
    "store_random_horse", "store_random_party_in_range", "store_random_party_of_template", "store_random_quest_in_range", "store_random_troop_to_capture",
    "store_random_troop_to_raise", "store_skill_level", "store_troop_count_companions", "store_troop_count_prisoners", "store_troop_kind_count",
    "store_troop_value", "troops_can_join", "troops_can_join_as_prisoner",
];

#[test]
fn class_inventory_partitions_supported_ops_exactly() {
    let classes: &[(&str, &[&str])] = &[
        ("arithmetic", CLASS_ARITHMETIC),
        ("control", CLASS_CONTROL),
        ("conditions", CLASS_CONDITIONS),
        ("slots", CLASS_SLOTS),
        ("strings", CLASS_STRINGS),
        ("positions", CLASS_POSITIONS),
        ("party_ai", CLASS_PARTY_AI),
        ("party_roster", CLASS_PARTY_ROSTER),
        ("party_state", CLASS_PARTY_STATE),
        ("factions_gear", CLASS_FACTIONS_GEAR),
        ("quest_lifecycle", CLASS_QUEST_LIFECYCLE),
        ("menus_screens", CLASS_MENUS_SCREENS),
        ("time_messages", CLASS_TIME_MESSAGES),
        ("character", CLASS_CHARACTER),
        ("overlays", CLASS_OVERLAYS),
        ("tableau", CLASS_TABLEAU),
        ("scene_props", CLASS_SCENE_PROPS),
        ("troop_state", CLASS_TROOP_STATE),
        ("agent_state", CLASS_AGENT_STATE),
        ("mission_state", CLASS_MISSION_STATE),
        ("text_messages", CLASS_TEXT_MESSAGES),
        ("item_records", CLASS_ITEM_RECORDS),
        ("faction_quest_scene", CLASS_FACTION_QUEST_SCENE),
        ("v09_map_math_core", CLASS_MAP_MATH_CORE),
        ("v09_screen_input", CLASS_SCREEN_INPUT),
        ("v09_player_profile", CLASS_PLAYER_PROFILE),
        ("v09_multiplayer_server_team", CLASS_MULTIPLAYER_SERVER_TEAM),
        ("v09_options", CLASS_OPTIONS),
        ("v09_geometry_time", CLASS_GEOMETRY_TIME),
        ("v09_sound", CLASS_SOUND),
        ("v09_graphics_particles", CLASS_GRAPHICS_PARTICLES),
        ("v09_prop_deform", CLASS_PROP_DEFORM),
        ("v09_spawn_battle", CLASS_SPAWN_BATTLE),
        ("v09_quest_encounter", CLASS_QUEST_ENCOUNTER),
        ("v09_economy_helpers", CLASS_ECONOMY_HELPERS),
    ];
    // The library carries the same classification for `uw sim --list`
    // (ROADMAP H5); pin it to this test's expected lists so the two copies
    // can never drift apart silently.
    let lib_classes = uw_sim::op_classes();
    assert_eq!(lib_classes.len(), classes.len(), "library class count");
    for ((lib_label, lib_ops), (label, ops)) in lib_classes.iter().zip(classes.iter()) {
        assert_eq!(lib_label, label, "class label order");
        let mut lib_sorted = lib_ops.to_vec();
        lib_sorted.sort_unstable();
        let mut expected_sorted = ops.to_vec();
        expected_sorted.sort_unstable();
        assert_eq!(lib_sorted, expected_sorted, "class {label} ops");
    }
    assert_eq!(uw_sim::sim_only_ops(), &["str_store_result_string"], "the only sim-only name");
    let mut union: Vec<&str> = Vec::new();
    for (label, ops) in classes {
        let mut sorted = ops.to_vec();
        sorted.sort_unstable();
        let before = sorted.len();
        sorted.dedup();
        assert_eq!(sorted.len(), before, "class {label} lists each op once");
        union.extend_from_slice(ops);
    }
    let mut union_sorted = union.clone();
    union_sorted.sort_unstable();
    let mut supported = supported_ops().to_vec();
    supported.sort_unstable();
    // Every classified name must be supported; the only supported name allowed
    // outside the classes is the sim-only text-windows inverse documented in
    // the header. Anything else unclassified is a tripwire failure: give it a
    // class and a scenario above instead of letting it enter the sim silently.
    for n in &union_sorted {
        assert!(supported.contains(n), "{n} is classified but not supported");
    }
    let unclassified: Vec<&str> = supported.iter().filter(|n| !union_sorted.contains(n)).copied().collect();
    assert!(
        unclassified.iter().all(|n| *n == "str_store_result_string"),
        "unclassified supported ops {unclassified:?}: fold each into a class scenario above"
    );
    assert_eq!(union.len(), 1061, "the 35 classes classify the 1061 base names (1058 kit + neq/lt/le)");
    let mut deduped = union_sorted.clone();
    deduped.dedup();
    assert_eq!(deduped.len(), union.len(), "the classes are disjoint");
}

// ---- STOP boundary: missing classes refuse, never pass ------------------------------

#[test]
fn prefix_flag_names_are_not_callable_ops_and_unknown_names_refuse() {
    // V09: every callable kit native is supported; `neg`/`this_or_next` are
    // prefix flags (Op::neg / Op::or), never listed or executable as ops.
    for name_ in ["neg", "this_or_next"] {
        assert!(!supported_ops().contains(&name_), "{name_} is a prefix flag, not an op");
        let mut vm = Vm::new();
        assert_eq!(
            vm.run_ops(&[op(name_, vec![])]),
            Err(SimError::UnsupportedOp(name_.to_owned())),
            "{name_} refuses by name"
        );
    }
    let mut vm = Vm::new();
    assert_eq!(
        vm.run_ops(&[op("no_such_kit_op", vec![])]),
        Err(SimError::UnsupportedOp("no_such_kit_op".to_owned()))
    );
}

// ---- ignored desired scenarios for the missing families ------------------------------
// Each body states the scenario that is wanted once the family is modeled;
// today the first op refuses, so un-ignoring any of these fails honestly.

#[test]
#[ignore = "STOP: party membership stacks/capacity are not modeled (party_add_members returns the number added in reg0 per ops.json, but free-capacity semantics are unevidenced in the sim)"]
fn missing_party_membership_class_scenario_add_members_reports_added_count() {
    let mut vm = Vm::new();
    let ops = vec![op("party_add_members", vec![Arg::Int(42), Arg::Int(7), Arg::Int(3)])];
    run_ok(&mut vm, &ops);
    assert_eq!(vm.regs[0], 3, "ops.json: party_add_members returns number added in reg0");
}

#[test]
#[ignore = "STOP: presentation overlay ids are engine-allocated; neither the allocation base nor the event-id convention is evidenced in repo docs/kit-meta (see c8_and_farewell boundary test)"]
fn missing_presentation_overlay_class_scenario_create_and_set_text() {
    let mut vm = Vm::new();
    let ops = vec![
        op("str_store_string", vec![sreg(1), Arg::Text("@Hello".into())]),
        op("create_text_overlay", vec![Arg::Reg(0), sreg(1)]),
        op("overlay_set_text", vec![Arg::Reg(0), sreg(1)]),
    ];
    run_ok(&mut vm, &ops);
    // No desired id value is pinned: the id space itself is the unevidenced part.
    assert!(vm.regs[0] >= 0, "an overlay id was allocated");
}

#[test]
#[ignore = "STOP: Vm has no seeded RNG channel; a determinism policy for store_random* must be decided before the range contract (ops.json: [low, high)) can be simulated"]
fn missing_random_class_scenario_in_range_contract() {
    let mut vm = Vm::new();
    let ops = vec![op("store_random_in_range", vec![Arg::Reg(0), Arg::Int(0), Arg::Int(10)])];
    run_ok(&mut vm, &ops);
    assert!((0..10).contains(&vm.regs[0]), "the drawn value lies in [0, 10)");
}

#[test]
#[ignore = "STOP: multiplayer/server/team ops are game- and server-owned ([DENEY] per ROADMAP H risks); the single-player offline sim must not fake them"]
fn missing_multiplayer_class_scenario_server_flags() {
    let mut vm = Vm::new();
    let ops = vec![
        op("server_set_friendly_fire", vec![Arg::Int(1)]),
        op("team_get_score", vec![Arg::Reg(0), Arg::Int(0)]),
    ];
    run_ok(&mut vm, &ops);
    assert_eq!(vm.regs[0], 0);
}

#[test]
#[ignore = "STOP: check_quest_finished vs concluded/succeeded/failed is not distinguished in the repo docs (ops.rs deliberately does not model it); needs kit/game evidence first"]
fn missing_quest_finished_class_scenario_finished_guard() {
    let mut vm = Vm::with_seed(Seed::new().succeeded_quest(11));
    let mut ops = guarded(op("check_quest_finished", vec![Arg::Int(11)]), "finished");
    ops.extend(guarded(op("check_quest_finished", vec![Arg::Int(99)]), "unseen_finished"));
    run_ok(&mut vm, &ops);
    assert_eq!((vm.global("finished"), vm.global("unseen_finished")), (1, 0));
}
