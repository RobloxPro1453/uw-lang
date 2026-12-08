//! End-to-end scenarios run entirely inside `uw_sim` (ROADMAP B0.7, Wave 2B).
//!
//! Each test is one small program written as an operation list, run top to bottom the way the engine
//! would run it, and checked by what it leaves behind: variables, registers, slots, messages. Every list
//! is the exact shape the compiler writes for one UW construct (`crates/uw_core/src/lower`: a `for` over
//! a range, a `while … max`, `break`/`continue`, an early `return`, `count`/`sum`, a `class` row, a
//! text, a position, a hook's answer), so the simulator is checked against the operations a real build
//! produces, without the compiler here.

use uw_sim::{Arg, Op, SlotSpace, Vm};

fn global(name: &str) -> Arg {
    Arg::Global(format!("${name}"))
}

fn local(name: &str) -> Arg {
    Arg::Local(format!(":{name}"))
}

fn op(name: &str, args: Vec<Arg>) -> Op {
    Op::new(name, args)
}

fn run(ops: Vec<Op>) -> Vm {
    let mut vm = Vm::new();
    assert!(vm.run_ops(&ops).expect("the scenario runs cleanly"), "the whole block completes");
    vm
}

#[test]
fn a_counted_sum_walks_its_range_upper_exclusive() {
    // `sum i for i in 1..5`: 1 + 2 + 3 + 4, in thousandths like every UW number
    let vm = run(vec![
        op("assign", vec![global("acc"), Arg::Int(0)]),
        op("try_for_range", vec![local("i_n"), Arg::Int(1), Arg::Int(5)]),
        op("store_mul", vec![local("i"), local("i_n"), Arg::Int(1000)]),
        op("val_add", vec![global("acc"), local("i")]),
        op("try_end", vec![]),
    ]);
    assert_eq!(vm.global("acc"), 10_000);
}

#[test]
fn a_where_clause_skips_the_turns_its_condition_refuses() {
    // `count i in 0..10 where i > 6`: 7, 8, 9
    let vm = run(vec![
        op("assign", vec![global("n"), Arg::Int(0)]),
        op("try_for_range", vec![local("i_n"), Arg::Int(0), Arg::Int(10)]),
        op("store_mul", vec![local("i"), local("i_n"), Arg::Int(1000)]),
        op("gt", vec![local("i"), Arg::Int(6000)]),
        op("val_add", vec![global("n"), Arg::Int(1000)]),
        op("try_end", vec![]),
    ]);
    assert_eq!(vm.global("n"), 3_000);
}

#[test]
fn a_break_lowers_the_loop_bound_to_the_counter() {
    // `for i in 0..10 { if i == 4 { break } s += i }` exactly as `lower/stmt.rs` writes it: `break` sets
    // the turn's stop flag and drops the bound to the raw counter, so no turn follows, and the rest of
    // the turn runs only while the flag is 0.
    let vm = run(vec![
        op("assign", vec![global("s"), Arg::Int(0)]),
        op("assign", vec![local("end"), Arg::Int(10)]),
        op("try_for_range", vec![local("i_n"), Arg::Int(0), local("end")]),
        op("assign", vec![local("skip"), Arg::Int(0)]),
        op("store_mul", vec![local("i"), local("i_n"), Arg::Int(1000)]),
        Op::new("try_begin", vec![]),
        op("eq", vec![local("i"), Arg::Int(4000)]),
        op("assign", vec![local("skip"), Arg::Int(1)]),
        op("assign", vec![local("end"), local("i_n")]),
        op("try_end", vec![]),
        Op::new("try_begin", vec![]),
        op("eq", vec![local("skip"), Arg::Int(0)]),
        op("val_add", vec![global("s"), local("i")]),
        op("try_end", vec![]),
        op("try_end", vec![]),
    ]);
    assert_eq!(vm.global("s"), 6_000, "0+1+2+3, then the bound ends the loop");
    assert!(vm.steps < 200, "the break ends the loop at once ({} steps)", vm.steps);
}

#[test]
fn a_continue_skips_only_the_rest_of_its_turn() {
    // `for i in 0..6 { if i % 2 == 1 { continue } s += i }`: 0 + 2 + 4
    let vm = run(vec![
        op("assign", vec![global("s"), Arg::Int(0)]),
        op("try_for_range", vec![local("i_n"), Arg::Int(0), Arg::Int(6)]),
        op("store_mul", vec![local("i"), local("i_n"), Arg::Int(1000)]),
        op("assign", vec![local("skip"), Arg::Int(0)]),
        Op::new("try_begin", vec![]),
        op("store_mod", vec![local("m"), local("i"), Arg::Int(2000)]),
        op("eq", vec![local("m"), Arg::Int(1000)]),
        op("assign", vec![local("skip"), Arg::Int(1)]),
        op("try_end", vec![]),
        Op::new("try_begin", vec![]),
        op("eq", vec![local("skip"), Arg::Int(0)]),
        op("val_add", vec![global("s"), local("i")]),
        op("try_end", vec![]),
        op("try_end", vec![]),
    ]);
    assert_eq!(vm.global("s"), 6_000, "0+2+4");
}

#[test]
fn a_while_stops_when_its_condition_drops_the_bound_to_zero() {
    // `while i < 5 { s += i; i += 1 }`, exactly as `while_stmt` writes it
    let vm = run(vec![
        op("assign", vec![local("i"), Arg::Int(0)]),
        op("assign", vec![global("s"), Arg::Int(0)]),
        op("assign", vec![local("end"), Arg::Int(10_000)]),
        op("try_for_range", vec![local("turns"), Arg::Int(0), local("end")]),
        Op::new("try_begin", vec![]),
        op("lt", vec![local("i"), Arg::Int(5000)]),
        Op::new("else_try", vec![]),
        op("assign", vec![local("end"), Arg::Int(0)]),
        op("try_end", vec![]),
        op("gt", vec![local("end"), Arg::Int(0)]),
        op("val_add", vec![global("s"), local("i")]),
        op("val_add", vec![local("i"), Arg::Int(1000)]),
        op("try_end", vec![]),
    ]);
    assert_eq!(vm.global("s"), 10_000, "0+1+2+3+4, then the dropped bound ends the loop");
    assert!(vm.steps < 100, "six turns, not ten thousand ({} steps)", vm.steps);
}

#[test]
fn a_while_max_caps_the_turn_count() {
    // `while n < 100 max 3 { n += 1 }`: the condition still holds at the cap, the cap ends it
    let vm = run(vec![
        op("assign", vec![global("n"), Arg::Int(0)]),
        op("assign", vec![local("end"), Arg::Int(3)]),
        op("try_for_range", vec![local("turns"), Arg::Int(0), local("end")]),
        Op::new("try_begin", vec![]),
        op("lt", vec![global("n"), Arg::Int(100_000)]),
        Op::new("else_try", vec![]),
        op("assign", vec![local("end"), Arg::Int(0)]),
        op("try_end", vec![]),
        op("gt", vec![local("end"), Arg::Int(0)]),
        op("val_add", vec![global("n"), Arg::Int(1000)]),
        op("try_end", vec![]),
    ]);
    assert_eq!(vm.global("n"), 3_000, "three turns, then the bound runs out");
}

#[test]
fn an_early_return_sets_the_flag_that_guards_the_rest() {
    // `if i > 2 { return 7 } out = i`: the answer goes to `reg0`, the flag stops what follows
    let early = |i: i64| {
        let vm = run(vec![
            op("assign", vec![global("out"), Arg::Int(0)]),
            op("assign", vec![Arg::Reg(0), Arg::Int(0)]),
            op("assign", vec![local("ret"), Arg::Int(0)]),
            Op::new("try_begin", vec![]),
            op("gt", vec![Arg::Int(i), Arg::Int(3000)]),
            op("assign", vec![Arg::Reg(0), Arg::Int(7000)]),
            op("assign", vec![local("ret"), Arg::Int(1)]),
            op("try_end", vec![]),
            Op::new("try_begin", vec![]),
            op("eq", vec![local("ret"), Arg::Int(0)]),
            op("assign", vec![global("out"), Arg::Int(i)]),
            op("try_end", vec![]),
        ]);
        (vm.regs[0], vm.global("out"))
    };
    assert_eq!(early(5_000), (7_000, 0), "the early answer is kept, the tail is skipped");
    assert_eq!(early(1_000), (0, 1_000), "no early answer: the tail runs");
}

#[test]
fn an_if_else_chain_runs_only_the_first_holding_branch() {
    // `if x == 1 { a } else if x == 2 { b } else { c }` with x = 2
    let vm = run(vec![
        op("assign", vec![global("branch"), Arg::Int(0)]),
        Op::new("try_begin", vec![]),
        op("eq", vec![Arg::Int(2), Arg::Int(1)]),
        op("assign", vec![global("branch"), Arg::Int(1)]),
        Op::new("else_try", vec![]),
        Op::new("try_begin", vec![]),
        op("eq", vec![Arg::Int(2), Arg::Int(2)]),
        op("assign", vec![global("branch"), Arg::Int(2)]),
        op("try_end", vec![]),
        Op::new("else_try", vec![]),
        op("assign", vec![global("branch"), Arg::Int(3)]),
        op("try_end", vec![]),
    ]);
    assert_eq!(vm.global("branch"), 2);
}

#[test]
fn a_text_built_from_two_registers_reaches_the_message() {
    let vm = run(vec![
        op("assign", vec![Arg::Reg(0), Arg::Int(42)]),
        op("str_store_string", vec![Arg::Name("s1".into()), Arg::Text("@Praven".into())]),
        op("str_store_string", vec![Arg::Name("s2".into()), Arg::Text("@{s1} has {reg0} men".into())]),
        op("display_message", vec![Arg::Name("s2".into())]),
    ]);
    assert_eq!(vm.messages, vec![("Praven has 42 men".to_owned(), 0xFFFFFF)]);
}

#[test]
fn a_position_moved_on_one_axis_keeps_the_others() {
    let vm = run(vec![
        op("set_fixed_point_multiplier", vec![Arg::Int(1000)]),
        op("init_position", vec![Arg::Name("pos1".into())]),
        op("position_set_x", vec![Arg::Name("pos1".into()), Arg::Int(3000)]),
        op("position_set_y", vec![Arg::Name("pos1".into()), Arg::Int(4000)]),
        op("position_set_z", vec![Arg::Name("pos1".into()), Arg::Int(0)]),
        // the kit moves a position in centimetres: 100 cm on x only
        op("position_move_x", vec![Arg::Name("pos1".into()), Arg::Int(100)]),
        op("position_get_x", vec![Arg::Reg(0), Arg::Name("pos1".into())]),
        op("position_get_y", vec![Arg::Reg(1), Arg::Name("pos1".into())]),
        op("position_get_z", vec![Arg::Reg(2), Arg::Name("pos1".into())]),
    ]);
    assert_eq!(&vm.regs[0..3], &[4000, 4000, 0], "3 m + 1 m on x, y untouched");
}

#[test]
fn a_three_four_five_triangle_gives_the_distance_the_engine_reports() {
    let vm = run(vec![
        op("set_fixed_point_multiplier", vec![Arg::Int(100)]),
        op("init_position", vec![Arg::Name("pos1".into())]),
        op("init_position", vec![Arg::Name("pos2".into())]),
        op("position_set_x", vec![Arg::Name("pos1".into()), Arg::Int(300)]),
        op("position_set_y", vec![Arg::Name("pos1".into()), Arg::Int(400)]),
        op("get_distance_between_positions", vec![Arg::Reg(0), Arg::Name("pos1".into()), Arg::Name("pos2".into())]),
    ]);
    assert_eq!(vm.regs[0], 500, "5 m in cm");
}

#[test]
fn a_class_like_row_is_reserved_written_and_read_back() {
    // the shape `class Camp max 4 { nights = 0 }` uses: a hidden troop, one slot per column, `_alive` at
    // slot 8 (0 = free, 1 = live, 2 = reserved while a constructor fills it)
    let mut vm = run(vec![
        // the constructor's first free row
        op("assign", vec![local("row"), Arg::Int(-1)]),
        op("try_for_range", vec![local("n"), Arg::Int(0), Arg::Int(4)]),
        op("eq", vec![local("row"), Arg::Int(-1)]),
        op("store_add", vec![local("slot"), local("n"), Arg::Int(8)]),
        op("troop_get_slot", vec![local("held"), Arg::Name("trp_uwstore".into()), local("slot")]),
        op("eq", vec![local("held"), Arg::Int(0)]),
        op("troop_set_slot", vec![Arg::Name("trp_uwstore".into()), local("slot"), Arg::Int(2)]),
        op("assign", vec![local("row"), local("n")]),
        op("try_end", vec![]),
        // nights = 2
        op("store_add", vec![local("slot"), local("row"), Arg::Int(3)]),
        op("troop_set_slot", vec![Arg::Name("trp_uwstore".into()), local("slot"), Arg::Int(2000)]),
        // read it back through the field's guard, the way `k.nights` does
        op("assign", vec![global("out"), Arg::Int(-1)]),
        Op::new("try_begin", vec![]),
        op("is_between", vec![local("row"), Arg::Int(0), Arg::Int(4)]),
        op("store_add", vec![local("slot"), local("row"), Arg::Int(3)]),
        op("troop_get_slot", vec![global("out"), Arg::Name("trp_uwstore".into()), local("slot")]),
        op("try_end", vec![]),
        op("assign", vec![global("row"), local("row")]),
    ]);
    let store = vm.resolve_name("trp_uwstore");
    assert_eq!(vm.global("row"), 0, "row 0 was free and was taken");
    assert_eq!(vm.global("out"), 2_000, "the field read back what was written");
    assert_eq!(vm.slot(SlotSpace::Troop, store, 3), 2_000);
    assert_eq!(vm.slot(SlotSpace::Troop, store, 8), 2, "row 0 is reserved");
}

#[test]
fn free_gives_the_row_back_only_when_it_is_live() {
    let mut vm = Vm::new();
    let store = Arg::Name("trp_uwstore".into());
    let store_id = vm.resolve_name("trp_uwstore");
    // `c.free()`: inside the row's span, and only for a row that is live (1)
    let free = |row: i64| {
        vec![
            op("assign", vec![local("row"), Arg::Int(row)]),
            Op::new("try_begin", vec![]),
            op("is_between", vec![local("row"), Arg::Int(0), Arg::Int(4)]),
            op("store_add", vec![local("slot"), local("row"), Arg::Int(8)]),
            op("troop_get_slot", vec![local("held"), store.clone(), local("slot")]),
            op("eq", vec![local("held"), Arg::Int(1)]),
            op("troop_set_slot", vec![store.clone(), local("slot"), Arg::Int(0)]),
            op("try_end", vec![]),
        ]
    };
    // row 1 is live: it goes back
    vm.set_slot(SlotSpace::Troop, store_id, 9, 1);
    assert!(vm.run_ops(&free(1)).unwrap());
    assert_eq!(vm.slot(SlotSpace::Troop, store_id, 9), 0, "a live row is given back");
    // a row a constructor still holds (2) is never given away under it
    vm.set_slot(SlotSpace::Troop, store_id, 10, 2);
    assert!(vm.run_ops(&free(2)).unwrap());
    assert_eq!(vm.slot(SlotSpace::Troop, store_id, 10), 2, "a reserved row stays reserved");
}

#[test]
fn a_native_hook_answer_reaches_the_trigger_result_and_reg0() {
    // `override script.game_get_troop_wage(troop) -> number`: answer in thousandths, given back whole
    let mut vm = Vm::new();
    vm.add_script(
        "answer",
        vec![
            op("store_script_param_1", vec![local("troop")]),
            Op::new("try_begin", vec![]),
            op("eq", vec![local("troop"), Arg::Int(0)]),
            op("assign", vec![local("answer"), Arg::Int(5000)]),
            Op::new("else_try", vec![]),
            op("assign", vec![local("answer"), Arg::Int(10_000)]),
            op("try_end", vec![]),
            op("store_div", vec![local("whole"), local("answer"), Arg::Int(1000)]),
            op("set_trigger_result", vec![local("whole")]),
            op("assign", vec![Arg::Reg(0), local("whole")]),
        ],
    );
    assert!(vm.call("answer", &[0]).unwrap());
    assert_eq!(vm.trigger_result, 5, "the hook's answer, in whole units");
    assert_eq!(vm.regs[0], 5, "Native's caller reads reg0");
}

#[test]
fn a_native_hook_answer_over_its_parameter_takes_the_second_branch() {
    let mut vm = Vm::new();
    vm.add_script(
        "answer",
        vec![
            op("store_script_param_1", vec![local("troop")]),
            Op::new("try_begin", vec![]),
            op("eq", vec![local("troop"), Arg::Int(0)]),
            op("assign", vec![local("answer"), Arg::Int(5000)]),
            Op::new("else_try", vec![]),
            op("assign", vec![local("answer"), Arg::Int(10_000)]),
            op("try_end", vec![]),
            op("store_div", vec![local("whole"), local("answer"), Arg::Int(1000)]),
            op("set_trigger_result", vec![local("whole")]),
        ],
    );
    assert!(vm.call("answer", &[7]).unwrap());
    assert_eq!(vm.trigger_result, 10, "a real troop takes the dearer branch");
}

#[test]
fn a_kit_script_with_parameters_hands_its_answer_back_in_reg0() {
    let mut vm = Vm::new();
    vm.add_script(
        "add_scaled",
        vec![
            op("store_script_param_1", vec![local("a")]),
            op("store_script_param_2", vec![local("b")]),
            op("store_add", vec![Arg::Reg(0), local("a"), local("b")]),
        ],
    );
    assert!(vm.call("script_add_scaled", &[3000, 4000]).unwrap());
    assert_eq!(vm.regs[0], 7_000);
}

#[test]
fn a_text_hook_answer_is_left_in_the_result_string() {
    // `override script.game_get_money_text(amount) -> text { return "gold" }`: the answer function writes
    // its string register and `set_result_string` copies it out (header_operations.py:63)
    let vm = run(vec![
        op("str_store_string", vec![Arg::Name("s37".into()), Arg::Text("@gold".into())]),
        op("set_result_string", vec![Arg::Name("s37".into())]),
    ]);
    assert_eq!(vm.result_string, "gold");
}

#[test]
fn a_game_start_block_seeds_globals_before_the_first_script_runs() {
    let mut vm = Vm::new();
    vm.add_script(
        "run",
        vec![
            op("val_add", vec![global("hp"), Arg::Int(1000)]),
            op("val_mul", vec![global("hp"), Arg::Int(3)]),
        ],
    );
    vm.run_ops(&[op("assign", vec![global("hp"), Arg::Int(7500)])]).unwrap();
    assert!(vm.call("run", &[]).unwrap());
    // 75 + 1 = 76 ... in thousandths: 7500 + 1000 = 8500, then x3
    assert_eq!(vm.global("hp"), 25_500);
}

#[test]
fn a_script_calling_another_sees_its_reg0_immediately() {
    // a script's answer comes back in `reg0`; the caller copies it out right after the call
    let mut vm = Vm::new();
    vm.add_script(
        "double",
        vec![
            op("store_script_param_1", vec![local("n")]),
            op("store_mul", vec![Arg::Reg(0), local("n"), Arg::Int(2)]),
        ],
    );
    let ops = vec![
        op("call_script", vec![Arg::Name("script_double".into()), Arg::Int(21)]),
        op("assign", vec![global("out"), Arg::Reg(0)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.global("out"), 42);
}

#[test]
fn a_slot_written_on_one_entity_never_leaks_into_another() {
    let vm = run(vec![
        op("troop_set_slot", vec![Arg::Int(1), Arg::Int(5), Arg::Int(11)]),
        op("troop_set_slot", vec![Arg::Int(2), Arg::Int(5), Arg::Int(22)]),
        op("troop_get_slot", vec![Arg::Reg(0), Arg::Int(1), Arg::Int(5)]),
        op("troop_get_slot", vec![Arg::Reg(1), Arg::Int(2), Arg::Int(5)]),
        op("troop_get_slot", vec![Arg::Reg(2), Arg::Int(3), Arg::Int(5)]),
    ]);
    assert_eq!(&vm.regs[0..3], &[11, 22, 0], "an unseen troop reads 0");
}

#[test]
fn a_loop_over_agents_can_be_ended_by_a_flag_after_a_break() {
    // `try_for_agents` has no bound to lower, so the compiler keeps a flag: later turns do nothing
    let mut vm = Vm::new();
    vm.agents = vec![1, 2, 3, 4, 5];
    let ops = vec![
        op("assign", vec![global("n"), Arg::Int(0)]),
        op("assign", vec![local("brk"), Arg::Int(0)]),
        op("try_for_agents", vec![local("a")]),
        op("eq", vec![local("brk"), Arg::Int(0)]),
        Op::new("try_begin", vec![]),
        op("eq", vec![local("a"), Arg::Int(3)]),
        op("assign", vec![local("brk"), Arg::Int(1)]),
        op("try_end", vec![]),
        op("eq", vec![local("brk"), Arg::Int(0)]),
        op("val_add", vec![global("n"), Arg::Int(1000)]),
        op("try_end", vec![]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.global("n"), 2_000, "agents 1 and 2 counted, then the break");
}
