//! The kit's own global variables (`global.current_town` = `$current_town`): read and written as the engine
//! holds them, named only from the kit's `variables.txt` (the atlas), never made up.

use uw_core::Arg;

mod common;
use common::{lower_err, lower_ok};

#[test]
fn a_kit_global_is_read_and_written_as_the_engine_holds_it() {
    let lowered = lower_ok(&[(
        "a",
        "var troop.mark\nfn mark(v: troop) {\n  v.mark = 1\n}\nfn f() {\n  mark(global.current_town)\n  if global.g_cheat_mode == 1 {\n    global.g_cheat_mode = 0\n  }\n}\n",
    )]);
    let (_, ops) = lowered.scripts.iter().find(|(name, _)| name.ends_with("_f")).unwrap();
    let town = Arg::Global("$current_town".into());
    let cheat = Arg::Global("$g_cheat_mode".into());
    assert!(ops.iter().any(|op| op.name == "call_script" && op.args.get(1) == Some(&town)), "the id as it is: {ops:?}");
    assert!(ops.iter().any(|op| op.name == "eq" && op.args == [cheat.clone(), Arg::Int(1)]), "compared in whole units: {ops:?}");
    assert!(ops.iter().any(|op| op.name == "assign" && op.args == [cheat.clone(), Arg::Int(0)]), "{ops:?}");
}

#[test]
fn a_global_the_kit_does_not_have_is_an_error() {
    let err = lower_err(&[("a", "fn f() {\n  global.made_up = 1\n}\n")]);
    assert!(err.contains("the kit has no global variable 'made_up'"), "{err}");
    let err = lower_err(&[("a", "fn f() {\n  global.g_cheat_mode += 1\n}\n")]);
    assert!(err.contains("only takes `=`"), "{err}");
}

#[test]
fn a_kit_script_is_called_with_engine_values_and_answers_in_reg0() {
    let lowered = lower_ok(&[(
        "a",
        "var n = 0\nfn f() {\n  script.game_start()\n  n = script.game_start(global.current_town, 2)\n}\n",
    )]);
    let (_, ops) = lowered.scripts.iter().find(|(name, _)| name.ends_with("_f")).unwrap();
    let calls: Vec<&Vec<Arg>> = ops.iter().filter(|op| op.name == "call_script").map(|op| &op.args).collect();
    assert_eq!(calls[0], &vec![Arg::Name("script_game_start".into())]);
    assert_eq!(calls[1], &vec![Arg::Name("script_game_start".into()), Arg::Global("$current_town".into()), Arg::Int(2)], "whole units");
    assert!(ops.iter().any(|op| op.name == "assign" && op.args.get(1) == Some(&Arg::Reg(0))), "{ops:?}");
}

#[test]
fn numeric_comparison_with_kit_global_keeps_fractional_precision() {
    let lowered = lower_ok(&[(
        "a",
        "var x = 1.5\nfn f() {\n  if global.g_cheat_mode == 1.5 {\n    x = 2\n  }\n  if global.g_cheat_mode < x {\n    x = 3\n  }\n  if global.current_town == party.town_6 {\n    x = 4\n  }\n}\n",
    )]);
    let (_, ops) = lowered.scripts.iter().find(|(name, _)| name.ends_with("_f")).unwrap();
    let cheat = Arg::Global("$g_cheat_mode".into());
    // Fractional comparison scales `$g_cheat_mode` by 1000 and compares to 1500 (never truncates 1.5 to 1).
    let mul_count = ops.iter().filter(|op| op.name == "store_mul" && op.args.get(1) == Some(&cheat) && op.args.get(2) == Some(&Arg::Int(1000))).count();
    assert_eq!(mul_count, 2, "both fractional literal and runtime UW variable scale the kit global: {ops:?}");
    assert!(ops.iter().any(|op| op.name == "eq" && op.args.get(1) == Some(&Arg::Int(1500))), "{ops:?}");
    assert!(!ops.iter().any(|op| op.name == "eq" && op.args == [cheat.clone(), Arg::Int(1)]), "must not truncate 1.5 to 1: {ops:?}");
    // Raw object ID comparison stays unscaled.
    assert!(
        ops.iter().any(|op| op.name == "eq" && op.args == [Arg::Global("$current_town".into()), Arg::Name("p_town_6".into())]),
        "object comparison stays raw: {ops:?}"
    );
    // Comparing a text variable (string register) with a kit global is rejected.
    let err = lower_err(&[(
        "a",
        "var title = \"hi\"\nfn f() {\n  if global.g_cheat_mode == title {\n    title = \"ok\"\n  }\n}\n",
    )]);
    assert!(err.contains("cannot compare a text"), "{err}");
}

#[test]
fn project_function_in_feature_named_script_wins_over_kit_script_in_expressions() {
    let lowered = lower_ok(&[
        ("script", "fn game_start(x) {\n  return x + 1\n}\n"),
        ("caller", "var v = 0\nfn f() {\n  v = script.game_start(2)\n}\n"),
    ]);
    let (_, ops) = lowered.scripts.iter().find(|(name, _)| name.ends_with("caller_f")).unwrap();
    assert!(
        ops.iter().any(|op| op.name == "call_script" && op.args.first() == Some(&Arg::Name("script_uw_script_game_start".into()))),
        "project fn wins over kit script in expression position: {ops:?}"
    );
    // Arity check of the project function is enforced in expressions too.
    let err = lower_err(&[
        ("script", "fn game_start(x) {\n  return x + 1\n}\n"),
        ("caller", "var v = 0\nfn f() {\n  v = script.game_start()\n}\n"),
    ]);
    assert!(err.contains("takes 1 argument(s)"), "{err}");
}
