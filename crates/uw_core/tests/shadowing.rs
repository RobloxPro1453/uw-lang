//! A name declared in a block hides an outer one and leaves its value alone (Native has one set of locals per script).

use uw_core::{Arg, Op};

mod common;
use common::lower_ok;

/// The operations of `f`, whose last statement is `out = n`.
fn body(inner: &str) -> Vec<Op> {
    let source = format!("var out = 0\nfn pair() -> (number, number) {{\n  return (1, 2)\n}}\nfn f(c: number) {{\n  let n = 10\n{inner}\n  out = n\n}}\n");
    lower_ok(&[("a", source.as_str())]).scripts.into_iter().find(|(name, _)| name == "uw_a_f").expect("f").1
}

fn writes(ops: &[Op], local: &str) -> usize {
    ops.iter().filter(|op| !op.name.starts_with("try_") || op.name == "try_for_range").filter(|op| op.args.first() == Some(&Arg::Local(local.into()))).count()
}

#[test]
fn an_inner_name_never_writes_the_outer_one() {
    for inner in [
        "  if c > 0 {\n    let n = 20\n    out = n\n  }",
        "  for n in 0..3 {\n    out = n\n  }",
        "  if c > 0 {\n    let (n, m) = pair()\n    out = n + m\n  }",
        "  if c > 0 {\n    let n = 20\n    if c > 1 {\n      let n = 30\n      out = n\n    }\n    out = n\n  }",
    ] {
        let ops = body(inner);
        assert_eq!(writes(&ops, ":n"), 1, "{inner}\n{ops:?}");
        let last = ops.last().expect("operations");
        assert_eq!(last.args, vec![Arg::Global("$uw_a_out".into()), Arg::Local(":n".into())], "{inner}");
    }
}

#[test]
fn a_parameter_is_hidden_too_and_the_same_block_reuses_its_name() {
    let ops = body("  if n > 0 {\n    let c = 5\n    out = c\n  }");
    assert_eq!(writes(&ops, ":c"), 1, "only the parameter itself: {ops:?}");
    let ops = body("  let n = 11");
    assert_eq!(writes(&ops, ":n"), 2, "{ops:?}");
}
