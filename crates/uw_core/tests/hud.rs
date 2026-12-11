//! D3 §4): an always-up HUD is an ordinary `screen` drawn with the `std/ui.uw` helpers and kept
//! up with `ui.keep_alive` (the declarative `ui.bar <name> { … }` / `ui.text <name> { … }` items
//! are gone; the parser refuses them and each test below writes the replacement spelling), and
//! `on key.pressed` / `on key.released` in the mission dispatcher.

mod common;

use common::{lower_err, lower_ok, parse_err};
use uw_core::lower::time::{report, MISSION_FRAME};
use uw_core::{Arg, Lowered, Op};

fn frame(lowered: &Lowered) -> &[Op] {
    &lowered.scripts.iter().find(|(name, _)| name == MISSION_FRAME).expect("mission frame").1
}

fn has(ops: &[Op], name: &str, args: &[Arg]) -> bool {
    ops.iter().any(|op| op.name == name && op.args == args)
}

fn global(name: &str) -> Arg {
    Arg::Global(name.to_owned())
}

fn alex_stamina() -> String {
    std::fs::read_to_string(format!("{}/tests/alex/features/stamina.uw", env!("CARGO_MANIFEST_DIR")))
        .expect("the Alex stamina feature")
}

#[test]
fn alex_stamina_bar_is_a_kept_alive_screen() {
    // W8-5: the Alex stamina copy migrated off the legacy `ui.bar` HUD item to a plain screen kept up by
    // `ui.keep_alive`. The mini atlas in `common` has no `prsntf_manual_end_only` constant, so this one
    // lowering uses the kit fixture atlas (as `screens.rs`'s widget gallery does).
    let source = alex_stamina();
    let atlas = uw_atlas::Atlas::from_path(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/atlas_kit.json"))
        .expect("atlas_kit fixture");
    let data = uw_core::lower::CoreData::builtin().expect("builtin CoreData");
    let file = uw_core::parse("stamina", "features/stamina.uw", &source).expect("parses");
    let lowered = uw_core::lower::lower(&[file], &atlas, &data).expect("lowers");
    assert_eq!(lowered.presentations.len(), 1, "one screen, no legacy HUD: {:?}", lowered.presentations);
    let p = &lowered.presentations[0];
    assert_eq!(p.name, "uw_stamina_stamina_hud");
    assert_eq!(p.flags, vec!["prsntf_read_only", "prsntf_manual_end_only"]);
    assert_eq!(p.on_load[0].name, "presentation_set_duration", "a plain screen stays up until closed");
    let (bg, fill, label) = (
        global("$uw_stamina_stamina_bg"),
        global("$uw_stamina_stamina_fill"),
        global("$uw_stamina_stamina_text"),
    );
    // `ui.bar` at bottom_left of 0.22x0.014 (220x14 in fixed point): the helper makes the background and
    // fill white planes (in `uw_ui_panel`), here called with the fill's colour and stored in the globals.
    let bar_call = p.on_load.iter().find(|op| op.name == "call_script" && op.args[0] == Arg::Name("script_uw_ui_bar".to_owned()))
        .expect("ui.bar called");
    assert_eq!(bar_call.args[3], Arg::Int(220), "{bar_call:?}");
    assert_eq!(bar_call.args[4], Arg::Int(14), "{bar_call:?}");
    assert_eq!(bar_call.args[5], Arg::Int(0x3FA34D), "{bar_call:?}");
    assert!(has(&p.on_load, "assign", &[bg.clone(), Arg::Local(":bg".to_owned())]));
    assert!(has(&p.on_load, "assign", &[fill.clone(), Arg::Local(":fill".to_owned())]));
    let panel = &lowered.scripts.iter().find(|(name, _)| name == "uw_ui_panel").expect("std panel built").1;
    assert!(panel.iter().any(|op| op.name == "create_mesh_overlay" && op.args[1] == Arg::Name("mesh_white_plane".to_owned())), "{panel:?}");
    assert!(has(&p.on_load, "overlay_set_color", &[label.clone(), Arg::Int(0xFFFFFF)]));
    assert!(
        p.on_load.iter().any(|op| op.name == "str_store_string" && op.args[1] == Arg::Text("@Stamina".to_owned()))
            && p.on_load.iter().any(|op| op.name == "overlay_set_text" && op.args[0] == label),
        "label text opens on the overlay: {:?}",
        p.on_load
    );

    // On run: `ui.bar_update` reads the field, resizes the fill (width by value/max, clamped in the helper).
    let run = &p.on_run;
    assert!(run.iter().any(|op| op.name == "agent_get_slot"), "reads the field: {run:?}");
    assert!(
        run.iter().any(|op| op.name == "call_script"
            && op.args[0] == Arg::Name("script_uw_ui_bar_update".to_owned())
            && op.args[1] == fill),
        "fill updated every frame: {run:?}"
    );
    let clamp = &lowered.scripts.iter().find(|(name, _)| name == "uw_math_clamp").expect("clamp built").1;
    assert!(clamp.iter().any(|op| op.name == "val_clamp" || op.name == "store_min" || op.name == "assign"), "{clamp:?}");

    // Every frame the mission dispatcher calls `ui.keep_alive` on the screen (restarting it after a
    // full-screen window wiped it); the helper itself guards on the screen not already being up.
    let frame = frame(&lowered);
    assert!(
        frame.iter().any(|op| op.name == "call_script"
            && op.args == [
                Arg::Name("script_uw_ui_keep_alive".to_owned()),
                Arg::Name("prsnt_uw_stamina_stamina_hud".to_owned())
            ]),
        "every frame keeps the screen up: {frame:?}"
    );
    let keep_alive = &lowered
        .scripts
        .iter()
        .find(|(name, _)| name == "uw_ui_keep_alive")
        .expect("used std keep_alive is built")
        .1;
    let guard = keep_alive.iter().find(|op| op.name == "is_presentation_active").expect("keep_alive guard");
    assert!(guard.neg, "{keep_alive:?}");
    // Frame + mission start + the agent-spawn trigger for `var agent.stamina = 100`; the screen has none.
    assert_eq!(lowered.mission_triggers.len(), 3, "no trigger of its own");
    let spawn = lowered
        .mission_triggers
        .iter()
        .find(|t| matches!(t.when, uw_core::TriggerWhen::Event(ref e) if e == "ti_on_agent_spawn"))
        .expect("agent-spawn trigger");
    assert_eq!(spawn.body[0].name, "store_trigger_param_1");
    let set = spawn.body.iter().find(|op| op.name == "agent_set_slot").expect("start value written");
    assert_eq!(set.args[0], Arg::Local(":uw_agent".into()));
    assert!(spawn.body.iter().any(|op| op.name == "assign" && op.args[1] == Arg::Int(100_000)), "100 in thousandths");
    let _ = report(&lowered);
}

#[test]
fn parts_of_many_features_are_each_their_own_kept_alive_screen() {
    // The old spelling merged every feature's parts into one hidden presentation; now each
    // feature keeps its own screen up, guarded by the screen that must win in its own file.
    let lowered = lower_ok(&[
        (
            "a",
            "var hp = 50\n\
             var hp_bg: ui\nvar hp_fill: ui\nvar hp_label: ui\n\
             screen hp_hud {\n  on load {\n    let (x, y) = ui.top_right(0.1, 0.01)\n    \
             let (bg, fill) = ui.bar(x, y, 0.1, 0.01, #3FA34D, #000000, 255)\n    hp_bg = bg\n    hp_fill = fill\n    \
             hp_label = ui.bar_label(x, y, 0.01)\n    hp_label.text = \"{hp}/100\"\n  }\n  \
             on run {\n    ui.bar_update(hp_fill, hp, 100, 0.1, 0.01)\n  }\n}\n\
             every frame {\n  ui.keep_alive(hp_hud)\n}\n",
        ),
        (
            "b",
            "var shown = true\nvar hello_t: ui\n\
             screen hello_hud {\n  on load {\n    hello_t = ui.text_at(\"Hello\", 0.4, 0.3)\n  }\n  \
             on run {\n    ui.show(hello_t, shown)\n  }\n}\n\
             every frame {\n  ui.keep_alive(hello_hud)\n}\n",
        ),
    ]);
    assert_eq!(lowered.presentations.len(), 2, "one screen per feature, no merged HUD: {:?}", lowered.presentations);
    let a = lowered.presentations.iter().find(|p| p.name == "uw_a_hp_hud").expect("feature a's hud screen");
    // top_right of 0.1x0.01: ui.bar(x, y, 0.1, 0.01, …) reaches the helper as 100x10 fixed point.
    let bar_call = a.on_load.iter().find(|op| op.name == "call_script" && op.args[0] == Arg::Name("script_uw_ui_bar".to_owned()))
        .expect("ui.bar called");
    assert_eq!(bar_call.args[3], Arg::Int(100), "{bar_call:?}");
    assert_eq!(bar_call.args[4], Arg::Int(10), "{bar_call:?}");
    assert!(
        a.on_run.iter().any(|op| op.name == "call_script"
            && op.args[0] == Arg::Name("script_uw_ui_bar_update".to_owned())
            && op.args[1] == global("$uw_a_hp_fill")),
        "the fill is updated every frame: {:?}",
        a.on_run
    );
    let b = lowered.presentations.iter().find(|p| p.name == "uw_b_hello_hud").expect("feature b's hud screen");
    assert!(
        b.on_run.iter().any(|op| op.name == "call_script"
            && op.args[0] == Arg::Name("script_uw_ui_show".to_owned())
            && op.args[1] == global("$uw_b_hello_t")),
        "visible = shown is ui.show in on run: {:?}",
        b.on_run
    );
    let f = frame(&lowered);
    for kept in ["prsnt_uw_a_hp_hud", "prsnt_uw_b_hello_hud"] {
        assert!(
            f.iter().any(|op| op.name == "call_script"
                && op.args == [Arg::Name("script_uw_ui_keep_alive".to_owned()), Arg::Name(kept.to_owned())]),
            "every frame keeps {kept} up: {f:?}"
        );
    }
}

#[test]
fn the_old_declarative_ui_items_are_refused_with_their_replacements() {
    let msg = parse_err(&[("a", "ui.bar b {\n  value = 1\n}\n")]);
    assert!(msg.contains("`ui.bar <name> { … }` is gone"), "{msg}");
    assert!(msg.contains("`ui.bar(x, y, w, h, color, background, alpha)`"), "{msg}");
    assert!(msg.contains("`ui.bar_update(fill, value, max, w, h)`") && msg.contains("`ui.bar_label(x, y, h)`"), "{msg}");
    assert!(msg.contains("`ui.keep_alive(<screen>)`"), "{msg}");
    let msg = parse_err(&[("a", "ui.text t {\n  label = \"x\"\n}\n")]);
    assert!(msg.contains("`ui.text <name> { … }` is gone"), "{msg}");
    assert!(msg.contains("`ui.text_at(label, x, y)`"), "{msg}");
    let msg = parse_err(&[("a", "ui.button go {\n  label = \"Go\"\n}\n")]);
    assert!(msg.contains("`ui.button_at(label, x, y)`"), "{msg}");
    let msg = parse_err(&[("a", "ui.panel p {\n  label = \"x\"\n}\n")]);
    assert!(msg.contains("`ui.panel(x1, y1, x2, y2)`"), "{msg}");
}

#[test]
fn keys_fire_on_the_edge_inside_the_frame() {
    let lowered = lower_ok(&[(
        "keys",
        "var n = 0\non key.pressed(q) {\n  n += 1\n}\non key.pressed(kick) when n < 3 {\n  n = 0\n}\n\
         on key.released(alt) {\n  n -= 1\n}\n",
    )]);
    let frame = frame(&lowered);
    assert!(has(frame, "key_clicked", &[Arg::Name("key_q".into())]), "a keyboard key");
    assert!(has(frame, "game_key_clicked", &[Arg::Name("gk_kick".into())]), "a game control the player can rebind");
    assert!(frame.iter().any(|op| op.name == "lt"), "`when` is a condition of the block");
    // Released: down this frame? remember it, then fire when it was down and is not any more.
    let down = frame.iter().position(|op| op.name == "key_is_down").expect("alt state");
    assert_eq!(frame[down].args, vec![Arg::Name("key_left_alt".into())], "`alt` is the `key.held` alias");
    let previous = global("$uw_keys_key0");
    let saved = frame.iter().position(|op| op.name == "assign" && op.args[0] == previous).expect("state saved");
    let fired = frame.iter().position(|op| op.name == "val_sub").expect("body");
    assert!(saved < fired, "the state is saved before the body runs");
    assert_eq!(lowered.mission_triggers.len(), 2, "keys add no trigger");
    let whats: Vec<&str> = lowered.schedule.iter().map(|s| s.what.as_str()).collect();
    assert_eq!(whats, vec!["on key.pressed(q)", "on key.pressed(kick)", "on key.released(alt)"]);

    let msg = lower_err(&[("a", "on key.pressed(nothing) {\n}\n")]);
    assert!(msg.contains("neither `key_nothing` nor `gk_nothing`"), "{msg}");
    let msg = lower_err(&[("a", "on key.pressed {\n}\n")]);
    assert!(msg.contains("needs the key"), "{msg}");
    let msg = lower_err(&[("a", "var n = 0\non key.pressed(q) {\n  n += 1 per second\n}\n")]);
    assert!(msg.contains("only makes sense in a continuous block"), "{msg}");
}

#[test]
fn label_with_values_opens_filled_and_follows_them_every_frame() {
    let lowered = lower_ok(&[(
        "a",
        "var stamina = 100\nvar st_t: ui\nvar sb_fill: ui\nvar sb_label: ui\n\
         screen hud {\n  on load {\n    st_t = ui.text_at(\"Stamina: {stamina}\", 0.02, 0.7)\n    \
         let (bg, fill) = ui.bar(0.02, 0.66, 0.22, 0.014, #3FA34D, #000000, 255)\n    sb_fill = fill\n    \
         sb_label = ui.bar_label(0.02, 0.66, 0.014)\n    sb_label.text = \"{stamina}/100\"\n  }\n  \
         on run {\n    st_t.text = \"Stamina: {stamina}\"\n    sb_label.text = \"{stamina}/100\"\n  }\n}\n",
    )]);
    assert_eq!(lowered.presentations.len(), 1, "one screen, no merged HUD: {:?}", lowered.presentations);
    let p = &lowered.presentations[0];
    assert_eq!(p.name, "uw_a_hud");
    // The bar label's opening text is written onto its overlay in on load.
    assert!(
        p.on_load.iter().any(|op| op.name == "overlay_set_text" && op.args[0] == global("$uw_a_sb_label")),
        "the bar label opens filled: {:?}",
        p.on_load
    );
    let refreshed =
        |overlay: &Arg| p.on_run.iter().any(|op| op.name == "overlay_set_text" && op.args.first() == Some(overlay));
    assert!(refreshed(&global("$uw_a_st_t")) && refreshed(&global("$uw_a_sb_label")), "both labels follow their values every frame");
}

#[test]
fn fixed_label_is_not_rewritten_every_frame() {
    let lowered = lower_ok(&[(
        "a",
        "var hello_t: ui\nscreen hud {\n  on load {\n    hello_t = ui.text_at(\"Hello\", 0.02, 0.7)\n  }\n  \
         on run {\n    ui.show(hello_t, true)\n  }\n}\n",
    )]);
    let p = &lowered.presentations[0];
    assert!(!p.on_run.iter().any(|op| op.name == "overlay_set_text"), "a fixed label is written once, in on load: {:?}", p.on_run);
}
