//! Always-up HUD screens: an ordinary `screen` drawn with the `std/ui.uw` helpers (`ui.bar`,
//! `ui.text_at`, `ui.panel`, …) in its `on load`/`on run`, kept up by `ui.keep_alive` from an
//! `every frame` block. The compiler builds no hidden HUD presentation of its own any more: the
//! declarative `ui.bar <name> { … }` / `ui.text <name> { … }` items are gone (the parser refuses
//! them, naming these helpers), and the screen-units numbers the helpers divide by 1000 — screen
//! 1000x750, margin 20, white plane 1/50 of a unit, label gap 4 — live in `std/ui.uw` as ordinary
//! UW. The engine shows ONE presentation at a time, so `keep_alive` cannot defer to everything
//! else inside the helper: the owning feature guards its call while its own other screen must
//! win (`if not game.is_presentation_active(<screen>) { ui.keep_alive(<hud>) }`), exactly as the
//! `std/ui.uw` doc there says.

#[cfg(test)]
mod tests {
    use crate::lower::{lower, CoreData};
    use crate::{Arg, Lowered};

    fn kit_atlas() -> uw_atlas::Atlas {
        uw_atlas::Atlas::from_path(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/atlas_kit.json"))
            .expect("atlas_kit fixture")
    }

    fn lower_kit(source: &str) -> Lowered {
        let file = crate::parse("c", "features/c.uw", source).expect("parses");
        let data = CoreData::builtin().expect("builtin CoreData");
        lower(&[file], &kit_atlas(), &data).unwrap_or_else(|e| panic!("lower failed: {e:?}"))
    }

    #[test]
    fn std_keep_alive_restarts_a_plain_screen_from_every_frame() {
        let source = "screen hud {\n  on load {\n    let a = 1\n  }\n}\nscreen calc {\n  on load {\n    let b = 2\n  }\n}\n\
                      every frame {\n  ui.keep_alive(hud)\n}\n";
        let lowered = lower_kit(source);
        let keep_alive = &lowered
            .scripts
            .iter()
            .find(|(name, _)| name == "uw_ui_keep_alive")
            .expect("used std keep_alive is built")
            .1;
        let guard = keep_alive
            .iter()
            .find(|op| op.name == "is_presentation_active")
            .expect("keep_alive asks whether the screen is up");
        assert!(guard.neg, "{keep_alive:?}");
        assert_eq!(guard.args, [Arg::Local(":p".to_owned())], "{keep_alive:?}");
        let start = keep_alive
            .iter()
            .find(|op| op.name == "start_presentation")
            .expect("keep_alive starts the screen");
        assert_eq!(start.args, [Arg::Local(":p".to_owned())], "{keep_alive:?}");
        let frame = &lowered
            .scripts
            .iter()
            .find(|(name, _)| name == "uw_mission_frame")
            .expect("mission frame")
            .1;
        assert!(
            frame.iter().any(|op| op.name == "call_script"
                && op.args == [Arg::Name("script_uw_ui_keep_alive".to_owned()), Arg::Name("prsnt_uw_c_hud".to_owned())]),
            "every frame keeps the hud screen up: {frame:?}"
        );
    }

    #[test]
    fn std_keep_alive_is_left_out_when_nobody_calls_it() {
        let lowered = lower_kit("screen hud {\n  on load {\n    let a = 1\n  }\n}\n");
        assert!(
            !lowered.scripts.iter().any(|(name, _)| name == "uw_ui_keep_alive"),
            "an unused std function is not built"
        );
    }
}
