//! End-to-end compiler -> `uw_sim` execution tests (ROADMAP B0.7, Wave 2B).
//!
//! Compiles real `.uw` programs with `uw_core`, loads the lowered operations into `uw_sim::Vm`,
//! executes them offline, and checks the resulting VM state. Every scenario is one construct from the
//! ROADMAP B0.7 list — arithmetic, fixed point, `if`/`else`, `for`, `while … max N`, `break`/
//! `continue`, an early `return`, a tuple, `count`/`sum`, a list, text, a position, a `class`
//! (constructor, method, `free`), `override` with `native()` — and the last two tests fuzz random
//! expressions and loops against a plain Rust reference with a fixed seed.

mod common;

use uw_core::lower::{lower, CoreData};
use uw_atlas::Atlas;

/// The built-in core data and the inline test atlas, built once: a test file that compiles four dozen
/// programs should pay for them once, not per program (the parse is the same `common` helpers use).
fn shared() -> &'static (CoreData, Atlas) {
    static SHARED: std::sync::OnceLock<(CoreData, Atlas)> = std::sync::OnceLock::new();
    SHARED.get_or_init(|| {
        (CoreData::builtin().expect("the committed properties.toml is valid"), common::atlas())
    })
}

/// Compiles one feature the way `common::lower_ok` does, sharing the built-in data.
fn lower_ok_cached(feature: &str, src: &str) -> uw_core::Lowered {
    let (data, atlas) = shared();
    lower(&common::parse_files(&[(feature, src)]), atlas, data)
        .unwrap_or_else(|errors| panic!("lowering failed: {errors:?}"))
}

fn to_sim_arg(arg: &uw_core::Arg) -> uw_sim::Arg {
    match arg {
        uw_core::Arg::Int(n) => uw_sim::Arg::Int(*n),
        uw_core::Arg::Local(s) => uw_sim::Arg::Local(s.clone()),
        uw_core::Arg::Global(s) => uw_sim::Arg::Global(s.clone()),
        uw_core::Arg::Reg(r) => uw_sim::Arg::Reg(*r),
        uw_core::Arg::Name(s) => uw_sim::Arg::Name(s.clone()),
        // A carried script index: the sim resolves names to deterministic ids, so
        // the script name itself is its honest sim form.
        uw_core::Arg::ScriptIndex(s) => uw_sim::Arg::Name(s.clone()),
        uw_core::Arg::Text(s) => uw_sim::Arg::Text(s.clone()),
    }
}

fn to_sim_ops(ops: &[uw_core::Op]) -> Vec<uw_sim::Op> {
    ops.iter()
        .map(|op| uw_sim::Op {
            name: op.name.clone(),
            args: op.args.iter().map(to_sim_arg).collect(),
            neg: op.neg,
            this_or_next: op.this_or_next,
        })
        .collect()
}

/// Loads every script of a lowered build where the engine would keep it: a new script under its bare
/// name, a replaced Native script under its own name, the two halves of a `native()` wrap as
/// `__before_<name>`/`__after_<name>`. `game_start` appends run, as they do at the start of a game.
fn vm_from_lowered(lowered: &uw_core::Lowered) -> uw_sim::Vm {
    let mut vm = uw_sim::Vm::new();
    for (name, ops) in &lowered.scripts {
        vm.add_script(name.clone(), to_sim_ops(ops));
    }
    for (script_name, ops) in &lowered.script_appends {
        if script_name == "game_start" {
            vm.run_ops(&to_sim_ops(ops)).expect("game_start appends should run cleanly");
        }
    }
    for (table, id, body) in &lowered.overrides {
        if table == "scripts" {
            vm.add_script(id.clone(), to_sim_ops(body.as_deref().unwrap_or(&[])));
        }
    }
    for (name, ops) in &lowered.script_prepends {
        vm.add_script(format!("__before_{name}"), to_sim_ops(ops));
    }
    for (name, ops) in &lowered.script_appends {
        if name != "game_start" {
            vm.add_script(format!("__after_{name}"), to_sim_ops(ops));
        }
    }
    vm
}

/// Compiles one feature `a` and runs its `fn run`, giving the VM to check.
fn run_source(src: &str) -> uw_sim::Vm {
    let lowered = lower_ok_cached("a", src);
    let mut vm = vm_from_lowered(&lowered);
    assert!(vm.call("uw_a_run", &[]).unwrap(), "`run` completes");
    vm
}

/// The value of feature `a`'s variable `name`, in thousandths.
fn var(vm: &uw_sim::Vm, name: &str) -> i64 {
    vm.global(&format!("uw_a_{name}"))
}

// ---- 1. arithmetic ------------------------------------------------------------------------------

#[test]
fn scaled_arithmetic_hp_times_half_has_no_precision_loss() {
    let vm = run_source("var hp = 75\nvar out = 0\nfn run() {\n  out = hp * 0.5\n}\n");
    // UW holds numbers at x1000 scale: 75 * 0.5 = 37.5 -> 37_500
    assert_eq!(var(&vm, "out"), 37_500);
}

#[test]
fn arithmetic_mixes_literals_and_variables_at_one_scale() {
    // 7 * 3 + 10 - 7 / 2 = 21 + 10 - 3.5 = 27.5 (a fraction stays exact)
    let vm = run_source("var n = 7\nvar out = 0\nfn run() {\n  out = n * 3 + 10 - n / 2\n}\n");
    assert_eq!(var(&vm, "out"), 27_500);
}

#[test]
fn the_remainder_and_a_unary_minus_keep_the_scale() {
    let vm = run_source(
        "var out = 0\nfn run() {\n  let n = 9\n  let r = n % 4\n  let m = -n\n  out = r + m + n\n}\n",
    );
    // 9 % 4 = 1 (1000), -9 + 9 = 0
    assert_eq!(var(&vm, "out"), 1_000);
}

// ---- 2. fixed point -----------------------------------------------------------------------------

#[test]
fn fixed_point_multiplication_and_division_keep_the_scale() {
    let vm = run_source("var n = 12\nvar m = 5\nvar out = 0\nfn run() {\n  out = n * m\n}\n");
    assert_eq!(var(&vm, "out"), 60_000, "12 x 5");
    let vm = run_source("var n = 8\nvar d = 2\nvar out = 0\nfn run() {\n  out = n / d\n}\n");
    assert_eq!(var(&vm, "out"), 4_000, "8 / 2");
}

#[test]
fn a_kit_fixed_point_multiplier_round_trip_gives_the_whole_number() {
    let vm = run_source("var out = 0\nfn run() {\n  let p = (3, 4, 0)\n  out = p.x\n}\n");
    // A position is written and read through the kit's x1000 multiplier: 3 m comes back as 3000.
    assert_eq!(var(&vm, "out"), 3_000);
    assert_eq!(vm.fixed_point_multiplier, 1000);
}

// ---- 3. if / else -------------------------------------------------------------------------------

#[test]
fn if_and_else_choose_exactly_one_branch() {
    let source = |n: i64| {
        format!(
            "var n = {n}\nvar out = 0\nfn run() {{\n  if n > 3 {{\n    out = 1\n  }} else {{\n    out = 2\n  }}\n}}\n"
        )
    };
    assert_eq!(var(&run_source(&source(5)), "out"), 1_000);
    assert_eq!(var(&run_source(&source(2)), "out"), 2_000);
}

#[test]
fn an_else_if_chain_takes_the_first_holding_branch() {
    let source = |n: i64| {
        format!(
            "var n = {n}\nvar out = 0\nfn run() {{\n  if n == 1 {{\n    out = 10\n  }} else if n == 2 {{\n    out = 20\n  }} else {{\n    out = 30\n  }}\n}}\n"
        )
    };
    assert_eq!(var(&run_source(&source(1)), "out"), 10_000);
    assert_eq!(var(&run_source(&source(2)), "out"), 20_000);
    assert_eq!(var(&run_source(&source(7)), "out"), 30_000);
}

#[test]
fn and_or_and_not_hold_the_value_they_name() {
    let vm = run_source(
        "var out = 0\nfn run() {\n  let a = 2\n  let b = 5\n  let r = 0\n  if a < b {\n    r += 1\n  }\n  if a != b and not a >= b {\n    r += 10\n  }\n  if (a > 1 and b < 9) or a == 99 {\n    r += 100\n  }\n  if a == 99 or b == 99 {\n    r += 1000\n  }\n  out = r\n}\n",
    );
    // 1 (a < b) + 10 (a != b and not a >= b) + 100 (both) + 0 (neither is 99)
    assert_eq!(var(&vm, "out"), 111_000);
}

// ---- 4. for -------------------------------------------------------------------------------------

#[test]
fn a_for_loop_runs_its_range_upper_exclusive() {
    let vm = run_source("var out = 0\nfn run() {\n  let s = 0\n  for i in 1..5 {\n    s += i * 2\n  }\n  out = s\n}\n");
    assert_eq!(var(&vm, "out"), 20_000, "2 + 4 + 6 + 8");
}

#[test]
fn a_nested_for_loop_keeps_both_counters() {
    let vm = run_source(
        "var out = 0\nfn run() {\n  let s = 0\n  for k in 0..3 {\n    for j in 0..3 {\n      s += k * j\n    }\n  }\n  out = s\n}\n",
    );
    assert_eq!(var(&vm, "out"), 9_000, "k=1: 0+1+2; k=2: 0+2+4 -> 3 + 6");
}

// ---- 5. while ... max N -------------------------------------------------------------------------

#[test]
fn a_while_loop_stops_when_its_condition_fails() {
    let vm = run_source(
        "var out = 0\nfn run() {\n  let i = 0\n  let s = 0\n  while i < 5 {\n    s += i\n    i += 1\n  }\n  out = s\n}\n",
    );
    assert_eq!(var(&vm, "out"), 10_000, "0+1+2+3+4");
    // the whole loop is a few dozen operations, not the default cap's ten thousand turns
    assert!(vm.steps < 200, "the loop ends at once ({} steps)", vm.steps);
}

#[test]
fn while_max_caps_a_condition_that_never_fails() {
    let vm = run_source("var out = 0\nfn run() {\n  let n = 0\n  while n < 100 max 3 {\n    n += 1\n  }\n  out = n\n}\n");
    assert_eq!(var(&vm, "out"), 3_000, "three turns, then the cap");
}

#[test]
fn a_while_without_max_stops_at_the_compilers_own_cap() {
    let vm = run_source("var out = 0\nfn run() {\n  let n = 0\n  while true {\n    n += 1\n  }\n  out = n\n}\n");
    // `lower/mod.rs` WHILE_DEFAULT_MAX: a loop whose condition never fails stops after 10 000 turns
    assert_eq!(var(&vm, "out"), 10_000_000, "10 000 turns, then it stops");
}

// ---- 6. break / continue ------------------------------------------------------------------------

#[test]
fn break_leaves_the_loop_before_its_range_ends() {
    let vm = run_source(
        "var out = 0\nfn run() {\n  let s = 0\n  for i in 0..10 {\n    if i == 4 {\n      break\n    }\n    s += i\n  }\n  out = s\n}\n",
    );
    assert_eq!(var(&vm, "out"), 6_000, "0+1+2+3");
    assert!(vm.steps < 200, "no turn runs after the break ({} steps)", vm.steps);
}

#[test]
fn break_leaves_only_the_inner_loop() {
    let vm = run_source(
        "var out = 0\nfn run() {\n  let t = 0\n  for i in 0..3 {\n    for j in 0..10 {\n      if j == 2 {\n        break\n      }\n      t += 1\n    }\n    t += 100\n  }\n  out = t\n}\n",
    );
    assert_eq!(var(&vm, "out"), 306_000, "3 x (2 + 100)");
}

#[test]
fn continue_skips_the_rest_of_the_turn() {
    let vm = run_source(
        "var out = 0\nfn run() {\n  let s = 0\n  for i in 0..6 {\n    if i % 2 == 1 {\n      continue\n    }\n    s += i\n  }\n  out = s\n}\n",
    );
    assert_eq!(var(&vm, "out"), 6_000, "0+2+4");
}

#[test]
fn break_ends_a_while_long_before_its_cap() {
    let vm = run_source(
        "var out = 0\nfn run() {\n  let i = 0\n  while true {\n    if i >= 7 {\n      break\n    }\n    i += 1\n  }\n  out = i\n}\n",
    );
    assert_eq!(var(&vm, "out"), 7_000);
    assert!(vm.steps < 500, "the break ends the loop long before the cap ({} steps)", vm.steps);
}

// ---- 7. early return ----------------------------------------------------------------------------

#[test]
fn an_early_return_leaves_the_function_where_it_stands() {
    let vm = run_source(
        "var out = 0\nfn step(i) {\n  if i > 2 {\n    return 7\n  }\n  return i\n}\nfn run() {\n  out = step(5) + step(1)\n}\n",
    );
    assert_eq!(var(&vm, "out"), 8_000, "7 + 1");
}

#[test]
fn a_return_inside_a_loop_stops_the_whole_function() {
    let vm = run_source(
        "var out = 0\nfn find() {\n  for i in 0..10 {\n    if i == 3 {\n      return i\n    }\n  }\n  return -1\n}\nfn run() {\n  out = find()\n}\n",
    );
    assert_eq!(var(&vm, "out"), 3_000, "the first i that matches");
}

// ---- 8. tuple -----------------------------------------------------------------------------------

#[test]
fn a_tuple_return_is_unpacked_in_order() {
    let vm = run_source(
        "var out = 0\nfn split(n) {\n  return (n / 2, n - 1)\n}\nfn run() {\n  let (a, b) = split(10)\n  out = a + b\n}\n",
    );
    assert_eq!(var(&vm, "out"), 14_000, "5 + 9");
}

#[test]
fn a_tuple_kept_whole_is_read_by_position() {
    let vm = run_source(
        "var out = 0\nfn split(n) {\n  return (n / 2, n - 1)\n}\nfn run() {\n  let t = split(8)\n  out = t.1 + t.0\n}\n",
    );
    assert_eq!(var(&vm, "out"), 11_000, "7 + 4");
}

// ---- 9. count / sum -----------------------------------------------------------------------------

#[test]
fn count_counts_the_turns_its_where_holds() {
    let vm = run_source("var out = 0\nfn run() {\n  out = count i in 0..10 where i > 6\n}\n");
    assert_eq!(var(&vm, "out"), 3_000, "7, 8, 9");
    let vm = run_source("var out = 0\nfn run() {\n  out = count i in 0..4\n}\n");
    assert_eq!(var(&vm, "out"), 4_000, "no `where`: every turn counts");
}

#[test]
fn sum_keeps_the_numbers_scale() {
    let vm = run_source("var out = 0\nfn run() {\n  out = sum i for i in 0..5\n}\n");
    assert_eq!(var(&vm, "out"), 10_000, "0+1+2+3+4");
    let vm = run_source("var out = 0\nfn run() {\n  out = sum i * 0.5 for i in 0..5 where i > 2\n}\n");
    assert_eq!(var(&vm, "out"), 3_500, "(3+4)/2, a fraction stays exact");
}

#[test]
fn max_starts_from_the_first_value_even_when_it_is_negative() {
    let vm = run_source("var out = 0\nfn run() {\n  out = max i - 20 for i in 0..5\n}\n");
    assert_eq!(var(&vm, "out"), -16_000, "all negative: 0 is not the starting best");
    let vm = run_source("var out = 0\nfn run() {\n  out = min 10 - i for i in 0..5\n}\n");
    assert_eq!(var(&vm, "out"), 6_000, "10-4");
}

// ---- 10. list -----------------------------------------------------------------------------------

#[test]
fn a_list_writes_and_reads_every_element() {
    let vm = run_source(
        "var out = 0\nvar xs: list[3]\nfn run() {\n  xs[0] = 5\n  xs[1] = 7\n  out = xs[0] + xs[1] + xs[2]\n}\n",
    );
    assert_eq!(var(&vm, "out"), 12_000, "an element never written stays 0");
}

#[test]
fn a_list_takes_a_runtime_index_inside_its_guarded_span() {
    let vm = run_source(
        "var out = 0\nvar xs: list[4]\nfn run() {\n  for i in 0..4 {\n    xs[i] = i * 10\n  }\n  out = xs[2]\n}\n",
    );
    assert_eq!(var(&vm, "out"), 20_000);
}

// ---- 11. text -----------------------------------------------------------------------------------

#[test]
fn two_texts_do_not_clobber_each_other() {
    let vm = run_source("fn run() {\n  let a = \"Praven\"\n  let b = \"Suno\"\n  display.message(\"{a} -> {b}\")\n}\n");
    assert_eq!(vm.messages.len(), 1);
    assert_eq!(vm.messages[0].0, "Praven -> Suno");
}

#[test]
fn a_text_hole_shows_a_number_in_whole_units() {
    let vm = run_source("fn run() {\n  let n = 7\n  display.message(\"n={n}\")\n}\n");
    assert_eq!(vm.messages, vec![("n=7".to_owned(), 0xFFFFFF)]);
}

#[test]
fn a_text_meant_to_grow_is_appended_to_itself() {
    let vm = run_source("fn run() {\n  let t = \"a\"\n  t += \"b\"\n  t += \"c\"\n  display.message(t)\n}\n");
    assert_eq!(vm.messages[0].0, "abc");
}

// ---- 12. pos ------------------------------------------------------------------------------------

#[test]
fn a_position_literal_builds_and_reads_by_axis() {
    let vm = run_source("var out = 0\nfn run() {\n  let p = (1, 2, 3)\n  out = p.x + p.y + p.z\n}\n");
    assert_eq!(var(&vm, "out"), 6_000);
}

#[test]
fn a_kit_position_move_changes_only_the_axis_it_names() {
    let vm = run_source("var out = 0\nfn run() {\n  let p = (3, 4, 0)\n  pos.move_x(p, 100)\n  out = p.x\n}\n");
    assert_eq!(var(&vm, "out"), 4_000, "3 m + 100 cm");
}

#[test]
fn a_feature_pos_is_four_saved_numbers() {
    let vm = run_source(
        "var home: pos\nvar out = 0\nfn run() {\n  home = (3, 4, 0)\n  out = home.x + home.y\n}\n",
    );
    assert_eq!(var(&vm, "out"), 7_000);
    assert_eq!(vm.global("uw_a_home__x"), 3_000, "x is its own saved number");
    assert_eq!(vm.global("uw_a_home__rot_z"), 0);
}

#[test]
fn a_position_passed_to_a_function_is_moved_as_a_copy() {
    let vm = run_source(
        "var out = 0\nfn east(p: pos) -> number {\n  pos.move_x(p, 100)\n  return p.x\n}\nfn run() {\n  let q = (1, 1, 0)\n  out = east(q) + q.x\n}\n",
    );
    assert_eq!(var(&vm, "out"), 3_000, "inside: 2 m; the caller's copy: still 1 m");
}

// ---- 13. class: constructor, method, free -------------------------------------------------------

const CAMP: &str = "class Camp max 4 {\n  nights = 0\n}\n";

#[test]
fn a_class_constructor_writes_its_fields_into_a_reserved_row() {
    let vm = run_source(&format!("{CAMP}var out = 0\nfn run() {{\n  let k = Camp(nights = 2)\n  out = k.nights\n}}\n"));
    assert_eq!(var(&vm, "out"), 2_000);
}

#[test]
fn a_class_field_takes_a_default_and_a_later_write() {
    let vm = run_source(&format!(
        "{CAMP}var out = 0\nfn run() {{\n  let k = Camp()\n  let a = k.nights\n  k.nights = 5\n  out = a + k.nights\n}}\n"
    ));
    assert_eq!(var(&vm, "out"), 5_000, "0 default, then 5");
}

#[test]
fn a_class_method_reads_and_writes_through_its_self() {
    let vm = run_source(
        "class Camp max 4 {\n  nights = 0\n  fn rest(self, by: number = 1) {\n    self.nights += by\n  }\n}\nvar out = 0\nfn run() {\n  let k = Camp(nights = 2)\n  k.rest(by = 3)\n  k.rest()\n  out = k.nights\n}\n",
    );
    assert_eq!(var(&vm, "out"), 6_000, "2 + 3 + 1");
}

#[test]
fn free_gives_the_row_back_and_a_live_row_counts() {
    let vm = run_source(&format!(
        "{CAMP}var out = 0\nvar before = 0\nfn run() {{\n  let k = Camp(nights = 2)\n  before = count c in Camp\n  k.free()\n  out = count c in Camp\n}}\n"
    ));
    assert_eq!(var(&vm, "before"), 1_000, "the live row is counted");
    assert_eq!(var(&vm, "out"), 0, "a freed row is not");
}

#[test]
fn a_for_over_the_live_rows_honours_its_where() {
    let vm = run_source(&format!(
        "{CAMP}var out = 0\nfn run() {{\n  let a = Camp(nights = 1)\n  let b = Camp(nights = 5)\n  let s = 0\n  for k in Camp where k.nights > 3 {{\n    s += k.nights\n  }}\n  out = s\n}}\n"
    ));
    assert_eq!(var(&vm, "out"), 5_000, "only the second row passes");
}

#[test]
fn two_instances_of_one_class_keep_their_own_fields() {
    let vm = run_source(&format!(
        "{CAMP}var out = 0\nfn run() {{\n  let a = Camp(nights = 1)\n  let b = Camp(nights = 9)\n  a.nights += 1\n  out = a.nights + b.nights\n}}\n"
    ));
    assert_eq!(var(&vm, "out"), 11_000, "2 + 9");
}

// ---- 14. override / native() --------------------------------------------------------------------

#[test]
fn an_override_body_replaces_the_native_script_and_reads_its_parameters() {
    // `center` and `lord` come in as whole numbers and are scaled to UW numbers once.
    let lowered = lower_ok_cached(
        "a",
        "var out = 0\noverride script.give_center_to_lord(center, lord) {\n  out = lord * 2\n}\n",
    );
    let mut vm = vm_from_lowered(&lowered);
    assert!(vm.call("give_center_to_lord", &[3, 7]).unwrap());
    assert_eq!(var(&vm, "out"), 14_000, "7 x 2");
}

#[test]
fn a_native_wrap_runs_its_before_part_then_the_after_part() {
    let lowered = lower_ok_cached(
        "a",
        "var calls = 0\nvar out = 0\noverride script.give_center_to_lord(center) {\n  calls += 1\n  native()\n  out = calls * 10\n}\n",
    );
    let mut vm = vm_from_lowered(&lowered);
    // the engine runs the prepended block, Native's body, then the appended one
    assert!(vm.call("__before_give_center_to_lord", &[9]).unwrap());
    assert!(vm.call("__after_give_center_to_lord", &[9]).unwrap());
    assert_eq!(var(&vm, "calls"), 1_000);
    assert_eq!(var(&vm, "out"), 10_000);
}

#[test]
fn a_hook_answer_sets_the_trigger_result_and_reg0() {
    let source = |troop: i64| {
        let lowered = lower_ok_cached(
            "a",
            "override script.game_get_troop_wage(troop, party) -> number {\n  if troop == 0 {\n    return 5\n  }\n  return 10\n}\n",
        );
        let mut vm = vm_from_lowered(&lowered);
        assert!(vm.call("game_get_troop_wage", &[troop, 1]).unwrap());
        vm
    };
    let vm = source(0);
    assert_eq!(vm.trigger_result, 5, "the hook's answer, in whole units");
    assert_eq!(vm.regs[0], 5, "Native's caller reads reg0");
    assert_eq!(source(4).trigger_result, 10);
}

#[test]
fn a_text_hook_answer_leaves_its_text_in_the_result_string() {
    let lowered = lower_ok_cached(
        "a",
        "override script.game_get_money_text(amount) -> text {\n  return \"gold\"\n}\n",
    );
    let mut vm = vm_from_lowered(&lowered);
    assert!(vm.call("game_get_money_text", &[7]).unwrap());
    // the hook's answer function writes its string register, and `set_result_string` copies it out
    assert_eq!(vm.result_string, "gold");
}

// ---- 15. globals, free functions and slots ------------------------------------------------------

#[test]
fn functions_loops_conditions_and_lists_execute_correctly() {
    let vm = run_source(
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
    );
    // i=0 -> 0, i=1 -> 1, i=2 -> 20, i=3 -> 3, i=4 -> 40 => sum = 64 => 64_000 at x1000 scale
    assert_eq!(var(&vm, "total"), 64_000);
    assert_eq!(var(&vm, "flag"), 1_000);
}

#[test]
fn a_global_accumulates_across_calls_while_a_local_starts_afresh() {
    let vm = run_source(
        "var acc = 0\nvar last = 0\nfn add(n) {\n  let mine = acc\n  acc = mine + n\n  last = mine\n}\nfn run() {\n  add(3)\n  add(4)\n}\n",
    );
    assert_eq!(var(&vm, "acc"), 7_000);
    assert_eq!(var(&vm, "last"), 3_000, "the second call saw the first call's 3");
}

#[test]
fn a_var_on_a_troop_is_a_slot_round_trip() {
    let vm = run_source(
        "var troop.ready\nvar out = 0\nfn run() {\n  troop.player.ready = 1\n  let r = 0\n  if troop.player.ready {\n    r += 1\n  }\n  out = r\n}\n",
    );
    assert_eq!(var(&vm, "out"), 1_000, "the field reads back what was written");
    assert_eq!(vm.slots.len(), 1, "one hidden field, one slot: {:#?}", vm.slots);
    let ((space, entity, slot_no), _) = vm.slots.iter().next().expect("one slot");
    assert_eq!(space, uw_sim::SlotSpace::Troop);
    assert_eq!(entity, 0, "written on trp_player");
    assert_eq!(vm.slot(space, entity, slot_no), 1_000);
}

// ---- fuzz: random expressions and loops against a Rust reference --------------------------------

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
    match rng.range(0, 3) {
        0 => (format!("({ls} + {rs})"), lv + rv),
        1 => (format!("({ls} - {rs})"), lv - rv),
        2 => {
            // A multiply keeps magnitudes inside i64: (a * b) / 1000, the scale of `store_mul`
            let rhs_small = rng.range(1, 9);
            let expected = (lv * (rhs_small * 1000)) / 1000;
            (format!("({ls} * {rhs_small})"), expected)
        }
        _ => {
            // A divide by a small non-zero integer: (a * 1000) / (d * 1000)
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
    const CASES: usize = 200;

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

    let lowered = lower_ok_cached("fuzz", &src);
    let mut vm = vm_from_lowered(&lowered);
    assert!(vm.call("uw_fuzz_run", &[]).unwrap());

    for (i, expr, want) in expected {
        let got = vm.global(&format!("uw_fuzz_out_{i}"));
        assert_eq!(got, want, "mismatch on case {i}: expr `{expr}` (got {got}, want {want})");
    }
}

/// One loop body the fuzz may generate. Every value stays exact (only `+`, `-` and `*`) so the Rust
/// reference and the VM never disagree on a rounding rule.
#[derive(Clone, Copy)]
enum Body {
    /// `acc += k * c`
    AddK(i64),
    /// `acc -= k * c`
    SubK(i64),
    /// `acc += c`
    AddC(i64),
}

impl Body {
    fn apply(&self, acc: i64, k: i64) -> i64 {
        match *self {
            Body::AddK(c) => acc + k * c * 1000,
            Body::SubK(c) => acc - k * c * 1000,
            Body::AddC(c) => acc + c * 1000,
        }
    }
    fn source(&self) -> String {
        match *self {
            Body::AddK(c) => format!("    acc += k * {c}\n"),
            Body::SubK(c) => format!("    acc -= k * {c}\n"),
            Body::AddC(c) => format!("    acc += {c}\n"),
        }
    }
}

/// A `where`/`if` test on the counter: the source text and the Rust predicate. The counter is never
/// negative here, so `%` reads the same on both sides.
#[derive(Clone, Copy)]
enum Test {
    Even(i64),
    Odd(i64),
    Gt(i64),
    Lt(i64),
    Ne(i64),
    Ge(i64),
}

impl Test {
    fn holds(&self, k: i64) -> bool {
        match *self {
            Test::Even(m) => k % m == 0,
            Test::Odd(m) => k % m != 0,
            Test::Gt(t) => k > t,
            Test::Lt(t) => k < t,
            Test::Ne(t) => k != t,
            Test::Ge(t) => k >= t,
        }
    }
    fn source(&self) -> String {
        match *self {
            Test::Even(m) => format!("k % {m} == 0"),
            Test::Odd(m) => format!("k % {m} != 0"),
            Test::Gt(t) => format!("k > {t}"),
            Test::Lt(t) => format!("k < {t}"),
            Test::Ne(t) => format!("k != {t}"),
            Test::Ge(t) => format!("k >= {t}"),
        }
    }
    /// One of the six, over a small range so every branch is reachable inside a short loop.
    fn random(rng: &mut Lcg) -> Test {
        match rng.range(0, 5) {
            0 => Test::Even(rng.range(2, 3)),
            1 => Test::Odd(rng.range(2, 3)),
            2 => Test::Gt(rng.range(1, 6)),
            3 => Test::Lt(rng.range(2, 7)),
            4 => Test::Ne(rng.range(0, 5)),
            _ => Test::Ge(rng.range(1, 6)),
        }
    }
}

/// The four loop shapes the fuzz mixes, and the Rust reference for each.
enum Loop {
    /// `for k in lo..hi` with an optional `where`.
    For { lo: i64, hi: i64, filter: Option<Test>, body: Body },
    /// `for k in 0..hi`, leaving it once `k` reaches `stop_at`.
    Break { hi: i64, stop_at: i64, body: Body },
    /// `while k < hi` with an optional `max`.
    While { hi: i64, max: Option<i64>, body: Body },
    /// `for k in 0..hi` with a `continue` on every `every`-th turn.
    Continue { hi: i64, every: i64, body: Body },
}

impl Loop {
    /// What `acc` holds after the loop, starting from `seed` (all in thousandths).
    fn reference(&self, seed: i64) -> i64 {
        let mut acc = seed;
        match *self {
            Loop::For { lo, hi, ref filter, body } => {
                for k in lo..hi {
                    if filter.as_ref().map_or(true, |t| t.holds(k)) {
                        acc = body.apply(acc, k);
                    }
                }
            }
            Loop::Break { hi, stop_at, body } => {
                for k in 0..hi {
                    if k >= stop_at {
                        break;
                    }
                    acc = body.apply(acc, k);
                }
            }
            Loop::While { hi, max, body } => {
                let turns = max.map_or(hi, |cap| hi.min(cap));
                for k in 0..turns {
                    acc = body.apply(acc, k);
                }
            }
            Loop::Continue { hi, every, body } => {
                for k in 0..hi {
                    if k % every == 0 {
                        continue;
                    }
                    acc = body.apply(acc, k);
                }
            }
        }
        acc
    }

    fn source(&self) -> String {
        match *self {
            Loop::For { lo, hi, ref filter, body } => {
                let where_ = filter.as_ref().map(|t| format!(" where {}", t.source())).unwrap_or_default();
                format!("  for k in {lo}..{hi}{where_} {{\n{}  }}\n", body.source())
            }
            Loop::Break { hi, stop_at, body } => format!(
                "  for k in 0..{hi} {{\n    if k >= {stop_at} {{\n      break\n    }}\n{}  }}\n",
                body.source()
            ),
            Loop::While { hi, max, body } => {
                let max_ = max.map(|cap| format!(" max {cap}")).unwrap_or_default();
                format!("  let k = 0\n  while k < {hi}{max_} {{\n{}    k += 1\n  }}\n", body.source())
            }
            Loop::Continue { hi, every, body } => format!(
                "  for k in 0..{hi} {{\n    if k % {every} == 0 {{\n      continue\n    }}\n{}  }}\n",
                body.source()
            ),
        }
    }
}

/// 200+ deterministic cases: a random start value and loop shape per case, each compiled into its own
/// `fn run_<i>` in one feature, then run in `uw_sim` and compared with [`Loop::reference`].
#[test]
fn lcg_random_loops_and_conditions_match_rust_reference() {
    let mut rng = Lcg(0xF00D_BEEF_2026_1208);
    const CASES: usize = 224;
    let mut src = String::new();
    let mut expected = Vec::with_capacity(CASES);

    for i in 0..CASES {
        // A whole-unit literal: `let acc = 3` is 3000 in the VM, so the reference starts at `units * 1000`.
        let seed_units = rng.range(-20, 20);
        let body = match rng.range(0, 2) {
            0 => Body::AddK(rng.range(-3, 3)),
            1 => Body::SubK(rng.range(1, 4)),
            _ => Body::AddC(rng.range(-5, 5)),
        };
        let shape = match rng.range(0, 3) {
            0 => Loop::For {
                lo: rng.range(0, 2),
                hi: rng.range(3, 9),
                filter: match rng.range(0, 3) {
                    0 => None,
                    _ => Some(Test::random(&mut rng)),
                },
                body,
            },
            1 => Loop::Break { hi: rng.range(4, 12), stop_at: rng.range(1, 5), body },
            2 => Loop::While {
                hi: rng.range(2, 8),
                max: (rng.range(0, 1) == 1).then(|| rng.range(1, 6)),
                body,
            },
            _ => Loop::Continue { hi: rng.range(3, 10), every: rng.range(2, 3), body },
        };
        src.push_str(&format!(
            "var out_{i} = 0\nfn run_{i}() {{\n  let acc = {seed_units}\n{}  out_{i} = acc\n}}\n",
            shape.source()
        ));
        expected.push((i, shape.reference(seed_units * 1000), shape.source()));
    }

    let lowered = lower_ok_cached("fuzz", &src);
    let mut vm = vm_from_lowered(&lowered);
    for (i, want, body) in expected {
        assert!(vm.call(&format!("uw_fuzz_run_{i}"), &[]).unwrap(), "case {i} completes");
        let got = vm.global(&format!("uw_fuzz_out_{i}"));
        assert_eq!(got, want, "case {i} (got {got}, want {want}) from:\n{body}");
    }
}

/// Slice 1 (B3.6): a function value passed into another function is called
/// through the local that carries it — in the sim the carried script name
/// travels as its resolved id, and the indirect `call_script` must dispatch
/// back to that script (not reject the local operand).
#[test]
fn function_value_indirect_call_executes_in_the_sim() {
    let src = concat!(
        "var seen = 0\n",
        "fn double(x: number) -> number {\n  return x * 2\n}\n",
        "fn apply(f: fn(number) -> number, v: number) -> number {\n  return f(v)\n}\n",
        "fn run() {\n  seen = apply(double, 21)\n}\n",
    );
    let vm = run_source(src);
    assert_eq!(var(&vm, "seen"), 42_000, "apply(double, 21) ran double through the fn value");
}
