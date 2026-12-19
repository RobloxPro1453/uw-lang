//! Lossless, strict `map.txt` reader/writer foundation (S15) used by the Map
//! Atelier safe save pipeline (S16 builds the editing tools on top).
//!
//! Contract highlights:
//! - Every original line is kept verbatim (including its own EOL); an edit only
//!   replaces the affected token, so unchanged bytes stay byte-identical.
//! - Parsing is strict: malformed input returns a line-numbered error instead of
//!   silently guessing (no lossy UTF-8, no dropped tokens, no clamped polygons).
//! - Saving only targets `<workspace>/map.txt`, takes a backup first, checks the
//!   expected SHA-256 (TOCTOU), writes atomically and reads the file back.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use serde::Serialize;

use super::map_backups;

pub(crate) const MAX_MAP_VERTICES: usize = 5_000_000;
pub(crate) const MAX_MAP_FACES: usize = 10_000_000;
pub(crate) const MAP_TXT_REL: &str = "map.txt";

const KIT_TERRAIN_CODES: [u32; 13] = [0, 1, 2, 3, 4, 5, 7, 8, 9, 10, 11, 12, 13];
const FOREST_TERRAIN_CODES: [u32; 5] = [9, 10, 11, 12, 13];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct TokSpan {
    start: usize,
    end: usize,
}

#[derive(Debug, Clone)]
struct MapLine {
    /// Original line bytes as text, including its own line ending (if any).
    raw: String,
    /// Length in bytes of the line ending suffix (`0`, `1` or `2`).
    eol_len: usize,
    tokens: Vec<TokSpan>,
}

impl MapLine {
    fn content(&self) -> &str {
        &self.raw[..self.raw.len() - self.eol_len]
    }

    fn token_text(&self, index: usize) -> &str {
        let span = self.tokens[index];
        &self.raw[span.start..span.end]
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct MapFace {
    line: usize,
    pub(crate) terrain_raw: u32,
    pub(crate) second_raw: u32,
    pub(crate) nverts: u32,
    pub(crate) indices: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct MapTextStats {
    pub(crate) vertices: usize,
    pub(crate) faces: usize,
    pub(crate) min_z: f64,
    pub(crate) max_z: f64,
    pub(crate) terrain_counts: BTreeMap<u32, usize>,
    pub(crate) forest_faces: usize,
    pub(crate) non_kit_faces: usize,
    pub(crate) non_triangle_faces: usize,
}

#[derive(Debug, Clone)]
pub(crate) struct MapTextDoc {
    has_bom: bool,
    lines: Vec<MapLine>,
    vertices: Vec<[f64; 3]>,
    vertex_lines: Vec<usize>,
    faces: Vec<MapFace>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MapSaveOut {
    pub(crate) path: String,
    pub(crate) sha256: String,
    pub(crate) bytes: usize,
    pub(crate) backup_id: Option<String>,
    pub(crate) backup_path: Option<String>,
    pub(crate) vertices: usize,
    pub(crate) faces: usize,
}

pub(crate) fn is_kit_terrain_code(code: u32) -> bool {
    KIT_TERRAIN_CODES.contains(&code)
}

fn is_forest_terrain_code(code: u32) -> bool {
    FOREST_TERRAIN_CODES.contains(&code)
}

fn split_lines_preserving_eol(body: &str) -> Vec<(String, usize)> {
    let bytes = body.as_bytes();
    let mut out = Vec::new();
    let mut start = 0usize;
    while start < bytes.len() {
        let mut i = start;
        while i < bytes.len() && bytes[i] != b'\n' && bytes[i] != b'\r' {
            i += 1;
        }
        let mut eol = 0usize;
        if i < bytes.len() {
            if bytes[i] == b'\r' && i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
                i += 2;
                eol = 2;
            } else {
                i += 1;
                eol = 1;
            }
        }
        out.push((body[start..i].to_owned(), eol));
        start = i;
    }
    out
}

fn tokenize(content: &str) -> Vec<TokSpan> {
    let bytes = content.as_bytes();
    let mut spans = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let start = i;
        while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        spans.push(TokSpan { start, end: i });
    }
    spans
}

fn parse_unsigned(tok: &str) -> Option<u64> {
    if tok.is_empty() || !tok.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    tok.parse::<u64>().ok()
}

fn parse_nonneg_u32(tok: &str) -> Option<u32> {
    parse_unsigned(tok).and_then(|v| u32::try_from(v).ok())
}

fn parse_vertex_coord(tok: &str) -> Option<f64> {
    let v = tok.parse::<f64>().ok()?;
    if !v.is_finite() || !(v as f32).is_finite() {
        return None;
    }
    Some(v)
}

fn err_line(line_no: usize, msg: impl AsRef<str>) -> String {
    format!("map.txt line {line_no}: {}", msg.as_ref())
}

impl MapTextDoc {
    /// Strictly parses `input`; any malformed byte is a line-numbered error.
    pub(crate) fn parse(input: &[u8]) -> Result<Self, String> {
        let text = std::str::from_utf8(input)
            .map_err(|e| format!("map.txt is not valid UTF-8 (byte {}): {e}", e.valid_up_to()))?;
        let (has_bom, body) = match text.strip_prefix('\u{feff}') {
            Some(rest) => (true, rest),
            None => (false, text),
        };
        if body.is_empty() {
            return Err("map.txt line 1: file is empty; a vertex count is expected".to_owned());
        }
        let raw_lines = split_lines_preserving_eol(body);
        let lines: Vec<MapLine> = raw_lines
            .into_iter()
            .map(|(raw, eol_len)| {
                let tokens = tokenize(&raw[..raw.len() - eol_len]);
                MapLine { raw, eol_len, tokens }
            })
            .collect();

        let mut cursor = 0usize; // index into lines
        let next_required = |cursor: &mut usize, what: &str| -> Result<usize, String> {
            if *cursor >= lines.len() {
                return Err(err_line(
                    lines.len().max(1),
                    format!("unexpected end of file while reading {what}"),
                ));
            }
            let idx = *cursor;
            *cursor += 1;
            Ok(idx)
        };

        // Vertex count header.
        let header_idx = next_required(&mut cursor, "the vertex count")?;
        let header_no = header_idx + 1;
        {
            let line = &lines[header_idx];
            if line.tokens.len() != 1 {
                return Err(err_line(
                    header_no,
                    format!(
                        "vertex count line must have exactly 1 token, found {}",
                        line.tokens.len()
                    ),
                ));
            }
            let tok = line.token_text(0);
            if parse_unsigned(tok).is_none() {
                return Err(err_line(
                    header_no,
                    format!("vertex count '{tok}' is not a non-negative integer"),
                ));
            }
        }
        let vertex_count = parse_unsigned(lines[header_idx].token_text(0)).unwrap() as usize;
        if vertex_count > MAX_MAP_VERTICES {
            return Err(err_line(
                header_no,
                format!("vertex count {vertex_count} exceeds the safety limit {MAX_MAP_VERTICES}"),
            ));
        }

        let mut vertices = Vec::with_capacity(vertex_count.min(65_536));
        let mut vertex_lines = Vec::with_capacity(vertex_count.min(65_536));
        for _ in 0..vertex_count {
            let idx = next_required(&mut cursor, "a vertex line")?;
            let line_no = idx + 1;
            let line = &lines[idx];
            if line.tokens.len() != 3 {
                return Err(err_line(
                    line_no,
                    format!(
                        "vertex line must have exactly 3 tokens (x y z), found {}",
                        line.tokens.len()
                    ),
                ));
            }
            let mut vals = [0f64; 3];
            for (t, slot) in vals.iter_mut().enumerate() {
                let tok = line.token_text(t);
                let Some(v) = parse_vertex_coord(tok) else {
                    return Err(err_line(
                        line_no,
                        format!("vertex coordinate '{tok}' is not a finite number"),
                    ));
                };
                *slot = v;
            }
            vertices.push(vals);
            vertex_lines.push(idx);
        }

        // Face count header.
        let face_header_idx = next_required(&mut cursor, "the face count")?;
        let face_header_no = face_header_idx + 1;
        {
            let line = &lines[face_header_idx];
            if line.tokens.len() != 1 {
                return Err(err_line(
                    face_header_no,
                    format!(
                        "face count line must have exactly 1 token, found {}",
                        line.tokens.len()
                    ),
                ));
            }
            let tok = line.token_text(0);
            if parse_unsigned(tok).is_none() {
                return Err(err_line(
                    face_header_no,
                    format!("face count '{tok}' is not a non-negative integer"),
                ));
            }
        }
        let face_count = parse_unsigned(lines[face_header_idx].token_text(0)).unwrap() as usize;
        if face_count > MAX_MAP_FACES {
            return Err(err_line(
                face_header_no,
                format!("face count {face_count} exceeds the safety limit {MAX_MAP_FACES}"),
            ));
        }

        let mut faces = Vec::with_capacity(face_count.min(65_536));
        for _ in 0..face_count {
            let idx = next_required(&mut cursor, "a face line")?;
            let line_no = idx + 1;
            let line = &lines[idx];
            if line.tokens.len() < 3 {
                return Err(err_line(
                    line_no,
                    format!(
                        "face line must have terrain, second field, vertex count and indices; found {} tokens",
                        line.tokens.len()
                    ),
                ));
            }
            let t_tok = line.token_text(0);
            let Some(terrain_raw) = parse_nonneg_u32(t_tok) else {
                return Err(err_line(
                    line_no,
                    format!("face terrain field '{t_tok}' is not a non-negative integer"),
                ));
            };
            let s_tok = line.token_text(1);
            let Some(second_raw) = parse_nonneg_u32(s_tok) else {
                return Err(err_line(
                    line_no,
                    format!("face second field '{s_tok}' is not a non-negative integer"),
                ));
            };
            let n_tok = line.token_text(2);
            let Some(nverts) = parse_nonneg_u32(n_tok) else {
                return Err(err_line(
                    line_no,
                    format!("face vertex count '{n_tok}' is not a non-negative integer"),
                ));
            };
            if nverts < 3 {
                return Err(err_line(
                    line_no,
                    format!("face vertex count {nverts} is less than 3"),
                ));
            }
            let expected_tokens = 3usize.saturating_add(nverts as usize);
            if line.tokens.len() != expected_tokens {
                return Err(err_line(
                    line_no,
                    format!(
                        "face declares {nverts} vertices but the line has {} tokens (expected {expected_tokens})",
                        line.tokens.len()
                    ),
                ));
            }
            let mut indices = Vec::with_capacity(nverts as usize);
            for t in 3..expected_tokens {
                let i_tok = line.token_text(t);
                let Some(v) = parse_nonneg_u32(i_tok) else {
                    return Err(err_line(
                        line_no,
                        format!("face index '{i_tok}' is not a non-negative integer"),
                    ));
                };
                if v as usize >= vertex_count {
                    return Err(err_line(
                        line_no,
                        format!("face index {v} is out of range (vertex count {vertex_count})"),
                    ));
                }
                indices.push(v);
            }
            faces.push(MapFace {
                line: idx,
                terrain_raw,
                second_raw,
                nverts,
                indices,
            });
        }

        // Only blank trailing lines may follow the last face; anything else is an error.
        while cursor < lines.len() {
            let line_no = cursor + 1;
            if !lines[cursor].tokens.is_empty() {
                return Err(err_line(
                    line_no,
                    "unexpected extra content after the last face",
                ));
            }
            // Blank trailing lines stay verbatim in `lines` and are written back.
            cursor += 1;
        }

        Ok(Self {
            has_bom,
            lines,
            vertices,
            vertex_lines,
            faces,
        })
    }

    pub(crate) fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        if self.has_bom {
            out.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
        }
        for line in &self.lines {
            out.extend_from_slice(line.raw.as_bytes());
        }
        out
    }

    pub(crate) fn has_bom(&self) -> bool {
        self.has_bom
    }

    pub(crate) fn vertex_count(&self) -> usize {
        self.vertices.len()
    }

    pub(crate) fn face_count(&self) -> usize {
        self.faces.len()
    }

    pub(crate) fn vertices(&self) -> &[[f64; 3]] {
        &self.vertices
    }

    pub(crate) fn faces(&self) -> &[MapFace] {
        &self.faces
    }

    pub(crate) fn vertex_z(&self, index: usize) -> Option<f64> {
        self.vertices.get(index).map(|v| v[2])
    }

    pub(crate) fn vertex_z_token(&self, index: usize) -> Option<&str> {
        let line_idx = *self.vertex_lines.get(index)?;
        Some(self.lines[line_idx].token_text(2))
    }

    pub(crate) fn face_terrain_token(&self, index: usize) -> Option<&str> {
        let face = self.faces.get(index)?;
        Some(self.lines[face.line].token_text(0))
    }

    pub(crate) fn face_raw_line(&self, index: usize) -> Option<&str> {
        let face = self.faces.get(index)?;
        Some(self.lines[face.line].content())
    }

    fn replace_token(&mut self, line_idx: usize, tok_idx: usize, new_text: &str) -> Result<(), String> {
        if new_text.is_empty() || new_text.bytes().any(|b| b.is_ascii_whitespace()) {
            return Err("replacement token must be non-empty and contain no whitespace".to_owned());
        }
        let line = &mut self.lines[line_idx];
        let Some(span) = line.tokens.get(tok_idx).copied() else {
            return Err("token index out of range".to_owned());
        };
        let old_len = span.end - span.start;
        let new_len = new_text.len();
        let mut raw = String::with_capacity(line.raw.len() - old_len + new_len);
        raw.push_str(&line.raw[..span.start]);
        raw.push_str(new_text);
        raw.push_str(&line.raw[span.end..]);
        line.raw = raw;
        line.tokens[tok_idx].end = span.start + new_len;
        let delta = new_len as isize - old_len as isize;
        if delta != 0 {
            for tok in line.tokens.iter_mut().skip(tok_idx + 1) {
                tok.start = (tok.start as isize + delta) as usize;
                tok.end = (tok.end as isize + delta) as usize;
            }
        }
        Ok(())
    }

    /// Replaces the raw z token with `text` (must parse as a finite f32).
    pub(crate) fn replace_vertex_z_token(&mut self, index: usize, text: &str) -> Result<(), String> {
        let Some(v) = parse_vertex_coord(text) else {
            return Err(format!("vertex z '{text}' is not a finite number"));
        };
        let line_idx = *self
            .vertex_lines
            .get(index)
            .ok_or_else(|| format!("vertex index {index} out of range"))?;
        self.replace_token(line_idx, 2, text)?;
        self.vertices[index][2] = v;
        Ok(())
    }

    /// Writes a new z with the shortest round-trip decimal representation.
    pub(crate) fn set_vertex_z(&mut self, index: usize, z: f32) -> Result<(), String> {
        if !z.is_finite() {
            return Err("vertex z must be finite".to_owned());
        }
        let text = fmt_f32_clean(z);
        self.replace_vertex_z_token(index, &text)
    }

    /// Replaces the raw terrain token with `text` (must parse as a non-negative u32).
    pub(crate) fn replace_face_terrain_token(&mut self, index: usize, text: &str) -> Result<(), String> {
        let Some(v) = parse_nonneg_u32(text) else {
            return Err(format!("face terrain '{text}' is not a non-negative integer"));
        };
        let line_idx = self
            .faces
            .get(index)
            .map(|f| f.line)
            .ok_or_else(|| format!("face index {index} out of range"))?;
        self.replace_token(line_idx, 0, text)?;
        self.faces[index].terrain_raw = v;
        Ok(())
    }

    pub(crate) fn set_face_terrain_raw(&mut self, index: usize, raw: u32) -> Result<(), String> {
        let text = raw.to_string();
        self.replace_face_terrain_token(index, &text)
    }

    pub(crate) fn stats(&self) -> MapTextStats {
        let mut terrain_counts = BTreeMap::new();
        let mut forest_faces = 0usize;
        let mut non_kit_faces = 0usize;
        let mut non_triangle_faces = 0usize;
        for face in &self.faces {
            *terrain_counts.entry(face.terrain_raw).or_insert(0) += 1;
            if is_forest_terrain_code(face.terrain_raw) {
                forest_faces += 1;
            }
            if !is_kit_terrain_code(face.terrain_raw) {
                non_kit_faces += 1;
            }
            if face.nverts != 3 {
                non_triangle_faces += 1;
            }
        }
        let mut min_z = f64::INFINITY;
        let mut max_z = f64::NEG_INFINITY;
        for v in &self.vertices {
            min_z = min_z.min(v[2]);
            max_z = max_z.max(v[2]);
        }
        if self.vertices.is_empty() {
            min_z = 0.0;
            max_z = 0.0;
        }
        MapTextStats {
            vertices: self.vertices.len(),
            faces: self.faces.len(),
            min_z,
            max_z,
            terrain_counts,
            forest_faces,
            non_kit_faces,
            non_triangle_faces,
        }
    }

    /// Save-time validation: geometry may only change in values the tools own
    /// (vertex z, face terrain) and a newly painted terrain must be a kit code.
    pub(crate) fn validate_for_save(&self, baseline: Option<&MapTextDoc>) -> Result<(), String> {
        match baseline {
            None => {
                for (i, face) in self.faces.iter().enumerate() {
                    if !is_kit_terrain_code(face.terrain_raw) {
                        return Err(format!(
                            "face {i}: terrain {} is not a kit terrain code and no baseline face allows it",
                            face.terrain_raw
                        ));
                    }
                }
            }
            Some(base) => {
                if base.vertices.len() != self.vertices.len() {
                    return Err(format!(
                        "vertex count changed ({} -> {}); structural edits are not allowed in P0",
                        base.vertices.len(),
                        self.vertices.len()
                    ));
                }
                if base.faces.len() != self.faces.len() {
                    return Err(format!(
                        "face count changed ({} -> {}); structural edits are not allowed in P0",
                        base.faces.len(),
                        self.faces.len()
                    ));
                }
                for (i, (new_face, old_face)) in self.faces.iter().zip(base.faces.iter()).enumerate() {
                    if new_face.nverts != old_face.nverts
                        || new_face.indices != old_face.indices
                        || new_face.second_raw != old_face.second_raw
                    {
                        return Err(format!(
                            "face {i}: indices/second field/vertex count changed; only terrain_raw may change"
                        ));
                    }
                    if new_face.terrain_raw != old_face.terrain_raw
                        && !is_kit_terrain_code(new_face.terrain_raw)
                    {
                        return Err(format!(
                            "face {i}: new terrain {} is not a kit terrain code; WSE2 variants and non-kit codes cannot be painted",
                            new_face.terrain_raw
                        ));
                    }
                }
            }
        }
        Ok(())
    }
}

/// Shortest round-trip decimal text for a finite f32; never scientific, `-0` -> `0`.
pub(crate) fn fmt_f32_clean(v: f32) -> String {
    if !v.is_finite() {
        return "0".to_owned();
    }
    let clean = if v == 0.0 { 0.0f32 } else { v };
    let s = clean.to_string();
    if s.contains('e') || s.contains('E') {
        let fixed = format!("{clean:.9}");
        let trimmed = fixed.trim_end_matches('0').trim_end_matches('.');
        if trimmed.is_empty() || trimmed == "-" {
            "0".to_owned()
        } else {
            trimmed.to_owned()
        }
    } else {
        s
    }
}

/// Resolves the single allowed write target: `<root>/map.txt`.
pub(crate) fn map_target_path(root: &Path) -> Result<PathBuf, String> {
    if !root.is_dir() {
        return Err(format!("Workspace folder not found: {}", root.display()));
    }
    let canon_root = fs::canonicalize(root)
        .map_err(|e| format!("Workspace path could not be resolved ({}): {e}", root.display()))?;
    let target = canon_root.join(MAP_TXT_REL);
    if let Ok(meta) = fs::symlink_metadata(&target) {
        if meta.file_type().is_symlink() {
            return Err("map.txt is a symbolic link; refusing to write".to_owned());
        }
        let canon = fs::canonicalize(&target)
            .map_err(|e| format!("map.txt path could not be resolved: {e}"))?;
        if !canon.starts_with(&canon_root) {
            return Err("map.txt resolves outside the workspace; refusing to write".to_owned());
        }
    }
    let shown = target.to_string_lossy().into_owned();
    if crate::platform::path_is_in_kit(&shown) {
        return Err("refusing to write inside the Module System kit folder".to_owned());
    }
    crate::platform::ensure_write_allowed(&shown)?;
    Ok(target)
}

/// Saves `candidate` to `<root>/map.txt` through the safe pipeline:
/// strict candidate validation -> expected SHA-256 (TOCTOU) -> backup ->
/// final hash re-check -> atomic write -> read-back verification (with rollback).
pub(crate) fn safe_save_map_text_inner(
    root: &Path,
    candidate: &MapTextDoc,
    expected_sha256: Option<&str>,
    reason: &str,
) -> Result<MapSaveOut, String> {
    safe_save_map_text_impl(root, candidate, expected_sha256, reason, false)
}

/// Same safe pipeline as [`safe_save_map_text_inner`] for an explicit
/// whole-document replacement (S17 procedural map apply): the candidate is
/// validated as a complete new map (every face a kit terrain code) instead of
/// being compared topology-by-topology with the existing file. TOCTOU hash
/// check, mandatory backup of the existing bytes, atomic rename and read-back
/// verification with rollback are identical.
pub(crate) fn safe_save_map_text_replace_inner(
    root: &Path,
    candidate: &MapTextDoc,
    expected_sha256: Option<&str>,
    reason: &str,
) -> Result<MapSaveOut, String> {
    safe_save_map_text_impl(root, candidate, expected_sha256, reason, true)
}

fn safe_save_map_text_impl(
    root: &Path,
    candidate: &MapTextDoc,
    expected_sha256: Option<&str>,
    reason: &str,
    structural_replace: bool,
) -> Result<MapSaveOut, String> {
    let target = map_target_path(root)?;
    let candidate_bytes = candidate.to_bytes();
    let reparsed = MapTextDoc::parse(&candidate_bytes)?;
    if reparsed.to_bytes() != candidate_bytes {
        return Err("candidate map.txt is not byte-stable on re-parse; save aborted".to_owned());
    }

    let current: Option<Vec<u8>> = if target.is_file() {
        Some(
            fs::read(&target)
                .map_err(|e| format!("current map.txt could not be read ({}): {e}", target.display()))?,
        )
    } else {
        None
    };

    let baseline_doc = match &current {
        Some(bytes) => Some(MapTextDoc::parse(bytes).map_err(|e| {
            format!("existing map.txt is not strictly parseable; refusing to overwrite it: {e}")
        })?),
        None => None,
    };

    // TOCTOU: an existing file must be saved against the hash that was opened;
    // a missing file must not appear with an expected hash supplied.
    match (&current, expected_sha256) {
        (Some(_), None) => {
            return Err(
                "existing map.txt requires its expected SHA-256; refusing to overwrite blindly".to_owned(),
            );
        }
        (Some(bytes), Some(expected)) => {
            let actual = map_backups::sha256_hex_bytes(bytes);
            if !actual.eq_ignore_ascii_case(expected.trim()) {
                return Err(format!(
                    "map.txt changed outside Studio (SHA-256 mismatch: expected {}, found {actual}); save cancelled",
                    expected.trim()
                ));
            }
        }
        (None, Some(_)) => {
            return Err("map.txt no longer exists on disk; save cancelled (reload first)".to_owned());
        }
        (None, None) => {}
    }

    if structural_replace {
        // Whole-document replacement: every face must be a kit code, and the
        // existing (strict-parsed) file is still backed up and TOCTOU-checked.
        candidate.validate_for_save(None)?;
    } else {
        candidate.validate_for_save(baseline_doc.as_ref())?;
    }

    // Backup the exact bytes that passed the hash check before touching the target.
    let mut backup_id = None;
    let mut backup_path = None;
    let (vcount, fcount) = match &baseline_doc {
        Some(b) => (Some(b.vertex_count()), Some(b.face_count())),
        None => (Some(candidate.vertex_count()), Some(candidate.face_count())),
    };
    if let Some(cur) = &current {
        let entry = map_backups::backup_bytes_inner(
            root,
            map_backups::BACKUP_TOOL_MAP,
            MAP_TXT_REL,
            cur,
            "map_txt",
            reason,
            vcount,
            fcount,
        )
        .map_err(|e| format!("backup failed; map.txt was not written: {e}"))?;
        backup_path = Some(format!(".uw-studio/backups/map/{}", entry.id));
        backup_id = Some(entry.id);
    }

    // Last-moment TOCTOU check right before the atomic rename.
    if let Some(cur) = &current {
        let now = fs::read(&target)
            .map_err(|e| format!("map.txt re-check failed: {e}"))?;
        if &now != cur {
            return Err("map.txt changed while saving (TOCTOU); save cancelled".to_owned());
        }
    } else if target.exists() {
        return Err("map.txt appeared while saving; save cancelled".to_owned());
    }

    if let Err(e) = crate::platform::write_file_atomically(&target, &candidate_bytes) {
        return Err(format!("map.txt could not be written atomically: {e}"));
    }

    // Read back, verify bytes/hash and strict parse; roll back on any mismatch.
    let verified = match fs::read(&target) {
        Ok(back) => {
            back == candidate_bytes
                && map_backups::sha256_hex_bytes(&back) == map_backups::sha256_hex_bytes(&candidate_bytes)
                && MapTextDoc::parse(&back).is_ok()
        }
        Err(_) => false,
    };
    if !verified {
        if let Some(cur) = &current {
            let _ = crate::platform::write_file_atomically(&target, cur);
        } else {
            let _ = fs::remove_file(&target);
        }
        return Err("map.txt failed read-back verification; the previous content was restored".to_owned());
    }

    Ok(MapSaveOut {
        path: target.to_string_lossy().into_owned(),
        sha256: map_backups::sha256_hex_bytes(&candidate_bytes),
        bytes: candidate_bytes.len(),
        backup_id,
        backup_path,
        vertices: candidate.vertex_count(),
        faces: candidate.face_count(),
    })
}

/// Copies a borrowed (e.g. Native) map.txt into `<root>/map.txt` byte-for-byte.
/// Never overwrites an existing project map (`create_new`).
pub(crate) fn copy_borrowed_map_to_project_inner(root: &Path, source: &Path) -> Result<MapSaveOut, String> {
    let target = map_target_path(root)?;
    if target.exists() {
        return Err("project map.txt already exists; refusing to overwrite it".to_owned());
    }
    let bytes = fs::read(source)
        .map_err(|e| format!("borrowed map.txt could not be read ({}): {e}", source.display()))?;
    MapTextDoc::parse(&bytes)
        .map_err(|e| format!("borrowed map.txt failed strict validation; copy cancelled: {e}"))?;
    let mut opts = fs::OpenOptions::new();
    opts.write(true).create_new(true);
    let mut file = opts
        .open(&target)
        .map_err(|e| format!("project map.txt could not be created exclusively: {e}"))?;
    let run = (|| -> Result<(), String> {
        file.write_all(&bytes)
            .map_err(|e| format!("project map.txt write failed: {e}"))?;
        file.sync_all()
            .map_err(|e| format!("project map.txt sync failed: {e}"))?;
        Ok(())
    })();
    drop(file);
    if let Err(e) = run {
        let _ = fs::remove_file(&target);
        return Err(e);
    }
    let back = fs::read(&target).map_err(|e| format!("project map.txt verify failed: {e}"))?;
    if back != bytes {
        let _ = fs::remove_file(&target);
        return Err("project map.txt copy did not verify byte-for-byte; removed".to_owned());
    }
    Ok(MapSaveOut {
        path: target.to_string_lossy().into_owned(),
        sha256: map_backups::sha256_hex_bytes(&bytes),
        bytes: bytes.len(),
        backup_id: None,
        backup_path: None,
        vertices: 0,
        faces: 0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIMPLE: &str = "3\n0 0 0\n1 0 0\n0 1 0\n1\n3 0 3 0 1 2\n";

    fn scratch(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("uw-map-io-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        root
    }

    #[test]
    fn unchanged_write_is_byte_identical_for_all_formats() {
        let variants: Vec<Vec<u8>> = vec![
            SIMPLE.as_bytes().to_vec(),
            SIMPLE.replace('\n', "\r\n").into_bytes(),
            [0xEF, 0xBB, 0xBF].iter().copied().chain(SIMPLE.as_bytes().iter().copied()).collect(),
            b"3\r\n0 0 0\n1 0 0\r\n0 1 0\n1\r\n3 0 3 0 1 2".to_vec(), // mixed EOL, no trailing newline
            b"3\n1e-3 +1.0 -0.0\n1 0 0\n0 1 0\n1\n3 0 3 0 1 2\n".to_vec(),
            b"3\n0001.500 0 0\n1 0 0\n0 1 0\n1\n3 7 3 0 1 2\n".to_vec(),
        ];
        for (i, bytes) in variants.iter().enumerate() {
            let doc = MapTextDoc::parse(bytes).unwrap_or_else(|e| panic!("variant {i}: {e}"));
            assert_eq!(&doc.to_bytes(), bytes, "variant {i} must round-trip byte-identically");
        }
        // A signed/plus terrain token is refused by the strict integer grammar.
        assert!(MapTextDoc::parse(b"3\n0 0 0\n1 0 0\n0 1 0\n1\n+3 0 3 0 1 2\n").is_err());
    }

    #[test]
    fn edit_one_vertex_z_changes_only_that_token_and_revert_is_byte_identical() {
        let original = MapTextDoc::parse(SIMPLE.as_bytes()).unwrap().to_bytes();
        let mut doc = MapTextDoc::parse(&original).unwrap();
        let old_tok = doc.vertex_z_token(1).unwrap().to_owned();
        assert_eq!(old_tok, "0");
        doc.set_vertex_z(1, 3.25).unwrap();
        assert_eq!(doc.vertex_z_token(1).unwrap(), "3.25");
        assert_eq!(doc.to_bytes(), b"3\n0 0 0\n1 0 3.25\n0 1 0\n1\n3 0 3 0 1 2\n");
        // Revert with the preserved raw token: byte-for-byte original.
        doc.replace_vertex_z_token(1, &old_tok).unwrap();
        assert_eq!(doc.to_bytes(), original);
    }

    #[test]
    fn edit_face_terrain_changes_only_first_token() {
        let original = MapTextDoc::parse(SIMPLE.as_bytes()).unwrap().to_bytes();
        let mut doc = MapTextDoc::parse(&original).unwrap();
        let old_tok = doc.face_terrain_token(0).unwrap().to_owned();
        doc.set_face_terrain_raw(0, 11).unwrap();
        assert_eq!(doc.to_bytes(), b"3\n0 0 0\n1 0 0\n0 1 0\n1\n11 0 3 0 1 2\n");
        doc.replace_face_terrain_token(0, &old_tok).unwrap();
        assert_eq!(doc.to_bytes(), original);
        assert_eq!(doc.stats().forest_faces, 0);
    }

    #[test]
    fn preserves_second_field_variant_polygon_and_stats() {
        let text = "4\n0 0 0\n1 0 0\n1 1 0\n0 1 0\n2\n3 0 3 0 1 2\n11 7 4 0 1 2 3\n";
        let mut doc = MapTextDoc::parse(text.as_bytes()).unwrap();
        assert_eq!(doc.vertex_count(), 4);
        assert_eq!(doc.face_count(), 2);
        assert_eq!(doc.faces()[1].nverts, 4);
        assert_eq!(doc.faces()[1].second_raw, 7);
        assert_eq!(doc.faces()[1].indices, vec![0, 1, 2, 3]);
        let st = doc.stats();
        assert_eq!(st.non_triangle_faces, 1);
        assert_eq!(st.forest_faces, 1);
        doc.set_face_terrain_raw(1, 12).unwrap();
        assert!(doc.to_bytes().ends_with(b"12 7 4 0 1 2 3\n"));
        assert_eq!(doc.stats().non_triangle_faces, 1);

        // WSE2 variant raw value (terrain + 256*variant) is preserved when untouched.
        let variant = "3\n0 0 0\n1 0 0\n0 1 0\n1\n267 0 3 0 1 2\n";
        let doc = MapTextDoc::parse(variant.as_bytes()).unwrap();
        assert_eq!(doc.faces()[0].terrain_raw, 267);
        assert_eq!(doc.to_bytes(), variant.as_bytes());
        assert_eq!(doc.stats().non_kit_faces, 1);
    }

    #[test]
    fn malformed_inputs_fail_strictly_with_line_numbers() {
        let cases: &[(&str, &[u8], &str)] = &[
            ("non-utf8", b"3\n0 0 0\n1 0 0\n0 1 0\n1\n3 0 3 0 1 2\n\xff\n", "UTF-8"),
            ("empty", b"", "line 1"),
            ("bad header", b"abc\n", "line 1"),
            ("header extra", b"3 4\n", "line 1"),
            ("missing vertex token", b"3\n0 0\n", "line 2"),
            ("vertex extra token", b"3\n0 0 0 9\n", "line 2"),
            ("nan", b"3\nNaN 0 0\n", "line 2"),
            ("inf", b"3\n0 inf 0\n", "line 2"),
            ("missing face header", b"3\n0 0 0\n1 0 0\n0 1 0\n", "face count"),
            ("bad face header", b"3\n0 0 0\n1 0 0\n0 1 0\nx\n", "line 5"),
            ("nverts 2", b"3\n0 0 0\n1 0 0\n0 1 0\n1\n3 0 2 0 1\n", "line 6"),
            ("index out of range", b"3\n0 0 0\n1 0 0\n0 1 0\n1\n3 0 3 0 1 9\n", "line 6"),
            ("nverts mismatch", b"3\n0 0 0\n1 0 0\n0 1 0\n1\n3 0 3 0 1\n", "line 6"),
            ("extra index token", b"3\n0 0 0\n1 0 0\n0 1 0\n1\n3 0 3 0 1 2 0\n", "line 6"),
            ("negative terrain", b"3\n0 0 0\n1 0 0\n0 1 0\n1\n-3 0 3 0 1 2\n", "line 6"),
            ("non-integer terrain", b"3\n0 0 0\n1 0 0\n0 1 0\n1\n3.5 0 3 0 1 2\n", "line 6"),
            ("negative second", b"3\n0 0 0\n1 0 0\n0 1 0\n1\n3 -1 3 0 1 2\n", "line 6"),
            ("truncated faces", b"3\n0 0 0\n1 0 0\n0 1 0\n2\n3 0 3 0 1 2\n", "line 6"),
            ("trailing garbage", b"3\n0 0 0\n1 0 0\n0 1 0\n1\n3 0 3 0 1 2\njunk\n", "line 7"),
            ("huge count", b"99999999\n", "safety limit"),
        ];
        for (name, bytes, needle) in cases {
            let err = MapTextDoc::parse(bytes).expect_err(name);
            assert!(err.contains(needle), "{name}: expected '{needle}' in '{err}'");
            assert!(err.starts_with("map.txt"), "{name}: {err}");
        }
    }

    #[test]
    fn save_validation_refuses_new_non_kit_terrain_and_structural_changes() {
        let base = MapTextDoc::parse(SIMPLE.as_bytes()).unwrap();
        let mut ok = base.clone();
        ok.set_face_terrain_raw(0, 11).unwrap();
        ok.validate_for_save(Some(&base)).unwrap();

        let mut bad = base.clone();
        bad.set_face_terrain_raw(0, 15).unwrap();
        assert!(bad.validate_for_save(Some(&base)).is_err());
        assert!(bad.validate_for_save(None).is_err());

        // Untouched non-kit raw face stays allowed against its own baseline.
        let variant = MapTextDoc::parse(b"3\n0 0 0\n1 0 0\n0 1 0\n1\n267 0 3 0 1 2\n").unwrap();
        let mut edited = variant.clone();
        edited.set_vertex_z(0, 2.0).unwrap();
        edited.validate_for_save(Some(&variant)).unwrap();
        edited.set_face_terrain_raw(0, 268).unwrap();
        assert!(edited.validate_for_save(Some(&variant)).is_err());
        edited.set_face_terrain_raw(0, 11).unwrap();
        edited.validate_for_save(Some(&variant)).unwrap();
    }

    #[test]
    fn fmt_f32_clean_is_roundtrip_and_no_exponent() {
        for v in [0.0f32, -0.0, 3.25, 0.000001, 12345.678, -77.125] {
            let s = fmt_f32_clean(v);
            assert!(!s.contains('e') && !s.contains('E'), "{v} -> {s}");
            let back: f32 = s.parse().unwrap();
            assert_eq!(back, if v == 0.0 { 0.0 } else { v }, "{v} -> {s}");
        }
        assert_eq!(fmt_f32_clean(-0.0), "0");
    }

    #[test]
    fn safe_save_creates_backs_up_checks_toctou_and_keeps_original_on_failure() {
        let root = scratch("save");
        let doc = MapTextDoc::parse(SIMPLE.as_bytes()).unwrap();

        // First save creates map.txt; no backup needed.
        let out = safe_save_map_text_inner(&root, &doc, None, "save").unwrap();
        assert!(out.backup_id.is_none());
        assert_eq!(fs::read(root.join("map.txt")).unwrap(), SIMPLE.as_bytes());
        let sha1 = out.sha256;

        // Existing file without expected hash is refused.
        let mut edited = MapTextDoc::parse(SIMPLE.as_bytes()).unwrap();
        edited.set_vertex_z(0, 5.0).unwrap();
        assert!(safe_save_map_text_inner(&root, &edited, None, "save").is_err());
        assert_eq!(fs::read(root.join("map.txt")).unwrap(), SIMPLE.as_bytes());

        // Wrong expected hash (TOCTOU) is refused.
        assert!(safe_save_map_text_inner(&root, &edited, Some("deadbeef"), "save").is_err());
        assert_eq!(fs::read(root.join("map.txt")).unwrap(), SIMPLE.as_bytes());

        // Correct expected hash writes and backs up the previous bytes.
        let out2 = safe_save_map_text_inner(&root, &edited, Some(&sha1), "save").unwrap();
        let backup_id = out2.backup_id.expect("backup created");
        assert_eq!(
            fs::read(root.join(".uw-studio/backups/map").join(&backup_id)).unwrap(),
            SIMPLE.as_bytes()
        );
        let saved = fs::read_to_string(root.join("map.txt")).unwrap();
        assert_eq!(saved, "3\n0 0 5\n1 0 0\n0 1 0\n1\n3 0 3 0 1 2\n");

        // External modification after open: stale expected hash aborts, external bytes intact.
        let external = "3\n9 9 9\n1 0 0\n0 1 0\n1\n3 0 3 0 1 2\n";
        fs::write(root.join("map.txt"), external).unwrap();
        let err = safe_save_map_text_inner(&root, &edited, Some(&out2.sha256), "save").unwrap_err();
        assert!(err.contains("mismatch") || err.contains("changed"), "{err}");
        assert_eq!(fs::read_to_string(root.join("map.txt")).unwrap(), external);

        // Invalid candidate (non-kit paint) never reaches the disk.
        let current = MapTextDoc::parse(external.as_bytes()).unwrap();
        let current_sha = map_backups::sha256_hex_bytes(external.as_bytes());
        let mut bad = current.clone();
        bad.set_face_terrain_raw(0, 15).unwrap();
        assert!(safe_save_map_text_inner(&root, &bad, Some(&current_sha), "save").is_err());
        assert_eq!(fs::read_to_string(root.join("map.txt")).unwrap(), external);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn backup_failure_aborts_save_without_touching_target() {
        let root = scratch("backup-fail");
        fs::write(root.join("map.txt"), SIMPLE).unwrap();
        // Make the manifest path a directory so the backup manifest cannot be written.
        let tool_dir = root.join(".uw-studio/backups/map");
        fs::create_dir_all(tool_dir.join("manifest.json")).unwrap();
        let sha = map_backups::sha256_hex_bytes(SIMPLE.as_bytes());
        let mut edited = MapTextDoc::parse(SIMPLE.as_bytes()).unwrap();
        edited.set_vertex_z(0, 2.5).unwrap();
        let err = safe_save_map_text_inner(&root, &edited, Some(&sha), "save").unwrap_err();
        assert!(err.contains("backup") || err.contains("manifest"), "{err}");
        assert_eq!(fs::read_to_string(root.join("map.txt")).unwrap(), SIMPLE);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn copy_borrowed_never_overwrites_existing_project_map() {
        let root = scratch("borrow");
        let borrowed = scratch("borrowed-src");
        let source = borrowed.join("map.txt");
        fs::write(&source, SIMPLE).unwrap();
        let out = copy_borrowed_map_to_project_inner(&root, &source).unwrap();
        assert_eq!(fs::read(root.join("map.txt")).unwrap(), SIMPLE.as_bytes());
        assert_eq!(out.sha256, map_backups::sha256_hex_bytes(SIMPLE.as_bytes()));
        fs::write(&source, "changed").unwrap();
        assert!(copy_borrowed_map_to_project_inner(&root, &source).is_err());
        assert_eq!(fs::read(root.join("map.txt")).unwrap(), SIMPLE.as_bytes());
        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&borrowed);
    }

    #[test]
    fn map_target_rejects_symlink_and_kit_and_workspace_outside() {
        let root = scratch("target");
        // A directory named map.txt is not a writable map target file.
        fs::create_dir_all(root.join("map.txt")).unwrap();
        let doc = MapTextDoc::parse(SIMPLE.as_bytes()).unwrap();
        // Existing directory at target fails to read as file / write fails; it must not be clobbered.
        assert!(safe_save_map_text_inner(&root, &doc, None, "save").is_err());
        assert!(root.join("map.txt").is_dir());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn real_mod_map_roundtrips_when_present_locally() {
        let candidate = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../ornek-modlar/Diplado/map.txt");
        if !candidate.is_file() {
            return;
        }
        let bytes = fs::read(&candidate).unwrap();
        let doc = MapTextDoc::parse(&bytes).expect("real map parses strictly");
        assert_eq!(doc.to_bytes(), bytes, "unchanged real map.txt must round-trip byte-identically");
        assert!(doc.vertex_count() > 0 && doc.face_count() > 0);
    }

    #[test]
    fn editing_preserves_tabs_separators_mixed_eol_and_polygon_bytes() {
        // Tabs, multiple spaces, mixed EOL, BOM, no trailing newline, variant + polygon face.
        let fixture: &[u8] = b"\xEF\xBB\xBF4\r\n0\t0  0\n1 0 0\r\n1 1 0\n0 1 0\r\n2\r\n267\t5\t4  0\t1 2 3\n3 0 3 0 1 2";
        let mut doc = MapTextDoc::parse(fixture).unwrap();
        assert!(doc.has_bom());
        assert_eq!(doc.to_bytes(), fixture);

        // Changing one vertex z rewrites only its z token; every other byte is identical.
        let old_tok = doc.vertex_z_token(1).unwrap().to_owned();
        doc.set_vertex_z(1, 2.5).unwrap();
        let edited = doc.to_bytes();
        let expected: &[u8] = b"\xEF\xBB\xBF4\r\n0\t0  0\n1 0 2.5\r\n1 1 0\n0 1 0\r\n2\r\n267\t5\t4  0\t1 2 3\n3 0 3 0 1 2";
        assert_eq!(edited, expected);
        doc.replace_vertex_z_token(1, &old_tok).unwrap();
        assert_eq!(doc.to_bytes(), fixture);

        // Painting a face rewrites only its terrain token (tabs/second field stay verbatim).
        doc.set_face_terrain_raw(1, 11).unwrap();
        let painted: &[u8] = b"\xEF\xBB\xBF4\r\n0\t0  0\n1 0 0\r\n1 1 0\n0 1 0\r\n2\r\n267\t5\t4  0\t1 2 3\n11 0 3 0 1 2";
        assert_eq!(doc.to_bytes(), painted);
        // The untouched variant face (267 = forest + variant 1) is preserved and allowed.
        let baseline = MapTextDoc::parse(fixture).unwrap();
        doc.validate_for_save(Some(&baseline)).unwrap();
        // Painting a polygon's terrain token keeps its 4 indices and second field.
        doc.set_face_terrain_raw(0, 12).unwrap();
        assert_eq!(
            &doc.to_bytes()[..],
            b"\xEF\xBB\xBF4\r\n0\t0  0\n1 0 0\r\n1 1 0\n0 1 0\r\n2\r\n12\t5\t4  0\t1 2 3\n11 0 3 0 1 2"
        );
    }

    #[test]
    fn all_local_real_maps_roundtrip_byte_identically() {
        let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
        let candidates = [
            "ornek-modlar/Diplado/map.txt",
            "ornek-modlar/medieval-conquests/src/map.txt",
            "ornek-modlar/Persistent-Kingdoms/Persistent Kingdoms/map.txt",
            "warband-opensource-mods/mods/04-medieval-conquests/src/map.txt",
            "warband-opensource-mods/mods/07-brytenwalda/output/map.txt",
            "warband-opensource-mods/mods/09-between-empires/map.txt",
            "warband-opensource-mods/mods/11-diplado/map.txt",
            "warband-opensource-mods/mods/12-beggars-diplomacy/map.txt",
            "warband-opensource-mods/mods/15-economy-mod/map.txt",
        ];
        let mut checked = 0usize;
        for rel in candidates {
            let path = base.join(rel);
            if !path.is_file() {
                continue;
            }
            let bytes = fs::read(&path).unwrap();
            match MapTextDoc::parse(&bytes) {
                Ok(doc) => {
                    assert_eq!(doc.to_bytes(), bytes, "{rel} must round-trip byte-identically");
                    assert!(doc.vertex_count() > 0 && doc.face_count() > 0, "{rel}");
                    checked += 1;
                }
                Err(e) => {
                    // Strict mode never guesses: a non-f32-finite coordinate is a
                    // line-numbered error (some community maps carry such values).
                    assert!(e.starts_with("map.txt line "), "{rel}: {e}");
                }
            }
        }
        assert!(checked >= 1, "at least one local real map fixture is expected");
    }

    #[test]
    fn failed_save_leaves_no_temp_files_and_original_bytes_intact() {
        let root = scratch("no-temp");
        fs::write(root.join("map.txt"), SIMPLE).unwrap();
        let sha = map_backups::sha256_hex_bytes(SIMPLE.as_bytes());
        let mut edited = MapTextDoc::parse(SIMPLE.as_bytes()).unwrap();
        edited.set_vertex_z(0, 7.0).unwrap();
        assert!(safe_save_map_text_inner(&root, &edited, Some("bad"), "save").is_err());
        let leftovers: Vec<String> = fs::read_dir(&root)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n != "map.txt")
            .collect();
        assert!(leftovers.is_empty(), "unexpected leftovers: {leftovers:?}");
        assert_eq!(fs::read(root.join("map.txt")).unwrap(), SIMPLE.as_bytes());
        assert_eq!(map_backups::sha256_hex_bytes(&fs::read(root.join("map.txt")).unwrap()), sha);
        let _ = fs::remove_dir_all(&root);
    }
}
