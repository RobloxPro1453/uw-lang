//! Per-operation unit tests for `uw_sim` (ROADMAP B0.7).

use uw_sim::{Arg, Op, SimError, SlotSpace, Vm};

#[test]
fn arithmetic_and_bitwise_ops() {
    let mut vm = Vm::new();
    let ops = vec![
        Op::new("assign", vec![Arg::Global("$a".into()), Arg::Int(20)]),
        Op::new("store_add", vec![Arg::Global("$add".into()), Arg::Global("$a".into()), Arg::Int(7)]),
        Op::new("store_sub", vec![Arg::Global("$sub".into()), Arg::Global("$a".into()), Arg::Int(8)]),
        Op::new("store_mul", vec![Arg::Global("$mul".into()), Arg::Global("$a".into()), Arg::Int(3)]),
        Op::new("store_div", vec![Arg::Global("$div".into()), Arg::Int(23), Arg::Int(5)]),
        Op::new("store_mod", vec![Arg::Global("$mod".into()), Arg::Int(23), Arg::Int(5)]),
        Op::new("store_and", vec![Arg::Global("$and".into()), Arg::Int(0b1101), Arg::Int(0b1011)]),
        Op::new("store_or", vec![Arg::Global("$or".into()), Arg::Int(0b1100), Arg::Int(0b0011)]),
        Op::new("val_add", vec![Arg::Global("$a".into()), Arg::Int(5)]),   // 25
        Op::new("val_sub", vec![Arg::Global("$a".into()), Arg::Int(3)]),   // 22
        Op::new("val_mul", vec![Arg::Global("$a".into()), Arg::Int(2)]),   // 44
        Op::new("val_div", vec![Arg::Global("$a".into()), Arg::Int(4)]),   // 11
        Op::new("val_mod", vec![Arg::Global("$a".into()), Arg::Int(6)]),   // 5
        Op::new("val_min", vec![Arg::Global("$a".into()), Arg::Int(3)]),   // 3
        Op::new("val_max", vec![Arg::Global("$a".into()), Arg::Int(9)]),   // 9
        // val_clamp upper bound is exclusive: [0, 8) -> 7
        Op::new("val_clamp", vec![Arg::Global("$a".into()), Arg::Int(0), Arg::Int(8)]),
        Op::new("assign", vec![Arg::Global("$neg".into()), Arg::Int(-42)]),
        Op::new("val_abs", vec![Arg::Global("$neg".into())]),
        Op::new("assign", vec![Arg::Global("$bits".into()), Arg::Int(0b1010)]),
        Op::new("val_and", vec![Arg::Global("$bits".into()), Arg::Int(0b1100)]), // 8
        Op::new("val_or", vec![Arg::Global("$bits".into()), Arg::Int(0b0001)]),  // 9
        Op::new("val_lshift", vec![Arg::Global("$bits".into()), Arg::Int(2)]),   // 36
        Op::new("val_rshift", vec![Arg::Global("$bits".into()), Arg::Int(1)]),   // 18
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.global("add"), 27);
    assert_eq!(vm.global("sub"), 12);
    assert_eq!(vm.global("mul"), 60);
    assert_eq!(vm.global("div"), 4);
    assert_eq!(vm.global("mod"), 3);
    assert_eq!(vm.global("and"), 0b1001);
    assert_eq!(vm.global("or"), 0b1111);
    assert_eq!(vm.global("a"), 7);
    assert_eq!(vm.global("neg"), 42);
    assert_eq!(vm.global("bits"), 18);
}

#[test]
fn fixed_point_conversion_ops() {
    let mut vm = Vm::new();
    let ops = vec![
        Op::new("set_fixed_point_multiplier", vec![Arg::Int(1000)]),
        Op::new("assign", vec![Arg::Reg(0), Arg::Int(7)]),
        Op::new("convert_to_fixed_point", vec![Arg::Reg(0)]),
        Op::new("assign", vec![Arg::Reg(1), Arg::Reg(0)]),
        Op::new("convert_from_fixed_point", vec![Arg::Reg(1)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.regs[0], 7000);
    assert_eq!(vm.regs[1], 7);
}

#[test]
fn try_else_neg_and_this_or_next_control_flow() {
    let mut vm = Vm::new();
    let ops = vec![
        Op::new("assign", vec![Arg::Local(":x".into()), Arg::Int(5)]),
        Op::new("try_begin", vec![]),
        Op::new("eq", vec![Arg::Local(":x".into()), Arg::Int(3)]),
        Op::new("assign", vec![Arg::Global("$branch".into()), Arg::Int(1)]),
        Op::new("else_try", vec![]),
        // (this_or_next|eq, :x, 1), (this_or_next|eq, :x, 5), (eq, :x, 99) -> true!
        Op::or("eq", vec![Arg::Local(":x".into()), Arg::Int(1)]),
        Op::or("eq", vec![Arg::Local(":x".into()), Arg::Int(5)]),
        Op::new("eq", vec![Arg::Local(":x".into()), Arg::Int(99)]),
        Op::neg("gt", vec![Arg::Local(":x".into()), Arg::Int(10)]),
        Op::new("is_between", vec![Arg::Local(":x".into()), Arg::Int(5), Arg::Int(6)]),
        Op::new("assign", vec![Arg::Global("$branch".into()), Arg::Int(2)]),
        Op::new("else_try", vec![]),
        Op::new("assign", vec![Arg::Global("$branch".into()), Arg::Int(3)]),
        Op::new("try_end", vec![]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.global("branch"), 2);
}

#[test]
fn loops_range_backwards_agents_and_parties() {
    let mut vm = Vm::new();
    vm.agents = vec![10, 20, 30];
    vm.parties = vec![100, 200];
    let ops = vec![
        // Sum 1..5 = 10, skipping 3 via a loop-body condition failure
        Op::new("try_for_range", vec![Arg::Local(":i".into()), Arg::Int(1), Arg::Int(5)]),
        Op::new("neq", vec![Arg::Local(":i".into()), Arg::Int(3)]),
        Op::new("val_add", vec![Arg::Global("$sum".into()), Arg::Local(":i".into())]),
        Op::new("try_end", vec![]),
        // Backwards 0..3 -> 2, 1, 0 -> encode as 210
        Op::new("try_for_range_backwards", vec![Arg::Local(":j".into()), Arg::Int(0), Arg::Int(3)]),
        Op::new("val_mul", vec![Arg::Global("$rev".into()), Arg::Int(10)]),
        Op::new("val_add", vec![Arg::Global("$rev".into()), Arg::Local(":j".into())]),
        Op::new("try_end", vec![]),
        // Mock agents sum = 60
        Op::new("try_for_agents", vec![Arg::Local(":a".into())]),
        Op::new("val_add", vec![Arg::Global("$asum".into()), Arg::Local(":a".into())]),
        Op::new("try_end", vec![]),
        // Mock parties sum = 300
        Op::new("try_for_parties", vec![Arg::Local(":p".into())]),
        Op::new("val_add", vec![Arg::Global("$psum".into()), Arg::Local(":p".into())]),
        Op::new("try_end", vec![]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.global("sum"), 7); // 1 + 2 + 4
    assert_eq!(vm.global("rev"), 210);
    assert_eq!(vm.global("asum"), 60);
    assert_eq!(vm.global("psum"), 300);
}

#[test]
fn call_script_params_and_cf_can_fail_scripts() {
    let mut vm = Vm::new();
    vm.add_script(
        "add3",
        vec![
            Op::new("store_script_param_1", vec![Arg::Local(":a".into())]),
            Op::new("store_script_param_2", vec![Arg::Local(":b".into())]),
            Op::new("store_script_param", vec![Arg::Local(":c".into()), Arg::Int(3)]),
            Op::new("store_add", vec![Arg::Reg(0), Arg::Local(":a".into()), Arg::Local(":b".into())]),
            Op::new("val_add", vec![Arg::Reg(0), Arg::Local(":c".into())]),
        ],
    );
    vm.add_script(
        "cf_is_positive",
        vec![
            Op::new("store_script_param_1", vec![Arg::Local(":n".into())]),
            Op::new("gt", vec![Arg::Local(":n".into()), Arg::Int(0)]),
        ],
    );

    let main_ops = vec![
        Op::new("call_script", vec![Arg::Name("script_add3".into()), Arg::Int(4), Arg::Int(5), Arg::Int(6)]),
        Op::new("assign", vec![Arg::Global("$sum".into()), Arg::Reg(0)]),
        Op::new("try_begin", vec![]),
        Op::new("call_script", vec![Arg::Name("script_cf_is_positive".into()), Arg::Int(-3)]),
        Op::new("assign", vec![Arg::Global("$cf".into()), Arg::Int(1)]),
        Op::new("else_try", vec![]),
        Op::new("call_script", vec![Arg::Name("script_cf_is_positive".into()), Arg::Int(3)]),
        Op::new("assign", vec![Arg::Global("$cf".into()), Arg::Int(2)]),
        Op::new("try_end", vec![]),
    ];
    assert!(vm.run_ops(&main_ops).unwrap());
    assert_eq!(vm.global("sum"), 15);
    assert_eq!(vm.global("cf"), 2);
}

#[test]
fn slots_across_all_entity_spaces() {
    let mut vm = Vm::new();
    let ops = vec![
        Op::new("troop_set_slot", vec![Arg::Int(1), Arg::Int(10), Arg::Int(77)]),
        Op::new("troop_get_slot", vec![Arg::Reg(0), Arg::Int(1), Arg::Int(10)]),
        Op::new("troop_slot_eq", vec![Arg::Int(1), Arg::Int(10), Arg::Int(77)]),
        Op::new("troop_slot_ge", vec![Arg::Int(1), Arg::Int(10), Arg::Int(70)]),
        Op::new("party_set_slot", vec![Arg::Int(2), Arg::Int(5), Arg::Int(88)]),
        Op::new("party_get_slot", vec![Arg::Reg(1), Arg::Int(2), Arg::Int(5)]),
        Op::new("party_slot_eq", vec![Arg::Int(2), Arg::Int(5), Arg::Int(88)]),
        Op::new("party_slot_ge", vec![Arg::Int(2), Arg::Int(5), Arg::Int(88)]),
        Op::new("agent_set_slot", vec![Arg::Int(3), Arg::Int(7), Arg::Int(99)]),
        Op::new("agent_get_slot", vec![Arg::Reg(2), Arg::Int(3), Arg::Int(7)]),
        Op::new("agent_slot_eq", vec![Arg::Int(3), Arg::Int(7), Arg::Int(99)]),
        Op::new("agent_slot_ge", vec![Arg::Int(3), Arg::Int(7), Arg::Int(50)]),
        Op::new("faction_set_slot", vec![Arg::Int(4), Arg::Int(1), Arg::Int(11)]),
        Op::new("faction_get_slot", vec![Arg::Reg(3), Arg::Int(4), Arg::Int(1)]),
        Op::new("item_set_slot", vec![Arg::Int(5), Arg::Int(2), Arg::Int(22)]),
        Op::new("item_get_slot", vec![Arg::Reg(4), Arg::Int(5), Arg::Int(2)]),
        Op::new("scene_set_slot", vec![Arg::Int(6), Arg::Int(3), Arg::Int(33)]),
        Op::new("scene_get_slot", vec![Arg::Reg(5), Arg::Int(6), Arg::Int(3)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(&vm.regs[0..6], &[77, 88, 99, 11, 22, 33]);
    assert_eq!(vm.slot(SlotSpace::Troop, 1, 10), 77);
}

#[test]
fn strings_formatting_and_names() {
    let mut vm = Vm::new();
    vm.party_names.insert(5, "Praven".into());
    vm.agent_names.insert(9, "Guard".into());
    let ops = vec![
        Op::new("assign", vec![Arg::Reg(0), Arg::Int(42)]),
        Op::new("str_store_string", vec![Arg::Name("s1".into()), Arg::Text("@Gold={reg0}".into())]),
        Op::new("str_store_string_reg", vec![Arg::Name("s2".into()), Arg::Name("s1".into())]),
        Op::new("troop_set_name", vec![Arg::Name("trp_note".into()), Arg::Name("s2".into())]),
        Op::new("str_store_troop_name", vec![Arg::Name("s3".into()), Arg::Name("trp_note".into())]),
        Op::new("str_store_party_name", vec![Arg::Name("s4".into()), Arg::Int(5)]),
        Op::new("str_store_agent_name", vec![Arg::Name("s5".into()), Arg::Int(9)]),
        Op::new("display_message", vec![Arg::Text("@{s4}: {s3} ({s5})".into()), Arg::Int(0x00FF00)]),
        Op::new("str_clear", vec![Arg::Name("s1".into())]),
        Op::new("str_is_empty", vec![Arg::Name("s1".into())]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.strings[1], "");
    assert_eq!(vm.strings[3], "Gold=42");
    assert_eq!(vm.messages, vec![("Praven: Gold=42 (Guard)".to_owned(), 0x00FF00)]);
}

#[test]
fn positions_and_distances() {
    let mut vm = Vm::new();
    let ops = vec![
        Op::new("set_fixed_point_multiplier", vec![Arg::Int(100)]),
        Op::new("init_position", vec![Arg::Name("pos1".into())]),
        Op::new("position_set_x", vec![Arg::Name("pos1".into()), Arg::Int(300)]), // 3m
        Op::new("position_set_y", vec![Arg::Name("pos1".into()), Arg::Int(400)]), // 4m
        Op::new("position_set_z", vec![Arg::Name("pos1".into()), Arg::Int(0)]),
        Op::new("copy_position", vec![Arg::Name("pos2".into()), Arg::Name("pos1".into())]),
        Op::new("position_move_x", vec![Arg::Name("pos2".into()), Arg::Int(300)]), // +3m -> 6m
        Op::new("position_move_y", vec![Arg::Name("pos2".into()), Arg::Int(400)]), // +4m -> 8m
        Op::new("position_move_z", vec![Arg::Name("pos2".into()), Arg::Int(0)]),
        Op::new("position_get_x", vec![Arg::Reg(0), Arg::Name("pos2".into())]),
        Op::new("position_get_y", vec![Arg::Reg(1), Arg::Name("pos2".into())]),
        Op::new("position_get_z", vec![Arg::Reg(2), Arg::Name("pos2".into())]),
        Op::new("position_rotate_z", vec![Arg::Name("pos2".into()), Arg::Int(90)]),
        Op::new("position_get_rotation_around_z", vec![Arg::Reg(3), Arg::Name("pos2".into())]),
        Op::new("get_distance_between_positions", vec![Arg::Reg(4), Arg::Name("pos1".into()), Arg::Name("pos2".into())]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.regs[0], 600);
    assert_eq!(vm.regs[1], 800);
    assert_eq!(vm.regs[2], 0);
    assert_eq!(vm.regs[3], 90);
    assert_eq!(vm.regs[4], 500); // 3-4-5 triangle -> 5m = 500 cm
}

#[test]
fn scripts_are_callable_by_exact_map_key_and_through_the_script_prefix() {
    let mut vm = Vm::new();
    // A host that inserts a script directly under a `script_`-prefixed key can
    // call it by that exact key; `add_script` instead stores the bare name and
    // the `script_` reference resolves through the prefix strip.
    vm.scripts.insert(
        "script_uw_legacy___after_1_1".into(),
        std::sync::Arc::new(vec![Op::new(
            "assign",
            vec![Arg::Global("$ran".into()), Arg::Int(7)],
        )]),
    );
    assert!(vm
        .run_ops(&[Op::new(
            "call_script",
            vec![Arg::Name("script_uw_legacy___after_1_1".into())],
        )])
        .unwrap());
    assert_eq!(vm.global("$ran"), 7);
    assert!(vm.call("script_uw_legacy___after_1_1", &[]).unwrap());
    vm.add_script(
        "plain_script",
        vec![Op::new("assign", vec![Arg::Global("$plain".into()), Arg::Int(3)])],
    );
    assert!(vm
        .run_ops(&[Op::new("call_script", vec![Arg::Name("script_plain_script".into())])])
        .unwrap());
    assert!(vm.call("script_plain_script", &[]).unwrap());
    assert!(vm.call("plain_script", &[]).unwrap());
    assert_eq!(vm.global("$plain"), 3);
}

#[test]
fn unsupported_op_and_errors_never_pass_silently() {
    let mut vm = Vm::new();
    let err = vm
        .run_ops(&[Op::new("no_such_operation_at_all", vec![Arg::Int(0), Arg::Int(1)])])
        .unwrap_err();
    assert_eq!(err, SimError::UnsupportedOp("no_such_operation_at_all".into()));
    assert_eq!(err.to_string(), "unsupported op no_such_operation_at_all");

    let div_err = vm
        .run_ops(&[Op::new("store_div", vec![Arg::Reg(0), Arg::Int(10), Arg::Int(0)])])
        .unwrap_err();
    assert_eq!(div_err, SimError::DivisionByZero { op: "store_div".into() });
}
