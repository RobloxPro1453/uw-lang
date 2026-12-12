//! B3.6 fn-value design pin (docs/bilgi/fn-degeri-tasarimi.md §8, slice 0): the
//! designed surface in `examples/probes/fn_value_syntax` now parses, a `const`
//! alias to a named function lowers to the direct call, and calling through an
//! fn-typed parameter is a clean lowering refusal until the B-fnv in-game
//! experiment (CHECKUP B3.6) picks the runtime-value track. When that lands,
//! the runtime-call rejection flips and the syntax probe moves to goldens.

mod common;

use common::{lower_err, lower_ok};
use uw_core::Arg;

fn syntax_source() -> String {
    let root = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/probes/fn_value_syntax"
    );
    std::fs::read_to_string(format!("{root}/features/syntax.uw"))
        .expect("fn_value_syntax/features/syntax.uw reads")
}

#[test]
fn fn_value_syntax_parses_and_const_alias_lowers() {
    let text = syntax_source();
    // The designed shapes are really in the file (guards against the probe
    // rotting into a comment-only stub while the test keeps passing).
    for needle in [
        "by: fn(number, number) -> number",
        "const heal = damage",
        "let key = damage",
        "key(21, 2)",
    ] {
        assert!(text.contains(needle), "syntax probe keeps its {needle:?}");
    }
    // Slice 0: the surface parses (the fn-type parameter included).
    uw_core::parse("syntax", "features/syntax.uw", &text)
        .expect("the fn-value syntax parses since slice 0");

    // A `const` alias resolves to its function at compile time, in both
    // statement and value position, with the target's defaults available.
    let src = "fn damage(a: number, mult: number = 1) -> number {\n  return a * mult\n}\n\
               const heal = damage\n\
               fn run() -> number {\n  heal(10)\n  return heal(21, 2)\n}\n";
    let lowered = lower_ok(&[("m", src)]);
    let calls: Vec<&uw_core::Op> = lowered
        .scripts
        .iter()
        .flat_map(|(_, ops)| ops.iter())
        .filter(|op| op.name == "call_script")
        .collect();
    assert_eq!(calls.len(), 2, "both alias calls lower: {:?}", lowered.scripts);
    for call in &calls {
        assert!(
            matches!(call.args.first(), Some(Arg::Name(n)) if n.contains("damage")),
            "alias call goes to the target script directly: {call:?}"
        );
    }

    // Calling through an fn-typed parameter is refused cleanly, naming the
    // pending experiment instead of a misleading unknown-name error.
    let runtime = "fn best(price: number, by: fn(number, number) -> number) -> number {\n\
                   return by(price, 2)\n}\n";
    let err = lower_err(&[("m", runtime)]);
    assert!(err.contains("holds a function value"), "clean slice-0 refusal: {err}");
    assert!(err.contains("B3.6"), "the refusal names the experiment: {err}");
}
