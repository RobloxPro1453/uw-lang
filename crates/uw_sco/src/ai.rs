//! AI walking-mesh helpers (S19d): vertex-only editing helpers, diagnostics,
//! OBJ export and safe OBJ parsing.
//!
//! P1 contract (`SAHNE_ATOLYESI.md` §5.4, §9.3): only the vertex float
//! coordinates may change. Edge records (`face_count`, neighbour indices),
//! face records (`has_more`, extra int, vertex/edge indices) and the section
//! size stay byte-identical to the source. Topology editing (Weld, Connect,
//! Fill, Subdivide, Create Face/AI Mesh, Remove/Delete) is gated until the
//! canonical encoder is proven in game (CHECKUP #11); every request returns
//! `SCO-E-AI-TOPOLOGY-GATED` and never mutates the model.

use std::collections::BTreeMap;

use crate::edit::EditError;
use crate::types::{AiFace, AiMesh};

/// Upper bound for one AI vertex coordinate after an edit (sanity guard only;
/// real scenes are a few hundred metres across).
pub const MAX_AI_COORD: f32 = 100_000.0;
/// OBJ text import limit.
pub const MAX_AI_OBJ_BYTES: usize = 32 * 1024 * 1024;
pub const MAX_AI_OBJ_VERTICES: usize = 500_000;
pub const MAX_AI_OBJ_FACES: usize = 1_000_000;

/// Approved gate text (CHECKUP #11): topology remains disabled until the
/// canonical encoder is proven in game.
pub const AI_TOPOLOGY_GATE_REASON_TR: &str = "AI topolojisi kapalı: kanonik kenar/yüz kodlayıcısı oyunda yürüyüşle doğrulanmadı (CHECKUP #11).";

pub fn ai_topology_gated_error() -> EditError {
    EditError::new("SCO-E-AI-TOPOLOGY-GATED", AI_TOPOLOGY_GATE_REASON_TR)
}

/// Editable AI mesh state: original raw bytes, current parsed view and the
/// untouched tail bytes (edges + faces) copied verbatim on write.
#[derive(Clone, Debug, PartialEq)]
pub struct AiEdit {
    /// Original section bytes (including the 4-byte `section_size`).
    pub raw: Vec<u8>,
    /// Current parsed view; only `vertices` may differ from `raw`.
    pub parsed: AiMesh,
    /// Original bytes after the vertex array (`edge_count` .. section end).
    pub tail_raw: Vec<u8>,
    pub vertices_dirty: bool,
}

impl AiEdit {
    pub fn from_parts(raw: Vec<u8>, parsed: AiMesh) -> Result<AiEdit, EditError> {
        let header = 8usize;
        let verts_len = parsed
            .vertices
            .len()
            .checked_mul(12)
            .ok_or_else(|| EditError::new("SCO-E-INTERNAL", "AI köşe boyu taşıyor"))?;
        let tail_start = header
            .checked_add(verts_len)
            .ok_or_else(|| EditError::new("SCO-E-INTERNAL", "AI köşe boyu taşıyor"))?;
        if raw.len() < tail_start || tail_start > raw.len() {
            return Err(EditError::new(
                "SCO-E-INTERNAL",
                "AI bölümü köşe dizisiyle uyuşmuyor",
            ));
        }
        let tail_raw = raw[tail_start..].to_vec();
        Ok(AiEdit {
            raw,
            parsed,
            tail_raw,
            vertices_dirty: false,
        })
    }

    /// Encodes the section: untouched bytes when no vertex changed, otherwise
    /// new vertex floats + the original edge/face tail bytes. `section_size`
    /// is unchanged because vertex count never changes in P1.
    pub fn encode(&self) -> Result<Vec<u8>, EditError> {
        if !self.vertices_dirty {
            return Ok(self.raw.clone());
        }
        for (i, v) in self.parsed.vertices.iter().enumerate() {
            if !v.iter().all(|c| c.is_finite()) {
                return Err(EditError::new(
                    "SCO-E-AI-NONFINITE",
                    format!("AI köşe #{i}: NaN/sonsuz değer yazılamaz"),
                ));
            }
        }
        let mut out = Vec::with_capacity(self.raw.len());
        out.extend_from_slice(&self.raw[0..4]);
        out.extend_from_slice(&(self.parsed.vertices.len() as u32).to_le_bytes());
        for v in &self.parsed.vertices {
            for c in v {
                out.extend_from_slice(&c.to_le_bytes());
            }
        }
        out.extend_from_slice(&self.tail_raw);
        if out.len() != self.raw.len() {
            return Err(EditError::new(
                "SCO-E-AI-SIZE",
                "AI bölüm boyu köşe taşımada değişmemeli",
            ));
        }
        Ok(out)
    }
}

/// Diagnostic counters for Teşhis (read-only, deterministic).
#[derive(Clone, Debug, PartialEq)]
pub struct AiDiagnostics {
    pub vertices: usize,
    pub edges: usize,
    pub faces: usize,
    pub encoding: String,
    pub boundary_edges: u32,
    pub non_manifold_edges: u32,
    pub face_count_minus_one: u32,
    pub has_more_faces: u32,
    pub non_tri_quad_faces: u32,
    pub zero_area_faces: u32,
    pub duplicate_vertices: u32,
    pub components: u32,
    pub nonfinite_vertices: u32,
    pub out_of_range_refs: u32,
    pub below_ground_vertices: u32,
    /// Data shape passes the canonical-encoder preconditions (still gated).
    pub topology_data_eligible: bool,
    pub topology_gate_reason: String,
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn tri_area2(a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> f32 {
    let n = cross(sub(b, a), sub(c, a));
    (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt()
}

struct UnionFind {
    parent: Vec<u32>,
}

impl UnionFind {
    fn new(n: usize) -> Self {
        UnionFind {
            parent: (0..n as u32).collect(),
        }
    }
    fn find(&mut self, mut x: u32) -> u32 {
        while self.parent[x as usize] != x {
            let p = self.parent[x as usize];
            self.parent[x as usize] = self.parent[p as usize];
            x = p;
        }
        x
    }
    fn union(&mut self, a: u32, b: u32) {
        let ra = self.find(a);
        let rb = self.find(b);
        if ra != rb {
            self.parent[rb as usize] = ra;
        }
    }
}

/// Computes read-only AI diagnostics. `elevation` is an optional
/// `(width, height, cells)` grid; when present, vertices whose Z sits more
/// than 2 m below the nearest grid cell are counted as `below_ground`
/// (column = X, row = Y — same assumption as the preview, CHECKUP pending).
pub fn diagnose_ai(
    mesh: &AiMesh,
    elevation: Option<(u32, u32, &[f32])>,
) -> AiDiagnostics {
    let vc = mesh.vertices.len();
    let ec = mesh.edges.len();
    let mut boundary_edges = 0u32;
    let mut non_manifold_edges = 0u32;
    let mut face_count_minus_one = 0u32;
    let mut has_more_faces = 0u32;
    let mut non_tri_quad_faces = 0u32;
    let mut zero_area_faces = 0u32;
    let mut nonfinite_vertices = 0u32;
    let mut out_of_range_refs = 0u32;
    let mut topology_data_eligible = true;

    // Face-edge incidence counts (works for both edge encodings).
    let mut incidence: BTreeMap<u32, u32> = BTreeMap::new();
    let mut uf = UnionFind::new(vc);
    for edge in &mesh.edges {
        let (fc, a, b) = (edge[0], edge[1], edge[2]);
        match fc {
            -1 => face_count_minus_one += 1,
            1 => {}
            2 => {}
            _ => topology_data_eligible = false,
        }
        if a < 0 || b < 0 || a as usize >= vc || b as usize >= vc {
            out_of_range_refs += 1;
            topology_data_eligible = false;
        } else {
            uf.union(a as u32, b as u32);
        }
    }
    for v in &mesh.vertices {
        if v.iter().any(|c| !c.is_finite()) {
            nonfinite_vertices += 1;
        }
    }
    for face in &mesh.faces {
        let k = face.vertex_indices.len();
        if k != 3 && k != 4 {
            non_tri_quad_faces += 1;
            topology_data_eligible = false;
        }
        match face.has_more {
            0 => {}
            1 => has_more_faces += 1,
            _ => topology_data_eligible = false,
        }
        if face.vertex_indices.iter().any(|&i| i as usize >= vc)
            || face.edge_indices.iter().any(|&i| i as usize >= ec)
        {
            out_of_range_refs += 1;
            topology_data_eligible = false;
        }
        for &e in &face.edge_indices {
            if (e as usize) < ec {
                *incidence.entry(e).or_insert(0) += 1;
            }
        }
        let valid: Vec<usize> = face
            .vertex_indices
            .iter()
            .filter(|&&i| (i as usize) < vc)
            .map(|&i| i as usize)
            .collect();
        if valid.len() == k && k >= 3 {
            for w in valid.windows(2) {
                uf.union(w[0] as u32, w[1] as u32);
            }
            uf.union(valid[0] as u32, valid[k - 1] as u32);
        }
        if k == 3 && valid.len() == 3 {
            let a = mesh.vertices[valid[0]];
            let b = mesh.vertices[valid[1]];
            let c = mesh.vertices[valid[2]];
            if tri_area2(a, b, c) <= 1e-9 {
                zero_area_faces += 1;
            }
        } else if k == 4 && valid.len() == 4 {
            let a = mesh.vertices[valid[0]];
            let b = mesh.vertices[valid[1]];
            let c = mesh.vertices[valid[2]];
            let d = mesh.vertices[valid[3]];
            if tri_area2(a, b, c) + tri_area2(a, c, d) <= 1e-9 {
                zero_area_faces += 1;
            }
        }
    }
    for (_edge_idx, count) in &incidence {
        if *count == 1 {
            boundary_edges += 1;
        } else if *count > 2 {
            non_manifold_edges += 1;
        }
    }
    let mut components = 0u32;
    for i in 0..vc {
        if uf.find(i as u32) == i as u32 {
            components += 1;
        }
    }
    let mut dup_map: BTreeMap<(u32, u32, u32), u32> = BTreeMap::new();
    let mut duplicate_vertices = 0u32;
    for v in &mesh.vertices {
        if v.iter().any(|c| !c.is_finite()) {
            continue;
        }
        let key = (
            if v[0] == 0.0 { 0.0f32 } else { v[0] }.to_bits(),
            if v[1] == 0.0 { 0.0f32 } else { v[1] }.to_bits(),
            if v[2] == 0.0 { 0.0f32 } else { v[2] }.to_bits(),
        );
        let slot = dup_map.entry(key).or_insert(0);
        *slot += 1;
        if *slot > 1 {
            duplicate_vertices += 1;
        }
    }
    let mut below_ground_vertices = 0u32;
    if let Some((w, h, cells)) = elevation {
        if w > 0 && h > 0 && cells.len() as u64 == w as u64 * h as u64 {
            for v in &mesh.vertices {
                if !v.iter().all(|c| c.is_finite()) {
                    continue;
                }
                let gx = v[0].round().clamp(0.0, (w - 1) as f32) as usize;
                let gy = v[1].round().clamp(0.0, (h - 1) as f32) as usize;
                let ground = cells[gy * w as usize + gx];
                if ground.is_finite() && v[2] < ground - 2.0 {
                    below_ground_vertices += 1;
                }
            }
        }
    }

    AiDiagnostics {
        vertices: vc,
        edges: ec,
        faces: mesh.faces.len(),
        encoding: mesh.edge_encoding().to_string(),
        boundary_edges,
        non_manifold_edges,
        face_count_minus_one,
        has_more_faces,
        non_tri_quad_faces,
        zero_area_faces,
        duplicate_vertices,
        components,
        nonfinite_vertices,
        out_of_range_refs,
        below_ground_vertices,
        topology_data_eligible,
        topology_gate_reason: AI_TOPOLOGY_GATE_REASON_TR.to_string(),
    }
}

/// Exports the AI mesh as Wavefront OBJ text. Only vertices and face corner
/// loops are representable in OBJ; edge `face_count` / neighbour masks and
/// `has_more` extra ints are intentionally not exported (they stay in the
/// `.sco` bytes; the header says so).
pub fn export_ai_obj(mesh: &AiMesh) -> String {
    let mut out = String::new();
    out.push_str("# uw_sco AI mesh OBJ export\n");
    out.push_str(&format!(
        "# vertices: {} edges: {} faces: {}\n",
        mesh.vertices.len(),
        mesh.edges.len(),
        mesh.faces.len()
    ));
    out.push_str(
        "# OBJ taşımaz: kenar face_count/komşuluk ve has_more ek alanları .sco içinde ham korunur.\n",
    );
    out.push_str("# Koordinat sırası: X Y Z (Z yükseklik, oyun içi birim).\n");
    for v in &mesh.vertices {
        out.push_str(&format!("v {:?} {:?} {:?}\n", v[0], v[1], v[2]));
    }
    let vc = mesh.vertices.len() as u32;
    for face in &mesh.faces {
        if face.vertex_indices.len() < 3
            || face.vertex_indices.iter().any(|&i| i >= vc)
            || face.vertex_indices.len() > 8
        {
            continue;
        }
        out.push('f');
        for &i in &face.vertex_indices {
            out.push_str(&format!(" {}", i + 1));
        }
        out.push('\n');
    }
    out
}

#[derive(Clone, Debug, PartialEq)]
pub struct ParsedAiObj {
    pub vertices: Vec<[f32; 3]>,
    pub faces: Vec<Vec<u32>>,
    pub ignored_records: usize,
}

/// Safe OBJ parser (vertices + faces only, bounded input, never panics).
/// Supports `v x y z [w]`, `f a b c[/..] [d]` with positive or negative
/// (relative) 1-based indices; `vt`, `vn`, `vp`, `o`, `g`, `s`, `usemtl`,
/// `mtllib`, comments and blank lines are ignored. Faces must have 3 or 4
/// corners because the SCO AI mesh only stores triangles/quads.
pub fn parse_ai_obj(text: &str) -> Result<ParsedAiObj, EditError> {
    if text.len() > MAX_AI_OBJ_BYTES {
        return Err(EditError::new(
            "SCO-E-AI-OBJ-SIZE",
            format!(
                "OBJ metni {} bayt; sınır {MAX_AI_OBJ_BYTES} bayt",
                text.len()
            ),
        ));
    }
    let mut vertices: Vec<[f32; 3]> = Vec::new();
    let mut raw_faces: Vec<Vec<i64>> = Vec::new();
    let mut ignored_records = 0usize;
    for (line_no, raw_line) in text.lines().enumerate() {
        let line = match raw_line.find('#') {
            Some(pos) => &raw_line[..pos],
            None => raw_line,
        }
        .trim();
        if line.is_empty() {
            continue;
        }
        let mut tokens = line.split_whitespace();
        let key = tokens.next().unwrap_or("");
        match key {
            "v" => {
                let nums: Vec<&str> = tokens.collect();
                if nums.len() < 3 || nums.len() > 4 {
                    return Err(EditError::new(
                        "SCO-E-AI-OBJ-SYNTAX",
                        format!("OBJ satır {}: 'v' kaydı 3 (ya da 4) sayı olmalı", line_no + 1),
                    ));
                }
                if vertices.len() >= MAX_AI_OBJ_VERTICES {
                    return Err(EditError::new(
                        "SCO-E-AI-OBJ-SIZE",
                        format!("OBJ köşe sayısı sınırı ({MAX_AI_OBJ_VERTICES}) aşıyor"),
                    ));
                }
                let mut v = [0f32; 3];
                for (i, tok) in nums.iter().take(3).enumerate() {
                    let n: f32 = tok.parse().map_err(|_| {
                        EditError::new(
                            "SCO-E-AI-OBJ-SYNTAX",
                            format!("OBJ satır {}: sayı okunamadı ('{tok}')", line_no + 1),
                        )
                    })?;
                    if !n.is_finite() || n.abs() > MAX_AI_COORD {
                        return Err(EditError::new(
                            "SCO-E-AI-OBJ-SYNTAX",
                            format!(
                                "OBJ satır {}: köşe koordinatı sonlu değil ya da sınır dışı",
                                line_no + 1
                            ),
                        ));
                    }
                    v[i] = n;
                }
                vertices.push(v);
            }
            "f" => {
                if raw_faces.len() >= MAX_AI_OBJ_FACES {
                    return Err(EditError::new(
                        "SCO-E-AI-OBJ-SIZE",
                        format!("OBJ yüz sayısı sınırı ({MAX_AI_OBJ_FACES}) aşıyor"),
                    ));
                }
                let mut face: Vec<i64> = Vec::new();
                for tok in tokens {
                    let first = tok.split('/').next().unwrap_or("");
                    let idx: i64 = first.parse().map_err(|_| {
                        EditError::new(
                            "SCO-E-AI-OBJ-SYNTAX",
                            format!("OBJ satır {}: yüz indeksi okunamadı ('{tok}')", line_no + 1),
                        )
                    })?;
                    if idx == 0 {
                        return Err(EditError::new(
                            "SCO-E-AI-OBJ-SYNTAX",
                            format!("OBJ satır {}: yüz indeksi 0 olamaz", line_no + 1),
                        ));
                    }
                    face.push(idx);
                }
                if face.len() != 3 && face.len() != 4 {
                    return Err(EditError::new(
                        "SCO-E-AI-OBJ-FACE",
                        format!(
                            "OBJ satır {}: yüz {} köşeli; AI mesh yalnız üçgen/dörtgen kabul eder",
                            line_no + 1,
                            face.len()
                        ),
                    ));
                }
                raw_faces.push(face);
            }
            "vt" | "vn" | "vp" | "o" | "g" | "s" | "usemtl" | "mtllib" | "l" | "p" => {
                ignored_records += 1;
            }
            _ => {
                return Err(EditError::new(
                    "SCO-E-AI-OBJ-SYNTAX",
                    format!("OBJ satır {}: tanınmayan kayıt '{key}'", line_no + 1),
                ));
            }
        }
    }
    if vertices.is_empty() || raw_faces.is_empty() {
        return Err(EditError::new(
            "SCO-E-AI-OBJ-EMPTY",
            "OBJ içinde köşe ya da yüz yok",
        ));
    }
    let vc = vertices.len() as i64;
    let mut faces = Vec::with_capacity(raw_faces.len());
    for (fi, face) in raw_faces.iter().enumerate() {
        let mut resolved = Vec::with_capacity(face.len());
        for &idx in face {
            let one_based = if idx > 0 { idx } else { vc + 1 + idx };
            if one_based < 1 || one_based > vc {
                return Err(EditError::new(
                    "SCO-E-AI-OBJ-INDEX",
                    format!(
                        "OBJ yüz #{}: köşe indeksi {} aralık dışı ({} köşe)",
                        fi + 1,
                        idx,
                        vc
                    ),
                ));
            }
            resolved.push((one_based - 1) as u32);
        }
        faces.push(resolved);
    }
    Ok(ParsedAiObj {
        vertices,
        faces,
        ignored_records,
    })
}

/// True when the parsed OBJ describes the exact same topology as `mesh`
/// (vertex count and every face corner list in order). Only then may its
/// vertex coordinates be imported without touching topology.
pub fn obj_matches_ai_topology(parsed: &ParsedAiObj, mesh: &AiMesh) -> bool {
    if parsed.vertices.len() != mesh.vertices.len() || parsed.faces.len() != mesh.faces.len() {
        return false;
    }
    parsed
        .faces
        .iter()
        .zip(mesh.faces.iter())
        .all(|(a, b)| a.as_slice() == b.vertex_indices.as_slice())
}

/// Counts faces whose corner list differs / matches for user reporting.
pub fn obj_topology_diff(parsed: &ParsedAiObj, mesh: &AiMesh) -> (usize, usize) {
    let mut same = 0usize;
    let mut different = 0usize;
    for i in 0..parsed.faces.len().max(mesh.faces.len()) {
        match (parsed.faces.get(i), mesh.faces.get(i)) {
            (Some(a), Some(b)) if a.as_slice() == b.vertex_indices.as_slice() => same += 1,
            _ => different += 1,
        }
    }
    (same, different)
}

/// Builds the AI section bytes for a fresh empty mesh (used by tests only;
/// creating a new AI mesh in a file is gated with topology).
pub fn empty_ai_section() -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&12u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out
}

/// Helper used by tests and diagnostics: vertices of a face as coordinates.
pub fn face_positions(mesh: &AiMesh, face: &AiFace) -> Vec<[f32; 3]> {
    face.vertex_indices
        .iter()
        .filter_map(|&i| mesh.vertices.get(i as usize).copied())
        .collect()
}
