//! Raw-preserving edit model and writer for `.sco` v2/v3/v4 (S19b).
//!
//! Contract (`SAHNE_ATOLYESI.md` §6.4): untouched sections are copied from the
//! original bytes; only changed objects are re-encoded; the version is never
//! upgraded; v0 and malformed/tailed files are refused; `unk`, AI mesh bytes,
//! terrain bytes (including a 0-layer header and opaque layers) stay raw.
//! `build_candidate` re-parses its own output and checks these invariants
//! before any caller may touch the disk.
//!
//! Rotation convention (single place, pending CHECKUP #7): row-major 3x3
//! matrix, column vectors `v' = R * v`, Euler angles in degrees as
//! `R = Rz(rz) * Ry(ry) * Rx(rx)`. Incremental rotation is `R_new = R_axis *
//! R_old` with rows re-normalized.

use std::fmt;

use crate::ai::{
    diagnose_ai, export_ai_obj, obj_matches_ai_topology, obj_topology_diff, parse_ai_obj,
    AiDiagnostics, AiEdit,
};
use crate::heightmap::{
    decode_png_gray, elevation_to_heightmap, encode_png_gray16, heightmap_to_elevation,
    parse_heightmap_meta,
};
use crate::parse::parse_sco;
use crate::prefab::{prefab_from_json, prefab_to_json, Prefab, PrefabObject};
use crate::rle::{encode_rle, encode_rle_with_runs};
use crate::terrain::{
    apply_fill, apply_stroke, color_gated_error, TerrainBrushMode, TerrainFillSpec,
    TerrainStrokeSpec,
};
use crate::types::*;

/// Parser limit for a single tag (same bound as `parse_object`).
pub const MAX_TAG_BYTES: usize = 1_000_000;
/// Scale components below this magnitude are rejected (observed data has none).
pub const MIN_SCALE_ABS: f32 = 1e-4;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditError {
    pub code: &'static str,
    pub message: String,
}

impl EditError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        EditError {
            code,
            message: message.into(),
        }
    }
}

impl fmt::Display for EditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for EditError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RotationAxis {
    X,
    Y,
    Z,
}

/// One scene object in the edit model. `uid` is session-stable and never
/// written; file order is the vector order.
#[derive(Clone, Debug, PartialEq)]
pub struct EditObject {
    pub uid: u32,
    pub type_raw: u32,
    pub id: u32,
    pub unk: u32,
    pub matrix: [f32; 9],
    pub pos: [f32; 3],
    pub tag_raw: Vec<u8>,
    pub variation_1: u32,
    pub variation_2: u32,
    /// `None` for v2 (the format has no scale field); `Some` for v3/v4.
    pub scale: Option<[f32; 3]>,
    raw: Option<Vec<u8>>,
    pub dirty: bool,
    pub is_new: bool,
}

impl EditObject {
    pub fn tag_lossy(&self) -> String {
        String::from_utf8_lossy(&self.tag_raw).into_owned()
    }

    pub fn effective_scale(&self) -> [f32; 3] {
        self.scale.unwrap_or([1.0, 1.0, 1.0])
    }

    pub fn has_negative_scale(&self) -> bool {
        self.effective_scale().iter().any(|s| *s < 0.0)
    }

    fn encode(&self, version: ScoVersion) -> Result<Vec<u8>, EditError> {
        if !self.pos.iter().all(|v| v.is_finite()) {
            return Err(EditError::new(
                "SCO-E-NONFINITE",
                format!("nesne #{}: konumda NaN/sonsuz değer var", self.uid),
            ));
        }
        if !self.matrix.iter().all(|v| v.is_finite()) {
            return Err(EditError::new(
                "SCO-E-NONFINITE",
                format!("nesne #{}: dönüş matrisinde NaN/sonsuz değer var", self.uid),
            ));
        }
        if self.tag_raw.len() > MAX_TAG_BYTES {
            return Err(EditError::new(
                "SCO-E-TAG-LEN",
                format!(
                    "nesne #{}: etiket {} bayt; sınır {MAX_TAG_BYTES}",
                    self.uid,
                    self.tag_raw.len()
                ),
            ));
        }
        if let Some(scale) = self.scale {
            if !scale.iter().all(|v| v.is_finite()) {
                return Err(EditError::new(
                    "SCO-E-SCALE-NONFINITE",
                    format!("nesne #{}: ölçekte NaN/sonsuz değer var", self.uid),
                ));
            }
            if scale.iter().any(|v| v.abs() < MIN_SCALE_ABS) {
                return Err(EditError::new(
                    "SCO-E-SCALE-ZERO",
                    format!(
                        "nesne #{}: ölçek bileşeni sıfır ya da çok küçük ({:.4}, {:.4}, {:.4})",
                        self.uid, scale[0], scale[1], scale[2]
                    ),
                ));
            }
        }
        let mut out = Vec::with_capacity(84 + self.tag_raw.len());
        out.extend_from_slice(&self.type_raw.to_le_bytes());
        out.extend_from_slice(&self.id.to_le_bytes());
        out.extend_from_slice(&self.unk.to_le_bytes());
        for v in &self.matrix {
            out.extend_from_slice(&v.to_le_bytes());
        }
        for v in &self.pos {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(&(self.tag_raw.len() as u32).to_le_bytes());
        out.extend_from_slice(&self.tag_raw);
        out.extend_from_slice(&self.variation_1.to_le_bytes());
        if version != ScoVersion::V2 {
            out.extend_from_slice(&self.variation_2.to_le_bytes());
            let scale = self.scale.unwrap_or([1.0, 1.0, 1.0]);
            for v in &scale {
                out.extend_from_slice(&v.to_le_bytes());
            }
        } else {
            out.extend_from_slice(&self.variation_2.to_le_bytes());
        }
        Ok(out)
    }
}

#[derive(Clone, Debug, PartialEq)]
struct TerrainLayerEdit {
    spec_no: i32,
    name_raw: Vec<u8>,
    enabled: u32,
    kind: LayerKind,
    /// Original layer header bytes (`spec_no`, name, `enabled`), copied as-is.
    header_raw: Vec<u8>,
    /// Original RLE payload bytes (empty for disabled layers).
    rle_raw: Vec<u8>,
    /// Original block layout captured by the parser (layout-preserving encode).
    runs: Vec<RleRun>,
    cells: Option<LayerCells>,
    dirty: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct TerrainEdit {
    width: u32,
    height: u32,
    layers: Vec<TerrainLayerEdit>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DocSnapshot {
    pub objects: Vec<EditObject>,
    pub next_uid: u32,
    terrain: Option<TerrainEdit>,
    /// S19d: AI vertex coordinates + dirty flag (topology stays in `ai_raw`).
    ai_vertices: Option<Vec<[f32; 3]>>,
    ai_dirty: bool,
}

impl DocSnapshot {
    /// Estimate of the heap bytes held by this snapshot (history budget).
    pub fn heap_bytes(&self) -> usize {
        let mut total = 16usize;
        for o in &self.objects {
            total = total.saturating_add(128 + o.tag_raw.len() * 2);
        }
        if let Some(v) = &self.ai_vertices {
            total = total.saturating_add(v.len() * 12 + 32);
        }
        if let Some(te) = &self.terrain {
            for layer in &te.layers {
                total = total.saturating_add(layer.rle_raw.len() + layer.header_raw.len() + 64);
                if let Some(cells) = &layer.cells {
                    total = total.saturating_add(cells.len() * 4 + 32);
                }
            }
        }
        total
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct FieldPatch {
    pub type_raw: Option<u32>,
    pub id: Option<u32>,
    pub tag_raw: Option<Vec<u8>>,
    pub variation_1: Option<u32>,
    pub variation_2: Option<u32>,
}

impl Default for FieldPatch {
    fn default() -> Self {
        FieldPatch {
            type_raw: None,
            id: None,
            tag_raw: None,
            variation_1: None,
            variation_2: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct AddObjectSpec {
    pub type_raw: u32,
    pub id: u32,
    pub pos: [f32; 3],
    pub matrix: [f32; 9],
    pub tag_raw: Vec<u8>,
    pub variation_1: u32,
    pub variation_2: u32,
    pub scale: Option<[f32; 3]>,
    /// Only consulted when the scene has no existing object to take `unk`
    /// from. Never a fabricated constant: the value written is 0.
    pub allow_unk_zero: bool,
}

#[derive(Clone, Debug)]
struct ElevationGrid {
    width: u32,
    height: u32,
    cells: Vec<f32>,
}

/// Editable `.sco` document: original raw sections + editable object list.
#[derive(Clone)]
pub struct EditDoc {
    version: ScoVersion,
    header_raw: [u8; 8],
    objects: Vec<EditObject>,
    next_uid: u32,
    /// S19d: editable AI vertices over raw edge/face tail bytes.
    ai: Option<AiEdit>,
    terrain_raw: Option<Vec<u8>>,
    terrain_edit: Option<TerrainEdit>,
    file_has_terrain: bool,
    terrain_opaque: bool,
    terrain_size: Option<(u32, u32)>,
    elevation: Option<ElevationGrid>,
    file_unk: Option<u32>,
    original_sha256: String,
    original_len: usize,
}

impl EditDoc {
    /// Parses `bytes` and builds an editable document. Refuses v0, non-SCO,
    /// malformed/truncated files, files with structural errors, and files
    /// with unknown trailing bytes.
    pub fn from_bytes(bytes: &[u8]) -> Result<EditDoc, EditError> {
        if bytes.len() > MAX_SCO_BYTES {
            return Err(EditError::new(
                "SCO-E-TOO-LARGE",
                format!("dosya {} bayt; inceleme sınırı {MAX_SCO_BYTES} bayt", bytes.len()),
            ));
        }
        let file = parse_sco(bytes);
        let version = match (&file.detected, file.version) {
            (Detect::V2, Some(v)) => v,
            (Detect::V3, Some(v)) => v,
            (Detect::V4, Some(v)) => v,
            (Detect::V0, _) => {
                return Err(EditError::new(
                    "SCO-E-READONLY-V0",
                    "v0 (sihirsiz eski biçim) salt okurdur; oyunda Edit Mode'da açıp yeniden kaydedin",
                ));
            }
            (Detect::NotSco { reason }, _) => {
                return Err(EditError::new(
                    "SCO-E-NOT-SCO",
                    format!("SCO değil: {reason}"),
                ));
            }
            (Detect::Malformed { findings }, _) => {
                let first = findings.first();
                let code = first.map(|f| f.code).unwrap_or("SCO-E-MALFORMED");
                let message = first
                    .map(|f| f.message.clone())
                    .unwrap_or_else(|| "dosya bozuk ya da kesik".to_string());
                return Err(EditError::new(code, message));
            }
            _ => {
                return Err(EditError::new(
                    "SCO-E-UNSUPPORTED",
                    "desteklenmeyen SCO belgesi",
                ));
            }
        };
        if file.tail_bytes > 0 {
            return Err(EditError::new(
                "SCO-E-READONLY-TAIL",
                format!(
                    "dosya sonunda {} bayt tanınmayan veri var (ham); düzenleme kapalı",
                    file.tail_bytes
                ),
            ));
        }
        if let Some(err) = file.findings.iter().find(|f| f.severity == Severity::Error) {
            return Err(EditError::new(err.code, err.message.clone()));
        }
        if file.objects_span != (12, file.objects_span.1)
            || file.objects_span.1 > bytes.len()
        {
            return Err(EditError::new(
                "SCO-E-INTERNAL",
                "nesne bölümü konumu beklenmedik",
            ));
        }
        let mut blocks = Vec::new();
        if let Some(span) = file.ai_span {
            if span.0 != file.objects_span.1 || span.1 > bytes.len() {
                return Err(EditError::new("SCO-E-INTERNAL", "AI bölümü konumu beklenmedik"));
            }
            blocks.push((span.1, bytes[span.0..span.1].to_vec()));
        }
        if let Some(span) = file.terrain_span {
            let expect = file
                .ai_span
                .map(|s| s.1)
                .unwrap_or(file.objects_span.1);
            if span.0 != expect || span.1 > bytes.len() {
                return Err(EditError::new("SCO-E-INTERNAL", "zemin bölümü konumu beklenmedik"));
            }
            blocks.push((span.1, bytes[span.0..span.1].to_vec()));
        }
        let last_end = blocks
            .last()
            .map(|b| b.0)
            .unwrap_or(file.objects_span.1);
        if last_end != bytes.len() {
            return Err(EditError::new(
                "SCO-E-READONLY-TAIL",
                format!(
                    "dosya sonunda {} bayt tanınmayan veri var (ham); düzenleme kapalı",
                    bytes.len() - last_end
                ),
            ));
        }
        let ai_raw = file.ai_span.map(|s| bytes[s.0..s.1].to_vec());
        let ai = match (&ai_raw, &file.ai_mesh) {
            (Some(raw), Some(parsed)) => Some(AiEdit::from_parts(raw.clone(), parsed.clone())?),
            _ => None,
        };
        let terrain_raw = file.terrain_span.map(|s| bytes[s.0..s.1].to_vec());
        let mut header_raw = [0u8; 8];
        header_raw.copy_from_slice(&bytes[0..8]);

        let mut objects = Vec::with_capacity(file.objects.len());
        for obj in &file.objects {
            let end = obj.raw_offset + obj.raw_len;
            if obj.raw_offset < 12 || end > bytes.len() {
                return Err(EditError::new(
                    "SCO-E-INTERNAL",
                    "nesne kaydı konumu beklenmedik",
                ));
            }
            let raw = bytes[obj.raw_offset..end].to_vec();
            let scale = match version {
                ScoVersion::V2 => None,
                _ => obj.scale,
            };
            let variation_2 = obj.variation_2.unwrap_or(0);
            objects.push(EditObject {
                uid: obj.index,
                type_raw: obj.type_raw,
                id: obj.id,
                unk: obj.unk,
                matrix: obj.matrix,
                pos: obj.pos,
                tag_raw: obj.tag_raw.clone(),
                variation_1: obj.variation_1,
                variation_2,
                scale,
                raw: Some(raw),
                dirty: false,
                is_new: false,
            });
        }
        let next_uid = objects.len() as u32;
        let file_unk = objects.first().map(|o| o.unk);

        let mut terrain_opaque = false;
        let mut terrain_size = None;
        let mut terrain_edit: Option<TerrainEdit> = None;
        if let Some(t) = &file.terrain {
            terrain_opaque = t.opaque;
            terrain_size = Some((t.width, t.height));
            if !t.opaque {
                let mut layers = Vec::with_capacity(t.layers.len());
                let mut cursor = t.span.0.checked_add(20).ok_or_else(|| {
                    EditError::new("SCO-E-INTERNAL", "zemin bölümü konumu beklenmedik")
                })?;
                for layer in &t.layers {
                    let (h0, h1) = (cursor, layer.rle_span.0);
                    let (r0, r1) = layer.rle_span;
                    if h0 > h1 || h1 < t.span.0 || r0 > r1 || r1 > t.span.1 {
                        return Err(EditError::new(
                            "SCO-E-INTERNAL",
                            "zemin katmanı konumu beklenmedik",
                        ));
                    }
                    let header_raw = bytes[h0..h1].to_vec();
                    let rle_raw = bytes[r0..r1].to_vec();
                    cursor = r1;
                    layers.push(TerrainLayerEdit {
                        spec_no: layer.spec_no,
                        name_raw: layer.name_raw.clone(),
                        enabled: layer.enabled,
                        kind: layer.kind,
                        header_raw,
                        rle_raw,
                        runs: layer.rle_runs.clone(),
                        cells: layer.cells.clone(),
                        dirty: false,
                    });
                }
                terrain_edit = Some(TerrainEdit {
                    width: t.width,
                    height: t.height,
                    layers,
                });
            }
        }

        let mut doc = EditDoc {
            version,
            header_raw,
            objects,
            next_uid,
            ai,
            terrain_raw,
            terrain_edit,
            file_has_terrain: file.terrain.is_some(),
            terrain_opaque,
            terrain_size,
            elevation: None,
            file_unk,
            original_sha256: crate::sha256::sha256_hex(bytes),
            original_len: bytes.len(),
        };
        doc.refresh_elevation();
        // Self-check: an untouched document must write back byte-identical.
        let rebuilt = doc.write_raw()?;
        if rebuilt != bytes {
            return Err(EditError::new(
                "SCO-E-INVARIANT",
                format!(
                    "değişmemiş belge bayt-aynı yazılamadı ({} -> {} bayt)",
                    bytes.len(),
                    rebuilt.len()
                ),
            ));
        }
        Ok(doc)
    }

    pub fn version(&self) -> ScoVersion {
        self.version
    }

    pub fn objects(&self) -> &[EditObject] {
        &self.objects
    }

    pub fn snapshot(&self) -> DocSnapshot {
        DocSnapshot {
            objects: self.objects.clone(),
            next_uid: self.next_uid,
            terrain: self.terrain_edit.clone(),
            ai_vertices: self.ai.as_ref().map(|a| a.parsed.vertices.clone()),
            ai_dirty: self.ai.as_ref().map(|a| a.vertices_dirty).unwrap_or(false),
        }
    }

    pub fn restore(&mut self, snapshot: DocSnapshot) {
        self.objects = snapshot.objects;
        self.next_uid = snapshot.next_uid;
        self.terrain_edit = snapshot.terrain;
        if let Some(ai) = self.ai.as_mut() {
            if let Some(v) = snapshot.ai_vertices {
                ai.parsed.vertices = v;
                ai.vertices_dirty = snapshot.ai_dirty;
            }
        }
        self.refresh_elevation();
    }

    fn refresh_elevation(&mut self) {
        self.elevation = None;
        if let Some(te) = &self.terrain_edit {
            for layer in &te.layers {
                if layer.kind == LayerKind::F32Elevation && layer.enabled != 0 {
                    if let Some(LayerCells::F32(cells)) = &layer.cells {
                        self.elevation = Some(ElevationGrid {
                            width: te.width,
                            height: te.height,
                            cells: cells.clone(),
                        });
                    }
                    break;
                }
            }
        }
    }

    /// Current cells of a terrain layer (session state, including pending
    /// edits). `None` for opaque/unknown layers and absent specs.
    pub fn terrain_cells(&self, spec_no: i32) -> Option<&LayerCells> {
        self.terrain_edit
            .as_ref()?
            .layers
            .iter()
            .find(|l| l.spec_no == spec_no)?
            .cells
            .as_ref()
    }

    /// True when a non-opaque layer of this kind is enabled with decoded cells.
    pub fn terrain_can_edit_kind(&self, kind: LayerKind) -> bool {
        match &self.terrain_edit {
            Some(te) => te
                .layers
                .iter()
                .any(|l| l.kind == kind && l.enabled != 0 && l.cells.is_some()),
            None => false,
        }
    }

    pub fn terrain_dirty(&self) -> bool {
        self.terrain_edit
            .as_ref()
            .map(|te| te.layers.iter().any(|l| l.dirty))
            .unwrap_or(false)
    }

    /// Encodes the terrain section: untouched layers (and a fully untouched
    /// section) keep their original raw bytes; only dirty layers are
    /// re-encoded (layout-preserving when possible, canonical otherwise).
    fn terrain_bytes(&self) -> Result<Option<Vec<u8>>, EditError> {
        let Some(te) = &self.terrain_edit else {
            return Ok(self.terrain_raw.clone());
        };
        if !te.layers.iter().any(|l| l.dirty) {
            return Ok(self.terrain_raw.clone());
        }
        let mut content = Vec::new();
        content.extend_from_slice(&(te.layers.len() as u32).to_le_bytes());
        content.extend_from_slice(&te.width.to_le_bytes());
        content.extend_from_slice(&te.height.to_le_bytes());
        for layer in &te.layers {
            content.extend_from_slice(&layer.header_raw);
            if layer.enabled != 0 {
                let cells = layer.cells.as_ref().ok_or_else(|| {
                    EditError::new(
                        "SCO-E-TERRAIN-OPAQUE",
                        format!("katman {} hücreleri çözülemedi; zemin düzenlemesi kapalı", layer.spec_no),
                    )
                })?;
                let encoded = match encode_rle_with_runs(
                    layer.kind,
                    cells,
                    te.width,
                    te.height,
                    &layer.runs,
                ) {
                    Ok(bytes) => bytes,
                    Err(_) => encode_rle(layer.kind, cells, te.width, te.height)?,
                };
                content.extend_from_slice(&encoded);
            } else if !layer.rle_raw.is_empty() {
                content.extend_from_slice(&layer.rle_raw);
            }
        }
        let size = u32::try_from(content.len()).map_err(|_| {
            EditError::new("SCO-E-TERRAIN-SIZE", "zemin bölüm boyu 32 bit sınırını aşıyor")
        })?;
        let mut out = Vec::with_capacity(8 + content.len());
        out.extend_from_slice(&TERRAIN_MAGIC.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&content);
        Ok(Some(out))
    }

    fn terrain_layer_index(&self, spec_no: i32) -> Result<usize, EditError> {
        let te = self.terrain_edit.as_ref().ok_or_else(|| {
            if self.terrain_opaque {
                EditError::new(
                    "SCO-E-TERRAIN-OPAQUE",
                    "tanınmayan katman nedeniyle zemin bölümü ham/opak; zemin düzenlemesi kapalı",
                )
            } else {
                EditError::new("SCO-E-NO-TERRAIN", "bu sahnede zemin bölümü yok")
            }
        })?;
        te.layers
            .iter()
            .position(|l| l.spec_no == spec_no)
            .ok_or_else(|| {
                EditError::new(
                    "SCO-E-NO-LAYER",
                    format!("zemin katmanı bulunamadı: spec {spec_no}"),
                )
            })
    }

    /// Applies one terrain brush stroke as a single model mutation (the
    /// caller wraps it in one history entry). Failed strokes leave the model
    /// unchanged.
    pub fn apply_terrain_stroke(&mut self, spec: &TerrainStrokeSpec) -> Result<u32, EditError> {
        if spec.mode == TerrainBrushMode::ColorPaint {
            return Err(color_gated_error());
        }
        let idx = self.terrain_layer_index(spec.layer_spec)?;
        let te = self
            .terrain_edit
            .as_mut()
            .ok_or_else(|| EditError::new("SCO-E-NO-TERRAIN", "bu sahnede zemin bölümü yok"))?;
        let width = te.width;
        let height = te.height;
        let layer = &mut te.layers[idx];
        if layer.enabled == 0 {
            return Err(EditError::new(
                "SCO-E-LAYER-DISABLED",
                format!("zemin katmanı kapalı (spec {}); düzenlenemez", layer.spec_no),
            ));
        }
        let cells = layer.cells.as_mut().ok_or_else(|| {
            EditError::new("SCO-E-LAYER-DISABLED", "zemin katmanı hücreleri yok")
        })?;
        let mut trial = cells.clone();
        let changed = apply_stroke(layer.kind, &mut trial, width, height, spec)?;
        if changed > 0 {
            *cells = trial;
            layer.dirty = true;
            self.refresh_elevation();
        }
        Ok(changed)
    }

    /// Whole-layer fill (texture paint/clear or elevation level). Color fill
    /// is gated by CHECKUP #5; unknown/opaque terrain stays raw.
    pub fn apply_terrain_fill(&mut self, spec: &TerrainFillSpec) -> Result<u32, EditError> {
        if spec.mode == crate::terrain::TerrainFillMode::ColorPaint {
            return Err(color_gated_error());
        }
        let idx = self.terrain_layer_index(spec.layer_spec)?;
        let te = self
            .terrain_edit
            .as_mut()
            .ok_or_else(|| EditError::new("SCO-E-NO-TERRAIN", "bu sahnede zemin bölümü yok"))?;
        let width = te.width;
        let height = te.height;
        let layer = &mut te.layers[idx];
        if layer.enabled == 0 {
            return Err(EditError::new(
                "SCO-E-LAYER-DISABLED",
                format!("zemin katmanı kapalı (spec {}); düzenlenemez", layer.spec_no),
            ));
        }
        let cells = layer.cells.as_mut().ok_or_else(|| {
            EditError::new("SCO-E-LAYER-DISABLED", "zemin katmanı hücreleri yok")
        })?;
        let mut trial = cells.clone();
        let changed = apply_fill(layer.kind, &mut trial, width, height, spec)?;
        if changed > 0 {
            *cells = trial;
            layer.dirty = true;
            self.refresh_elevation();
        }
        Ok(changed)
    }

    pub fn original_sha256(&self) -> &str {
        &self.original_sha256
    }

    pub fn original_len(&self) -> usize {
        self.original_len
    }

    pub fn has_terrain(&self) -> bool {
        self.file_has_terrain
    }

    pub fn terrain_opaque(&self) -> bool {
        self.terrain_opaque
    }

    pub fn terrain_size(&self) -> Option<(u32, u32)> {
        self.terrain_size
    }

    pub fn ai_raw(&self) -> Option<&[u8]> {
        self.ai.as_ref().map(|a| a.raw.as_slice())
    }

    /// Current AI mesh view (vertices reflect pending edits; edges/faces are
    /// always the original raw topology).
    pub fn ai_mesh(&self) -> Option<&AiMesh> {
        self.ai.as_ref().map(|a| &a.parsed)
    }

    pub fn ai_vertices(&self) -> Option<&[[f32; 3]]> {
        self.ai.as_ref().map(|a| a.parsed.vertices.as_slice())
    }

    pub fn ai_dirty(&self) -> bool {
        self.ai
            .as_ref()
            .map(|a| a.vertices_dirty)
            .unwrap_or(false)
    }

    /// True when the file has a non-empty AI mesh whose vertices can be moved.
    pub fn has_ai_mesh(&self) -> bool {
        self.ai
            .as_ref()
            .map(|a| !a.parsed.vertices.is_empty())
            .unwrap_or(false)
    }

    fn require_ai_mut(&mut self) -> Result<&mut AiEdit, EditError> {
        self.ai.as_mut().ok_or_else(|| {
            EditError::new(
                "SCO-E-NO-AI",
                "bu dosyada AI mesh bölümü yok (v3 ve öncesi); AI düzenlemesi kapalı",
            )
        })
    }

    fn validate_ai_ids(ids: &[u32], vc: usize) -> Result<(), EditError> {
        if ids.is_empty() {
            return Err(EditError::new(
                "SCO-E-NO-SELECTION",
                "AI köşesi seçilmedi",
            ));
        }
        let mut seen: Vec<u32> = Vec::with_capacity(ids.len());
        for &id in ids {
            if seen.contains(&id) {
                return Err(EditError::new(
                    "SCO-E-AI-INDEX",
                    format!("AI köşesi birden çok kez seçildi: {id}"),
                ));
            }
            seen.push(id);
            if id as usize >= vc {
                return Err(EditError::new(
                    "SCO-E-AI-INDEX",
                    format!("AI köşe indeksi aralık dışı: {id} ({vc} köşe)"),
                ));
            }
        }
        Ok(())
    }

    /// P1 AI move: adds `delta` to the selected vertices only. Edge/face
    /// bytes, `face_count`, `has_more` and `section_size` stay byte-identical.
    pub fn ai_move_vertices(&mut self, ids: &[u32], delta: [f32; 3]) -> Result<u32, EditError> {
        if delta.iter().any(|d| !d.is_finite()) {
            return Err(EditError::new(
                "SCO-E-AI-NONFINITE",
                "AI köşe taşıması sonlu olmayan değer içeriyor",
            ));
        }
        let ai = self.require_ai_mut()?;
        let vc = ai.parsed.vertices.len();
        Self::validate_ai_ids(ids, vc)?;
        let mut changed = 0u32;
        let mut trial = ai.parsed.vertices.clone();
        for &id in ids {
            let v = &mut trial[id as usize];
            let next = [v[0] + delta[0] as f32, v[1] + delta[1], v[2] + delta[2]];
            if next.iter().any(|c| !c.is_finite() || c.abs() > crate::ai::MAX_AI_COORD) {
                return Err(EditError::new(
                    "SCO-E-AI-BOUNDS",
                    format!("AI köşe #{id}: yeni konum sonlu değil ya da güvenli sınır dışında"),
                ));
            }
            if next[0].to_bits() != v[0].to_bits()
                || next[1].to_bits() != v[1].to_bits()
                || next[2].to_bits() != v[2].to_bits()
            {
                changed += 1;
            }
            *v = next;
        }
        if changed > 0 {
            ai.parsed.vertices = trial;
            ai.vertices_dirty = true;
        }
        Ok(changed)
    }

    /// P1 AI absolute move: `positions[i]` replaces vertex `ids[i]`.
    pub fn ai_set_vertices(
        &mut self,
        ids: &[u32],
        positions: &[[f32; 3]],
    ) -> Result<u32, EditError> {
        if ids.len() != positions.len() {
            return Err(EditError::new(
                "SCO-E-AI-SELECTION",
                format!(
                    "AI köşe seçimi ({}) ile konum sayısı ({}) uyuşmuyor",
                    ids.len(),
                    positions.len()
                ),
            ));
        }
        for p in positions {
            if p.iter().any(|c| !c.is_finite() || c.abs() > crate::ai::MAX_AI_COORD) {
                return Err(EditError::new(
                    "SCO-E-AI-BOUNDS",
                    "AI köşe konumu sonlu değil ya da güvenli sınır dışında",
                ));
            }
        }
        let ai = self.require_ai_mut()?;
        let vc = ai.parsed.vertices.len();
        Self::validate_ai_ids(ids, vc)?;
        let mut changed = 0u32;
        let mut trial = ai.parsed.vertices.clone();
        for (slot, &id) in ids.iter().enumerate() {
            let v = &mut trial[id as usize];
            let next = positions[slot];
            if next[0].to_bits() != v[0].to_bits()
                || next[1].to_bits() != v[1].to_bits()
                || next[2].to_bits() != v[2].to_bits()
            {
                changed += 1;
            }
            *v = next;
        }
        if changed > 0 {
            ai.parsed.vertices = trial;
            ai.vertices_dirty = true;
        }
        Ok(changed)
    }

    /// AI topology ops are gated (CHECKUP #11): always refuses without
    /// mutating the document.
    pub fn ai_apply_topology(&mut self, _op: &str) -> Result<(), EditError> {
        Err(crate::ai::ai_topology_gated_error())
    }

    /// Read-only AI diagnostics (boundary/non-manifold edges, components,
    /// zero-area faces, duplicate vertices, below-ground vertices).
    pub fn ai_diagnostics(&self) -> Option<AiDiagnostics> {
        let ai = self.ai.as_ref()?;
        let elev = self.elevation.as_ref().map(|g| {
            (
                g.width,
                g.height,
                g.cells.as_slice(),
            )
        });
        Some(diagnose_ai(&ai.parsed, elev))
    }

    /// Exports the current AI mesh (with pending vertex moves) to OBJ text.
    pub fn export_ai_obj_text(&self) -> Result<String, EditError> {
        let ai = self.ai.as_ref().ok_or_else(|| {
            EditError::new("SCO-E-NO-AI", "bu dosyada AI mesh bölümü yok (v3 ve öncesi)")
        })?;
        Ok(export_ai_obj(&ai.parsed))
    }

    /// Imports vertex coordinates from OBJ text **only when the OBJ topology
    /// matches the existing mesh exactly**. A different topology would need
    /// the gated canonical encoder and is refused with `SCO-E-AI-OBJ-TOPOLOGY`.
    /// Returns `(changed_vertices, ignored_records)`.
    pub fn import_ai_obj_positions(&mut self, text: &str) -> Result<(u32, usize), EditError> {
        let parsed = parse_ai_obj(text)?;
        let ai = self.require_ai_mut()?;
        if !obj_matches_ai_topology(&parsed, &ai.parsed) {
            let (same, different) = obj_topology_diff(&parsed, &ai.parsed);
            return Err(EditError::new(
                "SCO-E-AI-OBJ-TOPOLOGY",
                format!(
                    "OBJ topolojisi mevcut AI mesh ile aynı değil ({} köşe/{} yüz; aynı yüz {}, farklı {}). Yalnız köşe konumu içe alınabilir; topoloji değişimi oyun kanıtı bekliyor (CHECKUP #11).",
                    parsed.vertices.len(),
                    parsed.faces.len(),
                    same,
                    different
                ),
            ));
        }
        for (i, v) in parsed.vertices.iter().enumerate() {
            if v.iter().any(|c| !c.is_finite() || c.abs() > crate::ai::MAX_AI_COORD) {
                return Err(EditError::new(
                    "SCO-E-AI-BOUNDS",
                    format!("OBJ köşe #{i}: konum güvenli sınır dışında"),
                ));
            }
        }
        let ids: Vec<u32> = (0..parsed.vertices.len() as u32).collect();
        let changed = self.ai_set_vertices(&ids, &parsed.vertices)?;
        Ok((changed, parsed.ignored_records))
    }

    /// Exports the elevation layer as 16-bit grayscale PNG + JSON metadata.
    pub fn export_heightmap(&self) -> Result<(Vec<u8>, String), EditError> {
        let (width, height) = match &self.terrain_edit {
            Some(te) => (te.width, te.height),
            None => {
                return Err(EditError::new(
                    "SCO-E-NO-TERRAIN",
                    "bu sahnede zemin bölümü yok; heightmap dışa aktarılamaz",
                ))
            }
        };
        let cells = match self.terrain_cells(SPEC_ELEVATION) {
            Some(LayerCells::F32(v)) => v,
            _ => {
                return Err(EditError::new(
                    "SCO-E-NO-ELEVATION",
                    "bu sahnede yükseklik katmanı yok; heightmap dışa aktarılamaz",
                ))
            }
        };
        let (samples, meta) = elevation_to_heightmap(cells, width, height)?;
        let png = encode_png_gray16(width, height, &samples)?;
        Ok((png, meta.to_json()))
    }

    /// Imports a heightmap PNG + JSON metadata into the elevation layer as a
    /// single undoable change. Returns `(changed_cells, clipped_cells)`.
    pub fn import_heightmap(
        &mut self,
        png_bytes: &[u8],
        meta_json: &str,
    ) -> Result<(u32, u32), EditError> {
        let meta = parse_heightmap_meta(meta_json)?;
        let png = decode_png_gray(png_bytes)?;
        if png.width != meta.width || png.height != meta.height {
            return Err(EditError::new(
                "SCO-E-HEIGHTMAP-SIZE",
                format!(
                    "PNG boyutu {}×{} üst veriyle ({}×{}) uyuşmuyor",
                    png.width, png.height, meta.width, meta.height
                ),
            ));
        }
        let (width, height) = match &self.terrain_edit {
            Some(te) => (te.width, te.height),
            None => {
                return Err(EditError::new(
                    "SCO-E-NO-ELEVATION",
                    "bu sahnede yükseklik katmanı yok; heightmap içe aktarılamaz",
                ))
            }
        };
        if width != meta.width || height != meta.height {
            return Err(EditError::new(
                "SCO-E-HEIGHTMAP-SIZE",
                format!(
                    "heightmap {}×{} sahne ızgarası {width}×{height} ile uyuşmuyor",
                    meta.width, meta.height
                ),
            ));
        }
        let (cells, clipped) = heightmap_to_elevation(&png.samples, &meta)?;
        let changed = self.apply_elevation_grid(cells)?;
        Ok((changed, clipped))
    }

    /// Replaces the elevation layer cells (length must match the grid).
    pub fn apply_elevation_grid(&mut self, cells: Vec<f32>) -> Result<u32, EditError> {
        if cells.iter().any(|v| !v.is_finite()) {
            return Err(EditError::new(
                "SCO-E-HEIGHTMAP-NONFINITE",
                "yükseklik ızgarasında NaN/sonsuz değer var",
            ));
        }
        let idx = self.terrain_layer_index(SPEC_ELEVATION)?;
        let te = self
            .terrain_edit
            .as_mut()
            .ok_or_else(|| EditError::new("SCO-E-NO-TERRAIN", "bu sahnede zemin bölümü yok"))?;
        let layer = &mut te.layers[idx];
        if layer.enabled == 0 {
            return Err(EditError::new(
                "SCO-E-NO-ELEVATION",
                "yükseklik katmanı kapalı (ground_elevation); düzenlenemez",
            ));
        }
        let current = match layer.cells.as_mut() {
            Some(LayerCells::F32(v)) => v,
            _ => {
                return Err(EditError::new(
                    "SCO-E-NO-ELEVATION",
                    "yükseklik katmanı hücreleri çözülemedi",
                ))
            }
        };
        if current.len() != cells.len() {
            return Err(EditError::new(
                "SCO-E-HEIGHTMAP-SIZE",
                format!(
                    "heightmap hücre sayısı {} katmanla ({}) uyuşmuyor",
                    cells.len(),
                    current.len()
                ),
            ));
        }
        let mut changed = 0u32;
        for (old, new) in current.iter_mut().zip(cells.iter()) {
            if old.to_bits() != new.to_bits() {
                changed += 1;
            }
            *old = *new;
        }
        if changed > 0 {
            layer.dirty = true;
            self.refresh_elevation();
        }
        Ok(changed)
    }

    /// Bulk uniform elevation offset (whole-terrain raise/lower), clamped to
    /// the safe bounds `[ELEV_MIN, ELEV_MAX]`.
    pub fn apply_elevation_offset(&mut self, delta: f32) -> Result<u32, EditError> {
        if !delta.is_finite() {
            return Err(EditError::new(
                "SCO-E-TERRAIN-NONFINITE",
                "yükseklik kaydırması sonlu değil",
            ));
        }
        let idx = self.terrain_layer_index(SPEC_ELEVATION)?;
        let te = self
            .terrain_edit
            .as_mut()
            .ok_or_else(|| EditError::new("SCO-E-NO-TERRAIN", "bu sahnede zemin bölümü yok"))?;
        let layer = &mut te.layers[idx];
        if layer.enabled == 0 {
            return Err(EditError::new(
                "SCO-E-NO-ELEVATION",
                "yükseklik katmanı kapalı (ground_elevation); düzenlenemez",
            ));
        }
        let cells = match layer.cells.as_mut() {
            Some(LayerCells::F32(v)) => v,
            _ => {
                return Err(EditError::new(
                    "SCO-E-NO-ELEVATION",
                    "yükseklik katmanı hücreleri çözülemedi",
                ))
            }
        };
        let mut changed = 0u32;
        for cell in cells.iter_mut() {
            let next = (*cell + delta).clamp(crate::terrain::ELEV_MIN, crate::terrain::ELEV_MAX);
            if next.to_bits() != cell.to_bits() {
                changed += 1;
                *cell = next;
            }
        }
        if changed > 0 {
            layer.dirty = true;
            self.refresh_elevation();
        }
        Ok(changed)
    }

    /// Exports selected objects as a relative `uw-prefab/1` JSON prefab.
    pub fn export_prefab(
        &self,
        uids: &[u32],
        name: &str,
        anchor: Option<[f32; 3]>,
    ) -> Result<String, EditError> {
        let idxs = self.require_uids(uids)?;
        let anchor = match anchor {
            Some(a) => {
                if a.iter().any(|c| !c.is_finite()) {
                    return Err(EditError::new(
                        "SCO-E-NONFINITE",
                        "prefab bağlantı noktası sonlu değil",
                    ));
                }
                a
            }
            None => self.objects[idxs[0]].pos,
        };
        let mut objects = Vec::with_capacity(idxs.len());
        for &i in &idxs {
            let o = &self.objects[i];
            if o.pos.iter().any(|c| !c.is_finite())
                || o.matrix.iter().any(|c| !c.is_finite())
            {
                return Err(EditError::new(
                    "SCO-E-NONFINITE",
                    format!("nesne #{}: sonlu olmayan değer prefab'a yazılamaz", o.uid),
                ));
            }
            objects.push(PrefabObject {
                type_raw: o.type_raw,
                id: o.id,
                tag_raw: o.tag_raw.clone(),
                variation_1: o.variation_1,
                variation_2: o.variation_2,
                rel_pos: [
                    o.pos[0] - anchor[0],
                    o.pos[1] - anchor[1],
                    o.pos[2] - anchor[2],
                ],
                matrix: o.matrix,
                scale: match self.version {
                    ScoVersion::V2 => None,
                    _ => o.scale,
                },
            });
        }
        prefab_to_json(&Prefab {
            name: name.to_string(),
            objects,
        })
    }

    /// Applies a prefab JSON at world position `at` as one atomic edit: on any
    /// error the document is restored to its pre-call state.
    pub fn apply_prefab(&mut self, text: &str, at: [f32; 3]) -> Result<Vec<u32>, EditError> {
        if at.iter().any(|c| !c.is_finite() || c.abs() > 1_000_000.0) {
            return Err(EditError::new(
                "SCO-E-NONFINITE",
                "prefab yerleştirme noktası geçersiz",
            ));
        }
        let prefab = prefab_from_json(text)?;
        let before = self.snapshot();
        let mut added = Vec::with_capacity(prefab.objects.len());
        for po in &prefab.objects {
            let pos = [
                at[0] + po.rel_pos[0],
                at[1] + po.rel_pos[1],
                at[2] + po.rel_pos[2],
            ];
            let spec = AddObjectSpec {
                type_raw: po.type_raw,
                id: po.id,
                pos,
                matrix: po.matrix,
                tag_raw: po.tag_raw.clone(),
                variation_1: po.variation_1,
                variation_2: po.variation_2,
                scale: po.scale,
                allow_unk_zero: false,
            };
            match self.add_object(&spec) {
                Ok(uid) => added.push(uid),
                Err(e) => {
                    self.restore(before);
                    return Err(e);
                }
            }
        }
        Ok(added)
    }

    pub fn terrain_raw(&self) -> Option<&[u8]> {
        self.terrain_raw.as_deref()
    }

    pub fn file_unk(&self) -> Option<u32> {
        self.file_unk
    }

    pub fn index_of(&self, uid: u32) -> Option<usize> {
        self.objects.iter().position(|o| o.uid == uid)
    }

    pub fn find(&self, uid: u32) -> Option<&EditObject> {
        self.objects.iter().find(|o| o.uid == uid)
    }

    fn require_uids(&self, uids: &[u32]) -> Result<Vec<usize>, EditError> {
        if uids.is_empty() {
            return Err(EditError::new("SCO-E-NO-SELECTION", "nesne seçilmedi"));
        }
        let mut seen = Vec::new();
        let mut out = Vec::with_capacity(uids.len());
        for &uid in uids {
            if seen.contains(&uid) {
                return Err(EditError::new(
                    "SCO-E-BAD-UID",
                    format!("nesne kimliği birden çok kez verildi: {uid}"),
                ));
            }
            seen.push(uid);
            let idx = self.index_of(uid).ok_or_else(|| {
                EditError::new(
                    "SCO-E-BAD-UID",
                    format!("nesne bulunamadı (silinmiş ya da kapalı belge): {uid}"),
                )
            })?;
            out.push(idx);
        }
        Ok(out)
    }

    fn write_raw(&self) -> Result<Vec<u8>, EditError> {
        if self.objects.len() > MAX_OBJECTS as usize {
            return Err(EditError::new(
                "SCO-E-OBJECT-COUNT",
                format!(
                    "nesne sayısı {} güvenlik sınırını ({MAX_OBJECTS}) aşıyor",
                    self.objects.len()
                ),
            ));
        }
        let mut out = Vec::with_capacity(self.original_len);
        out.extend_from_slice(&self.header_raw);
        out.extend_from_slice(&(self.objects.len() as u32).to_le_bytes());
        for obj in &self.objects {
            if let (false, Some(raw)) = (obj.dirty || obj.is_new, &obj.raw) {
                out.extend_from_slice(raw);
            } else {
                let encoded = obj.encode(self.version)?;
                out.extend_from_slice(&encoded);
            }
        }
        if let Some(ai) = &self.ai {
            let encoded = ai.encode()?;
            out.extend_from_slice(&encoded);
        }
        if let Some(terrain) = self.terrain_bytes()? {
            out.extend_from_slice(&terrain);
        }
        Ok(out)
    }

    /// Builds the candidate bytes and verifies every writer invariant by
    /// re-parsing the result. Any failure means "do not write".
    pub fn build_candidate(&self) -> Result<Vec<u8>, EditError> {
        let bytes = self.write_raw()?;
        let parsed = parse_sco(&bytes);
        if !parsed.is_parseable() {
            return Err(EditError::new(
                "SCO-E-INVARIANT",
                format!("yazıcı çıktısı ayrıştırılamadı: {}", parsed.detected.kind()),
            ));
        }
        if parsed.version != Some(self.version) {
            return Err(EditError::new(
                "SCO-E-INVARIANT",
                "yazıcı çıktısında sürüm değişti",
            ));
        }
        if parsed.tail_bytes != 0 {
            return Err(EditError::new(
                "SCO-E-INVARIANT",
                format!("yazıcı çıktısında {} bayt kuyruk kaldı", parsed.tail_bytes),
            ));
        }
        if bytes.get(0..8) != Some(&self.header_raw[..]) {
            return Err(EditError::new(
                "SCO-E-INVARIANT",
                "yazıcı çıktısında başlık baytları değişti",
            ));
        }
        if let Some(err) = parsed.findings.iter().find(|f| f.severity == Severity::Error) {
            return Err(EditError::new(
                "SCO-E-INVARIANT",
                format!("yazıcı çıktısında yapısal hata: {} — {}", err.code, err.message),
            ));
        }
        if parsed.objects.len() != self.objects.len() {
            return Err(EditError::new(
                "SCO-E-INVARIANT",
                format!(
                    "nesne sayısı uyuşmuyor: yazılan {}, ayrıştırılan {}",
                    self.objects.len(),
                    parsed.objects.len()
                ),
            ));
        }
        for (i, (want, got)) in self.objects.iter().zip(parsed.objects.iter()).enumerate() {
            if got.type_raw != want.type_raw
                || got.id != want.id
                || got.unk != want.unk
                || got.variation_1 != want.variation_1
                || got.variation_2 != Some(want.variation_2)
                || got.tag_raw != want.tag_raw
                || got.matrix.iter().zip(want.matrix.iter()).any(|(a, b)| a.to_bits() != b.to_bits())
                || got.pos.iter().zip(want.pos.iter()).any(|(a, b)| a.to_bits() != b.to_bits())
            {
                return Err(EditError::new(
                    "SCO-E-INVARIANT",
                    format!("nesne #{i} yazıldığı gibi geri okunamadı"),
                ));
            }
            match (self.version, want.scale, got.scale) {
                (ScoVersion::V2, _, None) => {}
                (_, Some(ws), Some(gs)) => {
                    if ws.iter().zip(gs.iter()).any(|(a, b)| a.to_bits() != b.to_bits()) {
                        return Err(EditError::new(
                            "SCO-E-INVARIANT",
                            format!("nesne #{i} ölçeği yazıldığı gibi geri okunamadı"),
                        ));
                    }
                }
                _ => {
                    return Err(EditError::new(
                        "SCO-E-INVARIANT",
                        format!("nesne #{i} ölçek alanı sürümle uyuşmuyor"),
                    ));
                }
            }
        }
        match (&self.ai, parsed.ai_span) {
            (Some(ai), Some(span)) => {
                if span.1 - span.0 != ai.raw.len() {
                    return Err(EditError::new(
                        "SCO-E-INVARIANT",
                        "AI mesh bölüm boyu değişti",
                    ));
                }
                if !ai.vertices_dirty {
                    if &bytes[span.0..span.1] != ai.raw.as_slice() {
                        return Err(EditError::new(
                            "SCO-E-INVARIANT",
                            "AI mesh bölümü ham baytları değişti",
                        ));
                    }
                } else {
                    let got = parsed.ai_mesh.as_ref().ok_or_else(|| {
                        EditError::new("SCO-E-INVARIANT", "AI mesh çıktıda çözülemedi")
                    })?;
                    if got.vertices.len() != ai.parsed.vertices.len() {
                        return Err(EditError::new(
                            "SCO-E-INVARIANT",
                            "AI köşe sayısı değişti",
                        ));
                    }
                    for (i, (want, read)) in ai
                        .parsed
                        .vertices
                        .iter()
                        .zip(got.vertices.iter())
                        .enumerate()
                    {
                        if want.iter().zip(read.iter()).any(|(a, b)| a.to_bits() != b.to_bits()) {
                            return Err(EditError::new(
                                "SCO-E-INVARIANT",
                                format!("AI köşe #{i} yazıldığı gibi geri okunamadı"),
                            ));
                        }
                    }
                    // Edge/face tail bytes must be the original bytes.
                    let tail_start = 8 + ai.parsed.vertices.len() * 12;
                    if &bytes[span.0 + tail_start..span.1] != ai.tail_raw.as_slice() {
                        return Err(EditError::new(
                            "SCO-E-INVARIANT",
                            "AI kenar/yüz baytları köşe taşımada değişti",
                        ));
                    }
                    if &bytes[span.0..span.0 + 4] != &ai.raw[0..4] {
                        return Err(EditError::new(
                            "SCO-E-INVARIANT",
                            "AI bölüm boyu alanı değişti",
                        ));
                    }
                }
            }
            (Some(_), None) => {
                return Err(EditError::new(
                    "SCO-E-INVARIANT",
                    "AI mesh bölümü çıktıda kayboldu",
                ));
            }
            (None, Some(_)) => {
                return Err(EditError::new(
                    "SCO-E-INVARIANT",
                    "beklenmeyen AI mesh bölümü oluştu",
                ));
            }
            (None, None) => {}
        }
        match (&self.terrain_raw, parsed.terrain_span) {
            (Some(raw), Some(span)) => {
                let terrain_dirty = self.terrain_dirty();
                if !terrain_dirty {
                    if span.1 - span.0 != raw.len() || &bytes[span.0..span.1] != raw.as_slice() {
                        return Err(EditError::new(
                            "SCO-E-INVARIANT",
                            "zemin bölümü ham baytları değişti",
                        ));
                    }
                } else {
                    let te = self.terrain_edit.as_ref().ok_or_else(|| {
                        EditError::new("SCO-E-INVARIANT", "zemin düzenleme durumu tutarsız")
                    })?;
                    let pt = parsed.terrain.as_ref().ok_or_else(|| {
                        EditError::new("SCO-E-INVARIANT", "zemin bölümü çıktıda çözülemedi")
                    })?;
                    if pt.opaque
                        || pt.width != te.width
                        || pt.height != te.height
                        || pt.layers.len() != te.layers.len()
                    {
                        return Err(EditError::new(
                            "SCO-E-INVARIANT",
                            "zemin başlığı/katman sayısı yazıldığı gibi geri okunamadı",
                        ));
                    }
                    for (i, (want, got)) in te.layers.iter().zip(pt.layers.iter()).enumerate() {
                        if got.spec_no != want.spec_no
                            || got.enabled != want.enabled
                            || got.name_raw != want.name_raw
                        {
                            return Err(EditError::new(
                                "SCO-E-INVARIANT",
                                format!("zemin katmanı #{i} başlığı yazıldığı gibi geri okunamadı"),
                            ));
                        }
                        match (&want.cells, &got.cells) {
                            (Some(w), Some(g)) => {
                                if !layer_cells_equal(w, g) {
                                    return Err(EditError::new(
                                        "SCO-E-INVARIANT",
                                        format!("zemin katmanı #{i} hücreleri yazıldığı gibi geri okunamadı"),
                                    ));
                                }
                            }
                            (None, None) => {}
                            _ => {
                                return Err(EditError::new(
                                    "SCO-E-INVARIANT",
                                    format!("zemin katmanı #{i} hücre varlığı değişti"),
                                ));
                            }
                        }
                        if !want.dirty {
                            let (r0, r1) = (got.rle_span.0, got.rle_span.1);
                            if r1 < r0
                                || r1 > bytes.len()
                                || r1 - r0 != want.rle_raw.len()
                                || &bytes[r0..r1] != want.rle_raw.as_slice()
                            {
                                return Err(EditError::new(
                                    "SCO-E-INVARIANT",
                                    format!("dokunulmayan zemin katmanı #{i} ham baytları değişti"),
                                ));
                            }
                        }
                    }
                }
            }
            (Some(_), None) => {
                return Err(EditError::new(
                    "SCO-E-INVARIANT",
                    "zemin bölümü çıktıda kayboldu",
                ));
            }
            (None, _) => {}
        }
        Ok(bytes)
    }

    /// Full validation: parses the candidate bytes and returns findings.
    pub fn validate(&self) -> Result<Vec<Finding>, EditError> {
        let bytes = self.build_candidate()?;
        Ok(parse_sco(&bytes).findings)
    }

    // -- Object mutations -------------------------------------------------

    pub fn set_fields(&mut self, uids: &[u32], patch: &FieldPatch) -> Result<(), EditError> {
        let idxs = self.require_uids(uids)?;
        if let Some(t) = patch.type_raw {
            if t > 5 {
                return Err(EditError::new(
                    "SCO-E-BAD-TYPE",
                    format!("bilinmeyen nesne türü {t}; tür 0..=5 olmalı"),
                ));
            }
        }
        if let Some(tag) = &patch.tag_raw {
            if tag.len() > MAX_TAG_BYTES {
                return Err(EditError::new(
                    "SCO-E-TAG-LEN",
                    format!("etiket {} bayt; sınır {MAX_TAG_BYTES}", tag.len()),
                ));
            }
        }
        for idx in idxs {
            let obj = &mut self.objects[idx];
            if let Some(t) = patch.type_raw {
                obj.type_raw = t;
            }
            if let Some(id) = patch.id {
                obj.id = id;
            }
            if let Some(tag) = &patch.tag_raw {
                obj.tag_raw = tag.clone();
            }
            if let Some(v) = patch.variation_1 {
                obj.variation_1 = v;
            }
            if let Some(v) = patch.variation_2 {
                obj.variation_2 = v;
            }
            obj.dirty = true;
        }
        Ok(())
    }

    pub fn set_positions(
        &mut self,
        uids: &[u32],
        absolute: Option<[f32; 3]>,
        delta: Option<[f32; 3]>,
    ) -> Result<(), EditError> {
        let idxs = self.require_uids(uids)?;
        match (absolute, delta) {
            (Some(_), Some(_)) => {
                return Err(EditError::new(
                    "SCO-E-BAD-OP",
                    "setPosition ya mutlak konum ya da delta alır, ikisi birden değil",
                ));
            }
            (None, None) => {
                return Err(EditError::new(
                    "SCO-E-BAD-OP",
                    "setPosition için konum ya da delta gerekli",
                ));
            }
            _ => {}
        }
        if let Some(v) = absolute {
            if !v.iter().all(|x| x.is_finite()) {
                return Err(EditError::new(
                    "SCO-E-NONFINITE",
                    "konum NaN/sonsuz olamaz",
                ));
            }
        }
        if let Some(d) = delta {
            if !d.iter().all(|x| x.is_finite()) {
                return Err(EditError::new(
                    "SCO-E-NONFINITE",
                    "konum deltası NaN/sonsuz olamaz",
                ));
            }
        }
        // Validate every result before applying anything.
        let mut results = Vec::with_capacity(idxs.len());
        for &idx in &idxs {
            let obj = &self.objects[idx];
            let mut next = obj.pos;
            if let Some(a) = absolute {
                next = a;
            } else if let Some(d) = delta {
                for i in 0..3 {
                    if d[i] != 0.0 {
                        next[i] += d[i];
                    }
                }
            }
            if !next.iter().all(|x| x.is_finite()) {
                return Err(EditError::new(
                    "SCO-E-NONFINITE",
                    format!("nesne #{}: yeni konum NaN/sonsuz", obj.uid),
                ));
            }
            results.push((idx, next));
        }
        for (idx, next) in results {
            let obj = &mut self.objects[idx];
            obj.pos = next;
            obj.dirty = true;
        }
        Ok(())
    }

    fn apply_matrix(&mut self, idxs: &[usize], f: impl Fn([f32; 9]) -> Result<[f32; 9], EditError>) -> Result<(), EditError> {
        let mut next = Vec::with_capacity(idxs.len());
        for &idx in idxs {
            let obj = &self.objects[idx];
            let m = f(obj.matrix).map_err(|e| {
                EditError::new(e.code, format!("nesne #{}: {}", obj.uid, e.message))
            })?;
            next.push((idx, m));
        }
        for (idx, m) in next {
            let obj = &mut self.objects[idx];
            obj.matrix = m;
            obj.dirty = true;
        }
        Ok(())
    }

    pub fn rotate(
        &mut self,
        uids: &[u32],
        axis: RotationAxis,
        degrees: f32,
    ) -> Result<(), EditError> {
        let idxs = self.require_uids(uids)?;
        if !degrees.is_finite() {
            return Err(EditError::new(
                "SCO-E-NONFINITE",
                "dönüş açısı NaN/sonsuz olamaz",
            ));
        }
        let inc = axis_rotation(axis, degrees as f64);
        self.apply_matrix(&idxs, |m| {
            let r = mat_mul(&inc, &m);
            normalize_rows(&r).ok_or_else(|| {
                EditError::new("SCO-E-BAD-MATRIX", "dönüş matrisi tekil (satır normu sıfır)")
            })
        })
    }

    pub fn set_rotation_euler(&mut self, uids: &[u32], euler_deg: [f32; 3]) -> Result<(), EditError> {
        let idxs = self.require_uids(uids)?;
        if !euler_deg.iter().all(|v| v.is_finite()) {
            return Err(EditError::new(
                "SCO-E-NONFINITE",
                "Euler açıları NaN/sonsuz olamaz",
            ));
        }
        let m = euler_zyx_to_matrix(euler_deg[0] as f64, euler_deg[1] as f64, euler_deg[2] as f64);
        let m = normalize_rows(&m)
            .ok_or_else(|| EditError::new("SCO-E-BAD-MATRIX", "dönüş matrisi üretilemedi"))?;
        self.apply_matrix(&idxs, move |_| Ok(m))
    }

    pub fn reset_rotation(&mut self, uids: &[u32]) -> Result<(), EditError> {
        let idxs = self.require_uids(uids)?;
        self.apply_matrix(&idxs, |_| Ok([1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]))
    }

    fn scale_targets(&self, uids: &[u32]) -> Result<Vec<usize>, EditError> {
        if self.version == ScoVersion::V2 {
            return Err(EditError::new(
                "SCO-E-V2-NO-SCALE",
                "v2 dosyasında ölçek alanı yoktur; bu sürümde ölçek yazılamaz",
            ));
        }
        self.require_uids(uids)
    }

    fn scale_into_obj(
        &mut self,
        idx: usize,
        new_scale: [f32; 3],
        allow_existing_negative: bool,
    ) -> Result<(), EditError> {
        let obj = &mut self.objects[idx];
        let old = obj.scale.unwrap_or([1.0, 1.0, 1.0]);
        for i in 0..3 {
            let v = new_scale[i];
            if !v.is_finite() {
                return Err(EditError::new(
                    "SCO-E-SCALE-NONFINITE",
                    format!("nesne #{}: ölçekte NaN/sonsuz değer var", obj.uid),
                ));
            }
            if v.abs() < MIN_SCALE_ABS {
                return Err(EditError::new(
                    "SCO-E-SCALE-ZERO",
                    format!(
                        "nesne #{}: ölçek bileşeni sıfır ya da çok küçük ({:.4}, {:.4}, {:.4})",
                        obj.uid, new_scale[0], new_scale[1], new_scale[2]
                    ),
                ));
            }
            if v < 0.0 && old[i] >= 0.0 {
                return Err(EditError::new(
                    "SCO-E-SCALE-NEGATIVE",
                    "negatif ölçek yazımı oyun kanıtı bekliyor (CHECKUP #4); mevcut negatif ölçekler korunur",
                ));
            }
            if v < 0.0 && !allow_existing_negative {
                return Err(EditError::new(
                    "SCO-E-SCALE-NEGATIVE",
                    "negatif ölçekli nesnenin ölçeği değiştirilemez; oyun kanıtı bekleniyor",
                ));
            }
        }
        obj.scale = Some(new_scale);
        obj.dirty = true;
        Ok(())
    }

    pub fn set_scale(&mut self, uids: &[u32], scale: [f32; 3]) -> Result<(), EditError> {
        let idxs = self.scale_targets(uids)?;
        // Pre-validate all before mutating.
        for &idx in &idxs {
            let obj = &self.objects[idx];
            let old = obj.scale.unwrap_or([1.0, 1.0, 1.0]);
            for i in 0..3 {
                let v = scale[i];
                if !v.is_finite() {
                    return Err(EditError::new("SCO-E-SCALE-NONFINITE", "ölçekte NaN/sonsuz değer var"));
                }
                if v.abs() < MIN_SCALE_ABS {
                    return Err(EditError::new(
                        "SCO-E-SCALE-ZERO",
                        format!(
                            "nesne #{}: ölçek bileşeni sıfır ya da çok küçük ({:.4}, {:.4}, {:.4})",
                            obj.uid, scale[0], scale[1], scale[2]
                        ),
                    ));
                }
                if v < 0.0 && (old[i] >= 0.0 || v != old[i]) {
                    return Err(EditError::new(
                        "SCO-E-SCALE-NEGATIVE",
                        "negatif ölçek yazımı oyun kanıtı bekliyor (CHECKUP #4); mevcut negatif ölçekler korunur",
                    ));
                }
            }
        }
        for &idx in &idxs {
            self.scale_into_obj(idx, scale, true)?;
        }
        Ok(())
    }

    pub fn scale_by(&mut self, uids: &[u32], factor: [f32; 3]) -> Result<(), EditError> {
        let idxs = self.scale_targets(uids)?;
        if !factor.iter().all(|v| v.is_finite()) {
            return Err(EditError::new("SCO-E-NONFINITE", "ölçek çarpanı NaN/sonsuz olamaz"));
        }
        if factor.iter().any(|v| *v <= 0.0) {
            return Err(EditError::new(
                "SCO-E-SCALE-NEGATIVE",
                "ölçek çarpanı pozitif olmalı (negatif/aynalama kapalı)",
            ));
        }
        let mut next = Vec::with_capacity(idxs.len());
        for &idx in &idxs {
            let obj = &self.objects[idx];
            let old = obj.scale.unwrap_or([1.0, 1.0, 1.0]);
            if old.iter().any(|v| *v < 0.0) {
                return Err(EditError::new(
                    "SCO-E-SCALE-NEGATIVE",
                    "negatif ölçekli nesnenin ölçeği çarpılamaz; oyun kanıtı bekleniyor",
                ));
            }
            let mut ns = [0f32; 3];
            for i in 0..3 {
                ns[i] = old[i] * factor[i];
                if !ns[i].is_finite() {
                    return Err(EditError::new("SCO-E-BAD-VALUE", "yeni ölçek sonsuz/NaN oldu"));
                }
                if ns[i].abs() < MIN_SCALE_ABS {
                    return Err(EditError::new(
                        "SCO-E-SCALE-ZERO",
                        "yeni ölçek bileşeni sıfıra çok yakın",
                    ));
                }
            }
            next.push((idx, ns));
        }
        for (idx, ns) in next {
            self.objects[idx].scale = Some(ns);
            self.objects[idx].dirty = true;
        }
        Ok(())
    }

    pub fn reset_scale(&mut self, uids: &[u32]) -> Result<(), EditError> {
        let idxs = self.scale_targets(uids)?;
        for idx in idxs {
            let obj = &mut self.objects[idx];
            obj.scale = Some([1.0, 1.0, 1.0]);
            obj.dirty = true;
        }
        Ok(())
    }

    pub fn add_object(&mut self, spec: &AddObjectSpec) -> Result<u32, EditError> {
        if spec.type_raw > 5 {
            return Err(EditError::new(
                "SCO-E-BAD-TYPE",
                format!("bilinmeyen nesne türü {}; tür 0..=5 olmalı", spec.type_raw),
            ));
        }
        if !spec.pos.iter().all(|v| v.is_finite()) {
            return Err(EditError::new("SCO-E-NONFINITE", "konum NaN/sonsuz olamaz"));
        }
        if !spec.matrix.iter().all(|v| v.is_finite()) {
            return Err(EditError::new("SCO-E-NONFINITE", "dönüş matrisi NaN/sonsuz olamaz"));
        }
        if spec.tag_raw.len() > MAX_TAG_BYTES {
            return Err(EditError::new(
                "SCO-E-TAG-LEN",
                format!("etiket {} bayt; sınır {MAX_TAG_BYTES}", spec.tag_raw.len()),
            ));
        }
        let scale = match self.version {
            ScoVersion::V2 => {
                if let Some(s) = spec.scale {
                    if s != [1.0, 1.0, 1.0] {
                        return Err(EditError::new(
                            "SCO-E-V2-NO-SCALE",
                            "v2 dosyasında ölçek alanı yoktur",
                        ));
                    }
                }
                None
            }
            _ => {
                let s = spec.scale.unwrap_or([1.0, 1.0, 1.0]);
                if !s.iter().all(|v| v.is_finite()) {
                    return Err(EditError::new("SCO-E-SCALE-NONFINITE", "ölçekte NaN/sonsuz değer var"));
                }
                if s.iter().any(|v| v.abs() < MIN_SCALE_ABS) {
                    return Err(EditError::new(
                        "SCO-E-SCALE-ZERO",
                        format!("ölçek bileşeni sıfır ya da çok küçük ({:.4}, {:.4}, {:.4})", s[0], s[1], s[2]),
                    ));
                }
                if s.iter().any(|v| *v < 0.0) {
                    return Err(EditError::new(
                        "SCO-E-SCALE-NEGATIVE",
                        "negatif ölçekli yeni nesne yazılamaz (oyun kanıtı bekleniyor)",
                    ));
                }
                Some(s)
            }
        };
        let unk = match self.file_unk {
            Some(u) => u,
            None if spec.allow_unk_zero => 0,
            None => {
                return Err(EditError::new(
                    "SCO-E-UNK-NO-SAMPLE",
                    "bu dosyada hiç nesne yok; örnek unk değeri yok. İlk nesne eklenirse geçici 0 yazılacak (oyun deneyiyle doğrulanmalı); onay gerekli",
                ));
            }
        };
        let uid = self.next_uid;
        self.next_uid = self.next_uid.checked_add(1).ok_or_else(|| {
            EditError::new("SCO-E-OBJECT-COUNT", "nesne kimliği taştı")
        })?;
        self.objects.push(EditObject {
            uid,
            type_raw: spec.type_raw,
            id: spec.id,
            unk,
            matrix: spec.matrix,
            pos: spec.pos,
            tag_raw: spec.tag_raw.clone(),
            variation_1: spec.variation_1,
            variation_2: spec.variation_2,
            scale,
            raw: None,
            dirty: true,
            is_new: true,
        });
        Ok(uid)
    }

    pub fn delete_objects(&mut self, uids: &[u32]) -> Result<usize, EditError> {
        let idxs = self.require_uids(uids)?;
        let mut sorted = idxs;
        sorted.sort_unstable();
        sorted.dedup();
        let before = self.objects.len();
        for idx in sorted.into_iter().rev() {
            self.objects.remove(idx);
        }
        Ok(before - self.objects.len())
    }

    pub fn duplicate_objects(
        &mut self,
        uids: &[u32],
        offset: [f32; 3],
    ) -> Result<Vec<u32>, EditError> {
        let idxs = self.require_uids(uids)?;
        if !offset.iter().all(|v| v.is_finite()) {
            return Err(EditError::new("SCO-E-NONFINITE", "kopyalama ofseti NaN/sonsuz olamaz"));
        }
        let mut selected: Vec<usize> = idxs;
        selected.sort_unstable();
        // Pre-validate.
        let mut plans = Vec::with_capacity(selected.len());
        for &idx in &selected {
            let obj = &self.objects[idx];
            if obj.has_negative_scale() {
                return Err(EditError::new(
                    "SCO-E-SCALE-NEGATIVE",
                    format!(
                        "nesne #{}: negatif ölçekli nesne kopyalanamaz (yeni negatif ölçek yazımı kapalı)",
                        obj.uid
                    ),
                ));
            }
            let mut pos = obj.pos;
            for i in 0..3 {
                if offset[i] != 0.0 {
                    pos[i] += offset[i];
                }
            }
            if !pos.iter().all(|v| v.is_finite()) {
                return Err(EditError::new("SCO-E-NONFINITE", "kopya konumu NaN/sonsuz oldu"));
            }
            plans.push((obj.clone(), pos));
        }
        let unk_default = self.file_unk;
        let mut new_uids = Vec::with_capacity(plans.len());
        for (src, pos) in plans {
            let uid = self.next_uid;
            self.next_uid = self.next_uid.checked_add(1).ok_or_else(|| {
                EditError::new("SCO-E-OBJECT-COUNT", "nesne kimliği taştı")
            })?;
            let mut copy = src;
            copy.uid = uid;
            copy.pos = pos;
            copy.unk = unk_default.unwrap_or(copy.unk);
            copy.raw = None;
            copy.is_new = true;
            copy.dirty = true;
            self.objects.push(copy);
            new_uids.push(uid);
        }
        Ok(new_uids)
    }

    /// Deterministic randomization (splitmix64): random Z-axis (yaw) rotation
    /// and/or uniform scale multiplier. Same seed + same selection + same
    /// ranges give the same result; nothing random is stored in the file.
    pub fn randomize(
        &mut self,
        uids: &[u32],
        rotation_deg: Option<[f32; 2]>,
        scale_range: Option<[f32; 2]>,
        seed: u64,
    ) -> Result<(), EditError> {
        let idxs = self.require_uids(uids)?;
        if let Some([lo, hi]) = rotation_deg {
            if !lo.is_finite() || !hi.is_finite() || lo > hi {
                return Err(EditError::new(
                    "SCO-E-BAD-RANGE",
                    "rastgele dönüş aralığı geçersiz (min <= max, sonlu olmalı)",
                ));
            }
        }
        if let Some([lo, hi]) = scale_range {
            if self.version == ScoVersion::V2 {
                return Err(EditError::new(
                    "SCO-E-V2-NO-SCALE",
                    "v2 dosyasında ölçek alanı yoktur; rastgele ölçek uygulanamaz",
                ));
            }
            if !lo.is_finite() || !hi.is_finite() || lo <= 0.0 || lo > hi {
                return Err(EditError::new(
                    "SCO-E-BAD-RANGE",
                    "rastgele ölçek aralığı geçersiz (0 < min <= max, sonlu olmalı)",
                ));
            }
        }
        if rotation_deg.is_none() && scale_range.is_none() {
            return Err(EditError::new(
                "SCO-E-BAD-OP",
                "rastgeleleştirme için dönüş ya da ölçek aralığı gerekli",
            ));
        }
        let mut sorted = idxs;
        sorted.sort_unstable();
        let mut rng = SplitMix64::new(seed);
        let mut plans = Vec::with_capacity(sorted.len());
        for &idx in &sorted {
            let obj = &self.objects[idx];
            let mut matrix = obj.matrix;
            if let Some([lo, hi]) = rotation_deg {
                let angle = lo as f64 + rng.next_f64() * (hi as f64 - lo as f64);
                let inc = axis_rotation(RotationAxis::Z, angle);
                let r = mat_mul(&inc, &matrix);
                matrix = normalize_rows(&r).ok_or_else(|| {
                    EditError::new("SCO-E-BAD-MATRIX", "dönüş matrisi tekil (satır normu sıfır)")
                })?;
            }
            let mut scale = obj.scale;
            if let Some([lo, hi]) = scale_range {
                if obj.has_negative_scale() {
                    return Err(EditError::new(
                        "SCO-E-SCALE-NEGATIVE",
                        format!(
                            "nesne #{}: negatif ölçekli nesnede rastgele ölçek kapalı (oyun kanıtı bekleniyor)",
                            obj.uid
                        ),
                    ));
                }
                let factor = lo as f64 + rng.next_f64() * (hi as f64 - lo as f64);
                let old = obj.scale.unwrap_or([1.0, 1.0, 1.0]);
                let mut ns = [0f32; 3];
                for i in 0..3 {
                    ns[i] = (old[i] as f64 * factor) as f32;
                    if !ns[i].is_finite() || ns[i].abs() < MIN_SCALE_ABS {
                        return Err(EditError::new(
                            "SCO-E-SCALE-ZERO",
                            "rastgele ölçek geçersiz değer üretti",
                        ));
                    }
                }
                scale = Some(ns);
            }
            plans.push((idx, matrix, scale));
        }
        for (idx, matrix, scale) in plans {
            let obj = &mut self.objects[idx];
            obj.matrix = matrix;
            if let Some(s) = scale {
                obj.scale = Some(s);
            }
            obj.dirty = true;
        }
        Ok(())
    }

    /// Snaps objects to the elevation layer (`ground_spec_no = -7793`) via
    /// bilinear sampling at clamped grid coordinates. Grid origin/orientation
    /// is a preview assumption (same as `SceneViewport`), pending game proof.
    pub fn snap_to_ground(&mut self, uids: &[u32], z_offset: f32) -> Result<(), EditError> {
        let idxs = self.require_uids(uids)?;
        if !z_offset.is_finite() {
            return Err(EditError::new("SCO-E-NONFINITE", "z ofseti NaN/sonsuz olamaz"));
        }
        let grid = self.elevation.as_ref().ok_or_else(|| {
            EditError::new(
                "SCO-E-NO-ELEVATION",
                "bu sahnede yükseklik katmanı yok; yüzeye oturtma yapılamaz",
            )
        })?;
        let w = grid.width as usize;
        let h = grid.height as usize;
        if w < 2 || h < 2 || grid.cells.len() < w * h {
            return Err(EditError::new(
                "SCO-E-NO-ELEVATION",
                "yükseklik ızgarası örnekleme için yetersiz",
            ));
        }
        let sample = |x: f32, y: f32| -> f32 {
            let gx = if x.is_finite() { x } else { 0.0 }.clamp(0.0, (w - 1) as f32);
            let gy = if y.is_finite() { y } else { 0.0 }.clamp(0.0, (h - 1) as f32);
            let x0 = (gx.floor() as usize).min(w - 2);
            let y0 = (gy.floor() as usize).min(h - 2);
            let tx = gx - x0 as f32;
            let ty = gy - y0 as f32;
            let c00 = grid.cells[y0 * w + x0];
            let c10 = grid.cells[y0 * w + x0 + 1];
            let c01 = grid.cells[(y0 + 1) * w + x0];
            let c11 = grid.cells[(y0 + 1) * w + x0 + 1];
            let a = c00 + (c10 - c00) * tx;
            let b = c01 + (c11 - c01) * tx;
            a + (b - a) * ty
        };
        let mut results = Vec::with_capacity(idxs.len());
        for &idx in &idxs {
            let obj = &self.objects[idx];
            let z = sample(obj.pos[0], obj.pos[1]);
            if !z.is_finite() {
                return Err(EditError::new(
                    "SCO-E-NONFINITE",
                    "yükseklik örneklemesi sonlu değil",
                ));
            }
            let mut pos = obj.pos;
            pos[2] = z + z_offset;
            if !pos[2].is_finite() {
                return Err(EditError::new("SCO-E-NONFINITE", "yeni z konumu sonsuz/NaN"));
            }
            results.push((idx, pos));
        }
        for (idx, pos) in results {
            self.objects[idx].pos = pos;
            self.objects[idx].dirty = true;
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Transform helpers (single convention, mirrored in studio scene/transform.ts)
// ---------------------------------------------------------------------------

fn layer_cells_equal(a: &LayerCells, b: &LayerCells) -> bool {
    match (a, b) {
        (LayerCells::U8(x), LayerCells::U8(y)) => x == y,
        (LayerCells::F32(x), LayerCells::F32(y)) => {
            x.len() == y.len()
                && x.iter()
                    .zip(y.iter())
                    .all(|(p, q)| p.to_bits() == q.to_bits())
        }
        (LayerCells::U32(x), LayerCells::U32(y)) => x == y,
        _ => false,
    }
}

fn mat_mul(a: &[f32; 9], b: &[f32; 9]) -> [f32; 9] {
    let mut c = [0f32; 9];
    for i in 0..3 {
        for j in 0..3 {
            let mut s = 0f64;
            for k in 0..3 {
                s += a[i * 3 + k] as f64 * b[k * 3 + j] as f64;
            }
            c[i * 3 + j] = s as f32;
        }
    }
    c
}

fn normalize_rows(m: &[f32; 9]) -> Option<[f32; 9]> {
    if !m.iter().all(|v| v.is_finite()) {
        return None;
    }
    let mut out = [0f32; 9];
    for r in 0..3 {
        let a = m[r * 3] as f64;
        let b = m[r * 3 + 1] as f64;
        let c = m[r * 3 + 2] as f64;
        let n = (a * a + b * b + c * c).sqrt();
        if n < 1e-9 || !n.is_finite() {
            return None;
        }
        out[r * 3] = (a / n) as f32;
        out[r * 3 + 1] = (b / n) as f32;
        out[r * 3 + 2] = (c / n) as f32;
    }
    Some(out)
}

pub fn axis_rotation(axis: RotationAxis, degrees: f64) -> [f32; 9] {
    let rad = degrees.to_radians();
    let (s, c) = (rad.sin(), rad.cos());
    match axis {
        RotationAxis::X => [
            1.0, 0.0, 0.0,
            0.0, c as f32, (-s) as f32,
            0.0, s as f32, c as f32,
        ],
        RotationAxis::Y => [
            c as f32, 0.0, s as f32,
            0.0, 1.0, 0.0,
            (-s) as f32, 0.0, c as f32,
        ],
        RotationAxis::Z => [
            c as f32, (-s) as f32, 0.0,
            s as f32, c as f32, 0.0,
            0.0, 0.0, 1.0,
        ],
    }
}

/// Row-major `R = Rz(rz) * Ry(ry) * Rx(rx)` (degrees), computed in f64.
pub fn euler_zyx_to_matrix(rx_deg: f64, ry_deg: f64, rz_deg: f64) -> [f32; 9] {
    let rx = rx_deg.to_radians();
    let ry = ry_deg.to_radians();
    let rz = rz_deg.to_radians();
    let (sx, cx) = (rx.sin(), rx.cos());
    let (sy, cy) = (ry.sin(), ry.cos());
    let (sz, cz) = (rz.sin(), rz.cos());
    [
        (cz * cy) as f32,
        (cz * sy * sx - sz * cx) as f32,
        (cz * sy * cx + sz * sx) as f32,
        (sz * cy) as f32,
        (sz * sy * sx + cz * cx) as f32,
        (sz * sy * cx - cz * sx) as f32,
        (-sy) as f32,
        (cy * sx) as f32,
        (cy * cx) as f32,
    ]
}

/// Inverse of `euler_zyx_to_matrix`; returns `(degrees, gimbal_lock)`.
pub fn matrix_to_euler_zyx(m: &[f32; 9]) -> ([f32; 3], bool) {
    let r20 = (m[6] as f64).clamp(-1.0, 1.0);
    let sy = -r20;
    let gimbal = sy.abs() > 0.99999;
    let ry = sy.asin();
    let (rx, rz) = if gimbal {
        (0.0, (-(m[1] as f64)).atan2(m[4] as f64))
    } else {
        (
            (m[7] as f64).atan2(m[8] as f64),
            (m[3] as f64).atan2(m[0] as f64),
        )
    };
    (
        [rx.to_degrees() as f32, ry.to_degrees() as f32, rz.to_degrees() as f32],
        gimbal,
    )
}

/// Deterministic splitmix64 PRNG used for seeded randomization.
pub struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    pub fn new(seed: u64) -> Self {
        SplitMix64 { state: seed }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in `[0, 1)` with 53 bits of precision.
    pub fn next_f64(&mut self) -> f64 {
        ((self.next_u64() >> 11) as f64) / ((1u64 << 53) as f64)
    }
}
