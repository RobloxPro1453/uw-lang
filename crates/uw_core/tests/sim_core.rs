//! End-to-end compiler -> `uw_sim` execution tests (ROADMAP B0.7).
//!
//! Compiles real `.uw` programs with `uw_core`, loads the lowered operations into
//! `uw_sim::Vm`, executes them offline, and checks the resulting VM state.

mod common;
use common::lower_ok;

fn to_sim_arg(arg: &uw_core::Arg) -> uw_sim::Arg {
    match arg {
        uw_core::Arg::Int(n) => uw_sim::Arg::Int(*n),
        uw_core::Arg::Local(s) => uw_sim::Arg::Local(s.clone()),
        uw_core::Arg::Global(s) => uw_sim::Arg::Global(s.clone()),
        uw_core::Arg::Reg(r) => uw_sim::Arg::Reg(*r),
        uw_core::Arg::Name(s) => uw_sim::Arg::Name(s.clone()),
        uw_core::Arg::Text(s) => uw_sim::Arg::Text(s.clone()),
    }
}

fn to_sim_op(op: &uw_core::Op) -> uw_sim::Op {
    uw_sim::Op {
        name: op.name.clone(),
        args: op.args.iter().map(to_sim_arg).collect(),
        neg: op.neg,
        this_or_next: op.this_or_next,
    }
}

fn vm_from_lowered(lowered: &uw_core::Lowered) -> uw_sim::Vm {
    let mut vm = uw_sim::Vm::new();
    for (name, ops) in &lowered.scripts {
        let sim_ops: Vec<uw_sim::Op> = ops.iter().map(to_sim_op).collect();
        vm.add_script(name.clone(), sim_ops);
    }
    for (script_name, ops) in &lowered.script_appends {
        if script_name == "game_start" {
            let start_ops: Vec<uw_sim::Op> = ops.iter().map(to_sim_op).collect();
            vm.run_ops(&start_ops).expect("game_start appends should run cleanly");
        }
    }
    vm
}

#[test]
fn scaled_arithmetic_hp_times_half_has_no_precision_loss() {
    let lowered = lower_ok(&[(
        "a",
        "var hp = 75\nvar out = 0\nfn run() {\n  out = hp * 0.5\n}\n",
    )]);
    let mut vm = vm_from_lowered(&lowered);
    assert!(vm.call("uw_a_run", &[]).unwrap());
    // UW holds numbers at x1000 scale: 75 * 0.5 = 37.5 -> 37_500
    assert_eq!(vm.global("uw_a_out"), 37_500);
}

#[test]
fn two_texts_do_not_clobber_each_other() {
    let lowered = lower_ok(&[(
        "a",
        "fn run() {\n  let a = \"Praven\"\n  let b = \"Suno\"\n  display.message(\"{a} -> {b}\")\n}\n",
    )]);
    let mut vm = vm_from_lowered(&lowered);
    assert!(vm.call("uw_a_run", &[]).unwrap());
    assert_eq!(vm.messages.len(), 1);
    assert_eq!(vm.messages[0].0, "Praven -> Suno");
}

#[test]
fn functions_loops_conditions_and_lists_execute_correctly() {
    let lowered = lower_ok(&[(
        "a",
        "var total = 0\n\
         var flag = 0\n\
         fn is_even(n: number) -> bool {\n\
           return (n % 2) == 0\n\
         }\n\
         fn step_score(i: number) -> number {\n\
           if is_even(i) {\n\
             return i * 10\n\
           } else {\n\
             return i\n\
           }\n\
         }\n\
         fn run() {\n\
           let acc = 0\n\
           for i in 0..5 {\n\
             acc = acc + step_score(i)\n\
           }\n\
           total = acc\n\
           if is_even(4) {\n\
             flag = 1\n\
           }\n\
         }\n",
    )]);
    let mut vm = vm_from_lowered(&lowered);
    assert!(vm.call("uw_a_run", &[]).unwrap());
    // i=0 -> 0, i=1 -> 1, i=2 -> 20, i=3 -> 3, i=4 -> 40 => sum = 64 => 64_000 at x1000 scale
    assert_eq!(vm.global("uw_a_total"), 64_000);
    assert_eq!(vm.global("uw_a_flag"), 1_000);
}

/// Deterministic LCG (no external `proptest` crate, per ROADMAP B0.7).
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        self.0
    }
    fn range(&mut self, lo: i64, hi_incl: i64) -> i64 {
        let span = (hi_incl - lo + 1) as u64;
        lo + ((self.next() >> 16) % span) as i64
    }
}

/// Generates a random arithmetic expression over UW x1000 scaled numbers and returns
/// `(uw_source_expr, expected_x1000_i64)`.
fn gen_expr(rng: &mut Lcg, depth: usize) -> (String, i64) {
    if depth == 0 {
        let n = rng.range(1, 25);
        return (n.to_string(), n * 1000);
    }
    let (ls, lv) = gen_expr(rng, depth - 1);
    let (rs, rv) = gen_expr(rng, depth - 1);
    let op = rng.range(0, 3);
    match op {
        0 => (format!("({ls} + {rs})"), lv + rv),
        1 => (format!("({ls} - {rs})"), lv - rv),
        2 => {
            // Keep magnitudes safely inside i64 when multiplying x1000 values: (a * b) / 1000
            let rhs_small = rng.range(1, 9);
            let expected = (lv * (rhs_small * 1000)) / 1000;
            (format!("({ls} * {rhs_small})"), expected)
        }
        _ => {
            // Divide by a small non-zero integer: (a * 1000) / (d * 1000)
            let d = rng.range(1, 7);
            let expected = (lv * 1000) / (d * 1000);
            (format!("({ls} / {d})"), expected)
        }
    }
}

#[test]
fn lcg_random_arithmetic_matches_rust_reference() {
    let mut rng = Lcg(0x5EED_CAFE_1234_5678);
    let mut src = String::new();
    let mut expected = Vec::new();
    const CASES: usize = 60;

    for i in 0..CASES {
        let depth = if i % 3 == 0 { 2 } else { 1 };
        let (expr, val) = gen_expr(&mut rng, depth);
        src.push_str(&format!("var out_{i} = 0\n"));
        expected.push((i, expr, val));
    }
    src.push_str("fn run() {\n");
    for (i, expr, _) in &expected {
        src.push_str(&format!("  out_{i} = {expr}\n"));
    }
    src.push_str("}\n");

    let lowered = lower_ok(&[("fuzz", &src)]);
    let mut vm = vm_from_lowered(&lowered);
    assert!(vm.call("uw_fuzz_run", &[]).unwrap());

    for (i, expr, want) in expected {
        let got = vm.global(&format!("uw_fuzz_out_{i}"));
        assert_eq!(got, want, "mismatch on case {i}: expr `{expr}` (got {got}, want {want})");
    }
}
