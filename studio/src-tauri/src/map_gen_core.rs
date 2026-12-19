//! Procedural world map generator core (S17).
//!
//! Pure Rust, no third-party code and no new dependency: seed-driven RNG,
//! value / gradient (Perlin-style) / 2D simplex / cellular noise, fBm and
//! ridged fractals, island falloff, peak-distance mountains, optional thermal
//! and droplet hydraulic erosion, smoothing, wind-driven orographic moisture,
//! priority-flood drainage with lakes and carved rivers, and biome → kit
//! terrain-code mapping on a regular `N×N` vertex grid.
//!
//! References are ideas only (no source copied): mapgen4 (Apache-2.0) for
//! constraint painting, mountain distance fields, wind moisture transport and
//! depression-filling flow accumulation; fastnoise-lite / noise-rs (MIT) were
//! the candidate noise providers in the S14 design, but the S17 build keeps a
//! self-contained deterministic implementation so `Cargo.toml` stays untouched.
//!
//! Determinism: only `+ - * /`, `sqrt`, `abs`, `floor`, `clamp` and integer
//! arithmetic are used in the sampling path (no `sin`/`cos`/`exp`/`powf`), all
//! gradients come from a fixed literal table, and every RNG is seeded from
//! `MapGenParams::seed`. The same recipe + generator version always produces
//! byte-identical `map.txt` output (pinned by golden tests).
#![allow(dead_code)]

use std::collections::BinaryHeap;
use std::fmt::Write as _;

use serde::{Deserialize, Serialize};

use super::super::map_io::{fmt_f32_clean, is_kit_terrain_code, MapTextDoc};

pub(crate) const MAP_GEN_VERSION: u32 = 1;
pub(crate) const RECIPE_SCHEMA_VERSION: u32 = 1;
pub(crate) const MAP_GEN_MIN_SIZE: u32 = 17;
pub(crate) const MAP_GEN_MAX_SIZE: u32 = 257;
pub(crate) const MAP_GEN_DEFAULT_SIZE: u32 = 145;
pub(crate) const CANCELLED_MSG: &str = "generation cancelled";

pub(crate) const NOISE_TYPES: [&str; 4] = ["simplex", "perlin", "value", "cellular"];
pub(crate) const EROSION_MODES: [&str; 4] = ["none", "thermal", "hydraulic", "both"];

/// Full parameter set of the procedural generator. Every field has a serde
/// default so older recipes keep loading after new optional knobs are added.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct MapGenParams {
    pub(crate) seed: u64,
    pub(crate) size: u32,
    pub(crate) min_x: f64,
    pub(crate) max_x: f64,
    pub(crate) min_y: f64,
    pub(crate) max_y: f64,
    pub(crate) max_height: f32,
    /// Sea threshold offset (-1..1): 0 is the default coast level.
    pub(crate) sea_level: f32,
    /// Land/sea balance (-1..1): positive grows land, negative grows water.
    pub(crate) balance: f32,
    /// Island/ocean shaping mask strength (0..1).
    pub(crate) island: f32,
    /// Relief / mountain amplitude (0..1).
    pub(crate) relief: f32,
    /// `simplex` | `perlin` | `value` | `cellular`.
    pub(crate) noise_type: String,
    pub(crate) frequency: f32,
    pub(crate) octaves: u32,
    pub(crate) lacunarity: f32,
    pub(crate) gain: f32,
    pub(crate) warp: f32,
    /// Mountain peak density (0..1).
    pub(crate) mountain_freq: f32,
    /// Ridge sharpness (0..1).
    pub(crate) mountain_sharpness: f32,
    pub(crate) hill_height: f32,
    pub(crate) jaggedness: f32,
    pub(crate) noisy_coastlines: f32,
    pub(crate) ocean_depth: f32,
    /// Rainfall / moisture efficiency (0..1).
    pub(crate) rainfall: f32,
    /// Direction the wind blows toward, degrees: 0=E, 90=S, 180=W, 270=N.
    pub(crate) wind_dir: f32,
    /// River onset threshold (0..1); higher means fewer, larger rivers.
    pub(crate) river_threshold: f32,
    /// `none` | `thermal` | `hydraulic` | `both`.
    pub(crate) erosion: String,
    pub(crate) erosion_strength: f32,
    pub(crate) smooth_passes: u32,
    pub(crate) forest: f32,
    /// Temperature shift (-1..1): positive warms the whole map.
    pub(crate) temperature: f32,
}

impl Default for MapGenParams {
    fn default() -> Self {
        Self {
            seed: 12345,
            size: MAP_GEN_DEFAULT_SIZE,
            min_x: -400.0,
            max_x: 400.0,
            min_y: -400.0,
            max_y: 400.0,
            max_height: 16.0,
            sea_level: 0.0,
            balance: 0.0,
            island: 0.45,
            relief: 0.55,
            noise_type: "simplex".to_owned(),
            frequency: 1.6,
            octaves: 5,
            lacunarity: 2.0,
            gain: 0.5,
            warp: 0.0,
            mountain_freq: 0.5,
            mountain_sharpness: 0.55,
            hill_height: 0.35,
            jaggedness: 0.4,
            noisy_coastlines: 0.35,
            ocean_depth: 0.45,
            rainfall: 0.55,
            wind_dir: 270.0,
            river_threshold: 0.5,
            erosion: "none".to_owned(),
            erosion_strength: 0.35,
            smooth_passes: 1,
            forest: 0.5,
            temperature: 0.0,
        }
    }
}

fn check_range(name: &str, v: f32, lo: f32, hi: f32) -> Result<(), String> {
    if !v.is_finite() {
        return Err(format!("parameter `{name}` must be a finite number"));
    }
    if v < lo || v > hi {
        return Err(format!(
            "parameter `{name}` is out of range ({v}); expected {lo}..={hi}"
        ));
    }
    Ok(())
}

impl MapGenParams {
    pub(crate) fn validate(&self) -> Result<(), String> {
        if self.size < MAP_GEN_MIN_SIZE || self.size > MAP_GEN_MAX_SIZE {
            return Err(format!(
                "parameter `size` is out of range ({}); expected {MAP_GEN_MIN_SIZE}..={MAP_GEN_MAX_SIZE}",
                self.size
            ));
        }
        for (name, v) in [
            ("minX", self.min_x),
            ("maxX", self.max_x),
            ("minY", self.min_y),
            ("maxY", self.max_y),
        ] {
            if !v.is_finite() {
                return Err(format!("parameter `{name}` must be a finite number"));
            }
            if v.abs() > 1_000_000.0 {
                return Err(format!("parameter `{name}` is out of range ({v}); expected |value| <= 1000000"));
            }
        }
        let span_x = self.max_x - self.min_x;
        let span_y = self.max_y - self.min_y;
        if !(span_x.is_finite() && span_x >= 1.0 && span_x <= 100_000.0) {
            return Err(format!(
                "world bounds X must span 1..=100000 world units (maxX - minX = {span_x})"
            ));
        }
        if !(span_y.is_finite() && span_y >= 1.0 && span_y <= 100_000.0) {
            return Err(format!(
                "world bounds Y must span 1..=100000 world units (maxY - minY = {span_y})"
            ));
        }
        check_range("maxHeight", self.max_height, 0.5, 100.0)?;
        check_range("seaLevel", self.sea_level, -1.0, 1.0)?;
        check_range("balance", self.balance, -1.0, 1.0)?;
        check_range("island", self.island, 0.0, 1.0)?;
        check_range("relief", self.relief, 0.0, 1.0)?;
        if !NOISE_TYPES.contains(&self.noise_type.as_str()) {
            return Err(format!(
                "unknown noise type `{}`; expected one of {}",
                self.noise_type,
                NOISE_TYPES.join(", ")
            ));
        }
        check_range("frequency", self.frequency, 0.05, 16.0)?;
        if self.octaves < 1 || self.octaves > 8 {
            return Err(format!(
                "parameter `octaves` is out of range ({}); expected 1..=8",
                self.octaves
            ));
        }
        check_range("lacunarity", self.lacunarity, 1.1, 4.0)?;
        check_range("gain", self.gain, 0.05, 0.95)?;
        check_range("warp", self.warp, 0.0, 1.0)?;
        check_range("mountainFreq", self.mountain_freq, 0.0, 1.0)?;
        check_range("mountainSharpness", self.mountain_sharpness, 0.0, 1.0)?;
        check_range("hillHeight", self.hill_height, 0.0, 1.0)?;
        check_range("jaggedness", self.jaggedness, 0.0, 1.0)?;
        check_range("noisyCoastlines", self.noisy_coastlines, 0.0, 1.0)?;
        check_range("oceanDepth", self.ocean_depth, 0.0, 1.0)?;
        check_range("rainfall", self.rainfall, 0.0, 1.0)?;
        check_range("windDir", self.wind_dir, 0.0, 360.0)?;
        check_range("riverThreshold", self.river_threshold, 0.0, 1.0)?;
        if !EROSION_MODES.contains(&self.erosion.as_str()) {
            return Err(format!(
                "unknown erosion mode `{}`; expected one of {}",
                self.erosion,
                EROSION_MODES.join(", ")
            ));
        }
        check_range("erosionStrength", self.erosion_strength, 0.0, 1.0)?;
        if self.smooth_passes > 8 {
            return Err(format!(
                "parameter `smoothPasses` is out of range ({}); expected 0..=8",
                self.smooth_passes
            ));
        }
        check_range("forest", self.forest, 0.0, 1.0)?;
        check_range("temperature", self.temperature, -1.0, 1.0)?;
        Ok(())
    }

    pub(crate) fn vertex_count(&self) -> usize {
        (self.size as usize) * (self.size as usize)
    }

    pub(crate) fn face_count(&self) -> usize {
        let cells = (self.size as usize).saturating_sub(1);
        2 * cells * cells
    }

    pub(crate) fn effective_sea(&self) -> f32 {
        (0.35 + 0.25 * self.sea_level - 0.16 * self.balance).clamp(0.05, 0.95)
    }

    pub(crate) fn river_min_flow(&self) -> f32 {
        3.0 + self.river_threshold * 45.0
    }
}

/// Decodes an optional base64 little-endian f32 constraint grid and validates
/// its shape and value range (`-1..=1`, neutral 0).
pub(crate) fn decode_constraints(
    size: u32,
    constraints_b64: Option<&str>,
) -> Result<Option<Vec<f32>>, String> {
    let Some(b64) = constraints_b64 else {
        return Ok(None);
    };
    let trimmed = b64.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    use base64::Engine as _;
    let raw = base64::engine::general_purpose::STANDARD
        .decode(trimmed)
        .map_err(|e| format!("constraint layer is not valid base64: {e}"))?;
    let expected = (size as usize) * (size as usize) * 4;
    if raw.len() != expected {
        return Err(format!(
            "constraint layer must hold {}×{} f32 values ({expected} bytes); got {} bytes",
            size, size, raw.len()
        ));
    }
    let mut out = Vec::with_capacity(expected / 4);
    for chunk in raw.chunks_exact(4) {
        let v = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        if !v.is_finite() || !(-1.0..=1.0).contains(&v) {
            return Err(format!(
                "constraint layer contains an invalid value ({v}); expected finite -1..=1"
            ));
        }
        out.push(v);
    }
    if out.iter().all(|v| v.abs() <= 1e-6) {
        return Ok(None);
    }
    Ok(Some(out))
}

// ---------------------------------------------------------------------------
// Deterministic RNG (splitmix64 core; PCG-like caller-side streams)
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub(crate) struct MapGenRng {
    state: u64,
}

impl MapGenRng {
    pub(crate) fn new(seed: u64) -> Self {
        Self {
            state: seed.wrapping_add(0x9E37_79B9_7F4A_7C15),
        }
    }

    pub(crate) fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub(crate) fn next_u32(&mut self) -> u32 {
        (self.next_u64() >> 32) as u32
    }

    /// Uniform f32 in `[0, 1)` using 24 random bits.
    pub(crate) fn next_f32(&mut self) -> f32 {
        ((self.next_u32() >> 8) as f32) * (1.0 / 16_777_216.0)
    }

    pub(crate) fn next_range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.next_f32()
    }
}

// ---------------------------------------------------------------------------
// Noise primitives (original implementations, fixed gradient table)
// ---------------------------------------------------------------------------

const GRAD2: [(f32, f32); 16] = [
    (1.0, 0.0),
    (0.923_879_5, 0.382_683_43),
    (0.707_106_77, 0.707_106_77),
    (0.382_683_43, 0.923_879_5),
    (0.0, 1.0),
    (-0.382_683_43, 0.923_879_5),
    (-0.707_106_77, 0.707_106_77),
    (-0.923_879_5, 0.382_683_43),
    (-1.0, 0.0),
    (-0.923_879_5, -0.382_683_43),
    (-0.707_106_77, -0.707_106_77),
    (-0.382_683_43, -0.923_879_5),
    (0.0, -1.0),
    (0.382_683_43, -0.923_879_5),
    (0.707_106_77, -0.707_106_77),
    (0.923_879_5, -0.382_683_43),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NoiseKind {
    Simplex,
    Perlin,
    Value,
    Cellular,
}

impl NoiseKind {
    pub(crate) fn parse(name: &str) -> Result<Self, String> {
        match name {
            "simplex" => Ok(NoiseKind::Simplex),
            "perlin" => Ok(NoiseKind::Perlin),
            "value" => Ok(NoiseKind::Value),
            "cellular" => Ok(NoiseKind::Cellular),
            other => Err(format!("unknown noise type `{other}`")),
        }
    }
}

struct Noise {
    perm: [u8; 512],
    seed: u64,
}

fn fade(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

fn mix64(mut h: u64) -> u64 {
    h = (h ^ (h >> 33)).wrapping_mul(0xFF51_AFD7_ED55_8CCD);
    h = (h ^ (h >> 33)).wrapping_mul(0xC4CE_B9FE_1A85_EC53);
    h ^ (h >> 33)
}

fn hash_lattice(seed: u64, x: i32, y: i32) -> u64 {
    let hx = (x as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let hy = (y as i64 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    mix64(seed ^ hx ^ hy.rotate_left(29))
}

impl Noise {
    fn new(seed: u64) -> Self {
        let mut rng = MapGenRng::new(seed);
        let mut p = [0u8; 256];
        for (i, slot) in p.iter_mut().enumerate() {
            *slot = i as u8;
        }
        for i in (1..256).rev() {
            let j = (rng.next_u64() % (i as u64 + 1)) as usize;
            p.swap(i, j);
        }
        let mut perm = [0u8; 512];
        for (i, slot) in perm.iter_mut().enumerate() {
            *slot = p[i & 255];
        }
        Self { perm, seed }
    }

    fn grad_index(&self, xi: i32, yi: i32) -> usize {
        let x = (xi & 255) as usize;
        let y = (yi & 255) as usize;
        (self.perm[(self.perm[x] as usize + y) & 511] & 15) as usize
    }

    fn value(&self, x: f32, y: f32) -> f32 {
        let xi = x.floor() as i32;
        let yi = y.floor() as i32;
        let xf = x - xi as f32;
        let yf = y - yi as f32;
        let v = |ix: i32, iy: i32| -> f32 {
            let h = hash_lattice(self.seed, ix, iy);
            // 24 bits -> [0, 2) shifted to [-1, 1)
            (((h >> 40) as f32) * (1.0 / 8_388_608.0)) - 1.0
        };
        let v00 = v(xi, yi);
        let v10 = v(xi + 1, yi);
        let v01 = v(xi, yi + 1);
        let v11 = v(xi + 1, yi + 1);
        let u = fade(xf);
        let w = fade(yf);
        let a = v00 + (v10 - v00) * u;
        let b = v01 + (v11 - v01) * u;
        (a + (b - a) * w).clamp(-1.0, 1.0)
    }

    fn perlin(&self, x: f32, y: f32) -> f32 {
        let xi = x.floor() as i32;
        let yi = y.floor() as i32;
        let xf = x - xi as f32;
        let yf = y - yi as f32;
        let g00 = GRAD2[self.grad_index(xi, yi)];
        let g10 = GRAD2[self.grad_index(xi + 1, yi)];
        let g01 = GRAD2[self.grad_index(xi, yi + 1)];
        let g11 = GRAD2[self.grad_index(xi + 1, yi + 1)];
        let d00 = g00.0 * xf + g00.1 * yf;
        let d10 = g10.0 * (xf - 1.0) + g10.1 * yf;
        let d01 = g01.0 * xf + g01.1 * (yf - 1.0);
        let d11 = g11.0 * (xf - 1.0) + g11.1 * (yf - 1.0);
        let u = fade(xf);
        let w = fade(yf);
        let a = d00 + (d10 - d00) * u;
        let b = d01 + (d11 - d01) * u;
        ((a + (b - a) * w) * 1.414_213_6).clamp(-1.0, 1.0)
    }

    /// Classic 2D simplex noise with the same lattice gradients.
    fn simplex(&self, x: f32, y: f32) -> f32 {
        const F2: f32 = 0.366_025_4;
        const G2: f32 = 0.211_324_87;
        let s = (x + y) * F2;
        let i = (x + s).floor() as i32;
        let j = (y + s).floor() as i32;
        let t = (i + j) as f32 * G2;
        let x0 = x - (i as f32 - t);
        let y0 = y - (j as f32 - t);
        let (i1, j1) = if x0 > y0 { (1, 0) } else { (0, 1) };
        let x1 = x0 - i1 as f32 + G2;
        let y1 = y0 - j1 as f32 + G2;
        let x2 = x0 - 1.0 + 2.0 * G2;
        let y2 = y0 - 1.0 + 2.0 * G2;
        let g0 = GRAD2[self.grad_index(i, j)];
        let g1 = GRAD2[self.grad_index(i + i1, j + j1)];
        let g2 = GRAD2[self.grad_index(i + 1, j + 1)];
        let n0 = {
            let t0 = 0.5 - x0 * x0 - y0 * y0;
            if t0 < 0.0 {
                0.0
            } else {
                let t0 = t0 * t0;
                t0 * t0 * (g0.0 * x0 + g0.1 * y0)
            }
        };
        let n1 = {
            let t1 = 0.5 - x1 * x1 - y1 * y1;
            if t1 < 0.0 {
                0.0
            } else {
                let t1 = t1 * t1;
                t1 * t1 * (g1.0 * x1 + g1.1 * y1)
            }
        };
        let n2 = {
            let t2 = 0.5 - x2 * x2 - y2 * y2;
            if t2 < 0.0 {
                0.0
            } else {
                let t2 = t2 * t2;
                t2 * t2 * (g2.0 * x2 + g2.1 * y2)
            }
        };
        ((n0 + n1 + n2) * 70.0).clamp(-1.0, 1.0)
    }

    /// Worley F1 cellular noise: +1 at feature points, lower in between.
    fn cellular(&self, x: f32, y: f32) -> f32 {
        let xi = x.floor() as i32;
        let yi = y.floor() as i32;
        let mut best = 8.0f32;
        for oy in -1..=1 {
            for ox in -1..=1 {
                let cx = xi + ox;
                let cy = yi + oy;
                let h = hash_lattice(self.seed ^ 0x51ED_270B, cx, cy);
                let px = cx as f32 + ((h & 0xFFFF) as f32) * (1.0 / 65_536.0);
                let py = cy as f32 + (((h >> 16) & 0xFFFF) as f32) * (1.0 / 65_536.0);
                let dx = px - x;
                let dy = py - y;
                let d = dx * dx + dy * dy;
                if d < best {
                    best = d;
                }
            }
        }
        (1.0 - best.sqrt() * 1.35).clamp(-1.0, 1.0)
    }

    fn sample(&self, kind: NoiseKind, x: f32, y: f32) -> f32 {
        match kind {
            NoiseKind::Simplex => self.simplex(x, y),
            NoiseKind::Perlin => self.perlin(x, y),
            NoiseKind::Value => self.value(x, y),
            NoiseKind::Cellular => self.cellular(x, y),
        }
    }
}

fn fbm(
    noise: &Noise,
    kind: NoiseKind,
    x: f32,
    y: f32,
    octaves: u32,
    lacunarity: f32,
    gain: f32,
) -> f32 {
    let mut amp = 1.0f32;
    let mut freq = 1.0f32;
    let mut sum = 0.0f32;
    let mut norm = 0.0f32;
    for _ in 0..octaves {
        sum += noise.sample(kind, x * freq, y * freq) * amp;
        norm += amp;
        amp *= gain;
        freq *= lacunarity;
    }
    if norm > 0.0 {
        (sum / norm).clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

fn fbm_ridged(
    noise: &Noise,
    kind: NoiseKind,
    x: f32,
    y: f32,
    octaves: u32,
    lacunarity: f32,
    gain: f32,
    jaggedness: f32,
) -> f32 {
    let mut amp = 1.0f32;
    let mut freq = 1.0f32;
    let mut sum = 0.0f32;
    let mut norm = 0.0f32;
    let mut weight = 1.0f32;
    for _ in 0..octaves {
        let n = noise.sample(kind, x * freq, y * freq);
        let mut sig = 1.0 - n.abs();
        sig = sig * sig;
        sig *= weight;
        weight = (sig * (1.5 + jaggedness * 0.9)).clamp(0.0, 1.0);
        sum += sig * amp;
        norm += amp;
        amp *= gain;
        freq *= lacunarity;
    }
    if norm > 0.0 {
        (sum / norm).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

pub(crate) fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let d = edge1 - edge0;
    if d.abs() < 1e-12 {
        return if x < edge0 { 0.0 } else { 1.0 };
    }
    let t = ((x - edge0) / d).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

// ---------------------------------------------------------------------------
// Noise layer + cache
// ---------------------------------------------------------------------------

/// Heavy, constraint-independent precomputation shared by previews that keep
/// the same seed / noise / terrain-shape parameters (S17 cache keys).
#[derive(Clone)]
pub(crate) struct NoiseLayer {
    pub(crate) key: String,
    pub(crate) size: u32,
    pub(crate) base_height: Vec<f32>,
    pub(crate) climate_noise: Vec<f32>,
    pub(crate) temp_noise: Vec<f32>,
    pub(crate) forest_noise: Vec<f32>,
    pub(crate) peak_count: usize,
}

/// Canonical string for the heavy layer key: version + seed + size + bounds +
/// noise & terrain-shape parameters. Constraint, erosion, smoothing, sea
/// level, climate, river and forest parameters are NOT part of this key, so
/// changing them (or painting constraints) reuses the cached noise layer.
pub(crate) fn noise_key_source(p: &MapGenParams) -> String {
    format!(
        "v{}|seed={}|size={}|bounds={:.6},{:.6},{:.6},{:.6}|maxH={:.6}|island={:.6}|relief={:.6}|noise={}|freq={:.6}|oct={}|lac={:.6}|gain={:.6}|warp={:.6}|mFreq={:.6}|mSharp={:.6}|hill={:.6}|jag={:.6}|coast={:.6}|depth={:.6}",
        MAP_GEN_VERSION,
        p.seed,
        p.size,
        p.min_x,
        p.max_x,
        p.min_y,
        p.max_y,
        p.max_height,
        p.island,
        p.relief,
        p.noise_type,
        p.frequency,
        p.octaves,
        p.lacunarity,
        p.gain,
        p.warp,
        p.mountain_freq,
        p.mountain_sharpness,
        p.hill_height,
        p.jaggedness,
        p.noisy_coastlines,
        p.ocean_depth
    )
}

struct HeapPeak {
    dist: f32,
    idx: u32,
}

impl PartialEq for HeapPeak {
    fn eq(&self, other: &Self) -> bool {
        self.dist == other.dist && self.idx == other.idx
    }
}
impl Eq for HeapPeak {}
impl PartialOrd for HeapPeak {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for HeapPeak {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        // Min-heap on distance; ties resolved by the smaller index.
        other
            .dist
            .total_cmp(&self.dist)
            .then_with(|| other.idx.cmp(&self.idx))
    }
}

/// Multi-source 8-neighbour Dijkstra distance (in grid steps) from jittered
/// peak cells to every vertex (own implementation; no mapgen4 code copied).
fn peak_distance_field(n: usize, peaks: &[usize]) -> Vec<f32> {
    let total = n * n;
    let mut dist = vec![f32::INFINITY; total];
    let mut heap: BinaryHeap<HeapPeak> = BinaryHeap::new();
    for &p in peaks {
        if dist[p] > 0.0 {
            dist[p] = 0.0;
            heap.push(HeapPeak {
                dist: 0.0,
                idx: p as u32,
            });
        }
    }
    let diag = 1.414_213_6f32;
    while let Some(HeapPeak { dist: d, idx }) = heap.pop() {
        let i = idx as usize;
        if d > dist[i] + 1e-6 {
            continue;
        }
        let x = (i % n) as i32;
        let y = (i / n) as i32;
        for (dx, dy) in [
            (-1, -1),
            (0, -1),
            (1, -1),
            (-1, 0),
            (1, 0),
            (-1, 1),
            (0, 1),
            (1, 1),
        ] {
            let nx = x + dx;
            let ny = y + dy;
            if nx < 0 || ny < 0 || nx >= n as i32 || ny >= n as i32 {
                continue;
            }
            let ni = ny as usize * n + nx as usize;
            let step = if dx != 0 && dy != 0 { diag } else { 1.0 };
            let nd = d + step;
            if nd < dist[ni] {
                dist[ni] = nd;
                heap.push(HeapPeak {
                    dist: nd,
                    idx: ni as u32,
                });
            }
        }
    }
    dist
}

/// Builds the heavy noise layer (constraints-independent).
pub(crate) fn compute_noise_layer(params: &MapGenParams, key: String) -> NoiseLayer {
    let n = params.size as usize;
    let total = n * n;
    let kind = NoiseKind::parse(&params.noise_type).unwrap_or(NoiseKind::Simplex);
    let mut srng = MapGenRng::new(params.seed ^ 0xA5A5_5A5A_1234_5678);
    let seeds: Vec<u64> = (0..10).map(|_| srng.next_u64()).collect();
    let base_n = Noise::new(seeds[0]);
    let ridge_n = Noise::new(seeds[1]);
    let warp_x_n = Noise::new(seeds[2]);
    let warp_y_n = Noise::new(seeds[3]);
    let coast_n = Noise::new(seeds[4]);
    let hills_n = Noise::new(seeds[5]);
    let climate_n = Noise::new(seeds[6]);
    let temp_n = Noise::new(seeds[7]);
    let forest_n = Noise::new(seeds[8]);
    let mut peak_rng = MapGenRng::new(seeds[9]);

    let span_x = params.max_x - params.min_x;
    let span_y = params.max_y - params.min_y;
    let max_span = span_x.max(span_y);
    let hx = (span_x / max_span) as f32;
    let hy = (span_y / max_span) as f32;

    let mut base_raw = vec![0.0f32; total];
    let mut ridge_grid = vec![0.0f32; total];
    let mut hills_grid = vec![0.0f32; total];
    let mut climate_noise = vec![0.0f32; total];
    let mut temp_noise = vec![0.0f32; total];
    let mut forest_noise = vec![0.0f32; total];

    let off_x = (seeds[0] & 0xFFFF) as f32 * (1.0 / 512.0);
    let off_y = ((seeds[0] >> 16) & 0xFFFF) as f32 * (1.0 / 512.0);
    let freq = params.frequency;
    let inv = 1.0 / (n as f32 - 1.0);
    let k = 2.0 + (params.mountain_freq * 4.0 + 0.5).floor();
    let peak_grid = k as usize;

    for iy in 0..n {
        let lat = iy as f32 * inv;
        let qy = (0.5 - lat) * 2.0 * hy;
        for ix in 0..n {
            let lon = ix as f32 * inv;
            let qx = (lon - 0.5) * 2.0 * hx;
            let i = iy * n + ix;
            let mut nx = qx * freq + off_x;
            let mut ny = qy * freq + off_y;
            if params.warp > 0.001 {
                let wscale = params.warp * 0.55;
                let wxo = fbm(&warp_x_n, NoiseKind::Perlin, nx * 0.55 + 1.7, ny * 0.55 + 9.2, 2, 2.0, 0.5);
                let wyo = fbm(&warp_y_n, NoiseKind::Perlin, nx * 0.55 - 4.3, ny * 0.55 + 3.1, 2, 2.0, 0.5);
                nx += wxo * wscale;
                ny += wyo * wscale;
            }
            // 1. base height noise (continent/island foundation)
            let noise_v = fbm(
                &base_n,
                kind,
                nx,
                ny,
                params.octaves,
                params.lacunarity,
                params.gain,
            );
            let base = noise_v * 0.5 + 0.5;
            // 2. island/continent falloff with optional noisy coastline
            let d = (qx * qx + qy * qy).sqrt();
            let coast = fbm(&coast_n, NoiseKind::Perlin, nx * 0.85 + 3.1, ny * 0.85 + 7.7, 3, 2.0, 0.5);
            let d_warped = (d + coast * 0.30 * params.noisy_coastlines).max(0.0);
            let falloff = 1.0 - smoothstep(0.18, 1.06, d_warped);
            let mut h = base + params.island * ((falloff - 0.50) * 0.95);
            // 3. deepen low areas (ocean_depth shapes coastal slopes/basins)
            h -= params.ocean_depth * 0.16 * (1.0 - smoothstep(0.18, 0.52, h));
            base_raw[i] = h.clamp(0.0, 1.25);
            // 4. ridge + hill + climate noise layers
            ridge_grid[i] = fbm_ridged(
                &ridge_n,
                kind,
                nx * 1.15 + 11.3,
                ny * 1.15 - 4.7,
                params.octaves.min(5),
                params.lacunarity,
                params.gain,
                params.jaggedness,
            );
            hills_grid[i] = (fbm(&hills_n, kind, nx * 2.7 + 5.5, ny * 2.7 - 2.2, 3, 2.0, 0.5) * 0.5 + 0.5).clamp(0.0, 1.0);
            climate_noise[i] = (fbm(&climate_n, NoiseKind::Perlin, nx * 2.9 + 1.1, ny * 2.9 - 5.9, 3, 2.0, 0.5) * 0.5 + 0.5).clamp(0.0, 1.0);
            temp_noise[i] = fbm(&temp_n, NoiseKind::Perlin, nx * 1.7 - 7.3, ny * 1.7 + 2.9, 2, 2.0, 0.5).clamp(-1.0, 1.0);
            forest_noise[i] = (fbm(&forest_n, NoiseKind::Value, nx * 4.1 + 6.2, ny * 4.1 + 0.4, 3, 2.0, 0.5) * 0.5 + 0.5).clamp(0.0, 1.0);
        }
    }

    // 5. mountain peaks (jittered grid + seed) and their distance field
    let mut peaks: Vec<usize> = Vec::new();
    for gy in 0..peak_grid {
        for gx in 0..peak_grid {
            let u = ((gx as f32 + 0.5) / k - 0.5) + peak_rng.next_range(-0.36, 0.36) / k;
            let v = ((gy as f32 + 0.5) / k - 0.5) + peak_rng.next_range(-0.36, 0.36) / k;
            let px = ((0.5 + u) * (n as f32 - 1.0)).round().clamp(0.0, n as f32 - 1.0) as usize;
            let py = ((0.5 - v) * (n as f32 - 1.0)).round().clamp(0.0, n as f32 - 1.0) as usize;
            let idx = py * n + px;
            if !peaks.contains(&idx) {
                peaks.push(idx);
            }
        }
    }
    peaks.sort_unstable();
    let dist_steps = peak_distance_field(n, &peaks);
    let max_range = 0.16 + 0.10 * (1.0 - params.mountain_freq);

    let mut base_height = vec![0.0f32; total];
    for i in 0..total {
        let ridge_eff = (ridge_grid[i] * 2.0 - 0.5).clamp(0.0, 1.0);
        let dnorm = dist_steps[i] * inv;
        let field = 1.0 - smoothstep(0.015, max_range, dnorm);
        let m = field * (0.42 + 0.58 * ridge_eff);
        let sharp = params.mountain_sharpness;
        let m_shaped = m * (1.0 - sharp + sharp * m);
        let mountain = params.relief * (0.34 * m_shaped + 0.14 * m_shaped * ridge_eff);
        let hill = (hills_grid[i] - 0.5) * (0.05 + 0.16 * params.hill_height) * (0.45 + 0.55 * params.relief);
        base_height[i] = (base_raw[i] + mountain + hill).clamp(0.0, 1.0);
    }

    NoiseLayer {
        key,
        size: params.size,
        base_height,
        climate_noise,
        temp_noise,
        forest_noise,
        peak_count: peaks.len(),
    }
}

// ---------------------------------------------------------------------------
// Derived stages: constraints -> erosion -> smoothing -> climate -> flow
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MapGenStats {
    pub(crate) water_faces: usize,
    pub(crate) lake_faces: usize,
    pub(crate) river_faces: usize,
    pub(crate) forest_faces: usize,
    pub(crate) terrain_counts: std::collections::BTreeMap<u32, usize>,
    pub(crate) min_z: f64,
    pub(crate) max_z: f64,
    pub(crate) peak_count: usize,
    pub(crate) mountain_vertices: usize,
    pub(crate) constraint_cells: usize,
}

pub(crate) struct GenFields {
    pub(crate) sea: f32,
    /// Final normalized height per vertex (water/lake included).
    pub(crate) heights: Vec<f32>,
    /// Land-normalized height 0..1 (0 at/below sea or lake).
    pub(crate) z_norm: Vec<f32>,
    pub(crate) moisture: Vec<f32>,
    pub(crate) temperature: Vec<f32>,
    pub(crate) flow: Vec<f32>,
    pub(crate) is_water: Vec<bool>,
    pub(crate) is_lake: Vec<bool>,
    pub(crate) is_river: Vec<bool>,
    pub(crate) face_terrain: Vec<u32>,
    pub(crate) stats: MapGenStats,
}

fn apply_constraints(h: &mut [f32], constraints: &[f32], sea: f32) {
    for (hv, &c) in h.iter_mut().zip(constraints.iter()) {
        let mag = c.abs();
        if mag <= 0.02 {
            continue;
        }
        let target = if c < 0.0 {
            if c <= -0.6 {
                0.02
            } else {
                (sea - 0.045).max(0.005)
            }
        } else if c < 0.6 {
            (sea + 0.055).min(0.95)
        } else {
            0.90
        };
        let w = smoothstep(0.10, 0.75, mag);
        *hv = *hv * (1.0 - w) + target * w;
    }
}

fn erode_thermal(n: usize, h: &mut [f32], sea: f32, strength: f32, iterations: u32, cancelled: &dyn Fn() -> bool) {
    let talus = 0.006 + 0.020 * (1.0 - strength);
    let rate = 0.22 * strength;
    let mut delta = vec![0.0f32; n * n];
    for _ in 0..iterations {
        if cancelled() {
            return;
        }
        delta.fill(0.0);
        for y in 1..n - 1 {
            for x in 1..n - 1 {
                let i = y * n + x;
                let hi = h[i];
                if hi <= sea {
                    continue;
                }
                let mut out_total = 0.0f32;
                let cap = (hi - sea) * 0.25;
                for (dx, dy) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                    let ni = (y as i32 + dy) as usize * n + (x as i32 + dx) as usize;
                    let diff = hi - h[ni] - talus;
                    if diff > 0.0 && out_total < cap {
                        let move_amt = (diff * rate).min(cap - out_total);
                        delta[ni] += move_amt;
                        out_total += move_amt;
                    }
                }
                delta[i] -= out_total;
            }
        }
        for (hv, dv) in h.iter_mut().zip(delta.iter()) {
            *hv = (*hv + *dv).clamp(0.0, 1.0);
        }
    }
}

fn sample_bilinear(h: &[f32], n: usize, x: f32, y: f32) -> f32 {
    let cx = x.clamp(0.0, (n - 1) as f32);
    let cy = y.clamp(0.0, (n - 1) as f32);
    let x0 = (cx.floor() as usize).min(n - 2);
    let y0 = (cy.floor() as usize).min(n - 2);
    let tx = cx - x0 as f32;
    let ty = cy - y0 as f32;
    let i = y0 * n + x0;
    let h00 = h[i];
    let h10 = h[i + 1];
    let h01 = h[i + n];
    let h11 = h[i + n + 1];
    lerp(lerp(h00, h10, tx), lerp(h01, h11, tx), ty)
}

fn erode_hydraulic(
    n: usize,
    h: &mut [f32],
    sea: f32,
    seed: u64,
    strength: f32,
    cancelled: &dyn Fn() -> bool,
) {
    let mut rng = MapGenRng::new(seed ^ 0x4859_4452_4F4C_4943);
    let total = n as f32;
    let droplets = ((n * n) as f32 * 0.05 * strength).max(48.0) as usize;
    let max_steps = 32usize;
    for d in 0..droplets {
        if d % 64 == 0 && cancelled() {
            return;
        }
        let mut pos_x = rng.next_range(1.0, total - 2.0);
        let mut pos_y = rng.next_range(1.0, total - 2.0);
        let mut dir_x = 0.0f32;
        let mut dir_y = 0.0f32;
        let mut speed = 1.0f32;
        let mut water = 1.0f32;
        let mut sediment = 0.0f32;
        for _ in 0..max_steps {
            let cx = pos_x.floor() as usize;
            let cy = pos_y.floor() as usize;
            if cx == 0 || cy == 0 || cx >= n - 2 || cy >= n - 2 {
                break;
            }
            let tx = pos_x - cx as f32;
            let ty = pos_y - cy as f32;
            let i = cy * n + cx;
            let h00 = h[i];
            let h10 = h[i + 1];
            let h01 = h[i + n];
            let h11 = h[i + n + 1];
            let gx = (h10 - h00) * (1.0 - ty) + (h11 - h01) * ty;
            let gy = (h01 - h00) * (1.0 - tx) + (h11 - h10) * tx;
            let old_h = lerp(lerp(h00, h10, tx), lerp(h01, h11, tx), ty);
            dir_x = dir_x * 0.55 - gx * 0.45;
            dir_y = dir_y * 0.55 - gy * 0.45;
            let len = (dir_x * dir_x + dir_y * dir_y).sqrt();
            if len < 1e-7 {
                let ang = rng.next_f32();
                dir_x = 1.0 - ang * 0.5;
                dir_y = 0.5 - ang;
            } else {
                dir_x /= len;
                dir_y /= len;
            }
            let nx = pos_x + dir_x;
            let ny = pos_y + dir_y;
            if nx < 1.0 || ny < 1.0 || nx > total - 3.0 || ny > total - 3.0 {
                break;
            }
            let new_h = sample_bilinear(h, n, nx, ny);
            let delta_h = new_h - old_h;
            let capacity = (-delta_h).max(0.008) * speed * water * (3.2 + 2.4 * strength);
            if sediment > capacity || delta_h > 0.0 {
                let deposit = if delta_h > 0.0 {
                    sediment.min(delta_h)
                } else {
                    (sediment - capacity) * 0.28
                };
                let deposit = deposit.max(0.0);
                if deposit > 0.0 {
                    // Deposit at the old bilinear cell, but keep lakes/ocean intact.
                    if old_h > sea + 0.002 {
                        let w00 = (1.0 - tx) * (1.0 - ty);
                        let w10 = tx * (1.0 - ty);
                        let w01 = (1.0 - tx) * ty;
                        let w11 = tx * ty;
                        h[i] += deposit * w00;
                        h[i + 1] += deposit * w10;
                        h[i + n] += deposit * w01;
                        h[i + n + 1] += deposit * w11;
                    }
                    sediment -= deposit;
                }
            } else {
                let erode = ((capacity - sediment) * 0.30 * strength).min(-delta_h).max(0.0);
                if erode > 0.0 {
                    let w00 = (1.0 - tx) * (1.0 - ty);
                    let w10 = tx * (1.0 - ty);
                    let w01 = (1.0 - tx) * ty;
                    let w11 = tx * ty;
                    let e0 = (h[i] - erode * w00).max(if h[i] <= sea { h[i] } else { sea + 0.001 });
                    let e1 = (h[i + 1] - erode * w10).max(if h[i + 1] <= sea { h[i + 1] } else { sea + 0.001 });
                    let e2 = (h[i + n] - erode * w01).max(if h[i + n] <= sea { h[i + n] } else { sea + 0.001 });
                    let e3 = (h[i + n + 1] - erode * w11).max(if h[i + n + 1] <= sea { h[i + n + 1] } else { sea + 0.001 });
                    let actual = h[i] + h[i + 1] + h[i + n] + h[i + n + 1] - e0 - e1 - e2 - e3;
                    h[i] = e0;
                    h[i + 1] = e1;
                    h[i + n] = e2;
                    h[i + n + 1] = e3;
                    sediment += actual;
                }
            }
            speed = (speed * speed + (-delta_h).max(0.0) * 3.5).max(0.04).sqrt().min(6.0);
            water *= 0.98;
            pos_x = nx;
            pos_y = ny;
        }
    }
}

fn smooth_height(n: usize, h: &[f32], passes: u32) -> Vec<f32> {
    let mut cur = h.to_vec();
    let mut next = vec![0.0f32; n * n];
    for _ in 0..passes {
        next.copy_from_slice(&cur);
        for y in 1..n - 1 {
            for x in 1..n - 1 {
                let i = y * n + x;
                let sum = cur[i - 1] + cur[i + 1] + cur[i - n] + cur[i + n];
                next[i] = cur[i] * 0.5 + sum * 0.125;
            }
        }
        std::mem::swap(&mut cur, &mut next);
    }
    cur
}

/// Wind axis: returns (along_x, reverse). 0° blows east, 90° south, 180° west,
/// 270° north (north is row 0 / max world Y).
pub(crate) fn wind_axis(wind_dir: f32) -> (bool, bool) {
    let d = ((wind_dir % 360.0) + 360.0) % 360.0;
    let sector = (((d + 45.0) / 90.0).floor() as i32).rem_euclid(4);
    match sector {
        0 => (true, false),  // toward +x (east)
        1 => (false, false), // toward +row (south)
        2 => (true, true),   // toward -x (west)
        _ => (false, true),  // toward -row (north)
    }
}

fn compute_moisture(
    params: &MapGenParams,
    heights: &[f32],
    sea: f32,
    climate_noise: &[f32],
) -> Vec<f32> {
    let n = params.size as usize;
    let (along_x, reverse) = wind_axis(params.wind_dir);
    let mut precip = vec![0.0f32; n * n];
    let rain_eff = params.rainfall;
    let m_start = 0.42 + 0.10 * rain_eff;
    let lines = n;
    for line in 0..lines {
        let mut m = m_start;
        let mut prev_h = 0.0f32;
        for step in 0..n {
            let k = if reverse { n - 1 - step } else { step };
            let idx = if along_x { line * n + k } else { k * n + line };
            let hi = heights[idx];
            if step == 0 {
                prev_h = hi;
            }
            if hi <= sea {
                m += (1.0 - m) * 0.20 * (0.5 + rain_eff);
                precip[idx] = 0.0;
            } else {
                let rise = (hi - prev_h).max(0.0);
                let k_rain = (0.030 + 0.050 * rain_eff + rise * (2.2 + 1.8 * rain_eff)).min(0.84);
                let rain = m * k_rain;
                m = (m - rain).max(0.03) * 0.992;
                precip[idx] = rain;
            }
            prev_h = hi;
        }
    }
    // Lateral diffusion perpendicular to the wind (two 3-point passes).
    let mut tmp = vec![0.0f32; n * n];
    for _ in 0..2 {
        tmp.copy_from_slice(&precip);
        for line in 0..n {
            for step in 0..n {
                let idx = if along_x { line * n + step } else { step * n + line };
                let a = if step > 0 {
                    if along_x { line * n + step - 1 } else { (step - 1) * n + line }
                } else {
                    idx
                };
                let b = if step + 1 < n {
                    if along_x { line * n + step + 1 } else { (step + 1) * n + line }
                } else {
                    idx
                };
                tmp[idx] = (precip[idx] * 2.0 + precip[a] + precip[b]) * 0.25;
            }
        }
        std::mem::swap(&mut precip, &mut tmp);
    }
    let mut moisture = vec![0.0f32; n * n];
    let gain = 8.5 + 3.0 * rain_eff;
    let inv = 1.0 / (n as f32 - 1.0);
    for i in 0..n * n {
        let base = (precip[i] * gain).min(1.0);
        let lat = (i / n) as f32 * inv;
        // Hot southern lowlands dry out (rain shadow still dominates).
        let dryness = smoothstep(0.45, 0.95, lat) * 0.24;
        moisture[i] = (0.34 + base * 0.48
            + climate_noise[i] * 0.20
            + (rain_eff - 0.5) * 0.24
            - dryness)
            .clamp(0.0, 1.0);
    }
    // Water cells inherit moisture from neighbours (keeps coast humid).
    let filled = moisture.clone();
    for y in 0..n {
        for x in 0..n {
            let i = y * n + x;
            if heights[i] <= sea {
                let mut sum = 0.0f32;
                let mut cnt = 0.0f32;
                for dy in -1i32..=1 {
                    for dx in -1i32..=1 {
                        let nx = x as i32 + dx;
                        let ny = y as i32 + dy;
                        if nx >= 0 && ny >= 0 && nx < n as i32 && ny < n as i32 {
                            let ni = ny as usize * n + nx as usize;
                            if heights[ni] > sea {
                                sum += filled[ni];
                                cnt += 1.0;
                            }
                        }
                    }
                }
                if cnt > 0.0 {
                    moisture[i] = sum / cnt;
                }
            }
        }
    }
    moisture
}

struct HeapFlood {
    level: f32,
    idx: u32,
}

impl PartialEq for HeapFlood {
    fn eq(&self, other: &Self) -> bool {
        self.level == other.level && self.idx == other.idx
    }
}
impl Eq for HeapFlood {}
impl PartialOrd for HeapFlood {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for HeapFlood {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        other
            .level
            .total_cmp(&self.level)
            .then_with(|| other.idx.cmp(&self.idx))
    }
}

struct FloodOut {
    order: Vec<usize>,
    parent: Vec<u32>,
    raised: Vec<bool>,
}

/// Priority-flood from ocean cells: builds a drainage tree rooted at the sea
/// and flags land cells below the flood surface as closed-basin lakes.
fn priority_flood(n: usize, h: &[f32], sea: f32) -> FloodOut {
    let total = n * n;
    let mut visited = vec![false; total];
    let mut filled = vec![f32::INFINITY; total];
    let mut parent = vec![u32::MAX; total];
    let mut raised = vec![false; total];
    let mut heap: BinaryHeap<HeapFlood> = BinaryHeap::new();
    let mut any_ocean = false;
    for i in 0..total {
        if h[i] <= sea {
            any_ocean = true;
            visited[i] = true;
            filled[i] = h[i];
            heap.push(HeapFlood {
                level: h[i],
                idx: i as u32,
            });
        }
    }
    if !any_ocean {
        // Fully-land edge case: drain outward from the global minimum cell.
        let mut min_i = 0usize;
        for i in 1..total {
            if h[i] < h[min_i] {
                min_i = i;
            }
        }
        visited[min_i] = true;
        filled[min_i] = h[min_i];
        heap.push(HeapFlood {
            level: h[min_i],
            idx: min_i as u32,
        });
    }
    let mut order = Vec::with_capacity(total);
    while let Some(HeapFlood { level, idx }) = heap.pop() {
        let i = idx as usize;
        if level > filled[i] + 1e-6 {
            continue;
        }
        order.push(i);
        let x = (i % n) as i32;
        let y = (i / n) as i32;
        for (dx, dy) in [
            (-1i32, -1i32),
            (0, -1),
            (1, -1),
            (-1, 0),
            (1, 0),
            (-1, 1),
            (0, 1),
            (1, 1),
        ] {
            let nx = x + dx;
            let ny = y + dy;
            if nx < 0 || ny < 0 || nx >= n as i32 || ny >= n as i32 {
                continue;
            }
            let ni = ny as usize * n + nx as usize;
            if visited[ni] {
                continue;
            }
            visited[ni] = true;
            parent[ni] = i as u32;
            if h[ni] <= filled[i] + 1e-6 {
                filled[ni] = filled[i] + 1e-5;
                raised[ni] = h[ni] > sea;
            } else {
                filled[ni] = h[ni];
            }
            heap.push(HeapFlood {
                level: filled[ni],
                idx: ni as u32,
            });
        }
    }
    FloodOut {
        order,
        parent,
        raised,
    }
}

fn biome_code(
    avg_z: f32,
    avg_moist: f32,
    avg_temp: f32,
    avg_forest: f32,
    params: &MapGenParams,
) -> u32 {
    let forest_field = 0.50 * avg_moist + 0.36 * avg_forest + (params.forest - 0.5) * 0.55;
    let forest = forest_field > 0.48;
    let cold = avg_temp < 0.26;
    let high = avg_z > 0.62;
    if cold {
        return if forest { 12 } else { 4 };
    }
    if high {
        return if forest { 9 } else { 1 };
    }
    if avg_moist < 0.32 {
        return if forest { 13 } else { 5 };
    }
    if avg_moist < 0.47 {
        return if forest { 10 } else { 2 };
    }
    if forest {
        11
    } else {
        3
    }
}

/// Runs every derived stage on top of the cached noise layer.
pub(crate) fn derive_fields(
    params: &MapGenParams,
    constraints: Option<&[f32]>,
    noise: &NoiseLayer,
    cancelled: &dyn Fn() -> bool,
) -> Result<GenFields, String> {
    if cancelled() {
        return Err(CANCELLED_MSG.to_owned());
    }
    let n = params.size as usize;
    let total = n * n;
    let sea = params.effective_sea();
    let mut h = noise.base_height.clone();
    if let Some(c) = constraints {
        apply_constraints(&mut h, c, sea);
    }
    if cancelled() {
        return Err(CANCELLED_MSG.to_owned());
    }
    // Erosion (optional): thermal and/or droplet hydraulic.
    let erosion = params.erosion.as_str();
    if (erosion == "thermal" || erosion == "both") && params.erosion_strength > 0.0 {
        let iters = 2 + (params.erosion_strength * 6.0 + 0.5) as u32;
        erode_thermal(
            n,
            &mut h,
            sea,
            params.erosion_strength,
            iters,
            cancelled,
        );
    }
    if cancelled() {
        return Err(CANCELLED_MSG.to_owned());
    }
    if (erosion == "hydraulic" || erosion == "both") && params.erosion_strength > 0.0 {
        erode_hydraulic(
            n,
            &mut h,
            sea,
            params.seed,
            params.erosion_strength,
            cancelled,
        );
    }
    if cancelled() {
        return Err(CANCELLED_MSG.to_owned());
    }
    // Smoothing passes.
    if params.smooth_passes > 0 {
        h = smooth_height(n, &h, params.smooth_passes);
    }
    if cancelled() {
        return Err(CANCELLED_MSG.to_owned());
    }
    // Climate (moisture/precipitation) on the pre-river land mask.
    let moisture = compute_moisture(params, &h, sea, &noise.climate_noise);
    if cancelled() {
        return Err(CANCELLED_MSG.to_owned());
    }
    // Drainage tree, lakes and rivers.
    let flood = priority_flood(n, &h, sea);
    let mut is_ocean = vec![false; total];
    for i in 0..total {
        is_ocean[i] = h[i] <= sea;
    }
    let mut is_lake = vec![false; total];
    for i in 0..total {
        if !is_ocean[i] && flood.raised[i] {
            is_lake[i] = true;
        }
    }
    let mut flow = vec![1.0f32; total];
    for &idx in flood.order.iter().rev() {
        let p = flood.parent[idx];
        if p != u32::MAX {
            flow[p as usize] += flow[idx];
        }
    }
    let min_flow = params.river_min_flow();
    let mut is_river = vec![false; total];
    for i in 0..total {
        if !is_ocean[i] && !is_lake[i] && flow[i] >= min_flow {
            is_river[i] = true;
            // Carve the river bed; width/energy scales with sqrt(flow).
            let f = (flow[i] / min_flow).max(1.0);
            let carve = 0.014 * f.sqrt().min(4.0);
            h[i] = (h[i] - carve).max(sea + 0.004).min(h[i]);
        }
    }
    if cancelled() {
        return Err(CANCELLED_MSG.to_owned());
    }
    // Final masks, z normalization, temperature.
    let sea_span = (1.0 - sea).max(1e-4);
    let mut z_norm = vec![0.0f32; total];
    let mut is_water = vec![false; total];
    let mut temperature = vec![0.0f32; total];
    let mut mountain_vertices = 0usize;
    let inv = 1.0 / (n as f32 - 1.0);
    for iy in 0..n {
        let lat = iy as f32 * inv;
        for ix in 0..n {
            let i = iy * n + ix;
            let water = is_ocean[i] || is_lake[i];
            is_water[i] = water;
            let zn = if water {
                0.0
            } else {
                ((h[i] - sea) / sea_span).clamp(0.0, 1.0)
            };
            z_norm[i] = zn;
            if zn > 0.62 {
                mountain_vertices += 1;
            }
            let mut t = 0.42 + 0.55 * lat + params.temperature * 0.30 + noise.temp_noise[i] * 0.06 - zn * 0.42;
            if is_lake[i] {
                t += 0.16; // lake surface takes the local lowland temperature
            }
            temperature[i] = t.clamp(0.0, 1.0);
        }
    }
    // Face biomes: two CCW triangles per grid cell (positive XY cross product,
    // matching Native winding), centroid = average of the three vertices.
    let mut face_terrain = Vec::with_capacity(params.face_count());
    let mut water_faces = 0usize;
    let mut lake_faces = 0usize;
    let mut river_faces = 0usize;
    let mut forest_faces = 0usize;
    let mut counts: std::collections::BTreeMap<u32, usize> = std::collections::BTreeMap::new();
    for cy in 0..n - 1 {
        for cx in 0..n - 1 {
            let a = cy * n + cx;
            let b = a + 1;
            let c = a + n;
            let d = c + 1;
            for tri in [[a, c, b], [c, d, b]] {
                let mut any_water = false;
                let mut any_lake = false;
                let mut any_river = false;
                let mut sum_z = 0.0f32;
                let mut sum_m = 0.0f32;
                let mut sum_t = 0.0f32;
                let mut sum_f = 0.0f32;
                for &vi in &tri {
                    any_water |= is_water[vi];
                    any_lake |= is_lake[vi];
                    any_river |= is_river[vi];
                    sum_z += z_norm[vi];
                    sum_m += moisture[vi];
                    sum_t += temperature[vi];
                    sum_f += noise.forest_noise[vi];
                }
                let code = if any_water || any_lake {
                    0
                } else if any_river {
                    8
                } else {
                    biome_code(sum_z / 3.0, sum_m / 3.0, sum_t / 3.0, sum_f / 3.0, params)
                };
                if !is_kit_terrain_code(code) {
                    return Err(format!("generator produced non-kit terrain code {code}"));
                }
                if code == 0 {
                    water_faces += 1;
                    if any_lake {
                        lake_faces += 1;
                    }
                } else if code == 8 {
                    river_faces += 1;
                }
                if matches!(code, 9..=13) {
                    forest_faces += 1;
                }
                *counts.entry(code).or_insert(0) += 1;
                face_terrain.push(code);
            }
        }
    }
    let constraint_cells = constraints
        .map(|c| c.iter().filter(|v| v.abs() > 0.02).count())
        .unwrap_or(0);
    let max_z = z_norm.iter().copied().fold(0.0f32, f32::max) as f64 * params.max_height as f64;
    let stats = MapGenStats {
        water_faces,
        lake_faces,
        river_faces,
        forest_faces,
        terrain_counts: counts,
        min_z: 0.0,
        max_z,
        peak_count: noise.peak_count,
        mountain_vertices,
        constraint_cells,
    };
    Ok(GenFields {
        sea,
        heights: h,
        z_norm,
        moisture,
        temperature,
        flow,
        is_water,
        is_lake,
        is_river,
        face_terrain,
        stats,
    })
}

/// FNV-1a 64 over the f32 bits of the normalized land height grid (golden pin).
pub(crate) fn heights_fingerprint(fields: &GenFields) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for z in &fields.z_norm {
        for b in z.to_le_bytes() {
            hash ^= b as u64;
            hash = hash.wrapping_mul(0x0000_0100_0000_01B3);
        }
    }
    hash
}

/// Builds the `map.txt` text for a generated field set (LF, no BOM, plain
/// kit codes, second face field 0, `3` vertices per face).
pub(crate) fn build_map_text_bytes(params: &MapGenParams, fields: &GenFields) -> Vec<u8> {
    let n = params.size as usize;
    let total = n * n;
    let mut out = String::with_capacity(total * 26 + params.face_count() * 28 + 64);
    let _ = writeln!(out, "{total}");
    let span_x = (params.max_x - params.min_x) as f32;
    let span_y = (params.max_y - params.min_y) as f32;
    let min_x = params.min_x as f32;
    let max_y = params.max_y as f32;
    let inv = 1.0 / (n as f32 - 1.0);
    for iy in 0..n {
        let y = max_y - span_y * (iy as f32 * inv);
        let y_txt = fmt_f32_clean(y);
        for ix in 0..n {
            let x = min_x + span_x * (ix as f32 * inv);
            let i = iy * n + ix;
            let z = if fields.is_water[i] {
                0.0f32
            } else {
                fields.z_norm[i] * params.max_height
            };
            let _ = writeln!(out, "{} {} {}", fmt_f32_clean(x), y_txt, fmt_f32_clean(z));
        }
    }
    let face_count = params.face_count();
    let _ = writeln!(out, "{face_count}");
    let mut f = 0usize;
    for cy in 0..n - 1 {
        for cx in 0..n - 1 {
            let a = cy * n + cx;
            let b = a + 1;
            let c = a + n;
            let d = c + 1;
            let t1 = fields.face_terrain[f];
            let t2 = fields.face_terrain[f + 1];
            f += 2;
            let _ = writeln!(out, "{t1} 0 3 {a} {c} {b}");
            let _ = writeln!(out, "{t2} 0 3 {c} {d} {b}");
        }
    }
    out.into_bytes()
}

/// Complete generated output: strict-parsed document + fingerprint + stats.
pub(crate) struct GeneratedMap {
    pub(crate) bytes: Vec<u8>,
    pub(crate) doc: MapTextDoc,
    pub(crate) fields: GenFields,
    pub(crate) fingerprint: u64,
    pub(crate) noise_key_hit: bool,
}

/// Strict-parses generated bytes back into `MapTextDoc` and validates that all
/// terrain codes are kit codes (the same invariants the safe writer checks).
pub(crate) fn parse_generated_doc(params: &MapGenParams, fields: &GenFields) -> Result<(Vec<u8>, MapTextDoc), String> {
    let bytes = build_map_text_bytes(params, fields);
    let doc = MapTextDoc::parse(&bytes).map_err(|e| format!("generated map.txt failed strict parse: {e}"))?;
    if doc.to_bytes() != bytes {
        return Err("generated map.txt is not byte-stable on re-parse".to_owned());
    }
    if doc.vertex_count() != params.vertex_count() || doc.face_count() != params.face_count() {
        return Err("generated map.txt counts do not match the requested grid".to_owned());
    }
    doc.validate_for_save(None)
        .map_err(|e| format!("generated map.txt failed save validation: {e}"))?;
    Ok((bytes, doc))
}
