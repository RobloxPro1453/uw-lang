//! B3.6 fn-value design pin (docs/bilgi/fn-degeri-tasarimi.md §8): the
//! designed surface in `examples/probes/fn_value_syntax` parses and lowers —
//! a `const` alias to a named function lowers to the direct call, and calling
//! through an fn-typed parameter/local is the indirect call of slice 1
//! (`call_script` with the local as the script operand, the fn name carried
//! as a script index). The in-game half of B3.6 stays CHECKUP's.

mod common;

use common::lower_ok;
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

    // Slice 1: calling through an fn-typed parameter lowers to the indirect
    // call - the parameter local as the script operand, arguments scaled by
    // the declared fn type.
    let runtime = "fn best(price: number, by: fn(number, number) -> number) -> number {\n\
                   return by(price, 2)\n}\n";
    let lowered = lower_ok(&[("m", runtime)]);
    let indirect: Vec<&uw_core::Op> = lowered
        .scripts
        .iter()
        .flat_map(|(_, ops)| ops.iter())
        .filter(|op| op.name == "call_script")
        .collect();
    assert_eq!(indirect.len(), 1, "one indirect call: {:?}", lowered.scripts);
    assert!(
        matches!(indirect[0].args.first(), Some(Arg::Local(name)) if name.contains("by")),
        "the script operand is the fn parameter local: {indirect:?}"
    );
    assert!(
        matches!(indirect[0].args.get(2), Some(Arg::Int(2000))),
        "the literal argument is scaled by the fn type: {indirect:?}"
    );

    // The whole designed surface of the syntax probe lowers: let-bound fn
    // values (inferred fn types), a bool fn value in condition position, and
    // a fn name passed as an argument (carried as a script index).
    let lowered = lower_ok(&[("syntax", &text)]);
    let all: Vec<&uw_core::Op> = lowered
        .scripts
        .iter()
        .flat_map(|(_, ops)| ops.iter())
        .collect();
    assert!(
        all.iter().any(|op| op.name == "call_script"
            && matches!(op.args.first(), Some(Arg::Local(name)) if name.contains("key"))),
        "let-bound fn value called indirectly: {:?}", lowered.scripts
    );
    assert!(
        all.iter().any(|op| op.name == "call_script"
            && matches!(op.args.first(), Some(Arg::Local(name)) if name.contains("affords"))),
        "bool fn value called in condition position: {:?}", lowered.scripts
    );
    assert!(
        all.iter().any(|op| op.args.iter().any(|a| matches!(a, Arg::ScriptIndex(n) if n.contains("damage")))),
        "a fn name as an argument is carried as a script index: {:?}", lowered.scripts
    );
}
