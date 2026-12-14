//! `or`, `and`, `if … else` and the engine's rules for them (Qwen's review, 2026-11-29): `this_or_next|A` ORs A with
//! the very next operation only, and any failing operation of a `then` part jumps to `else_try`.

use uw_core::Op;

mod common;
use common::lower_ok;

fn body(src: &str) -> Vec<Op> {
    let lowered = lower_ok(&[("a", &format!("var a = 0\nvar b = 0\nvar c = 0\nfn f() {{\n{src}\n}}\n"))]);
    lowered.scripts.iter().find(|(name, _)| name.ends_with("_f")).unwrap().1.clone()
}

/// After every `this_or_next|` operation the next one must be a condition (`eq`, `gt`, …), never a computation.
fn joins_are_sound(ops: &[Op]) -> bool {
    let conds = ["eq", "gt", "ge", "lt", "le", "neq"];
    ops.windows(2).all(|w| !w[0].this_or_next || conds.contains(&w[1].name.as_str()))
}

#[test]
fn a_simple_or_chain_is_joined() {
    let ops = body("  if a > 1 or b > 2 or c > 3 {\n    a = 0\n  }");
    assert_eq!(ops.iter().filter(|op| op.this_or_next).count(), 2, "{ops:?}");
    assert!(joins_are_sound(&ops));
}

#[test]
fn or_with_a_computed_right_side_is_not_joined() {
    let ops = body("  if a > 1 or b * 2 > 3 {\n    a = 0\n  }");
    assert!(joins_are_sound(&ops), "a store between `this_or_next|` and its partner always holds: {ops:?}");
    assert!(!ops.iter().any(|op| op.this_or_next), "{ops:?}");
}

#[test]
fn or_with_and_on_the_right_keeps_its_grouping() {
    // a or (b and c) is not (a or b) and c
    let ops = body("  if a > 1 or (b > 2 and c > 3) {\n    a = 0\n  }");
    assert!(!ops.iter().any(|op| op.this_or_next), "the flag form keeps the grouping: {ops:?}");
}

#[test]
fn a_then_part_with_an_else_gets_its_own_try() {
    let ops = body("  if a > 1 {\n    b = 1\n  } else {\n    c = 1\n  }");
    let names: Vec<&str> = ops.iter().map(|op| op.name.as_str()).collect();
    let cond = names.iter().position(|n| *n == "gt").unwrap();
    assert_eq!(names[cond + 1], "try_begin", "a failing operation in `then` must not run `else`: {names:?}");
    let else_at = names.iter().position(|n| *n == "else_try").unwrap();
    assert_eq!(names[else_at - 1], "try_end", "{names:?}");
    // without an else nothing is added
    let plain: Vec<String> = body("  if a > 1 {\n    b = 1\n  }").iter().map(|op| op.name.clone()).collect();
    assert_eq!(plain.iter().filter(|n| *n == "try_begin").count(), 1, "{plain:?}");
}

fn ops_of<'a>(lowered: &'a uw_core::Lowered, name: &str) -> &'a [uw_core::Op] {
    &lowered.scripts.iter().find(|(script, _)| script.ends_with(name)).expect("script").1
}

#[test]
fn an_early_return_stops_the_rest_of_the_function() {
    // Found in the flagship mod: `company.pay` paid, then ran the final `return 0` too, so every caller
    // thought it had failed; `if gold < bet { … return }` went on to play the bet.
    let lowered = common::lower_ok(&[(
        "a",
        "var spent = 0\nfn pay(n) {\n  if spent < n {\n    spent += n\n    return 1\n  }\n  return 0\n}\n",
    )]);
    let ops = ops_of(&lowered, "pay");
    let names: Vec<String> = ops.iter().map(|op| format!("{}{:?}", op.name, op.args)).collect();
    let flag = uw_core::Arg::Local(":_uw_ret".into());
    let set = ops.iter().position(|op| op.name == "assign" && op.args == vec![flag.clone(), uw_core::Arg::Int(1)]);
    let zero = ops.iter().position(|op| op.name == "assign" && op.args == vec![flag.clone(), uw_core::Arg::Int(0)]);
    let guard = ops.iter().position(|op| op.name == "eq" && op.args == vec![flag.clone(), uw_core::Arg::Int(0)]);
    let last_ret = ops.iter().rposition(|op| op.name == "assign" && op.args == vec![uw_core::Arg::Reg(0), uw_core::Arg::Int(0)]);
    assert!(zero.is_some() && set.is_some() && guard.is_some() && last_ret.is_some(), "{names:#?}");
    assert!(zero < set && set < guard && guard < last_ret, "flag cleared, set by the inner return, then `return 0` guarded: {names:#?}");
}

#[test]
fn a_return_inside_a_loop_stops_the_other_turns() {
    let lowered = common::lower_ok(&[(
        "a",
        "fn first_big() {\n  for i in 0..10 {\n    if i > 3 {\n      return i\n    }\n  }\n  return 0\n}\n",
    )]);
    let ops = ops_of(&lowered, "first_big");
    let flag = uw_core::Arg::Local(":_uw_ret".into());
    let loop_at = ops.iter().position(|op| op.name.starts_with("try_for")).expect("a loop");
    let turn_guard = ops[loop_at + 1..].iter().position(|op| op.name == "eq" && op.args.first() == Some(&flag));
    assert!(turn_guard.is_some(), "each turn checks the flag: {ops:#?}");
}

#[test]
fn a_return_that_ends_the_function_needs_no_flag() {
    let lowered = common::lower_ok(&[("a", "fn two() {\n  return 2\n}\n")]);
    let ops = ops_of(&lowered, "two");
    assert!(!ops.iter().any(|op| op.args.contains(&uw_core::Arg::Local(":_uw_ret".into()))), "{ops:?}");
}
