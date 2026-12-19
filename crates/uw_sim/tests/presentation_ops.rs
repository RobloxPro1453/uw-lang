//! V08: the 49 `overlay_*` / `presentation_*` kit operations from
//! `docs/bilgi/SIM_EKSIK.md` §10 plus the earlier overlay ops, on the screen
//! state model.
//!
//! The family-specific additions are `is_presentation_active` (a condition
//! over the active presentation slot) and `start_background_presentation`
//! (the game-menu background start); both share the single presentation slot
//! with `start_presentation` because the engine shows one presentation at a
//! time (`docs/KNOWLEDGE.md:106`, Deney 1). The overlay ops record live
//! widget state: creation order/layer, owning presentation, position/size
//! snapshots, text/data, visibility, focus, container, animation target.
//! Closing a presentation (`presentation_set_duration 0`, a new
//! `start_presentation` / `start_background_presentation`, or elapsed
//! duration in `Vm::presentation_frame`) removes the overlays it owns and
//! retires their ids; setters on unknown/retired ids are refused, and
//! widget-specific ops check the creation kind.
//!
//! Rules the kit does not settle are marked "guess" in `ops.rs` and here:
//! - `start_background_presentation` shares the single slot (the kit only
//!   documents that it is for game menus and Native never calls it);
//! - non-zero duration expiry compares elapsed milliseconds with
//!   `duration * 10` (1/100 s unit is documented, auto-close timing is not);
//! - overlay paint order is creation order (`Overlay::layer`);
//! - `overlay_set_boundaries` allows every ranged widget and
//!   `overlay_set_mesh_rotation` every mesh-bearing widget.

use std::collections::BTreeSet;

use uw_sim::{
    op_classes, sim_only_ops, supported_ops, Arg, Op, Pos, PresentationTriggers, SimError, Vm,
};

mod common;
use common::{global, local, name, op, pos_reg};

const FAMILY: &[&str] = &[
    "start_presentation",
    "start_background_presentation",
    "presentation_set_duration",
    "is_presentation_active",
    "create_text_overlay",
    "create_mesh_overlay",
    "create_button_overlay",
    "create_image_button_overlay",
    "create_slider_overlay",
    "create_progress_overlay",
    "create_combo_button_overlay",
    "create_text_box_overlay",
    "create_check_box_overlay",
    "create_simple_text_box_overlay",
    "create_game_button_overlay",
    "create_in_game_button_overlay",
    "create_number_box_overlay",
    "create_listbox_overlay",
    "create_combo_label_overlay",
    "create_image_button_overlay_with_tableau_material",
    "create_mesh_overlay_with_tableau_material",
    "create_mesh_overlay_with_item_id",
    "overlay_set_text",
    "overlay_set_color",
    "overlay_set_alpha",
    "overlay_set_hilight_color",
    "overlay_set_hilight_alpha",
    "overlay_set_size",
    "overlay_set_position",
    "overlay_set_val",
    "overlay_set_boundaries",
    "overlay_set_area_size",
    "overlay_set_mesh_rotation",
    "overlay_add_item",
    "overlay_set_display",
    "overlay_set_tooltip",
    "overlay_set_container_overlay",
    "overlay_set_additional_render_height",
    "overlay_set_material",
    "overlay_obtain_focus",
    "overlay_get_position",
    "overlay_animate_to_color",
    "overlay_animate_to_alpha",
    "overlay_animate_to_highlight_color",
    "overlay_animate_to_highlight_alpha",
    "overlay_animate_to_size",
    "overlay_animate_to_position",
    "set_container_overlay",
    "show_object_details_overlay",
];

const V08_ADDED: &[&str] = &["is_presentation_active", "start_background_presentation"];

/// Accepted argument-count range per family op: the kit signature
/// (`kit-meta/easy/ops.json` `params`) plus the optional/Native forms the
/// anlam records document (`ops-02.json`).
const ARITIES: &[(&str, usize, usize)] = &[
    ("start_presentation", 1, 1),
    ("start_background_presentation", 1, 1),
    ("presentation_set_duration", 1, 1),
    ("is_presentation_active", 1, 1),
    ("create_text_overlay", 2, 3),
    ("create_mesh_overlay", 2, 2),
    ("create_button_overlay", 2, 3),
    ("create_image_button_overlay", 3, 3),
    ("create_slider_overlay", 3, 3),
    ("create_progress_overlay", 3, 3),
    ("create_combo_button_overlay", 1, 1),
    ("create_text_box_overlay", 1, 1),
    ("create_check_box_overlay", 1, 3),
    ("create_simple_text_box_overlay", 1, 1),
    ("create_game_button_overlay", 2, 3),
    ("create_in_game_button_overlay", 2, 3),
    ("create_number_box_overlay", 3, 3),
    ("create_listbox_overlay", 1, 3),
    ("create_combo_label_overlay", 1, 1),
    ("create_image_button_overlay_with_tableau_material", 4, 4),
    ("create_mesh_overlay_with_tableau_material", 4, 4),
    ("create_mesh_overlay_with_item_id", 2, 2),
    ("overlay_set_text", 2, 2),
    ("overlay_set_color", 2, 2),
    ("overlay_set_alpha", 2, 2),
    ("overlay_set_hilight_color", 2, 2),
    ("overlay_set_hilight_alpha", 2, 2),
    ("overlay_set_size", 2, 2),
    ("overlay_set_position", 2, 2),
    ("overlay_set_val", 2, 2),
    ("overlay_set_boundaries", 3, 3),
    ("overlay_set_area_size", 2, 2),
    ("overlay_set_mesh_rotation", 2, 2),
    ("overlay_add_item", 2, 2),
    ("overlay_set_display", 2, 2),
    ("overlay_set_tooltip", 2, 2),
    ("overlay_set_container_overlay", 2, 2),
    ("overlay_set_additional_render_height", 2, 2),
    ("overlay_set_material", 2, 2),
    ("overlay_obtain_focus", 1, 1),
    ("overlay_get_position", 2, 2),
    ("overlay_animate_to_color", 3, 3),
    ("overlay_animate_to_alpha", 3, 3),
    ("overlay_animate_to_highlight_color", 3, 3),
    ("overlay_animate_to_highlight_alpha", 3, 3),
    ("overlay_animate_to_size", 3, 3),
    ("overlay_animate_to_position", 3, 3),
    ("set_container_overlay", 1, 1),
    ("show_object_details_overlay", 1, 1),
];

fn i(v: i64) -> Arg {
    Arg::Int(v)
}

fn run_ok(vm: &mut Vm, ops: &[Op]) {
    assert!(vm.run_ops(ops).expect("ops run cleanly"), "the block completes: {ops:?}");
}

fn run1(vm: &mut Vm, o: Op) -> Result<bool, SimError> {
    vm.run_ops(&[o])
}

fn store_s(vm: &mut Vm, reg: &str, text: &str) {
    run_ok(
        vm,
        &[op("str_store_string", vec![name(reg), Arg::Text(format!("@{text}"))])],
    );
}

fn mk(op_name: &str, args: Vec<Arg>) -> Op {
    op(op_name, args)
}

/// The exact `BadArity.expected` `require_arity` / `require_arity_range`
/// produce when too few / too many arguments are passed.
fn expected_bad_arity(arity_too_small: bool, min: usize, max: usize) -> &'static str {
    if min == max {
        return match min {
            1 => "1",
            2 => "2",
            3 => "3",
            _ => "exact",
        };
    }
    if arity_too_small {
        match min {
            1 => ">=1",
            2 => ">=2",
            3 => ">=3",
            4 => ">=4",
            _ => ">=N",
        }
    } else {
        match (min, max) {
            (1, 2) => "1..=2",
            (1, 3) => "1..=3",
            (2, 3) => "2..=3",
            (2, 4) => "2..=4",
            (3, 4) => "3..=4",
            (4, 5) => "4..=5",
            _ => "range",
        }
    }
}

fn driver_args(op_name: &str) -> Vec<Arg> {
    match op_name {
        "start_presentation" => vec![i(7)],
        "start_background_presentation" => vec![i(8)],
        "presentation_set_duration" => vec![i(10)],
        "is_presentation_active" => vec![i(7)],
        "create_text_overlay" => vec![global("made"), name("s1"), i(16)],
        "create_mesh_overlay" => vec![global("made"), i(41)],
        "create_button_overlay" => vec![global("made"), name("s1"), i(0)],
        "create_image_button_overlay" => vec![global("made"), i(41), i(42)],
        "create_slider_overlay" => vec![global("made"), i(0), i(100)],
        "create_progress_overlay" => vec![global("made"), i(0), i(100)],
        "create_combo_button_overlay" => vec![global("made")],
        "create_text_box_overlay" => vec![global("made")],
        "create_check_box_overlay" => vec![global("made"), i(55), i(56)],
        "create_simple_text_box_overlay" => vec![global("made")],
        "create_game_button_overlay" => vec![global("made"), name("s1"), i(0)],
        "create_in_game_button_overlay" => vec![global("made"), name("s1")],
        "create_number_box_overlay" => vec![global("made"), i(1), i(10)],
        "create_listbox_overlay" => vec![global("made"), name("s1"), i(0)],
        "create_combo_label_overlay" => vec![global("made")],
        "create_image_button_overlay_with_tableau_material" => vec![global("made"), i(41), i(9), i(3)],
        "create_mesh_overlay_with_tableau_material" => vec![global("made"), i(41), i(9), i(3)],
        "create_mesh_overlay_with_item_id" => vec![global("made"), i(77)],
        "overlay_set_text" => vec![global("ov_text"), name("s1")],
        "overlay_set_color" => vec![global("ov_text"), i(0x112233)],
        "overlay_set_alpha" => vec![global("ov_text"), i(128)],
        "overlay_set_hilight_color" => vec![global("ov_text"), i(0x445566)],
        "overlay_set_hilight_alpha" => vec![global("ov_text"), i(64)],
        "overlay_set_size" => vec![global("ov_text"), pos_reg(1)],
        "overlay_set_position" => vec![global("ov_text"), pos_reg(1)],
        "overlay_set_val" => vec![global("ov_slider"), i(42)],
        "overlay_set_boundaries" => vec![global("ov_slider"), i(0), i(10)],
        "overlay_set_area_size" => vec![global("ov_text"), pos_reg(1)],
        "overlay_set_mesh_rotation" => vec![global("ov_mesh"), pos_reg(1)],
        "overlay_add_item" => vec![global("ov_combo"), name("s1")],
        "overlay_set_display" => vec![global("ov_text"), i(0)],
        "overlay_set_tooltip" => vec![global("ov_text"), name("s1")],
        "overlay_set_container_overlay" => vec![global("ov_combo"), global("ov_mesh")],
        "overlay_set_additional_render_height" => vec![global("ov_text"), i(5)],
        "overlay_set_material" => vec![global("ov_text"), name("s1")],
        "overlay_obtain_focus" => vec![global("ov_tb")],
        "overlay_get_position" => vec![pos_reg(60), global("ov_text")],
        "overlay_animate_to_color" => vec![global("ov_text"), i(250), i(0xFFFFFF)],
        "overlay_animate_to_alpha" => vec![global("ov_text"), i(250), i(0xFF)],
        "overlay_animate_to_highlight_color" => vec![global("ov_text"), i(250), i(0xFFFFFF)],
        "overlay_animate_to_highlight_alpha" => vec![global("ov_text"), i(250), i(0)],
        "overlay_animate_to_size" => vec![global("ov_text"), i(250), pos_reg(1)],
        "overlay_animate_to_position" => vec![global("ov_text"), i(250), pos_reg(1)],
        "set_container_overlay" => vec![global("ov_mesh")],
        "show_object_details_overlay" => vec![i(1)],
        other => panic!("no driver row for {other}"),
    }
}

/// A Vm with every widget kind a family setter can address, owned by the
/// active presentation 7 (duration 100 cs). Driver rows for presentation
/// controls run last so the owned overlays stay live for the setters.
fn driver_vm() -> Vm {
    let mut vm = Vm::new();
    store_s(&mut vm, "s1", "Label");
    vm.positions[1] = Pos { x_um: 1_000, y_um: 2_000, z_um: 0, rot_z_deg: 0 };
    // Base widgets are minted before any presentation (owner None) so they
    // stay live when the presentation-slot rows open/replace/close the slot.
    run_ok(
        &mut vm,
        &[
            mk("create_text_overlay", vec![global("ov_text"), name("s1"), i(7)]),
            mk("create_mesh_overlay", vec![global("ov_mesh"), i(41)]),
            mk("create_button_overlay", vec![global("ov_button"), name("s1")]),
            mk("create_slider_overlay", vec![global("ov_slider"), i(0), i(100)]),
            mk("create_progress_overlay", vec![global("ov_progress"), i(0), i(100)]),
            mk("create_combo_button_overlay", vec![global("ov_combo")]),
            mk("create_combo_label_overlay", vec![global("ov_label")]),
            mk("create_listbox_overlay", vec![global("ov_list"), name("s1"), i(0)]),
            mk("create_number_box_overlay", vec![global("ov_num"), i(1), i(10)]),
            mk("create_check_box_overlay", vec![global("ov_check"), i(55), i(56)]),
            mk("create_text_box_overlay", vec![global("ov_tb")]),
            mk("create_simple_text_box_overlay", vec![global("ov_stb")]),
            mk("create_image_button_overlay", vec![global("ov_imgbtn"), i(41), i(42)]),
            mk(
                "create_mesh_overlay_with_tableau_material",
                vec![global("ov_tab"), i(41), i(9), i(3)],
            ),
            mk("start_presentation", vec![i(7)]),
            mk("presentation_set_duration", vec![i(100)]),
        ],
    );
    vm
}

// ---- creation: snapshot, layer/order, destination forms, bounds ----------------------

#[test]
fn creation_ops_snapshot_their_arguments_into_layer_ordered_records() {
    let mut vm = Vm::new();
    store_s(&mut vm, "s1", "Hello");
    vm.positions[1] = Pos { x_um: 3_000_000, y_um: 4_000_000, z_um: 5_000_000, rot_z_deg: 90 };
    let mut next = 1i64;
    let mut created = |vm: &mut Vm, op_name: &str, args: Vec<Arg>| -> i64 {
        run_ok(vm, &[mk(op_name, args)]);
        let id = vm.global("id");
        assert_eq!(id, next, "{op_name} mints the next sequential id");
        assert_eq!(vm.overlays[&id].layer, id, "{op_name}: creation order is the layer");
        assert_eq!(vm.overlays[&id].presentation, None, "{op_name}: no active presentation");
        assert_eq!(vm.overlays[&id].container, -1, "{op_name}: no container yet");
        assert!(vm.overlays[&id].display, "{op_name}: created overlays start shown");
        next += 1;
        id
    };
    let id = created(&mut vm, "create_text_overlay", vec![global("id"), name("s1"), i(16)]);
    let rec = &vm.overlays[&id];
    assert_eq!((rec.kind.as_str(), rec.text.as_str(), rec.flags), ("text", "Hello", 16));
    let id = created(&mut vm, "create_mesh_overlay", vec![global("id"), i(41)]);
    assert_eq!((vm.overlays[&id].kind.as_str(), vm.overlays[&id].mesh, vm.overlays[&id].mesh2), ("mesh", 41, 0));
    let id = created(&mut vm, "create_button_overlay", vec![global("id"), name("s1")]);
    assert_eq!((vm.overlays[&id].kind.as_str(), vm.overlays[&id].text.as_str(), vm.overlays[&id].flags), ("button", "Hello", 0));
    let id = created(&mut vm, "create_image_button_overlay", vec![global("id"), i(41), i(42)]);
    assert_eq!((vm.overlays[&id].kind.as_str(), vm.overlays[&id].mesh, vm.overlays[&id].mesh2), ("image_button", 41, 42));
    let id = created(&mut vm, "create_slider_overlay", vec![global("id"), i(-5), i(100)]);
    assert_eq!((vm.overlays[&id].kind.as_str(), vm.overlays[&id].value, vm.overlays[&id].value2), ("slider", -5, 100));
    let id = created(&mut vm, "create_progress_overlay", vec![global("id"), i(5), i(5)]);
    assert_eq!((vm.overlays[&id].kind.as_str(), vm.overlays[&id].value, vm.overlays[&id].value2), ("progress", 5, 5));
    let id = created(&mut vm, "create_combo_button_overlay", vec![global("id")]);
    assert_eq!(vm.overlays[&id].kind, "combo_button");
    let id = created(&mut vm, "create_text_box_overlay", vec![global("id")]);
    assert_eq!(vm.overlays[&id].kind, "text_box");
    let id = created(&mut vm, "create_check_box_overlay", vec![global("id"), i(55), i(56)]);
    assert_eq!((vm.overlays[&id].kind.as_str(), vm.overlays[&id].mesh, vm.overlays[&id].mesh2), ("check_box", 55, 56));
    let id = created(&mut vm, "create_simple_text_box_overlay", vec![global("id")]);
    assert_eq!(vm.overlays[&id].kind, "simple_text_box");
    let id = created(&mut vm, "create_game_button_overlay", vec![global("id"), name("s1"), i(3)]);
    assert_eq!((vm.overlays[&id].kind.as_str(), vm.overlays[&id].text.as_str(), vm.overlays[&id].flags), ("game_button", "Hello", 3));
    let id = created(&mut vm, "create_in_game_button_overlay", vec![global("id"), name("s1")]);
    assert_eq!((vm.overlays[&id].kind.as_str(), vm.overlays[&id].text.as_str(), vm.overlays[&id].flags), ("in_game_button", "Hello", 0));
    let id = created(&mut vm, "create_number_box_overlay", vec![global("id"), i(1), i(10)]);
    assert_eq!((vm.overlays[&id].kind.as_str(), vm.overlays[&id].value, vm.overlays[&id].value2), ("number_box", 1, 10));
    let id = created(&mut vm, "create_listbox_overlay", vec![global("id"), name("s1"), i(0)]);
    assert_eq!((vm.overlays[&id].kind.as_str(), vm.overlays[&id].text.as_str(), vm.overlays[&id].flags), ("listbox", "Hello", 0));
    let id = created(&mut vm, "create_combo_label_overlay", vec![global("id")]);
    assert_eq!(vm.overlays[&id].kind, "combo_label");
    let id = created(&mut vm, "create_image_button_overlay_with_tableau_material", vec![global("id"), i(41), i(9), i(3)]);
    assert_eq!((vm.overlays[&id].kind.as_str(), vm.overlays[&id].mesh, vm.overlays[&id].mesh2, vm.overlays[&id].value), ("image_button_with_tableau_material", 41, 9, 3));
    let id = created(&mut vm, "create_mesh_overlay_with_tableau_material", vec![global("id"), i(41), i(9), i(3)]);
    assert_eq!((vm.overlays[&id].kind.as_str(), vm.overlays[&id].mesh, vm.overlays[&id].mesh2, vm.overlays[&id].value), ("mesh_with_tableau_material", 41, 9, 3));
    let id = created(&mut vm, "create_mesh_overlay_with_item_id", vec![global("id"), i(77)]);
    assert_eq!((vm.overlays[&id].kind.as_str(), vm.overlays[&id].mesh), ("mesh_with_item_id", 77));
    // Header-only forms of checkbox/listbox and the partial checkbox form.
    let id = created(&mut vm, "create_check_box_overlay", vec![global("id")]);
    assert_eq!((vm.overlays[&id].mesh, vm.overlays[&id].mesh2), (0, 0));
    let id = created(&mut vm, "create_listbox_overlay", vec![global("id")]);
    assert_eq!((vm.overlays[&id].text.as_str(), vm.overlays[&id].flags), ("", 0));
    // Destination forms: frame-local, reg0, and named regN.
    assert_eq!(next, 21, "20 overlays minted so far");
    let local_id = next;
    let reg0_id = next + 1;
    let reg5_id = next + 2;
    run_ok(
        &mut vm,
        &[
            mk("create_combo_button_overlay", vec![local("ov")]),
            mk("assign", vec![global("from_local"), local("ov")]),
            mk("create_button_overlay", vec![Arg::Reg(0), name("s1")]),
            mk("create_combo_button_overlay", vec![name("reg5")]),
            mk("create_progress_overlay", vec![global("id"), i(0), i(10)]),
        ],
    );
    assert_eq!(vm.global("from_local"), local_id, "local destination");
    assert_eq!(vm.regs[0], reg0_id, "reg0 destination");
    assert_eq!(vm.regs[5], reg5_id, "reg5 named destination");
    assert_eq!(vm.global("id"), reg5_id + 1);
    // Ids are retired, never reused, and every live overlay is in layer order.
    let order: Vec<i64> = vm.overlays_in_layer_order().iter().map(|o| o.layer).collect();
    let mut sorted = order.clone();
    sorted.sort_unstable();
    assert_eq!(order, sorted);
    assert_eq!(order.len(), vm.overlays.len());
}

#[test]
fn creation_errors_leave_no_record_and_consume_no_id() {
    let mut vm = Vm::new();
    store_s(&mut vm, "s1", "Hello");
    for (op_name, args) in [
        ("create_text_overlay", vec![i(5), name("s1")]),
        ("create_text_overlay", vec![Arg::Text("@dst".into()), name("s1")]),
        ("create_check_box_overlay", vec![i(0)]),
        ("create_mesh_overlay", vec![name("not_a_reg"), i(1)]),
    ] {
        let args_for_op = args.clone();
        assert!(
            matches!(run1(&mut vm, mk(op_name, args_for_op)), Err(SimError::BadTarget { ref op, .. }) if op == op_name),
            "{op_name} refuses a non-writable destination"
        );
        assert!(vm.overlays.is_empty(), "{op_name}: failed creation stores no overlay");
        assert_eq!(vm.next_overlay_id, 1, "{op_name}: failed creation consumes no id");
    }
    // reg128 is refused by the shared operand check before any creation runs.
    assert_eq!(
        run1(&mut vm, mk("create_mesh_overlay", vec![Arg::Reg(128), i(1)])),
        Err(SimError::BadTarget { op: "create_mesh_overlay".into(), arg: "reg128".into() })
    );
    assert!(vm.overlays.is_empty() && vm.next_overlay_id == 1);
    // Ranged widgets refuse max < min.
    for op_name in ["create_slider_overlay", "create_progress_overlay", "create_number_box_overlay"] {
        assert_eq!(
            run1(&mut vm, mk(op_name, vec![global("o"), i(10), i(9)])),
            Err(SimError::InvalidValue { op: op_name.into(), arg: "max_value", value: 9 }),
            "{op_name} refuses an inverted range"
        );
        assert!(vm.overlays.is_empty(), "{op_name}: inverted range stores nothing");
    }
    // A refused setter does not create a phantom record either.
    assert_eq!(
        run1(&mut vm, mk("overlay_set_text", vec![i(99), name("s1")])),
        Err(SimError::InvalidOverlay { op: "overlay_set_text".into(), id: 99 })
    );
    assert!(vm.overlays.is_empty());
    // After all refusals the first valid creation still gets id 1.
    run_ok(&mut vm, &[mk("create_text_overlay", vec![global("o"), name("s1")])]);
    assert_eq!(vm.global("o"), 1);
}

// ---- setters: normal / boundary / kind & id errors -----------------------------------

#[test]
fn text_color_and_alpha_setters_follow_kit_ranges() {
    let mut vm = driver_vm();
    store_s(&mut vm, "s2", "World");
    let text = vm.global("ov_text");
    let mesh = vm.global("ov_mesh");

    run_ok(&mut vm, &[mk("overlay_set_text", vec![global("ov_text"), name("s2")])]);
    assert_eq!(vm.overlay(text).unwrap().text, "World");
    run_ok(&mut vm, &[mk("overlay_set_text", vec![global("ov_text"), Arg::Text("@".into())])]);
    assert_eq!(vm.overlay(text).unwrap().text, "", "empty quick string clears the text");
    assert_eq!(
        run1(&mut vm, mk("overlay_set_text", vec![global("ov_text"), name("s1")])),
        Ok(true)
    );
    assert_eq!(
        run1(&mut vm, mk("overlay_set_text", vec![global("ov_mesh"), name("s1")])),
        Err(SimError::OverlayKindMismatch {
            op: "overlay_set_text".into(),
            id: mesh,
            kind: "mesh".into(),
            expected: "a text-bearing overlay",
        })
    );
    assert_eq!(
        run1(&mut vm, mk("overlay_set_text", vec![i(999), name("s1")])),
        Err(SimError::InvalidOverlay { op: "overlay_set_text".into(), id: 999 })
    );

    // Colors are stored verbatim; Native passes both 0xRRGGBB and 0xFFFFFFFF.
    run_ok(
        &mut vm,
        &[
            mk("overlay_set_color", vec![global("ov_text"), i(0x112233)]),
            mk("overlay_set_hilight_color", vec![global("ov_text"), i(0x445566)]),
        ],
    );
    assert_eq!(
        (vm.overlay(text).unwrap().color, vm.overlay(text).unwrap().hilight_color),
        (0x112233, 0x445566)
    );
    run_ok(
        &mut vm,
        &[
            mk("overlay_set_color", vec![global("ov_text"), i(0xFFFF_FFFF)]),
            mk("overlay_set_hilight_color", vec![global("ov_text"), i(0)]),
        ],
    );
    assert_eq!(
        (vm.overlay(text).unwrap().color, vm.overlay(text).unwrap().hilight_color),
        (0xFFFF_FFFF, 0)
    );
    assert_eq!(
        run1(&mut vm, mk("overlay_set_color", vec![i(999), i(0)])),
        Err(SimError::InvalidOverlay { op: "overlay_set_color".into(), id: 999 })
    );
    assert_eq!(
        run1(&mut vm, mk("overlay_set_hilight_color", vec![i(999), i(0)])),
        Err(SimError::InvalidOverlay { op: "overlay_set_hilight_color".into(), id: 999 })
    );

    // Alpha is a byte: 0 and 255 are the boundaries, 256 / -1 are refused.
    for (op_name, field) in [
        ("overlay_set_alpha", "alpha"),
        ("overlay_set_hilight_alpha", "hilight_alpha"),
    ] {
        for (v, expected) in [(0, 0), (255, 255), (128, 128)] {
            run_ok(&mut vm, &[mk(op_name, vec![global("ov_text"), i(v)])]);
            let rec = vm.overlay(text).unwrap();
            let got = if field == "alpha" { rec.alpha } else { rec.hilight_alpha };
            assert_eq!(got, expected, "{op_name} stores {v}");
        }
        for bad in [256, -1] {
            assert_eq!(
                run1(&mut vm, mk(op_name, vec![global("ov_text"), i(bad)])),
                Err(SimError::InvalidValue { op: op_name.into(), arg: "alpha", value: bad }),
                "{op_name} refuses alpha {bad}"
            );
        }
        assert_eq!(
            run1(&mut vm, mk(op_name, vec![i(999), i(10)])),
            Err(SimError::InvalidOverlay { op: op_name.into(), id: 999 }),
            "{op_name} refuses an unknown overlay"
        );
    }
}

#[test]
fn geometry_position_and_container_ops_snapshot_registers() {
    let mut vm = driver_vm();
    let text = vm.global("ov_text");
    let mesh = vm.global("ov_mesh");
    let combo = vm.global("ov_combo");
    let pos = Pos { x_um: 7_000, y_um: 8_000, z_um: 9_000, rot_z_deg: 45 };
    vm.positions[1] = pos;

    run_ok(
        &mut vm,
        &[
            mk("overlay_set_position", vec![global("ov_text"), pos_reg(1)]),
            mk("overlay_set_size", vec![global("ov_text"), pos_reg(1)]),
            mk("overlay_set_area_size", vec![global("ov_text"), pos_reg(1)]),
            mk("overlay_set_mesh_rotation", vec![global("ov_mesh"), pos_reg(1)]),
        ],
    );
    {
        let rec = vm.overlay(text).unwrap();
        assert_eq!((rec.position, rec.size, rec.area_size), (pos, pos, pos));
        assert_eq!(vm.overlay(mesh).unwrap().mesh_rotation, pos);
        assert_eq!(vm.overlay(mesh).unwrap().position, Pos::default());
    }
    // Snapshots do not follow later position-register edits.
    vm.positions[1] = Pos { x_um: 1, y_um: 2, z_um: 3, rot_z_deg: 4 };
    run_ok(&mut vm, &[mk("overlay_get_position", vec![pos_reg(2), global("ov_text")])]);
    assert_eq!(vm.positions[2], pos);
    assert_eq!(vm.overlay(text).unwrap().position, pos);
    // Boundary: the zero position writes zeroes.
    run_ok(&mut vm, &[mk("overlay_set_position", vec![global("ov_text"), i(100)])]);
    assert_eq!(vm.overlay(text).unwrap().position, Pos::default());
    // Error paths: unknown overlay, wrong widget kind, bad position argument.
    for op_name in ["overlay_set_position", "overlay_set_size", "overlay_set_area_size"] {
        assert_eq!(
            run1(&mut vm, mk(op_name, vec![i(999), pos_reg(1)])),
            Err(SimError::InvalidOverlay { op: op_name.into(), id: 999 })
        );
        assert!(matches!(
            run1(&mut vm, mk(op_name, vec![global("ov_text"), Arg::Name("s1".into())])),
            Err(SimError::BadTarget { ref op, .. }) if op == op_name
        ));
    }
    assert_eq!(
        run1(&mut vm, mk("overlay_set_mesh_rotation", vec![global("ov_text"), pos_reg(1)])),
        Err(SimError::OverlayKindMismatch {
            op: "overlay_set_mesh_rotation".into(),
            id: text,
            kind: "text".into(),
            expected: "a mesh overlay",
        })
    );
    assert_eq!(
        run1(&mut vm, mk("overlay_set_mesh_rotation", vec![i(999), pos_reg(1)])),
        Err(SimError::InvalidOverlay { op: "overlay_set_mesh_rotation".into(), id: 999 })
    );
    assert_eq!(
        run1(&mut vm, mk("overlay_get_position", vec![pos_reg(2), i(999)])),
        Err(SimError::InvalidOverlay { op: "overlay_get_position".into(), id: 999 })
    );
    assert!(matches!(
        run1(&mut vm, mk("overlay_get_position", vec![Arg::Text("@dst".into()), global("ov_text")])),
        Err(SimError::BadTarget { ref op, .. }) if op == "overlay_get_position"
    ));

    // Container ops: -1 resets, self-parenting and unknown ids are refused.
    run_ok(&mut vm, &[mk("overlay_set_container_overlay", vec![global("ov_combo"), global("ov_mesh")])]);
    assert_eq!(vm.overlay(combo).unwrap().container, mesh);
    run_ok(&mut vm, &[mk("overlay_set_container_overlay", vec![global("ov_combo"), i(-1)])]);
    assert_eq!(vm.overlay(combo).unwrap().container, -1);
    assert_eq!(
        run1(&mut vm, mk("overlay_set_container_overlay", vec![global("ov_combo"), global("ov_combo")])),
        Err(SimError::InvalidValue {
            op: "overlay_set_container_overlay".into(),
            arg: "container_overlay_id",
            value: combo,
        })
    );
    assert_eq!(
        run1(&mut vm, mk("overlay_set_container_overlay", vec![i(999), global("ov_mesh")])),
        Err(SimError::InvalidOverlay { op: "overlay_set_container_overlay".into(), id: 999 })
    );
    assert_eq!(
        run1(&mut vm, mk("overlay_set_container_overlay", vec![global("ov_combo"), i(999)])),
        Err(SimError::InvalidOverlay { op: "overlay_set_container_overlay".into(), id: 999 })
    );
    // Global container for newly minted overlays.
    run_ok(&mut vm, &[mk("set_container_overlay", vec![global("ov_mesh")])]);
    assert_eq!(vm.container_overlay, mesh);
    run_ok(&mut vm, &[mk("create_combo_button_overlay", vec![global("child")])]);
    let child = vm.global("child");
    assert_eq!(vm.overlay(child).unwrap().container, mesh, "minted inside the active container");
    run_ok(&mut vm, &[mk("set_container_overlay", vec![i(-1)])]);
    assert_eq!(vm.container_overlay, -1);
    run_ok(&mut vm, &[mk("create_combo_button_overlay", vec![global("child2")])]);
    assert_eq!(vm.overlay(vm.global("child2")).unwrap().container, -1);
    for bad in [-2, 999] {
        assert_eq!(
            run1(&mut vm, mk("set_container_overlay", vec![i(bad)])),
            Err(SimError::InvalidOverlay { op: "set_container_overlay".into(), id: bad })
        );
        assert_eq!(vm.container_overlay, -1, "refused container leaves the prior value");
    }
}

#[test]
fn value_range_item_focus_visibility_and_misc_setters_check_kinds() {
    let mut vm = driver_vm();
    store_s(&mut vm, "s2", "Tip");
    let text = vm.global("ov_text");
    let slider = vm.global("ov_slider");

    // set_val accepts every value-bearing widget, refuses text.
    for (ov, value) in [
        ("ov_slider", 42),
        ("ov_progress", 50),
        ("ov_combo", 1),
        ("ov_label", 0),
        ("ov_list", 2),
        ("ov_num", 7),
        ("ov_check", 1),
    ] {
        run_ok(&mut vm, &[mk("overlay_set_val", vec![global(ov), i(value)])]);
        assert_eq!(vm.overlay(vm.global(ov)).unwrap().value, value, "overlay_set_val on {ov}");
    }
    assert_eq!(
        run1(&mut vm, mk("overlay_set_val", vec![global("ov_text"), i(1)])),
        Err(SimError::OverlayKindMismatch {
            op: "overlay_set_val".into(),
            id: text,
            kind: "text".into(),
            expected: "a value-bearing overlay",
        })
    );
    assert_eq!(
        run1(&mut vm, mk("overlay_set_val", vec![i(999), i(1)])),
        Err(SimError::InvalidOverlay { op: "overlay_set_val".into(), id: 999 })
    );

    // Boundaries: min == max is allowed, max < min is refused; text has no range.
    run_ok(&mut vm, &[mk("overlay_set_boundaries", vec![global("ov_slider"), i(5), i(5)])]);
    assert_eq!(vm.overlay(slider).unwrap().boundaries, (5, 5));
    run_ok(&mut vm, &[mk("overlay_set_boundaries", vec![global("ov_slider"), i(0), i(10)])]);
    assert_eq!(vm.overlay(slider).unwrap().boundaries, (0, 10));
    assert_eq!(
        run1(&mut vm, mk("overlay_set_boundaries", vec![global("ov_slider"), i(11), i(10)])),
        Err(SimError::InvalidValue { op: "overlay_set_boundaries".into(), arg: "max_value", value: 10 })
    );
    assert_eq!(vm.overlay(slider).unwrap().boundaries, (0, 10), "refused bounds leave 0..10");
    assert_eq!(
        run1(&mut vm, mk("overlay_set_boundaries", vec![global("ov_text"), i(0), i(1)])),
        Err(SimError::OverlayKindMismatch {
            op: "overlay_set_boundaries".into(),
            id: text,
            kind: "text".into(),
            expected: "a ranged overlay",
        })
    );
    assert_eq!(
        run1(&mut vm, mk("overlay_set_boundaries", vec![i(999), i(0), i(1)])),
        Err(SimError::InvalidOverlay { op: "overlay_set_boundaries".into(), id: 999 })
    );

    // Items: combo button/label and listbox collect them in call order.
    run_ok(
        &mut vm,
        &[
            mk("overlay_add_item", vec![global("ov_combo"), name("s2")]),
            mk("overlay_add_item", vec![global("ov_combo"), name("s1")]),
            mk("overlay_add_item", vec![global("ov_label"), name("s1")]),
            mk("overlay_add_item", vec![global("ov_list"), name("s2")]),
        ],
    );
    assert_eq!(vm.overlay(vm.global("ov_combo")).unwrap().items, vec!["Tip".to_owned(), "Label".to_owned()]);
    assert_eq!(vm.overlay(vm.global("ov_label")).unwrap().items, vec!["Label".to_owned()]);
    assert_eq!(vm.overlay(vm.global("ov_list")).unwrap().items, vec!["Tip".to_owned()]);
    assert_eq!(
        run1(&mut vm, mk("overlay_add_item", vec![global("ov_slider"), name("s1")])),
        Err(SimError::OverlayKindMismatch {
            op: "overlay_add_item".into(),
            id: slider,
            kind: "slider".into(),
            expected: "a combo or list overlay",
        })
    );
    assert_eq!(
        run1(&mut vm, mk("overlay_add_item", vec![i(999), name("s1")])),
        Err(SimError::InvalidOverlay { op: "overlay_add_item".into(), id: 999 })
    );

    // Display: 0/1 only; visible_overlays reflects the current state.
    run_ok(&mut vm, &[mk("overlay_set_display", vec![global("ov_text"), i(0)])]);
    assert!(!vm.overlay(text).unwrap().display);
    assert!(!vm.visible_overlays().iter().any(|o| o.layer == text), "hidden overlay is not visible");
    run_ok(&mut vm, &[mk("overlay_set_display", vec![global("ov_text"), i(1)])]);
    assert!(vm.overlay(text).unwrap().display);
    assert!(vm.visible_overlays().iter().any(|o| o.layer == text));
    for bad in [2, -1] {
        assert_eq!(
            run1(&mut vm, mk("overlay_set_display", vec![global("ov_text"), i(bad)])),
            Err(SimError::InvalidValue { op: "overlay_set_display".into(), arg: "display", value: bad })
        );
    }
    assert_eq!(
        run1(&mut vm, mk("overlay_set_display", vec![i(999), i(1)])),
        Err(SimError::InvalidOverlay { op: "overlay_set_display".into(), id: 999 })
    );

    // Tooltip, render height, material: any live overlay; snapshots at call time.
    run_ok(
        &mut vm,
        &[
            mk("overlay_set_tooltip", vec![global("ov_text"), name("s2")]),
            mk("overlay_set_additional_render_height", vec![global("ov_text"), i(-4)]),
            mk("overlay_set_material", vec![global("ov_text"), name("s2")]),
        ],
    );
    {
        let rec = vm.overlay(text).unwrap();
        assert_eq!(rec.tooltip, "Tip");
        assert_eq!(rec.additional_render_height, -4);
        assert_eq!(rec.material, "Tip");
    }
    for op_name in ["overlay_set_tooltip", "overlay_set_material"] {
        assert_eq!(
            run1(&mut vm, mk(op_name, vec![i(999), name("s2")])),
            Err(SimError::InvalidOverlay { op: op_name.into(), id: 999 })
        );
    }
    assert_eq!(
        run1(&mut vm, mk("overlay_set_additional_render_height", vec![i(999), i(1)])),
        Err(SimError::InvalidOverlay { op: "overlay_set_additional_render_height".into(), id: 999 })
    );

    // Focus: text boxes only, and focusing one moves focus off the other.
    run_ok(&mut vm, &[mk("overlay_obtain_focus", vec![global("ov_tb")])]);
    let tb = vm.global("ov_tb");
    let stb = vm.global("ov_stb");
    assert!(vm.overlay(tb).unwrap().focus);
    assert!(!vm.overlay(stb).unwrap().focus);
    run_ok(&mut vm, &[mk("overlay_obtain_focus", vec![global("ov_stb")])]);
    assert!(!vm.overlay(tb).unwrap().focus, "focus moved to the second text box");
    assert!(vm.overlay(stb).unwrap().focus);
    assert_eq!(
        run1(&mut vm, mk("overlay_obtain_focus", vec![global("ov_mesh")])),
        Err(SimError::OverlayKindMismatch {
            op: "overlay_obtain_focus".into(),
            id: vm.global("ov_mesh"),
            kind: "mesh".into(),
            expected: "a text box overlay",
        })
    );
    assert_eq!(
        run1(&mut vm, mk("overlay_obtain_focus", vec![i(999)])),
        Err(SimError::InvalidOverlay { op: "overlay_obtain_focus".into(), id: 999 })
    );

    // Object details overlay: 0 hide, 1 show, anything else refused.
    run_ok(&mut vm, &[mk("show_object_details_overlay", vec![i(1)])]);
    assert!(vm.object_details_visible);
    run_ok(&mut vm, &[mk("show_object_details_overlay", vec![i(0)])]);
    assert!(!vm.object_details_visible);
    for bad in [2, -1] {
        assert_eq!(
            run1(&mut vm, mk("show_object_details_overlay", vec![i(bad)])),
            Err(SimError::InvalidValue { op: "show_object_details_overlay".into(), arg: "value", value: bad })
        );
    }
}

#[test]
fn animation_ops_record_targets_durations_and_alpha_ranges() {
    let mut vm = driver_vm();
    let text = vm.global("ov_text");
    vm.positions[1] = Pos { x_um: 5_000, y_um: 6_000, z_um: 0, rot_z_deg: 0 };

    // Color animations accept any RGB word (0xFFFFFFFF occurs in Native).
    for (op_name, what) in [
        ("overlay_animate_to_color", "color"),
        ("overlay_animate_to_highlight_color", "highlight_color"),
    ] {
        run_ok(&mut vm, &[mk(op_name, vec![global("ov_text"), i(250), i(0xFFFFFF)])]);
        assert_eq!(vm.overlay(text).unwrap().animate, Some((what.to_owned(), 250, 0xFFFFFF, 0)));
        run_ok(&mut vm, &[mk(op_name, vec![global("ov_text"), i(0), i(0)])]);
        assert_eq!(vm.overlay(text).unwrap().animate, Some((what.to_owned(), 0, 0, 0)));
        assert_eq!(
            run1(&mut vm, mk(op_name, vec![global("ov_text"), i(-1), i(0)])),
            Err(SimError::InvalidValue { op: op_name.into(), arg: "duration", value: -1 })
        );
        assert_eq!(
            run1(&mut vm, mk(op_name, vec![i(999), i(10), i(0)])),
            Err(SimError::InvalidOverlay { op: op_name.into(), id: 999 })
        );
    }
    // Alpha animations: 0..=255 target, non-negative duration.
    for (op_name, what) in [
        ("overlay_animate_to_alpha", "alpha"),
        ("overlay_animate_to_highlight_alpha", "highlight_alpha"),
    ] {
        for alpha in [0, 255, 128] {
            run_ok(&mut vm, &[mk(op_name, vec![global("ov_text"), i(1000), i(alpha)])]);
            assert_eq!(vm.overlay(text).unwrap().animate, Some((what.to_owned(), 1000, alpha, 0)));
        }
        assert_eq!(
            run1(&mut vm, mk(op_name, vec![global("ov_text"), i(10), i(256)])),
            Err(SimError::InvalidValue { op: op_name.into(), arg: "alpha", value: 256 })
        );
        assert_eq!(
            run1(&mut vm, mk(op_name, vec![global("ov_text"), i(-2), i(0)])),
            Err(SimError::InvalidValue { op: op_name.into(), arg: "duration", value: -2 })
        );
        assert_eq!(
            run1(&mut vm, mk(op_name, vec![i(999), i(10), i(0)])),
            Err(SimError::InvalidOverlay { op: op_name.into(), id: 999 })
        );
    }
    // Position/size animations snapshot the position register's x/y.
    for (op_name, what) in [
        ("overlay_animate_to_size", "size"),
        ("overlay_animate_to_position", "position"),
    ] {
        run_ok(&mut vm, &[mk(op_name, vec![global("ov_text"), i(500), pos_reg(1)])]);
        assert_eq!(vm.overlay(text).unwrap().animate, Some((what.to_owned(), 500, 5_000, 6_000)));
        run_ok(&mut vm, &[mk(op_name, vec![global("ov_text"), i(0), pos_reg(0)])]);
        assert_eq!(vm.overlay(text).unwrap().animate, Some((what.to_owned(), 0, 0, 0)));
        assert_eq!(
            run1(&mut vm, mk(op_name, vec![global("ov_text"), i(-1), pos_reg(1)])),
            Err(SimError::InvalidValue { op: op_name.into(), arg: "duration", value: -1 })
        );
        assert!(matches!(
            run1(&mut vm, mk(op_name, vec![global("ov_text"), i(1), Arg::Text("@p".into())])),
            Err(SimError::BadTarget { ref op, .. }) if op == op_name
        ));
        assert_eq!(
            run1(&mut vm, mk(op_name, vec![i(999), i(1), pos_reg(1)])),
            Err(SimError::InvalidOverlay { op: op_name.into(), id: 999 })
        );
    }
}

// ---- presentation slot, guard flags, triggers, closing & read API --------------------

#[test]
fn presentation_slot_guard_flags_and_background_start() {
    let mut vm = Vm::new();
    let a = vm.resolve_name("prsnt_a");
    let b = vm.resolve_name("prsnt_b");
    run_ok(
        &mut vm,
        &[
            mk("start_presentation", vec![i(a)]),
            mk("presentation_set_duration", vec![i(250)]),
        ],
    );
    assert_eq!(vm.current_presentation, Some(a));
    assert_eq!(vm.presentation_duration, 250);
    assert!(!vm.presentation_background);
    assert_eq!(vm.presentation_elapsed_ms, 0);
    assert!(vm.is_presentation_active(a));
    assert!(!vm.is_presentation_active(b));
    assert!(!vm.is_presentation_active(-1), "negative id is simply not active");
    assert_eq!(run1(&mut vm, mk("is_presentation_active", vec![i(a)])), Ok(true));
    assert_eq!(run1(&mut vm, Op::neg("is_presentation_active", vec![i(a)])), Ok(false));
    assert_eq!(run1(&mut vm, Op::neg("is_presentation_active", vec![i(b)])), Ok(true));
    // OR chain: first false, second true -> body runs; first true -> body runs.
    run_ok(
        &mut vm,
        &[
            mk("try_begin", vec![]),
            Op::or("is_presentation_active", vec![i(b)]),
            mk("is_presentation_active", vec![i(a)]),
            mk("assign", vec![global("or_second"), i(1)]),
            mk("try_end", vec![]),
            mk("try_begin", vec![]),
            Op::or("is_presentation_active", vec![i(a)]),
            mk("is_presentation_active", vec![i(b)]),
            mk("assign", vec![global("or_short"), i(1)]),
            mk("try_end", vec![]),
            mk("try_begin", vec![]),
            Op::or("is_presentation_active", vec![i(b)]),
            mk("is_presentation_active", vec![i(b)]),
            mk("assign", vec![global("or_none"), i(1)]),
            mk("try_end", vec![]),
        ],
    );
    assert_eq!(
        (vm.global("or_second"), vm.global("or_short"), vm.global("or_none")),
        (1, 1, 0),
        "this_or_next short-circuit OR semantics"
    );

    // A new ordinary start replaces and closes the first presentation.
    run_ok(&mut vm, &[mk("start_presentation", vec![i(b)])]);
    assert_eq!(vm.current_presentation, Some(b));
    assert_eq!(vm.presentation_duration, 0, "new presentation starts with no duration set");
    assert!(vm.is_presentation_active(b));
    assert!(!vm.is_presentation_active(a));

    // Background start shares the single slot; the background flag is set.
    run_ok(&mut vm, &[mk("start_background_presentation", vec![i(a)])]);
    assert_eq!(vm.current_presentation, Some(a));
    assert!(vm.presentation_background);
    assert!(vm.is_presentation_active(a));
    run_ok(&mut vm, &[mk("presentation_set_duration", vec![i(1)])]);
    assert_eq!(vm.presentation_duration, 1);
    run_ok(&mut vm, &[mk("presentation_set_duration", vec![i(0)])]);
    assert_eq!(vm.current_presentation, None);
    assert_eq!(vm.presentation_duration, 0);
    assert!(!vm.presentation_background);
    assert!(!vm.is_presentation_active(a));

    // ID validation and errors.
    for op_name in ["start_presentation", "start_background_presentation"] {
        assert_eq!(
            run1(&mut vm, mk(op_name, vec![i(-1)])),
            Err(SimError::InvalidValue { op: op_name.into(), arg: "presentation_id", value: -1 })
        );
    }
    assert_eq!(vm.current_presentation, None, "refused start changes nothing");
    assert_eq!(
        run1(&mut vm, mk("presentation_set_duration", vec![i(10)])),
        Err(SimError::NoActivePresentation { op: "presentation_set_duration".into() })
    );
    run_ok(&mut vm, &[mk("start_presentation", vec![i(a)])]);
    assert_eq!(
        run1(&mut vm, mk("presentation_set_duration", vec![i(-5)])),
        Err(SimError::InvalidValue { op: "presentation_set_duration".into(), arg: "duration", value: -5 })
    );
    assert!(vm.is_presentation_active(a), "refused negative duration keeps the presentation");
    run_ok(&mut vm, &[mk("presentation_set_duration", vec![i(0)])]);
}

#[test]
fn registered_triggers_create_update_and_close_overlays() {
    let mut vm = Vm::new();
    let a = vm.resolve_name("prsnt_a");
    let b = vm.resolve_name("prsnt_b");
    store_s(&mut vm, "s2", "Tick");
    vm.positions[1] = Pos { x_um: 12_000, y_um: 34_000, z_um: 0, rot_z_deg: 0 };

    vm.register_presentation(
        a,
        PresentationTriggers {
            on_load: vec![
                mk("str_store_string", vec![name("s1"), Arg::Text("@A title".into())]),
                mk("create_text_overlay", vec![global("title"), name("s1"), i(16)]),
                mk("overlay_set_position", vec![global("title"), pos_reg(1)]),
                mk("presentation_set_duration", vec![i(999_999)]),
            ],
            on_run: vec![
                mk("store_trigger_param_1", vec![global("elapsed")]),
                mk("val_add", vec![global("frames"), i(1)]),
            ],
            on_event_state_change: vec![
                mk("store_trigger_param_1", vec![global("ev_obj")]),
                mk("store_trigger_param", vec![global("ev_val"), i(2)]),
                mk("str_store_string", vec![name("s3"), name("s0")]),
                mk("overlay_set_text", vec![global("title"), name("s0")]),
            ],
            on_mouse_enter_leave: vec![
                mk("store_trigger_param_1", vec![global("mouse_obj")]),
                mk("store_trigger_param", vec![global("mouse_leave"), i(2)]),
            ],
            on_mouse_press: vec![
                mk("store_trigger_param_1", vec![global("press_obj")]),
                mk("store_trigger_param", vec![global("press_btn"), i(2)]),
            ],
        },
    );
    vm.register_presentation(
        b,
        PresentationTriggers {
            on_load: vec![
                mk("create_mesh_overlay", vec![global("bg"), i(41)]),
                mk("presentation_set_duration", vec![i(30)]),
            ],
            ..Default::default()
        },
    );

    // start A runs on_load: overlay owned by A, positioned, duration set.
    run_ok(&mut vm, &[mk("start_presentation", vec![i(a)])]);
    let title = vm.global("title");
    assert!(title > 0);
    assert!(vm.is_presentation_active(a));
    assert_eq!(vm.presentation_duration, 999_999);
    {
        let rec = vm.overlay(title).expect("A's text overlay is live");
        assert_eq!(rec.kind, "text");
        assert_eq!(rec.text, "A title");
        assert_eq!(rec.flags, 16);
        assert_eq!(rec.presentation, Some(a));
        assert_eq!(rec.layer, title);
        assert_eq!((rec.position.x_um, rec.position.y_um), (12_000, 34_000));
    }
    assert_eq!(vm.presentation_overlays(a).len(), 1);
    assert_eq!(vm.presentation_overlays(a)[0].layer, title);
    assert_eq!(vm.visible_overlays().len(), 1);
    assert_eq!(vm.overlays_in_layer_order().len(), 1);

    // on run gets elapsed milliseconds as param 1; events get p1/p2 and s0.
    run_ok(&mut vm, &[]);
    vm.presentation_frame(100).unwrap();
    assert_eq!((vm.global("elapsed"), vm.global("frames")), (100, 1));
    vm.presentation_frame(150).unwrap();
    assert_eq!((vm.global("elapsed"), vm.global("frames")), (250, 2));
    assert_eq!(vm.presentation_elapsed_ms, 250);
    assert!(vm.is_presentation_active(a), "far from the 999_999 cs duration");

    vm.presentation_event_state_change(title, 42, Some("typed")).unwrap();
    assert_eq!((vm.global("ev_obj"), vm.global("ev_val")), (title, 42));
    assert_eq!(vm.strings[0], "typed");
    assert_eq!(vm.strings[3], "typed", "trigger body copied s0");
    assert_eq!(vm.overlay(title).unwrap().text, "typed");
    // Event without text leaves s0 alone but still passes p1/p2.
    vm.presentation_event_state_change(title, 43, None).unwrap();
    assert_eq!(vm.global("ev_val"), 43);

    // Mouse enter/leave: p2 = 0 enter, 1 leave.
    vm.presentation_mouse_enter_leave(title, false).unwrap();
    assert_eq!((vm.global("mouse_obj"), vm.global("mouse_leave")), (title, 0));
    vm.presentation_mouse_enter_leave(title, true).unwrap();
    assert_eq!((vm.global("mouse_obj"), vm.global("mouse_leave")), (title, 1));
    // Mouse press: p2 = 0 left, 1 right, 2 middle; anything else is refused.
    for button in [0, 1, 2] {
        vm.presentation_mouse_press(title, button).unwrap();
        assert_eq!((vm.global("press_obj"), vm.global("press_btn")), (title, button));
    }
    assert_eq!(
        vm.presentation_mouse_press(title, 3),
        Err(SimError::InvalidValue {
            op: "ti_on_presentation_mouse_press".into(),
            arg: "button",
            value: 3,
        })
    );

    // Starting B closes A and destroys A's overlays; ids stay retired.
    run_ok(&mut vm, &[mk("start_presentation", vec![i(b)])]);
    assert!(vm.overlay(title).is_none(), "A's overlay was destroyed with A");
    assert!(vm.presentation_overlays(a).is_empty());
    assert!(vm.is_presentation_active(b));
    assert!(!vm.is_presentation_active(a));
    assert_eq!(vm.presentation_duration, 30);
    let bg = vm.global("bg");
    assert!(bg > title, "retired ids are never reused");
    assert_eq!(vm.overlay(bg).unwrap().presentation, Some(b));
    assert_eq!(vm.overlay(bg).unwrap().layer, bg);
    assert_eq!(vm.overlay(bg).unwrap().kind, "mesh");
    assert_eq!(vm.presentation_overlays(b).len(), 1);

    // Duration 30 cs = 300 ms: 200 ms stays, the next 100 ms closes and clears.
    vm.presentation_frame(200).unwrap();
    assert!(vm.is_presentation_active(b), "200 ms < 300 ms");
    vm.presentation_frame(100).unwrap();
    assert!(!vm.is_presentation_active(b), "300 ms reached the 30 cs duration");
    assert_eq!(vm.current_presentation, None);
    assert_eq!(vm.presentation_duration, 0);
    assert_eq!(vm.presentation_elapsed_ms, 0);
    assert!(vm.overlay(bg).is_none(), "expired presentation destroyed its overlays");
    assert!(vm.presentation_overlays(b).is_empty());
    assert!(vm.presentation_frame(50).is_ok(), "frame without active presentation is a no-op");
    assert_eq!(vm.presentation_elapsed_ms, 0);
    // Host events without an active presentation are no-ops, too.
    vm.presentation_event_state_change(123, 1, Some("ignored")).unwrap();
    vm.presentation_mouse_enter_leave(123, true).unwrap();
    vm.presentation_mouse_press(123, 0).unwrap();
    // Negative frame ticks and out-of-range mouse buttons are refused.
    assert_eq!(
        vm.presentation_frame(-1),
        Err(SimError::InvalidValue { op: "presentation_frame".into(), arg: "frame_ms", value: -1 })
    );
    assert_eq!(
        vm.presentation_mouse_press(0, -1),
        Err(SimError::InvalidValue {
            op: "ti_on_presentation_mouse_press".into(),
            arg: "button",
            value: -1,
        })
    );
}

#[test]
fn closing_resets_containers_and_keeps_unowned_overlays() {
    let mut vm = Vm::new();
    store_s(&mut vm, "s1", "Free");
    // Overlay minted outside any presentation: owner None.
    run_ok(&mut vm, &[mk("create_text_overlay", vec![global("free"), name("s1")])]);
    let free = vm.global("free");
    assert_eq!(free, 1);
    assert_eq!(vm.overlay(free).unwrap().presentation, None);

    let c = vm.resolve_name("prsnt_c");
    vm.register_presentation(
        c,
        PresentationTriggers {
            on_load: vec![
                mk("create_text_overlay", vec![global("panel"), name("s1"), i(0)]),
                mk("set_container_overlay", vec![global("panel")]),
                mk("create_combo_button_overlay", vec![global("child")]),
                mk("presentation_set_duration", vec![i(999_999)]),
            ],
            ..Default::default()
        },
    );
    run_ok(&mut vm, &[mk("start_presentation", vec![i(c)])]);
    let panel = vm.global("panel");
    let child = vm.global("child");
    assert_eq!((panel, child), (2, 3));
    assert_eq!(vm.overlay(panel).unwrap().presentation, Some(c));
    assert_eq!(vm.overlay(child).unwrap().presentation, Some(c));
    assert_eq!(vm.overlay(child).unwrap().container, panel);
    assert_eq!(vm.container_overlay, panel);
    assert_eq!(
        vm.overlays_in_layer_order().iter().map(|o| o.layer).collect::<Vec<_>>(),
        vec![1, 2, 3],
        "paint order is creation order across owners"
    );
    assert_eq!(
        vm.presentation_overlays(c).iter().map(|o| o.layer).collect::<Vec<_>>(),
        vec![2, 3]
    );
    // Hiding the child removes it from visible_overlays only.
    run_ok(&mut vm, &[mk("overlay_set_display", vec![global("child"), i(0)])]);
    assert_eq!(
        vm.visible_overlays().iter().map(|o| o.layer).collect::<Vec<_>>(),
        vec![1, 2]
    );

    // Closing C removes owned overlays, resets container/state, leaves the unowned one.
    run_ok(&mut vm, &[mk("presentation_set_duration", vec![i(0)])]);
    assert!(vm.overlay(panel).is_none() && vm.overlay(child).is_none());
    assert!(vm.overlay(free).is_some(), "unowned overlay survives a presentation close");
    assert_eq!(vm.container_overlay, -1, "container pointer reset on close");
    assert!(!vm.is_presentation_active(c));
    // A later presentation mints the next id, not a retired one.
    let d = vm.resolve_name("prsnt_d");
    run_ok(&mut vm, &[mk("start_presentation", vec![i(d)])]);
    run_ok(&mut vm, &[mk("create_mesh_overlay", vec![global("next"), i(41)])]);
    assert_eq!(vm.global("next"), 4);
    assert_eq!(vm.overlay(4).unwrap().presentation, Some(d));
    vm.close_presentation();
    assert_eq!(vm.current_presentation, None);
    assert!(vm.overlay(free).is_some());
}

#[test]
fn trigger_errors_propagate_out_of_start_and_frame() {
    let mut vm = Vm::new();
    let bad_load = vm.resolve_name("prsnt_bad_load");
    vm.register_presentation(
        bad_load,
        PresentationTriggers {
            on_load: vec![mk("overlay_set_text", vec![i(999), name("s1")])],
            ..Default::default()
        },
    );
    assert_eq!(
        run1(&mut vm, mk("start_presentation", vec![i(bad_load)])),
        Err(SimError::InvalidOverlay { op: "overlay_set_text".into(), id: 999 })
    );
    let bad_run = vm.resolve_name("prsnt_bad_run");
    vm.register_presentation(
        bad_run,
        PresentationTriggers {
            on_load: vec![mk("presentation_set_duration", vec![i(999_999)])],
            on_run: vec![mk("unknown_kit_op", vec![])],
            ..Default::default()
        },
    );
    run_ok(&mut vm, &[mk("start_presentation", vec![i(bad_run)])]);
    assert_eq!(
        vm.presentation_frame(16),
        Err(SimError::UnsupportedOp("unknown_kit_op".into()))
    );
}

// ---- arity, flags, driver coverage & kit / SIM_EKSIK cross-checks --------------------

#[test]
fn every_family_op_rejects_wrong_arity_and_statement_flags() {
    let family: BTreeSet<&str> = FAMILY.iter().copied().collect();
    assert_eq!(FAMILY.len(), 49, "49 overlay_*/presentation_* kit operations");
    assert_eq!(family.len(), 49, "family list has no duplicates");
    let table: BTreeSet<&str> = ARITIES.iter().map(|(n, _, _)| *n).collect();
    assert_eq!(table, family, "arity table covers every family op");
    for (op_name, min, max) in ARITIES {
        let mut vm = Vm::new();
        if *min > 0 {
            let too_few: Vec<Arg> = (0..min - 1).map(|_| i(0)).collect();
            assert_eq!(
                run1(&mut vm, mk(op_name, too_few)),
                Err(SimError::BadArity {
                    op: (*op_name).to_owned(),
                    expected: expected_bad_arity(true, *min, *max),
                    got: min - 1,
                }),
                "{op_name} too few args"
            );
        }
        let too_many: Vec<Arg> = (0..max + 1).map(|_| i(0)).collect();
        assert_eq!(
            run1(&mut vm, mk(op_name, too_many)),
            Err(SimError::BadArity {
                op: (*op_name).to_owned(),
                expected: expected_bad_arity(false, *min, *max),
                got: max + 1,
            }),
            "{op_name} too many args"
        );
    }
    // Every statement op (all but the condition) refuses neg / this_or_next
    // after executing; is_presentation_active is a condition and honors both.
    for op_name in FAMILY {
        if *op_name == "is_presentation_active" {
            continue;
        }
        let mut vm = driver_vm();
        assert_eq!(
            run1(&mut vm, Op::neg(*op_name, driver_args(op_name))),
            Err(SimError::BadTarget { op: (*op_name).to_owned(), arg: "neg".into() }),
            "{op_name} refuses neg"
        );
        let mut vm = driver_vm();
        assert_eq!(
            run1(&mut vm, Op::or(*op_name, driver_args(op_name))),
            Err(SimError::BadTarget { op: (*op_name).to_owned(), arg: "this_or_next".into() }),
            "{op_name} refuses this_or_next"
        );
    }
    let mut vm = driver_vm();
    assert_eq!(run1(&mut vm, Op::neg("is_presentation_active", vec![i(7)])), Ok(false));
    assert_eq!(run1(&mut vm, Op::neg("is_presentation_active", vec![i(8)])), Ok(true));
}

#[test]
fn driver_runs_every_family_op_and_classes_cover_them() {
    let mut vm = driver_vm();
    // Presentation-slot rows run last so the owned overlays stay live for setters.
    let mut ordered: Vec<&str> = FAMILY
        .iter()
        .copied()
        .filter(|n| !matches!(*n, "start_presentation" | "start_background_presentation" | "is_presentation_active" | "presentation_set_duration"))
        .collect();
    ordered.extend_from_slice(&[
        "start_presentation",
        "is_presentation_active",
        "start_background_presentation",
        "presentation_set_duration",
    ]);
    let mut ran: BTreeSet<&str> = BTreeSet::new();
    let presentation_rows: BTreeSet<&str> = [
        "start_presentation",
        "start_background_presentation",
        "is_presentation_active",
        "presentation_set_duration",
    ]
    .into_iter()
    .collect();
    let mut non_presentation = ordered
        .iter()
        .copied()
        .filter(|n| !presentation_rows.contains(n))
        .collect::<Vec<_>>();
    non_presentation.extend(ordered.iter().copied().filter(|n| presentation_rows.contains(n)));
    for (index, op_name) in non_presentation.iter().enumerate() {
        if index == ordered.len() - presentation_rows.len() {
            // Before the slot rows: the active creation rows minted owned overlays
            // and overlay_obtain_focus gave the base text box focus.
            let made = vm.global("made");
            assert_eq!(vm.overlay(made).unwrap().kind, "mesh_with_item_id");
            assert_eq!(vm.overlay(made).unwrap().presentation, Some(7));
            assert!(vm.overlay(vm.global("ov_tb")).unwrap().focus);
        }
        let result = vm.run_ops(&[mk(op_name, driver_args(op_name))]);
        assert_eq!(result, Ok(true), "{op_name} driver call: {result:?}");
        ran.insert(op_name);
    }
    assert_eq!(ran, FAMILY.iter().copied().collect::<BTreeSet<_>>(), "driver ran all 49");
    // Spot-check observable results of the driver rows on the unowned base widgets.
    assert_eq!(vm.overlay(vm.global("ov_text")).unwrap().color, 0x112233);
    assert_eq!(vm.overlay(vm.global("ov_text")).unwrap().alpha, 128);
    assert_eq!(vm.overlay(vm.global("ov_text")).unwrap().hilight_color, 0x445566);
    assert_eq!(vm.overlay(vm.global("ov_text")).unwrap().hilight_alpha, 64);
    assert_eq!(vm.overlay(vm.global("ov_text")).unwrap().position.x_um, 1_000);
    assert_eq!(vm.overlay(vm.global("ov_text")).unwrap().animate, Some(("position".to_owned(), 250, 1_000, 2_000)));
    assert_eq!(vm.overlay(vm.global("ov_slider")).unwrap().value, 42);
    assert_eq!(vm.overlay(vm.global("ov_slider")).unwrap().boundaries, (0, 10));
    assert_eq!(vm.overlay(vm.global("ov_mesh")).unwrap().mesh_rotation.x_um, 1_000);
    assert_eq!(vm.overlay(vm.global("ov_combo")).unwrap().items, vec!["Label".to_owned()]);
    assert!(!vm.overlay(vm.global("ov_tb")).unwrap().focus, "closing a presentation clears focus");
    assert_eq!(vm.overlay(vm.global("ov_text")).unwrap().tooltip, "Label");
    assert_eq!(vm.overlay(vm.global("ov_text")).unwrap().material, "Label");
    assert_eq!(vm.overlay(vm.global("ov_text")).unwrap().additional_render_height, 5);
    assert!(vm.object_details_visible);
    assert_eq!(vm.current_presentation, Some(8), "background start owns the slot");
    assert!(vm.presentation_background);
    assert_eq!(vm.presentation_duration, 10);

    // Class inventory (after V09): 35 classes, 1061 classified names, 1062 supported.
    let mut classified: BTreeSet<&str> = BTreeSet::new();
    let mut class_sizes = std::collections::BTreeMap::new();
    for (label, ops) in op_classes() {
        class_sizes.insert(*label, ops.len());
        classified.extend(ops.iter().copied());
    }
    assert_eq!(op_classes().len(), 35, "35 classes");
    assert_eq!(classified.len(), 1061, "the 35 classes classify 1061 names");
    assert_eq!(supported_ops().len(), 1062, "1058 kit natives + 3 aliases + 1 sim-only");
    assert_eq!(sim_only_ops(), &["str_store_result_string"]);
    assert_eq!(class_sizes.get("overlays"), Some(&45), "overlay ops class size");
    assert_eq!(class_sizes.get("menus_screens"), Some(&14), "menu/screen class grew by the two presentation controls");
    assert!(classified.contains("is_presentation_active"));
    assert!(classified.contains("start_background_presentation"));
    for op_name in FAMILY {
        assert!(supported_ops().contains(op_name), "{op_name} is in supported_ops()");
        assert!(classified.contains(op_name), "{op_name} is classified for uw sim --list");
    }
}

#[test]
fn family_matches_sim_eksik_section_10_and_kit_family_49_of_49() {
    // SIM_EKSIK §10 lists the two ops that were missing before V08.
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/bilgi/SIM_EKSIK.md");
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let section = text
        .split_once("## 10. V08")
        .and_then(|(_, rest)| rest.split_once("\n## 11."))
        .map(|(sec, _)| sec)
        .expect("SIM_EKSIK section 10");
    assert!(section.contains("2 eksik / 49 toplam"), "section 10 header states 2 missing / 49 total");
    let block = section
        .split_once("```text")
        .and_then(|(_, rest)| rest.split_once("```"))
        .map(|(b, _)| b)
        .expect("code block");
    let listed: BTreeSet<&str> = block
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .filter_map(|l| l.split(':').next())
        .collect();
    let added: BTreeSet<&str> = V08_ADDED.iter().copied().collect();
    assert_eq!(listed, added, "the V08 additions equal the SIM_EKSIK §10 missing list");
    for op_name in V08_ADDED {
        assert!(supported_ops().contains(op_name), "{op_name} is now supported");
    }

    // Every kit native whose name contains overlay/presentation (45 + 4).
    let json_path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../kit-meta/easy/ops.json");
    let json = std::fs::read_to_string(json_path).unwrap_or_else(|e| panic!("{json_path}: {e}"));
    let mut kit_natives: Vec<String> = Vec::new();
    for line in json.lines() {
        let line = line.trim_start();
        if let Some(rest) = line.strip_prefix("\"native\": \"") {
            if let Some(end) = rest.find('"') {
                kit_natives.push(rest[..end].to_owned());
            }
        }
    }
    assert_eq!(kit_natives.len(), 1060, "kit ops.json lists 1060 natives");
    let kit_family: Vec<&String> =
        kit_natives.iter().filter(|n| n.contains("overlay") || n.contains("presentation")).collect();
    assert_eq!(kit_family.len(), 49, "kit family has 49 overlay_*/presentation_* natives");
    let kit_set: BTreeSet<&str> = kit_family.iter().map(|n| n.as_str()).collect();
    let family_set: BTreeSet<&str> = FAMILY.iter().copied().collect();
    assert_eq!(kit_set, family_set, "family list equals the kit's overlay_*/presentation_* natives");
    let before_supported =
        FAMILY.iter().filter(|n| !V08_ADDED.contains(*n) && supported_ops().iter().any(|s| s == *n)).count();
    assert_eq!(before_supported, 47, "47/49 before V08; the two SIM_EKSIK §10 ops bring it to 49/49");
    let missing: Vec<&&String> =
        kit_family.iter().filter(|n| !supported_ops().contains(&n.as_str())).collect();
    assert!(missing.is_empty(), "unsupported overlay_*/presentation_* kit natives: {missing:?}");
    let overlay_only = kit_family.iter().filter(|n| n.contains("overlay")).count();
    let controls = kit_family.iter().filter(|n| n.contains("presentation")).count();
    assert_eq!((overlay_only, controls), (45, 4), "45 overlay ops + 4 presentation controls = 49/49");
    let all_kit: BTreeSet<&str> = kit_natives.iter().map(String::as_str).collect();
    let kit_supported = supported_ops().iter().filter(|n| all_kit.contains(**n)).count();
    assert_eq!(kit_supported, 1058, "1058 callable kit natives supported");
    assert_eq!(kit_natives.len() - kit_supported, 2, "only the neg/this_or_next prefix flags stay unlisted as callable ops");
    assert_eq!(sim_only_ops(), &["str_store_result_string"]);
}

#[test]
fn read_api_and_trigger_helpers_are_usable_without_ops() {
    // A presentation registered by id opens through a symbolic-name resolution
    // and can be queried through the read API only.
    let mut vm = Vm::new();
    let id = vm.resolve_name("prsnt_read_api");
    vm.register_presentation(
        id,
        PresentationTriggers {
            on_load: vec![
                mk("str_store_string", vec![name("s1"), Arg::Text("@Hud".into())]),
                mk("create_text_overlay", vec![global("hud"), name("s1"), i(0)]),
            ],
            ..Default::default()
        },
    );
    run_ok(&mut vm, &[mk("start_presentation", vec![name("prsnt_read_api")])]);
    let hud = vm.global("hud");
    assert!(vm.overlay(hud).is_some());
    assert_eq!(vm.overlay(hud).unwrap().text, "Hud");
    assert_eq!(vm.overlays_in_layer_order().len(), 1);
    assert_eq!(vm.visible_overlays().len(), 1);
    assert_eq!(vm.presentation_overlays(id).len(), 1);
    assert!(vm.is_presentation_active(id));
    // Local destination register also works for overlay creation.
    run_ok(&mut vm, &[mk("create_text_overlay", vec![local("tmp"), name("s1")])]);
    assert_eq!(vm.overlays_in_layer_order().len(), 2);
}
