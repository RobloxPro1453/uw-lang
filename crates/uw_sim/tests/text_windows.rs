//! Register-window survival across script calls (ROADMAP B2.1k, sim side).
//!
//! `Vm` keeps one flat register file (`regs`/`strings`/`positions`,
//! `src/lib.rs:117-119`) plus `result_string` (`src/lib.rs:132`); `exec_frame`
//! freshens only the frame's locals (`src/ops.rs:217`) and `call_script`
//! (`src/ops.rs:651-672`) saves/restores nothing. So a text or position put in a
//! register window before a call is still there after it — and a callee writing
//! the *same* window clobbers it. Keeping caller and callee windows disjoint is
//! the compiler's discipline; these tests pin both halves of that contract. Two
//! further channels are pinned at the end: a string register passed as a
//! `call_script` argument travels as its register number (script params are
//! integers, and `read_str_reg` accepts a local holding that number), and the
//! sim-only `str_store_result_string` op loads a `set_result_string` answer back
//! into a string register for caller ops.

use uw_sim::{Arg, Op, Pos, SimError, Vm};

fn global(name: &str) -> Arg {
    Arg::Global(format!("${name}"))
}

fn local(name: &str) -> Arg {
    Arg::Local(format!(":{name}"))
}

fn op(name: &str, args: Vec<Arg>) -> Op {
    Op::new(name, args)
}

fn sreg(n: u8) -> Arg {
    Arg::Name(format!("s{n}"))
}

fn posreg(n: u8) -> Arg {
    Arg::Name(format!("pos{n}"))
}

/// Caller window `s37` + numeric window `reg10` survive a call whose callee
/// writes only its own windows (`s38`, `reg0`).
#[test]
fn caller_string_window_survives_a_call_that_uses_its_own_window() {
    let mut vm = Vm::new();
    vm.add_script(
        "touch_own_window",
        vec![
            op("str_store_string", vec![sreg(38), Arg::Text("@callee".into())]),
            op("assign", vec![Arg::Reg(0), Arg::Int(7)]),
        ],
    );
    let ops = vec![
        op("str_store_string", vec![sreg(37), Arg::Text("@caller keeps this".into())]),
        op("assign", vec![Arg::Reg(10), Arg::Int(1234)]),
        op("call_script", vec![Arg::Name("script_touch_own_window".into())]),
        // the caller reads its window back with ops, after the call has returned
        op("str_store_string_reg", vec![sreg(39), sreg(37)]),
        op("display_message", vec![sreg(39)]),
        op("display_message", vec![sreg(38)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.strings[37], "caller keeps this");
    assert_eq!(
        vm.messages,
        vec![
            ("caller keeps this".to_owned(), 0xFFFFFF),
            ("callee".to_owned(), 0xFFFFFF),
        ]
    );
    assert_eq!(vm.regs[10], 1234, "the numeric window survives too");
    assert_eq!(vm.regs[0], 7, "the callee's own answer window is visible afterwards");
}

/// The callee reads the caller's input window (`s37`, plus `reg0`) and answers
/// in its own output window (`s38`); the caller reads the answer after return.
#[test]
fn callee_reads_the_caller_window_and_answers_in_its_own() {
    let mut vm = Vm::new();
    vm.add_script(
        "greet",
        vec![op("str_store_string", vec![sreg(38), Arg::Text("@{s37} has {reg0} men".into())])],
    );
    let ops = vec![
        op("assign", vec![Arg::Reg(0), Arg::Int(42)]),
        op("str_store_string", vec![sreg(37), Arg::Text("@Praven".into())]),
        op("call_script", vec![Arg::Name("script_greet".into())]),
        op("display_message", vec![sreg(38)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.messages, vec![("Praven has 42 men".to_owned(), 0xFFFFFF)]);
    assert_eq!(vm.strings[37], "Praven", "reading a window does not consume it");
}

/// No save/restore: a callee writing the caller's own window replaces its
/// contents. This is the shared-register semantics the compiler's disjoint
/// windows exist to avoid.
#[test]
fn a_callee_writing_the_callers_window_clobbers_it() {
    let mut vm = Vm::new();
    vm.add_script(
        "overwrite",
        vec![op("str_store_string", vec![sreg(37), Arg::Text("@callee overwrote".into())])],
    );
    let ops = vec![
        op("str_store_string", vec![sreg(37), Arg::Text("@mine".into())]),
        op("call_script", vec![Arg::Name("script_overwrite".into())]),
        op("display_message", vec![sreg(37)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.messages, vec![("callee overwrote".to_owned(), 0xFFFFFF)]);
}

/// A `-> text` hook's answer: the callee stores its string and
/// `set_result_string` copies it out (`src/ops.rs:706-711`); the caller keeps
/// running afterwards and the answer is still there at the end.
#[test]
fn result_string_set_by_the_callee_is_visible_after_the_call() {
    let mut vm = Vm::new();
    vm.add_script(
        "money_text",
        vec![
            op("str_store_string", vec![sreg(37), Arg::Text("@gold".into())]),
            op("set_result_string", vec![sreg(37)]),
        ],
    );
    let ops = vec![
        op("call_script", vec![Arg::Name("script_money_text".into())]),
        op("assign", vec![global("after"), Arg::Int(1)]),
        op("str_store_string", vec![sreg(38), Arg::Text("@still here".into())]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.result_string, "gold");
    assert_eq!(vm.global("after"), 1, "the caller ran on past the call");
}

/// `set_result_string` snapshots the window (`.clone()`, `src/ops.rs:709`):
/// later writes to the same string register do not leak into the answer.
#[test]
fn result_string_is_a_snapshot_not_a_view_of_the_window() {
    let mut vm = Vm::new();
    vm.add_script(
        "money_text",
        vec![
            op("str_store_string", vec![sreg(37), Arg::Text("@first".into())]),
            op("set_result_string", vec![sreg(37)]),
        ],
    );
    let ops = vec![
        op("call_script", vec![Arg::Name("script_money_text".into())]),
        op("str_store_string", vec![sreg(37), Arg::Text("@second".into())]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.strings[37], "second");
    assert_eq!(vm.result_string, "first");
}

/// The answer set two frames down is still the answer when the outer script
/// returns without setting its own: nothing on the call path rewrites it.
#[test]
fn result_string_survives_nested_call_returns() {
    let mut vm = Vm::new();
    vm.add_script(
        "inner_text",
        vec![
            op("str_store_string", vec![sreg(37), Arg::Text("@inner gold".into())]),
            op("set_result_string", vec![sreg(37)]),
        ],
    );
    vm.add_script(
        "outer",
        vec![
            op("call_script", vec![Arg::Name("script_inner_text".into())]),
            op("assign", vec![global("outer_done"), Arg::Int(1)]),
        ],
    );
    let ops = vec![op("call_script", vec![Arg::Name("script_outer".into())])];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.global("outer_done"), 1);
    assert_eq!(vm.result_string, "inner gold");
}

/// Caller position window `pos37` (x/y/z + rotation) survives a call whose
/// callee initialises only its own window `pos38`.
#[test]
fn caller_position_window_survives_a_call_that_uses_another_window() {
    let mut vm = Vm::new();
    vm.add_script(
        "elsewhere",
        vec![
            op("init_position", vec![posreg(38)]),
            op("position_set_x", vec![posreg(38), Arg::Int(9000)]),
        ],
    );
    let ops = vec![
        op("set_fixed_point_multiplier", vec![Arg::Int(1000)]),
        op("init_position", vec![posreg(37)]),
        op("position_set_x", vec![posreg(37), Arg::Int(3000)]),
        op("position_set_y", vec![posreg(37), Arg::Int(4000)]),
        op("position_set_z", vec![posreg(37), Arg::Int(500)]),
        op("position_rotate_z", vec![posreg(37), Arg::Int(30)]),
        op("call_script", vec![Arg::Name("script_elsewhere".into())]),
        op("position_get_x", vec![Arg::Reg(0), posreg(37)]),
        op("position_get_y", vec![Arg::Reg(1), posreg(37)]),
        op("position_get_z", vec![Arg::Reg(2), posreg(37)]),
        op("position_get_rotation_around_z", vec![Arg::Reg(3), posreg(37)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(&vm.regs[0..4], &[3000, 4000, 500, 30], "every part of pos37 is intact");
    assert_eq!(vm.positions[38].x_um, 9_000_000, "the callee's window holds its 9 m");
}

/// Positions travel by window too: the callee copies the caller's `pos37`
/// into its own `pos38`, moves it, and the caller reads both afterwards —
/// the input window unchanged, the answer window holding the moved copy.
#[test]
fn callee_reads_the_caller_position_window_and_answers_in_its_own() {
    let mut vm = Vm::new();
    vm.add_script(
        "shift_east",
        vec![
            op("copy_position", vec![posreg(38), posreg(37)]),
            op("position_move_x", vec![posreg(38), Arg::Int(100)]), // +100 cm = +1 m
        ],
    );
    let ops = vec![
        op("set_fixed_point_multiplier", vec![Arg::Int(1000)]),
        op("init_position", vec![posreg(37)]),
        op("position_set_x", vec![posreg(37), Arg::Int(3000)]),
        op("position_set_y", vec![posreg(37), Arg::Int(4000)]),
        op("call_script", vec![Arg::Name("script_shift_east".into())]),
        op("position_get_x", vec![Arg::Reg(0), posreg(38)]),
        op("position_get_x", vec![Arg::Reg(1), posreg(37)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.regs[0], 4000, "the callee's answer window: 3 m + 1 m");
    assert_eq!(vm.regs[1], 3000, "the caller's input window is unchanged");
}

/// Same no-save/restore semantics as strings: `init_position` on the caller's
/// window inside the callee zeroes it for the caller.
#[test]
fn a_callee_initialising_the_callers_position_window_clears_it() {
    let mut vm = Vm::new();
    vm.add_script("clear_it", vec![op("init_position", vec![posreg(37)])]);
    let ops = vec![
        op("set_fixed_point_multiplier", vec![Arg::Int(1000)]),
        op("init_position", vec![posreg(37)]),
        op("position_set_x", vec![posreg(37), Arg::Int(3000)]),
        op("call_script", vec![Arg::Name("script_clear_it".into())]),
        op("position_get_x", vec![Arg::Reg(0), posreg(37)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.regs[0], 0);
    assert_eq!(vm.positions[37], Pos::default());
}

/// Passing a string register as a `call_script` argument: the register number
/// is the parameter value (`call_script` converts `Name("s37")` to 37, not to a
/// `resolve_name` auto-id), `store_script_param_1` hands that number to a local,
/// and `read_str_reg` accepts a local holding the index — so the callee reads
/// the caller's text through its own parameter. This is a register-number
/// channel into the one shared register file, not a by-value snapshot: a callee
/// that overwrote `s37` before reading `:n` would see its own text instead (the
/// same shared-register contract as the window tests above). The compiler's
/// lowered shape carries text params in a caller window with no engine
/// parameter at all (`uw_core/tests/text_temp.rs`), so this channel is the
/// sim's model for a register named directly in a `call_script` argument list.
#[test]
fn text_passed_as_a_script_parameter_value() {
    let mut vm = Vm::new();
    vm.add_script(
        "echo_param",
        vec![
            op("store_script_param_1", vec![local("n")]),
            op("str_store_string_reg", vec![sreg(38), local("n")]),
        ],
    );
    let ops = vec![
        op("str_store_string", vec![sreg(37), Arg::Text("@Praven".into())]),
        op("call_script", vec![Arg::Name("script_echo_param".into()), sreg(37)]),
        op("display_message", vec![sreg(38)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.messages, vec![("Praven".to_owned(), 0xFFFFFF)]);
}

/// A caller *script* (op list) reading `result_string` back into a string
/// register after the callee returns, via the sim-only `str_store_result_string`
/// op (not a kit operation and never emitted by the compiler — see
/// `supported_ops` in `src/ops.rs`). `set_result_string` alone is write-only;
/// this load is its inverse, so the caller side of a `-> text` hook answer can
/// be modelled in ops instead of only in host/test code reading the field (the
/// tests above).
#[test]
fn caller_reads_result_string_back_into_a_string_register() {
    let mut vm = Vm::new();
    vm.add_script(
        "money_text",
        vec![
            op("str_store_string", vec![sreg(37), Arg::Text("@gold".into())]),
            op("set_result_string", vec![sreg(37)]),
        ],
    );
    let ops = vec![
        op("call_script", vec![Arg::Name("script_money_text".into())]),
        op("str_store_result_string", vec![sreg(40)]),
        op("display_message", vec![sreg(40)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.messages, vec![("gold".to_owned(), 0xFFFFFF)]);
}

/// The register-number channel composes with ordinary numeric parameters: the
/// generic 1-based `store_script_param` reads the string register's number at
/// position 1 while position 2 still carries its plain integer.
#[test]
fn a_string_register_parameter_keeps_its_numeric_neighbours() {
    let mut vm = Vm::new();
    vm.add_script(
        "echo_param_and_num",
        vec![
            op("store_script_param", vec![local("n"), Arg::Int(1)]),
            op("store_script_param", vec![local("m"), Arg::Int(2)]),
            op("str_store_string_reg", vec![sreg(38), local("n")]),
            op("assign", vec![Arg::Reg(0), local("m")]),
        ],
    );
    let ops = vec![
        op("str_store_string", vec![sreg(37), Arg::Text("@Praven".into())]),
        op(
            "call_script",
            vec![Arg::Name("script_echo_param_and_num".into()), sreg(37), Arg::Int(42)],
        ),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.strings[38], "Praven", "parameter 1 arrived as register number 37");
    assert_eq!(vm.regs[0], 42, "parameter 2 is unchanged by the string channel");
}

/// `str_store_result_string` snapshots like `set_result_string` (a clone, not a
/// view), is listed in `supported_ops`, and refuses the same bad shapes as its
/// `str_store_*` siblings instead of passing silently.
#[test]
fn str_store_result_string_snapshots_and_refuses_bad_shapes() {
    assert!(uw_sim::supported_ops().contains(&"str_store_result_string"));
    let mut vm = Vm::new();
    let ops = vec![
        op("str_store_string", vec![sreg(37), Arg::Text("@gold".into())]),
        op("set_result_string", vec![sreg(37)]),
        op("str_store_result_string", vec![sreg(40)]),
        op(
            "str_store_string",
            vec![sreg(37), Arg::Text("@silver".into())],
        ),
        op("set_result_string", vec![sreg(37)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.result_string, "silver");
    assert_eq!(vm.strings[40], "gold", "the loaded copy does not follow later answers");

    assert_eq!(
        vm.run_ops(&[op("str_store_result_string", vec![])]),
        Err(SimError::BadArity { op: "str_store_result_string".into(), expected: "1", got: 0 })
    );
    assert!(matches!(
        vm.run_ops(&[op("str_store_result_string", vec![Arg::Name("s200".into())])]),
        Err(SimError::BadTarget { op, .. }) if op == "str_store_result_string"
    ));
    assert_eq!(vm.strings[40], "gold", "the refused loads changed nothing");
}
