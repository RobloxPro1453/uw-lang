//! Terrain brush core (S19c, P1-C2): deterministic, documented formulas from
//! `SAHNE_ATOLYESI.md` §5.8. The same formula is mirrored in the Studio
//! front-end (`scene/terrainBrush.ts`) for live drag preview; the backend
//! result is authoritative and replaces the preview on stroke release.
//!
//! - Affected cells: grid coordinates within `radius` world units of a stamp.
//! - Falloff: 1 inside `radius * hardness`, smoothstep down to 0 at `radius`.
//! - `effect = weight * falloff`.
//! - Elevation: Raise/Lower add/subtract `strength * effect`; Smooth blends
//!   toward the 8-neighbour average (snapshot before the stamp); Level blends
//!   toward the first sample's height (or the given target).
//! - Texture: Paint moves toward 255, Erase toward 0, rounded to `u8`.
//! - Color paint is gated: it always returns `SCO-E-TERRAIN-COLOR-GATED` until
//!   CHECKUP #5 proves the channel/empty-cell interpretation in game.

use crate::edit::EditError;
use crate::types::{LayerCells, LayerKind};

/// Safe elevation bounds (observed real data is roughly -306..=472 m).
pub const ELEV_MIN: f32 = -1000.0;
pub const ELEV_MAX: f32 = 1000.0;
/// Upper bound for a brush radius in world units.
pub const MAX_BRUSH_RADIUS: f32 = 4096.0;
/// Upper bound for a single raise/lower strength (metres at full effect).
pub const MAX_BRUSH_STRENGTH: f32 = 1000.0;
/// Upper bound for interpolated stamps per stroke (guards pathological input).
pub const MAX_STROKE_STAMPS: usize = 200_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TerrainBrushMode {
    Raise,
    Lower,
    Smooth,
    Level,
    TexturePaint,
    TextureErase,
    ColorPaint,
}

impl TerrainBrushMode {
    /// Stable lowercase discriminator used by the Tauri wire op.
    pub fn as_str(self) -> &'static str {
        match self {
            TerrainBrushMode::Raise => "raise",
            TerrainBrushMode::Lower => "lower",
            TerrainBrushMode::Smooth => "smooth",
            TerrainBrushMode::Level => "level",
            TerrainBrushMode::TexturePaint => "paint",
            TerrainBrushMode::TextureErase => "erase",
            TerrainBrushMode::ColorPaint => "color",
        }
    }

    pub fn parse(s: &str) -> Option<TerrainBrushMode> {
        match s {
            "raise" => Some(TerrainBrushMode::Raise),
            "lower" => Some(TerrainBrushMode::Lower),
            "smooth" => Some(TerrainBrushMode::Smooth),
            "level" => Some(TerrainBrushMode::Level),
            "paint" => Some(TerrainBrushMode::TexturePaint),
            "erase" => Some(TerrainBrushMode::TextureErase),
            "color" => Some(TerrainBrushMode::ColorPaint),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TerrainFillMode {
    TexturePaint,
    TextureErase,
    ElevationLevel,
    ColorPaint,
}

impl TerrainFillMode {
    pub fn parse(s: &str) -> Option<TerrainFillMode> {
        match s {
            "paint" => Some(TerrainFillMode::TexturePaint),
            "erase" => Some(TerrainFillMode::TextureErase),
            "level" => Some(TerrainFillMode::ElevationLevel),
            "color" => Some(TerrainFillMode::ColorPaint),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TerrainStrokeSpec {
    pub layer_spec: i32,
    pub mode: TerrainBrushMode,
    pub samples: Vec<[f32; 2]>,
    pub radius: f32,
    pub weight: f32,
    pub hardness: f32,
    /// Raise/Lower strength (metres at full effect); ignored by other modes.
    pub strength: f32,
    /// Level target; `None` uses the height under the first sample.
    pub target_level: Option<f32>,
    /// Gated color payload (reserved for CHECKUP #5).
    pub color: Option<u32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TerrainFillSpec {
    pub layer_spec: i32,
    pub mode: TerrainFillMode,
    /// Target height for `ElevationLevel` (clamped/rejected by bounds).
    pub value: f32,
    /// Gated color payload (reserved for CHECKUP #5).
    pub color: Option<u32>,
}

fn bad_brush(message: impl Into<String>) -> EditError {
    EditError::new("SCO-E-BAD-BRUSH", message)
}

/// Stable error returned by every color-writing entry point until CHECKUP #5.
pub fn color_gated_error() -> EditError {
    EditError::new(
        "SCO-E-TERRAIN-COLOR-GATED",
        "renk fırçası kapalı: kanal sırası ve boş hücre yorumu oyunda doğrulanmadı (CHECKUP #5)",
    )
}

fn color_gated() -> EditError {
    color_gated_error()
}

fn validate_brush(radius: f32, weight: f32, hardness: f32) -> Result<(), EditError> {
    if !radius.is_finite() || radius <= 0.0 || radius > MAX_BRUSH_RADIUS {
        return Err(bad_brush(format!(
            "fırça yarıçapı geçersiz: {radius} (0 < r <= {MAX_BRUSH_RADIUS})"
        )));
    }
    if !weight.is_finite() || !(0.0..=1.0).contains(&weight) {
        return Err(bad_brush(format!("fırça ağırlığı 0..=1 olmalı: {weight}")));
    }
    if !hardness.is_finite() || !(0.0..=1.0).contains(&hardness) {
        return Err(bad_brush(format!("fırça sertliği 0..=1 olmalı: {hardness}")));
    }
    Ok(())
}

/// Smoothstep falloff: 1 up to `r * hardness`, 0 at `r`.
pub fn falloff(dist: f32, radius: f32, hardness: f32) -> f32 {
    let inner = radius * hardness.clamp(0.0, 1.0);
    if dist <= inner {
        return 1.0;
    }
    if dist >= radius || radius <= inner {
        return 0.0;
    }
    let t = ((radius - dist) / (radius - inner)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn expand_samples(samples: &[[f32; 2]], radius: f32) -> Result<Vec<[f32; 2]>, EditError> {
    if samples.is_empty() {
        return Err(EditError::new(
            "SCO-E-NO-SAMPLES",
            "fırça darbesinde örnek nokta yok",
        ));
    }
    for (i, p) in samples.iter().enumerate() {
        if !p[0].is_finite() || !p[1].is_finite() {
            return Err(bad_brush(format!("fırça örneği #{i} sonlu değil")));
        }
    }
    let step = (radius * 0.25).max(0.5);
    let mut out = Vec::with_capacity(samples.len());
    out.push(samples[0]);
    for pair in samples.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let dist = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
        if !dist.is_finite() {
            return Err(bad_brush("fırça yolu sonlu değil"));
        }
        if dist <= f32::EPSILON {
            continue;
        }
        let n = ((dist / step).ceil() as u64).max(1);
        if out.len() as u64 + n > MAX_STROKE_STAMPS as u64 {
            return Err(bad_brush(format!(
                "fırça yolu çok uzun (en fazla {MAX_STROKE_STAMPS} damga)"
            )));
        }
        for i in 1..=n {
            let t = (i as f64 / n as f64) as f32;
            out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
        }
    }
    Ok(out)
}

fn stamp_range(width: u32, height: u32, p: [f32; 2], radius: f32) -> (usize, usize, usize, usize) {
    let x0 = ((p[0] - radius).floor().max(0.0) as i64).min(width as i64) as usize;
    let x1 = ((p[0] + radius).ceil().min((width as i64 - 1) as f32).max(-1.0) as i64 + 1).max(0) as usize;
    let y0 = ((p[1] - radius).floor().max(0.0) as i64).min(height as i64) as usize;
    let y1 = ((p[1] + radius).ceil().min((height as i64 - 1) as f32).max(-1.0) as i64 + 1).max(0) as usize;
    (x0, x1.min(width as usize), y0, y1.min(height as usize))
}

fn apply_stamp(
    kind: LayerKind,
    cells: &mut LayerCells,
    width: u32,
    height: u32,
    p: [f32; 2],
    radius: f32,
    weight: f32,
    hardness: f32,
    mode: TerrainBrushMode,
    strength: f32,
    target_level: Option<f32>,
) -> Result<u32, EditError> {
    let _ = kind;
    let (x0, x1, y0, y1) = stamp_range(width, height, p, radius);
    let mut changed = 0u32;
    match cells {
        LayerCells::U8(v) => {
            let target: i32 = match mode {
                TerrainBrushMode::TexturePaint => 255,
                TerrainBrushMode::TextureErase => 0,
                _ => {
                    return Err(EditError::new(
                        "SCO-E-LAYER-KIND",
                        "doku fırçası u8 katman gerektirir",
                    ))
                }
            };
            for row in y0..y1 {
                for col in x0..x1 {
                    let dx = col as f32 - p[0];
                    let dy = row as f32 - p[1];
                    let dist = (dx * dx + dy * dy).sqrt();
                    if dist > radius {
                        continue;
                    }
                    let effect = weight * falloff(dist, radius, hardness);
                    if effect <= 0.0 {
                        continue;
                    }
                    let idx = row as usize * width as usize + col as usize;
                    let old = v[idx] as f64;
                    let next = (old + (target as f64 - old) * effect as f64)
                        .round()
                        .clamp(0.0, 255.0) as u8;
                    if next != v[idx] {
                        v[idx] = next;
                        changed += 1;
                    }
                }
            }
        }
        LayerCells::F32(v) => {
            if matches!(mode, TerrainBrushMode::Raise | TerrainBrushMode::Lower) {
                if !strength.is_finite() || strength.abs() > MAX_BRUSH_STRENGTH {
                    return Err(bad_brush(format!(
                        "fırça gücü geçersiz: {strength} (|güç| <= {MAX_BRUSH_STRENGTH})"
                    )));
                }
            }
            let need_snapshot = matches!(mode, TerrainBrushMode::Smooth | TerrainBrushMode::Level);
            let snapshot = if need_snapshot { v.clone() } else { Vec::new() };
            for row in y0..y1 {
                for col in x0..x1 {
                    let dx = col as f32 - p[0];
                    let dy = row as f32 - p[1];
                    let dist = (dx * dx + dy * dy).sqrt();
                    if dist > radius {
                        continue;
                    }
                    let effect = weight * falloff(dist, radius, hardness);
                    if effect <= 0.0 {
                        continue;
                    }
                    let idx = row as usize * width as usize + col as usize;
                    let old = if need_snapshot { snapshot[idx] } else { v[idx] };
                    if !old.is_finite() {
                        continue;
                    }
                    let target = match mode {
                        TerrainBrushMode::Raise => old + strength * effect,
                        TerrainBrushMode::Lower => old - strength * effect,
                        TerrainBrushMode::Smooth => {
                            let mut sum = 0.0f64;
                            let mut count = 0u32;
                            for dr in -1i64..=1 {
                                for dc in -1i64..=1 {
                                    if dr == 0 && dc == 0 {
                                        continue;
                                    }
                                    let nr = row as i64 + dr;
                                    let nc = col as i64 + dc;
                                    if nr < 0 || nc < 0 || nr >= height as i64 || nc >= width as i64 {
                                        continue;
                                    }
                                    let nv = snapshot[nr as usize * width as usize + nc as usize];
                                    if nv.is_finite() {
                                        sum += nv as f64;
                                        count += 1;
                                    }
                                }
                            }
                            if count == 0 {
                                old
                            } else {
                                let avg = (sum / count as f64) as f32;
                                old + (avg - old) * effect
                            }
                        }
                        TerrainBrushMode::Level => {
                            let target = target_level.ok_or_else(|| {
                                bad_brush("seviye fırçası için hedef yükseklik yok")
                            })?;
                            old + (target - old) * effect
                        }
                        _ => {
                            return Err(EditError::new(
                                "SCO-E-LAYER-KIND",
                                "bu fırça modu yükseklik katmanına uygulanamaz",
                            ))
                        }
                    };
                    if !target.is_finite() {
                        return Err(EditError::new(
                            "SCO-E-NONFINITE",
                            "fırça sonucu sonlu değil",
                        ));
                    }
                    let next = if matches!(
                        mode,
                        TerrainBrushMode::Raise | TerrainBrushMode::Lower
                    ) {
                        target.clamp(ELEV_MIN, ELEV_MAX)
                    } else {
                        target
                    };
                    // Reading from the snapshot for Smooth/Level still writes
                    // into the live grid; guard against self-blending drift.
                    if next.to_bits() != v[idx].to_bits() {
                        v[idx] = next;
                        changed += 1;
                    }
                }
            }
        }
        LayerCells::U32(_) => {
            return Err(color_gated());
        }
    }
    Ok(changed)
}

/// Applies one brush stroke to an already-authorized terrain layer. All
/// validation happens before the first mutation of the layer cells.
pub fn apply_stroke(
    kind: LayerKind,
    cells: &mut LayerCells,
    width: u32,
    height: u32,
    spec: &TerrainStrokeSpec,
) -> Result<u32, EditError> {
    if spec.mode == TerrainBrushMode::ColorPaint {
        return Err(color_gated());
    }
    validate_brush(spec.radius, spec.weight, spec.hardness)?;
    // Kind/mode compatibility before touching cells.
    match spec.mode {
        TerrainBrushMode::TexturePaint | TerrainBrushMode::TextureErase => {
            if kind != LayerKind::U8 || !matches!(cells, LayerCells::U8(_)) {
                return Err(EditError::new(
                    "SCO-E-LAYER-KIND",
                    "doku fırçası yalnız u8 doku katmanına uygulanır",
                ));
            }
        }
        TerrainBrushMode::Raise
        | TerrainBrushMode::Lower
        | TerrainBrushMode::Smooth
        | TerrainBrushMode::Level => {
            if kind != LayerKind::F32Elevation || !matches!(cells, LayerCells::F32(_)) {
                return Err(EditError::new(
                    "SCO-E-LAYER-KIND",
                    "yükseklik fırçası yalnız -7793 yükseltme katmanına uygulanır",
                ));
            }
            if let Some(t) = spec.target_level {
                if !t.is_finite() || !(ELEV_MIN..=ELEV_MAX).contains(&t) {
                    return Err(EditError::new(
                        "SCO-E-ELEV-RANGE",
                        format!(
                            "hedef yükseklik {t} sınır dışında ({ELEV_MIN}..={ELEV_MAX})"
                        ),
                    ));
                }
            }
            if matches!(spec.mode, TerrainBrushMode::Raise | TerrainBrushMode::Lower) {
                if !spec.strength.is_finite() || spec.strength.abs() > MAX_BRUSH_STRENGTH {
                    return Err(bad_brush(format!(
                        "fırça gücü geçersiz: {} (|güç| <= {MAX_BRUSH_STRENGTH})",
                        spec.strength
                    )));
                }
            }
        }
        TerrainBrushMode::ColorPaint => unreachable!(),
    }
    if cells.len() != width as usize * height as usize {
        return Err(EditError::new("SCO-E-RLE-SIZE", "hücre sayısı ızgarayla uyuşmuyor"));
    }
    let stamps = expand_samples(&spec.samples, spec.radius)?;
    // Level without explicit target: height under first sample before editing.
    let target_level = if spec.mode == TerrainBrushMode::Level && spec.target_level.is_none() {
        let first = spec.samples[0];
        let col = first[0].round().clamp(0.0, (width - 1) as f32) as usize;
        let row = first[1].round().clamp(0.0, (height - 1) as f32) as usize;
        match cells {
            LayerCells::F32(v) => Some(v[row * width as usize + col]),
            _ => None,
        }
    } else {
        spec.target_level
    };
    let mut changed = 0u32;
    for p in &stamps {
        changed = changed.saturating_add(apply_stamp(
            kind,
            cells,
            width,
            height,
            *p,
            spec.radius,
            spec.weight,
            spec.hardness,
            spec.mode,
            spec.strength,
            target_level,
        )?);
    }
    Ok(changed)
}

/// Applies a whole-layer fill (texture paint/clear or elevation level). Color
/// fill is gated like the color brush.
pub fn apply_fill(
    kind: LayerKind,
    cells: &mut LayerCells,
    width: u32,
    height: u32,
    spec: &TerrainFillSpec,
) -> Result<u32, EditError> {
    match spec.mode {
        TerrainFillMode::ColorPaint => return Err(color_gated()),
        TerrainFillMode::TexturePaint | TerrainFillMode::TextureErase => {
            if kind != LayerKind::U8 || !matches!(cells, LayerCells::U8(_)) {
                return Err(EditError::new(
                    "SCO-E-LAYER-KIND",
                    "doku doldurma yalnız u8 doku katmanına uygulanır",
                ));
            }
            let target = if spec.mode == TerrainFillMode::TexturePaint {
                255
            } else {
                0
            };
            let mut changed = 0u32;
            match cells {
                LayerCells::U8(v) => {
                    for c in v.iter_mut() {
                        if *c != target {
                            *c = target;
                            changed += 1;
                        }
                    }
                }
                _ => unreachable!(),
            }
            Ok(changed)
        }
        TerrainFillMode::ElevationLevel => {
            if kind != LayerKind::F32Elevation || !matches!(cells, LayerCells::F32(_)) {
                return Err(EditError::new(
                    "SCO-E-LAYER-KIND",
                    "yükseklik doldurma yalnız -7793 yükseltme katmanına uygulanır",
                ));
            }
            if !spec.value.is_finite() || !(ELEV_MIN..=ELEV_MAX).contains(&spec.value) {
                return Err(EditError::new(
                    "SCO-E-ELEV-RANGE",
                    format!(
                        "hedef yükseklik {} sınır dışında ({ELEV_MIN}..={ELEV_MAX})",
                        spec.value
                    ),
                ));
            }
            if cells.len() != width as usize * height as usize {
                return Err(EditError::new(
                    "SCO-E-RLE-SIZE",
                    "hücre sayısı ızgarayla uyuşmuyor",
                ));
            }
            let mut changed = 0u32;
            match cells {
                LayerCells::F32(v) => {
                    for c in v.iter_mut() {
                        let next = spec.value;
                        if next.to_bits() != c.to_bits() {
                            *c = next;
                            changed += 1;
                        }
                    }
                }
                _ => unreachable!(),
            }
            Ok(changed)
        }
    }
}
