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
