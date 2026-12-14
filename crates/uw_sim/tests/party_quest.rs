//! W9-11 (supports flagship L1 probe + W7-15 K4 remainder): party map-AI and
//! quest-lifecycle ops. The sim records the dispatch calls only — it never
//! walks a party toward its AI target over time, and quest lifecycle ops
//! mutate the same host-visible state the `check_quest_*` conditions read.
//! Ops whose semantics are not evidenced in `ops.json`/docs stay refused:
//! `check_quest_finished` (finished vs concluded not distinguished in the
//! docs) and `setup_quest_text` / `setup_quest_giver` (text setup, no readable
//! state behind their signatures). The `get_party_ai_current_*` pair reads the
//! recorded dispatch (the planned pair): how the engine's current pair can
//! diverge from it has no kit evidence, so no divergence is modeled — movement
//! over time is never integrated.

use std::collections::{BTreeMap, BTreeSet};

use uw_sim::{supported_ops, Arg, Op, PartyAi, Pos, Seed, SimError, Vm};

fn op(name: &str, args: Vec<Arg>) -> Op {
    Op::new(name, args)
}

fn global(name: &str) -> Arg {
    Arg::Global(format!("${name}"))
}

fn pos_reg(n: u8) -> Arg {
    Arg::Name(format!("pos{n}"))
}

/// Wraps `condition` in the try_begin shape the compiler writes for a guard:
/// the guarded assign runs only when the condition holds.
fn guarded(condition: Op, flag: &str) -> Vec<Op> {
    vec![
        Op::new("try_begin", vec![]),
        condition,
        op("assign", vec![global(flag), Arg::Int(1)]),
        Op::new("try_end", vec![]),
    ]
}

const PARTY: i64 = 42;
const TARGET_PARTY: i64 = 7;
const QUEST: i64 = 10;

fn placed(x_um: i64, y_um: i64) -> Pos {
    Pos { x_um, y_um, z_um: 0, rot_z_deg: 0 }
}

#[test]
fn party_ai_dispatch_is_recorded_and_read_back_through_the_get_ops() {
    let mut vm = Vm::new();
    vm.positions[3] = placed(5_000_000, 6_000_000);
    // behavior 6 = ai_bhvr_travel_to_point (header_parties.py:52-64)
    let ops = vec![
        op("party_set_ai_behavior", vec![Arg::Int(PARTY), Arg::Int(6)]),
        op("party_set_ai_object", vec![Arg::Int(PARTY), Arg::Int(TARGET_PARTY)]),
        op("party_set_ai_target_position", vec![Arg::Int(PARTY), pos_reg(3)]),
        op("party_set_ai_patrol_radius", vec![Arg::Int(PARTY), Arg::Int(3)]),
        op("party_set_ai_initiative", vec![Arg::Int(PARTY), Arg::Int(55)]),
        op("get_party_ai_behavior", vec![Arg::Reg(0), Arg::Int(PARTY)]),
        op("get_party_ai_object", vec![Arg::Reg(1), Arg::Int(PARTY)]),
        op("party_get_ai_initiative", vec![Arg::Reg(2), Arg::Int(PARTY)]),
        op("party_get_ai_target_position", vec![pos_reg(4), Arg::Int(PARTY)]),
        op("get_party_ai_current_behavior", vec![Arg::Reg(3), Arg::Int(PARTY)]),
        op("get_party_ai_current_object", vec![Arg::Reg(4), Arg::Int(PARTY)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(&vm.regs[0..3], &[6, TARGET_PARTY, 55], "behavior, object, initiative read back");
    assert_eq!(&vm.regs[3..5], &[6, TARGET_PARTY], "the current pair mirrors the recorded dispatch");
    assert_eq!(vm.positions[4], placed(5_000_000, 6_000_000), "target position reads back");
    assert_eq!(
        vm.party_ai_state(PARTY),
        PartyAi {
            behavior: 6,
            object: TARGET_PARTY,
            target_position: placed(5_000_000, 6_000_000),
            patrol_radius_km: 3,
            initiative: 55,
        },
        "the whole recorded dispatch, patrol radius included (it has no getter op)"
    );
    // a snapshot, not a view: moving the register afterwards rewrites nothing
    vm.positions[3] = placed(9_000_000, 9_000_000);
    assert_eq!(vm.party_ai_state(PARTY).target_position, placed(5_000_000, 6_000_000));
    // and recording the dispatch did not move the party itself anywhere
    assert_eq!(vm.party_position(PARTY), Pos::default(), "no movement is simulated");
}

#[test]
fn an_unseen_party_reads_hold_no_target_and_zero_positions() {
    let mut vm = Vm::new();
    let ops = vec![
        op("get_party_ai_behavior", vec![Arg::Reg(0), Arg::Int(99)]),
        op("get_party_ai_object", vec![Arg::Reg(1), Arg::Int(99)]),
        op("party_get_ai_initiative", vec![Arg::Reg(2), Arg::Int(99)]),
        op("party_get_ai_target_position", vec![pos_reg(1), Arg::Int(99)]),
        op("party_get_position", vec![pos_reg(2), Arg::Int(99)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(&vm.regs[0..3], &[0, 0, 0], "ai_bhvr_hold / no target / 0 initiative by default");
    assert_eq!(vm.positions[1], Pos::default(), "the default AI target position");
    assert_eq!(vm.positions[2], Pos::default(), "an unplaced party hands over zero");
    assert_eq!(vm.party_ai_state(99), PartyAi::default());
    assert!(!vm.party_ai.contains_key(&99), "reading a getter created no state");
}

#[test]
fn party_set_position_teleports_the_recorded_position_and_get_reads_it_back() {
    let mut vm = Vm::new();
    vm.positions[5] = placed(-1_500_000, 2_500_000);
    let ops = vec![
        op("party_set_position", vec![Arg::Int(PARTY), pos_reg(5)]),
        op("party_get_position", vec![pos_reg(6), Arg::Int(PARTY)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.positions[6], placed(-1_500_000, 2_500_000));
    // the snapshot semantics again: clearing the source register changes nothing stored
    vm.positions[5] = Pos::default();
    assert_eq!(vm.party_position(PARTY), placed(-1_500_000, 2_500_000));
}

#[test]
fn seeded_party_ai_and_positions_read_through_the_get_ops() {
    let ai = PartyAi {
        behavior: 2, // ai_bhvr_follow_party range; stored literally either way
        object: TARGET_PARTY,
        target_position: placed(1_000_000, 1_000_000),
        patrol_radius_km: 0,
        initiative: 80,
    };
    let seed = Seed::new()
        .party_position(PARTY, placed(3_000_000, 4_000_000))
        .party_ai(PARTY, ai);
    let mut vm = Vm::with_seed(seed);
    let ops = vec![
        op("get_party_ai_behavior", vec![Arg::Reg(0), Arg::Int(PARTY)]),
        op("party_get_ai_initiative", vec![Arg::Reg(1), Arg::Int(PARTY)]),
        op("party_get_position", vec![pos_reg(1), Arg::Int(PARTY)]),
        op("party_get_ai_target_position", vec![pos_reg(2), Arg::Int(PARTY)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(&vm.regs[0..2], &[2, 80]);
    assert_eq!(vm.positions[1], placed(3_000_000, 4_000_000));
    assert_eq!(vm.positions[2], placed(1_000_000, 1_000_000));

    // seeding overwrites a recorded dispatch, like relations and factions do
    assert!(vm.run_ops(&[op("party_set_ai_behavior", vec![Arg::Int(PARTY), Arg::Int(0)])]).unwrap());
    vm.apply_seed(Seed::new().party_ai(PARTY, ai));
    assert_eq!(vm.party_ai_state(PARTY).behavior, 2, "the seeded behavior replaces the recorded one");
}

#[test]
fn party_ai_setters_accept_symbolic_party_names() {
    // The built-in p_main_party binding (Vm::new) resolves to 0, like every op.
    let mut vm = Vm::new();
    let ops = vec![
        op("party_set_ai_behavior", vec![Arg::Name("p_main_party".into()), Arg::Int(6)]),
        op("get_party_ai_behavior", vec![Arg::Reg(0), Arg::Name("p_main_party".into())]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.regs[0], 6);
    assert_eq!(vm.party_ai_state(0).behavior, 6);
}

#[test]
fn party_ai_and_position_ops_refuse_wrong_arity() {
    let mut vm = Vm::new();
    assert_eq!(
        vm.run_ops(&[op("party_set_ai_behavior", vec![Arg::Int(PARTY)])]),
        Err(SimError::BadArity { op: "party_set_ai_behavior".into(), expected: "2", got: 1 })
    );
    assert_eq!(
        vm.run_ops(&[op("party_get_position", vec![Arg::Int(PARTY)])]),
        Err(SimError::BadArity { op: "party_get_position".into(), expected: "2", got: 1 })
    );
    assert_eq!(
        vm.run_ops(&[op("party_set_ai_target_position", vec![Arg::Int(PARTY), Arg::Int(1), Arg::Int(2)])]),
        Err(SimError::BadArity { op: "party_set_ai_target_position".into(), expected: "2", got: 3 })
    );
    assert!(vm.party_ai.is_empty(), "a refused dispatch recorded nothing");
}

#[test]
fn start_quest_activates_and_the_active_condition_sees_it() {
    let mut vm = Vm::new();
    let mut ops = guarded(op("check_quest_active", vec![Arg::Int(QUEST)]), "before");
    ops.push(op("start_quest", vec![Arg::Int(QUEST)]));
    ops.extend(guarded(op("check_quest_active", vec![Arg::Int(QUEST)]), "after"));
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!((vm.global("before"), vm.global("after")), (0, 1));
    assert!(vm.quest_active.contains(&QUEST));
}

#[test]
fn succeed_and_fail_also_conclude_and_stop_being_active() {
    let mut vm = Vm::with_seed(
        Seed::new().active_quest(QUEST).active_quest(QUEST + 1),
    );
    let ops = vec![
        op("succeed_quest", vec![Arg::Int(QUEST)]),
        op("fail_quest", vec![Arg::Int(QUEST + 1)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    let mut checks = guarded(op("check_quest_succeeded", vec![Arg::Int(QUEST)]), "s_ok");
    checks.extend(guarded(op("check_quest_failed", vec![Arg::Int(QUEST + 1)]), "f_ok"));
    checks.extend(guarded(op("check_quest_concluded", vec![Arg::Int(QUEST)]), "s_concluded"));
    checks.extend(guarded(op("check_quest_concluded", vec![Arg::Int(QUEST + 1)]), "f_concluded"));
    checks.extend(guarded(Op::neg("check_quest_active", vec![Arg::Int(QUEST)]), "s_not_active"));
    checks.extend(guarded(Op::neg("check_quest_active", vec![Arg::Int(QUEST + 1)]), "f_not_active"));
    checks.extend(guarded(Op::neg("check_quest_failed", vec![Arg::Int(QUEST)]), "s_not_failed"));
    checks.extend(guarded(Op::neg("check_quest_succeeded", vec![Arg::Int(QUEST + 1)]), "f_not_succeeded"));
    assert!(vm.run_ops(&checks).unwrap());
    assert_eq!(
        (
            vm.global("s_ok"), vm.global("f_ok"), vm.global("s_concluded"), vm.global("f_concluded"),
            vm.global("s_not_active"), vm.global("f_not_active"), vm.global("s_not_failed"),
            vm.global("f_not_succeeded"),
        ),
        (1, 1, 1, 1, 1, 1, 1, 1),
        "succeed/fail conclude (their header comments) and are no longer active"
    );
}

#[test]
fn complete_cancel_and_conclude_mutate_only_the_state_their_names_say() {
    let mut vm = Vm::with_seed(
        Seed::new()
            .active_quest(QUEST)
            .active_quest(QUEST + 1)
            .active_quest(QUEST + 2),
    );
    let ops = vec![
        op("complete_quest", vec![Arg::Int(QUEST)]),
        op("cancel_quest", vec![Arg::Int(QUEST + 1)]),
        op("conclude_quest", vec![Arg::Int(QUEST + 2)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    // complete: done, but not succeeded and not concluded — succeed/fail's "#also
    // concludes" is exactly what sets them apart from complete.
    assert!(!vm.quest_active.contains(&QUEST));
    assert!(!vm.quest_succeeded.contains(&QUEST), "complete is not succeed");
    assert!(!vm.quest_concluded.contains(&QUEST), "complete does not conclude");
    // cancel: stops being active, marks neither failed nor concluded.
    assert!(!vm.quest_active.contains(&(QUEST + 1)));
    assert!(!vm.quest_failed.contains(&(QUEST + 1)), "cancel is not fail");
    assert!(!vm.quest_concluded.contains(&(QUEST + 1)), "cancel does not conclude");
    // conclude: concluded and no longer active, outcome untouched.
    assert!(vm.quest_concluded.contains(&(QUEST + 2)));
    assert!(!vm.quest_active.contains(&(QUEST + 2)));
    assert!(!vm.quest_succeeded.contains(&(QUEST + 2)));
    assert!(!vm.quest_failed.contains(&(QUEST + 2)));
}

#[test]
fn quest_progression_is_recorded_per_quest() {
    let mut vm = Vm::with_seed(Seed::new().quest_progression(QUEST + 9, 3));
    let ops = vec![
        op("set_quest_progression", vec![Arg::Int(QUEST), Arg::Int(25)]),
        op("assign", vec![global("tmp"), Arg::Int(7)]),
        op("set_quest_progression", vec![Arg::Int(QUEST), global("tmp")]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.quest_progression_value(QUEST), 7, "the last write wins, variable or not");
    assert_eq!(vm.quest_progression_value(QUEST + 9), 3, "seeded progression survives");
    assert_eq!(vm.quest_progression_value(QUEST + 1), 0, "an unseen quest reads 0");
    assert_eq!(
        vm.run_ops(&[op("set_quest_progression", vec![Arg::Int(QUEST)])]),
        Err(SimError::BadArity { op: "set_quest_progression".into(), expected: "2", got: 1 })
    );
}

#[test]
fn seeded_failed_and_concluded_quests_read_through_the_conditions() {
    let mut vm = Vm::with_seed(
        Seed::new().failed_quest(QUEST).concluded_quest(QUEST).succeeded_quest(QUEST + 1),
    );
    let mut ops = guarded(op("check_quest_failed", vec![Arg::Int(QUEST)]), "failed");
    ops.extend(guarded(op("check_quest_concluded", vec![Arg::Int(QUEST)]), "concluded"));
    ops.extend(guarded(Op::neg("check_quest_failed", vec![Arg::Int(QUEST + 1)]), "not_failed"));
    ops.extend(guarded(op("check_quest_succeeded", vec![Arg::Int(QUEST + 1)]), "succeeded"));
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(
        (vm.global("failed"), vm.global("concluded"), vm.global("not_failed"), vm.global("succeeded")),
        (1, 1, 1, 1)
    );
}

#[test]
fn a_full_lifecycle_story_start_progress_succeed_reads_consistently() {
    // The shape a mod quest script writes: start, set progression, succeed.
    let mut vm = Vm::new();
    let ops = vec![
        op("start_quest", vec![Arg::Int(QUEST)]),
        op("set_quest_progression", vec![Arg::Int(QUEST), Arg::Int(50)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert!(vm.quest_active.contains(&QUEST));
    assert_eq!(vm.quest_progression_value(QUEST), 50);
    let mut mid = guarded(op("check_quest_active", vec![Arg::Int(QUEST)]), "mid_active");
    mid.extend(guarded(Op::neg("check_quest_succeeded", vec![Arg::Int(QUEST)]), "mid_not_succeeded"));
    assert!(vm.run_ops(&mid).unwrap());
    assert_eq!((vm.global("mid_active"), vm.global("mid_not_succeeded")), (1, 1));

    assert!(vm.run_ops(&[op("succeed_quest", vec![Arg::Int(QUEST)])]).unwrap());
    let mut end = guarded(op("check_quest_succeeded", vec![Arg::Int(QUEST)]), "end_succeeded");
    end.extend(guarded(op("check_quest_concluded", vec![Arg::Int(QUEST)]), "end_concluded"));
    end.extend(guarded(Op::neg("check_quest_active", vec![Arg::Int(QUEST)]), "end_not_active"));
    assert!(vm.run_ops(&end).unwrap());
    assert_eq!(
        (vm.global("end_succeeded"), vm.global("end_concluded"), vm.global("end_not_active")),
        (1, 1, 1)
    );
    assert_eq!(vm.quest_progression_value(QUEST), 50, "concluding does not wipe progression");
}

#[test]
fn quest_lifecycle_ops_refuse_wrong_arity_and_change_nothing() {
    let mut vm = Vm::with_seed(Seed::new().active_quest(QUEST));
    for name in ["start_quest", "complete_quest", "succeed_quest", "fail_quest", "cancel_quest", "conclude_quest"] {
        assert_eq!(
            vm.run_ops(&[op(name, vec![])]),
            Err(SimError::BadArity { op: name.into(), expected: "1", got: 0 }),
            "{name} with no quest id"
        );
    }
    assert_eq!(vm.quest_active, BTreeSet::from([QUEST]), "every refusal left the state alone");
    assert!(vm.quest_succeeded.is_empty() && vm.quest_failed.is_empty() && vm.quest_concluded.is_empty());
}

#[test]
fn unevidenced_ops_stay_refused_with_error() {
    // STOP RULE: semantics beyond their signatures are not evidenced in
    // ops.json/docs, so these keep refusing instead of being guessed at one.
    let skipped = [
        "check_quest_finished",          // finished vs concluded undistinguished (:102)
        "setup_quest_text",              // text setup, no readable state (:559)
        "setup_quest_giver",             // giver text link, no readable state (:560)
    ];
    let mut vm = Vm::new();
    for name in skipped {
        assert!(!supported_ops().contains(&name), "{name} must not claim support");
        let result = vm.run_ops(&[op(name, vec![Arg::Int(QUEST), Arg::Int(0)])]);
        assert_eq!(result, Err(SimError::UnsupportedOp(name.to_owned())), "{name} refuses with error");
    }
}

#[test]
fn every_new_op_is_listed_as_supported() {
    for name in [
        "party_get_position",
        "party_set_position",
        "party_set_ai_behavior",
        "get_party_ai_behavior",
        "get_party_ai_current_behavior",
        "party_set_ai_object",
        "get_party_ai_object",
        "get_party_ai_current_object",
        "party_set_ai_target_position",
        "party_get_ai_target_position",
        "party_set_ai_patrol_radius",
        "party_set_ai_initiative",
        "party_get_ai_initiative",
        "start_quest",
        "complete_quest",
        "succeed_quest",
        "fail_quest",
        "cancel_quest",
        "conclude_quest",
        "set_quest_progression",
        "check_quest_failed",
        "check_quest_concluded",
    ] {
        assert!(supported_ops().contains(&name), "{name} is supported");
    }
}

#[test]
fn the_default_seed_leaves_the_new_party_and_quest_state_neutral() {
    let seeded = Vm::with_seed(Seed::default());
    let plain = Vm::new();
    assert_eq!(seeded.party_ai, plain.party_ai);
    assert_eq!(seeded.party_positions, plain.party_positions);
    assert_eq!(seeded.quest_failed, plain.quest_failed);
    assert_eq!(seeded.quest_concluded, plain.quest_concluded);
    assert_eq!(seeded.quest_progression, plain.quest_progression);
    assert_eq!(seeded.party_ai_state(PARTY), PartyAi::default());
    assert_eq!(seeded.party_position(PARTY), Pos::default());
    assert_eq!(
        seeded.party_positions,
        BTreeMap::<i64, Pos>::new(),
        "builder-created maps start empty, like the seed's other fields"
    );
}
