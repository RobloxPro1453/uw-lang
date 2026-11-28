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
