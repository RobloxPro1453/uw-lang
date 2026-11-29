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
fn the_hud_waits_while_a_screen_is_up() {
    let source = format!("{CALC}\nui.text hp {{\n  label = \"x\"\n  position = top_left\n}}\n");
    let lowered = lower_ok(&[("c", &source)]);
    let frame: Vec<&Op> = lowered
        .scripts
        .iter()
        .flat_map(|(_, ops)| ops.iter())
        .filter(|op| op.name == "is_presentation_active" && op.neg)
        .collect();
    assert!(frame.iter().any(|op| op.args == vec![Arg::Name("prsnt_uw_c_calc".to_owned())]), "{frame:?}");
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
