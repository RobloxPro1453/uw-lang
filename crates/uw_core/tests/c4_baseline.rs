//! Baseline behaviour tests taken BEFORE the C4.3 / K-OLAY-PARAM work: they pin what the
//! language already does (live top-level `let` reads, constant folding, single-parameter
//! scene-prop events) and record today's error texts where the work will improve them.

mod common;

use common::{lower_err, lower_ok};
use uw_core::ast::{Expr, Item};

#[test]
fn a_top_level_let_already_reads_live_and_recomputes_at_every_use() {
    let lowered = lower_ok(&[(
        "m",
        "var n = 0\n \
         var total = 0\n \
         let live = n + 1\n \
         fn bump() {\n \
           n = 1\n \
           total = live\n \
           n = 2\n \
           total = live\n \
         }\n",
    )]);
    let (_, ops) = lowered
        .scripts
        .iter()
        .find(|(name, _)| name.ends_with("_bump"))
        .expect("bump script");
    // The expression is lowered again at every read: two n + 1 additions, not one stored value.
    let adds = ops
        .iter()
        .filter(|op| op.name == "store_add" && op.args.last() == Some(&uw_core::Arg::Int(1000)))
        .count();
    assert_eq!(adds, 2, "{ops:?}");
}

#[test]
fn a_constant_top_level_let_already_folds() {
    let lowered = lower_ok(&[(
        "m",
        "var n = 0\n \
         let THREE = 1 + 2\n \
         fn f() {\n \
           n = THREE\n \
         }\n",
    )]);
    let (_, ops) = lowered
        .scripts
        .iter()
        .find(|(name, _)| name.ends_with("_f"))
        .expect("f script");
    assert!(
        ops.iter().any(|op| op.name == "assign" && op.args.last() == Some(&uw_core::Arg::Int(3000))),
        "1 + 2 folds to 3000: {ops:?}",
    );
}

#[test]
fn a_top_level_let_is_parsed_as_a_constant_item() {
    let files = common::parse_files(&[("m", "let X = 1 + 2\n")]);
    let [Item::Const { name, value, .. }] = files[0].items.as_slice() else {
        panic!("one const item today, got {:?}", files[0].items);
    };
    assert_eq!(name.text, "X");
    assert!(matches!(value, Expr::Binary { .. }), "{value:?}");
}

#[test]
fn a_single_scene_prop_event_parameter_already_lowers() {
    let lowered = lower_ok(&[(
        "m",
        "on scene_prop.cuttable_tree.hit(p: prop) {\n \
           display.message(\"hit\")\n \
         }\n",
    )]);
    assert!(
        lowered
            .scene_prop_triggers
            .iter()
            .any(|(prop, event, ops)| prop == "cuttable_tree"
                && event == "ti_on_scene_prop_hit"
                && ops.first().is_some_and(|op| op.name == "store_trigger_param_1")),
        "{:?}",
        lowered.scene_prop_triggers
    );
}

#[test]
fn parser_accepts_several_scene_prop_event_names() {
    // The parser already reads the whole signature (the old refusal was in lowering); the
    // multi-parameter lowering itself is covered with the kit atlas in `c4_dil.rs`.
    let files = common::parse_files(&[(
        "m",
        "on scene_prop.cuttable_tree.hit(p: prop, damage: number) {\n  display.message(\"hit\")\n}\n",
    )]);
    assert!(matches!(files[0].items[0], Item::On { .. }));
}

#[test]
fn assigning_a_top_level_let_now_names_the_live_name() {
    let err = lower_err(&[("m", "let X = 1\nfn f() {\n  X = 2\n}\n")]);
    assert!(err.contains("top-level `let`") && err.contains("cannot be assigned"), "{err}");
}

#[test]
fn a_var_statement_inside_a_function_is_a_parse_error() {
    let errors = uw_core::parse("m", "features/m.uw", "fn f() {\n  var n = 1\n}\n")
        .expect_err("a block-level var does not parse");
    assert!(!errors.is_empty());
}
