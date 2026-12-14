//! SAL-C07 (ROADMAP H5): `uw_sim` coverage list, class by class.
//!
//! The classes are the comment groups of `supported_ops()` in
//! `crates/uw_sim/src/ops.rs` (199 classified names: 196 kit natives
//! from `kit-meta/easy/ops.json` plus the macro aliases `neq`/`lt`/`le`, which
//! the compiler emits as `neg|eq` / `neg|ge` / `neg|gt`). Per class there is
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
//! | 10 | Menus & screens | 12 | `class10_menus_screens_...` |
//! | 11 | Time & messages | 14 | `class11_time_messages_...` |
//! | 12 | Party rosters | 21 | `class12_party_roster_...` |
//! | 13 | Character level & gold | 6 | `class13_character_...` |
//! | 14 | Presentation overlays | 45 | `class14_overlays_...` |
//! | 15 | Tableau cursor | 26 | `class15_tableau_...` |
//! | 16 | Scene-prop instances | 42 | `class16_scene_props_...` |
//!
//! STOP-list — kit op families NOT in `supported_ops()` (737 of the 1060
//! `ops.json` natives). No scenario here claims them; the boundary test
//! `missing_sim_op_classes_refuse_loudly_...` pins that each representative
//! name answers `SimError::UnsupportedOp`, and the `#[ignore]` tests below
//! record the desired scenario per family with the reason it cannot run yet:
//! agent combat/AI/body state (112 `agent_*` missing), party membership and
//! troop/item/scene-prop record properties (`party_add_leader`,
//! `troop_get_xp`, `item_get_hit_points`),
//! screen/face/player property
//! classes (`change_screen_map`, `face_keys_get_age`),
//! multiplayer/server/team (game-owned; `[DENEY]` per ROADMAP H risks),
//! random beyond the seeded channel (`store_random_in_range` reads the
//! seeded stream; engine-stream parity is not claimed), string
//! and position extras (`str_store_item_name`, `str_store_date`,
//! `position_get_distance_to_terrain`), spawn (`spawn_around_party`), the unevidenced
//! quest pair (`check_quest_finished`, `setup_quest_text` — finished vs
//! concluded is not distinguished in the repo docs, `ops.rs`) and party movement
//! over time (speed/pathing are engine-owned; the current-pair getters read the
//! recorded dispatch — divergence rules have no kit evidence).
//! This file proves the supported classes only; it does not raise the
//! 1060-op coverage number.

use uw_sim::{supported_ops, Arg, Op, PartyStack, Pos, Seed, SimError, SlotSpace, Vm};

fn op(name: &str, args: Vec<Arg>) -> Op {
    Op::new(name, args)
}

fn global(name: &str) -> Arg {
    Arg::Global(format!("${name}"))
}

fn local(name: &str) -> Arg {
    Arg::Local(format!(":{name}"))
}

fn name(s: &str) -> Arg {
    Arg::Name(s.into())
}

fn sreg(n: u8) -> Arg {
    Arg::Name(format!("s{n}"))
}

fn posreg(n: u8) -> Arg {
    Arg::Name(format!("pos{n}"))
}

/// The compiler's guard shape: the assign runs only when the condition holds.
fn guarded(condition: Op, flag: &str) -> Vec<Op> {
    vec![
        Op::new("try_begin", vec![]),
        condition,
        op("assign", vec![global(flag), Arg::Int(1)]),
        Op::new("try_end", vec![]),
    ]
}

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
        op("init_position", vec![posreg(1)]),
        op("position_set_x", vec![posreg(1), Arg::Int(300)]), // 3 m
        op("position_set_y", vec![posreg(1), Arg::Int(400)]), // 4 m
        op("position_set_z", vec![posreg(1), Arg::Int(0)]),
        op("copy_position", vec![posreg(2), posreg(1)]),
        op("position_move_x", vec![posreg(2), Arg::Int(300)]), // +3 m on the copy only
        op("position_move_y", vec![posreg(2), Arg::Int(400)]), // +4 m on the copy only
        op("position_get_x", vec![Arg::Reg(0), posreg(2)]),
        op("position_get_y", vec![Arg::Reg(1), posreg(2)]),
        op("position_get_x", vec![Arg::Reg(2), posreg(1)]),
        op("get_distance_between_positions", vec![Arg::Reg(3), posreg(1), posreg(2)]),
        op("position_move_z", vec![posreg(2), Arg::Int(100)]), // +1 m up
        op("position_get_z", vec![Arg::Reg(4), posreg(2)]),
        op("position_rotate_z", vec![posreg(2), Arg::Int(90)]),
        op("position_get_rotation_around_z", vec![Arg::Reg(5), posreg(2)]),
        // x/y rotation (milli-degrees) + scale (fixed-point meters at x100).
        // The floating form takes degrees × the current multiplier (×100 here),
        // so 45_500 is 455° = 95° once wrapped — get returns 95_000 milli-degrees.
        op("position_rotate_x", vec![posreg(2), Arg::Int(30)]),
        op("position_rotate_y_floating", vec![posreg(2), Arg::Int(45_500)]),
        op("position_get_rotation_around_x", vec![Arg::Reg(6), posreg(2)]),
        op("position_get_rotation_around_y", vec![Arg::Reg(7), posreg(2)]),
        op("position_set_scale_x", vec![posreg(2), Arg::Int(250)]),
        op("position_get_scale_x", vec![Arg::Reg(8), posreg(2)]),
        op("position_get_scale_y", vec![Arg::Reg(9), posreg(2)]),
        op("position_copy_origin", vec![posreg(7), posreg(2)]),
        op("position_get_x", vec![Arg::Reg(10), posreg(7)]),
        // host-seeded agent position into a register; an unseen agent reads zero
        op("agent_get_position", vec![posreg(4), Arg::Int(7)]),
        op("agent_get_position", vec![posreg(5), Arg::Int(99)]),
        // party position round trip is a snapshot of the register at call time
        op("party_set_position", vec![Arg::Int(42), posreg(1)]),
        op("position_move_x", vec![posreg(1), Arg::Int(1000)]),
        op("party_get_position", vec![posreg(6), Arg::Int(42)]),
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
        op("party_set_ai_target_position", vec![Arg::Int(42), posreg(3)]),
        op("party_set_ai_patrol_radius", vec![Arg::Int(42), Arg::Int(3)]),
        op("party_set_ai_initiative", vec![Arg::Int(42), Arg::Int(55)]),
        op("get_party_ai_behavior", vec![Arg::Reg(0), Arg::Int(42)]),
        op("get_party_ai_object", vec![Arg::Reg(1), Arg::Int(42)]),
        op("party_get_ai_initiative", vec![Arg::Reg(2), Arg::Int(42)]),
        op("party_get_ai_target_position", vec![posreg(4), Arg::Int(42)]),
        // the current pair reads the recorded dispatch (module_simple_triggers.py:2192
        // shape: eq the current behavior against an ai_bhvr_* constant)
        op("get_party_ai_current_behavior", vec![Arg::Reg(6), Arg::Int(42)]),
        op("get_party_ai_current_object", vec![Arg::Reg(7), Arg::Int(42)]),
        // an unseen party reads the neutral default through the same getters
        op("get_party_ai_behavior", vec![Arg::Reg(3), Arg::Int(99)]),
        op("get_party_ai_object", vec![Arg::Reg(4), Arg::Int(99)]),
        op("party_get_ai_initiative", vec![Arg::Reg(5), Arg::Int(99)]),
        op("party_get_ai_target_position", vec![posreg(5), Arg::Int(99)]),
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
        op("set_game_menu_tableau_mesh", vec![name("tableau_center_note_mesh"), Arg::Int(7), posreg(3)]),
        op("modify_visitors_at_site", vec![name("sc_village_1")]),
        op("set_visitor", vec![Arg::Int(11), name("trp_farmer"), Arg::Text("dna-x".into())]),
        op("set_visitor", vec![Arg::Int(12), name("trp_player")]), // dna defaults to ""
        op("set_jump_mission", vec![name("mst_village_center")]),
        op("jump_to_scene", vec![name("sc_village_1"), Arg::Int(4)]),
        op("change_screen_mission", vec![]),
        op("start_presentation", vec![name("prsnt_vn_box")]),
        op("presentation_set_duration", vec![Arg::Int(250)]),
        op("mission_cam_set_mode", vec![Arg::Int(1), Arg::Int(0), Arg::Int(0)]),
        op("mission_cam_animate_to_position", vec![posreg(3), Arg::Int(3000), Arg::Int(0)]),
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
    assert_eq!(vm.current_presentation, Some(presentation));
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
    assert_eq!(&vm.regs[10..20], &[15, 0, 1, 1, 3, 15, 4, 9, 0, 0]);
    assert!(vm.party_member_stacks.get(&42).is_none_or(|l| l.is_empty()));
    assert!(vm.party_prisoner_stacks.get(&42).is_none_or(|l| l.is_empty()));
    assert_eq!(&vm.regs[20..22], &[2, 5], "leader merged into the hero stack; force-add bypassed capacity");
    assert!(vm.party_leaders.get(&42).is_none(), "party_clear forgets the leader too");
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
        op("overlay_add_item", vec![global("vol"), Arg::Name("s1".into())]),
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
    assert_eq!(slider.items, vec!["Hatirlanma".to_owned()]);
    assert_eq!(slider.container, -1, "also minted before the container was set");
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
    "presentation_set_duration", "mission_cam_set_mode", "mission_cam_animate_to_position",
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
        ("factions_gear", CLASS_FACTIONS_GEAR),
        ("quest_lifecycle", CLASS_QUEST_LIFECYCLE),
        ("menus_screens", CLASS_MENUS_SCREENS),
        ("time_messages", CLASS_TIME_MESSAGES),
        ("character", CLASS_CHARACTER),
        ("overlays", CLASS_OVERLAYS),
        ("tableau", CLASS_TABLEAU),
        ("scene_props", CLASS_SCENE_PROPS),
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
    assert_eq!(union.len(), 326, "the 16 classes classify the 326 base names (323 kit + neq/lt/le)");
    let mut deduped = union_sorted.clone();
    deduped.dedup();
    assert_eq!(deduped.len(), union.len(), "the classes are disjoint");
}

// ---- STOP boundary: missing classes refuse, never pass ------------------------------

#[test]
fn missing_sim_op_classes_refuse_loudly_instead_of_passing_silently() {
    // Representative kit natives (all in kit-meta/easy/ops.json ops[].native)
    // from each missing family in the header STOP-list. A future lane that
    // implements one must move it into a class above and drop it from here —
    // this test is the tripwire, not a claim that refusal is the end state.
    let missing = [
        "agent_is_alive", "agent_set_animation", "agent_ai_set_aggressiveness", "agent_get_look_position",
        "party_add_template", "party_can_join", "party_get_morale", "spawn_around_party",
        "troop_get_xp", "troop_set_health", "item_get_hit_points",
        "change_screen_map", "change_screen_buy_mercenaries",
        "face_keys_get_age", "multiplayer_send_int_to_player",
        "server_set_friendly_fire", "team_get_score",
        "str_store_date", "position_get_distance_to_terrain",
        "check_quest_finished", "setup_quest_text",
    ];
    let mut vm = Vm::new();
    for name_ in missing {
        assert!(!supported_ops().contains(&name_), "{name_} must not claim support");
        assert_eq!(
            vm.run_ops(&[op(name_, vec![Arg::Int(0)])]),
            Err(SimError::UnsupportedOp(name_.to_owned())),
            "{name_} refuses with an error, never a silent pass"
        );
    }
}

// ---- ignored desired scenarios for the missing families ------------------------------
// Each body states the scenario that is wanted once the family is modeled;
// today the first op refuses, so un-ignoring any of these fails honestly.

#[test]
#[ignore = "STOP: agent combat/AI/body state has no evidenced sim model (animation/ammo/engine-owned movement); needs a design + game evidence before recording semantics are guessed"]
fn missing_agent_class_scenario_alive_guard() {
    let mut vm = Vm::new();
    vm.agents = vec![7];
    let ops = vec![
        Op::new("try_begin", vec![]),
        op("agent_is_alive", vec![Arg::Int(7)]),
        op("assign", vec![global("alive"), Arg::Int(1)]),
        Op::new("try_end", vec![]),
    ];
    run_ok(&mut vm, &ops);
    assert_eq!(vm.global("alive"), 1, "agent 7 is on the roster and alive");
}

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
