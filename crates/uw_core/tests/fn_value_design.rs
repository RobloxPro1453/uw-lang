//! B3.6 fn-value design pin (docs/bilgi/fn-degeri-tasarimi.md §8): the
//! designed surface in `examples/probes/fn_value_syntax` parses and lowers —
//! a `const` alias to a named function lowers to the direct call, and calling
//! through an fn-typed parameter/local is the indirect call of slice 1
//! (`call_script` with the local as the script operand, the fn name carried
//! as a script index). The in-game half of B3.6 stays CHECKUP's.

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

/// An fn-typed parameter named like a top-level function shadows it: the caller
/// supplied a different function, so `f(1)` inside `invoke` must call through
/// the parameter, never the top-level `f` (value and statement routes alike).
#[test]
fn fn_typed_parameter_shadows_a_same_named_function() {
    let value_route = "fn f(x: number) -> number {\n  return x + 100\n}\n\
                       fn invoke(f: fn(number) -> number) -> number {\n  return f(1)\n}\n";
    let lowered = lower_ok(&[("m", value_route)]);
    let invoke = lowered
        .scripts
        .iter()
        .find(|(name, _)| name.ends_with("invoke"))
        .expect("the invoke script");
    let calls: Vec<&uw_core::Op> = invoke
        .1
        .iter()
        .filter(|op| op.name == "call_script")
        .collect();
    assert_eq!(calls.len(), 1, "one call in invoke: {:?}", invoke.1);
    assert!(
        matches!(calls[0].args.first(), Some(Arg::Local(_))),
        "the parameter is called through, not the top-level f: {:?}",
        invoke.1
    );

    let stmt_route = "fn f(x: number) -> number {\n  return x + 100\n}\n\
                      fn invoke(f: fn(number) -> number) {\n  f(1)\n}\n";
    let lowered = lower_ok(&[("m", stmt_route)]);
    let invoke = lowered
        .scripts
        .iter()
        .find(|(name, _)| name.ends_with("invoke"))
        .expect("the invoke script");
    assert!(
        invoke
            .1
            .iter()
            .any(|op| op.name == "call_script" && matches!(op.args.first(), Some(Arg::Local(_)))),
        "statement route also calls through the parameter: {:?}",
        invoke.1
    );
}

/// `total + cb()` where `cb` may write `total`: the global's value before the
/// call is snapshotted, or the addition would read the changed value.
#[test]
fn indirect_call_snapshots_the_left_operand() {
    let src = "var total = 0\n\
               fn bump() -> number {\n  total = 2\n  return 0\n}\n\
               fn run(cb: fn() -> number) -> number {\n  return total + cb()\n}\n";
    let lowered = lower_ok(&[("m", src)]);
    let run = lowered
        .scripts
        .iter()
        .find(|(name, _)| name.ends_with("run"))
        .expect("the run script");
    let snapshot_at = run
        .1
        .iter()
        .position(|op| op.name == "assign" && matches!(op.args.get(1), Some(Arg::Global(_))));
    let call_at = run
        .1
        .iter()
        .position(|op| op.name == "call_script" && matches!(op.args.first(), Some(Arg::Local(_))));
    assert!(
        snapshot_at.is_some_and(|s| call_at.is_some_and(|c| s < c)),
        "the global is held before the indirect call: {:?}",
        run.1
    );
}

/// A function value's shape is enforced where it is stored: a plain number
/// cannot replace an fn-typed local, a number cannot ride an fn-typed
/// parameter, and a differently-shaped function cannot either — the indirect
/// call is emitted from the declared type, so a mismatch would call the wrong
/// script shape at runtime.
#[test]
fn function_values_keep_their_shape() {
    let reassign = "fn double(x: number) -> number {\n  return x * 2\n}\n\
                    fn run() -> number {\n  let cb = double\n  cb = 1\n  return cb(2)\n}\n";
    let err = lower_err(&[("m", reassign)]);
    assert!(err.contains("function value"), "reassigning a number into an fn local refuses: {err}");

    let compound = "fn double(x: number) -> number {\n  return x * 2\n}\n\
                    fn run() -> number {\n  let cb = double\n  cb += 1\n  return cb(2)\n}\n";
    let err = lower_err(&[("m", compound)]);
    assert!(err.contains("only takes `=`"), "compound assignment on an fn local refuses: {err}");

    let number_arg = "fn apply(f: fn(number) -> number) -> number {\n  return f(1)\n}\n\
                      fn run() -> number {\n  return apply(1)\n}\n";
    let err = lower_err(&[("m", number_arg)]);
    assert!(err.contains("function value"), "a number cannot ride an fn parameter: {err}");

    let wrong_shape = "fn negate(flag: bool) -> bool {\n  return not flag\n}\n\
                       fn apply(f: fn(number) -> number) -> number {\n  return f(1)\n}\n\
                       fn run() -> number {\n  return apply(negate)\n}\n";
    let err = lower_err(&[("m", wrong_shape)]);
    assert!(err.contains("signatures must match"), "a differently-shaped function refuses: {err}");
}

/// `new menu.<id> { … }` (dotted, no `like`): the `{` after the second segment
/// makes it a from-scratch menu record, not a placed option with a missing id.
#[test]
fn dotted_menu_record_without_like_parses_as_a_record() {
    let src = "new menu.uw_fresh_camp {\n  text = \"Fresh camp\"\n}\n";
    let file = uw_core::parse("m", "features/m.uw", src).expect("the dotted from-scratch menu parses");
    assert!(
        file.items
            .iter()
            .any(|item| matches!(item, uw_core::ast::Item::NewRecord { kind, id, like, .. }
                if kind.text == "menu" && id.text == "uw_fresh_camp" && like.text == "none")),
        "a new menu record item: {:?}",
        file.items
    );
    // The three-segment spelling still routes to the placed-option item.
    let option = "new menu.camp.ride {\n  text = \"Ride\"\n  on pick {\n  }\n}\n";
    let file = uw_core::parse("m", "features/m.uw", option).expect("the placed option parses");
    assert!(
        file.items
            .iter()
            .any(|item| matches!(item, uw_core::ast::Item::Extend { .. })),
        "a placed option item: {:?}",
        file.items
    );
}

/// A `-> pos` function value cannot be called through yet: its answer rides
/// the position registers, not reg0, so the indirect call refuses loudly
/// instead of reading the wrong channel.
#[test]
fn pos_returning_function_value_call_refuses() {
    let src = "fn origin() -> pos {\n  return (0, 0)\n}\n\
               fn run() -> number {\n  let cb = origin\n  let p = cb()\n  return p.x\n}\n";
    let err = lower_err(&[("m", src)]);
    assert!(err.contains("returns a pos"), "pos through a function value refuses: {err}");
}

/// K-D3 anonymous fn: `fn(…) { … }` as a value desugars to a synthetic named
/// function, so let-bound, immediately called and argument-passed forms all
/// ride the slice-1 machinery (script index value, indirect call).
#[test]
fn anonymous_fn_values_lower_like_named_ones() {
    // Let-bound: the script index is assigned, the call goes through the local.
    let src = "fn run() -> number {\n\
               let f = fn(x: number) -> number { return x * 2 }\n\
               return f(21)\n}\n";
    let lowered = lower_ok(&[("m", src)]);
    assert!(
        lowered.scripts.iter().any(|(name, _)| name.contains("__anon0")),
        "the synthetic script exists: {:?}",
        lowered.scripts.iter().map(|(n, _)| n).collect::<Vec<_>>()
    );
    let all: Vec<&uw_core::Op> = lowered.scripts.iter().flat_map(|(_, ops)| ops.iter()).collect();
    assert!(
        all.iter().any(|op| op.args.iter().any(|a| matches!(a, Arg::ScriptIndex(n) if n.contains("__anon0")))),
        "the literal carries the anon script index: {all:?}"
    );
    assert!(
        all.iter().any(|op| op.name == "call_script"
            && matches!(op.args.first(), Some(Arg::Local(name)) if name.contains('f'))),
        "the let-bound call is indirect: {all:?}"
    );

    // Immediately called: the synthetic name is a plain path, so the call is direct.
    let src = "fn run() -> number {\n\
               return fn(x: number) -> number { return x + 1 }(41)\n}\n";
    let lowered = lower_ok(&[("m", src)]);
    let all: Vec<&uw_core::Op> = lowered.scripts.iter().flat_map(|(_, ops)| ops.iter()).collect();
    assert!(
        all.iter().any(|op| op.name == "call_script"
            && matches!(op.args.first(), Some(Arg::Name(n)) if n.contains("__anon0"))),
        "the immediate call goes to the synthetic script directly: {all:?}"
    );

    // Passed as an argument: carried as a script index like a named fn.
    let src = "fn apply(f: fn(number) -> number) -> number {\n  return f(21)\n}\n\
               fn run() -> number {\n  return apply(fn(x: number) -> number { return x * 3 })\n}\n";
    let lowered = lower_ok(&[("m", src)]);
    let all: Vec<&uw_core::Op> = lowered.scripts.iter().flat_map(|(_, ops)| ops.iter()).collect();
    assert!(
        all.iter().any(|op| op.args.iter().any(|a| matches!(a, Arg::ScriptIndex(n) if n.contains("__anon")))),
        "the argument literal carries a script index: {all:?}"
    );
}

/// An anonymous fn is a plain function body: it sees its params and top-level
/// vars, never the enclosing function's locals — a would-be capture reads as
/// an unknown name there and refuses loud. Parameter defaults are refused by
/// name (a value call always passes every argument).
#[test]
fn anonymous_fn_cannot_capture_and_takes_no_defaults() {
    let capture = "fn outer(a: number) -> number {\n\
                   let f = fn(x: number) -> number { return x + a }\n\
                   return f(1)\n}\n";
    let err = lower_err(&[("m", capture)]);
    assert!(
        err.contains("'a' is not a Native operation, kit constant or local variable"),
        "the captured local is refused by name: {err}"
    );

    let globals = "var bonus = 5\n\
                   fn run() -> number {\n\
                   let f = fn(x: number) -> number { return x + bonus }\n\
                   return f(1)\n}\n";
    lower_ok(&[("m", globals)]);

    let defaults = "fn run() -> number {\n\
                    let f = fn(x: number = 1) -> number { return x }\n\
                    return f(1)\n}\n";
    let errs = uw_core::parse("m", "features/m.uw", defaults).expect_err("defaults refuse at parse");
    let joined = errs.iter().map(|e| e.message.clone()).collect::<Vec<_>>().join("\n");
    assert!(joined.contains("no parameter defaults"), "defaults refuse by name: {joined}");
}

/// Design §2.3: a `wait` (flow) function is not a value — its start script
/// only hands back a flow handle, so calling it through a value would run
/// the flow instead of the answer. Named and anonymous forms refuse alike.
#[test]
fn wait_function_is_not_a_function_value() {
    let named = "fn w(x: number) -> number {\n  wait 1 second\n  return x\n}\n\
                 fn run() -> number {\n  let f = w\n  return f(1)\n}\n";
    let err = lower_err(&[("m", named)]);
    assert!(err.contains("wait"), "a named flow fn as a value refuses: {err}");

    let anon = "fn run() -> number {\n\
                let f = fn(x: number) -> number { wait 1 second\n  return x }\n\
                return f(1)\n}\n";
    let err = lower_err(&[("m", anon)]);
    assert!(err.contains("wait"), "an anonymous flow fn as a value refuses: {err}");
}
