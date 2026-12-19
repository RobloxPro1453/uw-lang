//! Screen layout model for presentation overlays (U07, `STD_UI_TASARIM.md` §7).
//!
//! A presentation's `create_*_overlay` / `overlay_set_*` calls are recorded by
//! [`crate::Vm`] as [`Overlay`] values. This module turns that recorded dispatch state into the
//! **visible rectangle** of every overlay in screen units (`x` 0..`screen_w` = 1 across, `y`
//! 0..`screen_h` = 0.75 up from the bottom edge) and reports three layout defects of a screen:
//!
//! - [`Offscreen`]: a visible part whose rectangle leaves the screen rectangle;
//! - [`Overlap`]: two visible content parts that partially cover each other (layered backgrounds
//!   and strict containment are not overlaps, see [`layout_overlays`]);
//! - [`BlackOnDark`]: a bare text part (`text`/`button`, the two kinds whose plain default colour is
//!   the engine's black, O1/O2) still in black over a dark opaque background.
//!
//! The measured constants (engine `dx` shift per kind, size-1 width/height per kind, screen bounds,
//! default text colour) are not repeated here: they are read from `crates/uw_core/std/ui.uw` into
//! `crates/uw_sim/data/ui_calibration.json` by `tools/gen_editor_assets.py`, embedded below as
//! [`Calibration::embedded`], and exposed for tests and Studio. Where the calibration has no
//! measured size for a kind or for text glyphs, the fallback constants in this file are marked as
//! estimates and come from `docs/bilgi/UI_KALIBRASYON.md` §2 where that table lists a measurement.
//!
//! Colour rules (UI_KALIBRASYON §2, §4):
//! - `text` and `button` draw bare text; an unset colour (`color == 0`) is the engine's default
//!   black `#000000` (O1), not "no colour". `std.ui` writes `ui.text_color` (`#FFFFFF`) to defeat it.
//! - `game_button`/`in_game_button` ignore a written `size` in the model: `game_button`'s `size`
//!   breaks the drawing (O3: screen-filling image, reversed label), so its natural size stands and
//!   `std.ui` never writes one.
//! - `number_box` and `listbox` ignore `size`, `color` and `alpha` (O10, O15): their visible
//!   rectangle is always the natural size-1 box, `listbox` paints its opaque black box regardless
//!   of the recorded attributes, and their text colour is the engine default.
//! - A mesh (`mesh` overlay, the white plane of `ui.panel`) is white `#FFFFFF` until coloured; an
//!   `overlay_set_alpha` never called means the engine's opaque creation default, while a recorded
//!   alpha 0..=255 scales that fill (`Overlay::color_set` / `Overlay::alpha_set` keep an explicit
//!   `#000000` or `alpha = 0` apart from "never set").

use std::collections::BTreeMap;
use std::fmt;
use std::sync::OnceLock;

use crate::Overlay;

/// The generated calibration table (single source: `crates/uw_core/std/ui.uw`).
const CALIBRATION_JSON: &str = include_str!("../data/ui_calibration.json");

/// One screen unit in position-register micrometers (`Pos` stores 1.0 screen unit as
/// `1_000_000`; `set_fixed_point_multiplier 1000` writes 1000 for it).
const MICROS_PER_SCREEN_UNIT: f64 = 1_000_000.0;

/// Geometry tolerance in screen units: smaller overlaps / edge spills are float noise.
pub const GEOMETRY_EPSILON: f64 = 1e-6;

/// Relative luminance below which a composited background counts as dark (0 = black, 1 = white).
pub const DARK_BACKGROUND_LUMINANCE: f64 = 0.25;

/// Estimated text cell width per character at size 1 in screen units (no font metric exists in
/// the kit or in the calibration table; an estimate for layout checks, not a measured value).
pub const TEXT_CHAR_WIDTH: f64 = 0.008;
/// Estimated single text line height at size 1 in screen units (estimate, see [`TEXT_CHAR_WIDTH`]).
pub const TEXT_LINE_HEIGHT: f64 = 0.018;

// Heights the calibration table does not carry (`ui_h1_*` exists only for checkbox and listbox).
// Values marked O are the measured approximations of UI_KALIBRASYON §2; "estimate" values have no
// measurement yet and are deliberately named as such.
const SLIDER_HEIGHT: f64 = 0.015; // O9/O17 ~15 units at size 1
const TEXT_BOX_HEIGHT: f64 = 0.030; // O11 ~30 units at size 1
const COMBO_BUTTON_HEIGHT: f64 = 0.025; // estimate (~25 units, O13 gives width only)
const COMBO_LABEL_HEIGHT: f64 = 0.020; // estimate (O14 gives width only)
const SIMPLE_TEXT_BOX_WIDTH: f64 = 0.285; // estimate (same family as text_box, O12 open)
const SIMPLE_TEXT_BOX_HEIGHT: f64 = TEXT_BOX_HEIGHT; // estimate
const NUMBER_BOX_WIDTH: f64 = 0.050; // O10 ~50 units at size 1 (size is ignored)
const NUMBER_BOX_HEIGHT: f64 = 0.025; // O10 ~25 units at size 1 (size is ignored)
const MESH_UNIT: f64 = 0.02; // 1/50 screen unit per size unit: white_plane (std/ui.uw panel, KNOW:27)
const ITEM_MESH_WIDTH: f64 = 0.08; // estimate: item mesh natural size at scale 1 (O5: item-sized)
const ITEM_MESH_HEIGHT: f64 = 0.08; // estimate
const TABLEAU_WIDTH: f64 = 0.155; // O7 ~155 units at size 1 (National troop-note tableau)
const TABLEAU_HEIGHT: f64 = 0.280; // O7 ~280 units at size 1
const IMAGE_BUTTON_WIDTH: f64 = MESH_UNIT; // estimate: mesh-backed image button (O6 blank plane invisible)
const IMAGE_BUTTON_HEIGHT: f64 = MESH_UNIT; // estimate

/// Required `ui_dx_*` suffixes the calibration must carry (used by [`layout_overlays`]).
const REQUIRED_DX: &[&str] = &["slider", "text_box", "combo_button", "combo_label", "game_button"];
/// Required `ui_w1_*` suffixes.
const REQUIRED_W1: &[&str] = &["slider", "text_box", "combo_button", "combo_label", "checkbox", "listbox"];
/// Required `ui_h1_*` suffixes.
const REQUIRED_H1: &[&str] = &["checkbox", "listbox"];

/// A calibration parse/validation error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalibrationError {
    pub message: String,
}

impl CalibrationError {
    fn new(message: impl Into<String>) -> Self {
        Self { message: message.into() }
    }
}

impl fmt::Display for CalibrationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for CalibrationError {}

/// The measured overlay calibration table generated from `crates/uw_core/std/ui.uw`.
///
/// `dx` holds the engine left-shift per overlay kind (positive: the engine draws the overlay that
/// far left of the written x, so the visible left edge is `written_x - dx`; the `std.ui` helpers
/// add it back by writing `x + ui_dx_*`). `w1` / `h1` hold the visible width / height at size 1
/// in screen units. Keys are the suffixes of the `ui_dx_*` / `ui_w1_*` / `ui_h1_*` constants.
#[derive(Debug, Clone, PartialEq)]
pub struct Calibration {
    pub schema: i64,
    pub source: String,
    pub generator: String,
    pub screen_w: f64,
    pub screen_h: f64,
    pub px_aspect: f64,
    pub text_color: String,
    pub dx: BTreeMap<String, f64>,
    pub w1: BTreeMap<String, f64>,
    pub h1: BTreeMap<String, f64>,
}

impl Calibration {
    /// The checked-in `crates/uw_sim/data/ui_calibration.json`, parsed once.
    ///
    /// Panics only if the committed data file is invalid; the `ui_layout` test pins it to
    /// `std/ui.uw`.
    pub fn embedded() -> &'static Calibration {
        static EMBEDDED: OnceLock<Calibration> = OnceLock::new();
        EMBEDDED.get_or_init(|| {
            Calibration::from_json(CALIBRATION_JSON)
                .unwrap_or_else(|error| panic!("embedded ui_calibration.json is invalid: {error}"))
        })
    }

    /// Parses a calibration JSON document (the same shape `tools/gen_editor_assets.py` writes).
    pub fn from_json(text: &str) -> Result<Self, CalibrationError> {
        let mut parser = JsonParser::new(text);
        let value = parser.parse_value().map_err(CalibrationError::new)?;
        parser.skip_whitespace();
        if parser.pos != parser.src.len() {
            return Err(CalibrationError::new("trailing characters after the calibration object"));
        }
        let root = as_object(&value, "calibration")?;
        let schema = number_field(root, "schema")?;
        if schema != 1.0 {
            return Err(CalibrationError::new(format!("unsupported calibration schema {schema} (expected 1)")));
        }
        let source = optional_string_field(root, "source")?.unwrap_or_default();
        let generator = optional_string_field(root, "generator")?.unwrap_or_default();
        let screen_w = positive_field(root, "screen_w")?;
        let screen_h = positive_field(root, "screen_h")?;
        let px_aspect = positive_field(root, "px_aspect")?;
        let text_color = string_field(root, "text_color")?;
        if !is_hex_colour(&text_color) {
            return Err(CalibrationError::new(format!(
                "text_color must be #RRGGBB, got {text_color:?}"
            )));
        }
        let dx = number_map_field(root, "dx", false)?;
        let w1 = number_map_field(root, "w1", true)?;
        let h1 = number_map_field(root, "h1", true)?;
        require_suffixes("dx", &dx, REQUIRED_DX)?;
        require_suffixes("w1", &w1, REQUIRED_W1)?;
        require_suffixes("h1", &h1, REQUIRED_H1)?;
        Ok(Calibration {
            schema: schema as i64,
            source,
            generator,
            screen_w,
            screen_h,
            px_aspect,
            text_color,
            dx,
            w1,
            h1,
        })
    }

    /// Engine left shift (compensation constant) for an overlay kind, 0 for unshifted kinds.
    pub fn dx_for(&self, kind: &str) -> f64 {
        dx_key(kind).and_then(|key| self.dx.get(key)).copied().unwrap_or(0.0)
    }

    /// Size-1 visible width of an overlay kind, when the calibration measures it.
    pub fn w1_for(&self, kind: &str) -> Option<f64> {
        w1_key(kind).and_then(|key| self.w1.get(key)).copied()
    }

    /// Size-1 visible height of an overlay kind, when the calibration measures it.
    pub fn h1_for(&self, kind: &str) -> Option<f64> {
        h1_key(kind).and_then(|key| self.h1.get(key)).copied()
    }

    /// Raw `ui_dx_<suffix>` constant.
    pub fn dx_constant(&self, suffix: &str) -> Option<f64> {
        self.dx.get(suffix).copied()
    }

    /// Raw `ui_w1_<suffix>` constant.
    pub fn w1_constant(&self, suffix: &str) -> Option<f64> {
        self.w1.get(suffix).copied()
    }

    /// Raw `ui_h1_<suffix>` constant.
    pub fn h1_constant(&self, suffix: &str) -> Option<f64> {
        self.h1.get(suffix).copied()
    }

    /// `text_color` (#RRGGBB) as `0xRRGGBB`.
    pub fn text_color_rgb(&self) -> Option<u32> {
        parse_hex_colour(&self.text_color)
    }
}

/// Calibration key for the engine `dx` shift of an overlay kind (`progress` shares the slider's).
pub fn dx_key(kind: &str) -> Option<&'static str> {
    match kind {
        "slider" | "progress" => Some("slider"),
        "text_box" => Some("text_box"),
        "combo_button" => Some("combo_button"),
        "combo_label" => Some("combo_label"),
        "game_button" => Some("game_button"),
        _ => None,
    }
}

/// Calibration key for the size-1 width of an overlay kind.
pub fn w1_key(kind: &str) -> Option<&'static str> {
    match kind {
        "slider" | "progress" => Some("slider"),
        "text_box" => Some("text_box"),
        "combo_button" => Some("combo_button"),
        "combo_label" => Some("combo_label"),
        "check_box" => Some("checkbox"),
        "listbox" => Some("listbox"),
        _ => None,
    }
}

/// Calibration key for the size-1 height of an overlay kind.
pub fn h1_key(kind: &str) -> Option<&'static str> {
    w1_key(kind)
}

/// True when the kind draws a text string (its `text_color` is meaningful).
pub fn draws_text(kind: &str) -> bool {
    matches!(
        kind,
        "text" | "button" | "game_button" | "in_game_button" | "text_box" | "combo_button"
            | "combo_label" | "simple_text_box" | "number_box" | "listbox"
    )
}

/// True when the kind is bare text drawn directly over whatever is behind it (`text`, `button` —
/// O1/O2: appearance is plain text, default colour black, no widget body of its own).
pub fn is_bare_text(kind: &str) -> bool {
    matches!(kind, "text" | "button")
}

/// True when the kind honours a written `size` (false for `game_button`/`in_game_button` and for
/// `number_box`/`listbox`, whose `size` is ignored or harmful).
pub fn honors_size(kind: &str) -> bool {
    !matches!(kind, "game_button" | "in_game_button" | "number_box" | "listbox")
}

/// True when the kind honours a written `color` (false for `number_box`/`listbox`, O10/O15).
pub fn honors_color(kind: &str) -> bool {
    !matches!(kind, "number_box" | "listbox")
}

/// True when the kind honours a written `alpha` (false for `number_box`/`listbox`, O10/O15).
pub fn honors_alpha(kind: &str) -> bool {
    !matches!(kind, "number_box" | "listbox")
}

/// An axis-aligned rectangle in screen units, origin at the **bottom-left** of the screen
/// (`left`/`bottom` lower corner, `right`/`top` upper corner; y grows upward, 0..0.75).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub left: f64,
    pub bottom: f64,
    pub right: f64,
    pub top: f64,
}

impl Rect {
    pub fn new(left: f64, bottom: f64, right: f64, top: f64) -> Self {
        Self { left, bottom, right, top }
    }

    pub fn width(&self) -> f64 {
        (self.right - self.left).max(0.0)
    }

    pub fn height(&self) -> f64 {
        (self.top - self.bottom).max(0.0)
    }

    pub fn area(&self) -> f64 {
        self.width() * self.height()
    }

    /// No positive-area extent (empty text, zero size, or float noise below [`GEOMETRY_EPSILON`]).
    pub fn is_empty(&self) -> bool {
        self.width() <= GEOMETRY_EPSILON || self.height() <= GEOMETRY_EPSILON
    }

    /// Positive-area intersection (touching edges do not count).
    pub fn intersects(&self, other: &Rect) -> bool {
        self.intersection(other).is_some()
    }

    /// The shared rectangle, when the two overlap with positive area.
    pub fn intersection(&self, other: &Rect) -> Option<Rect> {
        let left = self.left.max(other.left);
        let bottom = self.bottom.max(other.bottom);
        let right = self.right.min(other.right);
        let top = self.top.min(other.top);
        if right - left > GEOMETRY_EPSILON && top - bottom > GEOMETRY_EPSILON {
            Some(Rect::new(left, bottom, right, top))
        } else {
            None
        }
    }

    /// `self` covers all of `other` (equal rectangles count as contained).
    pub fn contains_rect(&self, other: &Rect) -> bool {
        self.left <= other.left + GEOMETRY_EPSILON
            && self.bottom <= other.bottom + GEOMETRY_EPSILON
            && self.right >= other.right - GEOMETRY_EPSILON
            && self.top >= other.top - GEOMETRY_EPSILON
    }

    /// `self` contains `other` and is strictly larger (a panel behind a label, not a duplicate).
    pub fn strictly_contains(&self, other: &Rect) -> bool {
        self.contains_rect(other) && self.area() > other.area() + GEOMETRY_EPSILON
    }

    pub fn contains_point(&self, x: f64, y: f64) -> bool {
        x >= self.left - GEOMETRY_EPSILON
            && x <= self.right + GEOMETRY_EPSILON
            && y >= self.bottom - GEOMETRY_EPSILON
            && y <= self.top + GEOMETRY_EPSILON
    }

    /// Rect as `[left, bottom, right, top]` for JSON.
    pub fn to_array(&self) -> [f64; 4] {
        [self.left, self.bottom, self.right, self.top]
    }
}

/// One overlay's layout record: visible rectangle plus the effective styling the rectangle uses.
#[derive(Debug, Clone, PartialEq)]
pub struct OverlayLayout {
    /// Overlay id (in [`crate::Vm`] this equals [`Overlay::layer`]: ids are minted in layer order).
    pub id: i64,
    /// Paint layer / creation order; larger paints above.
    pub layer: i64,
    pub kind: String,
    pub text: String,
    /// Visible rectangle in screen units (bottom-left origin). Container children include their
    /// container's visible origin.
    pub rect: Rect,
    /// Whether the overlay is shown (`display` flag) and has a non-empty rectangle.
    pub visible: bool,
    /// Effective scale after kind filtering: `(1, 1)` for kinds that ignore `size`.
    pub scale: (f64, f64),
    /// False for `game_button`/`in_game_button` and `number_box`/`listbox` (size ignored).
    pub size_honored: bool,
    /// False for `number_box`/`listbox` (colour ignored, O10/O15).
    pub color_honored: bool,
    /// False for `number_box`/`listbox` (alpha ignored, O10/O15).
    pub alpha_honored: bool,
    /// Effective text colour `0xRRGGBB` for text-drawing kinds (unset colour = engine default
    /// black `#000000`; kinds that ignore colour report the engine default); `None` otherwise.
    pub text_color: Option<u32>,
    /// True for the bare-text kinds (`text`/`button`), whose glyphs sit on lower layers directly.
    pub bare_text: bool,
    /// Composited colour (`0xRRGGBB`) of the opaque solid fills beneath the centre of this
    /// overlay's rectangle (lower visible layers only), when it can be determined.
    pub background: Option<u32>,
    /// True when [`Self::background`] is known and its relative luminance is below
    /// [`DARK_BACKGROUND_LUMINANCE`].
    pub on_dark_background: bool,
}

/// Which screen edge a part spills over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
    Bottom,
    Top,
}

impl Side {
    pub fn as_str(&self) -> &'static str {
        match self {
            Side::Left => "left",
            Side::Right => "right",
            Side::Bottom => "bottom",
            Side::Top => "top",
        }
    }
}

/// A visible part whose rectangle leaves the screen rectangle.
#[derive(Debug, Clone, PartialEq)]
pub struct Offscreen {
    pub id: i64,
    pub layer: i64,
    pub kind: String,
    pub text: String,
    pub rect: Rect,
    /// Edges crossed, in the fixed order left, right, bottom, top.
    pub sides: Vec<Side>,
}

/// Two visible content parts covering each other partially (see [`layout_overlays`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Overlap {
    /// Lower part (smaller layer), painted first.
    pub below: i64,
    /// Upper part (larger layer), painted on top.
    pub above: i64,
    pub below_kind: String,
    pub above_kind: String,
    pub below_text: String,
    pub above_text: String,
    /// The shared rectangle.
    pub intersection: Rect,
}

/// A bare-text part still in black over a dark background.
#[derive(Debug, Clone, PartialEq)]
pub struct BlackOnDark {
    pub id: i64,
    pub layer: i64,
    pub kind: String,
    pub text: String,
    pub rect: Rect,
    pub text_color: u32,
    pub background: u32,
}

/// The whole layout report of one screen: every overlay laid out in paint order, plus findings.
#[derive(Debug, Clone, PartialEq)]
pub struct ScreenLayout {
    /// Every overlay passed in, in ascending `(layer, id)` paint order, including hidden ones
    /// (`visible == false`). Use [`Self::visible_count`] for the shown count.
    pub overlays: Vec<OverlayLayout>,
    pub offscreen: Vec<Offscreen>,
    pub overlaps: Vec<Overlap>,
    pub black_on_dark: Vec<BlackOnDark>,
}

impl ScreenLayout {
    pub fn visible_count(&self) -> usize {
        self.overlays.iter().filter(|o| o.visible).count()
    }

    pub fn has_issues(&self) -> bool {
        !self.offscreen.is_empty() || !self.overlaps.is_empty() || !self.black_on_dark.is_empty()
    }

    /// Layout of one overlay by its id/layer.
    pub fn overlay(&self, id: i64) -> Option<&OverlayLayout> {
        self.overlays.iter().find(|o| o.id == id)
    }
}

/// Pure relative luminance (WCAG sRGB) of an `0xRRGGBB` colour: 0 black, 1 white.
pub fn relative_luminance(rgb: u32) -> f64 {
    let channel = |shift: u32| {
        let s = ((rgb >> shift) & 0xFF) as f64 / 255.0;
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
}

/// True when a colour counts as a dark background (relative luminance below
/// [`DARK_BACKGROUND_LUMINANCE`]).
pub fn is_dark_colour(rgb: u32) -> bool {
    relative_luminance(rgb) < DARK_BACKGROUND_LUMINANCE
}

/// Visible rectangle of one overlay **without** container offset (containers are resolved by
/// [`layout_overlays`]); `dx` included (`left = written_x - dx`), default size 1 when no size was
/// written, kind geometry per the calibration table.
pub fn visible_rect(cal: &Calibration, overlay: &Overlay) -> Rect {
    let (left, bottom, w, h, _) = geometry(cal, overlay);
    Rect::new(left, bottom, left + w, bottom + h)
}

/// Lays out a set of overlays of one screen (a presentation's overlays, or `vm.overlays.values()`)
/// and returns their visible rectangles and layout findings.
///
/// - **Order:** overlays are sorted by `(layer, id)`; a larger layer paints above.
/// - **Containers:** an overlay with a positive `container` id naming another overlay in the set
///   is drawn at its container's visible origin plus its own visible origin (a container-relative
///   child; `-1` is the reset value and `0` the synthetic `Overlay::default` "none").
///   Missing containers are ignored; a container cycle is broken without recursing forever.
/// - **Visibility:** only `display == true` overlays with a non-empty rectangle take part in
///   findings and in background compositing; hidden overlays are still laid out in
///   [`ScreenLayout::overlays`].
/// - **Background:** the solid fills of `mesh` (white plane; colour / alpha) and `listbox` (opaque
///   black box) are composited bottom-up at the centre of each rectangle. When no opaque layer
///   sits beneath, a fill of at least half opacity classifies by its own colour (a 220/255 dark
///   panel is dark); a lighter tint over the unknown scene stays undetermined. Other widget kinds
///   do not reveal a measured body colour, so they do not change the background layer.
/// - **Overlaps:** a pair of visible overlays with a positive-area intersection is reported unless
///   one is a `mesh` (panels/rules/bands/bars/tracks are decorative layers by construction; two
///   `mesh` parts overlapping is never reported) or one **strictly** contains the other (a label
///   inside its panel or button is normal layering). Identical rectangles are not containment,
///   so two duplicate labels at the same spot are reported. Touching edges are not overlaps.
/// - **Offscreen:** any visible rectangle with `left < 0`, `right > screen_w`,
///   `bottom < 0` or `top > screen_h` beyond [`GEOMETRY_EPSILON`].
/// - **Black on dark:** a visible bare-text overlay (`text`/`button`, non-empty text) whose
///   effective colour is exactly black `#000000` and whose composited background is dark.
pub fn layout_overlays<'a, I>(cal: &Calibration, overlays: I) -> ScreenLayout
where
    I: IntoIterator<Item = &'a Overlay>,
{
    let mut list: Vec<&Overlay> = overlays.into_iter().collect();
    list.sort_by_key(|o| o.layer);

    // Container lookup by layer/id (equal in the Vm). First occurrence wins on synthetic maps.
    let mut by_id: BTreeMap<i64, usize> = BTreeMap::new();
    for (index, overlay) in list.iter().enumerate() {
        by_id.entry(overlay.layer).or_insert(index);
    }

    let overlays: Vec<Overlay> = list.iter().map(|o| (*o).clone()).collect();
    let mut memo: BTreeMap<i64, (f64, f64)> = BTreeMap::new();
    let mut origins = Vec::with_capacity(overlays.len());
    for index in 0..overlays.len() {
        let mut visiting = Vec::new();
        origins.push(resolve_origin(cal, &overlays, &by_id, index, &mut memo, &mut visiting));
    }

    let mut metrics: Vec<Geometry> = Vec::with_capacity(overlays.len());
    let mut rects: Vec<Rect> = Vec::with_capacity(overlays.len());
    let mut shown: Vec<bool> = Vec::with_capacity(overlays.len());
    for (index, overlay) in overlays.iter().enumerate() {
        let geometry = geometry_at(cal, overlay, origins[index].0, origins[index].1);
        let rect = Rect::new(
            geometry.left,
            geometry.bottom,
            geometry.left + geometry.width,
            geometry.bottom + geometry.height,
        );
        shown.push(overlay.display && !rect.is_empty());
        rects.push(rect);
        metrics.push(geometry);
    }

    let mut layouts = Vec::with_capacity(overlays.len());
    for (index, overlay) in overlays.iter().enumerate() {
        let rect = rects[index];
        let background = if rect.is_empty() {
            None
        } else {
            let cx = (rect.left + rect.right) / 2.0;
            let cy = (rect.bottom + rect.top) / 2.0;
            background_at(&overlays, &rects, &shown, index, cx, cy)
        };
        let text_color = if draws_text(&overlay.kind) {
            let effective = if !honors_color(&overlay.kind) {
                0x000000 // colour ineffective (O10/O15): engine default
            } else if overlay.color_set || overlay.color != 0 {
                rgb24(overlay.color)
            } else {
                0x000000 // unset colour is the engine's default black (O1)
            };
            Some(effective)
        } else {
            None
        };
        layouts.push(OverlayLayout {
            id: overlay.layer,
            layer: overlay.layer,
            kind: overlay.kind.clone(),
            text: overlay.text.clone(),
            rect,
            visible: shown[index],
            scale: metrics[index].scale,
            size_honored: metrics[index].size_honored,
            color_honored: metrics[index].color_honored,
            alpha_honored: metrics[index].alpha_honored,
            text_color,
            bare_text: is_bare_text(&overlay.kind),
            background,
            on_dark_background: background.map(is_dark_colour).unwrap_or(false),
        });
    }

    let mut offscreen = Vec::new();
    for layout in &layouts {
        if !layout.visible {
            continue;
        }
        let rect = layout.rect;
        let mut sides = Vec::new();
        if rect.left < -GEOMETRY_EPSILON {
            sides.push(Side::Left);
        }
        if rect.right > cal.screen_w + GEOMETRY_EPSILON {
            sides.push(Side::Right);
        }
        if rect.bottom < -GEOMETRY_EPSILON {
            sides.push(Side::Bottom);
        }
        if rect.top > cal.screen_h + GEOMETRY_EPSILON {
            sides.push(Side::Top);
        }
        if !sides.is_empty() {
            offscreen.push(Offscreen {
                id: layout.id,
                layer: layout.layer,
                kind: layout.kind.clone(),
                text: layout.text.clone(),
                rect,
                sides,
            });
        }
    }

    let mut overlaps = Vec::new();
    for i in 0..layouts.len() {
        if !layouts[i].visible || layouts[i].kind == "mesh" {
            continue;
        }
        for j in (i + 1)..layouts.len() {
            if !layouts[j].visible || layouts[j].kind == "mesh" {
                continue;
            }
            let a = layouts[i].rect;
            let b = layouts[j].rect;
            if a.strictly_contains(&b) || b.strictly_contains(&a) {
                continue;
            }
            if let Some(intersection) = a.intersection(&b) {
                overlaps.push(Overlap {
                    below: layouts[i].id,
                    above: layouts[j].id,
                    below_kind: layouts[i].kind.clone(),
                    above_kind: layouts[j].kind.clone(),
                    below_text: layouts[i].text.clone(),
                    above_text: layouts[j].text.clone(),
                    intersection,
                });
            }
        }
    }

    let mut black_on_dark = Vec::new();
    for layout in &layouts {
        if !layout.visible
            || !layout.bare_text
            || layout.text.is_empty()
            || layout.text_color != Some(0x000000)
            || !layout.on_dark_background
        {
            continue;
        }
        let Some(background) = layout.background else { continue; };
        black_on_dark.push(BlackOnDark {
            id: layout.id,
            layer: layout.layer,
            kind: layout.kind.clone(),
            text: layout.text.clone(),
            rect: layout.rect,
            text_color: 0x000000,
            background,
        });
    }

    ScreenLayout { overlays: layouts, offscreen, overlaps, black_on_dark }
}

// --------------------------------------------------------------------------- geometry helpers

struct Geometry {
    left: f64,
    bottom: f64,
    width: f64,
    height: f64,
    scale: (f64, f64),
    size_honored: bool,
    color_honored: bool,
    alpha_honored: bool,
}

fn geometry(cal: &Calibration, overlay: &Overlay) -> (f64, f64, f64, f64, (f64, f64)) {
    let dx = cal.dx_for(&overlay.kind);
    let left = overlay.position.x_um as f64 / MICROS_PER_SCREEN_UNIT - dx;
    let bottom = overlay.position.y_um as f64 / MICROS_PER_SCREEN_UNIT;
    let g = geometry_at(cal, overlay, left, bottom);
    (g.left, g.bottom, g.width, g.height, g.scale)
}

/// Kind geometry at an absolute visible origin `(left, bottom)` (already dx-compensated and
/// container-offset by the caller).
fn geometry_at(cal: &Calibration, overlay: &Overlay, left: f64, bottom: f64) -> Geometry {
    let size_set = overlay.size.x_um != 0 || overlay.size.y_um != 0;
    let raw_scale = if size_set {
        (
            (overlay.size.x_um as f64 / MICROS_PER_SCREEN_UNIT).max(0.0),
            (overlay.size.y_um as f64 / MICROS_PER_SCREEN_UNIT).max(0.0),
        )
    } else {
        (1.0, 1.0)
    };
    let kind = overlay.kind.as_str();
    let natural = |sx: f64, sy: f64| {
        let (tw, th) = text_natural(&overlay.text);
        (tw * sx, th * sy)
    };
    let calibrated = |sx: f64, sy: f64, fallback_w: f64, fallback_h: f64| {
        let w = cal.w1_for(kind).unwrap_or(fallback_w);
        let h = cal.h1_for(kind).unwrap_or(fallback_h);
        (w * sx, h * sy)
    };
    let (width, height, scale) = match kind {
        "text" => {
            if overlay.text.is_empty() && size_set && overlay.flags != 0 {
                // `ui.scrollable_at`: an empty scrollable text container (created with a text flag,
                // `tf_scrollable`) carries its area in `size` as screen units (`o.size = (w, h)`),
                // not a font scale. An empty ordinary label draws nothing even when a size was set.
                (raw_scale.0, raw_scale.1, raw_scale)
            } else {
                let (w, h) = natural(raw_scale.0, raw_scale.1);
                (w, h, raw_scale)
            }
        }
        "button" => {
            let (w, h) = natural(raw_scale.0, raw_scale.1);
            (w, h, raw_scale)
        }
        "game_button" | "in_game_button" => {
            // O3: `game_button` size breaks the drawing; natural size, size never written by std.ui.
            let (w, h) = natural(1.0, 1.0);
            (w, h, (1.0, 1.0))
        }
        "text_box" => {
            let (w, h) = calibrated(raw_scale.0, raw_scale.1, 0.285, TEXT_BOX_HEIGHT);
            (w, h, raw_scale)
        }
        "combo_button" => {
            let (w, h) = calibrated(raw_scale.0, raw_scale.1, 0.25, COMBO_BUTTON_HEIGHT);
            (w, h, raw_scale)
        }
        "combo_label" => {
            let (w, h) = calibrated(raw_scale.0, raw_scale.1, 0.316, COMBO_LABEL_HEIGHT);
            (w, h, raw_scale)
        }
        "check_box" => {
            let (w, h) = calibrated(raw_scale.0, raw_scale.1, 0.018, 0.025);
            (w, h, raw_scale)
        }
        "listbox" => {
            // O15: size/color/alpha are ineffective; always the natural size-1 box.
            let (w, h) = calibrated(1.0, 1.0, 0.226, 0.087);
            (w, h, (1.0, 1.0))
        }
        "number_box" => {
            // O10: size/color/alpha are ineffective; always the natural box.
            (NUMBER_BOX_WIDTH, NUMBER_BOX_HEIGHT, (1.0, 1.0))
        }
        "slider" | "progress" => {
            let (w, h) = calibrated(raw_scale.0, raw_scale.1, 0.262, SLIDER_HEIGHT);
            (w, h, raw_scale)
        }
        "simple_text_box" => {
            (SIMPLE_TEXT_BOX_WIDTH * raw_scale.0, SIMPLE_TEXT_BOX_HEIGHT * raw_scale.1, raw_scale)
        }
        "mesh" => (MESH_UNIT * raw_scale.0, MESH_UNIT * raw_scale.1, raw_scale),
        "mesh_with_item_id" => {
            (ITEM_MESH_WIDTH * raw_scale.0, ITEM_MESH_HEIGHT * raw_scale.1, raw_scale)
        }
        "image_button" => {
            (IMAGE_BUTTON_WIDTH * raw_scale.0, IMAGE_BUTTON_HEIGHT * raw_scale.1, raw_scale)
        }
        "mesh_with_tableau_material" | "image_button_with_tableau_material" => {
            (TABLEAU_WIDTH * raw_scale.0, TABLEAU_HEIGHT * raw_scale.1, raw_scale)
        }
        _ => (0.0, 0.0, raw_scale),
    };
    Geometry {
        left,
        bottom,
        width,
        height,
        scale,
        size_honored: honors_size(kind),
        color_honored: honors_color(kind),
        alpha_honored: honors_alpha(kind),
    }
}

/// Natural text size at scale 1: longest line × [`TEXT_CHAR_WIDTH`], line count ×
/// [`TEXT_LINE_HEIGHT`]. `^` (the kit's line break) and `\n` both start a new line. Empty text has
/// no extent.
fn text_natural(text: &str) -> (f64, f64) {
    if text.is_empty() {
        return (0.0, 0.0);
    }
    let mut lines = 0usize;
    let mut widest = 0usize;
    for line in text.split(|c| c == '^' || c == '\n') {
        lines += 1;
        widest = widest.max(line.chars().count());
    }
    (widest as f64 * TEXT_CHAR_WIDTH, lines as f64 * TEXT_LINE_HEIGHT)
}

fn resolve_origin(
    cal: &Calibration,
    overlays: &[Overlay],
    by_id: &BTreeMap<i64, usize>,
    index: usize,
    memo: &mut BTreeMap<i64, (f64, f64)>,
    visiting: &mut Vec<i64>,
) -> (f64, f64) {
    let overlay = &overlays[index];
    if let Some(found) = memo.get(&overlay.layer) {
        return *found;
    }
    let dx = cal.dx_for(&overlay.kind);
    let base = (
        overlay.position.x_um as f64 / MICROS_PER_SCREEN_UNIT - dx,
        overlay.position.y_um as f64 / MICROS_PER_SCREEN_UNIT,
    );
    // Overlay ids start at 1 (`-1` is the reset value, `0` is the synthetic `Overlay::default`
    // value for "no container"), so only a positive id names a live container.
    let container = overlay.container;
    let origin = if container > 0
        && container != overlay.layer
        && !visiting.contains(&overlay.layer)
        && !visiting.contains(&container)
    {
        if let Some(&parent_index) = by_id.get(&container) {
            visiting.push(overlay.layer);
            let parent = resolve_origin(cal, overlays, by_id, parent_index, memo, visiting);
            visiting.pop();
            (parent.0 + base.0, parent.1 + base.1)
        } else {
            base
        }
    } else {
        base
    };
    memo.insert(overlay.layer, origin);
    origin
}

/// `0xRRGGBB` low 24 bits of a recorded colour value.
fn rgb24(color: i64) -> u32 {
    (color as u64 & 0x00FF_FFFF) as u32
}

fn components(rgb: u32) -> [f64; 3] {
    [
        ((rgb >> 16) & 0xFF) as f64 / 255.0,
        ((rgb >> 8) & 0xFF) as f64 / 255.0,
        (rgb & 0xFF) as f64 / 255.0,
    ]
}

fn pack(rgb: [f64; 3]) -> u32 {
    let byte = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
    (byte(rgb[0]) << 16) | (byte(rgb[1]) << 8) | byte(rgb[2])
}

fn blend(dst: [f64; 3], src: [f64; 3], opacity: f64) -> [f64; 3] {
    let op = opacity.clamp(0.0, 1.0);
    [
        dst[0] * (1.0 - op) + src[0] * op,
        dst[1] * (1.0 - op) + src[1] * op,
        dst[2] * (1.0 - op) + src[2] * op,
    ]
}

/// Colour and opacity of a lower overlay that paints a known solid rectangle behind other parts.
fn solid_fill(overlay: &Overlay) -> Option<(u32, f64)> {
    match overlay.kind.as_str() {
        "mesh" => {
            let colour = if overlay.color_set || overlay.color != 0 {
                rgb24(overlay.color)
            } else {
                0xFFFFFF // white plane uncoloured (std/ui.uw panel)
            };
            let opacity = if overlay.alpha_set || overlay.alpha != 0 {
                (overlay.alpha as f64 / 255.0).clamp(0.0, 1.0)
            } else {
                1.0 // never set: the engine's opaque creation default
            };
            Some((colour, opacity))
        }
        // O15: a list box is a solid black box; its recorded colour and alpha are ineffective.
        "listbox" => Some((0x000000, 1.0)),
        _ => None,
    }
}

/// Opacity at which a fill with no opaque layer beneath it still classifies the background: the
/// panel's own colour dominates over the unknown scene behind a translucent presentation panel
/// (a 220/255 dark panel is dark; a 20/255 tint over the scene is undetermined). Estimate.
const DOMINANT_OPACITY: f64 = 0.5;

fn background_at(
    overlays: &[Overlay],
    rects: &[Rect],
    shown: &[bool],
    index: usize,
    x: f64,
    y: f64,
) -> Option<u32> {
    let mut background: Option<[f64; 3]> = None;
    for lower in 0..index {
        if !shown[lower] || rects[lower].is_empty() || !rects[lower].contains_point(x, y) {
            continue;
        }
        let Some((colour, opacity)) = solid_fill(&overlays[lower]) else { continue; };
        if opacity <= 0.0 {
            continue; // explicitly transparent fill
        }
        let src = components(colour);
        background = match background {
            Some(dst) => Some(blend(dst, src, opacity)),
            None => {
                if opacity >= DOMINANT_OPACITY - GEOMETRY_EPSILON {
                    Some(src)
                } else {
                    None
                }
            }
        };
    }
    background.map(pack)
}

// --------------------------------------------------------------------------- calibration JSON parser
//
// A tiny dependency-free JSON reader: `uw_sim` has no normal dependencies (`serde_json` is only a
// dev-dependency of the CLI workspace, and adding one here would change Cargo.lock for a flat
// number table). The accepted grammar is standard JSON; the calibration document is an object of
// numbers, strings and flat number maps.

#[derive(Debug, Clone, PartialEq)]
enum Json {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<Json>),
    Object(BTreeMap<String, Json>),
}

struct JsonParser<'a> {
    src: &'a str,
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(src: &'a str) -> Self {
        Self { src, pos: 0 }
    }

    fn peek(&self) -> Option<u8> {
        self.src.as_bytes().get(self.pos).copied()
    }

    fn skip_whitespace(&mut self) {
        while let Some(byte) = self.peek() {
            if byte.is_ascii_whitespace() {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn parse_value(&mut self) -> Result<Json, String> {
        self.skip_whitespace();
        match self.peek() {
            Some(b'{') => self.parse_object(),
            Some(b'[') => self.parse_array(),
            Some(b'"') => self.parse_string().map(Json::String),
            Some(b't') => self.parse_literal("true", Json::Bool(true)),
            Some(b'f') => self.parse_literal("false", Json::Bool(false)),
            Some(b'n') => self.parse_literal("null", Json::Null),
            Some(b'-') | Some(b'0'..=b'9') => self.parse_number(),
            Some(other) => Err(format!(
                "unexpected character {:?} at byte {}",
                other as char, self.pos
            )),
            None => Err("unexpected end of JSON input".to_owned()),
        }
    }

    fn parse_literal(&mut self, word: &str, value: Json) -> Result<Json, String> {
        if self.src[self.pos..].starts_with(word) {
            self.pos += word.len();
            Ok(value)
        } else {
            Err(format!("invalid literal at byte {}", self.pos))
        }
    }

    fn parse_number(&mut self) -> Result<Json, String> {
        let start = self.pos;
        while let Some(byte) = self.peek() {
            if byte.is_ascii_digit() || matches!(byte, b'+' | b'-' | b'.' | b'e' | b'E') {
                self.pos += 1;
            } else {
                break;
            }
        }
        let token = &self.src[start..self.pos];
        let value: f64 = token
            .parse()
            .map_err(|_| format!("invalid number {token:?} at byte {start}"))?;
        if !value.is_finite() {
            return Err(format!("number {token:?} is not finite"));
        }
        Ok(Json::Number(value))
    }

    fn parse_string(&mut self) -> Result<String, String> {
        if self.peek() != Some(b'"') {
            return Err(format!("expected string at byte {}", self.pos));
        }
        self.pos += 1;
        let mut out: Vec<u8> = Vec::new();
        loop {
            let byte = self.peek().ok_or_else(|| "unterminated JSON string".to_owned())?;
            self.pos += 1;
            match byte {
                b'"' => break,
                b'\\' => {
                    let escape = self.peek().ok_or_else(|| "unterminated string escape".to_owned())?;
                    self.pos += 1;
                    match escape {
                        b'"' => out.push(b'"'),
                        b'\\' => out.push(b'\\'),
                        b'/' => out.push(b'/'),
                        b'b' => out.push(0x08),
                        b'f' => out.push(0x0C),
                        b'n' => out.push(b'\n'),
                        b'r' => out.push(b'\r'),
                        b't' => out.push(b'\t'),
                        b'u' => {
                            if self.pos + 4 > self.src.len() {
                                return Err("short \\u escape in JSON string".to_owned());
                            }
                            let hex = &self.src[self.pos..self.pos + 4];
                            let code = u32::from_str_radix(hex, 16)
                                .map_err(|_| format!("invalid \\u escape {hex:?}"))?;
                            self.pos += 4;
                            let ch = char::from_u32(code)
                                .ok_or_else(|| format!("unsupported \\u code point {hex:?}"))?;
                            let mut buf = [0u8; 4];
                            out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                        }
                        other => return Err(format!("invalid escape \\{}", other as char)),
                    }
                }
                other => out.push(other),
            }
        }
        String::from_utf8(out).map_err(|_| "JSON string is not valid UTF-8".to_owned())
    }

    fn parse_array(&mut self) -> Result<Json, String> {
        self.pos += 1; // '['
        let mut items = Vec::new();
        self.skip_whitespace();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(Json::Array(items));
        }
        loop {
            items.push(self.parse_value()?);
            self.skip_whitespace();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b']') => {
                    self.pos += 1;
                    return Ok(Json::Array(items));
                }
                _ => return Err(format!("expected ',' or ']' at byte {}", self.pos)),
            }
        }
    }

    fn parse_object(&mut self) -> Result<Json, String> {
        self.pos += 1; // '{'
        let mut map = BTreeMap::new();
        self.skip_whitespace();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(Json::Object(map));
        }
        loop {
            self.skip_whitespace();
            let key = self.parse_string()?;
            self.skip_whitespace();
            if self.peek() != Some(b':') {
                return Err(format!("expected ':' after key {key:?} at byte {}", self.pos));
            }
            self.pos += 1;
            let value = self.parse_value()?;
            if map.insert(key.clone(), value).is_some() {
                return Err(format!("duplicate JSON key {key:?}"));
            }
            self.skip_whitespace();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(Json::Object(map));
                }
                _ => return Err(format!("expected ',' or '}}' at byte {}", self.pos)),
            }
        }
    }
}

fn as_object<'a>(value: &'a Json, what: &str) -> Result<&'a BTreeMap<String, Json>, CalibrationError> {
    match value {
        Json::Object(map) => Ok(map),
        _ => Err(CalibrationError::new(format!("{what} must be a JSON object"))),
    }
}

fn number_field(map: &BTreeMap<String, Json>, key: &str) -> Result<f64, CalibrationError> {
    match map.get(key) {
        Some(Json::Number(value)) => Ok(*value),
        Some(_) => Err(CalibrationError::new(format!("{key} must be a number"))),
        None => Err(CalibrationError::new(format!("missing calibration field {key}"))),
    }
}

fn positive_field(map: &BTreeMap<String, Json>, key: &str) -> Result<f64, CalibrationError> {
    let value = number_field(map, key)?;
    if value <= 0.0 {
        return Err(CalibrationError::new(format!("{key} must be positive, got {value}")));
    }
    Ok(value)
}

fn string_field(map: &BTreeMap<String, Json>, key: &str) -> Result<String, CalibrationError> {
    match map.get(key) {
        Some(Json::String(value)) => Ok(value.clone()),
        Some(_) => Err(CalibrationError::new(format!("{key} must be a string"))),
        None => Err(CalibrationError::new(format!("missing calibration field {key}"))),
    }
}

fn optional_string_field(
    map: &BTreeMap<String, Json>,
    key: &str,
) -> Result<Option<String>, CalibrationError> {
    match map.get(key) {
        Some(Json::String(value)) => Ok(Some(value.clone())),
        Some(_) => Err(CalibrationError::new(format!("{key} must be a string"))),
        None => Ok(None),
    }
}

fn number_map_field(
    map: &BTreeMap<String, Json>,
    key: &str,
    positive: bool,
) -> Result<BTreeMap<String, f64>, CalibrationError> {
    let Some(value) = map.get(key) else {
        return Err(CalibrationError::new(format!("missing calibration field {key}")));
    };
    let entries = as_object(value, key)?;
    let mut out = BTreeMap::new();
    for (name, entry) in entries {
        let Json::Number(number) = entry else {
            return Err(CalibrationError::new(format!("{key}.{name} must be a number")));
        };
        if positive && *number <= 0.0 {
            return Err(CalibrationError::new(format!("{key}.{name} must be positive, got {number}")));
        }
        out.insert(name.clone(), *number);
    }
    Ok(out)
}

fn require_suffixes(
    group: &str,
    values: &BTreeMap<String, f64>,
    required: &[&str],
) -> Result<(), CalibrationError> {
    let missing: Vec<String> = required
        .iter()
        .filter(|suffix| !values.contains_key(**suffix))
        .map(|suffix| format!("ui_{group}_{suffix}"))
        .collect();
    if missing.is_empty() {
        Ok(())
    } else {
        Err(CalibrationError::new(format!(
            "calibration is missing required constant(s): {}",
            missing.join(", ")
        )))
    }
}

fn is_hex_colour(text: &str) -> bool {
    parse_hex_colour(text).is_some()
}

fn parse_hex_colour(text: &str) -> Option<u32> {
    let hex = text.strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(hex, 16).ok()
}
