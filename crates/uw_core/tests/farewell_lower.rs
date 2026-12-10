//! ROADMAP D9 (SINAVLAR §5 farewell): `examples/farewell` must lower in today's language —
//! the father as a new troop copied from the kit's farmer, the `vn_box` talk screen,
//! the village menu option that seats him as a visitor, and the farewell flow (camera
//! move, `wait`s, the two talk lines, the hunting bow). The assertions pin the lowered
//! shape so a future lowering change that silently rewrites the scene fails here.

mod common;

use common::parse_files;
use uw_core::{Arg, Lowered, Op};

// The scene speaks the full kit (menu.village, scene/party village_1, the camera and
// visitor operations, the mission triggers), which the small inline atlas in
// `common` does not carry; like the widget test in screens.rs, lower against the
// committed kit fixture atlas instead.
fn lower_kit(sources: &[(&str, &str)]) -> Lowered {
    let atlas = uw_atlas::Atlas::from_path(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/atlas_kit.json"
    ))
    .expect("atlas_kit fixture");
    let data = uw_core::lower::CoreData::builtin().expect("builtin CoreData");
    uw_core::lower::lower(&parse_files(sources), &atlas, &data)
        .unwrap_or_else(|errors| panic!("lowering failed: {errors:?}"))
}

fn farewell_sources() -> (String, String, String) {
    let root = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/farewell"
    );
    let main = std::fs::read_to_string(format!("{root}/main.uw")).expect("farewell main.uw reads");
    let vn = std::fs::read_to_string(format!("{root}/features/vn.uw")).expect("vn.uw reads");
    let farewell =
        std::fs::read_to_string(format!("{root}/features/farewell.uw")).expect("farewell.uw reads");
    (main, vn, farewell)
}

fn script<'a>(lowered: &'a Lowered, tail: &str) -> &'a Vec<Op> {
    &lowered
        .scripts
        .iter()
        .find(|(name, _)| name.ends_with(tail))
        .unwrap_or_else(|| {
            panic!(
                "script …{tail} exists: {:?}",
                lowered.scripts.iter().map(|(n, _)| n).collect::<Vec<_>>()
            )
        })
        .1
}

fn any_op<'a>(ops: &'a [Op], name: &str) -> Option<&'a Op> {
    ops.iter().find(|op| op.name == name)
}

#[test]
fn farewell_scene_lowers() {
    let (main, vn, farewell) = farewell_sources();
    let lowered = lower_kit(&[("main", &main), ("vn", &vn), ("farewell", &farewell)]);

    // The father: a new troop copied from the kit's farmer.
    let father = lowered
        .new_records
        .iter()
        .find(|r| r.kind == "troop" && r.id.ends_with("alex_father"))
        .expect("new troop alex_father");
    assert!(
        father.like.ends_with("farmer"),
        "copied from the farmer: {father:?}"
    );

    // The talk box screen: portrait mesh, the name/line text, two button overlays.
    let box_screen = lowered
        .presentations
        .iter()
        .find(|p| p.name.ends_with("vn_box"))
        .expect("screen vn_box");
    assert!(
        any_op(&box_screen.on_load, "create_mesh_overlay_with_tableau_material").is_some(),
        "the portrait overlay: {:?}",
        box_screen.on_load
    );
    assert!(
        any_op(&box_screen.on_load, "create_text_overlay").is_some(),
        "the name/line text: {:?}",
        box_screen.on_load
    );
    assert_eq!(
        box_screen
            .on_load
            .iter()
            .filter(|op| op.name == "create_button_overlay")
            .count(),
        2,
        "both choice buttons are built: {:?}",
        box_screen.on_load
    );
    let event = &box_screen
        .others
        .iter()
        .find(|(t, _)| t == "ti_on_presentation_event_state_change")
        .expect("the click event")
        .1;
    assert!(
        event.iter().any(|op| op.name == "presentation_set_duration" && op.args == vec![Arg::Int(0)]),
        "a pick closes the box: {event:?}"
    );

    // say() opens the box.
    let say = script(&lowered, "_say");
    assert!(
        say.iter().any(|op| op.name == "start_presentation"
            && matches!(op.args.first(), Some(Arg::Name(n)) if n.ends_with("vn_box"))),
        "say starts vn_box: {say:?}"
    );

    // The village menu option seats the father as a visitor (entry 11, empty dna string)
    // and jumps into the village scene.
    let (_, option) = lowered
        .menu_options
        .iter()
        .find(|(_, o)| o.id.ends_with("visit_father"))
        .expect("the visit_father menu option");
    let visitor = any_op(&option.consequence, "set_visitor").expect("set_visitor runs");
    assert_eq!(visitor.args.first(), Some(&Arg::Int(11)), "entry 11: {visitor:?}");
    assert!(
        matches!(visitor.args.get(1), Some(Arg::Name(n)) if n.ends_with("alex_father")),
        "the father is the visitor: {visitor:?}"
    );
    for op in ["modify_visitors_at_site", "set_jump_mission", "jump_to_scene", "change_screen_mission"] {
        assert!(
            any_op(&option.consequence, op).is_some(),
            "{op} runs on pick: {:?}",
            option.consequence
        );
    }

    // The camera aim: position moves and the two camera words.
    let aim = script(&lowered, "_aim");
    for op in ["position_move_y", "position_move_z", "mission_cam_set_mode", "mission_cam_animate_to_position"] {
        assert!(any_op(aim, op).is_some(), "{op} in _aim: {aim:?}");
    }

    // The farewell flow: waits (3 s in, 2 s out), both talk lines through vn.say,
    // the bow into the player's inventory and the parting message.
    assert!(
        lowered.flows.iter().any(|f| f.name.ends_with("farewell")),
        "farewell lowers as a flow: {:?}",
        lowered.flows
    );
    let mut farewell_ops: Vec<&Op> = Vec::new();
    for (name, ops) in &lowered.scripts {
        if name.contains("farewell") {
            farewell_ops.extend(ops.iter());
        }
    }
    assert!(!farewell_ops.is_empty(), "the farewell scripts exist");
    assert!(
        farewell_ops.iter().any(|op| op.args.iter().any(|a| a == &Arg::Int(3000))),
        "the 3-second wait is armed (3000 ms due): {farewell_ops:?}"
    );
    assert!(
        farewell_ops.iter().any(|op| op.args.iter().any(|a| a == &Arg::Int(2000))),
        "the 2-second wait is armed (2000 ms due): {farewell_ops:?}"
    );
    assert!(
        farewell_ops.iter().any(|op| op.name == "troop_add_item"
            && matches!(op.args.get(1), Some(Arg::Name(n)) if n.ends_with("hunting_bow"))),
        "the hunting bow reaches the player: {farewell_ops:?}"
    );
    assert_eq!(
        farewell_ops.iter().filter(|op| op.name == "display_message").count(),
        1,
        "the parting message is shown: {farewell_ops:?}"
    );
}
