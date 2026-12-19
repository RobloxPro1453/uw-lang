//! Layout model tests for `uw_sim::ui` (U07): calibration single source, visible rectangles,
//! engine dx compensation, kind sizes, ignored attributes, screen bounds, overlaps, dark
//! backgrounds, containers, and one real `std/ui.uw` lowering through the compiler bridge.

mod common;

use std::path::Path;

use common::bridge::compile_fresh;
use uw_sim::ui::{
    self, layout_overlays, visible_rect, Calibration, Rect, Side, TEXT_CHAR_WIDTH, TEXT_LINE_HEIGHT,
};
use uw_sim::{Arg, Op, Overlay, Pos, PresentationTriggers};

fn eps_eq(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

fn pos(x: f64, y: f64) -> Pos {
    Pos {
        x_um: (x * 1_000_000.0).round() as i64,
        y_um: (y * 1_000_000.0).round() as i64,
        z_um: 0,
        rot_z_deg: 0,
    }
}

fn overlay(kind: &str, layer: i64, x: f64, y: f64) -> Overlay {
    Overlay {
        kind: kind.to_owned(),
        layer,
        display: true,
        position: pos(x, y),
        ..Default::default()
    }
}

fn with_size(mut o: Overlay, sx: f64, sy: f64) -> Overlay {
    o.size = pos(sx, sy);
    o
}

fn layout_of(overlays: &[Overlay]) -> uw_sim::ui::ScreenLayout {
    layout_overlays(Calibration::embedded(), overlays.iter())
}

fn find<'a>(layout: &'a uw_sim::ui::ScreenLayout, id: i64) -> &'a ui::OverlayLayout {
    layout.overlay(id).unwrap_or_else(|| panic!("overlay {id} missing"))
}

// --------------------------------------------------------------------------- calibration

#[test]
fn embedded_calibration_loads_and_matches_std_ui_constants() {
    let cal = Calibration::embedded();
    assert_eq!(cal.schema, 1);
    assert_eq!(cal.source, "crates/uw_core/std/ui.uw");
    assert_eq!(cal.generator, "tools/gen_editor_assets.py");
    assert!(eps_eq(cal.screen_w, 1.0));
    assert!(eps_eq(cal.screen_h, 0.75));
    assert!(eps_eq(cal.px_aspect, 0.75));
    assert_eq!(cal.text_color, "#FFFFFF");
    assert_eq!(cal.text_color_rgb(), Some(0xFFFFFF));

    // The measured constants U04 put in std/ui.uw.
    assert!(eps_eq(cal.dx_constant("slider").unwrap(), 0.125));
    assert!(eps_eq(cal.dx_constant("text_box").unwrap(), 0.144));
    assert!(eps_eq(cal.dx_constant("combo_button").unwrap(), 0.109));
    assert!(eps_eq(cal.dx_constant("combo_label").unwrap(), 0.164));
    assert!(eps_eq(cal.dx_constant("game_button").unwrap(), 0.074));
    assert!(eps_eq(cal.w1_constant("slider").unwrap(), 0.262));
    assert!(eps_eq(cal.w1_constant("text_box").unwrap(), 0.285));
    assert!(eps_eq(cal.w1_constant("combo_button").unwrap(), 0.25));
    assert!(eps_eq(cal.w1_constant("combo_label").unwrap(), 0.316));
    assert!(eps_eq(cal.w1_constant("checkbox").unwrap(), 0.018));
    assert!(eps_eq(cal.w1_constant("listbox").unwrap(), 0.226));
    assert!(eps_eq(cal.h1_constant("checkbox").unwrap(), 0.025));
    assert!(eps_eq(cal.h1_constant("listbox").unwrap(), 0.087));

    // Kind mapping: progress shares the slider's dx/width; check_box maps to checkbox.
    assert!(eps_eq(cal.dx_for("slider"), 0.125));
    assert!(eps_eq(cal.dx_for("progress"), 0.125));
    assert!(eps_eq(cal.dx_for("text"), 0.0));
    assert_eq!(cal.w1_for("progress"), cal.w1_for("slider"));
    assert_eq!(cal.w1_for("check_box"), Some(0.018));
    assert_eq!(cal.h1_for("check_box"), Some(0.025));

    // Every calibration constant comes from a matching `const` line in std/ui.uw, and every
    // `ui_dx_*`/`ui_w1_*`/`ui_h1_*` constant in std/ui.uw is in the JSON (drift fails here).
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../uw_core/std/ui.uw");
    let source = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut file_values = std::collections::BTreeMap::new();
    for raw in source.lines() {
        let line = raw.split("//").next().unwrap().trim();
        let Some(rest) = line.strip_prefix("const ") else { continue; };
        let Some((name, value)) = rest.split_once('=') else { continue; };
        file_values.insert(name.trim().to_owned(), value.trim().to_owned());
    }
    for (group, map) in [("dx", &cal.dx), ("w1", &cal.w1), ("h1", &cal.h1)] {
        for (suffix, value) in map {
            let name = format!("ui_{group}_{suffix}");
            let text = file_values
                .get(&name)
                .unwrap_or_else(|| panic!("std/ui.uw no longer defines {name}"));
            let from_file: f64 = text.parse().unwrap_or_else(|_| panic!("{name} = {text} is not a number"));
            assert!(eps_eq(*value, from_file), "{name}: JSON {value} != std/ui.uw {from_file}");
        }
    }
    for name in file_values.keys() {
        let belongs = ["ui_dx_", "ui_w1_", "ui_h1_"].iter().any(|prefix| name.starts_with(prefix));
        if belongs {
            let (group, suffix) = if let Some(suffix) = name.strip_prefix("ui_dx_") {
                (&cal.dx, suffix)
            } else if let Some(suffix) = name.strip_prefix("ui_w1_") {
                (&cal.w1, suffix)
            } else {
                (&cal.h1, name.strip_prefix("ui_h1_").unwrap())
            };
            assert!(group.contains_key(suffix), "{name} is in std/ui.uw but missing from ui_calibration.json");
        }
    }
}

#[test]
fn from_json_validates_the_calibration_document() {
    let good = include_str!("../data/ui_calibration.json");
    let parsed = Calibration::from_json(good).expect("committed JSON parses");
    assert_eq!(&parsed, Calibration::embedded());
    assert!(Calibration::from_json("").is_err());
    assert!(Calibration::from_json("{not json").is_err());
    assert!(Calibration::from_json(&good.replace("\"schema\": 1", "\"schema\": 2")).is_err());
    assert!(Calibration::from_json(&format!("{good} trailing")).is_err());
    let missing_slider = good.replace("\"slider\": 0.262,", "");
    let err = Calibration::from_json(&missing_slider).unwrap_err();
    assert!(err.message.contains("ui_w1_slider"), "{err}");
    let bad_colour = good.replace("#FFFFFF", "white");
    assert!(Calibration::from_json(&bad_colour).is_err());
    let zero_width = good.replace("\"checkbox\": 0.018", "\"checkbox\": 0.0");
    assert!(Calibration::from_json(&zero_width).is_err());
}

// --------------------------------------------------------------------------- geometry per kind

#[test]
fn text_and_button_rects_use_estimated_metrics_and_default_black() {
    let cal = Calibration::embedded();
    let mut text = overlay("text", 1, 0.2, 0.3);
    text.text = "Hi".into();
    let layout = layout_of(&[text.clone()]);
    let recorded = find(&layout, 1);
    assert!(eps_eq(recorded.rect.left, 0.2), "left={} layout={layout:?}", recorded.rect.left);
    assert!(eps_eq(recorded.rect.bottom, 0.3), "bottom={}", recorded.rect.bottom);
    assert!(eps_eq(recorded.rect.width(), 2.0 * TEXT_CHAR_WIDTH));
    assert!(eps_eq(recorded.rect.height(), TEXT_LINE_HEIGHT));
    assert_eq!(recorded.text_color, Some(0x000000), "unset text colour is the engine default black");
    assert!(recorded.bare_text);
    assert!(recorded.visible);
    assert_eq!(visible_rect(cal, &text), recorded.rect);

    // Size scales the font box; two lines (^ or newline) count lines and the widest line.
    let mut scaled = overlay("text", 2, 0.1, 0.1);
    scaled.text = "ab^cdef".into();
    scaled = with_size(scaled, 1.5, 2.0);
    let layout = layout_of(&[scaled]);
    let r = &find(&layout, 2).rect;
    assert!(eps_eq(r.width(), 4.0 * TEXT_CHAR_WIDTH * 1.5));
    assert!(eps_eq(r.height(), 2.0 * TEXT_LINE_HEIGHT * 2.0));

    let mut newline = overlay("text", 3, 0.1, 0.1);
    newline.text = "a\nbc".into();
    let layout = layout_of(&[newline]);
    let r = &find(&layout, 3).rect;
    assert!(eps_eq(r.width(), 2.0 * TEXT_CHAR_WIDTH));
    assert!(eps_eq(r.height(), 2.0 * TEXT_LINE_HEIGHT));

    // Empty text draws nothing and is not visible, even when a size/scale was written to it.
    let mut empty = overlay("text", 4, 0.1, 0.1);
    empty.text = String::new();
    empty = with_size(empty, 1.05, 1.05);
    let layout = layout_of(&[empty]);
    assert!(!find(&layout, 4).visible);
    assert!(find(&layout, 4).rect.is_empty());

    // Explicit light colour is carried.
    let mut white = overlay("text", 5, 0.1, 0.1);
    white.text = "Hi".into();
    white.color = 0xFFFFFF;
    let layout = layout_of(&[white]);
    assert_eq!(find(&layout, 5).text_color, Some(0xFFFFFF));

    // Button: dx 0, same bare-text metrics, default black.
    let mut button = overlay("button", 6, 0.1, 0.2);
    button.text = "OK".into();
    let layout = layout_of(&[button]);
    let b = find(&layout, 6);
    assert!(eps_eq(b.rect.left, 0.1));
    assert!(eps_eq(b.rect.bottom, 0.2));
    assert!(eps_eq(b.rect.width(), 2.0 * TEXT_CHAR_WIDTH));
    assert!(eps_eq(b.rect.height(), TEXT_LINE_HEIGHT));
    assert_eq!(b.text_color, Some(0x000000));
    assert!(b.bare_text);
}

#[test]
fn engine_dx_is_subtracted_from_the_written_x() {
    // The std.ui helpers write x + ui_dx_*; the visible left edge is that written x minus dx.
    let written_slider = overlay("slider", 1, 0.2 + 0.125, 0.3);
    let written_progress = overlay("progress", 2, 0.2 + 0.125, 0.4);
    let written_text_box = overlay("text_box", 3, 0.3 + 0.144, 0.2);
    let written_combo_button = overlay("combo_button", 4, 0.2 + 0.109, 0.2);
    let written_combo_label = overlay("combo_label", 5, 0.2 + 0.164, 0.2);
    let mut written_game_button = overlay("game_button", 6, 0.2 + 0.074, 0.2);
    written_game_button.text = "Go".into();
    let mut plain_button = overlay("button", 7, 0.2, 0.2);
    plain_button.text = "Go".into();

    let layout = layout_of(&[
        written_slider,
        written_progress,
        written_text_box,
        written_combo_button,
        written_combo_label,
        written_game_button,
        plain_button,
    ]);

    let slider = find(&layout, 1);
    assert!(eps_eq(slider.rect.left, 0.2));
    assert!(eps_eq(slider.rect.width(), 0.262));
    assert!(eps_eq(slider.rect.height(), 0.015));
    assert!(eps_eq(slider.rect.bottom, 0.3));

    let progress = find(&layout, 2);
    assert!(eps_eq(progress.rect.left, 0.2));
    assert!(eps_eq(progress.rect.width(), 0.262));
    assert!(eps_eq(progress.rect.height(), 0.015));

    let text_box = find(&layout, 3);
    assert!(eps_eq(text_box.rect.left, 0.3));
    assert!(eps_eq(text_box.rect.width(), 0.285));
    assert!(eps_eq(text_box.rect.height(), 0.030));

    let combo_button = find(&layout, 4);
    assert!(eps_eq(combo_button.rect.left, 0.2));
    assert!(eps_eq(combo_button.rect.width(), 0.25));
    assert!(eps_eq(combo_button.rect.height(), 0.025));

    let combo_label = find(&layout, 5);
    assert!(eps_eq(combo_label.rect.left, 0.2));
    assert!(eps_eq(combo_label.rect.width(), 0.316));
    assert!(eps_eq(combo_label.rect.height(), 0.020));

    let game_button = find(&layout, 6);
    assert!(eps_eq(game_button.rect.left, 0.2));
    assert!(eps_eq(game_button.rect.width(), 2.0 * TEXT_CHAR_WIDTH));
    assert!(eps_eq(game_button.rect.height(), TEXT_LINE_HEIGHT));

    let button = find(&layout, 7);
    assert!(eps_eq(button.rect.left, 0.2));
}

#[test]
fn width_forms_scale_by_the_calibrated_w1_and_h1() {
    // slider_w(0.2, 0.3, 0.1): position x + ui_dx_slider, size = (w / ui_w1_slider, 1).
    let mut slider = overlay("slider", 1, 0.2 + 0.125, 0.3);
    slider = with_size(slider, 0.1 / 0.262, 1.0);
    // checkbox_s(0.2, 0.3, 0.05): scale h / ui_h1_checkbox on both axes.
    let scale = 0.05 / 0.025;
    let checkbox_scaled = with_size(overlay("check_box", 2, 0.2, 0.3), scale, scale);
    // A check box with no size keeps its measured size-1 box.
    let checkbox_default = overlay("check_box", 3, 0.2, 0.3);
    // text_box_w(0.2, 0.3, 0.15) and combo_w(0.2, 0.3, 0.2).
    let mut text_box = overlay("text_box", 4, 0.2 + 0.144, 0.3);
    text_box = with_size(text_box, 0.15 / 0.285, 1.0);
    let mut combo = overlay("combo_button", 5, 0.2 + 0.109, 0.3);
    combo = with_size(combo, 0.2 / 0.25, 1.0);

    let layout = layout_of(&[slider, checkbox_scaled, checkbox_default, text_box, combo]);
    let s = find(&layout, 1);
    assert!(eps_eq(s.rect.left, 0.2));
    assert!(eps_eq(s.rect.width(), 0.1));
    assert!(eps_eq(s.rect.height(), 0.015));

    let c = find(&layout, 2);
    assert!(eps_eq(c.rect.width(), 0.036));
    assert!(eps_eq(c.rect.height(), 0.05));

    let d = find(&layout, 3);
    assert!(eps_eq(d.rect.width(), 0.018));
    assert!(eps_eq(d.rect.height(), 0.025));

    assert!(eps_eq(find(&layout, 4).rect.width(), 0.15));
    assert!(eps_eq(find(&layout, 4).rect.left, 0.2));
    assert!(eps_eq(find(&layout, 5).rect.width(), 0.2));
    assert!(eps_eq(find(&layout, 5).rect.left, 0.2));
}

#[test]
fn ignored_attributes_follow_the_calibration() {
    // game_button: size is never honoured (O3); natural size, colour unmeasured -> default black.
    let mut game = overlay("game_button", 1, 0.2 + 0.074, 0.2);
    game.text = "Go".into();
    game = with_size(game, 2.0, 2.0);
    game.color = 0xFF0000;
    // number_box: size, colour and alpha are ineffective (O10).
    let mut number = overlay("number_box", 2, 0.4, 0.4);
    number = with_size(number, 3.0, 3.0);
    number.color = 0xFFFFFF;
    number.alpha = 64;
    // listbox: size, colour and alpha are ineffective (O15); list_view writes (0.6, 0.6).
    let mut listbox = overlay("listbox", 3, 0.4, 0.4);
    listbox = with_size(listbox, 0.6, 0.6);
    listbox.color = 0xFF0000;
    listbox.alpha = 10;
    // in_game_button: same O3 caution, natural size stands.
    let mut in_game = overlay("in_game_button", 4, 0.1, 0.1);
    in_game.text = "Ok".into();
    in_game = with_size(in_game, 4.0, 4.0);

    let layout = layout_of(&[game, number, listbox, in_game]);

    let g = find(&layout, 1);
    assert!(!g.size_honored);
    assert!(g.color_honored);
    assert_eq!(g.scale, (1.0, 1.0));
    assert!(eps_eq(g.rect.left, 0.2));
    assert!(eps_eq(g.rect.width(), 2.0 * TEXT_CHAR_WIDTH));
    assert!(eps_eq(g.rect.height(), TEXT_LINE_HEIGHT));
    assert_eq!(g.text_color, Some(0xFF0000));
    assert!(!g.bare_text);

    let n = find(&layout, 2);
    assert!(!n.size_honored);
    assert!(!n.color_honored);
    assert!(!n.alpha_honored);
    assert_eq!(n.scale, (1.0, 1.0));
    assert!(eps_eq(n.rect.left, 0.4));
    assert!(eps_eq(n.rect.width(), 0.050));
    assert!(eps_eq(n.rect.height(), 0.025));
    assert_eq!(n.text_color, Some(0x000000), "colour is ineffective: engine default");

    let l = find(&layout, 3);
    assert!(!l.size_honored);
    assert!(!l.color_honored);
    assert!(!l.alpha_honored);
    assert!(eps_eq(l.rect.left, 0.4));
    assert!(eps_eq(l.rect.width(), 0.226));
    assert!(eps_eq(l.rect.height(), 0.087));
    assert_eq!(l.text_color, Some(0x000000));

    let i = find(&layout, 4);
    assert!(!i.size_honored);
    assert_eq!(i.scale, (1.0, 1.0));
    assert!(eps_eq(i.rect.width(), 2.0 * TEXT_CHAR_WIDTH));
}

#[test]
fn mesh_panel_item_and_tableau_geometry() {
    // ui.panel(0.2, 0.1, 0.5, 0.4): white_plane size = (w * 50, h * 50) -> exact rectangle.
    let panel = with_size(overlay("mesh", 1, 0.2, 0.1), 0.3 * 50.0, 0.3 * 50.0);
    // A mesh with no size written keeps scale 1: 1/50 screen unit square.
    let bare_mesh = overlay("mesh", 2, 0.1, 0.1);
    // Tableau: O7 ~155 x ~280 units at size 1; 0.35 scales both axes.
    let tableau = overlay("image_button_with_tableau_material", 3, 0.05, 0.05);
    let tableau_035 = with_size(overlay("mesh_with_tableau_material", 4, 0.05, 0.05), 0.35, 0.35);
    let item = overlay("mesh_with_item_id", 5, 0.3, 0.3);
    let image_button = overlay("image_button", 6, 0.3, 0.3);

    let layout = layout_of(&[panel, bare_mesh, tableau, tableau_035, item, image_button]);
    let p = find(&layout, 1);
    assert!(eps_eq(p.rect.left, 0.2));
    assert!(eps_eq(p.rect.bottom, 0.1));
    assert!(eps_eq(p.rect.right, 0.5));
    assert!(eps_eq(p.rect.top, 0.4));
    assert!(p.size_honored);

    let m = find(&layout, 2);
    assert!(eps_eq(m.rect.width(), 0.02));
    assert!(eps_eq(m.rect.height(), 0.02));

    let t = find(&layout, 3);
    assert!(eps_eq(t.rect.width(), 0.155));
    assert!(eps_eq(t.rect.height(), 0.280));
    let t035 = find(&layout, 4);
    assert!(eps_eq(t035.rect.width(), 0.155 * 0.35));
    assert!(eps_eq(t035.rect.height(), 0.280 * 0.35));

    assert!(eps_eq(find(&layout, 5).rect.width(), 0.08));
    assert!(eps_eq(find(&layout, 6).rect.width(), 0.02));
}

// --------------------------------------------------------------------------- findings

#[test]
fn offscreen_uses_x_0_1_and_y_0_075_with_tolerance() {
    // Exactly inside the screen on both far edges: right = 1.0, top = 0.75 -> not offscreen.
    let mut edge = overlay("text", 1, 1.0 - 2.0 * TEXT_CHAR_WIDTH, 0.75 - TEXT_LINE_HEIGHT);
    edge.text = "Hi".into();
    // Spill each edge in turn.
    let mut left = overlay("text", 2, -0.001, 0.1);
    left.text = "L".into();
    let mut right = overlay("text", 3, 0.999, 0.1);
    right.text = "R".into();
    let mut bottom = overlay("text", 4, 0.5, -0.001);
    bottom.text = "B".into();
    let mut top = overlay("text", 5, 0.5, 0.74);
    top.text = "T".into();
    // Crossing left and top at once: sides are listed left, right, bottom, top.
    let mut corner = overlay("text", 6, -0.001, 0.74);
    corner.text = "C".into();
    // Hidden overlay outside the screen is not a finding.
    let mut hidden = overlay("text", 7, 2.0, 2.0);
    hidden.text = "H".into();
    hidden.display = false;

    let layout = layout_of(&[edge, left, right, bottom, top, corner, hidden]);
    let offscreen: Vec<(i64, Vec<Side>)> = layout
        .offscreen
        .iter()
        .map(|o| (o.id, o.sides.clone()))
        .collect();
    assert_eq!(
        offscreen,
        vec![
            (2, vec![Side::Left]),
            (3, vec![Side::Right]),
            (4, vec![Side::Bottom]),
            (5, vec![Side::Top]),
            (6, vec![Side::Left, Side::Top]),
        ],
        "edge overlay and hidden overlay are not reported"
    );
    assert!(find(&layout, 1).visible);
    assert!(!find(&layout, 7).visible);
    // The y limit is 0.75, not 1.0: a text at y = 0.74 has its top above 0.75.
    assert!(find(&layout, 5).rect.top > 0.75);
}

#[test]
fn overlaps_skip_panels_and_containment_but_report_partial_and_duplicates() {
    // Dark panel with a label inside it: containment, not an overlap.
    let panel = with_size(overlay("mesh", 1, 0.1, 0.1), 0.4 * 50.0, 0.4 * 50.0);
    let mut label_a = overlay("text", 2, 0.15, 0.15);
    label_a.text = "Name".into();
    let mut label_b = overlay("text", 3, 0.15, 0.15);
    label_b.text = "Name".into(); // exact duplicate at layer 3 is an overlap
    // Labels touching only at an edge are not overlapping.
    let mut touch = overlay("text", 4, 0.15 + 4.0 * TEXT_CHAR_WIDTH, 0.15);
    touch.text = "Next".into();
    // Same "Name" at layer 2 and a wider button partially crossing it (neither strictly contains).
    let mut button = overlay("button", 5, 0.16, 0.15);
    button.text = "Continue".into();
    // A text partly crossing the panel edge: mesh-involved pairs are never reported.
    let mut spill = overlay("text", 6, 0.49, 0.2);
    spill.text = "Spill".into();
    // Two overlapping panels: decorative layers are never reported.
    let panel2 = with_size(overlay("mesh", 7, 0.2, 0.2), 100.0, 100.0);

    let layout = layout_of(&[panel, label_a, label_b, touch, button, spill, panel2]);
    let pairs: Vec<(i64, i64)> = layout.overlaps.iter().map(|o| (o.below, o.above)).collect();
    // 2 (Name) overlaps 3 (duplicate Name) and 5 (button). 3 overlaps 5 too.
    // 2 vs 4: label_a right = 0.15 + 4*0.008 = 0.182; touch is at 0.182 -> touching only.
    assert_eq!(pairs, vec![(2, 3), (2, 5), (3, 5)], "{:?}", layout.overlaps);
    let dup = &layout.overlaps[0];
    assert_eq!(dup.below_kind, "text");
    assert_eq!(dup.above_kind, "text");
    assert!(eps_eq(dup.intersection.left, 0.15));
    assert!(eps_eq(dup.intersection.width(), 4.0 * TEXT_CHAR_WIDTH));
    let cross = &layout.overlaps[1];
    assert_eq!(cross.below, 2);
    assert_eq!(cross.above, 5);
    assert_eq!(cross.above_kind, "button");
    assert!(eps_eq(cross.intersection.left, 0.16));
    assert!(eps_eq(cross.intersection.right, 0.15 + 4.0 * TEXT_CHAR_WIDTH));
    // The panel contained label_a strictly; it must not show up as below in any overlap.
    assert!(layout.overlaps.iter().all(|o| o.below != 1 && o.above != 1));
}

#[test]
fn black_on_dark_requires_bare_default_black_over_a_dark_opaque_layer() {
    let dark_panel = with_size(overlay("mesh", 1, 0.1, 0.1), 0.5 * 50.0, 0.4 * 50.0);
    let mut dark_panel = dark_panel;
    dark_panel.color = 0x202020;
    // Default-black text on the dark panel -> flagged.
    let mut black = overlay("text", 2, 0.12, 0.12);
    black.text = "Black".into();
    // White text on the same panel -> fine.
    let mut white = overlay("text", 3, 0.12, 0.16);
    white.text = "White".into();
    white.color = 0xFFFFFF;
    // Default-black button (bare text, O2) -> flagged.
    let mut button = overlay("button", 4, 0.12, 0.2);
    button.text = "Bare".into();
    // game_button has its own button image, not bare text -> not flagged.
    let mut game = overlay("game_button", 5, 0.12 + 0.074, 0.24);
    game.text = "Menu".into();
    // Explicit black text inside a light panel -> fine.
    let mut light = with_size(overlay("mesh", 6, 0.6, 0.1), 0.3 * 50.0, 0.4 * 50.0);
    light.color = 0xF0E8C8;
    let mut on_light = overlay("text", 7, 0.62, 0.12);
    on_light.text = "Dark ink".into();
    // Text below the dark panel in layer order has no dark background.
    let mut above_panel = overlay("text", 0, 0.12, 0.3);
    above_panel.text = "Below".into();
    above_panel.color = 0x000000;
    // Over a listbox (opaque black box) -> flagged, regardless of recorded listbox colour/alpha.
    let mut listbox = overlay("listbox", 8, 0.5, 0.5);
    listbox.color = 0xFFFFFF;
    listbox.alpha = 200;
    let mut on_listbox = overlay("text", 9, 0.52, 0.52);
    on_listbox.text = "Items".into();
    // Hidden dark panel does not colour anything behind it.
    let mut hidden_dark = with_size(overlay("mesh", 10, 0.7, 0.5), 50.0, 50.0);
    hidden_dark.color = 0x101010;
    hidden_dark.display = false;
    let mut on_hidden = overlay("text", 11, 0.72, 0.52);
    on_hidden.text = "No".into();

    let layout = layout_of(&[
        dark_panel, black, white, button, game, light, on_light, above_panel, listbox, on_listbox,
        hidden_dark, on_hidden,
    ]);

    // A panel is not its own background; the text above it sees the dark fill.
    assert_eq!(find(&layout, 1).background, None);
    assert!(ui::is_dark_colour(0x202020));
    assert_eq!(find(&layout, 2).background, Some(0x202020));
    assert!(find(&layout, 2).on_dark_background);
    let flagged: Vec<(i64, u32)> = layout.black_on_dark.iter().map(|b| (b.id, b.background)).collect();
    assert_eq!(flagged, vec![(2, 0x202020), (4, 0x202020), (9, 0x000000)], "{:?}", layout.black_on_dark);
    assert!(layout.black_on_dark.iter().all(|b| b.text_color == 0x000000));
    // Light background: classified light, not flagged for the text above it.
    assert_eq!(find(&layout, 7).background, Some(0xF0E8C8));
    assert!(!find(&layout, 7).on_dark_background);
    assert!(!layout.black_on_dark.iter().any(|b| b.id == 7));
    // Text created before the panel is below it, not over it.
    assert_eq!(find(&layout, 0).background, None);
    assert!(!layout.black_on_dark.iter().any(|b| b.id == 0));
    // Hidden layer ignored, hidden text ignored.
    assert_eq!(find(&layout, 11).background, None);
    assert_eq!(find(&layout, 10).background, None);

    // White plane with no colour is white until coloured, not a dark background.
    let bare_mesh = with_size(overlay("mesh", 20, 0.0, 0.0), 50.0, 50.0);
    let mut on_white = overlay("text", 21, 0.02, 0.02);
    on_white.text = "Default".into();
    let layout = layout_of(&[bare_mesh, on_white]);
    assert_eq!(find(&layout, 21).background, Some(0xFFFFFF));
    assert!(layout.black_on_dark.is_empty());

    // A very faint dark tint with nothing opaque beneath does not prove a dark background ...
    let mut faint = with_size(overlay("mesh", 30, 0.0, 0.0), 50.0, 50.0);
    faint.color = 0x000000;
    faint.color_set = true;
    faint.alpha = 20;
    faint.alpha_set = true;
    let mut on_faint = overlay("text", 31, 0.02, 0.02);
    on_faint.text = "Faint".into();
    let layout = layout_of(&[faint, on_faint]);
    assert_eq!(find(&layout, 31).background, None);
    assert!(layout.black_on_dark.is_empty());

    // ... but a 220/255 dark panel over the unknown scene is dark (the merchant card shape).
    let mut card = with_size(overlay("mesh", 40, 0.08, 0.18), 0.84 * 50.0, 0.64 * 50.0);
    card.color = 0x14100C;
    card.alpha = 220;
    card.alpha_set = true;
    let mut on_card = overlay("text", 41, 0.12, 0.30);
    on_card.text = "Over the card".into();
    let layout = layout_of(&[card, on_card]);
    assert_eq!(find(&layout, 41).background, Some(0x14100C));
    assert!(find(&layout, 41).on_dark_background);
    assert_eq!(layout.black_on_dark.len(), 1);

    // An explicitly transparent mesh (alpha 0 set) contributes nothing.
    let mut clear = with_size(overlay("mesh", 50, 0.0, 0.0), 50.0, 50.0);
    clear.color = 0x000000;
    clear.color_set = true;
    clear.alpha = 0;
    clear.alpha_set = true;
    let mut on_clear = overlay("text", 51, 0.02, 0.02);
    on_clear.text = "Clear".into();
    let layout = layout_of(&[clear, on_clear]);
    assert_eq!(find(&layout, 51).background, None);
    assert!(layout.black_on_dark.is_empty());
}

#[test]
fn dark_alpha_composites_over_known_backgrounds() {
    // Opaque dark base, then a half-transparent dark layer: still dark at the centre.
    let mut base = with_size(overlay("mesh", 1, 0.0, 0.0), 50.0, 50.0);
    base.color = 0x202020;
    let mut overlay_dark = with_size(overlay("mesh", 2, 0.0, 0.0), 50.0, 50.0);
    overlay_dark.color = 0x000000;
    overlay_dark.color_set = true; // an explicit #000000, not "unset"
    overlay_dark.alpha = 128;
    overlay_dark.alpha_set = true;
    let mut text = overlay("text", 3, 0.1, 0.1);
    text.text = "Ink".into();
    let layout = layout_of(&[base.clone(), overlay_dark, text]);
    let bg = find(&layout, 3).background.expect("composited background");
    assert_eq!(bg, 0x101010, "128/255 black over #202020 blends to about #101010");
    assert_eq!(layout.black_on_dark.len(), 1);

    // White panel over the dark base brings the background back to light.
    let mut white = with_size(overlay("mesh", 4, 0.0, 0.0), 50.0, 50.0);
    white.color = 0xFFFFFF;
    white.alpha = 255;
    let mut text2 = overlay("text", 5, 0.1, 0.1);
    text2.text = "Ink".into();
    let layout = layout_of(&[base, white, text2]);
    assert_eq!(find(&layout, 5).background, Some(0xFFFFFF));
    assert!(layout.black_on_dark.is_empty());
}

#[test]
fn container_children_use_the_container_origin_and_cycles_terminate() {
    // ui.scrollable_at(0.1, 0.1, 0.4, 0.3): empty scrollable text (a text flag was passed) with
    // size in screen units.
    let mut container = with_size(overlay("text", 1, 0.1, 0.1), 0.4, 0.3);
    container.text = String::new();
    container.flags = 8192;
    let mut child = overlay("text", 2, 0.05, 0.05);
    child.text = "Row".into();
    child.container = 1;
    let mut grandchild = overlay("button", 3, 0.01, 0.01);
    grandchild.text = "Ok".into();
    grandchild.container = 2;

    let layout = layout_of(&[container, child, grandchild]);
    let c = find(&layout, 1);
    assert!(eps_eq(c.rect.left, 0.1));
    assert!(eps_eq(c.rect.width(), 0.4));
    assert!(eps_eq(c.rect.height(), 0.3));
    let row = find(&layout, 2);
    assert!(eps_eq(row.rect.left, 0.15));
    assert!(eps_eq(row.rect.bottom, 0.15));
    let ok = find(&layout, 3);
    assert!(eps_eq(ok.rect.left, 0.16));
    assert!(eps_eq(ok.rect.bottom, 0.16));

    // Missing container behaves like no container.
    let mut orphan = overlay("text", 4, 0.05, 0.05);
    orphan.text = "Solo".into();
    orphan.container = 99;
    let layout = layout_of(&[orphan]);
    assert!(eps_eq(find(&layout, 4).rect.left, 0.05));

    // A synthetic container cycle doesn't recurse forever.
    let mut a = overlay("text", 5, 0.1, 0.1);
    a.text = "A".into();
    a.container = 6;
    let mut b = overlay("text", 6, 0.2, 0.2);
    b.text = "B".into();
    b.container = 5;
    let layout = layout_of(&[a, b]);
    assert!(find(&layout, 5).rect.left.is_finite());
    assert!(find(&layout, 6).rect.left.is_finite());
}

// --------------------------------------------------------------------------- real std.ui lowering

#[test]
fn std_ui_helpers_lay_out_through_the_compiler_bridge() {
    let source = "\
screen demo {
    on load {
        let bg = ui.panel(0.2, 0.1, 0.5, 0.4)
        bg.color = #202020
        let t = ui.text_at(\"Hi\", 0.22, 0.12)
        let s = ui.slider_w(0.2, 0.3, 0.1)
        let tb = ui.text_box_w(0.2, 0.35, 0.15)
        let g = ui.game_button_at(\"Go\", 0.3, 0.2)
        let cb = ui.checkbox_s(0.2, 0.5, 0.05)
        let lb = ui.listbox_wh(0.2, 0.55, 0.4, 0.2)
        let nb = ui.number_box_at(0, 10, 0.6, 0.6)
        let pr = ui.progress_at(0, 100, 0.2, 0.42)
        let cl = ui.combo_label_at(0.6, 0.3)
        let cb2 = ui.combo_w(0.6, 0.4, 0.2)
        let sc = ui.scrollable_at(0.05, 0.05, 0.2, 0.1)
        let ro = ui.text_at(\"Edges\", 0.992, 0.74)
    }
}
";
    let build = compile_fresh(&[("ui_layout_demo", source)]);
    assert_eq!(build.lowered.presentations.len(), 1, "one screen in the source");
    let presentation = &build.lowered.presentations[0];
    assert!(presentation.name.ends_with("_demo"), "lowered name keeps the screen name: {}", presentation.name);
    let mut vm = build.vm().expect("bridge VM loads");
    let name = format!("prsnt_{}", presentation.name);
    let id = vm.resolve_name(&name);
    vm.register_presentation(
        id,
        PresentationTriggers {
            on_load: common::bridge::to_sim_ops(&presentation.on_load),
            on_run: common::bridge::to_sim_ops(&presentation.on_run),
            ..Default::default()
        },
    );
    vm.run_ops(&[Op::new("start_presentation", vec![Arg::Name(name.clone())])])
        .expect("screen opens cleanly");
    vm.presentation_frame(0).expect("on run frame is clean");
    let overlays = vm.presentation_overlays(id);
    let layout = layout_overlays(Calibration::embedded(), overlays);
    assert!(layout.overlays.len() >= 12, "all std.ui parts are recorded: {layout:?}");

    let find_kind = |kind: &str, text: &str| {
        layout
            .overlays
            .iter()
            .find(|o| o.kind == kind && o.text == text)
            .unwrap_or_else(|| panic!("missing {kind} {text:?} in {:?}", layout.overlays))
    };

    // ui.panel: exact visible panel rectangle (dx 0, white plane 1/50 per size unit).
    let panel = layout
        .overlays
        .iter()
        .find(|o| o.kind == "mesh")
        .expect("panel mesh");
    assert!(eps_eq(panel.rect.left, 0.2));
    assert!(eps_eq(panel.rect.bottom, 0.1));
    assert!(eps_eq(panel.rect.right, 0.5));
    assert!(eps_eq(panel.rect.top, 0.4));

    // ui.text_at: light default colour (#FFFFFF from std/ui.uw text_color), placed at (x, y).
    let label = find_kind("text", "Hi");
    assert!(eps_eq(label.rect.left, 0.22));
    assert!(eps_eq(label.rect.bottom, 0.12));
    assert_eq!(label.text_color, Some(0xFFFFFF));
    assert_eq!(label.background, Some(0x202020));

    // ui.slider_w: dx compensated back to x = 0.2 and width = 0.1.
    // The width forms divide in thousandths (0.1*1000/262 = 381 -> 0.381*0.262 = 0.099822),
    // so scaled widths are compared within one thousandth of scale.
    let coarse = |a: f64, b: f64| (a - b).abs() < 0.0005;
    let slider = find_kind("slider", "");
    assert!(eps_eq(slider.rect.left, 0.2));
    assert!(coarse(slider.rect.width(), 0.1), "slider width {}", slider.rect.width());
    assert!(eps_eq(slider.rect.height(), 0.015));

    // ui.text_box_w: left 0.2, width 0.15 (rounded to thousandths), height 0.03.
    let text_box = find_kind("text_box", "");
    assert!(eps_eq(text_box.rect.left, 0.2));
    assert!(coarse(text_box.rect.width(), 0.15), "text_box width {}", text_box.rect.width());
    assert!(eps_eq(text_box.rect.height(), 0.030));

    // ui.game_button_at: dx compensated to left 0.3, natural text size (no size written).
    let game = find_kind("game_button", "Go");
    assert!(eps_eq(game.rect.left, 0.3));
    assert!(eps_eq(game.rect.width(), 2.0 * TEXT_CHAR_WIDTH));
    assert!(!game.size_honored);

    // ui.checkbox_s(0.2, 0.5, 0.05): scale 2 -> 0.036 x 0.05.
    let check = find_kind("check_box", "");
    assert!(eps_eq(check.rect.left, 0.2));
    assert!(eps_eq(check.rect.width(), 0.036));
    assert!(eps_eq(check.rect.height(), 0.05));

    // ui.listbox_wh(0.2, 0.55, 0.4, 0.2): requested size ignored (O15) -> natural 0.226 x 0.087.
    let list = find_kind("listbox", " ");
    assert!(eps_eq(list.rect.left, 0.2));
    assert!(eps_eq(list.rect.width(), 0.226));
    assert!(eps_eq(list.rect.height(), 0.087));

    // ui.number_box_at(0, 10, 0.6, 0.6): natural 0.05 x 0.025, attributes ineffective.
    let number = find_kind("number_box", "");
    assert!(eps_eq(number.rect.left, 0.6));
    assert!(eps_eq(number.rect.width(), 0.050));
    assert!(eps_eq(number.rect.height(), 0.025));
    assert!(!number.size_honored && !number.color_honored && !number.alpha_honored);

    // ui.progress_at(0, 100, 0.2, 0.42): slider dx/width at x = 0.2.
    let progress = find_kind("progress", "");
    assert!(eps_eq(progress.rect.left, 0.2));
    assert!(eps_eq(progress.rect.width(), 0.262));
    assert!(eps_eq(progress.rect.bottom, 0.42));

    // ui.combo_label_at(0.6, 0.3): dx compensated, width 0.316.
    let combo_label = find_kind("combo_label", "");
    assert!(eps_eq(combo_label.rect.left, 0.6));
    assert!(eps_eq(combo_label.rect.width(), 0.316));

    // ui.combo_w(0.6, 0.4, 0.2): dx compensated, width 0.2.
    let combo = find_kind("combo_button", "");
    assert!(eps_eq(combo.rect.left, 0.6));
    assert!(eps_eq(combo.rect.width(), 0.2));

    // ui.scrollable_at(0.05, 0.05, 0.2, 0.1): an empty scrollable text container is the box
    // 0.05..0.25 x 0.05..0.15 (size in screen units, flagged).
    let scrollable = layout
        .overlays
        .iter()
        .find(|o| o.kind == "text" && o.text.is_empty())
        .expect("scrollable container");
    assert!(eps_eq(scrollable.rect.left, 0.05));
    assert!(eps_eq(scrollable.rect.bottom, 0.05));
    assert!(eps_eq(scrollable.rect.width(), 0.2));
    assert!(eps_eq(scrollable.rect.height(), 0.1));
    assert!(scrollable.visible);

    // ui.text_at("Edges", 0.992, 0.74): spills right and top (y bound is 0.75).
    let edges = find_kind("text", "Edges");
    assert!(edges.rect.right > 1.0 && edges.rect.top > 0.75);
    let off = layout
        .offscreen
        .iter()
        .find(|o| o.id == edges.id)
        .expect("edge text reported offscreen");
    assert!(off.sides.contains(&Side::Right) && off.sides.contains(&Side::Top), "{:?}", off.sides);

    // The white text inside the dark panel and the panel layering are not black-on-dark /
    // overlap findings; only the offscreen text remains.
    assert!(layout.black_on_dark.is_empty(), "{:?}", layout.black_on_dark);
    assert!(layout.overlaps.is_empty(), "{:?}", layout.overlaps);
    assert_eq!(layout.offscreen.len(), 1);
    // Rect helpers behave as documented.
    let r = Rect::new(0.0, 0.0, 0.1, 0.1);
    assert!(r.intersects(&Rect::new(0.05, 0.05, 0.2, 0.2)));
    assert!(!r.intersects(&Rect::new(0.1, 0.0, 0.2, 0.1)));
    assert!(r.strictly_contains(&Rect::new(0.01, 0.01, 0.02, 0.02)));
    assert!(!r.strictly_contains(&r));
}
