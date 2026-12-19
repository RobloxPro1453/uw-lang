//! Map terrain editing session (S16): owns the lossless `map.txt` document,
//! spatial topology, sparse undo/redo deltas (128 steps / 128 MB), preflight
//! summary and the single safe save path (TOCTOU + backup + atomic + verify).
#![allow(dead_code)]

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

use base64::Engine as _;
use serde::Serialize;

use super::map_backups;
use super::map_brush::{
    compute_brush, compute_fill, compute_paint, scope_locked, MapTopology, BrushRequest, FillRequest,
    PaintRequest,
};
use super::map_io::{
    copy_borrowed_map_to_project_inner, fmt_f32_clean, is_kit_terrain_code, map_target_path,
    safe_save_map_text_inner, safe_save_map_text_replace_inner, MapSaveOut, MapTextDoc, MAP_TXT_REL,
};

pub(crate) const MAX_HISTORY_STEPS: usize = 128;
pub(crate) const MAX_HISTORY_BYTES: usize = 128 * 1024 * 1024;

static SESSIONS: OnceLock<Mutex<HashMap<u64, MapDocSession>>> = OnceLock::new();
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn sessions() -> &'static Mutex<HashMap<u64, MapDocSession>> {
    SESSIONS.get_or_init(|| Mutex::new(HashMap::new()))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SourceKind {
    Project,
    Borrowed,
}

impl SourceKind {
    fn as_str(self) -> &'static str {
        match self {
            SourceKind::Project => "project",
            SourceKind::Borrowed => "borrowed",
        }
    }
}

#[derive(Clone)]
struct VertexChange {
    index: u32,
    old_raw: String,
    new_raw: String,
    old_z: f32,
    new_z: f32,
}

#[derive(Clone)]
struct FaceChange {
    index: u32,
    old_raw: String,
    new_raw: String,
    old_terrain: u32,
    new_terrain: u32,
}

/// Whole-document replacement step (S17 procedural draft apply): keeps both
/// full snapshots so undo/redo can swap the document even when the topology
/// (vertex/face counts) differs from the baseline.
#[derive(Clone)]
struct DocReplace {
    before: MapTextDoc,
    after: MapTextDoc,
    switched_from_borrowed: bool,
    borrowed_path: PathBuf,
    borrowed_sha: String,
}

#[derive(Clone)]
struct EditDelta {
    label: String,
    kind: String,
    vertices: Vec<VertexChange>,
    faces: Vec<FaceChange>,
    replace: Option<Box<DocReplace>>,
    bytes: usize,
}

impl EditDelta {
    fn is_empty(&self) -> bool {
        self.vertices.is_empty() && self.faces.is_empty() && self.replace.is_none()
    }

    fn estimate_bytes(&self) -> usize {
        let v: usize = self
            .vertices
            .iter()
            .map(|c| c.old_raw.len() + c.new_raw.len() + 32)
            .sum();
        let f: usize = self
            .faces
            .iter()
            .map(|c| c.old_raw.len() + c.new_raw.len() + 32)
            .sum();
        let r = self
            .replace
            .as_ref()
            .map(|rep| rep.before.to_bytes().len() + rep.after.to_bytes().len() + 96)
            .unwrap_or(0);
        v + f + r + 64
    }
}

struct ActiveStroke {
    label: String,
    kind: String,
    old: BTreeMap<u32, (String, f32)>,
    new: BTreeMap<u32, (String, f32)>,
    flatten_target: Option<f32>,
}

struct MapDocSession {
    doc_id: u64,
    root: PathBuf,
    doc: MapTextDoc,
    baseline: MapTextDoc,
    topology: MapTopology,
    source_kind: SourceKind,
    source_path: PathBuf,
    sha256: String,
    bytes: usize,
    revision: u64,
    saved_revision: u64,
    undo: Vec<EditDelta>,
    redo: Vec<EditDelta>,
    undo_bytes: usize,
    redo_bytes: usize,
    stroke: Option<ActiveStroke>,
    /// True when the current project document has no on-disk `map.txt` base yet
    /// (a generated draft opened in a workspace without a project map): saving
    /// creates the file, and an appearing file cancels the save as TOCTOU.
    pending_new: bool,
    /// Project base remembered while a generated replacement is undone back to
    /// the borrowed (Native) source, restored on redo.
    saved_project_base: Option<(String, bool)>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MapDocStatsOut {
    pub(crate) vertices: usize,
    pub(crate) faces: usize,
    pub(crate) min_z: f64,
    pub(crate) max_z: f64,
    pub(crate) forest_faces: usize,
    pub(crate) non_kit_faces: usize,
    pub(crate) non_triangle_faces: usize,
    pub(crate) water_vertices: usize,
    pub(crate) overfull_edges: usize,
    pub(crate) terrain_counts: BTreeMap<u32, usize>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MapHistoryOut {
    pub(crate) revision: u64,
    pub(crate) saved_revision: u64,
    pub(crate) dirty: bool,
    pub(crate) can_undo: bool,
    pub(crate) can_redo: bool,
    pub(crate) undo_label: Option<String>,
    pub(crate) redo_label: Option<String>,
    pub(crate) history_steps: usize,
    pub(crate) history_bytes: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MapDocSnapshot {
    pub(crate) doc_id: u64,
    pub(crate) root: String,
    pub(crate) source_kind: String,
    pub(crate) source_path: String,
    pub(crate) target_path: String,
    pub(crate) borrowed_path: Option<String>,
    pub(crate) sha256: String,
    pub(crate) bytes: usize,
    pub(crate) has_bom: bool,
    pub(crate) vertices: String,
    pub(crate) faces: String,
    pub(crate) face_offsets: String,
    pub(crate) face_terrain: Vec<u32>,
    pub(crate) vertex_count: usize,
    pub(crate) face_count: usize,
    pub(crate) min_x: f32,
    pub(crate) max_x: f32,
    pub(crate) min_y: f32,
    pub(crate) max_y: f32,
    pub(crate) min_z: f32,
    pub(crate) max_z: f32,
    pub(crate) stats: MapDocStatsOut,
    pub(crate) warnings: Vec<String>,
    pub(crate) revision: u64,
    pub(crate) saved_revision: u64,
    pub(crate) dirty: bool,
    pub(crate) can_undo: bool,
    pub(crate) can_redo: bool,
    pub(crate) undo_label: Option<String>,
    pub(crate) redo_label: Option<String>,
    pub(crate) history_steps: usize,
    pub(crate) history_bytes: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BrushBeginOut {
    pub(crate) locked: bool,
    pub(crate) flatten_target: Option<f32>,
    pub(crate) history: MapHistoryOut,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BrushStepOut {
    pub(crate) changed: Vec<u32>,
    pub(crate) zs: String,
    pub(crate) locked: bool,
    pub(crate) history: MapHistoryOut,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PaintOut {
    pub(crate) changed_faces: Vec<u32>,
    pub(crate) terrain_raw: u32,
    pub(crate) locked: bool,
    pub(crate) history: MapHistoryOut,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FillOut {
    pub(crate) count: usize,
    pub(crate) dry_run: bool,
    pub(crate) affected: Vec<u32>,
    pub(crate) changed_faces: Vec<u32>,
    pub(crate) terrain_raw: u32,
    pub(crate) locked: bool,
    pub(crate) history: MapHistoryOut,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TerrainTransition {
    pub(crate) from: u32,
    pub(crate) to: u32,
    pub(crate) count: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MapDiffSummary {
    pub(crate) changed_vertices: usize,
    pub(crate) changed_faces: usize,
    pub(crate) terrain_transitions: Vec<TerrainTransition>,
    pub(crate) forest_before: usize,
    pub(crate) forest_after: usize,
    pub(crate) min_z_before: f64,
    pub(crate) max_z_before: f64,
    pub(crate) min_z_after: f64,
    pub(crate) max_z_after: f64,
    pub(crate) non_kit_faces: usize,
    pub(crate) non_triangle_faces: usize,
    pub(crate) zero_area_faces: usize,
    pub(crate) overfull_edges: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MapPreflightOut {
    pub(crate) can_save: bool,
    pub(crate) plan_token: String,
    pub(crate) target_path: String,
    pub(crate) source_kind: String,
    pub(crate) source_path: String,
    pub(crate) sha256_current: Option<String>,
    pub(crate) candidate_sha256: String,
    pub(crate) candidate_bytes: usize,
    pub(crate) expected_sha256: Option<String>,
    pub(crate) backup_required: bool,
    pub(crate) summary: MapDiffSummary,
    pub(crate) warnings: Vec<String>,
    pub(crate) errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DocSaveOut {
    pub(crate) saved: MapSaveOut,
    pub(crate) history: MapHistoryOut,
    pub(crate) sha256: String,
    pub(crate) bytes: usize,
}

fn b64_bytes(data: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(data)
}

fn encode_f32s(values: &[f32]) -> String {
    let mut raw = Vec::with_capacity(values.len() * 4);
    for v in values {
        raw.extend_from_slice(&v.to_le_bytes());
    }
    b64_bytes(&raw)
}

fn encode_u32s(values: &[u32]) -> String {
    let mut raw = Vec::with_capacity(values.len() * 4);
    for v in values {
        raw.extend_from_slice(&v.to_le_bytes());
    }
    b64_bytes(&raw)
}

fn read_source(root: &Path) -> Result<(PathBuf, Vec<u8>, SourceKind), String> {
    let target = root.join(MAP_TXT_REL);
    if target.is_file() {
        let bytes = fs::read(&target)
            .map_err(|e| format!("map.txt could not be read ({}): {e}", target.display()))?;
        return Ok((target, bytes, SourceKind::Project));
    }
    if let Some(borrowed) = crate::map_terrain::find_map_txt(Some(root)) {
        if borrowed.is_file() {
            let bytes = fs::read(&borrowed).map_err(|e| {
                format!("borrowed map.txt could not be read ({}): {e}", borrowed.display())
            })?;
            return Ok((borrowed, bytes, SourceKind::Borrowed));
        }
    }
    Err(format!(
        "map.txt not found in workspace ({}) and no Native map.txt is available to borrow",
        root.display()
    ))
}

fn warnings_for(doc: &MapTextDoc, topology: &MapTopology) -> Vec<String> {
    let stats = doc.stats();
    let mut warnings = Vec::new();
    if topology.overfull_edges > 0 {
        warnings.push(format!(
            "{} kenar 2'den fazla yüzle paylaşılıyor (oyun çökmesi iddiası doğrulanmadı; bilgi).",
            topology.overfull_edges
        ));
    }
    if stats.non_kit_faces > 0 {
        warnings.push(format!(
            "{} yüzde kit dışı ham arazi değeri (WSE2 varyantı / 15) var; dokunulmadıkça korunur, UW derleyicisi bu değerleri doğrulamaz.",
            stats.non_kit_faces
        ));
    }
    if stats.non_triangle_faces > 0 {
        warnings.push(format!(
            "{} çokgen yüz (üçgen değil); korunur, yalnız tür/yükseklik düzenlenebilir.",
            stats.non_triangle_faces
        ));
    }
    if stats.forest_faces > 4990 {
        warnings.push(format!(
            "Orman yüzü sayısı {} (TME'nin 4990 karo eşiği bizim üçgen sayımıyla doğrulanmadı; bilgi).",
            stats.forest_faces
        ));
    }
    warnings
}

fn stats_out(doc: &MapTextDoc, topology: &MapTopology) -> MapDocStatsOut {
    let stats = doc.stats();
    MapDocStatsOut {
        vertices: stats.vertices,
        faces: stats.faces,
        min_z: stats.min_z,
        max_z: stats.max_z,
        forest_faces: stats.forest_faces,
        non_kit_faces: stats.non_kit_faces,
        non_triangle_faces: stats.non_triangle_faces,
        water_vertices: topology.water_vertex.iter().filter(|w| **w).count(),
        overfull_edges: topology.overfull_edges,
        terrain_counts: stats.terrain_counts,
    }
}

impl MapDocSession {
    fn history(&self) -> MapHistoryOut {
        MapHistoryOut {
            revision: self.revision,
            saved_revision: self.saved_revision,
            dirty: self.revision != self.saved_revision,
            can_undo: !self.undo.is_empty(),
            can_redo: !self.redo.is_empty(),
            undo_label: self.undo.last().map(|d| d.label.clone()),
            redo_label: self.redo.last().map(|d| d.label.clone()),
            history_steps: self.undo.len(),
            history_bytes: self.undo_bytes,
        }
    }

    fn snapshot(&self) -> MapDocSnapshot {
        let verts = self.doc.vertices();
        let mut f32s = Vec::with_capacity(verts.len() * 3);
        let (mut min_x, mut max_x) = (f32::INFINITY, f32::NEG_INFINITY);
        let (mut min_y, mut max_y) = (f32::INFINITY, f32::NEG_INFINITY);
        let (mut min_z, mut max_z) = (f32::INFINITY, f32::NEG_INFINITY);
        for v in verts {
            let (x, y, z) = (v[0] as f32, v[1] as f32, v[2] as f32);
            f32s.push(x);
            f32s.push(y);
            f32s.push(z);
            min_x = min_x.min(x);
            max_x = max_x.max(x);
            min_y = min_y.min(y);
            max_y = max_y.max(y);
            min_z = min_z.min(z);
            max_z = max_z.max(z);
        }
        if verts.is_empty() {
            min_x = 0.0;
            max_x = 0.0;
            min_y = 0.0;
            max_y = 0.0;
            min_z = 0.0;
            max_z = 0.0;
        }
        let mut indices = Vec::new();
        let mut offsets = Vec::with_capacity(self.doc.faces().len() + 1);
        let mut terrain = Vec::with_capacity(self.doc.faces().len());
        offsets.push(0u32);
        for face in self.doc.faces() {
            for &i in &face.indices {
                indices.push(i);
            }
            offsets.push(indices.len() as u32);
            terrain.push(face.terrain_raw);
        }
        let target = map_target_path(&self.root)
            .unwrap_or_else(|_| self.root.join(MAP_TXT_REL));
        let warnings = warnings_for(&self.doc, &self.topology);
        let history = self.history();
        MapDocSnapshot {
            doc_id: self.doc_id,
            root: self.root.to_string_lossy().into_owned(),
            source_kind: self.source_kind.as_str().to_owned(),
            source_path: self.source_path.to_string_lossy().into_owned(),
            target_path: target.to_string_lossy().into_owned(),
            borrowed_path: if self.source_kind == SourceKind::Borrowed {
                Some(self.source_path.to_string_lossy().into_owned())
            } else {
                None
            },
            sha256: self.sha256.clone(),
            bytes: self.bytes,
            has_bom: self.doc.has_bom(),
            vertices: encode_f32s(&f32s),
            faces: encode_u32s(&indices),
            face_offsets: encode_u32s(&offsets),
            face_terrain: terrain,
            vertex_count: self.doc.vertex_count(),
            face_count: self.doc.face_count(),
            min_x,
            max_x,
            min_y,
            max_y,
            min_z,
            max_z,
            stats: stats_out(&self.doc, &self.topology),
            warnings,
            revision: history.revision,
            saved_revision: history.saved_revision,
            dirty: history.dirty,
            can_undo: history.can_undo,
            can_redo: history.can_redo,
            undo_label: history.undo_label,
            redo_label: history.redo_label,
            history_steps: history.history_steps,
            history_bytes: history.history_bytes,
        }
    }

    fn push_delta(&mut self, delta: EditDelta) {
        if delta.is_empty() {
            return;
        }
        self.redo.clear();
        self.redo_bytes = 0;
        self.undo_bytes += delta.bytes;
        self.undo.push(delta);
        while self.undo.len() > MAX_HISTORY_STEPS {
            let dropped = self.undo.remove(0);
            self.undo_bytes = self.undo_bytes.saturating_sub(dropped.bytes);
        }
        while self.undo.len() > 1 && self.undo_bytes > MAX_HISTORY_BYTES {
            let dropped = self.undo.remove(0);
            self.undo_bytes = self.undo_bytes.saturating_sub(dropped.bytes);
        }
        self.revision += 1;
    }

    fn apply_vertex_change(&mut self, index: u32, raw: &str) -> Result<(), String> {
        self.doc.replace_vertex_z_token(index as usize, raw)
    }

    fn apply_face_change(&mut self, index: u32, raw: &str) -> Result<(), String> {
        self.doc.replace_face_terrain_token(index as usize, raw)
    }

    fn undo_inner(&mut self) -> Result<(), String> {
        let Some(delta) = self.undo.pop() else {
            return Ok(());
        };
        self.undo_bytes = self.undo_bytes.saturating_sub(delta.bytes);
        if let Some(rep) = &delta.replace {
            let rep = rep.clone();
            self.doc = rep.before.clone();
            self.topology = MapTopology::build(&self.doc);
            self.bytes = self.doc.to_bytes().len();
            if rep.switched_from_borrowed {
                // Remember where the project session stood (possibly already
                // saved as the generated map) and go back to the borrowed base.
                self.saved_project_base = Some((self.sha256.clone(), self.pending_new));
                self.source_kind = SourceKind::Borrowed;
                self.source_path = rep.borrowed_path.clone();
                self.sha256 = rep.borrowed_sha.clone();
                self.pending_new = false;
            }
            self.redo_bytes += delta.bytes;
            self.redo.push(delta);
            self.revision += 1;
            return Ok(());
        }
        // Apply in reverse; on failure, try to restore already-reverted changes.
        let mut err: Option<String> = None;
        for c in &delta.vertices {
            if let Err(e) = self.apply_vertex_change(c.index, &c.old_raw) {
                err = Some(e);
                break;
            }
        }
        if err.is_none() {
            for c in &delta.faces {
                if let Err(e) = self.apply_face_change(c.index, &c.old_raw) {
                    err = Some(e);
                    break;
                }
            }
        }
        if let Some(e) = err {
            // Put the document back into the pre-undo state (best effort).
            for c in &delta.vertices {
                let _ = self.apply_vertex_change(c.index, &c.new_raw);
            }
            for c in &delta.faces {
                let _ = self.apply_face_change(c.index, &c.new_raw);
            }
            self.undo_bytes += delta.bytes;
            self.undo.push(delta);
            return Err(e);
        }
        self.redo_bytes += delta.bytes;
        self.redo.push(delta);
        self.revision += 1;
        Ok(())
    }

    fn redo_inner(&mut self) -> Result<(), String> {
        let Some(delta) = self.redo.pop() else {
            return Ok(());
        };
        self.redo_bytes = self.redo_bytes.saturating_sub(delta.bytes);
        if let Some(rep) = &delta.replace {
            let rep = rep.clone();
            self.doc = rep.after.clone();
            self.topology = MapTopology::build(&self.doc);
            self.bytes = self.doc.to_bytes().len();
            if rep.switched_from_borrowed {
                self.source_kind = SourceKind::Project;
                self.source_path = self
                    .root
                    .join(MAP_TXT_REL);
                if let Some((sha, pending)) = self.saved_project_base.take() {
                    self.sha256 = sha;
                    self.pending_new = pending;
                } else {
                    self.sha256 = String::new();
                    self.pending_new = true;
                }
            }
            self.undo_bytes += delta.bytes;
            self.undo.push(delta);
            self.revision += 1;
            return Ok(());
        }
        let mut err: Option<String> = None;
        for c in &delta.vertices {
            if let Err(e) = self.apply_vertex_change(c.index, &c.new_raw) {
                err = Some(e);
                break;
            }
        }
        if err.is_none() {
            for c in &delta.faces {
                if let Err(e) = self.apply_face_change(c.index, &c.new_raw) {
                    err = Some(e);
                    break;
                }
            }
        }
        if let Some(e) = err {
            for c in &delta.vertices {
                let _ = self.apply_vertex_change(c.index, &c.old_raw);
            }
            for c in &delta.faces {
                let _ = self.apply_face_change(c.index, &c.old_raw);
            }
            self.redo_bytes += delta.bytes;
            self.redo.push(delta);
            return Err(e);
        }
        self.undo_bytes += delta.bytes;
        self.undo.push(delta);
        self.revision += 1;
        Ok(())
    }

    fn preflight_inner(&self) -> Result<MapPreflightOut, String> {
        let candidate_bytes = self.doc.to_bytes();
        let candidate_doc = MapTextDoc::parse(&candidate_bytes)?;
        if candidate_doc.to_bytes() != candidate_bytes {
            return Err("candidate map.txt is not byte-stable on re-parse".to_owned());
        }
        let mut errors = Vec::new();
        // Whole-document replacement (procedural draft applied) is validated as
        // a complete new map: every face must be a kit code. Normal edits keep
        // the strict baseline comparison that forbids structural changes.
        let structural = !same_topology(&self.doc, &self.baseline);
        let candidate_clean = if structural {
            self.doc.validate_for_save(None)
        } else {
            self.doc.validate_for_save(Some(&self.baseline))
        };
        if let Err(e) = candidate_clean {
            errors.push(e);
        }
        let candidate_sha = map_backups::sha256_hex_bytes(&candidate_bytes);
        let target = match map_target_path(&self.root) {
            Ok(p) => p,
            Err(e) => {
                errors.push(e);
                self.root.join(MAP_TXT_REL)
            }
        };
        let mut current_sha: Option<String> = None;
        let target_exists = target.is_file();
        if self.source_kind == SourceKind::Borrowed {
            errors.push(
                "Borrowed map.txt is read-only; copy it into the project first (Projeme Kopyala)."
                    .to_owned(),
            );
        } else if target_exists {
            match fs::read(&target) {
                Ok(cur) => {
                    let sha = map_backups::sha256_hex_bytes(&cur);
                    if self.sha256.is_empty() {
                        errors.push(
                            "map.txt appeared on disk after the generated draft was prepared; reload or reopen the draft before saving"
                                .to_owned(),
                        );
                    } else if !sha.eq_ignore_ascii_case(&self.sha256) {
                        errors.push(format!(
                            "map.txt changed outside Studio (SHA-256 mismatch: expected {}, found {sha}); save cancelled",
                            self.sha256
                        ));
                    }
                    current_sha = Some(sha);
                }
                Err(e) => errors.push(format!("map.txt could not be re-read: {e}")),
            }
        } else if self.pending_new || self.sha256.is_empty() {
            // New project map: nothing exists on disk yet; saving creates it.
            current_sha = None;
        } else {
            errors.push("map.txt no longer exists on disk; reload first".to_owned());
        }

        let base_stats = self.baseline.stats();
        let new_stats = self.doc.stats();
        let base_verts = self.baseline.vertices();
        let new_verts = self.doc.vertices();
        let mut changed_vertices = 0usize;
        let mut transitions: BTreeMap<(u32, u32), usize> = BTreeMap::new();
        let mut changed_faces = 0usize;
        let report_full = structural || (self.pending_new && self.sha256.is_empty());
        if report_full {
            // Different topology: index-wise deltas are meaningless; report the
            // full new document as changed (terrain transition table omitted).
            changed_vertices = new_stats.vertices;
            changed_faces = new_stats.faces;
        } else {
            for (i, nv) in new_verts.iter().enumerate() {
                if let Some(bv) = base_verts.get(i) {
                    if bv[2].to_bits() != nv[2].to_bits() {
                        changed_vertices += 1;
                    }
                }
            }
            for (nf, bf) in self.doc.faces().iter().zip(self.baseline.faces().iter()) {
                if nf.terrain_raw != bf.terrain_raw {
                    changed_faces += 1;
                    *transitions
                        .entry((bf.terrain_raw, nf.terrain_raw))
                        .or_insert(0) += 1;
                }
            }
        }
        let mut zero_area_faces = 0usize;
        for face in self.doc.faces() {
            if face.indices.len() >= 3 {
                let a = new_verts[face.indices[0] as usize];
                let mut area2 = 0.0f64;
                for k in 1..(face.indices.len() - 1) {
                    let b = new_verts[face.indices[k] as usize];
                    let c = new_verts[face.indices[k + 1] as usize];
                    area2 += (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
                }
                if area2.abs() < 1.0e-9 {
                    zero_area_faces += 1;
                }
            }
        }
        let mut warnings = warnings_for(&self.doc, &self.topology);
        if zero_area_faces > 0 {
            warnings.push(format!("{zero_area_faces} yüzün XY alanı sıfır (bilgi)."));
        }
        let _ = is_kit_terrain_code(0);
        // The only structural change the session accepts is an explicit
        // whole-document replacement (procedural draft apply / undo); direct
        // structural edits are unreachable because brush/paint/fill deltas are
        // always topology-preserving. The expected hash is the opened/saved
        // project base, or None when the target file does not exist yet.
        let expected_sha = if self.source_kind == SourceKind::Project && !self.sha256.is_empty() {
            Some(self.sha256.clone())
        } else {
            None
        };
        let plan_token = format!(
            "{}:{}:{}:{}",
            self.doc_id,
            self.revision,
            current_sha.as_deref().unwrap_or("-"),
            candidate_sha
        );
        Ok(MapPreflightOut {
            can_save: errors.is_empty(),
            plan_token,
            target_path: target.to_string_lossy().into_owned(),
            source_kind: self.source_kind.as_str().to_owned(),
            source_path: self.source_path.to_string_lossy().into_owned(),
            sha256_current: current_sha,
            candidate_sha256: candidate_sha.clone(),
            candidate_bytes: candidate_bytes.len(),
            expected_sha256: expected_sha,
            backup_required: self.source_kind == SourceKind::Project && target_exists,
            summary: MapDiffSummary {
                changed_vertices,
                changed_faces,
                terrain_transitions: transitions
                    .into_iter()
                    .map(|((from, to), count)| TerrainTransition { from, to, count })
                    .collect(),
                forest_before: base_stats.forest_faces,
                forest_after: new_stats.forest_faces,
                min_z_before: base_stats.min_z,
                max_z_before: base_stats.max_z,
                min_z_after: new_stats.min_z,
                max_z_after: new_stats.max_z,
                non_kit_faces: new_stats.non_kit_faces,
                non_triangle_faces: new_stats.non_triangle_faces,
                zero_area_faces,
                overfull_edges: self.topology.overfull_edges,
            },
            warnings,
            errors,
        })
    }
}

fn canonical_root(root: &Path) -> Result<PathBuf, String> {
    if !root.is_dir() {
        return Err(format!("Workspace folder not found: {}", root.display()));
    }
    fs::canonicalize(root).map_err(|e| format!("Workspace path could not be resolved: {e}"))
}

fn build_session(doc_id: u64, root: PathBuf) -> Result<MapDocSession, String> {
    let (source_path, bytes, source_kind) = read_source(&root)?;
    let doc = MapTextDoc::parse(&bytes)?;
    let baseline = doc.clone();
    let topology = MapTopology::build(&doc);
    let sha256 = map_backups::sha256_hex_bytes(&bytes);
    Ok(MapDocSession {
        doc_id,
        root,
        doc,
        baseline,
        topology,
        source_kind,
        source_path,
        sha256,
        bytes: bytes.len(),
        revision: 0,
        saved_revision: 0,
        undo: Vec::new(),
        redo: Vec::new(),
        undo_bytes: 0,
        redo_bytes: 0,
        stroke: None,
        pending_new: false,
        saved_project_base: None,
    })
}

/// True when two documents share vertex/face counts and identical face
/// topology (indices, vertex counts and second field). Only z and terrain
/// values may differ for a regular edit; anything else is a whole-document
/// replacement (generated draft apply / undo).
fn same_topology(a: &MapTextDoc, b: &MapTextDoc) -> bool {
    if a.vertex_count() != b.vertex_count() || a.face_count() != b.face_count() {
        return false;
    }
    a.faces().iter().zip(b.faces().iter()).all(|(x, y)| {
        x.nverts == y.nverts && x.indices == y.indices && x.second_raw == y.second_raw
    })
}

pub(crate) fn open_session_inner(root: &Path) -> Result<MapDocSnapshot, String> {
    let canon = canonical_root(root)?;
    let doc_id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let session = build_session(doc_id, canon.clone())?;
    let snap = session.snapshot();
    let mut map = sessions()
        .lock()
        .map_err(|_| "map session registry lock poisoned".to_owned())?;
    // Only one live session per workspace root.
    map.retain(|_, s| s.root != canon);
    map.insert(doc_id, session);
    Ok(snap)
}

fn with_session<T>(
    root: &str,
    doc_id: u64,
    f: impl FnOnce(&mut MapDocSession) -> Result<T, String>,
) -> Result<T, String> {
    let canon = canonical_root(Path::new(root))?;
    let mut map = sessions()
        .lock()
        .map_err(|_| "map session registry lock poisoned".to_owned())?;
    let session = map
        .get_mut(&doc_id)
        .ok_or_else(|| format!("map document session {doc_id} is not open; open the map again"))?;
    if session.root != canon {
        return Err("map document session belongs to another workspace".to_owned());
    }
    f(session)
}

pub(crate) fn close_session_inner(root: &str, doc_id: u64) -> Result<(), String> {
    let canon = canonical_root(Path::new(root))?;
    let mut map = sessions()
        .lock()
        .map_err(|_| "map session registry lock poisoned".to_owned())?;
    if let Some(s) = map.get(&doc_id) {
        if s.root == canon {
            map.remove(&doc_id);
        }
    }
    Ok(())
}

fn brush_begin_inner(root: &str, doc_id: u64, req: BrushRequest) -> Result<BrushBeginOut, String> {
    with_session(root, doc_id, |s| {
        let static_water = req.static_water.unwrap_or(true);
        let scope = req.water_scope.as_deref().unwrap_or("land");
        if scope_locked(scope, static_water) {
            s.stroke = None;
            return Ok(BrushBeginOut {
                locked: true,
                flatten_target: None,
                history: s.history(),
            });
        }
        let tool = req.tool.as_str();
        if !matches!(tool, "raise" | "lower" | "flatten" | "smooth") {
            return Err(format!("unknown brush tool '{tool}'"));
        }
        let flatten_target = if tool == "flatten" {
            Some(
                req.flatten_target
                    .or_else(|| super::map_brush::sample_surface_z(&s.doc, req.x, req.y))
                    .ok_or_else(|| "flatten target height could not be sampled".to_owned())?,
            )
        } else {
            None
        };
        let label = req.label.clone().unwrap_or_else(|| match tool {
            "raise" => "Yükselt".to_owned(),
            "lower" => "Alçalt".to_owned(),
            "flatten" => "Düzle".to_owned(),
            _ => "Yumuşat".to_owned(),
        });
        s.stroke = Some(ActiveStroke {
            label,
            kind: tool.to_owned(),
            old: BTreeMap::new(),
            new: BTreeMap::new(),
            flatten_target,
        });
        Ok(BrushBeginOut {
            locked: false,
            flatten_target,
            history: s.history(),
        })
    })
}

fn brush_step_inner(root: &str, doc_id: u64, req: BrushRequest) -> Result<BrushStepOut, String> {
    with_session(root, doc_id, |s| {
        let Some(stroke) = s.stroke.as_ref() else {
            return Err("no active brush stroke (brush_begin first)".to_owned());
        };
        let flatten_target = stroke.flatten_target;
        let effective_req = BrushRequest {
            flatten_target: req.flatten_target.or(flatten_target),
            ..req
        };
        let comp = compute_brush(&s.doc, &s.topology, &effective_req)?;
        if comp.locked {
            return Ok(BrushStepOut {
                changed: Vec::new(),
                zs: String::new(),
                locked: true,
                history: s.history(),
            });
        }
        let mut changed: Vec<u32> = Vec::new();
        let mut zs: Vec<f32> = Vec::new();
        let stroke = s.stroke.as_mut().expect("stroke checked above");
        for (idx, nz) in comp.changes {
            let i = idx as usize;
            if i >= s.doc.vertex_count() {
                continue;
            }
            let old_tok = s.doc.vertex_z_token(i).unwrap_or_default().to_owned();
            let old_z = s.doc.vertex_z(i).unwrap_or(0.0) as f32;
            if !stroke.old.contains_key(&idx) {
                stroke.old.insert(idx, (old_tok.clone(), old_z));
            }
            s.doc.set_vertex_z(i, nz)?;
            let new_tok = s.doc.vertex_z_token(i).unwrap_or_default().to_owned();
            let value = s.doc.vertex_z(i).unwrap_or(0.0) as f32;
            stroke.new.insert(idx, (new_tok.clone(), value));
            if new_tok != old_tok {
                changed.push(idx);
                zs.push(value);
            }
        }
        Ok(BrushStepOut {
            changed,
            zs: if zs.is_empty() { String::new() } else { encode_f32s(&zs) },
            locked: false,
            history: s.history(),
        })
    })
}

fn brush_end_inner(root: &str, doc_id: u64) -> Result<MapHistoryOut, String> {
    with_session(root, doc_id, |s| {
        let Some(stroke) = s.stroke.take() else {
            return Ok(s.history());
        };
        let mut vertices = Vec::new();
        for (idx, (old_raw, old_z)) in &stroke.old {
            if let Some((new_raw, new_z)) = stroke.new.get(idx) {
                if new_raw != old_raw {
                    vertices.push(VertexChange {
                        index: *idx,
                        old_raw: old_raw.clone(),
                        new_raw: new_raw.clone(),
                        old_z: *old_z,
                        new_z: *new_z,
                    });
                }
            }
        }
        let mut delta = EditDelta {
            label: stroke.label,
            kind: stroke.kind,
            vertices,
            faces: Vec::new(),
            replace: None,
            bytes: 0,
        };
        delta.bytes = delta.estimate_bytes();
        s.push_delta(delta);
        Ok(s.history())
    })
}

pub(crate) fn paint_inner(root: &str, doc_id: u64, req: PaintRequest) -> Result<PaintOut, String> {
    with_session(root, doc_id, |s| {
        let comp = compute_paint(&s.doc, &s.topology, &req)?;
        if comp.locked {
            return Ok(PaintOut {
                changed_faces: Vec::new(),
                terrain_raw: req.terrain,
                locked: true,
                history: s.history(),
            });
        }
        let mut changes = Vec::new();
        for (fi, terrain) in comp.changes {
            let old_raw = s.doc.face_terrain_token(fi as usize).unwrap_or_default().to_owned();
            let old_terrain = s.doc.faces()[fi as usize].terrain_raw;
            s.doc.set_face_terrain_raw(fi as usize, terrain)?;
            let new_raw = s.doc.face_terrain_token(fi as usize).unwrap_or_default().to_owned();
            if new_raw != old_raw {
                changes.push(FaceChange {
                    index: fi,
                    old_raw,
                    new_raw,
                    old_terrain,
                    new_terrain: terrain,
                });
            }
        }
        let changed_faces: Vec<u32> = changes.iter().map(|c| c.index).collect();
        if !changes.is_empty() {
            let mut delta = EditDelta {
                label: req.label.unwrap_or_else(|| "Doku boya".to_owned()),
                kind: "paint".to_owned(),
                vertices: Vec::new(),
                faces: changes,
                replace: None,
                bytes: 0,
            };
            delta.bytes = delta.estimate_bytes();
            s.push_delta(delta);
        }
        Ok(PaintOut {
            changed_faces,
            terrain_raw: req.terrain,
            locked: false,
            history: s.history(),
        })
    })
}

fn fill_inner(root: &str, doc_id: u64, req: FillRequest) -> Result<FillOut, String> {
    with_session(root, doc_id, |s| {
        let comp = compute_fill(&s.doc, &s.topology, &req)?;
        if req.dry_run {
            let count = comp.affected.len();
            let affected: Vec<u32> = comp.affected.into_iter().take(4096).collect();
            return Ok(FillOut {
                count,
                dry_run: true,
                affected,
                changed_faces: Vec::new(),
                terrain_raw: req.terrain,
                locked: comp.locked,
                history: s.history(),
            });
        }
        if comp.locked {
            return Ok(FillOut {
                count: 0,
                dry_run: false,
                affected: Vec::new(),
                changed_faces: Vec::new(),
                terrain_raw: req.terrain,
                locked: true,
                history: s.history(),
            });
        }
        let count = comp.affected.len();
        let mut changes = Vec::new();
        for (fi, terrain) in comp.changes {
            let old_raw = s.doc.face_terrain_token(fi as usize).unwrap_or_default().to_owned();
            let old_terrain = s.doc.faces()[fi as usize].terrain_raw;
            s.doc.set_face_terrain_raw(fi as usize, terrain)?;
            let new_raw = s.doc.face_terrain_token(fi as usize).unwrap_or_default().to_owned();
            if new_raw != old_raw {
                changes.push(FaceChange {
                    index: fi,
                    old_raw,
                    new_raw,
                    old_terrain,
                    new_terrain: terrain,
                });
            }
        }
        let changed_faces: Vec<u32> = changes.iter().map(|c| c.index).collect();
        if !changes.is_empty() {
            let mut delta = EditDelta {
                label: req.label.unwrap_or_else(|| "Doldur".to_owned()),
                kind: "fill".to_owned(),
                vertices: Vec::new(),
                faces: changes,
                replace: None,
                bytes: 0,
            };
            delta.bytes = delta.estimate_bytes();
            s.push_delta(delta);
        }
        Ok(FillOut {
            count,
            dry_run: false,
            affected: Vec::new(),
            changed_faces,
            terrain_raw: req.terrain,
            locked: false,
            history: s.history(),
        })
    })
}

pub(crate) fn undo_inner(root: &str, doc_id: u64) -> Result<MapDocSnapshot, String> {
    with_session(root, doc_id, |s| {
        s.undo_inner()?;
        Ok(s.snapshot())
    })
}

pub(crate) fn redo_inner(root: &str, doc_id: u64) -> Result<MapDocSnapshot, String> {
    with_session(root, doc_id, |s| {
        s.redo_inner()?;
        Ok(s.snapshot())
    })
}

fn clear_redo_inner(root: &str, doc_id: u64) -> Result<MapHistoryOut, String> {
    with_session(root, doc_id, |s| {
        s.redo.clear();
        s.redo_bytes = 0;
        Ok(s.history())
    })
}

pub(crate) fn preflight_inner(root: &str, doc_id: u64) -> Result<MapPreflightOut, String> {
    with_session(root, doc_id, |s| s.preflight_inner())
}

pub(crate) fn save_inner(root: &str, doc_id: u64, plan_token: &str) -> Result<DocSaveOut, String> {
    with_session(root, doc_id, |s| {
        let pre = s.preflight_inner()?;
        if plan_token != pre.plan_token {
            return Err(
                "save plan is stale (the document or map.txt changed since the summary); review the save summary again"
                    .to_owned(),
            );
        }
        if !pre.can_save {
            return Err(format!("save refused: {}", pre.errors.join(" | ")));
        }
        let candidate_bytes = s.doc.to_bytes();
        let candidate = MapTextDoc::parse(&candidate_bytes)?;
        let structural = !same_topology(&s.doc, &s.baseline);
        let saved = if structural {
            // Procedural draft / whole-document replacement: validate as a new
            // map but keep TOCTOU + backup + atomic write + verify.
            safe_save_map_text_replace_inner(
                &s.root,
                &candidate,
                pre.expected_sha256.as_deref(),
                "generate",
            )?
        } else {
            safe_save_map_text_inner(
                &s.root,
                &candidate,
                pre.expected_sha256.as_deref(),
                "save",
            )?
        };
        let refreshed = MapTextDoc::parse(&candidate_bytes)?;
        s.baseline = refreshed.clone();
        s.doc = refreshed;
        s.sha256 = saved.sha256.clone();
        s.bytes = saved.bytes;
        s.source_kind = SourceKind::Project;
        s.source_path = map_target_path(&s.root)?;
        s.pending_new = false;
        s.saved_revision = s.revision;
        let history = s.history();
        Ok(DocSaveOut {
            saved,
            history,
            sha256: s.sha256.clone(),
            bytes: s.bytes,
        })
    })
}

pub(crate) fn reload_inner(root: &str, doc_id: u64) -> Result<MapDocSnapshot, String> {
    with_session(root, doc_id, |s| {
        let fresh = build_session(doc_id, s.root.clone())?;
        *s = fresh;
        Ok(s.snapshot())
    })
}

fn copy_borrowed_inner(root: &str, doc_id: u64) -> Result<MapDocSnapshot, String> {
    with_session(root, doc_id, |s| {
        if s.source_kind != SourceKind::Borrowed {
            return Err("map.txt already belongs to the project; nothing to copy".to_owned());
        }
        let source = s.source_path.clone();
        let root_path = s.root.clone();
        copy_borrowed_map_to_project_inner(&root_path, &source)?;
        let fresh = build_session(doc_id, root_path)?;
        *s = fresh;
        Ok(s.snapshot())
    })
}

fn reopen_after_external_change_inner(root: &str, doc_id: u64) -> Result<MapDocSnapshot, String> {
    reload_inner(root, doc_id)
}

// ---------------------------------------------------------------------------
// S17 procedural draft apply (session integration; live in map_doc because the
// session registry and history stacks are private to this module)
// ---------------------------------------------------------------------------

/// Applies a generated `map.txt` document into the S16 session as one
/// undoable dirty step; never touches the disk. With `doc_id == 0` the live
/// session of `root` is reused when present, otherwise a new session is opened
/// whose base is the generated document (workspace without a project
/// `map.txt`, e.g. a Native-borrowed map or an empty project). Saving still
/// requires `map_doc_preflight` + `map_doc_save` (TOCTOU, backup, atomic
/// write, read-back verification).
pub(crate) fn apply_generated_document_inner(
    root: &str,
    doc_id: u64,
    bytes: &[u8],
    label: &str,
) -> Result<MapDocSnapshot, String> {
    let canon = canonical_root(Path::new(root))?;
    let candidate = MapTextDoc::parse(bytes)?;
    candidate.validate_for_save(None)?;
    if candidate.to_bytes() != bytes {
        return Err("generated map.txt is not byte-stable on re-parse; apply cancelled".to_owned());
    }
    let mut map = sessions()
        .lock()
        .map_err(|_| "map session registry lock poisoned".to_owned())?;
    if doc_id != 0 {
        let session = map
            .get_mut(&doc_id)
            .ok_or_else(|| format!("map document session {doc_id} is not open; open the map again"))?;
        if session.root != canon {
            return Err("map document session belongs to another workspace".to_owned());
        }
        apply_generated_to_session(session, candidate, label)?;
        return Ok(session.snapshot());
    }
    if let Some(session) = map.values_mut().find(|s| s.root == canon) {
        apply_generated_to_session(session, candidate, label)?;
        return Ok(session.snapshot());
    }
    let target = map_target_path(&canon)?;
    if target.is_file() {
        return Err(
            "project map.txt exists but its editing session is not open; open the map first"
                .to_owned(),
        );
    }
    let new_id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let topology = MapTopology::build(&candidate);
    let bytes_len = candidate.to_bytes().len();
    let session = MapDocSession {
        doc_id: new_id,
        root: canon,
        baseline: candidate.clone(),
        doc: candidate,
        topology,
        source_kind: SourceKind::Project,
        source_path: target,
        sha256: String::new(),
        bytes: bytes_len,
        revision: 1,
        saved_revision: 0,
        undo: Vec::new(),
        redo: Vec::new(),
        undo_bytes: 0,
        redo_bytes: 0,
        stroke: None,
        pending_new: true,
        saved_project_base: None,
    };
    let snap = session.snapshot();
    map.insert(new_id, session);
    Ok(snap)
}

fn apply_generated_to_session(
    s: &mut MapDocSession,
    candidate: MapTextDoc,
    label: &str,
) -> Result<(), String> {
    let candidate_bytes = candidate.to_bytes();
    if s.doc.to_bytes() == candidate_bytes {
        return Ok(());
    }
    let target = map_target_path(&s.root)?;
    let switched = s.source_kind == SourceKind::Borrowed;
    let (borrowed_path, borrowed_sha) = if switched {
        (s.source_path.clone(), s.sha256.clone())
    } else {
        (PathBuf::new(), String::new())
    };
    let before = s.doc.clone();
    if switched {
        s.source_kind = SourceKind::Project;
        s.source_path = target.clone();
        // If a project map.txt exists (for example a previously saved generated
        // draft that was undone back to the borrowed base), use its current hash
        // as the TOCTOU base so the next save backs it up instead of clobbering.
        if target.is_file() {
            let cur = fs::read(&target).map_err(|e| {
                format!("project map.txt could not be read before applying the draft: {e}")
            })?;
            s.sha256 = map_backups::sha256_hex_bytes(&cur);
            s.pending_new = false;
        } else {
            s.sha256 = String::new();
            s.pending_new = true;
        }
        s.saved_project_base = None;
    }
    s.doc = candidate.clone();
    s.topology = MapTopology::build(&s.doc);
    s.bytes = candidate_bytes.len();
    s.stroke = None;
    let mut delta = EditDelta {
        label: label.to_owned(),
        kind: "generate".to_owned(),
        vertices: Vec::new(),
        faces: Vec::new(),
        replace: Some(Box::new(DocReplace {
            before,
            after: candidate,
            switched_from_borrowed: switched,
            borrowed_path,
            borrowed_sha,
        })),
        bytes: 0,
    };
    delta.bytes = delta.estimate_bytes();
    s.push_delta(delta);
    Ok(())
}

// ---------------------------------------------------------------------------
// Tauri commands (registration in lib.rs is a shared-file integration step).
// ---------------------------------------------------------------------------

async fn blocking<T: Send + 'static>(
    label: &'static str,
    f: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| format!("{label} task failed: {e}"))?
}

#[tauri::command]
pub(crate) async fn map_doc_open(root: String) -> Result<MapDocSnapshot, String> {
    blocking("map_doc_open", move || open_session_inner(Path::new(&root))).await
}

#[tauri::command]
pub(crate) async fn map_doc_close(root: String, doc_id: u64) -> Result<(), String> {
    blocking("map_doc_close", move || close_session_inner(&root, doc_id)).await
}

#[tauri::command]
pub(crate) async fn map_doc_brush_begin(
    root: String,
    doc_id: u64,
    req: BrushRequest,
) -> Result<BrushBeginOut, String> {
    blocking("map_doc_brush_begin", move || brush_begin_inner(&root, doc_id, req)).await
}

#[tauri::command]
pub(crate) async fn map_doc_brush_step(
    root: String,
    doc_id: u64,
    req: BrushRequest,
) -> Result<BrushStepOut, String> {
    blocking("map_doc_brush_step", move || brush_step_inner(&root, doc_id, req)).await
}

#[tauri::command]
pub(crate) async fn map_doc_brush_end(root: String, doc_id: u64) -> Result<MapHistoryOut, String> {
    blocking("map_doc_brush_end", move || brush_end_inner(&root, doc_id)).await
}

#[tauri::command]
pub(crate) async fn map_doc_paint(
    root: String,
    doc_id: u64,
    req: PaintRequest,
) -> Result<PaintOut, String> {
    blocking("map_doc_paint", move || paint_inner(&root, doc_id, req)).await
}

#[tauri::command]
pub(crate) async fn map_doc_fill(
    root: String,
    doc_id: u64,
    req: FillRequest,
) -> Result<FillOut, String> {
    blocking("map_doc_fill", move || fill_inner(&root, doc_id, req)).await
}

#[tauri::command]
pub(crate) async fn map_doc_undo(root: String, doc_id: u64) -> Result<MapDocSnapshot, String> {
    blocking("map_doc_undo", move || undo_inner(&root, doc_id)).await
}

#[tauri::command]
pub(crate) async fn map_doc_redo(root: String, doc_id: u64) -> Result<MapDocSnapshot, String> {
    blocking("map_doc_redo", move || redo_inner(&root, doc_id)).await
}

#[tauri::command]
pub(crate) async fn map_doc_clear_redo(root: String, doc_id: u64) -> Result<MapHistoryOut, String> {
    blocking("map_doc_clear_redo", move || clear_redo_inner(&root, doc_id)).await
}

#[tauri::command]
pub(crate) async fn map_doc_preflight(root: String, doc_id: u64) -> Result<MapPreflightOut, String> {
    blocking("map_doc_preflight", move || preflight_inner(&root, doc_id)).await
}

#[tauri::command]
pub(crate) async fn map_doc_save(
    root: String,
    doc_id: u64,
    plan_token: String,
) -> Result<DocSaveOut, String> {
    blocking("map_doc_save", move || save_inner(&root, doc_id, &plan_token)).await
}

#[tauri::command]
pub(crate) async fn map_doc_reload(root: String, doc_id: u64) -> Result<MapDocSnapshot, String> {
    blocking("map_doc_reload", move || reload_inner(&root, doc_id)).await
}

#[tauri::command]
pub(crate) async fn map_doc_copy_borrowed(
    root: String,
    doc_id: u64,
) -> Result<MapDocSnapshot, String> {
    blocking("map_doc_copy_borrowed", move || copy_borrowed_inner(&root, doc_id)).await
}

#[tauri::command]
pub(crate) async fn map_doc_reopen(root: String, doc_id: u64) -> Result<MapDocSnapshot, String> {
    blocking("map_doc_reopen", move || reopen_after_external_change_inner(&root, doc_id)).await
}

/// Formats a height exactly like the writer does (used by tests and shared with
/// brush callers to keep a single number format).
pub(crate) fn format_height_for_token(z: f32) -> String {
    fmt_f32_clean(z)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIMPLE: &str = "4\n0 0 0\n4 0 0\n4 4 0\n0 4 0\n2\n3 0 3 0 1 2\n3 0 3 0 2 3\n";

    fn scratch(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("uw-map-doc-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        root
    }

    fn brush_req(tool: &str, x: f32, y: f32) -> BrushRequest {
        BrushRequest {
            tool: tool.to_owned(),
            x,
            y,
            radius: 10.0,
            strength: 1.0,
            flatten_target: None,
            level_cap: None,
            water_scope: Some("land".into()),
            static_water: Some(true),
            label: Some(format!("Test {tool}")),
        }
    }

    #[test]
    fn open_snapshot_roundtrip_and_borrowed_copy() {
        let root = scratch("open");
        fs::write(root.join("map.txt"), SIMPLE).unwrap();
        let snap = open_session_inner(&root).unwrap();
        assert_eq!(snap.source_kind, "project");
        assert_eq!(snap.vertex_count, 4);
        assert_eq!(snap.face_count, 2);
        assert_eq!(snap.face_terrain, vec![3, 3]);
        assert!(!snap.dirty && !snap.can_undo && !snap.can_redo);
        assert_eq!(snap.stats.vertices, 4);
        assert_eq!(snap.stats.faces, 2);
        let id = snap.doc_id;
        close_session_inner(&root.to_string_lossy(), id).unwrap();
        assert!(preflight_inner(&root.to_string_lossy(), id).is_err());

        // Borrowed: project has no map.txt; a sibling "Native" folder provides one.
        let parent = scratch("borrow-parent");
        let workspace = parent.join("workspace");
        fs::create_dir_all(&workspace).unwrap();
        fs::create_dir_all(parent.join("Native")).unwrap();
        fs::write(parent.join("Native/map.txt"), SIMPLE).unwrap();
        let snap = open_session_inner(&workspace).unwrap();
        assert_eq!(snap.source_kind, "borrowed");
        assert!(snap.borrowed_path.is_some());
        let id = snap.doc_id;
        let pre = preflight_inner(&workspace.to_string_lossy(), id).unwrap();
        assert!(!pre.can_save, "borrowed map is read-only");
        let err = save_inner(&workspace.to_string_lossy(), id, &pre.plan_token).unwrap_err();
        assert!(err.contains("save refused") || err.contains("Borrowed"), "{err}");
        assert!(!workspace.join("map.txt").exists());
        let copied = copy_borrowed_inner(&workspace.to_string_lossy(), id).unwrap();
        assert_eq!(copied.source_kind, "project");
        assert_eq!(fs::read(workspace.join("map.txt")).unwrap(), SIMPLE.as_bytes());
        // Never overwrites an existing project map.
        let err = copy_borrowed_inner(&workspace.to_string_lossy(), id).unwrap_err();
        assert!(err.contains("already belongs"), "{err}");
        close_session_inner(&workspace.to_string_lossy(), id).unwrap();
        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&parent);
    }

    #[test]
    fn brush_stroke_is_one_undo_step_and_restores_exact_bytes() {
        let root = scratch("brush");
        fs::write(root.join("map.txt"), SIMPLE).unwrap();
        let snap = open_session_inner(&root).unwrap();
        let root_s = root.to_string_lossy().into_owned();
        let id = snap.doc_id;
        let begin = brush_begin_inner(&root_s, id, brush_req("raise", 0.0, 0.0)).unwrap();
        assert!(!begin.locked);
        let step1 = brush_step_inner(&root_s, id, brush_req("raise", 0.0, 0.0)).unwrap();
        assert!(!step1.changed.is_empty());
        let step2 = brush_step_inner(&root_s, id, brush_req("raise", 4.0, 0.0)).unwrap();
        assert!(!step2.changed.is_empty());
        let hist = brush_end_inner(&root_s, id).unwrap();
        assert_eq!(hist.history_steps, 1, "whole stroke is one undo step");
        assert!(hist.can_undo && hist.dirty);
        let pre = preflight_inner(&root_s, id).unwrap();
        assert!(pre.can_save, "{:?}", pre.errors);
        assert!(pre.summary.changed_vertices > 0);
        // Undo restores the exact original bytes (token text included).
        let undone = undo_inner(&root_s, id).unwrap();
        assert!(!undone.can_undo && undone.can_redo);
        let after_undo = {
            let map = sessions().lock().unwrap();
            map[&id].doc.to_bytes()
        };
        assert_eq!(after_undo, SIMPLE.as_bytes());
        // Redo reapplies the same values.
        let redone = redo_inner(&root_s, id).unwrap();
        assert!(redone.can_undo && !redone.can_redo);
        let after_redo = {
            let map = sessions().lock().unwrap();
            map[&id].doc.to_bytes()
        };
        assert_ne!(after_redo, SIMPLE.as_bytes());
        close_session_inner(&root_s, id).unwrap();
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn paint_fill_history_and_save_pipeline_keeps_backup_and_verifies() {
        let root = scratch("save");
        fs::write(root.join("map.txt"), SIMPLE).unwrap();
        let root_s = root.to_string_lossy().into_owned();
        let snap = open_session_inner(&root).unwrap();
        let id = snap.doc_id;
        let painted = paint_inner(
            &root_s,
            id,
            PaintRequest {
                x: Some(1.0),
                y: Some(1.0),
                radius: Some(3.0),
                terrain: 11,
                single: None,
                water_scope: Some("land".into()),
                static_water: Some(true),
                label: Some("Doku boya".into()),
            },
        )
        .unwrap();
        assert_eq!(painted.changed_faces.len(), 2);
        assert_eq!(painted.history.history_steps, 1);
        let dry = fill_inner(
            &root_s,
            id,
            FillRequest {
                x: 1.0,
                y: 1.0,
                terrain: 4,
                dry_run: true,
                water_scope: Some("land".into()),
                static_water: Some(true),
                label: None,
            },
        )
        .unwrap();
        assert!(dry.dry_run && dry.count == 2);
        let filled = fill_inner(
            &root_s,
            id,
            FillRequest {
                x: 1.0,
                y: 1.0,
                terrain: 4,
                dry_run: false,
                water_scope: Some("land".into()),
                static_water: Some(true),
                label: Some("Doldur".into()),
            },
        )
        .unwrap();
        assert_eq!(filled.count, 2);
        assert_eq!(filled.changed_faces.len(), 2);
        let pre = preflight_inner(&root_s, id).unwrap();
        assert!(pre.can_save, "{:?}", pre.errors);
        assert!(pre.backup_required);
        assert_eq!(pre.summary.changed_faces, 2);
        // Stale token is refused.
        assert!(save_inner(&root_s, id, "bogus").is_err());
        let out = save_inner(&root_s, id, &pre.plan_token).unwrap();
        assert!(!out.history.dirty);
        assert!(out.saved.backup_id.is_some());
        let disk = fs::read(root.join("map.txt")).unwrap();
        assert_eq!(map_backups::sha256_hex_bytes(&disk), out.sha256);
        let text = String::from_utf8(disk).unwrap();
        assert!(text.starts_with("4\n0 0 0\n4 0 0\n4 4 0\n0 4 0\n2\n4 0 3 0 1 2\n4 0 3 0 2 3\n"), "{text}");
        let backup_id = out.saved.backup_id.unwrap();
        assert_eq!(
            fs::read(root.join(".uw-studio/backups/map").join(&backup_id)).unwrap(),
            SIMPLE.as_bytes()
        );
        // Save -> undo -> dirty stays true and a new save backs up current bytes again.
        let undone = undo_inner(&root_s, id).unwrap();
        assert!(undone.dirty && undone.can_redo);
        let pre2 = preflight_inner(&root_s, id).unwrap();
        assert!(pre2.can_save, "{:?}", pre2.errors);
        let out2 = save_inner(&root_s, id, &pre2.plan_token).unwrap();
        assert!(!out2.history.dirty);
        assert_ne!(out2.saved.backup_id.unwrap(), backup_id);
        close_session_inner(&root_s, id).unwrap();
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn external_change_aborts_save_and_reload_picks_new_bytes() {
        let root = scratch("toctou");
        fs::write(root.join("map.txt"), SIMPLE).unwrap();
        let root_s = root.to_string_lossy().into_owned();
        let snap = open_session_inner(&root).unwrap();
        let id = snap.doc_id;
        let external = "4\n0 0 1\n4 0 0\n4 4 0\n0 4 0\n2\n3 0 3 0 1 2\n3 0 3 0 2 3\n";
        fs::write(root.join("map.txt"), external).unwrap();
        let pre = preflight_inner(&root_s, id).unwrap();
        assert!(!pre.can_save);
        assert!(pre.errors.iter().any(|e| e.contains("changed outside Studio")));
        assert!(save_inner(&root_s, id, &pre.plan_token).is_err());
        assert_eq!(fs::read_to_string(root.join("map.txt")).unwrap(), external);
        let reloaded = reload_inner(&root_s, id).unwrap();
        assert_eq!(reloaded.sha256, map_backups::sha256_hex_bytes(external.as_bytes()));
        assert_eq!(reloaded.min_z, 0.0);
        close_session_inner(&root_s, id).unwrap();
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn variant_and_polygon_faces_survive_doc_edit_and_save() {
        let root = scratch("variant");
        let text = "4\n0 0 0\n4 0 0\n4 4 0\n0 4 0\n2\n267 5 4 0 1 2 3\n3 0 3 0 1 2\n";
        fs::write(root.join("map.txt"), text).unwrap();
        let root_s = root.to_string_lossy().into_owned();
        let snap = open_session_inner(&root).unwrap();
        let id = snap.doc_id;
        assert_eq!(snap.stats.non_kit_faces, 1);
        assert_eq!(snap.stats.non_triangle_faces, 1);
        // Paint the plain triangle; the variant polygon stays byte-identical.
        let out = paint_inner(
            &root_s,
            id,
            PaintRequest {
                x: Some(2.5),
                y: Some(1.0),
                radius: Some(0.1),
                terrain: 11,
                single: Some(true),
                water_scope: Some("land".into()),
                static_water: Some(true),
                label: Some("Doku boya".into()),
            },
        )
        .unwrap();
        assert!(!out.locked);
        // Non-kit code 15 cannot be painted.
        assert!(paint_inner(
            &root_s,
            id,
            PaintRequest {
                x: Some(2.5),
                y: Some(1.0),
                radius: Some(5.0),
                terrain: 15,
                single: None,
                water_scope: None,
                static_water: None,
                label: None,
            },
        )
        .is_err());
        let pre = preflight_inner(&root_s, id).unwrap();
        assert!(pre.can_save, "{:?}", pre.errors);
        assert_eq!(pre.summary.non_kit_faces, 1);
        assert_eq!(pre.summary.non_triangle_faces, 1);
        assert!(pre.warnings.iter().any(|w| w.contains("kit dışı")));
        assert!(pre.warnings.iter().any(|w| w.contains("çokgen")));
        let saved = save_inner(&root_s, id, &pre.plan_token).unwrap();
        assert!(saved.saved.backup_id.is_some());
        let disk = fs::read_to_string(root.join("map.txt")).unwrap();
        assert!(disk.contains("267 5 4 0 1 2 3\n"), "{disk}");
        assert_eq!(disk, "4\n0 0 0\n4 0 0\n4 4 0\n0 4 0\n2\n267 5 4 0 1 2 3\n11 0 3 0 1 2\n");
        close_session_inner(&root_s, id).unwrap();
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn history_limits_drop_oldest_and_single_stroke_warns_water_lock() {
        let root = scratch("limits");
        fs::write(root.join("map.txt"), SIMPLE).unwrap();
        let root_s = root.to_string_lossy().into_owned();
        let snap = open_session_inner(&root).unwrap();
        let id = snap.doc_id;
        for i in 0..(MAX_HISTORY_STEPS + 5) {
            let req = PaintRequest {
                x: Some(1.0),
                y: Some(1.0),
                radius: Some(3.0),
                terrain: if i % 2 == 0 { 11 } else { 3 },
                single: None,
                water_scope: Some("land".into()),
                static_water: Some(true),
                label: None,
            };
            paint_inner(&root_s, id, req).unwrap();
        }
        let hist = {
            let map = sessions().lock().unwrap();
            map[&id].history()
        };
        assert_eq!(hist.history_steps, MAX_HISTORY_STEPS);
        // Water scope with static water on is locked and yields no changes.
        let locked = brush_begin_inner(
            &root_s,
            id,
            BrushRequest {
                water_scope: Some("water".into()),
                static_water: Some(true),
                ..brush_req("raise", 0.0, 0.0)
            },
        )
        .unwrap();
        assert!(locked.locked);
        assert!(locked.history.history_steps == MAX_HISTORY_STEPS);
        close_session_inner(&root_s, id).unwrap();
        let _ = fs::remove_dir_all(&root);
    }
}
