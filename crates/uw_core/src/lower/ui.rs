//! The HUD (CORE-v0 §5.3, §6; §4): every always-visible `ui.*` part of every feature
//! lives in ONE hidden presentation, `prsnt_uw_hud` (`prsntf_read_only | prsntf_manual_end_only`).
//!
//! - load: `set_fixed_point_multiplier 1000`, then each part's overlays (ids kept in `$uw_hud_<part>_*`
//!   globals), placed once; `presentation_set_duration 999999` keeps it up.
//! - run (every frame): each part's bound values (`value`, `max`, `visible`) are read again and the overlays
//!   updated.
//! - start (keep-alive): the mission dispatcher (`script_uw_mission_frame`) starts it whenever it is not
//!   active, which also brings it back after a full-screen window wiped it (maden ui-presentations,
//!   pattern 12). The engine shows ONE presentation at a time and has no "is any presentation active"
//!   question — only `is_presentation_active <id>` per id — so the restarter defers to an id list derived
//!   here, never written by the modder: every user `screen` in the build (`Ctx::defer_ids`: the declared
//!   `self.screens`, in their deterministic map order), then every Native presentation in the atlas'
//!   `presentations` table (`native_presentation_ids`, in kit order, deduplicated), the target itself
//!   excluded. Enumerating the kit table instead of hand-picking the Native screens a mission can show is
//!   the point: a hand list would guess at names and miss one (fighting it closes it), while the table is
//!   the kit's own list — 49 ids in MS 1.171, so a HUD build pays one `is_presentation_active` per id per
//!   frame while nothing is up (the block is skipped as soon as one guard fails). A plain `screen { … }`
//!   has no such automatic restarter (closing one on purpose must stay closed); its UW spelling is
//!   `ui.keep_alive` in `std/ui.uw`, called from `every frame`, with the owning feature guarding the call
//!   while another screen must win. `keep_up_ops` is the shared builder both spellings mirror.
//!
//! Screen units: x 0..1000, y 0..750 (Native presentations put the top edge at 750). A `mesh_white_plane`
//! overlay is 1/50 of a screen unit at size 1 (Native scales it by 50 per unit: `16500` → 330 units wide,
//! module_presentations.py, multiplayer stats table).
//!
//! The same creation and placement also exists as ordinary UW in `std/ui.uw` (C6.2), for a `screen`'s
//! `on load`/`on run`: `panel` (the white plane, `PLANE_SCALE`), the nine anchors of `ui_position`
//! (`bottom_left` … `top_right`, `MARGIN` 20 → 0.02), `bar`/`bar_update`/`bar_label` (`bar`/`bar_run`,
//! `LABEL_GAP` 4 → 0.004), `text_at`/`button_at` (`text_part`; the `image`/`button`/`panel` items above
//! stay unlowered here) and `show` (`visibility`). The declarative items keep lowering here — one HUD
//! presentation, byte-identical — until C6.3 removes them; the std spellings are the replacement.

use std::collections::BTreeSet;

use uw_atlas::Atlas;

use crate::ast::{Expr, Ident, Span, TextPart};
use crate::{Arg, Error, Op};

use super::{normalize_op_name, Ctx};

/// The HUD presentation (without the `prsnt_` prefix).
pub const HUD: &str = "uw_hud";
/// Screen size in presentation units.
pub const SCREEN_W: i64 = 1000;
pub const SCREEN_H: i64 = 750;
/// Gap between an anchored part and the screen edge.
pub const MARGIN: i64 = 20;
/// `mesh_white_plane` size per screen unit.
pub const PLANE_SCALE: i64 = 50;
/// Space between a bar and its label.
const LABEL_GAP: i64 = 4;

/// The overlays and per-frame updates of one part.
#[derive(Debug, Clone, Default)]
pub(crate) struct HudPart {
    pub name: String,
    pub load: Vec<Op>,
    pub run: Vec<Op>,
}

/// Properties a part accepts (CORE-v0 §6, the ones lowered in v0).
const BAR_PROPS: &[&str] = &["value", "max", "position", "size", "color", "alpha", "background", "label", "visible"];
const TEXT_PROPS: &[&str] = &["position", "color", "alpha", "label", "font_size", "visible"];

/// A part's load/run operations are built into plain vectors here, ahead of any `Ctx` block, and the HUD
/// presentation is finished in `hud_presentation` (no span, no error to return): no atlas is reachable on
/// this path, so the name gets the shared `lt`/`neq`/`le` normalization and nothing more (F9).
fn op(name: &str, args: Vec<Arg>) -> Op {
    let (name, neg) = normalize_op_name(name, false);
    Op { name, args, neg, this_or_next: false }
}

fn pos1() -> Arg {
    Arg::Name("pos1".to_owned())
}

/// Every Native presentation id in the atlas' `presentations` table, in kit order, deduplicated: the
/// restarter's "never fight these" set. The table is found by its ref tag (`prsnt`), falling back to its
/// name; an entry without an id is rebuilt from the table's prefix and its name, and one with neither
/// cannot be named, so it is skipped. An atlas with no such table (the small test atlases) gives an
/// empty list: nothing Native is known to fight.
fn native_presentation_ids(atlas: &Atlas) -> Vec<String> {
    let Some(table) = atlas
        .table_for_tag("prsnt")
        .and_then(|name| atlas.tables.get(name))
        .or_else(|| atlas.tables.get("presentations"))
    else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for entry in &table.entries {
        let id = entry.id.clone().or_else(|| match (&table.id_prefix, &entry.name) {
            (Some(prefix), Some(name)) => Some(format!("{prefix}{name}")),
            _ => None,
        });
        if let Some(id) = id {
            if seen.insert(id.clone()) {
                out.push(id);
            }
        }
    }
    out
}

/// The ids a restarter for `target` (a full `prsnt_…` name) waits for, in check order: `user` first —
/// the modder's own screens, the likeliest to be up during a mission — then the Native `native` ones;
/// the target itself and repeats are dropped, so the result is the order the guards are emitted in.
fn defer_ids_from(target: &str, user: &[String], native: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    seen.insert(target.to_owned());
    for id in user.iter().chain(native) {
        if seen.insert(id.clone()) {
            out.push(id.clone());
        }
    }
    out
}

/// The keep-alive block for one presentation: start it when it is not active and none of `defer` is
/// (starting a presentation while another is up would close that one). `target` is a full `prsnt_…`
/// name; with an empty `defer` this is the original four operations.
fn keep_up_ops(target: &str, defer: &[String]) -> Vec<Op> {
    fn not_active(id: &str) -> Op {
        let (name, neg) = normalize_op_name("is_presentation_active", true);
        Op { name, args: vec![Arg::Name(id.to_owned())], neg, this_or_next: false }
    }
    let mut ops = vec![op("try_begin", vec![]), not_active(target)];
    ops.extend(defer.iter().map(|id| not_active(id)));
    ops.push(op("start_presentation", vec![Arg::Name(target.to_owned())]));
    ops.push(op("try_end", vec![]));
    ops
}

/// `overlay_set_position`/`overlay_set_size` through `pos1` (screen units are the fixed-point values).
fn place(ops: &mut Vec<Op>, overlay: &Arg, setter: &str, x: Arg, y: Arg) {
    ops.push(op("position_set_x", vec![pos1(), x]));
    ops.push(op("position_set_y", vec![pos1(), y]));
    ops.push(op(setter, vec![overlay.clone(), pos1()]));
}

impl Ctx<'_> {
    /// `ui.<part> <name> { … }`.
    pub(crate) fn ui_item(&mut self, part: &Ident, name: &Ident, props: &[(Ident, Expr)], span: Span) -> Result<(), Error> {
        let allowed = match part.text.as_str() {
            "bar" => BAR_PROPS,
            "text" => TEXT_PROPS,
            "image" | "button" | "panel" => {
                return Err(self.error(part.span, &format!("`ui.{}` is not lowered yet (v0 has bar and text)", part.text)))
            }
            other => {
                return Err(self.error(part.span, &format!("unknown ui part `{other}` (bar, text, image, button, panel)")))
            }
        };
        let mut seen: Vec<&str> = Vec::new();
        for (key, _) in props {
            if !allowed.contains(&key.text.as_str()) {
                return Err(self.error(
                    key.span,
                    &format!("`ui.{}` has no property `{}` (it has: {})", part.text, key.text, allowed.join(", ")),
                ));
            }
            if seen.contains(&key.text.as_str()) {
                return Err(self.error(key.span, &format!("`{}` is given twice", key.text)));
            }
            seen.push(&key.text);
        }
        if self.hud.iter().any(|p| p.name == name.text) {
            return Err(self.error(name.span, &format!("a ui part named `{}` already exists", name.text)));
        }
        let prop = |key: &str| props.iter().find(|(k, _)| k.text == key).map(|(_, e)| e);
        let built = match part.text.as_str() {
            "bar" => self.bar(name, &prop, span)?,
            _ => self.text_part(name, &prop, span)?,
        };
        self.hud.push(built);
        Ok(())
    }

    fn bar<'e>(&mut self, name: &Ident, prop: &dyn Fn(&str) -> Option<&'e Expr>, span: Span) -> Result<HudPart, Error> {
        let Some(value) = prop("value") else {
            return Err(self.error(span, &format!("`ui.bar {}` needs `value = …`", name.text)));
        };
        let (w, h) = match prop("size") {
            Some(e) => self.ui_pair(e, "size")?,
            None => (200, 12),
        };
        let (x, y) = self.ui_position(prop("position"), w, h)?;
        let color = match prop("color") {
            Some(e) => self.ui_color(e)?,
            None => 0x3FA34D,
        };
        let background = match prop("background") {
            Some(e) => self.ui_color(e)?,
            None => 0x000000,
        };
        let alpha = match prop("alpha") {
            Some(e) => self.ui_alpha(e)?,
            None => 0xFF,
        };
        let plane = self.literal("mesh_white_plane", span)?;
        let g = |suffix: &str| Arg::Global(format!("$uw_hud_{}_{suffix}", name.text));
        let (bg, fill, label) = (g("bg"), g("fill"), g("label"));
        let mut load = Vec::new();
        load.push(op("create_mesh_overlay", vec![bg.clone(), plane.clone()]));
        load.push(op("overlay_set_color", vec![bg.clone(), Arg::Int(background)]));
        load.push(op("overlay_set_alpha", vec![bg.clone(), Arg::Int(alpha / 2)]));
        place(&mut load, &bg, "overlay_set_position", Arg::Int(x), Arg::Int(y));
        place(&mut load, &bg, "overlay_set_size", Arg::Int(w * PLANE_SCALE), Arg::Int(h * PLANE_SCALE));
        load.push(op("create_mesh_overlay", vec![fill.clone(), plane]));
        load.push(op("overlay_set_color", vec![fill.clone(), Arg::Int(color)]));
        load.push(op("overlay_set_alpha", vec![fill.clone(), Arg::Int(alpha)]));
        place(&mut load, &fill, "overlay_set_position", Arg::Int(x), Arg::Int(y));
        let mut overlays = vec![bg, fill.clone()];
        let mut live = None;
        if let Some(text) = prop("label") {
            let (prep, text, parts) = self.ui_text(text)?;
            live = parts;
            load.extend(prep);
            load.push(op("create_text_overlay", vec![label.clone(), text]));
            load.push(op("overlay_set_color", vec![label.clone(), Arg::Int(0xFFFFFF)]));
            place(&mut load, &label, "overlay_set_position", Arg::Int(x), Arg::Int(y + h + LABEL_GAP));
            overlays.push(label.clone());
        }

        // Every frame: fill width = w × value ÷ max, clamped to the bar.
        self.begin_block();
        let result = self
            .bar_run(value, prop("max"), &fill, w, h, prop("visible"), &overlays)
            .and_then(|()| self.live_text(&label, live.as_deref(), span));
        let run = self.end_block();
        result?;
        Ok(HudPart { name: name.text.clone(), load, run })
    }

    #[allow(clippy::too_many_arguments)]
    fn bar_run(
        &mut self,
        value: &Expr,
        max: Option<&Expr>,
        fill: &Arg,
        w: i64,
        h: i64,
        visible: Option<&Expr>,
        overlays: &[Arg],
    ) -> Result<(), Error> {
        let span = value.span();
        self.emit("try_begin", Vec::new(), span)?;
        let value = self.expr(value)?;
        let max = match max {
            Some(max) => self.expr(max)?,
            None => Arg::Int(100_000), // 100 in thousandths
        };
        let width = self.temp();
        self.emit("store_mul", vec![width.clone(), value, Arg::Int(w * PLANE_SCALE)], span)?;
        // A max of 0 would stop the frame's operations; the bar then shows empty.
        self.emit("try_begin", Vec::new(), span)?;
        self.emit("neq", vec![max.clone(), Arg::Int(0)], span)?;
        self.emit("val_div", vec![width.clone(), max], span)?;
        self.emit("else_try", Vec::new(), span)?;
        self.emit("assign", vec![width.clone(), Arg::Int(0)], span)?;
        self.emit("try_end", Vec::new(), span)?;
        self.emit("val_clamp", vec![width.clone(), Arg::Int(0), Arg::Int(w * PLANE_SCALE + 1)], span)?;
        self.emit("position_set_x", vec![pos1(), width], span)?;
        self.emit("position_set_y", vec![pos1(), Arg::Int(h * PLANE_SCALE)], span)?;
        self.emit("overlay_set_size", vec![fill.clone(), pos1()], span)?;
        self.emit("try_end", Vec::new(), span)?;
        self.visibility(visible, overlays)
    }

    fn text_part<'e>(&mut self, name: &Ident, prop: &dyn Fn(&str) -> Option<&'e Expr>, span: Span) -> Result<HudPart, Error> {
        let Some(text) = prop("label") else {
            return Err(self.error(span, &format!("`ui.text {}` needs `label = \"…\"`", name.text)));
        };
        let (prep, text, live) = self.ui_text(text)?;
        let (x, y) = self.ui_position(prop("position"), 200, 20)?;
        let color = match prop("color") {
            Some(e) => self.ui_color(e)?,
            None => 0xFFFFFF,
        };
        let overlay = Arg::Global(format!("$uw_hud_{}_text", name.text));
        let mut load = prep;
        load.push(op("create_text_overlay", vec![overlay.clone(), text]));
        load.push(op("overlay_set_color", vec![overlay.clone(), Arg::Int(color)]));
        if let Some(alpha) = prop("alpha") {
            let alpha = self.ui_alpha(alpha)?;
            load.push(op("overlay_set_alpha", vec![overlay.clone(), Arg::Int(alpha)]));
        }
        place(&mut load, &overlay, "overlay_set_position", Arg::Int(x), Arg::Int(y));
        if let Some(size) = prop("font_size") {
            let Expr::Percent { value, .. } = size else {
                return Err(self.error(size.span(), "`font_size` is a percent of the normal size (`80%`)"));
            };
            place(&mut load, &overlay, "overlay_set_size", Arg::Int(value * 10), Arg::Int(value * 10));
        }
        self.begin_block();
        let result = self
            .visibility(prop("visible"), std::slice::from_ref(&overlay))
            .and_then(|()| self.live_text(&overlay, live.as_deref(), span));
        let run = self.end_block();
        result?;
        Ok(HudPart { name: name.text.clone(), load, run })
    }

    /// `visible = expr`: every frame, each overlay of the part is shown (1) or hidden (0).
    fn visibility(&mut self, visible: Option<&Expr>, overlays: &[Arg]) -> Result<(), Error> {
        let Some(visible) = visible else { return Ok(()) };
        let flag = self.cond_value(visible)?;
        for overlay in overlays {
            self.emit("overlay_set_display", vec![overlay.clone(), flag.clone()], visible.span())?;
        }
        Ok(())
    }

    /// A position: an anchor word (`bottom_left`, `top_right`, `center`, …) or `(x, y)` in screen units.
    fn ui_position(&self, e: Option<&Expr>, w: i64, h: i64) -> Result<(i64, i64), Error> {
        let Some(e) = e else { return Ok((MARGIN, MARGIN)) };
        if let Expr::Path(path) = e {
            if path.parts.len() == 1 {
                let left = MARGIN;
                let right = SCREEN_W - MARGIN - w;
                let middle_x = (SCREEN_W - w) / 2;
                let bottom = MARGIN;
                let top = SCREEN_H - MARGIN - h;
                let middle_y = (SCREEN_H - h) / 2;
                let at = match path.parts[0].text.as_str() {
                    "bottom_left" => (left, bottom),
                    "bottom_right" => (right, bottom),
                    "bottom_center" => (middle_x, bottom),
                    "top_left" => (left, top),
                    "top_right" => (right, top),
                    "top_center" => (middle_x, top),
                    "center_left" => (left, middle_y),
                    "center_right" => (right, middle_y),
                    "center" => (middle_x, middle_y),
                    _ => (i64::MIN, 0),
                };
                if at.0 != i64::MIN {
                    return Ok(at);
                }
            }
        }
        if let Expr::Tuple { .. } = e {
            return self.ui_pair(e, "position");
        }
        Err(self.error(
            e.span(),
            "`position` is an anchor (bottom_left, bottom_center, bottom_right, center_left, center, center_right, \
             top_left, top_center, top_right) or `(x, y)` in screen units (x 0..1000, y 0..750)",
        ))
    }

    /// `(a, b)` of plain numbers (constants allowed), as whole screen units.
    fn ui_pair(&self, e: &Expr, what: &str) -> Result<(i64, i64), Error> {
        if let Expr::Tuple { items, .. } = e {
            if items.len() == 2 {
                let a = self.const_value(&items[0])?;
                let b = self.const_value(&items[1])?;
                return Ok((a / 1000, b / 1000));
            }
        }
        Err(self.error(e.span(), &format!("`{what}` is a pair of numbers: `(220, 14)`")))
    }

    fn ui_color(&self, e: &Expr) -> Result<i64, Error> {
        match self.resolve_const(e) {
            Expr::Color { rgb, .. } => Ok(i64::from(rgb)),
            _ => Err(self.error(e.span(), "a color is written `#3FA34D`")),
        }
    }

    /// `alpha = 80%` → 0..255.
    fn ui_alpha(&self, e: &Expr) -> Result<i64, Error> {
        match self.resolve_const(e) {
            Expr::Percent { value, .. } if (0..=100).contains(&value) => Ok(value * 255 / 100),
            _ => Err(self.error(e.span(), "`alpha` is a percent from 0% to 100%")),
        }
    }

    /// A label: its first text for the HUD's opening (with the operations that fill its values) and, when
    /// it shows values (`"Stamina: {stamina}"`), its parts, so every frame can show it again.
    fn ui_text(&mut self, e: &Expr) -> Result<(Vec<Op>, Arg, Option<Vec<TextPart>>), Error> {
        match self.resolve_const(e) {
            Expr::Text { parts, span } => {
                self.begin_block();
                let text = self.text_value(&parts, span);
                let prep = self.end_block();
                let live = parts.iter().any(|part| matches!(part, TextPart::Expr(_))).then_some(parts);
                Ok((prep, text?, live))
            }
            _ => Err(self.error(e.span(), "a label is a text: `\"Label text\"`")),
        }
    }

    /// Every frame: a label with values is written again, so it follows them.
    fn live_text(&mut self, overlay: &Arg, parts: Option<&[TextPart]>, span: Span) -> Result<(), Error> {
        let Some(parts) = parts else { return Ok(()) };
        let text = self.text_value(parts, span)?;
        self.emit("overlay_set_text", vec![overlay.clone(), text], span)
    }

    /// The presentation ids a keep-alive restarter for `target` (a full `prsnt_…` name) defers to:
    /// every user screen declared in the build (`self.screens`, collected by `declare` before any item
    /// is lowered, so the set is complete however the files are ordered), then every Native presentation
    /// in the atlas. See the module doc for why the Native list is enumerated whole.
    fn defer_ids(&self, target: &str) -> Vec<String> {
        let user: Vec<String> = self.screens.values().cloned().collect();
        let native = native_presentation_ids(self.atlas);
        defer_ids_from(target, &user, &native)
    }

    /// The HUD presentation and the ops that keep it up, or `None` when no feature declares a part.
    pub(crate) fn hud_presentation(&self) -> Option<(crate::Presentation, Vec<Op>)> {
        if self.hud.is_empty() {
            return None;
        }
        let mut on_load = vec![op("set_fixed_point_multiplier", vec![Arg::Int(1000)])];
        let mut on_run = vec![op("set_fixed_point_multiplier", vec![Arg::Int(1000)])];
        for part in &self.hud {
            on_load.extend(part.load.iter().cloned());
            on_run.extend(part.run.iter().cloned());
        }
        on_load.push(op("presentation_set_duration", vec![Arg::Int(999_999)]));
        let presentation = crate::Presentation {
            name: HUD.to_owned(),
            flags: vec!["prsntf_read_only".to_owned(), "prsntf_manual_end_only".to_owned()],
            mesh: None,
            on_load,
            on_run,
            others: Vec::new(),
        };
        // The engine shows one presentation at a time: while any other presentation is up, the HUD waits
        // (starting it would close that one) and comes back the frame after it closes. Which ids those
        // are is derived in `defer_ids`, not written by the modder.
        let prsnt = format!("prsnt_{HUD}");
        let keep_up = keep_up_ops(&prsnt, &self.defer_ids(&prsnt));
        Some((presentation, keep_up))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lower::{lower, CoreData};
    use crate::Lowered;

    fn names(ops: &[Op]) -> Vec<&str> {
        ops.iter().map(|op| op.name.as_str()).collect()
    }

    #[test]
    fn keep_up_with_no_defer_is_the_original_four_ops() {
        let ops = keep_up_ops("prsnt_uw_hud", &[]);
        assert_eq!(names(&ops), ["try_begin", "is_presentation_active", "start_presentation", "try_end"]);
        assert!(ops[1].neg && ops[1].args == [Arg::Name("prsnt_uw_hud".to_owned())], "{ops:?}");
        assert!(!ops[2].neg && ops[2].args == [Arg::Name("prsnt_uw_hud".to_owned())], "{ops:?}");
    }

    #[test]
    fn keep_up_guards_target_then_every_defer_in_order() {
        let defer = ["prsnt_uw_c_calc".to_owned(), "prsnt_battle".to_owned()];
        let ops = keep_up_ops("prsnt_uw_hud", &defer);
        let guards: Vec<&Arg> = ops
            .iter()
            .filter(|op| op.name == "is_presentation_active")
            .map(|op| &op.args[0])
            .collect();
        assert_eq!(
            guards,
            [
                &Arg::Name("prsnt_uw_hud".to_owned()),
                &Arg::Name("prsnt_uw_c_calc".to_owned()),
                &Arg::Name("prsnt_battle".to_owned())
            ],
            "{ops:?}"
        );
        assert!(ops.iter().filter(|op| op.name == "is_presentation_active").all(|op| op.neg), "{ops:?}");
        assert!(ops.iter().any(|op| op.name == "start_presentation" && !op.neg), "{ops:?}");
    }

    #[test]
    fn defer_ids_are_user_first_without_the_target_or_repeats() {
        let user = ["prsnt_uw_c_calc".to_owned(), "prsnt_uw_hud".to_owned()];
        let native = ["prsnt_battle".to_owned(), "prsnt_uw_c_calc".to_owned(), "prsnt_battle".to_owned()];
        assert_eq!(
            defer_ids_from("prsnt_uw_hud", &user, &native),
            ["prsnt_uw_c_calc".to_owned(), "prsnt_battle".to_owned()]
        );
    }

    fn atlas_with_presentations(ref_tag: Option<&str>) -> Atlas {
        let tag = ref_tag.map_or("null".to_owned(), |tag| format!("\"{tag}\""));
        let json = format!(
            r#"{{
  "schema": 1, "ops": [], "hooks": [], "ranges": [], "constants": [], "globals": [],
  "tables": {{ "presentations": {{
    "module": "module_presentations.py", "var": "presentations", "id_file": null,
    "id_prefix": "prsnt_", "ref_tag": {tag},
    "entries": [
      {{"index": 0, "name": "battle", "id": "prsnt_battle", "dup": null, "line": null, "value": "prsnt_battle"}},
      {{"index": 1, "name": "sliders", "id": null, "dup": null, "line": null, "value": null}},
      {{"index": 2, "name": "battle", "id": "prsnt_battle", "dup": null, "line": null, "value": null}},
      {{"index": 3, "name": null, "id": null, "dup": null, "line": null, "value": null}}
    ]
  }} }}
}}"#
        );
        Atlas::from_str(&json).expect("the small atlas is valid")
    }

    #[test]
    fn native_presentations_come_from_the_atlas_table_in_kit_order() {
        // By the table's ref tag, as in the kit dump, and by its name when a dump has no tag.
        for tag in [Some("prsnt"), None] {
            assert_eq!(
                native_presentation_ids(&atlas_with_presentations(tag)),
                ["prsnt_battle".to_owned(), "prsnt_sliders".to_owned()],
                "ref_tag {tag:?}"
            );
        }
        let bare = Atlas::from_str(
            r#"{"schema": 1, "ops": [], "hooks": [], "ranges": [], "constants": [], "globals": [], "tables": {}}"#,
        )
        .expect("the bare atlas is valid");
        assert!(native_presentation_ids(&bare).is_empty(), "no presentations table, nothing to fight");
    }

    fn kit_atlas() -> Atlas {
        Atlas::from_path(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/atlas_kit.json"))
            .expect("atlas_kit fixture")
    }

    fn lower_kit(source: &str) -> Lowered {
        let file = crate::parse("c", "features/c.uw", source).expect("parses");
        let data = CoreData::builtin().expect("builtin CoreData");
        lower(&[file], &kit_atlas(), &data).unwrap_or_else(|e| panic!("lower failed: {e:?}"))
    }

    #[test]
    fn hud_keep_up_defers_to_user_screens_then_every_native_presentation() {
        let lowered = lower_kit(
            "screen calc {\n  on load {\n    let a = 1\n  }\n}\nui.text hp {\n  label = \"x\"\n  position = top_left\n}\n",
        );
        let frame = &lowered
            .scripts
            .iter()
            .find(|(name, _)| name == "uw_mission_frame")
            .expect("mission frame")
            .1;
        let guards: Vec<String> = frame
            .iter()
            .filter(|op| op.name == "is_presentation_active" && op.neg)
            .map(|op| match &op.args[0] {
                Arg::Name(id) => id.clone(),
                other => panic!("a guard names a presentation, not {other:?}"),
            })
            .collect();
        assert_eq!(guards[0], "prsnt_uw_hud", "the target first: {guards:?}");
        assert_eq!(guards[1], "prsnt_uw_c_calc", "then the user's own screen: {guards:?}");
        assert_eq!(guards[2], "prsnt_game_credits", "then the kit table in kit order: {guards:?}");
        let unique: BTreeSet<&String> = guards.iter().collect();
        assert_eq!(unique.len(), guards.len(), "no id guarded twice: {guards:?}");
        // MS 1.171's 49 Native presentations, each once, after the target and the user screen.
        assert_eq!(guards.len(), 51, "{guards:?}");
        for native in ["prsnt_battle", "prsnt_sliders", "prsnt_multiplayer_ccoop_victory_message"] {
            assert!(guards.iter().any(|id| id == native), "{native} guarded: {guards:?}");
        }
        let first = frame.iter().position(|op| op.name == "is_presentation_active").expect("guard");
        assert_eq!(frame[first - 1].name, "try_begin", "{frame:?}");
        let start = first + guards.len();
        assert_eq!(frame[start].name, "start_presentation", "{frame:?}");
        assert_eq!(frame[start].args, [Arg::Name("prsnt_uw_hud".to_owned())]);
        assert_eq!(frame[start + 1].name, "try_end", "{frame:?}");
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
