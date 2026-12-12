//! Edge cases for `uw_sim` (ROADMAP B0.7, Wave 2B): the places a real build or a real game can reach
//! where a silent pass would hide a bug — division by zero, an arithmetic wrap at the fixed-point edge,
//! an unbalanced `try_begin`, `this_or_next|` with `neg|`, an unknown operation, a loop that never ends.

use uw_sim::{Arg, Op, SimError, SlotSpace, Vm};

fn fixed_point(multiplier: i64) -> Vm {
    let mut vm = Vm::new();
    assert!(vm.run_ops(&[Op::new("set_fixed_point_multiplier", vec![Arg::Int(multiplier)])]).unwrap());
    vm
}

fn err(vm: &mut Vm, ops: &[Op]) -> SimError {
    vm.run_ops(ops).expect_err("this must be an error, never a silent pass")
}

// ---- division -----------------------------------------------------------------------------------

#[test]
fn every_division_op_refuses_a_zero_divisor() {
    for name in ["store_div", "store_mod", "val_div", "val_mod"] {
        let args = if name.starts_with("store_") {
            vec![Arg::Reg(0), Arg::Int(10), Arg::Int(0)]
        } else {
            vec![Arg::Reg(0), Arg::Int(0)]
        };
        let mut vm = Vm::new();
        let error = err(&mut vm, &[Op::new(name, args)]);
        assert_eq!(error, SimError::DivisionByZero { op: name.into() }, "{name}");
        assert!(error.to_string().contains(name), "{error}");
    }
}

#[test]
fn a_zero_divisor_behind_a_local_or_a_register_is_caught_too() {
    let mut vm = Vm::new();
    let error = err(
        &mut vm,
        &[
            Op::new("assign", vec![Arg::Local(":d".into()), Arg::Int(0)]),
            Op::new("store_div", vec![Arg::Reg(0), Arg::Int(10), Arg::Local(":d".into())]),
        ],
    );
    assert_eq!(error, SimError::DivisionByZero { op: "store_div".into() });
}

#[test]
fn a_fixed_point_multiplier_of_zero_is_refused() {
    let mut vm = Vm::new();
    assert_eq!(
        err(&mut vm, &[Op::new("set_fixed_point_multiplier", vec![Arg::Int(0)])]),
        SimError::DivisionByZero { op: "set_fixed_point_multiplier".into() }
    );
    assert_eq!(vm.fixed_point_multiplier, 1, "the old multiplier survives the refusal");
}

#[test]
fn integer_division_truncates_and_keeps_the_sign_of_the_dividend() {
    let mut vm = Vm::new();
    let ops = vec![
        Op::new("store_div", vec![Arg::Reg(0), Arg::Int(7), Arg::Int(2)]),
        Op::new("store_div", vec![Arg::Reg(1), Arg::Int(-7), Arg::Int(2)]),
        Op::new("store_mod", vec![Arg::Reg(2), Arg::Int(-7), Arg::Int(3)]),
        Op::new("store_mod", vec![Arg::Reg(3), Arg::Int(7), Arg::Int(-3)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.regs[0], 3, "7 / 2 truncates towards zero");
    assert_eq!(vm.regs[1], -3);
    assert_eq!(vm.regs[2], -1, "Rust's `%`: the sign follows the dividend");
    assert_eq!(vm.regs[3], 1);
}

// ---- arithmetic at the edges ---------------------------------------------------------------------

#[test]
fn an_overflowing_multiplication_wraps_instead_of_panicking() {
    // Warband's registers are 32-bit and wrap; the simulator keeps them in i64 and wraps there, so a
    // broken loop that multiplies past the end does not abort the run (the step limit still catches it)
    let mut vm = Vm::new();
    let ops = vec![
        Op::new("assign", vec![Arg::Reg(0), Arg::Int(i64::MAX / 2)]),
        Op::new("val_mul", vec![Arg::Reg(0), Arg::Int(4)]),
        Op::new("val_mul", vec![Arg::Reg(0), Arg::Int(2)]),
    ];
    assert!(vm.run_ops(&ops).unwrap(), "the engine wraps, it does not abort");
    // (2^62 - 1) * 8 = 2^65 - 8, which wraps to -8
    assert_eq!(vm.regs[0], -8);
}

#[test]
fn a_fixed_point_conversion_at_the_edge_still_round_trips_through_i128() {
    // Setting x multiplies by 1_000_000 / multiplier into micrometers; at this size the product is
    // nine quintillion, past an i64, so the simulator does the arithmetic in i128 and wraps only at the
    // end. The largest value that still round trips comes back unchanged.
    let mut vm = fixed_point(1000);
    let big = i64::MAX / 1000;
    let ops = vec![
        Op::new("init_position", vec![Arg::Name("pos1".into())]),
        Op::new("position_set_x", vec![Arg::Name("pos1".into()), Arg::Int(big)]),
        Op::new("position_get_x", vec![Arg::Reg(0), Arg::Name("pos1".into())]),
    ];
    assert!(vm.run_ops(&ops).unwrap(), "no panic and no error at the edge");
    assert_eq!(vm.regs[0], big, "1 m is 1_000_000 um, and the round trip divides it again");
}

#[test]
fn a_position_set_past_the_fixed_point_edge_wraps_predictably() {
    // The product leaves an i64; the simulator computes it in i128 and casts the result once, so the
    // stored micrometers are the wrapped product, not a panic and not a silent clamp
    let mut vm = fixed_point(1000);
    let ops = vec![
        Op::new("init_position", vec![Arg::Name("pos1".into())]),
        Op::new("position_set_x", vec![Arg::Name("pos1".into()), Arg::Int(i64::MAX)]),
        Op::new("position_get_x", vec![Arg::Reg(0), Arg::Name("pos1".into())]),
    ];
    assert!(vm.run_ops(&ops).unwrap(), "no panic, a value comes back");
    let um = (i64::MAX as i128 * 1_000_000 / 1000) as i64;
    assert_eq!(vm.regs[0], (um as i128 * 1000 / 1_000_000) as i64);
}

#[test]
fn a_position_rotation_stays_inside_one_turn() {
    let mut vm = Vm::new();
    let ops = vec![
        Op::new("init_position", vec![Arg::Name("pos1".into())]),
        Op::new("position_rotate_z", vec![Arg::Name("pos1".into()), Arg::Int(400)]),
        Op::new("position_rotate_z", vec![Arg::Name("pos1".into()), Arg::Int(-60)]),
        Op::new("position_get_rotation_around_z", vec![Arg::Reg(0), Arg::Name("pos1".into())]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.regs[0], 340, "400 -> 40, then -60 wraps to 340");
}

// ---- try_begin nesting ---------------------------------------------------------------------------

#[test]
fn a_nested_try_begin_leaves_only_the_inner_block_when_it_fails() {
    let mut vm = Vm::new();
    let ops = vec![
        Op::new("assign", vec![Arg::Global("$out".into()), Arg::Int(0)]),
        Op::new("try_begin", vec![]),
        Op::new("eq", vec![Arg::Int(1), Arg::Int(1)]),
        Op::new("try_begin", vec![]),
        Op::new("eq", vec![Arg::Int(1), Arg::Int(2)]),
        Op::new("assign", vec![Arg::Global("$out".into()), Arg::Int(1)]),
        Op::new("try_end", vec![]),
        Op::new("assign", vec![Arg::Global("$out".into()), Arg::Int(2)]),
        Op::new("try_end", vec![]),
        Op::new("assign", vec![Arg::Global("$out".into()), Arg::Int(3)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.global("out"), 3, "the inner block failed, the outer one finished, then the next op ran");
}

#[test]
fn an_else_try_inside_an_else_try_takes_the_right_branch() {
    let mut vm = Vm::new();
    let ops = vec![
        Op::new("assign", vec![Arg::Global("$out".into()), Arg::Int(0)]),
        Op::new("try_begin", vec![]),
        Op::new("eq", vec![Arg::Int(0), Arg::Int(1)]),
        Op::new("assign", vec![Arg::Global("$out".into()), Arg::Int(1)]),
        Op::new("else_try", vec![]),
        Op::new("try_begin", vec![]),
        Op::new("eq", vec![Arg::Int(0), Arg::Int(2)]),
        Op::new("assign", vec![Arg::Global("$out".into()), Arg::Int(2)]),
        Op::new("else_try", vec![]),
        Op::new("assign", vec![Arg::Global("$out".into()), Arg::Int(3)]),
        Op::new("try_end", vec![]),
        Op::new("try_end", vec![]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.global("out"), 3);
}

#[test]
fn a_try_begin_that_never_ends_is_reported_with_its_index() {
    let mut vm = Vm::new();
    let error = err(
        &mut vm,
        &[Op::new("try_begin", vec![]), Op::new("assign", vec![Arg::Reg(0), Arg::Int(1)])],
    );
    assert_eq!(error, SimError::UnbalancedBlock { op: "try_begin".into(), pc: 0 });
}

#[test]
fn a_try_end_that_never_began_is_reported_with_its_index() {
    let mut vm = Vm::new();
    let error = err(&mut vm, &[Op::new("assign", vec![Arg::Reg(0), Arg::Int(1)]), Op::new("try_end", vec![])]);
    assert_eq!(error, SimError::UnbalancedBlock { op: "try_end".into(), pc: 1 });
}

#[test]
fn an_else_try_after_a_loop_header_is_refused() {
    let mut vm = Vm::new();
    let error = err(
        &mut vm,
        &[
            Op::new("try_for_range", vec![Arg::Local(":i".into()), Arg::Int(0), Arg::Int(2)]),
            Op::new("else_try", vec![]),
            Op::new("try_end", vec![]),
        ],
    );
    assert_eq!(error, SimError::UnbalancedBlock { op: "else_try".into(), pc: 1 });
}

#[test]
fn a_loop_header_that_never_ends_is_reported_with_its_index() {
    let mut vm = Vm::new();
    let error = err(
        &mut vm,
        &[Op::new("try_for_range", vec![Arg::Local(":i".into()), Arg::Int(0), Arg::Int(2)])],
    );
    assert_eq!(error, SimError::UnbalancedBlock { op: "try_for_range".into(), pc: 0 });
}

#[test]
fn an_empty_operation_list_runs_and_succeeds() {
    let mut vm = Vm::new();
    assert!(vm.run_ops(&[]).unwrap());
    assert_eq!(vm.steps, 0);
}

// ---- this_or_next| with neg| ---------------------------------------------------------------------

fn neg_or(name: &str, args: Vec<Arg>) -> Op {
    Op { neg: true, this_or_next: true, ..Op::new(name, args) }
}

fn neg_plain(name: &str, args: Vec<Arg>) -> Op {
    Op { neg: true, this_or_next: false, ..Op::new(name, args) }
}

#[test]
fn a_negated_first_operand_of_an_or_group_uses_its_negation() {
    // `(this_or_next|neg|eq x 1), (eq x 5)`: the group holds when x is not 1, or when x is 5
    let holds = |x: i64| {
        let mut vm = Vm::new();
        vm.run_ops(&[neg_or("eq", vec![Arg::Int(x), Arg::Int(1)]), Op::new("eq", vec![Arg::Int(x), Arg::Int(5)])])
            .unwrap()
    };
    assert!(holds(2), "not(2 == 1)");
    assert!(!holds(1), "not(1 == 1) is false and 1 != 5");
    assert!(holds(5), "5 != 1, so the group holds before the second operand is read");
}

#[test]
fn a_negated_second_operand_of_an_or_group_is_negated_too() {
    let holds = |x: i64| {
        let mut vm = Vm::new();
        vm.run_ops(&[Op::or("eq", vec![Arg::Int(x), Arg::Int(1)]), neg_plain("eq", vec![Arg::Int(x), Arg::Int(5)])])
            .unwrap()
    };
    assert!(holds(1), "x == 1");
    assert!(holds(2), "neither 1 nor 5, so not(x == 5)");
    assert!(!holds(5), "5 != 1 and not(5 == 5) is false");
}

#[test]
fn an_or_group_that_holds_neither_holds_nor_poisons_the_next_condition() {
    // `(a or b)`, then a separate condition `false`: the group's result must not carry over
    let mut vm = Vm::new();
    let holds = vm
        .run_ops(&[
            Op::or("eq", vec![Arg::Int(1), Arg::Int(1)]),
            Op::new("eq", vec![Arg::Int(1), Arg::Int(2)]),
            Op::new("eq", vec![Arg::Int(1), Arg::Int(2)]),
        ])
        .unwrap();
    assert!(!holds, "the OR group's result is consumed by the first non-or condition");
}

#[test]
fn a_negated_condition_alone_holds_exactly_when_its_test_fails() {
    let mut vm = Vm::new();
    assert!(vm.run_ops(&[neg_plain("eq", vec![Arg::Int(1), Arg::Int(2)])]).unwrap());
    assert!(!vm.run_ops(&[neg_plain("eq", vec![Arg::Int(1), Arg::Int(1)])]).unwrap());
}

#[test]
fn a_whole_or_group_of_negations_still_reads_one_way() {
    // not(a) or not(b): false only when both hold
    let holds = |a: i64, b: i64| {
        let mut vm = Vm::new();
        vm.run_ops(&[
            neg_or("eq", vec![Arg::Int(a), Arg::Int(1)]),
            neg_plain("eq", vec![Arg::Int(b), Arg::Int(1)]),
        ])
        .unwrap()
    };
    assert!(!holds(1, 1), "both hold");
    assert!(holds(1, 0));
    assert!(holds(0, 1));
    assert!(holds(0, 0));
}

#[test]
fn an_or_group_that_holds_enters_its_branch() {
    // `(this_or_next|eq 9 9), (eq 9 1)`: the OR is true from its first operand, so the branch runs
    let mut vm = Vm::new();
    let ops = vec![
        Op::new("assign", vec![Arg::Global("$out".into()), Arg::Int(0)]),
        Op::new("try_begin", vec![]),
        Op::or("eq", vec![Arg::Int(9), Arg::Int(9)]),
        Op::new("eq", vec![Arg::Int(9), Arg::Int(1)]),
        Op::new("assign", vec![Arg::Global("$out".into()), Arg::Int(1)]),
        Op::new("else_try", vec![]),
        Op::new("assign", vec![Arg::Global("$out".into()), Arg::Int(2)]),
        Op::new("try_end", vec![]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.global("out"), 1);
}

#[test]
fn an_or_group_whose_operands_all_fail_skips_to_else_try() {
    let mut vm = Vm::new();
    let ops = vec![
        Op::new("assign", vec![Arg::Global("$out".into()), Arg::Int(0)]),
        Op::new("try_begin", vec![]),
        Op::or("eq", vec![Arg::Int(9), Arg::Int(8)]),
        Op::new("eq", vec![Arg::Int(9), Arg::Int(1)]),
        Op::new("assign", vec![Arg::Global("$out".into()), Arg::Int(1)]),
        Op::new("else_try", vec![]),
        Op::new("assign", vec![Arg::Global("$out".into()), Arg::Int(2)]),
        Op::new("try_end", vec![]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.global("out"), 2);
}

// ---- unknown operations --------------------------------------------------------------------------

#[test]
fn an_unknown_operation_names_itself_and_changes_nothing() {
    let mut vm = Vm::new();
    let error = err(
        &mut vm,
        &[
            Op::new("assign", vec![Arg::Global("$a".into()), Arg::Int(7)]),
            Op::new("no_such_operation_at_all", vec![Arg::Int(1)]),
        ],
    );
    assert_eq!(error, SimError::UnsupportedOp("no_such_operation_at_all".into()));
    assert_eq!(vm.global("a"), 7, "what ran before the unknown op is kept");
    assert_eq!(error.to_string(), "unsupported op no_such_operation_at_all");
}

#[test]
fn every_name_outside_the_supported_list_is_unsupported() {
    // real kit operation names the simulator has not implemented: `uw build` may emit them, so the
    // simulator has to say so instead of passing
    for name in ["spawn_around_party", "agent_get_look_position", "party_add_template"] {
        let mut vm = Vm::new();
        let error = err(&mut vm, &[Op::new(name, vec![Arg::Int(0)])]);
        assert_eq!(error, SimError::UnsupportedOp(name.into()), "{name}");
    }
}

#[test]
fn the_supported_list_is_long_and_free_of_duplicates() {
    let ops = uw_sim::supported_ops();
    assert!(ops.len() >= 90, "at least the 90 basic operations ({} here)", ops.len());
    let mut sorted = ops.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.len(), ops.len(), "the list names each operation once");
}

// ---- wrong shapes --------------------------------------------------------------------------------

#[test]
fn too_few_arguments_are_reported_before_anything_is_written() {
    let mut vm = Vm::new();
    let error = err(&mut vm, &[Op::new("store_add", vec![Arg::Reg(0), Arg::Int(1)])]);
    assert_eq!(error, SimError::BadArity { op: "store_add".into(), expected: "3", got: 2 });
    assert_eq!(vm.regs[0], 0);
}

#[test]
fn a_write_into_a_text_or_a_name_is_refused() {
    let mut vm = Vm::new();
    let error = err(&mut vm, &[Op::new("assign", vec![Arg::Text("@nope".into()), Arg::Int(1)])]);
    assert!(matches!(error, SimError::BadTarget { .. }), "{error}");
    assert!(error.to_string().contains("assign"), "{error}");
}

#[test]
fn a_register_past_the_end_is_refused() {
    let mut vm = Vm::new();
    let error = err(&mut vm, &[Op::new("assign", vec![Arg::Reg(200), Arg::Int(1)])]);
    assert_eq!(error, SimError::BadTarget { op: "assign".into(), arg: "reg200".into() });
}

#[test]
fn calling_a_script_that_was_never_registered_names_it() {
    let mut vm = Vm::new();
    let error = err(&mut vm, &[Op::new("call_script", vec![Arg::Name("script_missing".into())])]);
    assert_eq!(error, SimError::UnknownScript("script_missing".into()));
    // `script_missing` and `missing` resolve to the same script, so both name the string written
    assert!(error.to_string().contains("missing"), "{error}");
}

// ---- loops that never end ------------------------------------------------------------------------

#[test]
fn a_loop_that_never_ends_hits_the_step_limit_instead_of_hanging() {
    // the bound is pushed forward on every turn, so the loop never reaches it: exactly the bug the
    // step limit exists to catch
    let mut vm = Vm::new();
    vm.step_limit = 5_000;
    let error = err(
        &mut vm,
        &[
            Op::new("assign", vec![Arg::Local(":end".into()), Arg::Int(1)]),
            Op::new("try_for_range", vec![Arg::Local(":t".into()), Arg::Int(0), Arg::Local(":end".into())]),
            Op::new("assign", vec![Arg::Local(":end".into()), Arg::Int(1_000_000)]),
            Op::new("try_end", vec![]),
        ],
    );
    assert_eq!(error, SimError::StepLimitExceeded(5_000));
    assert!(vm.steps > 5_000);
}

#[test]
fn a_bound_that_grows_with_every_turn_hits_the_step_limit() {
    // a `while` whose body raises the bound faster than the counter: nothing ever ends it
    let mut vm = Vm::new();
    vm.step_limit = 2_000;
    let error = err(
        &mut vm,
        &[
            Op::new("assign", vec![Arg::Local(":end".into()), Arg::Int(2)]),
            Op::new("try_for_range", vec![Arg::Local(":t".into()), Arg::Int(0), Arg::Local(":end".into())]),
            Op::new("val_add", vec![Arg::Local(":end".into()), Arg::Int(1000)]),
            Op::new("try_end", vec![]),
        ],
    );
    assert_eq!(error, SimError::StepLimitExceeded(2_000));
    assert!(vm.steps > 2_000, "it ran past the limit and was stopped there");
}

#[test]
fn a_break_that_lowers_the_bound_ends_the_loop_before_the_limit() {
    // the same loop, but the bound drops to the counter: it ends on its own
    let mut vm = Vm::new();
    vm.step_limit = 1_000;
    let ops = vec![
        Op::new("assign", vec![Arg::Local(":end".into()), Arg::Int(1_000_000)]),
        Op::new("assign", vec![Arg::Local(":turns".into()), Arg::Int(0)]),
        Op::new("try_for_range", vec![Arg::Local(":t".into()), Arg::Int(0), Arg::Local(":end".into())]),
        Op::new("val_add", vec![Arg::Local(":turns".into()), Arg::Int(1)]),
        Op::new("assign", vec![Arg::Local(":end".into()), Arg::Local(":t".into())]),
        Op::new("try_end", vec![]),
    ];
    assert!(vm.run_ops(&ops).unwrap(), "the break idiom ends the loop at once");
    assert_eq!(vm.steps, 6, "one turn of six operations");
}

#[test]
fn a_range_whose_lower_bound_is_not_below_its_upper_runs_no_turn() {
    let ranges = [(3, 3), (5, 2)];
    for (lo, hi) in ranges {
        let mut vm = Vm::new();
        let ops = vec![
            Op::new("assign", vec![Arg::Global("$turns".into()), Arg::Int(0)]),
            Op::new("try_for_range", vec![Arg::Local(":i".into()), Arg::Int(lo), Arg::Int(hi)]),
            Op::new("val_add", vec![Arg::Global("$turns".into()), Arg::Int(1)]),
            Op::new("try_end", vec![]),
        ];
        assert!(vm.run_ops(&ops).unwrap(), "{lo}..{hi}");
        assert_eq!(vm.global("turns"), 0, "{lo}..{hi} is empty");
    }
}

#[test]
fn a_loop_over_no_agents_skips_its_body() {
    let mut vm = Vm::new();
    let ops = vec![
        Op::new("assign", vec![Arg::Global("$turns".into()), Arg::Int(0)]),
        Op::new("try_for_agents", vec![Arg::Local(":a".into())]),
        Op::new("val_add", vec![Arg::Global("$turns".into()), Arg::Int(1)]),
        Op::new("try_end", vec![]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.global("turns"), 0);
}

#[test]
fn a_runaway_recursion_hits_the_call_depth_limit() {
    let mut vm = Vm::new();
    vm.call_depth_limit = 4;
    vm.add_script("recurse", vec![Op::new("call_script", vec![Arg::Name("script_recurse".into())])]);
    let error = err(&mut vm, &[Op::new("call_script", vec![Arg::Name("script_recurse".into())])]);
    assert_eq!(error, SimError::CallDepthExceeded(4));
}

#[test]
fn a_missing_script_parameter_reads_zero() {
    let mut vm = Vm::new();
    vm.add_script(
        "params",
        vec![
            Op::new("store_script_param_1", vec![Arg::Reg(0)]),
            Op::new("store_script_param_2", vec![Arg::Reg(1)]),
            Op::new("store_script_param", vec![Arg::Reg(2), Arg::Int(9)]),
        ],
    );
    assert!(vm.call("params", &[3]).unwrap());
    assert_eq!(&vm.regs[0..3], &[3, 0, 0], "a parameter never given reads 0");
}

// ---- text registers ------------------------------------------------------------------------------

#[test]
fn a_text_register_past_the_end_is_refused() {
    let mut vm = Vm::new();
    let error = err(&mut vm, &[Op::new("str_store_string", vec![Arg::Name("s200".into()), Arg::Text("@x".into())])]);
    assert!(matches!(error, SimError::BadTarget { .. }), "{error}");
}

#[test]
fn an_unknown_hole_in_a_text_is_filled_with_its_register_or_left_as_it_is() {
    let mut vm = Vm::new();
    assert!(vm
        .run_ops(&[
            Op::new("assign", vec![Arg::Reg(0), Arg::Int(5)]),
            Op::new(
                "str_store_string",
                vec![Arg::Name("s1".into()), Arg::Text("@{reg0} {reg999} {s999} {nope}".into())],
            ),
        ])
        .unwrap());
    // an out-of-range placeholder stays literal (both branches, visibly) instead
    // of silently becoming 0/empty; a hole that is not `regN`/`sN` stays literal too
    assert_eq!(vm.strings[1], "5 {reg999} {s999} {nope}");
}

#[test]
fn an_empty_text_register_is_empty_until_it_is_written() {
    let mut vm = Vm::new();
    assert!(vm.run_ops(&[Op::new("str_is_empty", vec![Arg::Name("s42".into())])]).unwrap());
    // the write and the read in one block: the register is not empty any more
    assert!(
        vm.run_ops(&[
            Op::new("str_store_string", vec![Arg::Name("s42".into()), Arg::Text("@x".into())]),
            Op::new("str_is_empty", vec![Arg::Name("s42".into())]),
        ])
        .is_ok()
    );
    assert!(!vm.run_ops(&[Op::new("str_is_empty", vec![Arg::Name("s42".into())])]).unwrap());
}

#[test]
fn a_result_string_is_a_copy_that_a_later_write_cannot_change() {
    // `set_result_string` hands the text over; the register it came from is free again afterwards
    let mut vm = Vm::new();
    let ops = vec![
        Op::new("str_store_string", vec![Arg::Name("s1".into()), Arg::Text("@gold".into())]),
        Op::new("set_result_string", vec![Arg::Name("s1".into())]),
        Op::new("str_store_string", vec![Arg::Name("s1".into()), Arg::Text("@silver".into())]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.result_string, "gold");
    assert_eq!(vm.strings[1], "silver");
}

#[test]
fn a_result_string_can_be_named_through_a_number_register() {
    // the kit writes the string register number in a number register when it builds one at runtime
    let mut vm = Vm::new();
    let ops = vec![
        Op::new("str_store_string", vec![Arg::Name("s7".into()), Arg::Text("@silver".into())]),
        Op::new("assign", vec![Arg::Reg(3), Arg::Int(7)]),
        Op::new("set_result_string", vec![Arg::Reg(3)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.result_string, "silver");
    // a register that names nothing past the pool is refused
    let mut vm = Vm::new();
    let error = err(
        &mut vm,
        &[
            Op::new("assign", vec![Arg::Reg(3), Arg::Int(200)]),
            Op::new("set_result_string", vec![Arg::Reg(3)]),
        ],
    );
    assert!(matches!(error, SimError::BadTarget { .. }), "{error}");
}

// ---- slots across spaces -------------------------------------------------------------------------

#[test]
fn the_same_slot_number_on_two_spaces_is_two_values() {
    let mut vm = Vm::new();
    let ops = vec![
        Op::new("troop_set_slot", vec![Arg::Int(4), Arg::Int(2), Arg::Int(11)]),
        Op::new("party_set_slot", vec![Arg::Int(4), Arg::Int(2), Arg::Int(22)]),
        Op::new("agent_set_slot", vec![Arg::Int(4), Arg::Int(2), Arg::Int(33)]),
        Op::new("troop_get_slot", vec![Arg::Reg(0), Arg::Int(4), Arg::Int(2)]),
        Op::new("party_get_slot", vec![Arg::Reg(1), Arg::Int(4), Arg::Int(2)]),
        Op::new("agent_get_slot", vec![Arg::Reg(2), Arg::Int(4), Arg::Int(2)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(&vm.regs[0..3], &[11, 22, 33]);
    assert_eq!(vm.slot(SlotSpace::Item, 4, 2), 0, "an untouched space reads 0");
}

// ---- deterministic ids ---------------------------------------------------------------------------

#[test]
fn a_symbolic_name_gets_the_same_id_on_every_resolve() {
    let mut vm = Vm::new();
    let first = vm.resolve_name("p_town_6");
    assert_eq!(vm.resolve_name("p_town_6"), first);
    assert_eq!(vm.resolve_name("p_town_6"), first, "stable across calls");
    assert_ne!(vm.resolve_name("p_town_7"), first, "a new name gets a new id");
    assert!(vm.resolve_name("p_town_7") > 1000, "auto ids start past the kit's own");
}

#[test]
fn names_the_host_never_bound_are_listed_instead_of_passing_silently() {
    let mut vm = Vm::new();
    assert!(vm.unbound_names.is_empty());
    let town = vm.resolve_name("p_town_6");
    assert_eq!(vm.resolve_name("p_town_6"), town, "the id assignment itself is unchanged");
    assert_eq!(vm.unbound_names, ["p_town_6"], "invented once, listed once");
    // built-ins and numeric names are never invented, hence never listed
    assert_eq!(vm.resolve_name("trp_player"), 0);
    assert_eq!(vm.resolve_name("42"), 42);
    assert_eq!(vm.unbound_names, ["p_town_6"]);
    // a typo'd name inside an op list lands on the same list, in first-seen order
    assert!(vm
        .run_ops(&[Op::new("assign", vec![Arg::Reg(0), Arg::Name("trp_knigth_typo".into())])])
        .unwrap());
    assert_eq!(vm.unbound_names, ["p_town_6", "trp_knigth_typo"]);
    // binding the name to a real id takes it off the list again
    vm.bind_name("trp_knigth_typo", 777);
    assert_eq!(vm.unbound_names, ["p_town_6"]);
    assert_eq!(vm.resolve_name("trp_knigth_typo"), 777);
}

#[test]
fn a_registered_script_is_reachable_with_or_without_its_prefix() {
    let mut vm = Vm::new();
    vm.add_script("script_answer", vec![Op::new("assign", vec![Arg::Reg(0), Arg::Int(7)])]);
    assert!(vm.call("answer", &[]).unwrap());
    assert_eq!(vm.regs[0], 7);
    assert!(vm.call("script_answer", &[]).unwrap());
    assert_eq!(vm.regs[0], 7);
}

// ---- overflow at the position/register edges ----------------------------------------------------

#[test]
fn position_moves_and_rotations_wrap_at_the_edges_instead_of_panicking() {
    // `x_um += …` and `rot + deg` used plain addition, which panics on overflow in
    // debug builds (these fields are public, so any extreme value can be preset).
    let mut vm = Vm::new();
    vm.positions[0].x_um = i64::MAX;
    vm.positions[0].rot_z_deg = i64::MAX;
    // The move carries the global flag (1): the default local move would rotate
    // the step by the preset i64::MAX-degree yaw, which is meaningless here —
    // this test pins only the overflow wrapping of the addition itself.
    let ops = vec![
        Op::new("position_move_x", vec![Arg::Name("pos0".into()), Arg::Int(1), Arg::Int(1)]),
        Op::new("position_rotate_z", vec![Arg::Name("pos0".into()), Arg::Int(1)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.positions[0].x_um, i64::MIN + 9_999, "MAX + 1cm wraps");
    assert_eq!(vm.positions[0].rot_z_deg, 352, "i64::MIN rem_euclid 360");
}

#[test]
fn the_distance_between_opposite_extremes_does_not_overflow() {
    // MAX - MIN overflows i64 (panic in debug); the subtraction is done in i128.
    let mut vm = Vm::new();
    vm.positions[0].x_um = i64::MAX;
    vm.positions[1].x_um = i64::MIN;
    let ops = vec![Op::new(
        "get_distance_between_positions",
        vec![Arg::Reg(0), Arg::Name("pos0".into()), Arg::Name("pos1".into())],
    )];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.regs[0], 1_844_674_407_370_955, "(|MAX - MIN| um) / 10_000 rounded");
}

#[test]
fn a_zero_fixed_point_multiplier_set_directly_is_an_error_never_a_panic() {
    // `set_fixed_point_multiplier` refuses 0, but the field is public: preset it and
    // the dividing ops must report DivisionByZero instead of dividing by zero.
    let mut vm = Vm::new();
    vm.fixed_point_multiplier = 0;
    assert_eq!(
        err(&mut vm, &[Op::new("convert_from_fixed_point", vec![Arg::Local(":x".into())])]),
        SimError::DivisionByZero { op: "convert_from_fixed_point".into() }
    );
    assert_eq!(
        err(&mut vm, &[Op::new("position_set_x", vec![Arg::Name("pos0".into()), Arg::Int(5)])]),
        SimError::DivisionByZero { op: "position_set_x".into() }
    );
}

#[test]
fn a_preset_huge_step_count_hits_the_limit_instead_of_overflowing() {
    let mut vm = Vm::new();
    vm.steps = usize::MAX;
    assert_eq!(
        err(&mut vm, &[Op::new("assign", vec![Arg::Local(":x".into()), Arg::Int(1)])]),
        SimError::StepLimitExceeded(vm.step_limit)
    );
}

#[test]
fn a_backwards_range_over_a_huge_span_is_lazy_and_hits_the_step_limit() {
    // The backwards loop used to materialise the whole span into a Vec first
    // (4 billion i64s here: hang/OOM before the first turn).
    let mut vm = Vm::new();
    let ops = vec![
        Op::new(
            "try_for_range_backwards",
            vec![Arg::Local(":i".into()), Arg::Int(0), Arg::Int(4_000_000_000)],
        ),
        Op::new("assign", vec![Arg::Local(":x".into()), Arg::Int(1)]),
        Op::new("try_end", vec![]),
    ];
    assert_eq!(err(&mut vm, &ops), SimError::StepLimitExceeded(vm.step_limit));
}

#[test]
fn a_backwards_range_still_counts_down_to_its_lower_bound() {
    let mut vm = Vm::new();
    let ops = vec![
        Op::new("assign", vec![Arg::Global("$sum".into()), Arg::Int(0)]),
        Op::new(
            "try_for_range_backwards",
            vec![Arg::Local(":i".into()), Arg::Int(0), Arg::Int(3)],
        ),
        Op::new("val_add", vec![Arg::Global("$sum".into()), Arg::Local(":i".into())]),
        Op::new("try_end", vec![]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.global("$sum"), 3, "2 + 1 + 0");
}
