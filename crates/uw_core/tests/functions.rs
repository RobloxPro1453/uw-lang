//! B3.3 / B3.4 / B1.3 (DIL_V1 §4.6): typed parameters (`n: number`, `ok: bool`), defaults (`mult: number = 1`), named
//! arguments (`damage(a, mult = 2)`), `-> number` / `-> bool` returns, and `true` as the number 1 (held as 1000).

use uw_core::{Arg, Op};

mod common;
use common::{lower_err, lower_ok, parse_err};

fn script<'a>(lowered: &'a uw_core::Lowered, suffix: &str) -> &'a [Op] {
    &lowered.scripts.iter().find(|(name, _)| name.ends_with(suffix)).expect("script").1
}

fn call_args(ops: &[Op], script: &str) -> Vec<Arg> {
    ops.iter()
        .find(|op| op.name == "call_script" && op.args.first() == Some(&Arg::Name(script.into())))
        .unwrap_or_else(|| panic!("no call of {script}: {ops:?}"))
        .args[1..]
        .to_vec()
}

const DAMAGE: &str = "fn damage(hp: number, mult: number = 1, bonus: number = 0) -> number {\n  return hp * mult + bonus\n}\n";

#[test]
fn a_left_out_parameter_takes_its_default() {
    let lowered = lower_ok(&[("a", &format!("{DAMAGE}var v = 0\nfn f() {{\n  v = damage(10)\n}}\n"))]);
    let args = call_args(script(&lowered, "_f"), "script_uw_a_damage");
    assert_eq!(args, vec![Arg::Int(10_000), Arg::Int(1_000), Arg::Int(0)]);
}

#[test]
fn a_named_argument_goes_to_its_parameter_in_any_order() {
    let lowered = lower_ok(&[("a", &format!("{DAMAGE}var v = 0\nfn f() {{\n  v = damage(10, bonus = 5)\n  v = damage(bonus = 2, hp = 3, mult = 4)\n}}\n"))]);
    let ops = script(&lowered, "_f");
    let calls: Vec<Vec<Arg>> = ops
        .iter()
        .filter(|op| op.name == "call_script")
        .map(|op| op.args[1..].to_vec())
        .collect();
    assert_eq!(calls[0], vec![Arg::Int(10_000), Arg::Int(1_000), Arg::Int(5_000)]);
    assert_eq!(calls[1], vec![Arg::Int(3_000), Arg::Int(4_000), Arg::Int(2_000)]);
}

#[test]
fn wrong_named_arguments_are_explained() {
    let src = |call: &str| format!("{DAMAGE}var v = 0\nfn f() {{\n  v = {call}\n}}\n");
    let err = lower_err(&[("a", &src("damage(10, power = 2)"))]);
    assert!(err.contains("has no parameter 'power'") && err.contains("hp, mult, bonus"), "{err}");
    let err = lower_err(&[("a", &src("damage(10, hp = 2)"))]);
    assert!(err.contains("'hp' is given twice"), "{err}");
    let err = lower_err(&[("a", &src("damage(mult = 2, 10)"))]);
    assert!(err.contains("cannot follow a named one"), "{err}");
    let err = lower_err(&[("a", &src("damage(mult = 2)"))]);
    assert!(err.contains("'hp' has no value"), "{err}");
    let err = lower_err(&[("a", &src("damage(1, 2, 3, 4)"))]);
    assert!(err.contains("takes 3 argument(s)"), "{err}");
}

#[test]
fn a_default_must_be_a_plain_value() {
    let err = lower_err(&[("a", "var g = 1\nfn f(x: number = g) {\n  let y = x\n}\n")]);
    assert!(err.contains("default must be a plain value"), "{err}");
    // negative numbers, bools and percents are plain
    lower_ok(&[("a", "fn f(x: number = -2, y: bool = true, z: number = 50%) {\n  let w = x\n}\n")]);
}

#[test]
fn named_arguments_are_only_for_uw_functions() {
    let err = lower_err(&[("a", "fn f() {\n  player.agent.set_hit_points(value = 50)\n}\n")]);
    assert!(err.contains("not a UW function"), "{err}");
}

#[test]
fn typed_parameters_number_and_bool_are_values_not_objects() {
    let lowered = lower_ok(&[("a", "var v = 0\nfn g(n: number, ok: bool) {\n  if ok {\n    v = n\n  }\n}\nfn f() {\n  g(2, true)\n}\n")]);
    let args = call_args(script(&lowered, "_f"), "script_uw_a_g");
    assert_eq!(args, vec![Arg::Int(2_000), Arg::Int(1_000)]);
    lower_ok(&[("a", "fn g(s: text) {\n  let x = 1\n}\n")]);
    // a text parameter travels in a string register (DIL_V1 B2.1, tests/text_temp.rs)
}

#[test]
fn arrow_return_types_number_and_object() {
    lower_ok(&[("a", "fn twice(n: number) -> number {\n  return n * 2\n}\nvar v = 0\nfn f() {\n  v = twice(3)\n}\n")]);
    let err = lower_err(&[("a", "fn t() -> text {\n  return 1\n}\n")]);
    assert!(err.contains("write it inside one"), "{err}");
}

#[test]
fn a_bool_function_returns_a_condition_as_one_or_zero() {
    // `return n > 10` and `return true` both give 1 (1000) when they hold
    let lowered = lower_ok(&[(
        "a",
        "fn big(n: number) -> bool {\n  return n > 10\n}\nfn yes() -> bool {\n  return true\n}\nvar v = 0\nfn f() {\n  if big(v) and yes() {\n    v = 1\n  }\n}\n",
    )]);
    let big = script(&lowered, "_big");
    let names: Vec<&str> = big.iter().map(|op| op.name.as_str()).collect();
    assert!(names.contains(&"gt") && names.contains(&"try_begin"), "the comparison becomes 1/0: {names:?}");
    assert!(big.iter().any(|op| op.name == "assign" && op.args.get(1) == Some(&Arg::Int(1000))), "{big:?}");
    let yes = script(&lowered, "_yes");
    assert!(yes.iter().any(|op| op.name == "assign" && op.args == vec![Arg::Local(":_uw_bool_ret".into()), Arg::Int(1000)]), "{yes:?}");
    assert_eq!(yes.last().map(|op| op.args.clone()), Some(vec![Arg::Reg(0), Arg::Local(":_uw_bool_ret".into())]), "{yes:?}");
}

#[test]
fn true_equals_a_holding_condition() {
    // B1.3: `x = a > 1` stores 1000; `x == true` must hold, so `true` is 1000 too
    let lowered = lower_ok(&[("a", "var a = 2\nvar x = 0\nvar y = 0\nfn f() {\n  x = a > 1\n  if x == true {\n    y = 1\n  }\n}\n")]);
    let ops = script(&lowered, "_f");
    assert!(
        ops.iter().any(|op| op.name == "eq" && op.args.contains(&Arg::Int(1000))),
        "`true` compares as 1000: {ops:?}"
    );
}

// ---- B3.5 `inline fn` -------------------------------------------------------------------------------------

#[test]
fn an_inline_fn_has_no_script_and_is_written_into_the_call() {
    let lowered = lower_ok(&[(
        "a",
        "inline fn twice(n: number) -> number {\n  let d = n * 2\n  return d\n}\nvar v = 0\nvar d = 5\nfn f() {\n  v = twice(3) + d\n}\n",
    )]);
    assert!(!lowered.scripts.iter().any(|(name, _)| name.ends_with("_twice")), "no script for an inline fn");
    let ops = script(&lowered, "_f");
    assert!(!ops.iter().any(|op| op.name == "call_script"), "{ops:?}");
    // the body's `let d` never touches the caller's `d` (a feature variable here) or a caller local `:d`
    assert!(
        ops.iter().any(|op| op.args.iter().any(|a| matches!(a, Arg::Local(l) if l.starts_with(":_uw_inl") && l.ends_with("_d")))),
        "{ops:?}"
    );
    assert!(!ops.iter().any(|op| op.args.contains(&Arg::Local(":d".into()))), "{ops:?}");
}

#[test]
fn an_inline_bool_fn_joins_the_condition() {
    let lowered = lower_ok(&[(
        "a",
        "inline fn big(n: number) -> bool {\n  return n > 10\n}\nvar v = 0\nfn f() {\n  if big(v) {\n    v = 1\n  }\n}\n",
    )]);
    let ops = script(&lowered, "_f");
    let names: Vec<&str> = ops.iter().map(|op| op.name.as_str()).collect();
    // no 1/0 flag: the `gt` itself is the `if`'s condition
    let gt = names.iter().position(|n| *n == "gt").expect("gt");
    assert_eq!(names[gt - 1], "assign", "the argument goes into the parameter's local first: {names:?}");
    // a plain `fn` would set a 1/0 flag (`assign … 1000`) and test it; the inline one sets none
    let is_flag = |op: &Op| {
        op.name == "assign"
            && op.args.get(1) == Some(&Arg::Int(1000))
            && matches!(op.args.first(), Some(Arg::Local(l)) if l.starts_with(":_uw") && !l.starts_with(":_uw_inl"))
    };
    assert!(!ops.iter().any(is_flag), "{ops:?}");
    assert!(!names.contains(&"call_script"), "{names:?}");
}

#[test]
fn an_inline_fn_may_take_more_than_15_arguments_and_defaults() {
    let params: Vec<String> = (0..17).map(|i| format!("p{i}: number")).collect();
    let args: Vec<String> = (0..16).map(|i| i.to_string()).collect();
    let src = format!(
        "inline fn many({}, last: number = 7) -> number {{\n  return p0 + last\n}}\nvar v = 0\nfn f() {{\n  v = many({})\n}}\n",
        params.join(", "),
        args.join(", ")
    );
    let src = src.replace("p16: number, ", "");
    lower_ok(&[("a", &src)]);
}

#[test]
fn an_inline_procedure_runs_its_statements_in_place() {
    let lowered = lower_ok(&[("a", "var hits = 0\ninline fn bump(by: number = 1) {\n  hits += by\n}\nfn f() {\n  bump()\n  bump(by = 3)\n}\n")]);
    let ops = script(&lowered, "_f");
    assert_eq!(ops.iter().filter(|op| op.name == "val_add").count(), 2, "{ops:?}");
}

#[test]
fn inline_fn_limits_are_explained() {
    let err = lower_err(&[("a", "inline fn loop1(n: number) -> number {\n  return loop1(n)\n}\nvar v = 0\nfn f() {\n  v = loop1(1)\n}\n")]);
    assert!(err.contains("calls itself"), "{err}");
    let err = lower_err(&[("a", "inline fn g(n: number) -> number {\n  if n > 1 {\n    return 1\n  }\n  return 0\n}\n")]);
    assert!(err.contains("`let` lines and one `return`"), "{err}");
    let err = lower_err(&[("a", "inline fn g(n: number) {\n  if n > 1 {\n    return\n  }\n}\n")]);
    assert!(err.contains("cannot `return`"), "{err}");
}

#[test]
fn an_inline_fn_of_another_file_reads_its_own_names() {
    let lowered = lower_ok(&[
        ("lib", "const BONUS = 4\ninline fn plus(n: number) -> number {\n  return n + BONUS\n}\n"),
        ("main", "var v = 0\nfn f() {\n  v = lib.plus(1)\n}\n"),
    ]);
    let ops = script(&lowered, "main_f");
    assert!(ops.iter().any(|op| op.args.contains(&Arg::Int(4000))), "BONUS comes from lib: {ops:?}");
}

#[test]
fn a_script_number_goes_through_a_local_so_the_kit_can_read_it() {
    // the kit's `call_script` check calls `.startswith` on the script: a bare 99999 stopped the build
    let lowered = lower_ok(&[("a", "fn f() {\n  call.script(99999)\n}\n")]);
    let ops = script(&lowered, "_f");
    let call = ops.iter().find(|op| op.name == "call_script").expect("call_script");
    assert!(matches!(call.args.first(), Some(Arg::Local(_))), "{ops:?}");
    assert!(ops.iter().any(|op| op.name == "assign" && op.args.get(1) == Some(&Arg::Int(99999))), "{ops:?}");
}

// ---- B2.4 list parameters (DIL_V1 K14: a list is passed, not copied) ----------------------------------------

const TOP: &str = "fn top(l: list) -> number {\n  let best = 0\n  for x in l {\n    if x > best {\n      best = x\n    }\n  }\n  return best\n}\n";

#[test]
fn a_list_parameter_takes_holder_first_slot_and_size() {
    let lowered = lower_ok(&[("a", &format!("{TOP}var scores: list[10]\nvar v = 0\nfn f() {{\n  v = top(scores)\n}}\n"))]);
    let args = call_args(script(&lowered, "_f"), "script_uw_a_top");
    assert_eq!(args.len(), 3, "{args:?}");
    // the holder (the hidden troop) is copied into a local just before the call
    let ops = script(&lowered, "_f");
    assert!(
        ops.iter().any(|op| op.name == "assign" && op.args.first() == Some(&args[0]) && matches!(op.args.get(1), Some(Arg::Name(n)) if n.starts_with("trp_"))),
        "{ops:?}"
    );
    assert_eq!(args[2], Arg::Int(10), "{args:?}");
    let top = script(&lowered, "_top");
    let params: Vec<&Op> = top.iter().filter(|op| op.name == "store_script_param").collect();
    assert_eq!(params.len(), 3, "{top:?}");
    // the loop runs to the size that arrived, not a fixed number
    let range = top.iter().find(|op| op.name == "try_for_range").expect("loop");
    assert!(matches!(range.args.get(2), Some(Arg::Local(l)) if l.ends_with("_len")), "{range:?}");
}

#[test]
fn a_list_parameter_is_read_and_written_by_index_with_a_guard() {
    let lowered = lower_ok(&[(
        "a",
        "fn bump(l: list, i: number) {\n  l[i] += 1\n  l[0] = l.length\n}\nvar scores: list[4]\nfn f() {\n  bump(scores, 2)\n}\n",
    )]);
    let ops = script(&lowered, "_bump");
    // engine parameters: holder, first slot, size, then i
    assert!(ops.iter().any(|op| op.name == "store_script_param" && op.args.get(1) == Some(&Arg::Int(4))), "{ops:?}");
    assert!(ops.iter().filter(|op| op.name == "is_between").count() >= 2, "both writes are guarded: {ops:?}");
    assert!(ops.iter().any(|op| op.name == "troop_set_slot"), "{ops:?}");
}

#[test]
fn a_list_of_objects_parameter_gives_its_elements_their_kind() {
    lower_ok(&[(
        "a",
        "fn first_alive(l: list of agent) -> number {\n  for a in l {\n    if a.is_alive {\n      return 1\n    }\n  }\n  return 0\n}\nvar crew: list[4] of agent\nvar v = 0\nfn f() {\n  v = first_alive(crew)\n}\n",
    )]);
}

#[test]
fn list_parameter_mistakes_are_explained() {
    let err = lower_err(&[("a", &format!("{TOP}var v = 0\nfn f() {{\n  v = top(5)\n}}\n"))]);
    assert!(err.contains("'l' takes a list"), "{err}");
    let err = lower_err(&[("a", &format!("{TOP}var party.log: list[3]\nvar v = 0\nfn f(p: party) {{\n  v = top(p.log)\n}}\n"))]);
    assert!(err.contains("held by a party cannot be passed yet"), "{err}");
    // five lists are 15 engine parameters, six are too many
    let six: Vec<String> = (0..6).map(|i| format!("l{i}: list")).collect();
    let err = lower_err(&[("a", &format!("fn g({}) {{\n  let x = 1\n}}\n", six.join(", ")))]);
    assert!(err.contains("a list counts 3"), "{err}");
}

#[test]
fn an_inline_fn_takes_a_list_too() {
    let lowered = lower_ok(&[(
        "a",
        "inline fn size(l: list) -> number {\n  return l.length\n}\nvar scores: list[6]\nvar v = 0\nfn f() {\n  v = size(scores)\n}\n",
    )]);
    let ops = script(&lowered, "_f");
    assert!(!ops.iter().any(|op| op.name == "call_script"), "{ops:?}");
}

// ---- CodeRabbit review (2026-12-05) -----------------------------------------------------------------------

#[test]
fn a_bool_fn_starts_false_and_refuses_a_bare_return() {
    let lowered = lower_ok(&[("a", "fn ok(n: number) -> bool {\n  if n > 1 {\n    return true\n  }\n}\n")]);
    let ops = script(&lowered, "_ok");
    // the answer lives in a local that starts false and goes into reg0 at the very end (a call in the body may use reg0)
    assert_eq!(ops.iter().find(|op| op.name == "assign").map(|op| op.args.clone()), Some(vec![Arg::Local(":_uw_bool_ret".into()), Arg::Int(0)]), "{ops:?}");
    assert_eq!(ops.last().map(|op| op.args.clone()), Some(vec![Arg::Reg(0), Arg::Local(":_uw_bool_ret".into())]), "{ops:?}");
    // a bool function with no `return` at all is still a condition (false)
    lower_ok(&[("a", "fn never() -> bool {
  let x = 1
}
var v = 0
fn f() {
  if never() {
    v = 1
  }
}
")]);
    let err = lower_err(&[("a", "fn ok(n: number) -> bool {\n  if n > 1 {\n    return\n  }\n  return true\n}\n")]);
    assert!(err.contains("returns true or false on every path"), "{err}");
}

#[test]
fn an_inline_value_is_copied_before_the_rest_of_the_expression() {
    let lowered = lower_ok(&[(
        "a",
        "var n = 1\ninline fn read() -> number {\n  return n\n}\nfn bump() -> number {\n  n = 5\n  return 2\n}\nvar v = 0\nfn f() {\n  v = read() + bump()\n}\n",
    )]);
    let ops = script(&lowered, "_f");
    let copy = ops.iter().position(|op| op.name == "assign" && op.args.get(1) == Some(&Arg::Global("$uw_a_n".into()))).expect("copy of n");
    let call = ops.iter().position(|op| op.name == "call_script").expect("bump");
    assert!(copy < call, "{ops:?}");
}

#[test]
fn a_negative_index_is_refused() {
    let err = lower_err(&[("a", "var scores: list[4]\nfn f() {\n  scores[-0.5] = 7\n}\n")]);
    assert!(err.contains("negative index"), "{err}");
}

#[test]
fn an_inline_fn_with_an_inferred_tuple_is_refused() {
    let err = lower_err(&[("a", "inline fn pair() {\n  return (1, 2)\n}\n")]);
    assert!(err.contains("cannot give a tuple"), "{err}");
}

#[test]
fn list_descriptors_never_meet_a_written_name() {
    let lowered = lower_ok(&[("a", "fn put(l: list, l_len: number) {\n  l[3] = l_len\n}\nvar scores: list[4]\nfn f() {\n  put(scores, 1)\n}\n")]);
    let ops = script(&lowered, "_put");
    let params: Vec<&Arg> = ops.iter().filter(|op| op.name == "store_script_param").map(|op| &op.args[0]).collect();
    let mut names: Vec<String> = params.iter().map(|a| format!("{a:?}")).collect();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), 4, "four different locals: {params:?}");
}

#[test]
fn a_list_must_hold_what_the_parameter_says() {
    let src = "fn first(l: list of agent) -> number {\n  return 0\n}\nvar nums: list[4]\nvar v = 0\nfn f() {\n  v = first(nums)\n}\n";
    let err = lower_err(&[("a", src)]);
    assert!(err.contains("takes a list of agent, and this is a list of numbers"), "{err}");
}

#[test]
fn a_no_value_inline_is_not_a_condition() {
    let err = lower_err(&[("a", "var v = 0\ninline fn act() {\n  v = 1\n}\nfn f() {\n  if act() {\n    v = 2\n  }\n}\n")]);
    assert!(err.contains("returns no value"), "{err}");
}

#[test]
fn the_list_holder_is_taken_before_later_arguments_run() {
    let lowered = lower_ok(&[("a", "fn put(l: list, x: number) {\n  l[0] = x\n}\nvar scores: list[4]\nfn f() {\n  put(scores, 1)\n}\n")]);
    let ops = script(&lowered, "_f");
    let args = call_args(ops, "script_uw_a_put");
    assert!(matches!(&args[0], Arg::Local(_)), "the holder travels in a local copy: {args:?}");
    let copy = ops.iter().position(|op| op.name == "assign" && op.args.first() == Some(&args[0])).expect("copy");
    let second = ops.iter().position(|op| op.args.contains(&Arg::Int(1000))).unwrap_or(usize::MAX);
    let call = ops.iter().position(|op| op.name == "call_script").expect("call");
    assert!(copy < call && copy < second.min(call), "the copy comes before later arguments: {ops:?}");
}

#[test]
fn a_named_after_in_an_inline_body_is_refused() {
    let err = parse_err(&[("a", "var v = 0\ninline fn later() {\n  after 1 day as job {\n    v = 1\n  }\n}\n")]);
    // the old spelling is refused at parse, showing the flow form (D4k/E-M1-07)
    assert!(err.contains("(E-M1-07)") && err.contains("var job: flow"), "{err}");
}

#[test]
fn an_inline_text_parameter_is_accepted() {
    let lowered = lower_ok(&[(
        "a",
        "inline fn f(x: text) {\n  display.message(x)\n}\nfn go() {\n  f(\"hello\")\n}\n",
    )]);
    let ops = script(&lowered, "_go");
    assert!(!ops.iter().any(|op| op.name == "call_script"), "inline expansion emits no call: {ops:?}");
    assert!(ops.iter().any(|op| op.name == "display_message"), "{ops:?}");
}

#[test]
fn a_kit_condition_as_a_value_equals_true() {
    let lowered = lower_ok(&[("a", "var x = 0\nfn f() {\n  x = key.held(alt)\n}\n")]);
    let ops = script(&lowered, "_f");
    assert!(ops.iter().any(|op| op.name == "assign" && op.args.get(1) == Some(&Arg::Int(1000))), "{ops:?}");
}

#[test]
fn a_list_parameter_is_not_a_value() {
    let err = lower_err(&[("a", "fn g(l: list) -> number {
  let x = l
  return x
}
")]);
    assert!(err.contains("'l' is a list"), "{err}");
    let err = lower_err(&[("a", "fn g(l: list = 0) {
  let x = 1
}
")]);
    assert!(err.contains("list parameter has no default"), "{err}");
}

#[test]
fn an_object_list_field_keeps_its_element_kind() {
    lower_ok(&[(
        "a",
        "var troop.crew: list[4] of agent
fn first(l: list of agent) -> number {
  return 0
}
var v = 0
fn f(t: troop) {
  v = first(t.crew)
}
",
    )]);
}

#[test]
fn coderabbit_debt_review() {
    // a shift or xor is a number, never a bool
    let err = lower_err(&[("f", "fn g(b: bool) {\n}\nfn f() {\n  g(1 << 1)\n}\n")]);
    assert!(err.contains("bool"), "{err}");
    // a text parameter takes no engine parameter: 3 pos (12) + 3 numbers + 1 text = 15
    lower_ok(&[("f", "fn g(a: pos, b: pos, c: pos, x: number, y: number, z: number, t: text) {\n}\n")]);
    // a `-> bool` condition while the caller holds a position: the answer is read as a value, so the restore
    // after the call always runs (no `cf_` copy that would fail the block first)
    let lowered = lower_ok(&[("f", "var v = 0\nfn ok() -> bool {\n  return true\n}\nfn f(a: agent) {\n  let p = a.position\n  if ok() {\n    v = 1\n  }\n  v = p.x\n}\n")]);
    let ops = script(&lowered, "_f");
    assert!(ops.iter().all(|op| op.args.first() != Some(&Arg::Name("script_cf_uw_f_ok".into()))), "{ops:?}");
    let lowered = lower_ok(&[("f", "var v = 0\nfn ok() -> bool {\n  return true\n}\nfn f() {\n  if ok() {\n    v = 1\n  }\n}\n")]);
    let ops = script(&lowered, "_f");
    assert!(ops.iter().any(|op| op.args.first() == Some(&Arg::Name("script_cf_uw_f_ok".into()))), "{ops:?}");
}

#[test]
fn number_fn_must_return_on_every_path() {
    // Missing return on fallthrough path -> stale reg0 bug prevented
    let err = lower_err(&[("a", "fn bonus(x: number) -> number {\n  if x > 0 {\n    return 5\n  }\n}\n")]);
    assert!(err.contains("-> number") && err.contains("every path"), "{err}");

    // Empty body
    let err = lower_err(&[("a", "fn bonus() -> number {\n}\n")]);
    assert!(err.contains("-> number") && err.contains("every path"), "{err}");

    // Bare return inside -> number
    let err = lower_err(&[("a", "fn bonus(x: number) -> number {\n  if x > 0 {\n    return\n  }\n  return 1\n}\n")]);
    assert!(err.contains("-> number") && err.contains("return 0"), "{err}");

    // Inline fn -> number without return
    let err = lower_err(&[("a", "inline fn bonus(x: number) -> number {\n  let y = x + 1\n}\n")]);
    assert!(err.contains("inline fn") && err.contains("-> number"), "{err}");

    // Inline lowering only supports a final return: an if/else body is not a value yet
    let err = lower_err(&[("a", "inline fn bonus(x: number) -> number {\n  if x > 0 {\n    return 5\n  } else {\n    return 0\n  }\n}\n")]);
    assert!(err.contains("inline fn") && err.contains("one `return` at the end"), "{err}");

    // Full if/else coverage passes
    lower_ok(&[("a", "fn bonus(x: number) -> number {\n  if x > 0 {\n    return 5\n  } else {\n    return 0\n  }\n}\n")]);
}
