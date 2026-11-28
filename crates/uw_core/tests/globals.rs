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
