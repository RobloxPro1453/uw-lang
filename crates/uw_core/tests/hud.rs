//! D3 §4): the HUD as ONE hidden presentation, `ui.bar` / `ui.text`, and
//! `on key.pressed` / `on key.released` in the mission dispatcher.

mod common;

use common::{lower_err, lower_ok};
use uw_core::lower::time::{report, MISSION_FRAME};
use uw_core::lower::ui::HUD;
use uw_core::{Arg, Lowered, Op, Presentation};

fn hud(lowered: &Lowered) -> &Presentation {
    assert_eq!(lowered.presentations.len(), 1, "one HUD presentation: {:?}", lowered.presentations);
    let p = &lowered.presentations[0];
    assert_eq!(p.name, HUD);
    p
}

fn frame(lowered: &Lowered) -> &[Op] {
    &lowered.scripts.iter().find(|(name, _)| name == MISSION_FRAME).expect("mission frame").1
}

fn has(ops: &[Op], name: &str, args: &[Arg]) -> bool {
    ops.iter().any(|op| op.name == name && op.args == args)
}

fn global(name: &str) -> Arg {
    Arg::Global(name.to_owned())
}

fn pos1() -> Arg {
    Arg::Name("pos1".to_owned())
}

/// `position_set_x pos1 x`, `position_set_y pos1 y`, then `setter overlay pos1`.
fn placed(ops: &[Op], setter: &str, overlay: &Arg, x: i64, y: i64) -> bool {
    ops.windows(3).any(|w| {
        w[0].name == "position_set_x"
            && w[0].args == [pos1(), Arg::Int(x)]
            && w[1].name == "position_set_y"
            && w[1].args == [pos1(), Arg::Int(y)]
            && w[2].name == setter
            && w[2].args == [overlay.clone(), pos1()]
    })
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
fn parts_of_many_features_share_the_presentation() {
    let lowered = lower_ok(&[
        ("a", "var hp = 50\nui.bar hp_bar {\n  value = hp\n  position = top_right\n  size = (100, 10)\n}\n"),
        ("b", "var shown = true\nui.text hello {\n  label = \"Hello\"\n  position = (400, 300)\n  visible = shown\n}\n"),
    ]);
    let p = hud(&lowered);
    // top_right: x = 1000 − 20 − 100, y = 750 − 20 − 10.
    assert!(placed(&p.on_load, "overlay_set_position", &global("$uw_hud_hp_bar_bg"), 880, 720));
    let text = global("$uw_hud_hello_text");
    assert!(placed(&p.on_load, "overlay_set_position", &text, 400, 300));
    let display = p.on_run.iter().find(|op| op.name == "overlay_set_display").expect("visible = shown");
    assert_eq!(display.args[0], text);
    // Max 0 cannot stop the frame: the division is guarded.
    assert!(p.on_run.iter().any(|op| op.name == "neq"));
}

#[test]
fn ui_mistakes_are_explained() {
    let msg = lower_err(&[("a", "ui.bar b {\n  value = 1\n  colour = #FFFFFF\n}\n")]);
    assert!(msg.contains("has no property `colour`"), "{msg}");
    let msg = lower_err(&[("a", "ui.bar b {\n  max = 1\n}\n")]);
    assert!(msg.contains("needs `value = …`"), "{msg}");
    let msg = lower_err(&[("a", "ui.bar b {\n  value = 1\n  position = middle\n}\n")]);
    assert!(msg.contains("`position` is an anchor"), "{msg}");
    let msg = lower_err(&[("a", "ui.button go {\n  label = \"Go\"\n}\n")]);
    assert!(msg.contains("`ui.button` is not lowered yet"), "{msg}");
    let msg = lower_err(&[("a", "ui.text t {\n  label = \"x\"\n}\n"), ("b", "ui.text t {\n  label = \"y\"\n}\n")]);
    assert!(msg.contains("a ui part named `t` already exists"), "{msg}");
    let msg = lower_err(&[("a", "ui.bar b {\n  value = 1\n  alpha = 150%\n}\n")]);
    assert!(msg.contains("from 0% to 100%"), "{msg}");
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
        "var stamina = 100\nui.text st {\n  label = \"Stamina: {stamina}\"\n}\nui.bar sb {\n  value = stamina\n  label = \"{stamina}/100\"\n}\n",
    )]);
    let p = hud(&lowered);
    let text = global("$uw_hud_st_text");
    let label = global("$uw_hud_sb_label");
    let opened = |overlay: &Arg| {
        p.on_load.iter().position(|op| op.name == "create_text_overlay" && op.args[0] == *overlay).expect("created")
    };
    // The register the label names is filled before the overlay opens.
    let filled_before = |at: usize| {
        let Arg::Text(shown) = &p.on_load[at].args[1] else { panic!("text: {:?}", p.on_load[at]) };
        let reg: u8 = shown.split("{reg").nth(1).and_then(|rest| rest.split('}').next()).unwrap().parse().unwrap();
        p.on_load[..at].iter().any(|op| op.name == "assign" && op.args[0] == Arg::Reg(reg))
    };
    let (t, l) = (opened(&text), opened(&label));
    assert!(matches!(&p.on_load[t].args[1], Arg::Text(s) if s.starts_with("@Stamina: {reg")), "{:?}", p.on_load[t]);
    assert!(filled_before(t) && filled_before(l), "values filled before opening: {:?}", p.on_load);
    let all_run: Vec<&Op> = p.on_run.iter().chain(frame(&lowered).iter()).collect();
    let refreshed =
        |overlay: &Arg| all_run.iter().any(|op| op.name == "overlay_set_text" && op.args.first() == Some(overlay));
    assert!(refreshed(&text) && refreshed(&label), "both labels follow their values every frame");
}

#[test]
fn fixed_label_is_not_rewritten_every_frame() {
    let lowered = lower_ok(&[("a", "ui.text hello {\n  label = \"Hello\"\n}\n")]);
    let p = hud(&lowered);
    assert!(!p.on_run.iter().chain(frame(&lowered).iter()).any(|op| op.name == "overlay_set_text"));
}
