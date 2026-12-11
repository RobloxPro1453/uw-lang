//! Screens (dilim 3): `screen NAME { on <event> … }` is one presentation built with the kit's own parts; a kit
//! call that makes an object has that object's kind (`ui.button` → `ui`), and a position is `(x, y)`.

use uw_core::{Arg, Lowered, Op};

mod common;
use common::{lower_err, lower_ok};

fn screen<'a>(lowered: &'a Lowered, name: &str) -> &'a uw_core::Presentation {
    lowered.presentations.iter().find(|p| p.name == name).unwrap_or_else(|| panic!("no presentation {name}"))
}

fn find<'a>(ops: &'a [Op], name: &str) -> &'a Op {
    ops.iter().find(|op| op.name == name).unwrap_or_else(|| panic!("no {name} in {ops:?}"))
}

const CALC: &str = "\
var shown: ui
var keys: list[2]
screen calc {
    on load {
        shown = ui.button(\"0\")
        shown.position = (0.5, 0.25)
        keys[0] = shown
    }
    on event_state_change(o) {
        if o == keys[0] {
            shown.text = \"hit\"
        }
    }
    on run {
        if key.pressed(escape) {
            presentation.duration = 0
        }
    }
}
fn open() {
    calc.start()
}
";

#[test]
fn a_screen_is_a_presentation_with_the_kits_events() {
    let lowered = lower_ok(&[("c", CALC)]);
    let p = screen(&lowered, "uw_c_calc");
    assert_eq!(p.on_load[0].name, "presentation_set_duration", "a screen stays up until the code closes it");
    assert_eq!(p.others.len(), 1);
    assert_eq!(p.others[0].0, "ti_on_presentation_event_state_change");
    let event = &p.others[0].1;
    assert_eq!(event[0].name, "store_trigger_param_1", "the bound name gets the event's overlay");
    assert!(p.on_run.iter().any(|op| op.name == "presentation_set_duration" && op.args == vec![Arg::Int(0)]));
}

#[test]
fn a_made_object_keeps_its_id_and_takes_its_kinds_words() {
    let lowered = lower_ok(&[("c", CALC)]);
    let load = &screen(&lowered, "uw_c_calc").on_load;
    let made = find(load, "create_button_overlay");
    assert!(!load.iter().any(|op| op.name == "val_mul" && op.args.first() == made.args.first()), "an overlay id is not ×1000: {load:?}");
    let pos = find(load, "overlay_set_position");
    assert_eq!(pos.args[0], Arg::Global("$uw_c_shown".to_owned()));
    let x = find(load, "position_set_x");
    assert_eq!(x.args[1], Arg::Int(500), "(0.5, …) at fixed point 1000");
    let y = find(load, "position_set_y");
    assert_eq!(y.args[1], Arg::Int(250));
}

#[test]
fn the_screen_name_is_its_presentation() {
    let lowered = lower_ok(&[("c", CALC)]);
    let open = &lowered.scripts.iter().find(|(name, _)| name.ends_with("open")).unwrap().1;
    assert_eq!(find(open, "start_presentation").args, vec![Arg::Name("prsnt_uw_c_calc".to_owned())]);
}

#[test]
fn a_kept_alive_screen_waits_while_another_screen_is_up() {
    // The replaced HUD spelling restarted itself only while no other presentation was up; the
    // kept-alive screen writes that deferral itself, guarding `ui.keep_alive` with the screen
    // that must win (here the feature's own calc screen).
    let source = format!(
        "{CALC}\nvar hp_t: ui\nscreen hp_hud {{\n  on load {{\n    hp_t = ui.text_at(\"x\", 0.02, 0.7)\n  }}\n}}\n\
         every frame {{\n  if not game.is_presentation_active(calc) {{\n    ui.keep_alive(hp_hud)\n  }}\n}}\n"
    );
    let lowered = lower_ok(&[("c", &source)]);
    let frame: Vec<&Op> = lowered
        .scripts
        .iter()
        .flat_map(|(_, ops)| ops.iter())
        .filter(|op| op.name == "is_presentation_active" && op.neg)
        .collect();
    assert!(frame.iter().any(|op| op.args == vec![Arg::Name("prsnt_uw_c_calc".to_owned())]), "{frame:?}");
    let frame_ops: Vec<&Op> = lowered.scripts.iter().flat_map(|(_, ops)| ops.iter()).collect();
    assert!(
        frame_ops.iter().any(|op| op.name == "call_script"
            && op.args == [Arg::Name("script_uw_ui_keep_alive".to_owned()), Arg::Name("prsnt_uw_c_hp_hud".to_owned())]),
        "the hud screen is kept up once calc is closed: {frame_ops:?}"
    );
}

#[test]
fn an_unknown_event_lists_the_kits() {
    let err = lower_err(&[("c", "screen s {\n  on click {\n    let a = 1\n  }\n}\n")]);
    assert!(err.contains("no event 'click'") && err.contains("event_state_change"), "{err}");
}

#[test]
fn a_position_must_be_written_as_a_pair() {
    let err = lower_err(&[("c", "var b: ui\nfn f() {\n  b = ui.button(\"x\")\n  b.position = 5\n}\n")]);
    assert!(err.contains("(x, y)"), "{err}");
}

#[test]
fn a_screen_takes_the_presentation_records_own_fields() {
    let lowered = lower_ok(&[(
        "c",
        "screen s {\n  background_mesh = mesh.white_plane\n  presentation_flags = overlay.flag.read_only\n  on load {\n    let a = 1\n  }\n}\n",
    )]);
    let p = screen(&lowered, "uw_c_s");
    assert_eq!(p.mesh.as_deref(), Some("mesh_white_plane"));
    assert_eq!(p.flags, vec!["prsntf_read_only".to_owned()]);
    let err = lower_err(&[("c", "screen s {\n  colour = 1\n}\n")]);
    assert!(err.contains("background_mesh"), "{err}");
}

#[test]
fn the_standard_panel_is_uw_code_and_left_out_when_unused() {
    let unused = lower_ok(&[("c", "fn f() {\n  let a = 1\n}\n")]);
    assert!(!unused.scripts.iter().any(|(name, _)| name == "uw_ui_panel"), "an unused std function is not built");
    let used = lower_ok(&[(
        "c",
        "screen s {\n  on load {\n    let p = ui.panel(0.1, 0.1, 0.5, 0.3)\n    p.color = #202020\n  }\n}\n",
    )]);
    let panel = &used.scripts.iter().find(|(name, _)| name == "uw_ui_panel").expect("std panel built").1;
    assert!(panel.iter().any(|op| op.name == "create_mesh_overlay"));
    let load = &screen(&used, "uw_c_s").on_load;
    assert!(load.iter().any(|op| op.name == "overlay_set_color"), "the returned panel takes ui words: {load:?}");
    assert!(!load.iter().any(|op| op.name == "val_mul" && op.args.first() == Some(&Arg::Local(":p".to_owned()))));
}

#[test]
fn a_let_position_names_its_register_and_is_passed_on_as_one() {
    let lowered = lower_ok(&[("c", "var b: ui\nscreen s {\n  on load {\n    let p = (0.5, 0.25)\n    b = ui.text(\"x\")\n    b.position = p\n  }\n}\n")]);
    let load = &lowered.presentations.iter().find(|p| p.name.ends_with("_s")).unwrap().on_load;
    let set = load.iter().find(|op| op.name == "overlay_set_position").expect("set position");
    let Arg::Name(reg) = &set.args[1] else { panic!("{set:?}") };
    assert!(reg.starts_with("pos"), "the register itself, not a copy of its number: {set:?}");
    assert!(load.iter().any(|op| op.name == "init_position" && op.args == [Arg::Name(reg.clone())]), "{load:?}");
}

#[test]
fn a_position_local_reads_its_axes_in_metres() {
    let lowered = lower_ok(&[("c", "var n = 0\nscreen s {\n  on load {\n    let p = (0.5, 0.25)\n    n = p.y\n  }\n}\n")]);
    let load = &lowered.presentations.iter().find(|p| p.name.ends_with("_s")).unwrap().on_load;
    let get = load.iter().find(|op| op.name == "position_get_y").expect("position_get_y");
    assert!(matches!(&get.args[1], Arg::Name(reg) if reg.starts_with("pos")), "{get:?}");
}

#[test]
fn a_name_of_yours_that_hides_a_kit_word_is_named() {
    let err = lower_err(&[("c", "var display: ui\nfn f() {\n  display.message(\"hi\")\n}\n")]);
    assert!(err.contains("'display' is a name of yours here") && err.contains("give your 'display' another name"), "{err}");
}

#[test]
fn a_colour_reaches_the_kit_setter_as_written() {
    // K-RENK: `#E8D9A0` is the engine's own number (15260064); it must not be divided like a UW number.
    let lowered = lower_ok(&[(
        "c",
        "screen s {\n  on load {\n    let x = ui.text(\"hi\")\n    x.color = #E8D9A0\n    let p = ui.panel(0.1, 0.1, 0.5, 0.3)\n    p.color = #0E1116\n  }\n}\n",
    )]);
    let load = &screen(&lowered, "uw_c_s").on_load;
    let colours: Vec<&Op> = load.iter().filter(|op| op.name == "overlay_set_color").collect();
    assert_eq!(colours[0].args[1], Arg::Int(15260064), "{load:?}");
    assert!(!load.iter().any(|op| op.name == "store_div"), "a colour is never divided: {load:?}");
    assert_eq!(colours[1].args[1], Arg::Int(0x0E1116), "a panel's colour too: {load:?}");
}

#[test]
fn all_kit_overlay_widgets_methods_and_text_events_compile() {
    let atlas = uw_atlas::Atlas::from_path(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/atlas_kit.json"))
        .expect("atlas_kit fixture");
    let data = uw_core::lower::CoreData::builtin().expect("builtin CoreData");
    let src = "\
var slider: ui
var prog: ui
var numbox: ui
var chk0: ui
var chk: ui
var tbox: ui
var stbox: ui
var combo: ui
var clabel: ui
var lbox0: ui
var lbox: ui
var scroll: ui
var btn: ui
var gbtn: ui
var igbtn: ui
var ibtn: ui
var pic: ui
var ipic: ui
var lbl: ui
var saved_text: text
var last_val = 0

screen widget_gallery {
    on load {
        lbl = ui.text(\"Title\", text.flag.center_justify | text.flag.with_outline)
        lbl.position = (0.5, 0.7)
        lbl.size = (1, 1)
        lbl.color = #E8D9A0
        lbl.alpha = 255
        lbl.hilight_color = #FFFFFF
        lbl.hilight_alpha = 200
        lbl.tooltip = \"Header\"
        lbl.display = 1
        lbl.additional_render_height = 2
        let p = lbl.position
        lbl.animate_to_color(200, #FFFFFF)
        lbl.animate_to_alpha(200, 128)
        lbl.animate_to_highlight_color(200, #FFCC00)
        lbl.animate_to_highlight_alpha(200, 255)
        lbl.animate_to_size(200, (1.1, 1.1))
        lbl.animate_to_position(200, p)

        slider = ui.slider(0, 100)
        slider.boundaries(0, 200)
        slider.val = 50
        slider.position = (0.1, 0.6)

        prog = ui.progress(0, 100)
        prog.val = 40
        prog.position = (0.1, 0.55)

        numbox = ui.number_box(1, 50)
        numbox.val = 10
        numbox.position = (0.1, 0.5)

        chk0 = ui.check_box()
        chk = ui.check_box(mesh.checkbox_off, mesh.checkbox_on)
        chk.val = 1
        chk.position = (0.1, 0.45)

        tbox = ui.text_box()
        tbox.text = \"Hello\"
        tbox.position = (0.1, 0.4)
        tbox.obtain_focus()

        stbox = ui.simple_text_box()
        stbox.text = \"Merchant\"
        stbox.position = (0.1, 0.35)

        combo = ui.combo_button()
        combo.add_item(\"Swadia\")
        combo.add_item(\"Vaegirs\")
        combo.val = 0
        combo.position = (0.5, 0.55)

        clabel = ui.combo_label()
        clabel.add_item(\"Low\")
        clabel.add_item(\"High\")
        clabel.val = 1
        clabel.position = (0.5, 0.5)

        lbox0 = ui.listbox()
        lbox = ui.listbox(\" \", 0)
        lbox.add_item(\"Row 1\")
        lbox.position = (0.5, 0.4)

        btn = ui.button(\"Apply\", text.flag.center_justify)
        gbtn = ui.game_button(\"Menu\", text.flag.center_justify)
        igbtn = ui.in_game_button(\"Close\", text.flag.center_justify)
        ibtn = ui.image_button(mesh.white_plane, mesh.white_plane)
        pic = ui.mesh(mesh.white_plane)
        pic.mesh_rotation = (0, 0, 45)
        ipic = ui.mesh_with_item_id(item.practice_sword)

        scroll = ui.text(\"\", text.flag.scrollable)
        scroll.position = (0.5, 0.1)
        scroll.size = (0.4, 0.2)
        scroll.area_size = (0.4, 0.2)
        game.container_overlay = scroll
        let inner = ui.text(\"Inside scroll\")
        inner.position = (0.02, 0.15)
        inner.container_overlay = none
        game.container_overlay = none
    }

    on event_state_change(o) {
        if o == slider or o == chk or o == numbox or o == combo or o == clabel or o == lbox {
            last_val = trigger.param_2
        }
        if o == tbox or o == stbox {
            saved_text = trigger.text
        }
        if o == igbtn {
            presentation.duration = 0
        }
    }
}
";
    let file = uw_core::parse("g", "features/g.uw", src).expect("parses");
    let lowered = uw_core::lower::lower(&[file], &atlas, &data)
        .unwrap_or_else(|e| panic!("lower failed: {e:?}"));
    let p = screen(&lowered, "uw_g_widget_gallery");
    let load_names: Vec<&str> = p.on_load.iter().map(|op| op.name.as_str()).collect();
    for expected in [
        "create_text_overlay",
        "create_slider_overlay",
        "create_progress_overlay",
        "create_number_box_overlay",
        "create_check_box_overlay",
        "create_text_box_overlay",
        "create_simple_text_box_overlay",
        "create_combo_button_overlay",
        "create_combo_label_overlay",
        "create_listbox_overlay",
        "create_button_overlay",
        "create_game_button_overlay",
        "create_in_game_button_overlay",
        "create_image_button_overlay",
        "create_mesh_overlay",
        "create_mesh_overlay_with_item_id",
        "overlay_set_boundaries",
        "overlay_set_val",
        "overlay_add_item",
        "overlay_obtain_focus",
        "overlay_set_area_size",
        "overlay_set_mesh_rotation",
        "overlay_set_tooltip",
        "overlay_set_display",
        "overlay_get_position",
        "overlay_set_container_overlay",
        "set_container_overlay",
        "overlay_animate_to_color",
        "overlay_animate_to_alpha",
        "overlay_animate_to_highlight_color",
        "overlay_animate_to_highlight_alpha",
        "overlay_animate_to_size",
        "overlay_animate_to_position",
    ] {
        assert!(load_names.contains(&expected), "missing {expected} in {load_names:?}");
    }
    // Check that `text.flag.center_justify | text.flag.with_outline` never divides raw kit flag constants by 1000.
    assert!(
        p.on_load.iter().any(|op| op.name == "store_or"
            && op.args.get(1) == Some(&Arg::Name("tf_center_justify".into()))
            && op.args.get(2) == Some(&Arg::Name("tf_with_outline".into()))),
        "kit flag constants in bitwise OR must stay raw: {:?}",
        p.on_load
    );
    // Check that 3-arg create_check_box_overlay passes both meshes raw.
    let chk_3 = p
        .on_load
        .iter()
        .find(|op| op.name == "create_check_box_overlay" && op.args.len() == 3)
        .expect("3-arg create_check_box_overlay");
    assert_eq!(chk_3.args[1], Arg::Name("mesh_checkbox_off".into()));
    assert_eq!(chk_3.args[2], Arg::Name("mesh_checkbox_on".into()));
    // Check that `trigger.text` copies `s0` in `event_state_change`.
    let event = &p.others.iter().find(|(t, _)| t == "ti_on_presentation_event_state_change").unwrap().1;
    assert!(
        event.iter().any(|op| op.name == "str_store_string_reg" && op.args.get(1) == Some(&Arg::Name("s0".into()))),
        "trigger.text must read s0: {event:?}"
    );
}

#[test]
fn every_kit_overlay_op_in_ops_json_is_lowerable() {
    use std::collections::BTreeSet;
    use uw_core::lower::kit::{kit_ops, kit_properties};
    let props = kit_properties(&kit_ops());
    let reachable: BTreeSet<&str> = props
        .iter()
        .flat_map(|p| p.get.iter().chain(&p.set).chain(&p.run).chain(&p.cond))
        .map(|s| s.op.as_str())
        .collect();
    let mut total = 0usize;
    let mut covered = 0usize;
    let mut missing = Vec::new();
    for op in kit_ops() {
        if !op.native.contains("overlay") {
            continue;
        }
        total += 1;
        // A 0-arg `create_*` function must be exposed as a callable `ui.<name>()` (with parentheses).
        let callable_ok = if op.native.starts_with("create_") {
            props.iter().any(|p| p.path.contains('(') && p.get.iter().any(|s| s.op == op.native))
        } else {
            reachable.contains(op.native.as_str())
        };
        if callable_ok {
            covered += 1;
        } else {
            missing.push(format!("{} ({}, params={:?})", op.native, op.easy, op.params));
        }
    }
    eprintln!("overlay op coverage: {covered}/{total}");
    assert!(total >= 35, "expected ~40 overlay ops, saw {total}");
    assert!(missing.is_empty(), "unreachable overlay ops ({}): {missing:#?}", missing.len());
}
