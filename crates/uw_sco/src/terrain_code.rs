//! Warband `terrain_code` hex key codec (S19c, P1-C1).
//!
//! Format verified against two independent public descriptions that agree on
//! every shift and width:
//! - mbmodwiki `SceneObj.html` "Terrain Keys" table (Public Domain; credited
//!   to cmpxchg8b), fetched 2026-12-19;
//! - Swyter `mab-tools/terrain.html` `struct` table (Unlicense), local clone
//!   `_yerel/acikkaynakarastirma/repolar/mab-tools/terrain.html`.
//! No source code was copied: only the field names, bit positions, widths and
//! observed ranges were used. The 15 fields live in six 32-bit little-endian
//! words serialized as 48 hex digits (`0x` + word5..word0), leading zeros
//! often omitted in real scene records (e.g. `0x300028000003e8fa...`).
//!
//! | field          | word | shift | bits |
//! |----------------|------|-------|------|
//! | seed_1         | 0    | 0     | 31   |
//! | seed_2         | 1    | 0     | 31   |
//! | deep_water     | 1    | 31    | 1    |
//! | seed_3         | 2    | 0     | 31   |
//! | size_x         | 3    | 0     | 10   |
//! | size_y         | 3    | 10    | 10   |
//! | shade_occluded | 3    | 30    | 1    |
//! | place_river    | 3    | 31    | 1    |
//! | valley         | 4    | 0     | 7    |
//! | hill_height    | 4    | 7     | 7    |
//! | ruggedness     | 4    | 14    | 7    |
//! | vegetation     | 4    | 21    | 7    |
//! | region_type    | 4    | 28    | 4    |
//! | region_detail  | 5    | 0     | 2    |
//! | disable_grass  | 5    | 2     | 2    |

/// All 15 terrain key fields as unsigned integers (bit widths in comments).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct TerrainCodeFields {
    /// 31 bits.
    pub seed_1: u32,
    /// 31 bits.
    pub seed_2: u32,
    /// 1-bit flag.
    pub deep_water: u32,
    /// 31 bits.
    pub seed_3: u32,
    /// 10 bits.
    pub size_x: u32,
    /// 10 bits.
    pub size_y: u32,
    /// 1-bit flag.
    pub shade_occluded: u32,
    /// 1-bit flag.
    pub place_river: u32,
    /// 7 bits.
    pub valley: u32,
    /// 7 bits.
    pub hill_height: u32,
    /// 7 bits.
    pub ruggedness: u32,
    /// 7 bits.
    pub vegetation: u32,
    /// 4 bits (observed presets 2..=13).
    pub region_type: u32,
    /// 2 bits (polygon size index; game adds 2).
    pub region_detail: u32,
    /// 2 bits (0/1 normally).
    pub disable_grass: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TerrainCodeError {
    /// Field name when the error belongs to one field.
    pub field: Option<&'static str>,
    pub code: &'static str,
    pub message: String,
}

impl TerrainCodeError {
    fn general(code: &'static str, message: impl Into<String>) -> Self {
        TerrainCodeError {
            field: None,
            code,
            message: message.into(),
        }
    }
    fn field(field: &'static str, code: &'static str, message: impl Into<String>) -> Self {
        TerrainCodeError {
            field: Some(field),
            code,
            message: message.into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TerrainCodeResult {
    pub fields: Option<TerrainCodeFields>,
    /// Canonical `0x` + 48 lowercase hex digits when parseable/encodable.
    pub hex: String,
    pub valid: bool,
    pub errors: Vec<TerrainCodeError>,
    /// Non-fatal notes (e.g. unused bits were nonzero in the input).
    pub warnings: Vec<String>,
}

pub const MAX_SEED: u32 = 0x7FFF_FFFF;

/// Decodes a scene record `terrain_code` string. Accepts an optional `0x`
/// prefix and 1..=48 hex digits (left padded with zeros like the game's
/// terrain generator). Invalid input keeps `fields = None` and reports errors;
/// the caller preserves the raw record text.
pub fn decode_terrain_code(input: &str) -> TerrainCodeResult {
    let trimmed = input.trim();
    let body = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
        .unwrap_or(trimmed);
    if body.is_empty() {
        return TerrainCodeResult {
            fields: None,
            hex: trimmed.to_string(),
            valid: false,
            errors: vec![TerrainCodeError::general("SCO-E-TC-EMPTY", "terrain_code boş")],
            warnings: Vec::new(),
        };
    }
    if body.len() > 48 {
        return TerrainCodeResult {
            fields: None,
            hex: trimmed.to_string(),
            valid: false,
            errors: vec![TerrainCodeError::general(
                "SCO-E-TC-LEN",
                format!("terrain_code {} hex karakter; en fazla 48 olmalı", body.len()),
            )],
            warnings: Vec::new(),
        };
    }
    if let Some(bad) = body.chars().find(|c| !c.is_ascii_hexdigit()) {
        return TerrainCodeResult {
            fields: None,
            hex: trimmed.to_string(),
            valid: false,
            errors: vec![TerrainCodeError::general(
                "SCO-E-TC-HEX",
                format!("geçersiz hex karakteri: '{bad}'"),
            )],
            warnings: Vec::new(),
        };
    }
    let padded = format!("{:0>48}", body.to_ascii_lowercase());
    let mut words = [0u32; 6];
    for (i, w) in words.iter_mut().enumerate() {
        let end = 48 - i * 8;
        let start = end - 8;
        *w = u32::from_str_radix(&padded[start..end], 16).unwrap_or(0);
    }
    let fields = TerrainCodeFields {
        seed_1: words[0] & 0x7FFF_FFFF,
        seed_2: words[1] & 0x7FFF_FFFF,
        deep_water: (words[1] >> 31) & 1,
        seed_3: words[2] & 0x7FFF_FFFF,
        size_x: words[3] & 0x3FF,
        size_y: (words[3] >> 10) & 0x3FF,
        shade_occluded: (words[3] >> 30) & 1,
        place_river: (words[3] >> 31) & 1,
        valley: words[4] & 0x7F,
        hill_height: (words[4] >> 7) & 0x7F,
        ruggedness: (words[4] >> 14) & 0x7F,
        vegetation: (words[4] >> 21) & 0x7F,
        region_type: (words[4] >> 28) & 0xF,
        region_detail: words[5] & 0x3,
        disable_grass: (words[5] >> 2) & 0x3,
    };
    let canonical = format!(
        "0x{:08x}{:08x}{:08x}{:08x}{:08x}{:08x}",
        words[5], words[4], words[3], words[2], words[1], words[0]
    );
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    let all_zero = words.iter().all(|w| *w == 0);
    if all_zero {
        errors.push(TerrainCodeError::general(
            "SCO-E-TC-ZERO",
            "terrain_code sıfır — üretilmiş arazi kodu yok",
        ));
    }
    // Bits outside the documented fields are not interpreted; note if nonzero
    // because encoding the 15 fields would clear them.
    let unused = (words[0] >> 31)
        | (words[2] >> 31)
        | (((words[3] >> 20) & 0x3FF) != 0) as u32
        | ((words[5] >> 4) != 0) as u32;
    if unused != 0 {
        warnings.push(
            "Belgelenmeyen bitler sıfır değil; alanlardan yeniden kodlarken bu bitler temizlenir."
                .to_string(),
        );
    }
    TerrainCodeResult {
        fields: Some(fields),
        hex: canonical,
        valid: errors.is_empty(),
        errors,
        warnings,
    }
}

/// Encodes the 15 fields into the canonical 48-hex-digit code. Out-of-range
/// values report a field-level error and leave `hex` empty.
pub fn encode_terrain_code(fields: &TerrainCodeFields) -> TerrainCodeResult {
    let mut errors = Vec::new();
    let mut check = |field: &'static str, value: u32, max: u32| {
        if value > max {
            errors.push(TerrainCodeError::field(
                field,
                "SCO-E-TC-RANGE",
                format!("{field} {value}; izin verilen aralık 0..={max}"),
            ));
        }
    };
    check("seed_1", fields.seed_1, MAX_SEED);
    check("seed_2", fields.seed_2, MAX_SEED);
    check("deep_water", fields.deep_water, 1);
    check("seed_3", fields.seed_3, MAX_SEED);
    check("size_x", fields.size_x, 1023);
    check("size_y", fields.size_y, 1023);
    check("shade_occluded", fields.shade_occluded, 1);
    check("place_river", fields.place_river, 1);
    check("valley", fields.valley, 127);
    check("hill_height", fields.hill_height, 127);
    check("ruggedness", fields.ruggedness, 127);
    check("vegetation", fields.vegetation, 127);
    check("region_type", fields.region_type, 15);
    check("region_detail", fields.region_detail, 3);
    check("disable_grass", fields.disable_grass, 3);
    if !errors.is_empty() {
        return TerrainCodeResult {
            fields: Some(fields.clone()),
            hex: String::new(),
            valid: false,
            errors,
            warnings: Vec::new(),
        };
    }
    let word0 = fields.seed_1 & 0x7FFF_FFFF;
    let word1 = (fields.seed_2 & 0x7FFF_FFFF) | ((fields.deep_water & 1) << 31);
    let word2 = fields.seed_3 & 0x7FFF_FFFF;
    let word3 = (fields.size_x & 0x3FF)
        | ((fields.size_y & 0x3FF) << 10)
        | ((fields.shade_occluded & 1) << 30)
        | ((fields.place_river & 1) << 31);
    let word4 = (fields.valley & 0x7F)
        | ((fields.hill_height & 0x7F) << 7)
        | ((fields.ruggedness & 0x7F) << 14)
        | ((fields.vegetation & 0x7F) << 21)
        | ((fields.region_type & 0xF) << 28);
    let word5 = (fields.region_detail & 0x3) | ((fields.disable_grass & 0x3) << 2);
    let hex = format!(
        "0x{:08x}{:08x}{:08x}{:08x}{:08x}{:08x}",
        word5, word4, word3, word2, word1, word0
    );
    TerrainCodeResult {
        fields: Some(fields.clone()),
        hex,
        valid: true,
        errors: Vec::new(),
        warnings: Vec::new(),
    }
}
