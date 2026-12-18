//! C4.3 top-level `let` live names, K-OLAY-PARAM scene-prop event parameters, and the
//! unused `_` top-level name warning.

mod common;

use common::{lower_err, lower_ok, parse_files};
use uw_core::lower::{lower, CoreData};
use uw_core::{Arg, Lowered};

fn kit_lower(sources: &[(&str, &str)]) -> Result<Lowered, Vec<uw_core::Error>> {
    let atlas = uw_atlas::Atlas::from_path(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/atlas_kit.json"
    ))
    .expect("atlas_kit fixture");
    let data = CoreData::builtin().expect("builtin CoreData");
    lower(&parse_files(sources), &atlas, &data)
}

fn kit_ok(sources: &[(&str, &str)]) -> Lowered {
    kit_lower(sources).unwrap_or_else(|errors| panic!("lowering failed: {errors:?}"))
}

fn kit_err(sources: &[(&str, &str)]) -> String {
    match kit_lower(sources) {
        Ok(lowered) => panic!("expected an error, got {lowered:?}"),
        Err(errors) => {
            assert_eq!(errors.len(), 1, "{errors:?}");
            errors[0].message.clone()
        }
    }
}

#[test]
fn top_level_let_is_live_read_only_and_folds_when_constant() {
    let lowered = lower_ok(&[(
        "m",
        "var n = 0\n \
         var total = 0\n \
         let live = n + 1\n \
         let THREE = 1 + 2\n \
         fn f() {\n \
           n = 1\n \
           total = live\n \
           n = 2\n \
           total = live\n \
           total = THREE\n \
         }\n",
    )]);
    let (_, ops) = lowered
        .scripts
        .iter()
        .find(|(name, _)| name.ends_with("_f"))
        .expect("f script");
    let adds = ops
        .iter()
        .filter(|op| op.name == "store_add" && op.args.last() == Some(&Arg::Int(1000)))
        .count();
    assert_eq!(adds, 2, "live recomputes at every read: {ops:?}");
    assert!(
        ops.iter().any(|op| op.name == "assign" && op.args.last() == Some(&Arg::Int(3000))),
        "constant let folds to 3000: {ops:?}"
    );
    assert!(
        lowered.script_appends.iter().all(|(name, ops)| {
            name != "game_start" || !ops.iter().any(|op| op.args.first().is_some_and(|a| matches!(a, Arg::Global(g) if g.contains("live") || g.contains("THREE"))))
        }),
        "a live name is not initialized in game_start: {:?}",
        lowered.script_appends
    );
}

#[test]
fn assigning_a_top_level_let_is_a_clear_error() {
    let err = lower_err(&[("m", "let X = 1\nfn f() {\n  X = 2\n}\n")]);
    assert!(err.contains("top-level `let`") && err.contains("cannot be assigned"), "{err}");
    assert!(err.contains("var X") && err.contains("local `let`"), "{err}");
    // Compound assignment and element write are refused the same way.
    let err = lower_err(&[("m", "let X = 1\nfn f() {\n  X += 2\n}\n")]);
    assert!(err.contains("cannot be assigned"), "{err}");
}

#[test]
fn a_local_let_shadows_a_top_level_let_and_may_be_assigned() {
    lower_ok(&[(
        "m",
        "let X = 1\n \
         fn f() {\n \
           let X = 2\n \
           X = 3\n \
           for X in 0..2 {\n \
             X = 4\n \
           }\n \
         }\n",
    )]);
}

#[test]
fn a_top_level_let_with_a_side_effect_is_refused() {
    let err = lower_err(&[("m", "let junk = display.message(\"hi\")\n")]);
    assert!(
        err.contains("top-level `let` `junk`") && err.contains("side-effect free") && err.contains("changes the game"),
        "{err}"
    );
    // A pure user function is allowed and stays live.
    lower_ok(&[(
        "m",
        "var n = 0\n \
         fn double(x) {\n \
           return x * 2\n \
         }\n \
         let d = double(3)\n \
         fn f() {\n \
           n = d\n \
           n = d\n \
         }\n",
    )]);
}

#[test]
fn a_var_of_the_same_name_as_a_top_level_let_is_explained() {
    let err = lower_err(&[("m", "let X = 1\nvar X = 2\n")]);
    assert!(err.contains("declared twice") && err.contains("live read-only name"), "{err}");
}

#[test]
fn var_inside_a_block_says_to_write_let_or_move_it_to_the_top() {
    let errors = uw_core::parse("m", "features/m.uw", "fn f() {\n  var n = 1\n}\n")
        .expect_err("var inside a function is an error");
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(
        errors[0].message.contains("stored variable at the top of a file")
            && errors[0].message.contains("let name"),
        "{}",
        errors[0].message
    );
}

#[test]
fn unused_private_top_level_name_gets_a_warning() {
    let files = parse_files(&[("m", "fn _unused() {\n}\nfn _used() {\n}\nfn go() {\n  _used()\n}\n")]);
    let warnings: Vec<&str> = files[0]
        .warnings
        .iter()
        .map(|w| w.message.as_str())
        .collect();
    assert_eq!(warnings, vec!["`_unused` is never used"], "{:?}", files[0].warnings);
    assert_eq!(files[0].warnings[0].line, 1);
}

#[test]
fn scene_prop_hit_binds_prop_and_damage_from_the_kit() {
    let lowered = kit_ok(&[(
        "m",
        "on scene_prop.tree_a01.hit(p: prop, damage: number) {\n \
           display.message(\"Tree hit for {damage}.\")\n \
         }\n",
    )]);
    let (_, ops) = lowered
        .scene_prop_triggers
        .iter()
        .find(|(prop, event, _)| prop == "tree_a01" && event == "ti_on_scene_prop_hit")
        .map(|(_, _, ops)| ("", ops))
        .expect("tree_a01 hit trigger");
    assert_eq!(ops[0].name, "store_trigger_param_1");
    assert_eq!(ops[0].args, vec![Arg::Local(":p".into())]);
    assert_eq!(ops[1].name, "store_trigger_param_2");
    assert_eq!(ops[1].args, vec![Arg::Local(":damage".into())]);
    assert!(ops.iter().any(|op| op.name == "val_mul" && op.args == vec![Arg::Local(":damage".into()), Arg::Int(1000)]), "damage is a UW number: {ops:?}");
}

#[test]
fn scene_prop_use_takes_agent_and_prop_names_and_infers_their_kinds() {
    let lowered = kit_ok(&[(
        "m",
        "on scene_prop.tree_a01.use(a, p) {\n \
           p.hit_points = 3\n \
         }\n",
    )]);
    let (_, ops) = lowered
        .scene_prop_triggers
        .iter()
        .find(|(prop, event, _)| prop == "tree_a01" && event == "ti_on_scene_prop_use")
        .map(|(_, _, ops)| ("", ops))
        .expect("tree_a01 use trigger");
    assert_eq!(ops[0].name, "store_trigger_param_1");
    assert_eq!(ops[0].args, vec![Arg::Local(":a".into())]);
    assert_eq!(ops[1].name, "store_trigger_param_2");
    assert_eq!(ops[1].args, vec![Arg::Local(":p".into())]);
    assert!(ops.iter().any(|op| op.name == "scene_prop_set_hit_points"), "p is inferred as the kit's prop kind: {ops:?}");
}

#[test]
fn scene_prop_event_refuses_more_names_than_the_kit_gives() {
    let err = kit_err(&[(
        "m",
        "on scene_prop.tree_a01.hit(p: prop, damage: number, extra: number) {\n \
           display.message(\"{extra}\")\n \
         }\n",
    )]);
    assert!(
        err.contains("gives 2 value(s) from the kit") && err.contains("3 name(s) are written here"),
        "{err}"
    );
}

#[test]
fn scene_prop_event_allows_no_names_and_when_still_opens_the_body() {
    let lowered = kit_ok(&[(
        "m",
        "var n = 0\n \
         on scene_prop.tree_a01.hit when n == 0 {\n \
           n = 1\n \
         }\n",
    )]);
    assert!(lowered
        .scene_prop_triggers
        .iter()
        .any(|(prop, event, _)| prop == "tree_a01" && event == "ti_on_scene_prop_hit"));
}
