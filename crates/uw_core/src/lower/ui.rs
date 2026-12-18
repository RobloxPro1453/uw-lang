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

use super::*;

/// What written code is being lowered right now, for engine rules that depend on the screen context
/// (a presentation's triggers, a game menu's blocks, or code outside both).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum CodeContext {
    #[default]
    Other,
    /// A `screen`'s handler: one presentation trigger (`ti_on_presentation_*`).
    Screen,
    /// A game menu's blocks: `menu`'s `on enter`, its option conditions/consequences, an
    /// `on menu.<name>.enter` block, or an `extend menu.<name>` option.
    Menu,
}

impl Ctx<'_> {
    /// Runs `f` with `context` as the code context, restoring the previous one even when `f` fails.
    pub(super) fn in_code_context<T>(
        &mut self,
        context: CodeContext,
        f: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let previous = std::mem::replace(&mut self.code_context, context);
        let result = f(self);
        self.code_context = previous;
        result
    }

    /// Checks an emitted operation against the context it is written in. Warnings only: the
    /// operation itself is the kit's own word and stays in the output.
    pub(super) fn note_engine_context(&mut self, name: &str, span: Span) {
        if span.line == 0 {
            return;
        }
        let message = match (name, self.code_context) {
            ("change_screen_map", CodeContext::Screen) => {
                "`screen.map()` inside a screen: a screen opened from a game menu comes back to that menu \
                 instead of the map (no Native presentation calls `change_screen_map`)\n\
                 help: close the screen with `presentation.duration = 0`, then leave with `screen.return()` \
                 (`change_screen_return`, as Native's `prsnt_retirement` does) or `jump()` to a menu whose \
                 `on enter` calls `screen.map()` (Native's `auto_return_to_map`)"
            }
            ("start_background_presentation", CodeContext::Menu) => {
                "`start_background()` (`start_background_presentation`) is documented for game menus only \
                 (header_operations.py:364), but Native never calls it and it is not a reliable way to show a \
                 screen from a menu\n\
                 help: show the screen with `.start()` (`start_presentation`) — Native opens its menu screens \
                 that way — and close it with `presentation.duration = 0`"
            }
            ("start_background_presentation", _) => {
                "`start_background()` (`start_background_presentation`) can only be used in game menus \
                 (header_operations.py:364), and Native never calls it, so no screen appears here\n\
                 help: show the screen with `.start()` (`start_presentation`) instead; inside a game menu it \
                 opens over the menu"
            }
            _ => return,
        };
        let warning = self.error(span, message);
        if !self
            .item_warnings
            .iter()
            .any(|w| w.file == warning.file && w.line == warning.line && w.message == warning.message)
        {
            self.item_warnings.push(warning);
        }
    }
}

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
    fn screen_map_inside_a_screen_warns_and_names_the_native_way_out() {
        let source = "screen board {\n  on event_state_change(o) {\n    presentation.duration = 0\n    screen.map()\n  }\n}\n";
        let lowered = lower_kit(source);
        let map = &lowered.presentations[0].others[0].1;
        assert!(
            map.iter().any(|op| op.name == "change_screen_map"),
            "the kit word is still lowered as written: {map:?}"
        );
        assert!(
            map.iter().any(|op| op.name == "presentation_set_duration" && op.args == [Arg::Int(0)]),
            "{map:?}"
        );
        let warnings: Vec<_> = lowered
            .warnings
            .iter()
            .filter(|w| w.message.contains("`screen.map()` inside a screen"))
            .collect();
        assert_eq!(warnings.len(), 1, "{:?}", lowered.warnings);
        let warning = warnings[0];
        assert_eq!(warning.line, 4);
        assert!(warning.span.is_some());
        assert!(warning.message.contains("screen.return()"), "{warning}");
        assert!(warning.message.contains("prsnt_retirement"), "{warning}");
        assert!(warning.message.contains("on enter"), "{warning}");
    }

    #[test]
    fn screen_return_inside_a_screen_is_the_native_way_out_and_does_not_warn() {
        let source = "screen board {\n  on event_state_change(o) {\n    presentation.duration = 0\n    screen.return()\n  }\n}\n";
        let lowered = lower_kit(source);
        let event = &lowered.presentations[0].others[0].1;
        assert!(
            event.iter().any(|op| op.name == "change_screen_return"),
            "screen.return() is change_screen_return: {event:?}"
        );
        assert!(
            lowered.warnings.iter().all(|w| !w.message.contains("inside a screen")),
            "{:?}",
            lowered.warnings
        );
    }

    #[test]
    fn start_background_inside_a_menu_warns_and_suggests_start() {
        let source = "screen panel {\n  on load {\n    let a = 1\n  }\n}\n\
                      menu hub {\n  text = \"Hub\"\n  option show \"Show\" {\n    panel.start_background()\n  }\n}\n";
        let lowered = lower_kit(source);
        let option = &lowered.menus[0].options[0];
        assert!(
            option
                .consequence
                .iter()
                .any(|op| op.name == "start_background_presentation"),
            "the kit word is still lowered as written: {:?}",
            option.consequence
        );
        let warnings: Vec<_> = lowered
            .warnings
            .iter()
            .filter(|w| w.message.contains("start_background_presentation"))
            .collect();
        assert_eq!(warnings.len(), 1, "{:?}", lowered.warnings);
        let warning = warnings[0];
        assert_eq!(warning.line, 9);
        assert!(warning.span.is_some());
        assert!(warning.message.contains("not a reliable way to show a screen from a menu"), "{warning}");
        assert!(warning.message.contains("`.start()` (`start_presentation`)"), "{warning}");
        assert!(warning.message.contains("presentation.duration = 0"), "{warning}");
    }

    #[test]
    fn start_background_outside_a_menu_warns_that_it_is_menu_only() {
        let source = "screen panel {\n  on load {\n    let a = 1\n  }\n}\n\
                      fn show() {\n  panel.start_background()\n}\n";
        let lowered = lower_kit(source);
        let warnings: Vec<_> = lowered
            .warnings
            .iter()
            .filter(|w| w.message.contains("start_background_presentation"))
            .collect();
        assert_eq!(warnings.len(), 1, "{:?}", lowered.warnings);
        let warning = warnings[0];
        assert_eq!(warning.line, 7);
        assert!(warning.message.contains("can only be used in game menus"), "{warning}");
        assert!(warning.message.contains("`.start()` (`start_presentation`)"), "{warning}");
    }

    #[test]
    fn a_menu_enter_block_is_menu_context_and_may_map_out() {
        let source = "on menu.camp.enter {\n  screen.map()\n}\n";
        let lowered = lower_kit(source);
        let appended: Vec<_> = lowered
            .menu_appends
            .iter()
            .flat_map(|(_, ops)| ops.iter())
            .filter(|op| op.name == "change_screen_map")
            .collect();
        assert_eq!(appended.len(), 1, "{:?}", lowered.menu_appends);
        assert!(
            lowered.warnings.iter().all(|w| !w.message.contains("`screen.map()` inside a screen")),
            "a menu enter block is not a presentation: {:?}",
            lowered.warnings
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
