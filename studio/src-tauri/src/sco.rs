//! Scene Atelier Tauri bridge: `.sco` index, open/preview, diagnosis, the
//! "Oyunda Dene (Edit Mode)" probe, and (S19b) the editable object session,
//! semantic ops, undo/redo, validation, backups, atomic save, restore,
//! import and Edit Mode adopt.
//!
//! Parsing/writing lives in the std-only `uw_sco` crate; this module owns path
//! guards, bounded reads, the document cache, history/backup and DTO
//! conversion. Object edits only touch `mission_objects`; AI mesh and terrain
//! bytes stay raw, v0 is read-only, and the version is never upgraded.
//! Contract: `SAHNE_ATOLYESI.md` §6.4–§6.11.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine as _;
use serde::{Deserialize, Serialize};
use uw_sco::{
    decode_png_gray, decode_terrain_code, diagnose_ai, encode_terrain_code, heightmap_to_elevation,
    obj_matches_ai_topology, obj_topology_diff, parse_ai_obj, parse_heightmap_meta, parse_sco,
    sha256_hex, AddObjectSpec, AiDiagnostics, Detect, DocSnapshot, EditDoc, EditError,
    EditObject, FieldPatch, Finding, LayerCells, LayerKind, MissionObject, RotationAxis, ScoFile,
    Severity, TerrainBrushMode, TerrainCodeFields, TerrainFillMode, TerrainFillSpec,
    TerrainStrokeSpec, TypeCounts, AI_TOPOLOGY_GATE_REASON_TR, MAX_AI_OBJ_BYTES, MAX_SCO_BYTES,
};

/// Narrow scene scan limits (independent of `list_files` caps; hitting them
/// sets `truncated` so the UI can say the list is partial).
const MAX_INDEX_SCO: usize = 2000;
const MAX_INDEX_DEPTH: usize = 16;
const MAX_OPEN_DOCS: usize = 4;
const MAX_DOC_BYTES: u64 = 512 * 1024 * 1024;
/// Per-document history bounds (approved S19 rule: 128 steps / 128 MB).
pub(crate) const MAX_HISTORY_STEPS: usize = 128;
pub(crate) const MAX_HISTORY_BYTES: usize = 128 * 1024 * 1024;
/// Shared backup rule: `.uw-studio/backups/<tool>/` + `manifest.json`,
/// last 20 backups per original file.
const BACKUP_TOOL_SCENES: &str = "scenes";
const BACKUP_MANIFEST: &str = "manifest.json";
const MAX_BACKUPS_PER_FILE: usize = 20;
/// Preview grids above this many cells stay metadata-only (keeps JSON bounded).
const MAX_PREVIEW_CELLS: u64 = 8_000_000;

const SKIP_SCAN_DIRS: &[&str] = &[
    ".git",
    "target",
    "node_modules",
    ".evrim",
    ".uw-studio",
    "Module_system 1.171",
    "SceneObj",
];

// ---------------------------------------------------------------------------
// DTOs (camelCase serde)
// ---------------------------------------------------------------------------

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SceneFindingOut {
    pub(crate) code: String,
    pub(crate) severity: String,
    pub(crate) message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) object_index: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) layer_spec: Option<i32>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SceneScoEntryOut {
    pub(crate) rel_path: String,
    pub(crate) file_name: String,
    pub(crate) size: u64,
    pub(crate) detect: String,
    pub(crate) version: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) sha256: Option<String>,
    pub(crate) object_count: usize,
    pub(crate) ai_vertices: usize,
    pub(crate) ai_edges: usize,
    pub(crate) ai_faces: usize,
    pub(crate) terrain_layers: usize,
    pub(crate) terrain_width: Option<u32>,
    pub(crate) terrain_height: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) owner_scene_id: Option<String>,
    pub(crate) orphan: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) error: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SceneIndexEntryOut {
    pub(crate) scene_id: String,
    pub(crate) record_file: String,
    pub(crate) record_line: u64,
    pub(crate) record_mode: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) record_like: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) record_error: Option<String>,
    pub(crate) has_source: bool,
    pub(crate) source_rel: String,
    /// `"ok"` | `"missing_file"` | `"override_missing"`
    pub(crate) status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) mesh_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) terrain_code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) sco: Option<SceneScoEntryOut>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SceneIndexOut {
    pub(crate) root: String,
    pub(crate) scenes: Vec<SceneIndexEntryOut>,
    pub(crate) orphan_scos: Vec<SceneScoEntryOut>,
    pub(crate) missing_files: Vec<String>,
    pub(crate) truncated: bool,
    pub(crate) scan_errors: Vec<String>,
    pub(crate) scanned_sco_files: usize,
    pub(crate) scan_limit: usize,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SceneObjectOut {
    /// Session-stable object id (never written to the file).
    pub(crate) index: u32,
    /// 0-based file order (display only; shifts after delete/add).
    pub(crate) order: u32,
    pub(crate) type_raw: u32,
    pub(crate) type_key: String,
    pub(crate) id: u32,
    pub(crate) unk_hex: String,
    pub(crate) matrix: [f32; 9],
    pub(crate) pos: [f32; 3],
    pub(crate) tag: String,
    pub(crate) tag_hex: String,
    pub(crate) variation1: u32,
    pub(crate) variation2: Option<u32>,
    pub(crate) scale: Option<[f32; 3]>,
    pub(crate) negative_scale: bool,
    pub(crate) scale_zero: bool,
    pub(crate) has_tag: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SceneTypeCountsOut {
    pub(crate) prop: u32,
    pub(crate) entry: u32,
    pub(crate) item: u32,
    pub(crate) unused: u32,
    pub(crate) plant: u32,
    pub(crate) passage: u32,
    pub(crate) unknown: u32,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SceneAiSummaryOut {
    pub(crate) present: bool,
    pub(crate) vertices: usize,
    pub(crate) edges: usize,
    pub(crate) faces: usize,
    pub(crate) encoding: String,
    pub(crate) face_count_minus_one: usize,
    pub(crate) has_more_faces: usize,
    pub(crate) empty: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SceneTerrainLayerSummaryOut {
    pub(crate) spec_no: i32,
    pub(crate) name: String,
    pub(crate) enabled: u32,
    pub(crate) kind: String,
    pub(crate) cell_count: u64,
    pub(crate) rle_blocks: u32,
    pub(crate) has_cells: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SceneTerrainSummaryOut {
    pub(crate) present: bool,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) layer_count: usize,
    pub(crate) opaque: bool,
    pub(crate) layers: Vec<SceneTerrainLayerSummaryOut>,
    pub(crate) has_elevation: bool,
    pub(crate) has_color: bool,
    pub(crate) texture_layers: usize,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SceneSummaryOut {
    pub(crate) object_count: usize,
    pub(crate) type_counts: SceneTypeCountsOut,
    pub(crate) negative_scale_count: u32,
    pub(crate) non_unit_scale_count: u32,
    pub(crate) ai: SceneAiSummaryOut,
    pub(crate) terrain: SceneTerrainSummaryOut,
    pub(crate) tail_bytes: usize,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SceneCapabilitiesOut {
    pub(crate) edit_objects: bool,
    pub(crate) edit_ai_vertices: bool,
    pub(crate) edit_ai_topology: bool,
    pub(crate) edit_terrain_texture: bool,
    pub(crate) edit_terrain_color: bool,
    pub(crate) edit_terrain_elevation: bool,
    pub(crate) save: bool,
    /// Always present while color painting is gated (CHECKUP #5); shown as
    /// the disabled reason on the color brush controls.
    pub(crate) edit_terrain_color_reason: Option<String>,
    /// S19d: why AI topology stays disabled (CHECKUP #11 gate).
    pub(crate) edit_ai_topology_reason: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SceneAiDiagnosticsOut {
    pub(crate) vertices: usize,
    pub(crate) edges: usize,
    pub(crate) faces: usize,
    pub(crate) encoding: String,
    pub(crate) boundary_edges: u32,
    pub(crate) non_manifold_edges: u32,
    pub(crate) face_count_minus_one: u32,
    pub(crate) has_more_faces: u32,
    pub(crate) non_tri_quad_faces: u32,
    pub(crate) zero_area_faces: u32,
    pub(crate) duplicate_vertices: u32,
    pub(crate) components: u32,
    pub(crate) nonfinite_vertices: u32,
    pub(crate) out_of_range_refs: u32,
    pub(crate) below_ground_vertices: u32,
    pub(crate) topology_data_eligible: bool,
    pub(crate) topology_gate_reason: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SceneAiInfoOut {
    pub(crate) present: bool,
    pub(crate) empty: bool,
    pub(crate) encoding: String,
    /// Current vertex coordinates (session state, including pending moves).
    pub(crate) vertices: Vec<[f32; 3]>,
    pub(crate) diagnostics: Option<SceneAiDiagnosticsOut>,
    pub(crate) topology_gate_reason: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SceneTextFileOut {
    pub(crate) text: String,
    pub(crate) bytes: usize,
    pub(crate) sha256: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) wrote_path: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SceneAiObjImportOut {
    pub(crate) applied: bool,
    pub(crate) changed: u32,
    pub(crate) ignored_records: usize,
    pub(crate) vertices: usize,
    pub(crate) faces: usize,
    pub(crate) topology_matches: bool,
    pub(crate) message: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SceneHeightmapExportOut {
    pub(crate) png_b64: String,
    pub(crate) meta_json: String,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) min_height: f32,
    pub(crate) max_height: f32,
    pub(crate) png_bytes: usize,
    pub(crate) png_sha256: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) wrote_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) wrote_meta_path: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SceneHeightmapImportOut {
    pub(crate) applied: bool,
    pub(crate) changed: u32,
    pub(crate) clipped: u32,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) min_height: f32,
    pub(crate) max_height: f32,
    pub(crate) cells: usize,
    pub(crate) message: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SceneOpenOut {
    pub(crate) doc_id: String,
    pub(crate) writable: bool,
    pub(crate) reason: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) detect_reason: Option<String>,
    pub(crate) detect: String,
    pub(crate) version: Option<u32>,
    pub(crate) rel_path: String,
    pub(crate) file_name: String,
    pub(crate) size: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) sha256: Option<String>,
    pub(crate) summary: SceneSummaryOut,
    pub(crate) objects: Vec<SceneObjectOut>,
    pub(crate) findings: Vec<SceneFindingOut>,
    pub(crate) capabilities: SceneCapabilitiesOut,
    pub(crate) ai: SceneAiInfoOut,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ScenePreviewObjectOut {
    pub(crate) index: u32,
    pub(crate) type_raw: u32,
    pub(crate) id: u32,
    pub(crate) tag: String,
    pub(crate) pos: [f32; 3],
    pub(crate) matrix: [f32; 9],
    pub(crate) scale: [f32; 3],
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ScenePreviewAiOut {
    /// Base64 little-endian `f32` triples `[x, y, z]` per vertex.
    pub(crate) vertices_b64: String,
    /// Valid edge endpoint pairs (only edges whose endpoints exist).
    pub(crate) edges: Vec<[u32; 2]>,
    /// Valid face corner loops as vertex indices (3 or 4 corners observed).
    pub(crate) faces: Vec<Vec<u32>>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ScenePreviewTerrainLayerOut {
    pub(crate) spec_no: i32,
    pub(crate) name: String,
    pub(crate) enabled: u32,
    pub(crate) kind: String,
    /// Base64 little-endian cells (`u8`, `f32`, or `u32`); absent when disabled,
    /// opaque, or above the preview budget.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) cells_b64: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ScenePreviewTerrainOut {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) layers: Vec<ScenePreviewTerrainLayerOut>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ScenePreviewBoundsOut {
    pub(crate) min: [f32; 3],
    pub(crate) max: [f32; 3],
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ScenePreviewOut {
    pub(crate) doc_id: String,
    pub(crate) version: Option<u32>,
    pub(crate) objects: Vec<ScenePreviewObjectOut>,
    pub(crate) ai: Option<ScenePreviewAiOut>,
    pub(crate) terrain: Option<ScenePreviewTerrainOut>,
    pub(crate) bounds: Option<ScenePreviewBoundsOut>,
    pub(crate) preview_limited: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) limit_reason: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SceneEditModeProbeOut {
    pub(crate) scene_id: String,
    pub(crate) source_rel: String,
    pub(crate) source_exists: bool,
    pub(crate) source_size: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) source_sha256: Option<String>,
    pub(crate) source_version: Option<u32>,
    pub(crate) exe_path: String,
    pub(crate) exe_found: bool,
    pub(crate) module_name: String,
    pub(crate) module_dir: String,
    pub(crate) module_dir_found: bool,
    pub(crate) module_ini_found: bool,
    pub(crate) installed_path: String,
    pub(crate) installed_exists: bool,
    pub(crate) installed_size: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) installed_sha256: Option<String>,
    pub(crate) installed_version: Option<u32>,
    /// True when the installed copy differs from the project source (or the
    /// source is missing while the installed file exists).
    pub(crate) changed: bool,
}

// ---------------------------------------------------------------------------
// S19b edit DTOs (session state, semantic ops, save/backup/import)
// ---------------------------------------------------------------------------

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SceneStateOut {
    pub(crate) doc_id: String,
    pub(crate) writable: bool,
    pub(crate) reason: String,
    pub(crate) detect: String,
    pub(crate) version: Option<u32>,
    pub(crate) rel_path: String,
    pub(crate) size: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) base_sha256: Option<String>,
    pub(crate) dirty: bool,
    pub(crate) can_undo: bool,
    pub(crate) can_redo: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) undo_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) redo_label: Option<String>,
    pub(crate) summary: SceneSummaryOut,
    pub(crate) objects: Vec<SceneObjectOut>,
    pub(crate) findings: Vec<SceneFindingOut>,
    pub(crate) capabilities: SceneCapabilitiesOut,
    pub(crate) ai: SceneAiInfoOut,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SceneApplyOut {
    pub(crate) state: SceneStateOut,
    /// Uids created by this operation (add/duplicate), for selection.
    pub(crate) added: Vec<u32>,
    pub(crate) redo_cleared: bool,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SceneFieldPatchIn {
    #[serde(default)]
    pub(crate) type_raw: Option<u32>,
    #[serde(default)]
    pub(crate) id: Option<u32>,
    #[serde(default)]
    pub(crate) tag: Option<String>,
    #[serde(default)]
    pub(crate) variation1: Option<u32>,
    #[serde(default)]
    pub(crate) variation2: Option<u32>,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SceneAddItemIn {
    pub(crate) type_raw: u32,
    pub(crate) id: u32,
    pub(crate) pos: [f32; 3],
    #[serde(default)]
    pub(crate) matrix: Option<[f32; 9]>,
    #[serde(default)]
    pub(crate) tag: String,
    #[serde(default)]
    pub(crate) variation1: u32,
    #[serde(default)]
    pub(crate) variation2: u32,
    #[serde(default)]
    pub(crate) scale: Option<[f32; 3]>,
    #[serde(default)]
    pub(crate) allow_unk_zero: bool,
}

#[derive(Clone, Debug)]
pub(crate) enum SceneOpIn {
    SetFields {
        ids: Vec<u32>,
        fields: SceneFieldPatchIn,
    },
    SetPosition {
        ids: Vec<u32>,
        pos: Option<[f32; 3]>,
        delta: Option<[f32; 3]>,
    },
    Rotate {
        ids: Vec<u32>,
        axis: String,
        degrees: f32,
    },
    SetRotationEuler {
        ids: Vec<u32>,
        euler: [f32; 3],
    },
    ResetRotation {
        ids: Vec<u32>,
    },
    Scale {
        ids: Vec<u32>,
        scale: [f32; 3],
    },
    ScaleBy {
        ids: Vec<u32>,
        factor: [f32; 3],
    },
    ResetScale {
        ids: Vec<u32>,
    },
    AddObjects {
        items: Vec<SceneAddItemIn>,
    },
    DeleteObjects {
        ids: Vec<u32>,
    },
    DuplicateObjects {
        ids: Vec<u32>,
        offset: [f32; 3],
    },
    Randomize {
        ids: Vec<u32>,
        rotation_deg: Option<[f32; 2]>,
        scale_range: Option<[f32; 2]>,
        seed: u64,
    },
    SnapToGround {
        ids: Vec<u32>,
        z_offset: Option<f32>,
    },
    TerrainStroke {
        layer_spec: i32,
        mode: TerrainBrushMode,
        samples: Vec<[f32; 2]>,
        radius: f32,
        weight: f32,
        hardness: f32,
        strength: Option<f32>,
        target_level: Option<f32>,
        color: Option<u32>,
    },
    TerrainFill {
        layer_spec: i32,
        mode: TerrainFillMode,
        value: f32,
        color: Option<u32>,
    },
    AiMoveVertices {
        ids: Vec<u32>,
        delta: Option<[f32; 3]>,
        positions: Option<Vec<[f32; 3]>>,
    },
    AiTopology {
        op: String,
    },
    TerrainOffset {
        delta: f32,
    },
}

/// Flat wire shape for `scene_apply` (camelCase JSON, `kind` discriminator).
/// A flat struct keeps array payloads plain JSON arrays and is independent of
/// serde's internally-tagged buffering quirks.
#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SceneOpInWire {
    pub(crate) kind: String,
    #[serde(default)]
    pub(crate) ids: Vec<u32>,
    #[serde(default)]
    pub(crate) fields: Option<SceneFieldPatchIn>,
    #[serde(default)]
    pub(crate) pos: Option<[f32; 3]>,
    #[serde(default)]
    pub(crate) delta: Option<[f32; 3]>,
    #[serde(default)]
    pub(crate) axis: Option<String>,
    #[serde(default)]
    pub(crate) degrees: Option<f32>,
    #[serde(default)]
    pub(crate) euler: Option<[f32; 3]>,
    #[serde(default)]
    pub(crate) scale: Option<[f32; 3]>,
    #[serde(default)]
    pub(crate) factor: Option<[f32; 3]>,
    #[serde(default)]
    pub(crate) items: Option<Vec<SceneAddItemIn>>,
    #[serde(default)]
    pub(crate) offset: Option<[f32; 3]>,
    #[serde(default)]
    pub(crate) rotation_deg: Option<[f32; 2]>,
    #[serde(default)]
    pub(crate) scale_range: Option<[f32; 2]>,
    #[serde(default)]
    pub(crate) seed: Option<u64>,
    #[serde(default)]
    pub(crate) z_offset: Option<f32>,
    #[serde(default)]
    pub(crate) layer_spec: Option<i32>,
    #[serde(default)]
    pub(crate) mode: Option<String>,
    #[serde(default)]
    pub(crate) samples: Option<Vec<[f32; 2]>>,
    #[serde(default)]
    pub(crate) radius: Option<f32>,
    #[serde(default)]
    pub(crate) weight: Option<f32>,
    #[serde(default)]
    pub(crate) hardness: Option<f32>,
    #[serde(default)]
    pub(crate) strength: Option<f32>,
    #[serde(default)]
    pub(crate) target_level: Option<f32>,
    #[serde(default)]
    pub(crate) value: Option<f32>,
    #[serde(default)]
    pub(crate) color: Option<u32>,
    #[serde(default)]
    pub(crate) positions: Option<Vec<[f32; 3]>>,
    #[serde(default)]
    pub(crate) topology_op: Option<String>,
    #[serde(default)]
    pub(crate) amount: Option<f32>,
}

impl SceneOpInWire {
    pub(crate) fn into_op(self) -> Result<SceneOpIn, String> {
        let bad = |what: &str| format!("SCO-E-BAD-OP: {what} eksik ya da geçersiz");
        Ok(match self.kind.as_str() {
            "setFields" => SceneOpIn::SetFields {
                ids: self.ids,
                fields: self.fields.unwrap_or_default(),
            },
            "setPosition" => SceneOpIn::SetPosition {
                ids: self.ids,
                pos: self.pos,
                delta: self.delta,
            },
            "rotate" => SceneOpIn::Rotate {
                ids: self.ids,
                axis: self.axis.ok_or_else(|| bad("axis"))?,
                degrees: self.degrees.ok_or_else(|| bad("degrees"))?,
            },
            "setRotationEuler" => SceneOpIn::SetRotationEuler {
                ids: self.ids,
                euler: self.euler.ok_or_else(|| bad("euler"))?,
            },
            "resetRotation" => SceneOpIn::ResetRotation { ids: self.ids },
            "scale" => SceneOpIn::Scale {
                ids: self.ids,
                scale: self.scale.ok_or_else(|| bad("scale"))?,
            },
            "scaleBy" => SceneOpIn::ScaleBy {
                ids: self.ids,
                factor: self.factor.ok_or_else(|| bad("factor"))?,
            },
            "resetScale" => SceneOpIn::ResetScale { ids: self.ids },
            "addObjects" => SceneOpIn::AddObjects {
                items: self.items.ok_or_else(|| bad("items"))?,
            },
            "deleteObjects" => SceneOpIn::DeleteObjects { ids: self.ids },
            "duplicateObjects" => SceneOpIn::DuplicateObjects {
                ids: self.ids,
                offset: self.offset.unwrap_or([0.5, 0.5, 0.0]),
            },
            "randomize" => SceneOpIn::Randomize {
                ids: self.ids,
                rotation_deg: self.rotation_deg,
                scale_range: self.scale_range,
                seed: self.seed.ok_or_else(|| bad("seed"))?,
            },
            "snapToGround" => SceneOpIn::SnapToGround {
                ids: self.ids,
                z_offset: self.z_offset,
            },
            "terrainStroke" => {
                let mode_raw = self.mode.ok_or_else(|| bad("mode"))?;
                let mode = TerrainBrushMode::parse(&mode_raw)
                    .ok_or_else(|| bad("mode (raise/lower/smooth/level/paint/erase/color)"))?;
                SceneOpIn::TerrainStroke {
                    layer_spec: self.layer_spec.ok_or_else(|| bad("layerSpec"))?,
                    mode,
                    samples: self.samples.ok_or_else(|| bad("samples"))?,
                    radius: self.radius.ok_or_else(|| bad("radius"))?,
                    weight: self.weight.ok_or_else(|| bad("weight"))?,
                    hardness: self.hardness.ok_or_else(|| bad("hardness"))?,
                    strength: self.strength,
                    target_level: self.target_level,
                    color: self.color,
                }
            }
            "terrainFill" => {
                let mode_raw = self.mode.ok_or_else(|| bad("mode"))?;
                let mode = TerrainFillMode::parse(&mode_raw)
                    .ok_or_else(|| bad("mode (paint/erase/level/color)"))?;
                SceneOpIn::TerrainFill {
                    layer_spec: self.layer_spec.ok_or_else(|| bad("layerSpec"))?,
                    mode,
                    value: self.value.unwrap_or(0.0),
                    color: self.color,
                }
            }
            "aiMoveVertices" => {
                if self.delta.is_none() && self.positions.is_none() {
                    return Err(bad("delta ya da positions"));
                }
                SceneOpIn::AiMoveVertices {
                    ids: self.ids,
                    delta: self.delta,
                    positions: self.positions,
                }
            }
            "aiTopology" => SceneOpIn::AiTopology {
                op: self
                    .topology_op
                    .or(self.mode)
                    .unwrap_or_else(|| "unknown".to_string()),
            },
            "terrainOffset" => SceneOpIn::TerrainOffset {
                delta: self.amount.ok_or_else(|| bad("amount"))?,
            },
            other => {
                return Err(format!(
                    "SCO-E-BAD-OP: bilinmeyen işlem türü '{other}'"
                ))
            }
        })
    }
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SceneSaveOut {
    pub(crate) ok: bool,
    pub(crate) bytes_written: usize,
    pub(crate) sha256: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) backup_id: Option<String>,
    pub(crate) findings: Vec<SceneFindingOut>,
    pub(crate) warnings: usize,
    pub(crate) errors: usize,
    pub(crate) saved_at: String,
    pub(crate) state: SceneStateOut,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SceneBackupEntryOut {
    pub(crate) id: String,
    pub(crate) created_at: String,
    pub(crate) sha256: String,
    pub(crate) bytes: usize,
    pub(crate) reason: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) version: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) object_count: Option<usize>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SceneBackupListOut {
    pub(crate) scene_id: String,
    pub(crate) rel_dir: String,
    pub(crate) entries: Vec<SceneBackupEntryOut>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SceneRestoreOut {
    pub(crate) ok: bool,
    pub(crate) sha256: String,
    pub(crate) bytes_written: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) pre_restore_backup_id: Option<String>,
    pub(crate) version: Option<u32>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SceneImportOut {
    pub(crate) target_rel: String,
    pub(crate) sha256: String,
    pub(crate) bytes_written: usize,
    pub(crate) version: Option<u32>,
    pub(crate) object_count: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) backup_id: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SceneAdoptDiffOut {
    pub(crate) objects_from: usize,
    pub(crate) objects_to: usize,
    pub(crate) version_from: Option<u32>,
    pub(crate) version_to: Option<u32>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SceneAdoptOut {
    pub(crate) imported: bool,
    pub(crate) sha256: String,
    pub(crate) bytes_written: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) backup_id: Option<String>,
    pub(crate) version: Option<u32>,
    pub(crate) object_count: usize,
    pub(crate) diff: SceneAdoptDiffOut,
}

// ---------------------------------------------------------------------------
// S19c terrain_code key DTOs (P1-C1)
// ---------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TerrainCodeFieldsDto {
    #[serde(rename = "seed1")]
    pub(crate) seed_1: u32,
    #[serde(rename = "seed2")]
    pub(crate) seed_2: u32,
    #[serde(rename = "deepWater")]
    pub(crate) deep_water: u32,
    #[serde(rename = "seed3")]
    pub(crate) seed_3: u32,
    #[serde(rename = "sizeX")]
    pub(crate) size_x: u32,
    #[serde(rename = "sizeY")]
    pub(crate) size_y: u32,
    #[serde(rename = "shadeOccluded")]
    pub(crate) shade_occluded: u32,
    #[serde(rename = "placeRiver")]
    pub(crate) place_river: u32,
    pub(crate) valley: u32,
    #[serde(rename = "hillHeight")]
    pub(crate) hill_height: u32,
    pub(crate) ruggedness: u32,
    pub(crate) vegetation: u32,
    #[serde(rename = "regionType")]
    pub(crate) region_type: u32,
    #[serde(rename = "regionDetail")]
    pub(crate) region_detail: u32,
    #[serde(rename = "disableGrass")]
    pub(crate) disable_grass: u32,
}

impl TerrainCodeFieldsDto {
    fn to_fields(&self) -> TerrainCodeFields {
        TerrainCodeFields {
            seed_1: self.seed_1,
            seed_2: self.seed_2,
            deep_water: self.deep_water,
            seed_3: self.seed_3,
            size_x: self.size_x,
            size_y: self.size_y,
            shade_occluded: self.shade_occluded,
            place_river: self.place_river,
            valley: self.valley,
            hill_height: self.hill_height,
            ruggedness: self.ruggedness,
            vegetation: self.vegetation,
            region_type: self.region_type,
            region_detail: self.region_detail,
            disable_grass: self.disable_grass,
        }
    }
}

fn terrain_code_fields_out(fields: &TerrainCodeFields) -> TerrainCodeFieldsDto {
    TerrainCodeFieldsDto {
        seed_1: fields.seed_1,
        seed_2: fields.seed_2,
        deep_water: fields.deep_water,
        seed_3: fields.seed_3,
        size_x: fields.size_x,
        size_y: fields.size_y,
        shade_occluded: fields.shade_occluded,
        place_river: fields.place_river,
        valley: fields.valley,
        hill_height: fields.hill_height,
        ruggedness: fields.ruggedness,
        vegetation: fields.vegetation,
        region_type: fields.region_type,
        region_detail: fields.region_detail,
        disable_grass: fields.disable_grass,
    }
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TerrainCodeErrorOut {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) field: Option<String>,
    pub(crate) code: String,
    pub(crate) message: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TerrainCodeOut {
    pub(crate) fields: Option<TerrainCodeFieldsDto>,
    pub(crate) hex: String,
    pub(crate) valid: bool,
    pub(crate) errors: Vec<TerrainCodeErrorOut>,
    pub(crate) warnings: Vec<String>,
}

fn terrain_code_result_out(result: uw_sco::TerrainCodeResult) -> TerrainCodeOut {
    TerrainCodeOut {
        fields: result.fields.as_ref().map(terrain_code_fields_out),
        hex: result.hex,
        valid: result.valid,
        errors: result
            .errors
            .into_iter()
            .map(|e| TerrainCodeErrorOut {
                field: e.field.map(|f| f.to_string()),
                code: e.code.to_string(),
                message: e.message,
            })
            .collect(),
        warnings: result.warnings,
    }
}

// ---------------------------------------------------------------------------
// Document cache (read-only docs + editable sessions with history)
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct HistoryEntry {
    label: String,
    before: DocSnapshot,
    after: DocSnapshot,
    bytes: usize,
}

struct EditableSession {
    edit: EditDoc,
    root: PathBuf,
    scene_id: String,
    rel: String,
    base_sha: String,
    reason: String,
    undo: Vec<HistoryEntry>,
    redo: Vec<HistoryEntry>,
    saved: DocSnapshot,
}

struct StoredDoc {
    file: ScoFile,
    session: Option<EditableSession>,
    rel: String,
    approx_bytes: u64,
    _seq: u64,
}

static DOCS: OnceLock<Mutex<BTreeMap<String, StoredDoc>>> = OnceLock::new();
static DOC_SEQ: AtomicU64 = AtomicU64::new(1);

fn docs() -> &'static Mutex<BTreeMap<String, StoredDoc>> {
    DOCS.get_or_init(|| Mutex::new(BTreeMap::new()))
}

fn lock_docs() -> Result<std::sync::MutexGuard<'static, BTreeMap<String, StoredDoc>>, String> {
    docs()
        .lock()
        .map_err(|_| "SCENE_INTERNAL: belge önbelleği kilidi bozulmuş".to_string())
}

// ---------------------------------------------------------------------------
// Tauri commands
// ---------------------------------------------------------------------------

#[tauri::command]
pub(crate) async fn scene_index(root: String) -> Result<SceneIndexOut, String> {
    tauri::async_runtime::spawn_blocking(move || scene_index_inner(&root))
        .await
        .map_err(|e| format!("scene index task failed: {e}"))?
}

#[tauri::command]
pub(crate) async fn scene_open(
    root: String,
    rel_path: Option<String>,
    scene_id: Option<String>,
) -> Result<SceneOpenOut, String> {
    tauri::async_runtime::spawn_blocking(move || {
        scene_open_inner(&root, rel_path.as_deref(), scene_id.as_deref())
    })
    .await
    .map_err(|e| format!("scene open task failed: {e}"))?
}

#[tauri::command]
pub(crate) async fn scene_preview(doc_id: String) -> Result<ScenePreviewOut, String> {
    tauri::async_runtime::spawn_blocking(move || scene_preview_inner(&doc_id))
        .await
        .map_err(|e| format!("scene preview task failed: {e}"))?
}

#[tauri::command]
pub(crate) async fn scene_close(doc_id: String) -> Result<(), String> {
    scene_close_inner(&doc_id)
}

#[tauri::command]
pub(crate) async fn scene_edit_mode_probe(
    root: String,
    scene_id: String,
    exe_path: Option<String>,
    module_name: Option<String>,
) -> Result<SceneEditModeProbeOut, String> {
    tauri::async_runtime::spawn_blocking(move || {
        scene_edit_mode_probe_inner(
            &root,
            &scene_id,
            exe_path.as_deref(),
            module_name.as_deref(),
        )
    })
    .await
    .map_err(|e| format!("scene probe task failed: {e}"))?
}

#[tauri::command]
pub(crate) async fn scene_apply(doc_id: String, op: SceneOpInWire) -> Result<SceneApplyOut, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let op = op.into_op()?;
        scene_apply_inner(&doc_id, op)
    })
    .await
    .map_err(|e| format!("scene apply task failed: {e}"))?
}

#[tauri::command]
pub(crate) async fn scene_undo(doc_id: String) -> Result<SceneStateOut, String> {
    tauri::async_runtime::spawn_blocking(move || scene_undo_inner(&doc_id))
        .await
        .map_err(|e| format!("scene undo task failed: {e}"))?
}

#[tauri::command]
pub(crate) async fn scene_redo(doc_id: String) -> Result<SceneStateOut, String> {
    tauri::async_runtime::spawn_blocking(move || scene_redo_inner(&doc_id))
        .await
        .map_err(|e| format!("scene redo task failed: {e}"))?
}

#[tauri::command]
pub(crate) async fn scene_validate(doc_id: String) -> Result<SceneStateOut, String> {
    tauri::async_runtime::spawn_blocking(move || scene_state_inner(&doc_id))
        .await
        .map_err(|e| format!("scene validate task failed: {e}"))?
}

#[tauri::command]
pub(crate) async fn scene_save(
    doc_id: String,
    expected_sha256: Option<String>,
    accept_warnings: Option<bool>,
    overwrite_disk: Option<bool>,
    allow_create: Option<bool>,
) -> Result<SceneSaveOut, String> {
    tauri::async_runtime::spawn_blocking(move || {
        scene_save_inner(
            &doc_id,
            expected_sha256.as_deref(),
            accept_warnings.unwrap_or(false),
            overwrite_disk.unwrap_or(false),
            allow_create.unwrap_or(false),
        )
    })
    .await
    .map_err(|e| format!("scene save task failed: {e}"))?
}

#[tauri::command]
pub(crate) async fn scene_backup_list(
    root: String,
    scene_id: String,
) -> Result<SceneBackupListOut, String> {
    tauri::async_runtime::spawn_blocking(move || scene_backup_list_inner(&root, &scene_id))
        .await
        .map_err(|e| format!("scene backup list task failed: {e}"))?
}

#[tauri::command]
pub(crate) async fn scene_restore_backup(
    root: String,
    scene_id: String,
    backup_id: String,
    expected_sha256: Option<String>,
    force: Option<bool>,
) -> Result<SceneRestoreOut, String> {
    tauri::async_runtime::spawn_blocking(move || {
        scene_restore_backup_inner(
            &root,
            &scene_id,
            &backup_id,
            expected_sha256.as_deref(),
            force.unwrap_or(false),
        )
    })
    .await
    .map_err(|e| format!("scene restore backup task failed: {e}"))?
}

#[tauri::command]
pub(crate) async fn scene_import(
    root: String,
    scene_id: String,
    src_path: String,
    expected_target_sha: Option<String>,
    overwrite: Option<bool>,
) -> Result<SceneImportOut, String> {
    tauri::async_runtime::spawn_blocking(move || {
        scene_import_inner(
            &root,
            &scene_id,
            &src_path,
            expected_target_sha.as_deref(),
            overwrite.unwrap_or(false),
        )
    })
    .await
    .map_err(|e| format!("scene import task failed: {e}"))?
}

#[tauri::command]
pub(crate) async fn scene_edit_mode_adopt(
    root: String,
    scene_id: String,
    exe_path: Option<String>,
    module_name: Option<String>,
    baseline_sha: Option<String>,
    source: Option<String>,
) -> Result<SceneAdoptOut, String> {
    tauri::async_runtime::spawn_blocking(move || {
        scene_edit_mode_adopt_inner(
            &root,
            &scene_id,
            exe_path.as_deref(),
            module_name.as_deref(),
            baseline_sha.as_deref(),
            source.as_deref().unwrap_or("installed"),
        )
    })
    .await
    .map_err(|e| format!("scene adopt task failed: {e}"))?
}

/// Decodes a scene `terrain_code` hex key into its 15 fields (pure compute;
/// verified against SceneObj.html and mab-tools terrain.html bit tables).
#[tauri::command]
pub(crate) async fn terrain_code_decode(hex: String) -> Result<TerrainCodeOut, String> {
    Ok(terrain_code_result_out(decode_terrain_code(&hex)))
}

/// Encodes the 15 terrain key fields into the canonical 48-hex-digit code.
#[tauri::command]
pub(crate) async fn terrain_code_encode(
    fields: TerrainCodeFieldsDto,
) -> Result<TerrainCodeOut, String> {
    Ok(terrain_code_result_out(encode_terrain_code(&fields.to_fields())))
}

#[tauri::command]
pub(crate) async fn scene_ai_obj_export(
    doc_id: String,
    dest_path: Option<String>,
) -> Result<SceneTextFileOut, String> {
    tauri::async_runtime::spawn_blocking(move || {
        scene_ai_obj_export_inner(&doc_id, dest_path.as_deref())
    })
    .await
    .map_err(|e| format!("scene ai obj export task failed: {e}"))?
}

#[tauri::command]
pub(crate) async fn scene_ai_obj_import(
    doc_id: String,
    obj_text: Option<String>,
    src_path: Option<String>,
    apply: Option<bool>,
) -> Result<SceneAiObjImportOut, String> {
    tauri::async_runtime::spawn_blocking(move || {
        scene_ai_obj_import_inner(
            &doc_id,
            obj_text.as_deref(),
            src_path.as_deref(),
            apply.unwrap_or(false),
        )
    })
    .await
    .map_err(|e| format!("scene ai obj import task failed: {e}"))?
}

#[tauri::command]
pub(crate) async fn scene_heightmap_export(
    doc_id: String,
    dest_path: Option<String>,
) -> Result<SceneHeightmapExportOut, String> {
    tauri::async_runtime::spawn_blocking(move || {
        scene_heightmap_export_inner(&doc_id, dest_path.as_deref())
    })
    .await
    .map_err(|e| format!("scene heightmap export task failed: {e}"))?
}

#[tauri::command]
pub(crate) async fn scene_heightmap_import(
    doc_id: String,
    png_b64: Option<String>,
    png_path: Option<String>,
    meta_json: Option<String>,
    meta_path: Option<String>,
    apply: Option<bool>,
    confirm: Option<bool>,
) -> Result<SceneHeightmapImportOut, String> {
    tauri::async_runtime::spawn_blocking(move || {
        scene_heightmap_import_inner(
            &doc_id,
            png_b64.as_deref(),
            png_path.as_deref(),
            meta_json.as_deref(),
            meta_path.as_deref(),
            apply.unwrap_or(false),
            confirm.unwrap_or(false),
        )
    })
    .await
    .map_err(|e| format!("scene heightmap import task failed: {e}"))?
}

#[tauri::command]
pub(crate) async fn scene_prefab_export(
    doc_id: String,
    ids: Vec<u32>,
    name: Option<String>,
    anchor: Option<[f32; 3]>,
    dest_path: Option<String>,
) -> Result<SceneTextFileOut, String> {
    tauri::async_runtime::spawn_blocking(move || {
        scene_prefab_export_inner(
            &doc_id,
            &ids,
            name.as_deref().unwrap_or("prefab"),
            anchor,
            dest_path.as_deref(),
        )
    })
    .await
    .map_err(|e| format!("scene prefab export task failed: {e}"))?
}

#[tauri::command]
pub(crate) async fn scene_prefab_apply(
    doc_id: String,
    prefab_json: Option<String>,
    src_path: Option<String>,
    at: [f32; 3],
) -> Result<SceneApplyOut, String> {
    tauri::async_runtime::spawn_blocking(move || {
        scene_prefab_apply_inner(
            &doc_id,
            prefab_json.as_deref(),
            src_path.as_deref(),
            at,
        )
    })
    .await
    .map_err(|e| format!("scene prefab apply task failed: {e}"))?
}

// ---------------------------------------------------------------------------
// Index
// ---------------------------------------------------------------------------

fn scan_scos(
    root: &Path,
    dir: &Path,
    depth: usize,
    out: &mut Vec<String>,
    truncated: &mut bool,
    errors: &mut Vec<String>,
) {
    if out.len() >= MAX_INDEX_SCO {
        *truncated = true;
        return;
    }
    if depth > MAX_INDEX_DEPTH {
        *truncated = true;
        return;
    }
    let rd = match std::fs::read_dir(dir) {
        Ok(rd) => rd,
        Err(e) => {
            if errors.len() < 20 {
                errors.push(format!("{}: {e}", dir.display()));
            }
            return;
        }
    };
    let mut paths: Vec<PathBuf> = rd.filter_map(|e| e.ok().map(|e| e.path())).collect();
    paths.sort();
    for path in paths {
        if out.len() >= MAX_INDEX_SCO {
            *truncated = true;
            return;
        }
        if path.is_dir() {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            if name.starts_with('.') || SKIP_SCAN_DIRS.iter().any(|s| s.eq_ignore_ascii_case(&name))
            {
                continue;
            }
            scan_scos(root, &path, depth + 1, out, truncated, errors);
        } else {
            let is_sco = path
                .extension()
                .map(|e| e.to_string_lossy().eq_ignore_ascii_case("sco"))
                .unwrap_or(false);
            if !is_sco {
                continue;
            }
            if let Ok(rel) = path.strip_prefix(root) {
                out.push(rel.to_string_lossy().replace('\\', "/"));
            }
        }
    }
}

fn field_text(record: &crate::dto::TableRecordOut, name: &str) -> Option<String> {
    let field = record.fields.iter().find(|f| f.name == name)?;
    if let serde_json::Value::String(s) = &field.value {
        if !s.trim().is_empty() {
            return Some(s.trim().to_string());
        }
    }
    let text = field.text.trim().trim_matches('"').trim();
    if text.is_empty() {
        None
    } else {
        Some(text.to_string())
    }
}

fn read_sco_bounded(path: &Path) -> Result<(ScoFile, u64, Option<String>), String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let size = meta.len();
    if size > MAX_SCO_BYTES as u64 {
        return Ok((ScoFile::too_large(size as usize), size, None));
    }
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let sha = Some(sha256_hex(&bytes));
    let file = parse_sco(&bytes);
    Ok((file, size, sha))
}

fn sco_entry(
    rel_path: &str,
    root: &Path,
    owner_scene_id: Option<String>,
    orphan: bool,
) -> SceneScoEntryOut {
    let file_name = rel_path
        .rsplit('/')
        .next()
        .unwrap_or(rel_path)
        .to_string();
    let abs = root.join(rel_path.replace('/', std::path::MAIN_SEPARATOR_STR));
    match read_sco_bounded(&abs) {
        Ok((file, size, sha)) => {
            let ai = file.ai_mesh.as_ref();
            let terrain = file.terrain.as_ref();
            let mut detect = file.detected.kind().to_string();
            let mut error = None;
            if let Detect::NotSco { reason } = &file.detected {
                error = Some(reason.clone());
            } else if let Detect::Malformed { findings } = &file.detected {
                detect = "malformed".to_string();
                error = findings.first().map(|f| f.message.clone());
            }
            SceneScoEntryOut {
                rel_path: rel_path.to_string(),
                file_name,
                size,
                detect,
                version: file.version.map(|v| v.code()),
                sha256: sha,
                object_count: file.objects.len(),
                ai_vertices: ai.map(|a| a.vertices.len()).unwrap_or(0),
                ai_edges: ai.map(|a| a.edges.len()).unwrap_or(0),
                ai_faces: ai.map(|a| a.faces.len()).unwrap_or(0),
                terrain_layers: terrain.map(|t| t.layers.len()).unwrap_or(0),
                terrain_width: terrain.map(|t| t.width),
                terrain_height: terrain.map(|t| t.height),
                owner_scene_id,
                orphan,
                error,
            }
        }
        Err(e) => SceneScoEntryOut {
            rel_path: rel_path.to_string(),
            file_name,
            size: 0,
            detect: "unreadable".to_string(),
            version: None,
            sha256: None,
            object_count: 0,
            ai_vertices: 0,
            ai_edges: 0,
            ai_faces: 0,
            terrain_layers: 0,
            terrain_width: None,
            terrain_height: None,
            owner_scene_id,
            orphan,
            error: Some(e),
        },
    }
}

pub(crate) fn scene_index_inner(root: &str) -> Result<SceneIndexOut, String> {
    let root_path = Path::new(root);
    if !root_path.is_dir() {
        return Err(format!("SCENE_ROOT_MISSING: {root} bir klasör değil"));
    }
    let root_canon = root_path
        .canonicalize()
        .map_err(|e| format!("SCENE_ROOT_MISSING: {root}: {e}"))?;
    let mut scanned: Vec<String> = Vec::new();
    let mut truncated = false;
    let mut scan_errors: Vec<String> = Vec::new();
    scan_scos(
        &root_canon,
        &root_canon,
        1,
        &mut scanned,
        &mut truncated,
        &mut scan_errors,
    );
    let scanned_set: BTreeSet<String> = scanned.iter().cloned().collect();

    let mut records_out = crate::table_records::table_project_records_inner(
        &root_canon,
        Some("scenes"),
    )?;
    if records_out.truncated {
        truncated = true;
    }
    let records = records_out
        .tables
        .remove("scenes")
        .unwrap_or_default();

    let mut expected: BTreeSet<String> = BTreeSet::new();
    let mut scenes: Vec<SceneIndexEntryOut> = Vec::new();
    let mut missing_files: Vec<String> = Vec::new();
    for record in &records {
        let source_rel = format!("assets/scenes/{}.sco", record.id);
        expected.insert(source_rel.clone());
        let abs = root_canon.join(&source_rel);
        let has_source = abs.is_file();
        let status = if has_source {
            "ok"
        } else if record.mode == "override" {
            "override_missing"
        } else {
            "missing_file"
        };
        if !has_source && record.mode != "override" {
            missing_files.push(record.id.clone());
        }
        let sco = if has_source {
            Some(sco_entry(&source_rel, &root_canon, Some(record.id.clone()), false))
        } else {
            None
        };
        scenes.push(SceneIndexEntryOut {
            scene_id: record.id.clone(),
            record_file: record.file.clone(),
            record_line: record.line,
            record_mode: record.mode.clone(),
            record_like: record.like.clone(),
            record_error: record.error.clone(),
            has_source,
            source_rel,
            status: status.to_string(),
            mesh_name: field_text(record, "mesh_name"),
            terrain_code: field_text(record, "terrain_code"),
            sco,
        });
    }

    let mut orphan_scos: Vec<SceneScoEntryOut> = Vec::new();
    for rel in &scanned {
        if expected.contains(rel) {
            continue;
        }
        if !scanned_set.contains(rel) {
            continue;
        }
        orphan_scos.push(sco_entry(rel, &root_canon, None, true));
    }
    let scanned_count = scanned.len();
    Ok(SceneIndexOut {
        root: root_canon.to_string_lossy().into_owned(),
        scenes,
        orphan_scos,
        missing_files,
        truncated,
        scan_errors,
        scanned_sco_files: scanned_count,
        scan_limit: MAX_INDEX_SCO,
    })
}

// ---------------------------------------------------------------------------
// Open / preview / close
// ---------------------------------------------------------------------------

fn validate_scene_id(id: &str) -> Result<(), String> {
    if id.is_empty() {
        return Err("SCENE_BAD_ID: sahne kimliği boş".to_string());
    }
    if id.starts_with("scn_") {
        return Err(format!(
            "SCENE_BAD_ID: '{id}' scn_ önekiyle yazılmaz; kayıt kimliğini kullanın"
        ));
    }
    if !id
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    {
        return Err(format!(
            "SCENE_BAD_ID: '{id}' yalnız küçük harf, rakam ve _ içerebilir"
        ));
    }
    Ok(())
}

fn normalize_rel(raw: &str) -> Result<String, String> {
    let replaced = raw.trim().replace('\\', "/");
    if replaced.is_empty() {
        return Err("SCENE_BAD_PATH: boş yol".to_string());
    }
    if replaced.starts_with('/') || replaced.contains(':') {
        return Err(format!(
            "SCENE_BAD_PATH: mutlak yol kabul edilmez: {raw}"
        ));
    }
    let mut parts: Vec<&str> = Vec::new();
    for seg in replaced.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." {
            return Err(format!("SCENE_BAD_PATH: '..' içeren yol kabul edilmez: {raw}"));
        }
        parts.push(seg);
    }
    if parts.is_empty() {
        return Err("SCENE_BAD_PATH: boş yol".to_string());
    }
    let norm = parts.join("/");
    if crate::platform::path_is_in_kit(&norm) {
        return Err(format!(
            "SCENE_BAD_PATH: Module System klasörü içindeki dosya açılamaz: {raw}"
        ));
    }
    if !norm.to_ascii_lowercase().ends_with(".sco") {
        return Err(format!("SCENE_BAD_PATH: yalnız .sco dosyası açılabilir: {raw}"));
    }
    Ok(norm)
}

fn resolve_scene_path(
    root_canon: &Path,
    rel_path: Option<&str>,
    scene_id: Option<&str>,
) -> Result<(PathBuf, String), String> {
    if let Some(id) = scene_id {
        validate_scene_id(id)?;
        let rel = format!("assets/scenes/{id}.sco");
        let abs = root_canon.join(format!("assets/scenes/{id}.sco"));
        if !abs.is_file() {
            return Err(format!(
                "SCENE_FILE_MISSING: {rel} bulunamadı (kayıt var, dosya yok olabilir)"
            ));
        }
        let canon = abs
            .canonicalize()
            .map_err(|e| format!("SCENE_FILE_MISSING: {rel}: {e}"))?;
        if !canon.starts_with(root_canon) {
            return Err(format!("SCENE_BAD_PATH: {rel} çalışma alanı dışına çıkıyor"));
        }
        return Ok((canon, rel));
    }
    if let Some(raw) = rel_path {
        let rel = normalize_rel(raw)?;
        let abs = root_canon.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR));
        if !abs.is_file() {
            return Err(format!("SCENE_FILE_MISSING: {rel} bulunamadı"));
        }
        let canon = abs
            .canonicalize()
            .map_err(|e| format!("SCENE_FILE_MISSING: {rel}: {e}"))?;
        if !canon.starts_with(root_canon) {
            return Err(format!("SCENE_BAD_PATH: {rel} çalışma alanı dışına çıkıyor"));
        }
        if canon
            .to_string_lossy()
            .replace('\\', "/")
            .split('/')
            .any(|seg| seg.eq_ignore_ascii_case("Module_system 1.171"))
        {
            return Err(format!(
                "SCENE_BAD_PATH: Module System klasörü içindeki dosya açılamaz: {rel}"
            ));
        }
        return Ok((canon, rel));
    }
    Err("SCENE_BAD_REQUEST: relPath ya da sceneId gerekli".to_string())
}

fn reason_for(file: &ScoFile) -> (String, Option<String>) {
    match &file.detected {
        Detect::V0 => (
            "Bu eski biçimde (v0; sihir yok, etiket/ölçek/AI yok) düzenleme kapalıdır. \
             Oyunda Edit Mode'da açıp yeniden kaydedin."
                .to_string(),
            None,
        ),
        Detect::V2 | Detect::V3 | Detect::V4 => (
            "Salt okur dilim: düzenleme ve kayıt yazıcısı sonraki dilimde (S19b) açılır; \
             bu ekran hiçbir bayt yazmaz."
                .to_string(),
            None,
        ),
        Detect::NotSco { reason } => (
            "Bu dosya SCO değil; yalnız teşhis gösterilir.".to_string(),
            Some(reason.clone()),
        ),
        Detect::Malformed { findings } => (
            "Dosya bozuk ya da kesik; yalnız inceleme ve teşhis gösterilir, düzenleme kapalıdır."
                .to_string(),
            findings.first().map(|f| f.message.clone()),
        ),
    }
}

fn finding_out(f: &Finding) -> SceneFindingOut {
    SceneFindingOut {
        code: f.code.to_string(),
        severity: f.severity.as_str().to_string(),
        message: f.message.clone(),
        object_index: f.object_index,
        layer_spec: f.layer_spec,
    }
}

fn type_key(type_raw: u32) -> &'static str {
    match type_raw {
        0 => "prop",
        1 => "entry",
        2 => "item",
        3 => "unused",
        4 => "plant",
        5 => "passage",
        _ => "unknown",
    }
}

fn hex_bytes(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(out, "{b:02x}");
    }
    out
}

fn object_out(obj: &MissionObject) -> SceneObjectOut {
    let scale_zero = match obj.scale {
        Some(s) => s.iter().any(|v| !v.is_finite() || v.abs() < 1e-4),
        None => false,
    };
    SceneObjectOut {
        index: obj.index,
        order: obj.index,
        type_raw: obj.type_raw,
        type_key: type_key(obj.type_raw).to_string(),
        id: obj.id,
        unk_hex: format!("0x{:08X}", obj.unk),
        matrix: obj.matrix,
        pos: obj.pos,
        tag: obj.tag_lossy(),
        tag_hex: hex_bytes(&obj.tag_raw),
        variation1: obj.variation_1,
        variation2: obj.variation_2,
        scale: obj.scale,
        negative_scale: obj.has_negative_scale(),
        scale_zero,
        has_tag: obj.has_tag,
    }
}

fn ai_summary(file: &ScoFile) -> SceneAiSummaryOut {
    match &file.ai_mesh {
        Some(ai) => SceneAiSummaryOut {
            present: true,
            vertices: ai.vertices.len(),
            edges: ai.edges.len(),
            faces: ai.faces.len(),
            encoding: ai.edge_encoding().to_string(),
            face_count_minus_one: ai.edges.iter().filter(|e| e[0] == -1).count(),
            has_more_faces: ai.faces.iter().filter(|f| f.has_more == 1).count(),
            empty: ai.is_empty(),
        },
        None => SceneAiSummaryOut {
            present: false,
            vertices: 0,
            edges: 0,
            faces: 0,
            encoding: "absent".to_string(),
            face_count_minus_one: 0,
            has_more_faces: 0,
            empty: true,
        },
    }
}

fn terrain_summary(file: &ScoFile) -> SceneTerrainSummaryOut {
    match &file.terrain {
        Some(t) => SceneTerrainSummaryOut {
            present: true,
            width: t.width,
            height: t.height,
            layer_count: t.layers.len(),
            opaque: t.opaque,
            layers: t
                .layers
                .iter()
                .map(|l| SceneTerrainLayerSummaryOut {
                    spec_no: l.spec_no,
                    name: l.name_lossy(),
                    enabled: l.enabled,
                    kind: l.kind.as_str().to_string(),
                    cell_count: l.cell_count,
                    rle_blocks: l.rle_blocks,
                    has_cells: l.cells.is_some(),
                })
                .collect(),
            has_elevation: t
                .layers
                .iter()
                .any(|l| l.kind == LayerKind::F32Elevation && l.cells.is_some()),
            has_color: t
                .layers
                .iter()
                .any(|l| l.kind == LayerKind::U32Color && l.cells.is_some()),
            texture_layers: t
                .layers
                .iter()
                .filter(|l| l.kind == LayerKind::U8 && l.cells.is_some())
                .count(),
        },
        None => SceneTerrainSummaryOut {
            present: false,
            width: 0,
            height: 0,
            layer_count: 0,
            opaque: false,
            layers: Vec::new(),
            has_elevation: false,
            has_color: false,
            texture_layers: 0,
        },
    }
}

// ---------------------------------------------------------------------------
// S19b editable session helpers
// ---------------------------------------------------------------------------

fn color_gate_reason() -> String {
    "Renk fırçası kapalı: renk hücresi kanal sırası ve boş hücre yorumu oyunda doğrulanmadı (CHECKUP #5)."
        .to_string()
}

fn ai_topology_gate_reason() -> String {
    AI_TOPOLOGY_GATE_REASON_TR.to_string()
}

fn ai_diag_out(d: &AiDiagnostics) -> SceneAiDiagnosticsOut {
    SceneAiDiagnosticsOut {
        vertices: d.vertices,
        edges: d.edges,
        faces: d.faces,
        encoding: d.encoding.clone(),
        boundary_edges: d.boundary_edges,
        non_manifold_edges: d.non_manifold_edges,
        face_count_minus_one: d.face_count_minus_one,
        has_more_faces: d.has_more_faces,
        non_tri_quad_faces: d.non_tri_quad_faces,
        zero_area_faces: d.zero_area_faces,
        duplicate_vertices: d.duplicate_vertices,
        components: d.components,
        nonfinite_vertices: d.nonfinite_vertices,
        out_of_range_refs: d.out_of_range_refs,
        below_ground_vertices: d.below_ground_vertices,
        topology_data_eligible: d.topology_data_eligible,
        topology_gate_reason: d.topology_gate_reason.clone(),
    }
}

fn ai_info_for(edit: Option<&EditDoc>, file: &ScoFile) -> SceneAiInfoOut {
    if let Some(ed) = edit {
        return SceneAiInfoOut {
            present: ed.ai_mesh().is_some(),
            empty: ed.ai_mesh().map(|m| m.is_empty()).unwrap_or(true),
            encoding: ed
                .ai_mesh()
                .map(|m| m.edge_encoding().to_string())
                .unwrap_or_else(|| "none".to_string()),
            vertices: ed.ai_vertices().map(|v| v.to_vec()).unwrap_or_default(),
            diagnostics: ed.ai_diagnostics().map(|d| ai_diag_out(&d)),
            topology_gate_reason: ai_topology_gate_reason(),
        };
    }
    let elev = file.terrain.as_ref().and_then(|t| {
        if t.opaque {
            return None;
        }
        t.layers.iter().find_map(|l| {
            if l.kind == LayerKind::F32Elevation && l.enabled != 0 {
                match &l.cells {
                    Some(LayerCells::F32(v)) => Some((t.width, t.height, v.as_slice())),
                    _ => None,
                }
            } else {
                None
            }
        })
    });
    SceneAiInfoOut {
        present: file.ai_mesh.is_some(),
        empty: file.ai_mesh.as_ref().map(|m| m.is_empty()).unwrap_or(true),
        encoding: file
            .ai_mesh
            .as_ref()
            .map(|m| m.edge_encoding().to_string())
            .unwrap_or_else(|| "none".to_string()),
        vertices: file
            .ai_mesh
            .as_ref()
            .map(|m| m.vertices.clone())
            .unwrap_or_default(),
        diagnostics: file
            .ai_mesh
            .as_ref()
            .map(|m| ai_diag_out(&diagnose_ai(m, elev))),
        topology_gate_reason: ai_topology_gate_reason(),
    }
}

fn capabilities_for(edit: &EditDoc, writable: bool) -> SceneCapabilitiesOut {
    SceneCapabilitiesOut {
        edit_objects: writable,
        edit_ai_vertices: writable && edit.has_ai_mesh(),
        edit_ai_topology: false,
        edit_terrain_texture: writable && edit.terrain_can_edit_kind(LayerKind::U8),
        edit_terrain_color: false,
        edit_terrain_elevation: writable && edit.terrain_can_edit_kind(LayerKind::F32Elevation),
        save: writable,
        edit_terrain_color_reason: Some(color_gate_reason()),
        edit_ai_topology_reason: Some(ai_topology_gate_reason()),
    }
}

/// Returns the scene record id when `rel` is exactly the compiler source path
/// `assets/scenes/<id>.sco` with a valid id. Anything else (sub-folder,
/// orphan, `scn_` prefix) is read-only.
fn writable_scene_id_from_rel(rel: &str) -> Option<String> {
    let rest = rel.strip_prefix("assets/scenes/")?;
    if rest.contains('/') || rest.contains('\\') {
        return None;
    }
    let stem = rest.strip_suffix(".sco")?;
    if validate_scene_id(stem).is_ok() {
        Some(stem.to_string())
    } else {
        None
    }
}

fn edit_object_out(obj: &EditObject, order: u32) -> SceneObjectOut {
    let scale_zero = match obj.scale {
        Some(s) => s.iter().any(|v| !v.is_finite() || v.abs() < 1e-4),
        None => false,
    };
    SceneObjectOut {
        index: obj.uid,
        order,
        type_raw: obj.type_raw,
        type_key: type_key(obj.type_raw).to_string(),
        id: obj.id,
        unk_hex: format!("0x{:08X}", obj.unk),
        matrix: obj.matrix,
        pos: obj.pos,
        tag: obj.tag_lossy(),
        tag_hex: hex_bytes(&obj.tag_raw),
        variation1: obj.variation_1,
        variation2: Some(obj.variation_2),
        scale: obj.scale,
        negative_scale: obj.has_negative_scale(),
        scale_zero,
        has_tag: true,
    }
}

fn summary_from_edit(file: &ScoFile, objects: &[EditObject]) -> SceneSummaryOut {
    let mut counts = TypeCounts::default();
    let mut negative = 0u32;
    let mut non_unit = 0u32;
    for o in objects {
        match o.type_raw {
            0 => counts.prop += 1,
            1 => counts.entry += 1,
            2 => counts.item += 1,
            3 => counts.unused += 1,
            4 => counts.plant += 1,
            5 => counts.passage += 1,
            _ => counts.unknown += 1,
        }
        if o.has_negative_scale() {
            negative += 1;
        }
        let s = o.effective_scale();
        if (s[0] - 1.0).abs() > 1e-6 || (s[1] - 1.0).abs() > 1e-6 || (s[2] - 1.0).abs() > 1e-6 {
            non_unit += 1;
        }
    }
    SceneSummaryOut {
        object_count: objects.len(),
        type_counts: SceneTypeCountsOut {
            prop: counts.prop,
            entry: counts.entry,
            item: counts.item,
            unused: counts.unused,
            plant: counts.plant,
            passage: counts.passage,
            unknown: counts.unknown,
        },
        negative_scale_count: negative,
        non_unit_scale_count: non_unit,
        ai: ai_summary(file),
        terrain: terrain_summary(file),
        tail_bytes: 0,
    }
}

fn snapshot_bytes(s: &DocSnapshot) -> usize {
    s.heap_bytes()
}

fn push_history(sess: &mut EditableSession, label: String, before: DocSnapshot) -> bool {
    let after = sess.edit.snapshot();
    if after == before {
        return false;
    }
    let redo_cleared = !sess.redo.is_empty();
    sess.redo.clear();
    let bytes = snapshot_bytes(&before).saturating_add(snapshot_bytes(&after));
    sess.undo.push(HistoryEntry {
        label,
        before,
        after,
        bytes,
    });
    while sess.undo.len() > MAX_HISTORY_STEPS {
        sess.undo.remove(0);
    }
    loop {
        let total: usize = sess.undo.iter().map(|e| e.bytes).sum();
        if total <= MAX_HISTORY_BYTES || sess.undo.is_empty() {
            break;
        }
        sess.undo.remove(0);
    }
    redo_cleared
}

fn build_state(doc_id: &str, file: &ScoFile, sess: &EditableSession) -> SceneStateOut {
    let findings = match sess.edit.validate() {
        Ok(f) => f,
        Err(e) => vec![Finding::new(e.code, Severity::Error, e.message)],
    };
    let objects: Vec<SceneObjectOut> = sess
        .edit
        .objects()
        .iter()
        .enumerate()
        .map(|(i, o)| edit_object_out(o, i as u32))
        .collect();
    let dirty = sess.edit.snapshot() != sess.saved;
    SceneStateOut {
        doc_id: doc_id.to_string(),
        writable: true,
        reason: sess.reason.clone(),
        detect: file.detected.kind().to_string(),
        version: Some(sess.edit.version().code()),
        rel_path: sess.rel.clone(),
        size: sess.edit.original_len() as u64,
        base_sha256: Some(sess.base_sha.clone()),
        dirty,
        can_undo: !sess.undo.is_empty(),
        can_redo: !sess.redo.is_empty(),
        undo_label: sess.undo.last().map(|e| e.label.clone()),
        redo_label: sess.redo.last().map(|e| e.label.clone()),
        summary: summary_from_edit(file, sess.edit.objects()),
        objects,
        findings: findings.iter().map(finding_out).collect(),
        capabilities: capabilities_for(&sess.edit, true),
        ai: ai_info_for(Some(&sess.edit), file),
    }
}

fn open_dto_from_session(
    file: &ScoFile,
    session: &EditableSession,
    doc_id: &str,
) -> SceneOpenOut {
    let state = build_state(doc_id, file, session);
    let file_name = session
        .rel
        .rsplit('/')
        .next()
        .unwrap_or(&session.rel)
        .to_string();
    SceneOpenOut {
        doc_id: doc_id.to_string(),
        writable: true,
        reason: state.reason,
        detect_reason: None,
        detect: state.detect,
        version: state.version,
        rel_path: state.rel_path,
        file_name,
        size: state.size,
        sha256: state.base_sha256,
        summary: state.summary,
        objects: state.objects,
        findings: state.findings,
        capabilities: state.capabilities,
        ai: state.ai,
    }
}

fn apply_edit_op(edit: &mut EditDoc, op: &SceneOpIn) -> Result<(String, Vec<u32>), EditError> {
    let mut added: Vec<u32> = Vec::new();
    let label = match op {
        SceneOpIn::SetFields { ids, fields } => {
            let patch = FieldPatch {
                type_raw: fields.type_raw,
                id: fields.id,
                tag_raw: fields.tag.as_ref().map(|s| s.as_bytes().to_vec()),
                variation_1: fields.variation1,
                variation_2: fields.variation2,
            };
            edit.set_fields(ids, &patch)?;
            format!("Alanları düzenle ({} nesne)", ids.len())
        }
        SceneOpIn::SetPosition { ids, pos, delta } => {
            edit.set_positions(ids, *pos, *delta)?;
            if pos.is_some() {
                format!("Konum ata ({} nesne)", ids.len())
            } else {
                format!("Taşı ({} nesne)", ids.len())
            }
        }
        SceneOpIn::Rotate {
            ids,
            axis,
            degrees,
        } => {
            let a = match axis.to_ascii_lowercase().as_str() {
                "x" => RotationAxis::X,
                "y" => RotationAxis::Y,
                "z" | "u" => RotationAxis::Z,
                other => {
                    return Err(EditError::new(
                        "SCO-E-BAD-AXIS",
                        format!("bilinmeyen dönüş ekseni: '{other}' (x/y/z/u)"),
                    ))
                }
            };
            edit.rotate(ids, a, *degrees)?;
            format!("Döndür {}° ({})", degrees, axis.to_ascii_uppercase())
        }
        SceneOpIn::SetRotationEuler { ids, euler } => {
            edit.set_rotation_euler(ids, *euler)?;
            format!("Dönüşü ayarla ({} nesne)", ids.len())
        }
        SceneOpIn::ResetRotation { ids } => {
            edit.reset_rotation(ids)?;
            format!("Dönüşü sıfırla ({} nesne)", ids.len())
        }
        SceneOpIn::Scale { ids, scale } => {
            edit.set_scale(ids, *scale)?;
            format!("Ölçekle ({} nesne)", ids.len())
        }
        SceneOpIn::ScaleBy { ids, factor } => {
            edit.scale_by(ids, *factor)?;
            format!("Ölçek çarp ({} nesne)", ids.len())
        }
        SceneOpIn::ResetScale { ids } => {
            edit.reset_scale(ids)?;
            format!("Ölçeği sıfırla ({} nesne)", ids.len())
        }
        SceneOpIn::AddObjects { items } => {
            if items.is_empty() {
                return Err(EditError::new(
                    "SCO-E-NO-SELECTION",
                    "eklenecek nesne belirtilmedi",
                ));
            }
            let snap = edit.snapshot();
            let identity = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
            for it in items {
                let spec = AddObjectSpec {
                    type_raw: it.type_raw,
                    id: it.id,
                    pos: it.pos,
                    matrix: it.matrix.unwrap_or(identity),
                    tag_raw: it.tag.as_bytes().to_vec(),
                    variation_1: it.variation1,
                    variation_2: it.variation2,
                    scale: it.scale,
                    allow_unk_zero: it.allow_unk_zero,
                };
                match edit.add_object(&spec) {
                    Ok(uid) => added.push(uid),
                    Err(e) => {
                        edit.restore(snap);
                        return Err(e);
                    }
                }
            }
            format!("Nesne ekle ({})", added.len())
        }
        SceneOpIn::DeleteObjects { ids } => {
            let n = edit.delete_objects(ids)?;
            format!("Sil ({n} nesne)")
        }
        SceneOpIn::DuplicateObjects { ids, offset } => {
            let new_uids = edit.duplicate_objects(ids, *offset)?;
            added = new_uids;
            format!("Kopyala ({} nesne)", ids.len())
        }
        SceneOpIn::Randomize {
            ids,
            rotation_deg,
            scale_range,
            seed,
        } => {
            edit.randomize(ids, *rotation_deg, *scale_range, *seed)?;
            format!("Rastgele dönüşüm ({} nesne)", ids.len())
        }
        SceneOpIn::SnapToGround { ids, z_offset } => {
            edit.snap_to_ground(ids, z_offset.unwrap_or(0.0))?;
            format!("Yüzeye oturt ({} nesne)", ids.len())
        }
        SceneOpIn::TerrainStroke {
            layer_spec,
            mode,
            samples,
            radius,
            weight,
            hardness,
            strength,
            target_level,
            color,
        } => {
            let spec = TerrainStrokeSpec {
                layer_spec: *layer_spec,
                mode: *mode,
                samples: samples.clone(),
                radius: *radius,
                weight: *weight,
                hardness: *hardness,
                strength: strength.unwrap_or(1.0),
                target_level: *target_level,
                color: *color,
            };
            let changed = edit.apply_terrain_stroke(&spec)?;
            let label = match mode {
                TerrainBrushMode::Raise => "Zemin yükselt",
                TerrainBrushMode::Lower => "Zemin alçalt",
                TerrainBrushMode::Smooth => "Zemini yumuşat",
                TerrainBrushMode::Level => "Zemin seviyele",
                TerrainBrushMode::TexturePaint => "Zemin dokusu boya",
                TerrainBrushMode::TextureErase => "Zemin dokusu sil",
                TerrainBrushMode::ColorPaint => "Zemin rengi boya",
            };
            format!("{label} ({changed} hücre)")
        }
        SceneOpIn::TerrainFill {
            layer_spec,
            mode,
            value,
            color,
        } => {
            let spec = TerrainFillSpec {
                layer_spec: *layer_spec,
                mode: *mode,
                value: *value,
                color: *color,
            };
            let changed = edit.apply_terrain_fill(&spec)?;
            let label = match mode {
                TerrainFillMode::TexturePaint => "Zemin dokusunu doldur",
                TerrainFillMode::TextureErase => "Zemin dokusunu temizle",
                TerrainFillMode::ElevationLevel => "Zemini düzle",
                TerrainFillMode::ColorPaint => "Zemin rengini doldur",
            };
            format!("{label} ({changed} hücre)")
        }
        SceneOpIn::AiMoveVertices {
            ids,
            delta,
            positions,
        } => {
            if let Some(positions) = positions {
                let changed = edit.ai_set_vertices(ids, positions)?;
                format!("AI köşe konumu ({changed} köşe)")
            } else {
                let d = delta.ok_or_else(|| {
                    EditError::new("SCO-E-BAD-OP", "AI taşıma için delta eksik")
                })?;
                let changed = edit.ai_move_vertices(ids, d)?;
                format!("AI köşe taşı ({changed} köşe)")
            }
        }
        SceneOpIn::AiTopology { op } => {
            edit.ai_apply_topology(op)?;
            "AI topolojisi".to_string()
        }
        SceneOpIn::TerrainOffset { delta } => {
            let changed = edit.apply_elevation_offset(*delta)?;
            format!("Tüm araziyi kaydır ({changed} hücre)")
        }
    };
    Ok((label, added))
}

fn scene_apply_inner(doc_id: &str, op: SceneOpIn) -> Result<SceneApplyOut, String> {
    let mut guard = lock_docs()?;
    let doc = guard
        .get_mut(doc_id)
        .ok_or_else(|| "SCENE_DOC_CLOSED: sahne oturumu kapalı ya da bulunamadı".to_string())?;
    let StoredDoc {
        file, session, ..
    } = doc;
    let sess = session
        .as_mut()
        .ok_or_else(|| "SCENE_READONLY: bu belge salt okurdur; düzenlenemez".to_string())?;
    let before = sess.edit.snapshot();
    let (label, added) = apply_edit_op(&mut sess.edit, &op).map_err(|e| e.to_string())?;
    let changed = sess.edit.snapshot() != before;
    let redo_cleared = if changed {
        push_history(sess, label, before)
    } else {
        false
    };
    let state = build_state(doc_id, file, sess);
    Ok(SceneApplyOut {
        state,
        added,
        redo_cleared,
    })
}

fn scene_state_inner(doc_id: &str) -> Result<SceneStateOut, String> {
    let guard = lock_docs()?;
    let doc = guard
        .get(doc_id)
        .ok_or_else(|| "SCENE_DOC_CLOSED: sahne oturumu kapalı ya da bulunamadı".to_string())?;
    let StoredDoc {
        file, session, ..
    } = doc;
    let sess = session
        .as_ref()
        .ok_or_else(|| "SCENE_READONLY: bu belge salt okurdur; doğrulama oturumu yok".to_string())?;
    Ok(build_state(doc_id, file, sess))
}

fn scene_undo_inner(doc_id: &str) -> Result<SceneStateOut, String> {
    let mut guard = lock_docs()?;
    let doc = guard
        .get_mut(doc_id)
        .ok_or_else(|| "SCENE_DOC_CLOSED: sahne oturumu kapalı ya da bulunamadı".to_string())?;
    let StoredDoc {
        file, session, ..
    } = doc;
    let sess = session
        .as_mut()
        .ok_or_else(|| "SCENE_READONLY: bu belge salt okurdur".to_string())?;
    let entry = sess.undo.pop().ok_or_else(|| {
        "SCENE_HISTORY_EMPTY: geri alınacak adım yok".to_string()
    })?;
    sess.edit.restore(entry.before.clone());
    sess.redo.push(entry);
    Ok(build_state(doc_id, file, sess))
}

fn scene_redo_inner(doc_id: &str) -> Result<SceneStateOut, String> {
    let mut guard = lock_docs()?;
    let doc = guard
        .get_mut(doc_id)
        .ok_or_else(|| "SCENE_DOC_CLOSED: sahne oturumu kapalı ya da bulunamadı".to_string())?;
    let StoredDoc {
        file, session, ..
    } = doc;
    let sess = session
        .as_mut()
        .ok_or_else(|| "SCENE_READONLY: bu belge salt okurdur".to_string())?;
    let entry = sess
        .redo
        .pop()
        .ok_or_else(|| "SCENE_HISTORY_EMPTY: yinelenecek adım yok".to_string())?;
    sess.edit.restore(entry.after.clone());
    sess.undo.push(entry);
    Ok(build_state(doc_id, file, sess))
}

// ---------------------------------------------------------------------------
// Backups (`.uw-studio/backups/scenes/` + manifest.json, 20 per file)
// ---------------------------------------------------------------------------

static BACKUP_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
struct BackupManifestEntry {
    id: String,
    original_rel: String,
    kind: String,
    created_at: String,
    sha256: String,
    bytes: usize,
    reason: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    version: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    object_count: Option<usize>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
struct BackupManifest {
    #[serde(default)]
    version: u32,
    #[serde(default)]
    entries: Vec<BackupManifestEntry>,
}

fn utc_compact_timestamp() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let (h, mi, s) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    format!("{year:04}{m:02}{d:02}-{h:02}{mi:02}{s:02}")
}

fn safe_backup_component(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 160
        && s != "."
        && s != ".."
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// Ensures the backup directory exists without following symlinks at any
/// component below the workspace root.
fn ensure_backup_dir(root: &Path) -> Result<PathBuf, String> {
    let mut cur = root.to_path_buf();
    for seg in [".uw-studio", "backups", BACKUP_TOOL_SCENES] {
        cur.push(seg);
        if let Ok(meta) = std::fs::symlink_metadata(&cur) {
            if meta.file_type().is_symlink() {
                return Err(format!(
                    "SCENE_BACKUP_DIR: yedek klasörü sembolik bağ olamaz: {}",
                    cur.display()
                ));
            }
            if !meta.is_dir() {
                return Err(format!(
                    "SCENE_BACKUP_DIR: yedek yolu klasör değil: {}",
                    cur.display()
                ));
            }
        } else {
            std::fs::create_dir(&cur)
                .map_err(|e| format!("SCENE_BACKUP_DIR: {}: {e}", cur.display()))?;
        }
    }
    Ok(cur)
}

fn backup_dir(root: &Path) -> PathBuf {
    root.join(".uw-studio")
        .join("backups")
        .join(BACKUP_TOOL_SCENES)
}

fn read_backup_manifest(dir: &Path) -> BackupManifest {
    let mut m: BackupManifest = std::fs::read(dir.join(BACKUP_MANIFEST))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    if m.version == 0 {
        m.version = 1;
    }
    m.entries.retain(|e| {
        safe_backup_component(&e.id)
            && !e.id.contains('.')
            && safe_backup_component(&e.original_rel.replace(['/', '\\'], "_"))
    });
    m
}

fn write_backup_manifest(dir: &Path, manifest: &BackupManifest) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(manifest)
        .map_err(|e| format!("SCENE_BACKUP_MANIFEST: {e}"))?;
    let path = dir.join(BACKUP_MANIFEST);
    crate::platform::ensure_write_allowed(&path.to_string_lossy())
        .map_err(|e| format!("SCENE_BACKUP_MANIFEST: {e}"))?;
    crate::platform::write_file_atomically(&path, &bytes)
        .map_err(|e| format!("SCENE_BACKUP_MANIFEST: yazılamadı ({e})"))
}

/// Copies `bytes` into the shared scenes backup store before a write. Fails
/// (so the caller must abort the write) on any error.
fn store_backup(
    root_canon: &Path,
    scene_id: &str,
    original_rel: &str,
    bytes: &[u8],
    reason: &str,
    version: Option<u32>,
    object_count: Option<usize>,
) -> Result<String, String> {
    validate_scene_id(scene_id)?;
    let dir = ensure_backup_dir(root_canon)?;
    let mut manifest = read_backup_manifest(&dir);
    let ts = utc_compact_timestamp();
    let sha = sha256_hex(bytes);
    let mut id = format!("{scene_id}-{ts}-{}", &sha[..8.min(sha.len())]);
    while dir.join(format!("{id}.sco")).exists() || manifest.entries.iter().any(|e| e.id == id) {
        let seq = BACKUP_SEQ.fetch_add(1, Ordering::Relaxed);
        id = format!("{scene_id}-{ts}-{}-{seq}", &sha[..8.min(sha.len())]);
    }
    let path = dir.join(format!("{id}.sco"));
    crate::platform::ensure_write_allowed(&path.to_string_lossy())
        .map_err(|e| format!("SCENE_BACKUP_FAILED: {e}"))?;
    crate::platform::write_file_atomically(&path, bytes)
        .map_err(|e| format!("SCENE_BACKUP_FAILED: yedek yazılamadı ({e}); dosyaya dokunulmadı"))?;
    let check = std::fs::read(&path)
        .map_err(|e| format!("SCENE_BACKUP_FAILED: yedek geri okunamadı ({e})"))?;
    if check != bytes {
        let _ = std::fs::remove_file(&path);
        return Err(
            "SCENE_BACKUP_FAILED: yedek baytları doğrulanamadı; dosyaya dokunulmadı".to_string(),
        );
    }
    manifest.entries.push(BackupManifestEntry {
        id: id.clone(),
        original_rel: original_rel.to_string(),
        kind: "sco".to_string(),
        created_at: ts,
        sha256: sha,
        bytes: bytes.len(),
        reason: reason.to_string(),
        version,
        object_count,
    });
    // Keep only the newest MAX_BACKUPS_PER_FILE entries for this file.
    let same_count = manifest
        .entries
        .iter()
        .filter(|e| e.original_rel == original_rel)
        .count();
    if same_count > MAX_BACKUPS_PER_FILE {
        let mut to_drop = same_count - MAX_BACKUPS_PER_FILE;
        let mut removed_ids: Vec<String> = Vec::new();
        let mut kept: Vec<BackupManifestEntry> = Vec::with_capacity(manifest.entries.len());
        for e in manifest.entries.into_iter() {
            if e.original_rel == original_rel && to_drop > 0 {
                to_drop -= 1;
                removed_ids.push(e.id);
            } else {
                kept.push(e);
            }
        }
        manifest.entries = kept;
        for old_id in removed_ids {
            if old_id != id && safe_backup_component(&old_id) {
                let old_path = dir.join(format!("{old_id}.sco"));
                let _ = std::fs::remove_file(&old_path);
            }
        }
    }
    manifest.version = 1;
    if let Err(e) = write_backup_manifest(&dir, &manifest) {
        // Remove the just-created copy: without a manifest entry it would be
        // untracked, and the caller aborts the target write.
        let _ = std::fs::remove_file(&path);
        return Err(e);
    }
    Ok(id)
}

fn scene_backup_list_inner(root: &str, scene_id: &str) -> Result<SceneBackupListOut, String> {
    validate_scene_id(scene_id)?;
    let root_path = Path::new(root);
    if !root_path.is_dir() {
        return Err(format!("SCENE_ROOT_MISSING: {root} bir klasör değil"));
    }
    let root_canon = root_path
        .canonicalize()
        .map_err(|e| format!("SCENE_ROOT_MISSING: {root}: {e}"))?;
    let dir = backup_dir(&root_canon);
    let original_rel = format!("assets/scenes/{scene_id}.sco");
    let manifest = read_backup_manifest(&dir);
    let mut entries: Vec<SceneBackupEntryOut> = manifest
        .entries
        .into_iter()
        .filter(|e| {
            e.original_rel == original_rel
                && dir.join(format!("{}.sco", e.id)).is_file()
        })
        .map(|e| SceneBackupEntryOut {
            id: e.id,
            created_at: e.created_at,
            sha256: e.sha256,
            bytes: e.bytes,
            reason: e.reason,
            version: e.version,
            object_count: e.object_count,
        })
        .collect();
    entries.reverse();
    Ok(SceneBackupListOut {
        scene_id: scene_id.to_string(),
        rel_dir: format!(".uw-studio/backups/{BACKUP_TOOL_SCENES}"),
        entries,
    })
}

/// Resolves and guards the only writable target: `<root>/assets/scenes/<id>.sco`.
fn guarded_target(root_canon: &Path, scene_id: &str) -> Result<(PathBuf, String), String> {
    validate_scene_id(scene_id)?;
    let rel = format!("assets/scenes/{scene_id}.sco");
    let target = root_canon
        .join("assets")
        .join("scenes")
        .join(format!("{scene_id}.sco"));
    // Nearest existing ancestor must resolve inside the workspace root.
    let mut anc = target.parent().map(Path::to_path_buf);
    while let Some(p) = anc.clone() {
        if p.exists() {
            let canon = p
                .canonicalize()
                .map_err(|e| format!("SCENE_BAD_PATH: {rel}: {e}"))?;
            if !canon.starts_with(root_canon) {
                return Err(format!(
                    "SCENE_BAD_PATH: {rel} çalışma alanı dışına çıkıyor"
                ));
            }
            if canon
                .to_string_lossy()
                .replace('\\', "/")
                .split('/')
                .any(|seg| seg.eq_ignore_ascii_case("Module_system 1.171"))
            {
                return Err(format!(
                    "SCENE_BAD_PATH: Module System klasörü hedef olamaz: {rel}"
                ));
            }
            break;
        }
        anc = p.parent().map(Path::to_path_buf);
    }
    if let Ok(meta) = std::fs::symlink_metadata(&target) {
        if meta.file_type().is_symlink() {
            return Err(format!("SCENE_BAD_PATH: hedef sembolik bağ olamaz: {rel}"));
        }
        let canon = target
            .canonicalize()
            .map_err(|e| format!("SCENE_BAD_PATH: {rel}: {e}"))?;
        if !canon.starts_with(root_canon) {
            return Err(format!(
                "SCENE_BAD_PATH: {rel} çalışma alanı dışına çıkıyor"
            ));
        }
    }
    let target_s = target.to_string_lossy().into_owned();
    crate::platform::ensure_write_allowed(&target_s)
        .map_err(|e| format!("SCENE_BAD_PATH: {e}"))?;
    if target_s
        .replace('\\', "/")
        .split('/')
        .any(|seg| seg.eq_ignore_ascii_case("SceneObj") || seg.eq_ignore_ascii_case("Module_system 1.171"))
    {
        return Err(format!("SCENE_BAD_PATH: yasak hedef: {rel}"));
    }
    Ok((target, rel))
}

fn atomic_write_verified(target: &Path, bytes: &[u8]) -> Result<(), String> {
    crate::platform::ensure_write_allowed(&target.to_string_lossy())
        .map_err(|e| format!("SCENE_BAD_PATH: {e}"))?;
    crate::platform::write_file_atomically(target, bytes)
        .map_err(|e| format!("SCENE_WRITE_FAILED: yazılamadı ({e}); hedef dosya değişmedi"))?;
    let back = std::fs::read(target)
        .map_err(|e| format!("SCENE_VERIFY_FAILED: yazılan dosya geri okunamadı ({e})"))?;
    if back != bytes {
        return Err(
            "SCENE_VERIFY_FAILED: diskteki baytlar yazılanla aynı değil; yedekten geri yükleyin"
                .to_string(),
        );
    }
    Ok(())
}

fn drop_open_docs_for_rel(rel: &str) -> Result<(), String> {
    let mut guard = lock_docs()?;
    guard.retain(|_, d| d.rel != rel);
    Ok(())
}

/// Refuses a whole-file replacement (restore/import/adopt) while an open
/// session for the same file has unsaved edits; the caller must save or close
/// the document first so the dirty guard is never bypassed.
fn ensure_no_dirty_open(rel: &str) -> Result<(), String> {
    let guard = lock_docs()?;
    let dirty = guard.values().any(|d| {
        d.rel == rel
            && d.session
                .as_ref()
                .map(|s| s.edit.snapshot() != s.saved)
                .unwrap_or(false)
    });
    if dirty {
        return Err(
            "SCENE_DIRTY: açık sahnede kaydedilmemiş değişiklikler var; önce kaydedin (Ctrl+S) ya da belgeyi kapatın"
                .to_string(),
        );
    }
    Ok(())
}

pub(crate) fn scene_save_inner(
    doc_id: &str,
    expected_sha256: Option<&str>,
    accept_warnings: bool,
    overwrite_disk: bool,
    allow_create: bool,
) -> Result<SceneSaveOut, String> {
    let mut guard = lock_docs()?;
    let doc = guard
        .get_mut(doc_id)
        .ok_or_else(|| "SCENE_DOC_CLOSED: sahne oturumu kapalı ya da bulunamadı".to_string())?;
    let StoredDoc {
        file,
        session,
        approx_bytes,
        ..
    } = doc;
    let sess = session
        .as_mut()
        .ok_or_else(|| "SCENE_READONLY: bu belge salt okurdur; kaydedilemez".to_string())?;

    // 1. Validate candidate + writer invariants.
    let candidate = sess
        .edit
        .build_candidate()
        .map_err(|e| format!("SCENE_VALIDATION: iç doğrulama başarısız, dosya değişmedi: {e}"))?;
    let parsed_candidate = parse_sco(&candidate);
    let findings: Vec<Finding> = parsed_candidate.findings.clone();
    let errors = findings
        .iter()
        .filter(|f| f.severity == Severity::Error)
        .count();
    let warnings = findings
        .iter()
        .filter(|f| f.severity == Severity::Warning)
        .count();
    if errors > 0 {
        return Err(format!(
            "SCENE_VALIDATION: {errors} hata var; dosya değişmedi. Teşhis sekmesinden düzeltin."
        ));
    }
    if warnings > 0 && !accept_warnings {
        return Err(format!(
            "SCENE_WARNINGS: {warnings} uyarı var; onay gerekli"
        ));
    }

    // 2. Target guard (only assets/scenes/<id>.sco under the workspace root).
    let (target, rel) = guarded_target(&sess.root, &sess.scene_id)?;
    if rel != sess.rel {
        return Err(format!(
            "SCENE_BAD_PATH: oturum yolu ({}) hedefle ({rel}) uyuşmuyor",
            sess.rel
        ));
    }
    let expected = expected_sha256.unwrap_or(sess.base_sha.as_str());

    // 3. Read current disk state + conflict check + mandatory backup.
    let mut backup_id: Option<String> = None;
    let old_sha: Option<String>;
    match std::fs::read(&target) {
        Ok(disk) => {
            let disk_sha = sha256_hex(&disk);
            if disk_sha != expected && !overwrite_disk {
                return Err(format!(
                    "SCENE_CONFLICT: disk değişti; diskSha={disk_sha}; diskSize={}",
                    disk.len()
                ));
            }
            let reason = if disk_sha == expected {
                "save"
            } else if expected.is_empty() {
                "save"
            } else {
                "conflict-overwrite"
            };
            let disk_file = parse_sco(&disk);
            let disk_version = disk_file.version.map(|v| v.code());
            let disk_objects = Some(disk_file.objects.len());
            let id = store_backup(
                &sess.root,
                &sess.scene_id,
                &sess.rel,
                &disk,
                reason,
                disk_version,
                disk_objects,
            )?;
            backup_id = Some(id);
            old_sha = Some(disk_sha);
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            if !allow_create {
                return Err(
                    "SCENE_MISSING: dosya diskte yok; yeniden oluşturmak için açık onay gerekli"
                        .to_string(),
                );
            }
            // Explicit allow_create ("Evet, yedeksiz oluştur") recreates the
            // missing target; no backup exists because there is no old file.
            old_sha = None;
        }
        Err(e) => {
            return Err(format!(
                "SCENE_IO: hedef okunamadı ({e}); dosyaya dokunulmadı"
            ));
        }
    }
    let _ = old_sha;

    // 4. Atomic write + read-back verification.
    atomic_write_verified(&target, &candidate)?;
    let new_sha = sha256_hex(&candidate);

    // 5. Update session baseline + saved snapshot (history is kept).
    sess.base_sha = new_sha.clone();
    sess.saved = sess.edit.snapshot();
    let saved_at = utc_compact_timestamp();
    let _ = approx_bytes;
    let state = build_state(doc_id, file, sess);
    Ok(SceneSaveOut {
        ok: true,
        bytes_written: candidate.len(),
        sha256: new_sha,
        backup_id,
        findings: findings.iter().map(finding_out).collect(),
        warnings,
        errors,
        saved_at,
        state,
    })
}

pub(crate) fn scene_restore_backup_inner(
    root: &str,
    scene_id: &str,
    backup_id: &str,
    expected_sha256: Option<&str>,
    force: bool,
) -> Result<SceneRestoreOut, String> {
    validate_scene_id(scene_id)?;
    if !safe_backup_component(backup_id) || backup_id.contains('.') {
        return Err(format!("SCENE_BAD_BACKUP_ID: geçersiz yedek kimliği: {backup_id}"));
    }
    let root_path = Path::new(root);
    if !root_path.is_dir() {
        return Err(format!("SCENE_ROOT_MISSING: {root} bir klasör değil"));
    }
    let root_canon = root_path
        .canonicalize()
        .map_err(|e| format!("SCENE_ROOT_MISSING: {root}: {e}"))?;
    let dir = backup_dir(&root_canon);
    let manifest = read_backup_manifest(&dir);
    let original_rel = format!("assets/scenes/{scene_id}.sco");
    let entry = manifest
        .entries
        .iter()
        .find(|e| e.id == backup_id && e.original_rel == original_rel)
        .ok_or_else(|| format!("SCENE_BACKUP_NOT_FOUND: yedek bulunamadı: {backup_id}"))?
        .clone();
    let backup_path = dir.join(format!("{backup_id}.sco"));
    let bytes = std::fs::read(&backup_path)
        .map_err(|e| format!("SCENE_BACKUP_CORRUPT: yedek okunamadı ({e})"))?;
    let sha = sha256_hex(&bytes);
    if sha != entry.sha256 || bytes.len() != entry.bytes {
        return Err(
            "SCENE_BACKUP_CORRUPT: yedek dosyası özeti manifest ile uyuşmuyor".to_string(),
        );
    }
    let parsed = parse_sco(&bytes);
    if !parsed.is_parseable() && !force {
        return Err(
            "SCENE_BACKUP_CORRUPT: yedek geçerli bir SCO değil (bozuk). Zorla geri yüklemek ayrı onay ister."
                .to_string(),
        );
    }
    let (target, rel) = guarded_target(&root_canon, scene_id)?;
    ensure_no_dirty_open(&rel)?;
    let mut pre_backup_id = None;
    if let Ok(disk) = std::fs::read(&target) {
        let disk_sha = sha256_hex(&disk);
        if let Some(exp) = expected_sha256 {
            if exp != disk_sha {
                return Err(format!(
                    "SCENE_CONFLICT: disk değişti; diskSha={disk_sha}; diskSize={}",
                    disk.len()
                ));
            }
        }
        let disk_file = parse_sco(&disk);
        pre_backup_id = Some(store_backup(
            &root_canon,
            scene_id,
            &rel,
            &disk,
            "pre-restore",
            disk_file.version.map(|v| v.code()),
            Some(disk_file.objects.len()),
        )?);
    } else if std::fs::symlink_metadata(&target).is_ok() {
        return Err("SCENE_IO: hedef okunamadı".to_string());
    }
    atomic_write_verified(&target, &bytes)?;
    drop_open_docs_for_rel(&rel)?;
    Ok(SceneRestoreOut {
        ok: true,
        sha256: sha,
        bytes_written: bytes.len(),
        pre_restore_backup_id: pre_backup_id,
        version: parsed.version.map(|v| v.code()),
    })
}

pub(crate) fn scene_import_inner(
    root: &str,
    scene_id: &str,
    src_path: &str,
    expected_target_sha: Option<&str>,
    overwrite: bool,
) -> Result<SceneImportOut, String> {
    validate_scene_id(scene_id)?;
    let root_path = Path::new(root);
    if !root_path.is_dir() {
        return Err(format!("SCENE_ROOT_MISSING: {root} bir klasör değil"));
    }
    let root_canon = root_path
        .canonicalize()
        .map_err(|e| format!("SCENE_ROOT_MISSING: {root}: {e}"))?;
    let src_trim = src_path.trim();
    if src_trim.is_empty() {
        return Err("SCENE_BAD_PATH: kaynak dosya yolu boş".to_string());
    }
    if crate::platform::path_is_in_kit(src_trim) {
        return Err("SCENE_BAD_PATH: Module System klasöründen içe alma yapılamaz".to_string());
    }
    let src = PathBuf::from(src_trim);
    if !src.is_file() {
        return Err(format!("SCENE_FILE_MISSING: kaynak dosya bulunamadı: {src_trim}"));
    }
    let meta = std::fs::metadata(&src).map_err(|e| format!("SCENE_IO: kaynak okunamadı ({e})"))?;
    if meta.len() > MAX_SCO_BYTES as u64 {
        return Err(format!(
            "SCENE_TOO_LARGE: kaynak {} bayt; sınır {MAX_SCO_BYTES} bayt",
            meta.len()
        ));
    }
    let bytes = std::fs::read(&src).map_err(|e| format!("SCENE_IO: kaynak okunamadı ({e})"))?;
    let parsed = parse_sco(&bytes);
    if !parsed.is_parseable() {
        let reason = match &parsed.detected {
            Detect::NotSco { reason } => reason.clone(),
            Detect::Malformed { findings } => findings
                .first()
                .map(|f| f.message.clone())
                .unwrap_or_else(|| "bozuk/kesik SCO".to_string()),
            other => format!("tanınmayan biçim ({})", other.kind()),
        };
        return Err(format!(
            "SCENE_NOT_SCO: kaynak geçerli bir .sco değil: {reason}"
        ));
    }
    let (target, rel) = guarded_target(&root_canon, scene_id)?;
    ensure_no_dirty_open(&rel)?;
    let mut backup_id = None;
    if let Ok(disk) = std::fs::read(&target) {
        let disk_sha = sha256_hex(&disk);
        if let Some(exp) = expected_target_sha {
            if exp != disk_sha && !overwrite {
                return Err(format!(
                    "SCENE_CONFLICT: disk değişti; diskSha={disk_sha}; diskSize={}",
                    disk.len()
                ));
            }
        } else if !overwrite {
            return Err(
                "SCENE_EXISTS: hedef dosya zaten var; üzerine yazmak için onay gerekli".to_string(),
            );
        }
        let disk_file = parse_sco(&disk);
        backup_id = Some(store_backup(
            &root_canon,
            scene_id,
            &rel,
            &disk,
            "import",
            disk_file.version.map(|v| v.code()),
            Some(disk_file.objects.len()),
        )?);
    } else if std::fs::symlink_metadata(&target).is_ok() {
        return Err("SCENE_IO: hedef okunamadı".to_string());
    }
    // Ensure parent directories exist inside the root (guarded above).
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("SCENE_IO: klasör oluşturulamadı ({e})"))?;
    }
    atomic_write_verified(&target, &bytes)?;
    drop_open_docs_for_rel(&rel)?;
    Ok(SceneImportOut {
        target_rel: rel,
        sha256: sha256_hex(&bytes),
        bytes_written: bytes.len(),
        version: parsed.version.map(|v| v.code()),
        object_count: parsed.objects.len(),
        backup_id,
    })
}

pub(crate) fn scene_edit_mode_adopt_inner(
    root: &str,
    scene_id: &str,
    exe_path: Option<&str>,
    module_name: Option<&str>,
    baseline_sha: Option<&str>,
    source: &str,
) -> Result<SceneAdoptOut, String> {
    validate_scene_id(scene_id)?;
    if source != "installed" {
        return Err(format!(
            "SCENE_BAD_REQUEST: desteklenmeyen içe alma kaynağı: '{source}' (installed)"
        ));
    }
    let root_path = Path::new(root);
    if !root_path.is_dir() {
        return Err(format!("SCENE_ROOT_MISSING: {root} bir klasör değil"));
    }
    let root_canon = root_path
        .canonicalize()
        .map_err(|e| format!("SCENE_ROOT_MISSING: {root}: {e}"))?;
    let probe = scene_edit_mode_probe_inner(root, scene_id, exe_path, module_name)?;
    if probe.installed_path.is_empty() || !probe.installed_exists {
        return Err(
            "SCENE_ADOPT_MISSING: kurulu modülde SceneObj/scn_<id>.sco bulunamadı; önce Derle (kurulum) ya da modül adını kontrol edin"
                .to_string(),
        );
    }
    let src = PathBuf::from(&probe.installed_path);
    let meta = std::fs::metadata(&src).map_err(|e| format!("SCENE_IO: kurulu dosya okunamadı ({e})"))?;
    if meta.len() > MAX_SCO_BYTES as u64 {
        return Err(format!(
            "SCENE_TOO_LARGE: kurulu dosya {} bayt; sınır {MAX_SCO_BYTES} bayt",
            meta.len()
        ));
    }
    let bytes = std::fs::read(&src).map_err(|e| format!("SCENE_IO: kurulu dosya okunamadı ({e})"))?;
    let parsed = parse_sco(&bytes);
    if !parsed.is_parseable() {
        let reason = match &parsed.detected {
            Detect::NotSco { reason } => reason.clone(),
            Detect::Malformed { findings } => findings
                .first()
                .map(|f| f.message.clone())
                .unwrap_or_else(|| "bozuk/kesik SCO".to_string()),
            other => format!("tanınmayan biçim ({})", other.kind()),
        };
        return Err(format!(
            "SCENE_NOT_SCO: kurulu dosya geçerli bir .sco değil: {reason}"
        ));
    }
    let (target, rel) = guarded_target(&root_canon, scene_id)?;
    ensure_no_dirty_open(&rel)?;
    let mut backup_id = None;
    let mut objects_from = 0usize;
    let mut version_from = None;
    let mut disk_sha: Option<String> = None;
    match std::fs::read(&target) {
        Ok(disk) => {
            let sha = sha256_hex(&disk);
            disk_sha = Some(sha);
            let disk_file = parse_sco(&disk);
            objects_from = disk_file.objects.len();
            version_from = disk_file.version.map(|v| v.code());
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("SCENE_IO: hedef okunamadı ({e})")),
    }
    if let Some(base) = baseline_sha {
        if !base.is_empty() && disk_sha.as_deref() != Some(base) {
            return Err(format!(
                "SCENE_CONFLICT: kaynak dosya temel özetten farklı; diskSha={}; diskSize={}",
                disk_sha.as_deref().unwrap_or("yok"),
                std::fs::metadata(&target).map(|m| m.len()).unwrap_or(0)
            ));
        }
    }
    if let Ok(disk) = std::fs::read(&target) {
        let disk_file = parse_sco(&disk);
        backup_id = Some(store_backup(
            &root_canon,
            scene_id,
            &rel,
            &disk,
            "editmode-import",
            disk_file.version.map(|v| v.code()),
            Some(disk_file.objects.len()),
        )?);
    }
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("SCENE_IO: klasör oluşturulamadı ({e})"))?;
    }
    atomic_write_verified(&target, &bytes)?;
    drop_open_docs_for_rel(&rel)?;
    Ok(SceneAdoptOut {
        imported: true,
        sha256: sha256_hex(&bytes),
        bytes_written: bytes.len(),
        backup_id,
        version: parsed.version.map(|v| v.code()),
        object_count: parsed.objects.len(),
        diff: SceneAdoptDiffOut {
            objects_from,
            objects_to: parsed.objects.len(),
            version_from,
            version_to: parsed.version.map(|v| v.code()),
        },
    })
}

// ---------------------------------------------------------------------------
// S19d: AI OBJ, heightmap PNG+JSON, prefab export/import (P2-D2/D3)
// ---------------------------------------------------------------------------

/// Atomic export write: refuses the kit/SceneObj paths, creates parents,
/// writes temp+sync+rename and reads the bytes back for verification.
fn write_export_file(dest: &str, bytes: &[u8]) -> Result<String, String> {
    let trimmed = dest.trim();
    if trimmed.is_empty() {
        return Err("SCENE_BAD_PATH: dışa aktarma hedefi boş".to_string());
    }
    if crate::platform::path_is_in_kit(trimmed)
        || trimmed
            .replace('\\', "/")
            .split('/')
            .any(|seg| seg.eq_ignore_ascii_case("SceneObj"))
    {
        return Err(format!("SCENE_BAD_PATH: yasak dışa aktarma hedefi: {trimmed}"));
    }
    crate::platform::ensure_write_allowed(trimmed)
        .map_err(|e| format!("SCENE_BAD_PATH: {e}"))?;
    let path = Path::new(trimmed);
    if path.is_dir() {
        return Err(format!(
            "SCENE_BAD_PATH: hedef bir klasör: {}",
            path.display()
        ));
    }
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("SCENE_IO: klasör oluşturulamadı ({e})"))?;
        }
    }
    crate::platform::write_file_atomically(path, bytes)
        .map_err(|e| format!("SCENE_WRITE_FAILED: dışa aktarma yazılamadı ({e}); hedef değişmedi"))?;
    let back = std::fs::read(path)
        .map_err(|e| format!("SCENE_VERIFY_FAILED: dışa aktarılan dosya geri okunamadı ({e})"))?;
    if back != bytes {
        return Err(
            "SCENE_VERIFY_FAILED: dışa aktarılan dosya yazılanla aynı değil".to_string(),
        );
    }
    Ok(path.to_string_lossy().into_owned())
}

fn read_export_source(path: &str, max: usize, what: &str) -> Result<Vec<u8>, String> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err(format!("SCENE_BAD_PATH: {what} yolu boş"));
    }
    if crate::platform::path_is_in_kit(trimmed) {
        return Err(format!(
            "SCENE_BAD_PATH: Module System klasöründen {what} okunamaz"
        ));
    }
    let p = Path::new(trimmed);
    let meta = std::fs::metadata(p).map_err(|e| format!("SCENE_FILE_MISSING: {what} okunamadı ({e})"))?;
    if !meta.is_file() {
        return Err(format!("SCENE_FILE_MISSING: {what} bir dosya değil"));
    }
    if meta.len() > max as u64 {
        return Err(format!(
            "SCENE_TOO_LARGE: {what} {} bayt; sınır {max} bayt",
            meta.len()
        ));
    }
    std::fs::read(p).map_err(|e| format!("SCENE_IO: {what} okunamadı ({e})"))
}

fn decode_png_input(png_b64: Option<&str>, png_path: Option<&str>) -> Result<Vec<u8>, String> {
    if let Some(b64) = png_b64 {
        let trimmed = b64.trim();
        let payload = trimmed
            .strip_prefix("data:image/png;base64,")
            .unwrap_or(trimmed);
        if payload.is_empty() {
            return Err("SCENE_BAD_REQUEST: PNG verisi boş".to_string());
        }
        return base64::engine::general_purpose::STANDARD
            .decode(payload)
            .map_err(|e| format!("SCENE_BAD_REQUEST: PNG base64 çözülemedi ({e})"));
    }
    if let Some(path) = png_path {
        return read_export_source(path, MAX_SCO_BYTES, "heightmap PNG");
    }
    Err("SCENE_BAD_REQUEST: PNG verisi ya da yolu gerekli".to_string())
}

fn scene_ai_obj_export_inner(
    doc_id: &str,
    dest_path: Option<&str>,
) -> Result<SceneTextFileOut, String> {
    let guard = lock_docs()?;
    let doc = guard
        .get(doc_id)
        .ok_or_else(|| "SCENE_DOC_CLOSED: sahne oturumu kapalı ya da bulunamadı".to_string())?;
    let sess = doc
        .session
        .as_ref()
        .ok_or_else(|| "SCENE_READONLY: bu belge salt okurdur; dışa aktarılamaz".to_string())?;
    let text = sess.edit.export_ai_obj_text().map_err(|e| e.to_string())?;
    let bytes = text.as_bytes().to_vec();
    let sha = sha256_hex(&bytes);
    let wrote_path = match dest_path {
        Some(p) => Some(write_export_file(p, &bytes)?),
        None => None,
    };
    Ok(SceneTextFileOut {
        bytes: bytes.len(),
        text,
        sha256: sha,
        wrote_path,
    })
}

fn scene_ai_obj_import_inner(
    doc_id: &str,
    obj_text: Option<&str>,
    src_path: Option<&str>,
    apply: bool,
) -> Result<SceneAiObjImportOut, String> {
    let text = match obj_text {
        Some(t) => t.to_string(),
        None => {
            let path = src_path.ok_or_else(|| {
                "SCENE_BAD_REQUEST: OBJ metni ya da kaynak dosya yolu gerekli".to_string()
            })?;
            let bytes = read_export_source(path, MAX_AI_OBJ_BYTES, "OBJ dosyası")?;
            String::from_utf8(bytes)
                .map_err(|_| "SCENE_BAD_REQUEST: OBJ dosyası geçerli UTF-8 değil".to_string())?
        }
    };
    let parsed = parse_ai_obj(&text).map_err(|e| e.to_string())?;
    let mut guard = lock_docs()?;
    let doc = guard
        .get_mut(doc_id)
        .ok_or_else(|| "SCENE_DOC_CLOSED: sahne oturumu kapalı ya da bulunamadı".to_string())?;
    let StoredDoc {
        file, session, ..
    } = doc;
    let sess = session
        .as_mut()
        .ok_or_else(|| "SCENE_READONLY: bu belge salt okurdur; içe aktarılamaz".to_string())?;
    let (matches, same, different) = match sess.edit.ai_mesh() {
        Some(mesh) => {
            let m = obj_matches_ai_topology(&parsed, mesh);
            let (s, d) = obj_topology_diff(&parsed, mesh);
            (m, s, d)
        }
        None => (false, 0, 0),
    };
    if !apply {
        let message = if matches {
            "OBJ topolojisi mevcut AI mesh ile aynı; yalnız köşe konumları içe alınabilir.".to_string()
        } else {
            format!(
                "OBJ topolojisi mevcut AI mesh ile aynı değil (aynı yüz {same}, farklı {different}). Topoloji değişimi kapalı: {AI_TOPOLOGY_GATE_REASON_TR}"
            )
        };
        return Ok(SceneAiObjImportOut {
            applied: false,
            changed: 0,
            ignored_records: parsed.ignored_records,
            vertices: parsed.vertices.len(),
            faces: parsed.faces.len(),
            topology_matches: matches,
            message,
        });
    }
    let before = sess.edit.snapshot();
    let (changed, ignored) = sess
        .edit
        .import_ai_obj_positions(&text)
        .map_err(|e| e.to_string())?;
    if changed > 0 {
        push_history(
            sess,
            format!("OBJ köşe konumu içe al ({changed} köşe)"),
            before,
        );
    }
    let _ = build_state(doc_id, file, sess);
    Ok(SceneAiObjImportOut {
        applied: true,
        changed,
        ignored_records: ignored,
        vertices: parsed.vertices.len(),
        faces: parsed.faces.len(),
        topology_matches: true,
        message: format!("{changed} köşe konumu içe alındı; kenar/yüz verisi değişmedi."),
    })
}

fn scene_heightmap_export_inner(
    doc_id: &str,
    dest_path: Option<&str>,
) -> Result<SceneHeightmapExportOut, String> {
    let guard = lock_docs()?;
    let doc = guard
        .get(doc_id)
        .ok_or_else(|| "SCENE_DOC_CLOSED: sahne oturumu kapalı ya da bulunamadı".to_string())?;
    let sess = doc
        .session
        .as_ref()
        .ok_or_else(|| "SCENE_READONLY: bu belge salt okurdur; dışa aktarılamaz".to_string())?;
    let (png, meta_json) = sess.edit.export_heightmap().map_err(|e| e.to_string())?;
    let meta = parse_heightmap_meta(&meta_json).map_err(|e| e.to_string())?;
    let mut wrote_path = None;
    let mut wrote_meta_path = None;
    if let Some(dest) = dest_path {
        let trimmed = dest.trim();
        if trimmed.is_empty() {
            return Err("SCENE_BAD_PATH: dışa aktarma hedefi boş".to_string());
        }
        let wrote = write_export_file(trimmed, &png)?;
        let meta_path = Path::new(trimmed).with_extension("json");
        let wrote_meta = write_export_file(
            &meta_path.to_string_lossy(),
            meta_json.as_bytes(),
        )?;
        wrote_path = Some(wrote);
        wrote_meta_path = Some(wrote_meta);
    }
    Ok(SceneHeightmapExportOut {
        png_b64: base64::engine::general_purpose::STANDARD.encode(&png),
        png_bytes: png.len(),
        png_sha256: sha256_hex(&png),
        meta_json,
        width: meta.width,
        height: meta.height,
        min_height: meta.min_height,
        max_height: meta.max_height,
        wrote_path,
        wrote_meta_path,
    })
}

fn scene_heightmap_import_inner(
    doc_id: &str,
    png_b64: Option<&str>,
    png_path: Option<&str>,
    meta_json: Option<&str>,
    meta_path: Option<&str>,
    apply: bool,
    confirm: bool,
) -> Result<SceneHeightmapImportOut, String> {
    let png = decode_png_input(png_b64, png_path)?;
    let meta_text = match meta_json {
        Some(t) => t.to_string(),
        None => {
            let path = meta_path.ok_or_else(|| {
                "SCENE_BAD_REQUEST: heightmap JSON üst verisi ya da yolu gerekli".to_string()
            })?;
            let bytes = read_export_source(path, 64 * 1024, "heightmap JSON")?;
            String::from_utf8(bytes)
                .map_err(|_| "SCENE_BAD_REQUEST: heightmap JSON geçerli UTF-8 değil".to_string())?
        }
    };
    let meta = parse_heightmap_meta(&meta_text).map_err(|e| e.to_string())?;
    let decoded = decode_png_gray(&png).map_err(|e| e.to_string())?;
    if decoded.width != meta.width || decoded.height != meta.height {
        return Err(format!(
            "SCO-E-HEIGHTMAP-SIZE: PNG boyutu {}×{} üst veriyle ({}×{}) uyuşmuyor",
            decoded.width, decoded.height, meta.width, meta.height
        ));
    }
    let (cells, clipped) = heightmap_to_elevation(&decoded.samples, &meta)
        .map_err(|e| e.to_string())?;
    if !apply {
        return Ok(SceneHeightmapImportOut {
            applied: false,
            changed: 0,
            clipped,
            width: meta.width,
            height: meta.height,
            min_height: meta.min_height,
            max_height: meta.max_height,
            cells: cells.len(),
            message: format!(
                "Heightmap hazır: {}×{}, {} hücre, {} hücre güvenli sınırda kırpılacak. Uygulamak için onay gerekli.",
                meta.width,
                meta.height,
                cells.len(),
                clipped
            ),
        });
    }
    if !confirm {
        return Err(
            "SCENE_CONFIRM_REQUIRED: heightmap içe aktarma tüm yükseklik katmanını değiştirir; açık onay gerekli"
                .to_string(),
        );
    }
    let mut guard = lock_docs()?;
    let doc = guard
        .get_mut(doc_id)
        .ok_or_else(|| "SCENE_DOC_CLOSED: sahne oturumu kapalı ya da bulunamadı".to_string())?;
    let StoredDoc {
        file, session, ..
    } = doc;
    let sess = session
        .as_mut()
        .ok_or_else(|| "SCENE_READONLY: bu belge salt okurdur; içe aktarılamaz".to_string())?;
    let before = sess.edit.snapshot();
    let (changed, clipped) = sess
        .edit
        .import_heightmap(&png, &meta_text)
        .map_err(|e| e.to_string())?;
    if changed > 0 {
        push_history(
            sess,
            format!("Heightmap içe al ({changed} hücre)"),
            before,
        );
    }
    let _ = build_state(doc_id, file, sess);
    Ok(SceneHeightmapImportOut {
        applied: true,
        changed,
        clipped,
        width: meta.width,
        height: meta.height,
        min_height: meta.min_height,
        max_height: meta.max_height,
        cells: cells.len(),
        message: format!(
            "{changed} yükseklik hücresi içe alındı ({} hücre kırpıldı).",
            clipped
        ),
    })
}

fn scene_prefab_export_inner(
    doc_id: &str,
    ids: &[u32],
    name: &str,
    anchor: Option<[f32; 3]>,
    dest_path: Option<&str>,
) -> Result<SceneTextFileOut, String> {
    let guard = lock_docs()?;
    let doc = guard
        .get(doc_id)
        .ok_or_else(|| "SCENE_DOC_CLOSED: sahne oturumu kapalı ya da bulunamadı".to_string())?;
    let sess = doc
        .session
        .as_ref()
        .ok_or_else(|| "SCENE_READONLY: bu belge salt okurdur; dışa aktarılamaz".to_string())?;
    let text = sess
        .edit
        .export_prefab(ids, name, anchor)
        .map_err(|e| e.to_string())?;
    let bytes = text.as_bytes().to_vec();
    let sha = sha256_hex(&bytes);
    let wrote_path = match dest_path {
        Some(p) => Some(write_export_file(p, &bytes)?),
        None => None,
    };
    Ok(SceneTextFileOut {
        bytes: bytes.len(),
        text,
        sha256: sha,
        wrote_path,
    })
}

fn scene_prefab_apply_inner(
    doc_id: &str,
    prefab_json: Option<&str>,
    src_path: Option<&str>,
    at: [f32; 3],
) -> Result<SceneApplyOut, String> {
    let text = match prefab_json {
        Some(t) => t.to_string(),
        None => {
            let path = src_path.ok_or_else(|| {
                "SCENE_BAD_REQUEST: prefab JSON metni ya da kaynak dosya yolu gerekli".to_string()
            })?;
            let bytes = read_export_source(path, 8 * 1024 * 1024, "prefab dosyası")?;
            String::from_utf8(bytes)
                .map_err(|_| "SCENE_BAD_REQUEST: prefab dosyası geçerli UTF-8 değil".to_string())?
        }
    };
    let mut guard = lock_docs()?;
    let doc = guard
        .get_mut(doc_id)
        .ok_or_else(|| "SCENE_DOC_CLOSED: sahne oturumu kapalı ya da bulunamadı".to_string())?;
    let StoredDoc {
        file, session, ..
    } = doc;
    let sess = session
        .as_mut()
        .ok_or_else(|| "SCENE_READONLY: bu belge salt okurdur; düzenlenemez".to_string())?;
    let before = sess.edit.snapshot();
    let added = sess.edit.apply_prefab(&text, at).map_err(|e| e.to_string())?;
    let redo_cleared = if !added.is_empty() {
        push_history(
            sess,
            format!("Prefab yerleştir ({} nesne)", added.len()),
            before,
        )
    } else {
        false
    };
    let state = build_state(doc_id, file, sess);
    Ok(SceneApplyOut {
        state,
        added,
        redo_cleared,
    })
}

fn open_dto(
    file: &ScoFile,
    rel_path: &str,
    size: u64,
    sha: Option<String>,
    doc_id: &str,
) -> SceneOpenOut {
    let (reason, detect_reason) = reason_for(file);
    let counts = file.type_counts();
    let file_name = rel_path
        .rsplit('/')
        .next()
        .unwrap_or(rel_path)
        .to_string();
    SceneOpenOut {
        doc_id: doc_id.to_string(),
        writable: false,
        reason,
        detect_reason,
        detect: file.detected.kind().to_string(),
        version: file.version.map(|v| v.code()),
        rel_path: rel_path.to_string(),
        file_name,
        size,
        sha256: sha,
        summary: SceneSummaryOut {
            object_count: file.objects.len(),
            type_counts: SceneTypeCountsOut {
                prop: counts.prop,
                entry: counts.entry,
                item: counts.item,
                unused: counts.unused,
                plant: counts.plant,
                passage: counts.passage,
                unknown: counts.unknown,
            },
            negative_scale_count: file.negative_scale_count(),
            non_unit_scale_count: file.non_unit_scale_count(),
            ai: ai_summary(file),
            terrain: terrain_summary(file),
            tail_bytes: file.tail_bytes,
        },
        objects: file.objects.iter().map(object_out).collect(),
        findings: file.findings.iter().map(finding_out).collect(),
        capabilities: SceneCapabilitiesOut {
            edit_objects: false,
            edit_ai_vertices: false,
            edit_ai_topology: false,
            edit_terrain_texture: false,
            edit_terrain_color: false,
            edit_terrain_elevation: false,
            save: false,
            edit_terrain_color_reason: Some(color_gate_reason()),
            edit_ai_topology_reason: Some(ai_topology_gate_reason()),
        },
        ai: ai_info_for(None, file),
    }
}

fn read_sco_bytes(abs: &Path) -> Result<(Option<Vec<u8>>, ScoFile, u64, Option<String>), String> {
    let meta = std::fs::metadata(abs).map_err(|e| format!("{}: {e}", abs.display()))?;
    let size = meta.len();
    if size > MAX_SCO_BYTES as u64 {
        return Ok((None, ScoFile::too_large(size as usize), size, None));
    }
    let bytes = std::fs::read(abs).map_err(|e| format!("{}: {e}", abs.display()))?;
    let sha = Some(sha256_hex(&bytes));
    let file = parse_sco(&bytes);
    Ok((Some(bytes), file, size, sha))
}

pub(crate) fn scene_open_inner(
    root: &str,
    rel_path: Option<&str>,
    scene_id: Option<&str>,
) -> Result<SceneOpenOut, String> {
    let root_path = Path::new(root);
    if !root_path.is_dir() {
        return Err(format!("SCENE_ROOT_MISSING: {root} bir klasör değil"));
    }
    let root_canon = root_path
        .canonicalize()
        .map_err(|e| format!("SCENE_ROOT_MISSING: {root}: {e}"))?;
    let (abs, rel) = resolve_scene_path(&root_canon, rel_path, scene_id)?;
    let (bytes_opt, file, size, sha) = read_sco_bytes(&abs)?;
    let doc_id = format!(
        "{}",
        &sha256_hex(format!("{rel}|{}|{size}", sha.as_deref().unwrap_or("")).as_bytes())[..16]
    );

    // Decide editability: exact compiler source path + clean v2/v3/v4 file.
    let mut editable: Option<EditableSession> = None;
    let mut ro_reason_override: Option<String> = None;
    if let Some(bytes) = &bytes_opt {
        match EditDoc::from_bytes(bytes) {
            Ok(edit) => {
                if let Some(target_id) = writable_scene_id_from_rel(&rel) {
                    let saved = edit.snapshot();
                    let base_sha = sha.clone().unwrap_or_default();
                    let reason = "Düzenlemeye açık: nesneler düzenlenebilir; AI mesh ve zemin bölümleri ham korunur, sürüm korunur.".to_string();
                    editable = Some(EditableSession {
                        edit,
                        root: root_canon.clone(),
                        scene_id: target_id,
                        rel: rel.clone(),
                        base_sha,
                        reason,
                        undo: Vec::new(),
                        redo: Vec::new(),
                        saved,
                    });
                } else {
                    ro_reason_override = Some(
                        "Bu .sco assets/scenes/<id>.sco hedefinde değil (sahipsiz ya da alt klasör); yalnız inceleme açık, düzenleme kapalıdır."
                            .to_string(),
                    );
                }
            }
            Err(e) => {
                let base_reason = match e.code {
                    "SCO-E-READONLY-V0" => reason_for(&file).0,
                    "SCO-E-NOT-SCO" | "SCO-E-MALFORMED" => reason_for(&file).0,
                    _ => format!("Düzenleme kapalı: {} — {}", e.code, e.message),
                };
                if writable_scene_id_from_rel(&rel).is_some() {
                    ro_reason_override = Some(base_reason);
                } else if e.code != "SCO-E-READONLY-V0" {
                    ro_reason_override = Some(format!(
                        "{} (ayrıca dosya assets/scenes/<id>.sco hedefinde değil)",
                        base_reason
                    ));
                } else {
                    ro_reason_override = Some(base_reason);
                }
            }
        }
    }

    let approx_bytes = if file.byte_len > MAX_SCO_BYTES {
        0
    } else {
        file.byte_len as u64
    };
    let mut guard = lock_docs()?;
    // Single writer lock: same canonical file already open?
    let existing_same_rel: Option<(String, bool)> = guard
        .iter()
        .find(|(_, d)| d.rel == rel)
        .map(|(k, d)| {
            let dirty = d
                .session
                .as_ref()
                .map(|s| s.edit.snapshot() != s.saved)
                .unwrap_or(false);
            (k.clone(), dirty)
        });
    if let Some((existing_id, dirty)) = existing_same_rel {
        if existing_id == doc_id {
            let existing = guard.get(&existing_id).expect("checked above");
            if let Some(sess) = &existing.session {
                return Ok(open_dto_from_session(&existing.file, sess, &existing_id));
            }
            let mut dto = open_dto(&existing.file, &rel, size, sha, &existing_id);
            if let Some(r) = ro_reason_override {
                dto.reason = r;
            }
            return Ok(dto);
        }
        if dirty {
            return Err(
                "SCENE_ALREADY_OPEN: bu sahne başka bir açık oturumda kirli; önce onu kaydedin ya da kapatın"
                    .to_string(),
            );
        }
        guard.remove(&existing_id);
    }
    if guard.len() >= MAX_OPEN_DOCS {
        return Err(format!(
            "SCENE_SESSION_LIMIT: en fazla {MAX_OPEN_DOCS} sahne belgesi açık olabilir; önce birini kapatın"
        ));
    }
    let used: u64 = guard.values().map(|d| d.approx_bytes).sum();
    if used.saturating_add(approx_bytes) > MAX_DOC_BYTES {
        return Err(
            "SCENE_MEMORY_LIMIT: açık sahne belgeleri bellek sınırını aşıyor; önce birini kapatın"
                .to_string(),
        );
    }
    let dto = if let Some(sess) = &editable {
        open_dto_from_session(&file, sess, &doc_id)
    } else {
        let mut dto = open_dto(&file, &rel, size, sha, &doc_id);
        if let Some(r) = ro_reason_override {
            dto.reason = r;
        }
        dto
    };
    guard.insert(
        doc_id.clone(),
        StoredDoc {
            file,
            session: editable,
            rel,
            approx_bytes,
            _seq: DOC_SEQ.fetch_add(1, Ordering::Relaxed),
        },
    );
    Ok(dto)
}

fn b64_f32_le(values: &[f32]) -> String {
    let mut bytes = Vec::with_capacity(values.len() * 4);
    for v in values {
        bytes.extend_from_slice(&v.to_le_bytes());
    }
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

fn b64_u32_le(values: &[u32]) -> String {
    let mut bytes = Vec::with_capacity(values.len() * 4);
    for v in values {
        bytes.extend_from_slice(&v.to_le_bytes());
    }
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

pub(crate) fn scene_preview_inner(doc_id: &str) -> Result<ScenePreviewOut, String> {
    let guard = lock_docs()?;
    let doc = guard
        .get(doc_id)
        .ok_or_else(|| "SCENE_DOC_CLOSED: sahne oturumu kapalı ya da bulunamadı".to_string())?;
    let file = &doc.file;
    let objects: Vec<ScenePreviewObjectOut> = if let Some(sess) = &doc.session {
        sess.edit
            .objects()
            .iter()
            .map(|o| ScenePreviewObjectOut {
                index: o.uid,
                type_raw: o.type_raw,
                id: o.id,
                tag: o.tag_lossy(),
                pos: o.pos,
                matrix: o.matrix,
                scale: o.effective_scale(),
            })
            .collect()
    } else {
        file.objects
            .iter()
            .map(|o| ScenePreviewObjectOut {
                index: o.index,
                type_raw: o.type_raw,
                id: o.id,
                tag: o.tag_lossy(),
                pos: o.pos,
                matrix: o.matrix,
                scale: o.effective_scale(),
            })
            .collect()
    };
    let ai_source = doc
        .session
        .as_ref()
        .and_then(|s| s.edit.ai_mesh())
        .or(file.ai_mesh.as_ref());
    let ai = ai_source.map(|ai| {
        let mut flat = Vec::with_capacity(ai.vertices.len() * 3);
        for v in &ai.vertices {
            flat.extend_from_slice(v);
        }
        let vc = ai.vertices.len() as u32;
        let edges: Vec<[u32; 2]> = ai
            .edges
            .iter()
            .filter(|e| e[1] >= 0 && e[2] >= 0 && (e[1] as u32) < vc && (e[2] as u32) < vc)
            .map(|e| [e[1] as u32, e[2] as u32])
            .collect();
        let faces: Vec<Vec<u32>> = ai
            .faces
            .iter()
            .filter(|f| {
                !f.vertex_indices.is_empty()
                    && f.vertex_indices.iter().all(|&i| i < vc)
                    && f.vertex_indices.len() <= 16
            })
            .map(|f| f.vertex_indices.clone())
            .collect();
        ScenePreviewAiOut {
            vertices_b64: b64_f32_le(&flat),
            edges,
            faces,
        }
    });
    let mut preview_limited = false;
    let mut limit_reason: Option<String> = None;
    let session_edit = doc.session.as_ref().map(|s| &s.edit);
    let terrain = file.terrain.as_ref().map(|t| {
        let total_cells: u64 = t
            .layers
            .iter()
            .filter_map(|l| l.cells.as_ref().map(|c| c.len() as u64))
            .sum();
        let allow_cells = !t.opaque && total_cells <= MAX_PREVIEW_CELLS;
        if !allow_cells && !t.opaque {
            preview_limited = true;
            limit_reason = Some(format!(
                "zemin önizleme ızgaraları {total_cells} hücre ile önizleme bütçesini ({MAX_PREVIEW_CELLS}) aşıyor"
            ));
        }
        let layers = t
            .layers
            .iter()
            .map(|l| {
                // Pending terrain edits live in the session; fall back to the
                // parsed original layer for read-only/opaque documents.
                let cells_ref = session_edit
                    .and_then(|ed| ed.terrain_cells(l.spec_no))
                    .or(l.cells.as_ref());
                let cells_b64 = if allow_cells {
                    cells_ref.map(|cells| match cells {
                        LayerCells::U8(v) => base64::engine::general_purpose::STANDARD.encode(v),
                        LayerCells::F32(v) => b64_f32_le(v),
                        LayerCells::U32(v) => b64_u32_le(v),
                    })
                } else {
                    None
                };
                ScenePreviewTerrainLayerOut {
                    spec_no: l.spec_no,
                    name: l.name_lossy(),
                    enabled: l.enabled,
                    kind: l.kind.as_str().to_string(),
                    cells_b64,
                }
            })
            .collect();
        ScenePreviewTerrainOut {
            width: t.width,
            height: t.height,
            layers,
        }
    });
    let bounds = if objects.is_empty() {
        None
    } else {
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        for o in &objects {
            for i in 0..3 {
                if o.pos[i].is_finite() {
                    min[i] = min[i].min(o.pos[i]);
                    max[i] = max[i].max(o.pos[i]);
                }
            }
        }
        if min[0].is_finite() && max[0].is_finite() {
            Some(ScenePreviewBoundsOut { min, max })
        } else {
            None
        }
    };
    Ok(ScenePreviewOut {
        doc_id: doc_id.to_string(),
        version: file.version.map(|v| v.code()),
        objects,
        ai,
        terrain,
        bounds,
        preview_limited,
        limit_reason,
    })
}

pub(crate) fn scene_close_inner(doc_id: &str) -> Result<(), String> {
    let mut guard = lock_docs()?;
    guard.remove(doc_id);
    Ok(())
}

// ---------------------------------------------------------------------------
// Edit Mode probe (read-only; launches nothing here)
// ---------------------------------------------------------------------------

fn file_probe(abs: &Path) -> (bool, Option<u64>, Option<String>, Option<u32>) {
    if !abs.is_file() {
        return (false, None, None, None);
    }
    let size = std::fs::metadata(abs).ok().map(|m| m.len());
    match read_sco_bounded(abs) {
        Ok((file, sz, sha)) => (true, Some(sz), sha, file.version.map(|v| v.code())),
        Err(_) => (true, size, None, None),
    }
}

pub(crate) fn scene_edit_mode_probe_inner(
    root: &str,
    scene_id: &str,
    exe_path: Option<&str>,
    module_name: Option<&str>,
) -> Result<SceneEditModeProbeOut, String> {
    let root_path = Path::new(root);
    if !root_path.is_dir() {
        return Err(format!("SCENE_ROOT_MISSING: {root} bir klasör değil"));
    }
    validate_scene_id(scene_id)?;
    let root_canon = root_path
        .canonicalize()
        .map_err(|e| format!("SCENE_ROOT_MISSING: {root}: {e}"))?;
    let source_rel = format!("assets/scenes/{scene_id}.sco");
    let source_abs = root_canon.join(&source_rel);
    let (source_exists, source_size, source_sha256, source_version) = file_probe(&source_abs);

    let module_default = root_canon
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mod_name = module_name
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&module_default)
        .to_string();
    let exe_trimmed = exe_path.map(str::trim).unwrap_or("").to_string();
    let exe_pb = PathBuf::from(&exe_trimmed);
    let exe_found = !exe_trimmed.is_empty() && exe_pb.is_file();
    let exe_dir = exe_pb
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    let module_dir = if exe_trimmed.is_empty() {
        PathBuf::new()
    } else {
        exe_dir.join("Modules").join(&mod_name)
    };
    let module_dir_found = !exe_trimmed.is_empty() && module_dir.is_dir();
    let module_ini_found = module_dir_found && module_dir.join("module.ini").is_file();
    let installed_path = if exe_trimmed.is_empty() {
        PathBuf::new()
    } else {
        module_dir
            .join("SceneObj")
            .join(format!("scn_{scene_id}.sco"))
    };
    let (installed_exists, installed_size, installed_sha256, installed_version) =
        if installed_path.as_os_str().is_empty() {
            (false, None, None, None)
        } else {
            file_probe(&installed_path)
        };
    let changed = installed_exists
        && (!source_exists || installed_sha256.is_none() || installed_sha256 != source_sha256);
    Ok(SceneEditModeProbeOut {
        scene_id: scene_id.to_string(),
        source_rel,
        source_exists,
        source_size,
        source_sha256,
        source_version,
        exe_path: exe_trimmed,
        exe_found,
        module_name: mod_name,
        module_dir: module_dir.to_string_lossy().into_owned(),
        module_dir_found,
        module_ini_found,
        installed_path: installed_path.to_string_lossy().into_owned(),
        installed_exists,
        installed_size,
        installed_sha256,
        installed_version,
        changed,
    })
}

// ---------------------------------------------------------------------------
// Tests (temp dirs only; synthetic bytes built in-test)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    static TEST_LOCK: Mutex<()> = Mutex::new(());

    fn test_lock() -> std::sync::MutexGuard<'static, ()> {
        TEST_LOCK.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn u32w(out: &mut Vec<u8>, v: u32) {
        out.extend_from_slice(&v.to_le_bytes());
    }
    fn f32w(out: &mut Vec<u8>, v: f32) {
        out.extend_from_slice(&v.to_le_bytes());
    }

    /// Minimal valid v4 file: one entry object, empty AI mesh, no terrain.
    fn minimal_v4(extra_tag: &str) -> Vec<u8> {
        let mut out = Vec::new();
        u32w(&mut out, uw_sco::SCO_MAGIC);
        u32w(&mut out, 4);
        u32w(&mut out, 1);
        u32w(&mut out, 1); // entry
        u32w(&mut out, 0); // id
        u32w(&mut out, 0x0930_f6c4); // unk
        for i in 0..9 {
            f32w(&mut out, if i % 4 == 0 { 1.0 } else { 0.0 });
        }
        for v in [1.0f32, 2.0, 3.0] {
            f32w(&mut out, v);
        }
        u32w(&mut out, extra_tag.len() as u32);
        out.extend_from_slice(extra_tag.as_bytes());
        u32w(&mut out, 5); // variation 1
        u32w(&mut out, 0); // variation 2
        for v in [1.0f32, 1.0, 1.0] {
            f32w(&mut out, v);
        }
        // AI section: section_size=12, vc=0, ec=0, fc=0.
        u32w(&mut out, 12);
        u32w(&mut out, 0);
        u32w(&mut out, 0);
        u32w(&mut out, 0);
        out
    }

    fn temp_root(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "uw_scene_sco_{}_{}",
            name,
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("assets/scenes")).unwrap();
        std::fs::create_dir_all(dir.join("features")).unwrap();
        dir
    }

    #[test]
    fn open_preview_close_roundtrip_and_path_guards() {
        let _g = test_lock();
        let root = temp_root("open");
        let bytes = minimal_v4("ignored");
        std::fs::write(root.join("assets/scenes/yeni_saha.sco"), &bytes).unwrap();
        let root_s = root.to_string_lossy().into_owned();

        let dto = scene_open_inner(&root_s, None, Some("yeni_saha")).unwrap();
        assert_eq!(dto.detect, "v4");
        assert_eq!(dto.version, Some(4));
        // S19b: records under assets/scenes/<id>.sco are editable (objects only).
        assert!(dto.writable);
        assert!(dto.capabilities.save);
        assert!(dto.capabilities.edit_objects);
        assert!(!dto.capabilities.edit_ai_vertices);
        assert!(!dto.capabilities.edit_ai_topology);
        assert!(!dto.capabilities.edit_terrain_texture);
        assert!(!dto.capabilities.edit_terrain_color);
        assert!(!dto.capabilities.edit_terrain_elevation);
        assert_eq!(dto.objects.len(), 1);
        assert_eq!(dto.objects[0].type_key, "entry");
        assert_eq!(dto.objects[0].pos, [1.0, 2.0, 3.0]);
        assert_eq!(dto.objects[0].variation1, 5);
        assert_eq!(dto.summary.ai.present, true);
        assert_eq!(dto.summary.ai.empty, true);
        let doc_id = dto.doc_id.clone();

        let preview = scene_preview_inner(&doc_id).unwrap();
        assert_eq!(preview.objects.len(), 1);
        assert!(preview.ai.is_some());
        assert!(preview.terrain.is_none());
        assert!(preview.bounds.is_some());
        assert!(!preview.preview_limited);

        scene_close_inner(&doc_id).unwrap();
        assert!(scene_preview_inner(&doc_id).is_err());

        // Relative open plus traversal guards.
        let dto2 = scene_open_inner(&root_s, Some("assets/scenes/yeni_saha.sco"), None).unwrap();
        assert_eq!(dto2.rel_path, "assets/scenes/yeni_saha.sco");
        scene_close_inner(&dto2.doc_id).unwrap();
        assert!(scene_open_inner(&root_s, Some("../outside.sco"), None).is_err());
        assert!(scene_open_inner(&root_s, Some("C:/Windows/x.sco"), None).is_err());
        assert!(scene_open_inner(&root_s, Some("features/a.txt"), None).is_err());
        let kit = root.join("Module_system 1.171");
        std::fs::create_dir_all(&kit).unwrap();
        std::fs::write(kit.join("x.sco"), &bytes).unwrap();
        assert!(scene_open_inner(&root_s, Some("Module_system 1.171/x.sco"), None).is_err());
        assert!(scene_open_inner(&root_s, None, Some("yok_boyle")).is_err());
        assert!(scene_open_inner(&root_s, None, Some("scn_x")).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn text_stub_and_malformed_produce_diagnostics_not_errors() {
        let _g = test_lock();
        let root = temp_root("diag");
        std::fs::write(
            root.join("assets/scenes/stub.sco"),
            b"UW SAL-D05 TEST DATA - not a binary scene file",
        )
        .unwrap();
        std::fs::write(root.join("assets/scenes/bad.sco"), b"\x33\xfd\xff\xff\x04\x00").unwrap();
        let root_s = root.to_string_lossy().into_owned();
        let stub = scene_open_inner(&root_s, Some("assets/scenes/stub.sco"), None).unwrap();
        assert_eq!(stub.detect, "not_sco");
        assert!(!stub.writable);
        assert!(stub.detect_reason.is_some());
        let bad = scene_open_inner(&root_s, Some("assets/scenes/bad.sco"), None).unwrap();
        assert_eq!(bad.detect, "malformed");
        assert!(bad
            .findings
            .iter()
            .any(|f| f.code == "SCO-E-TRUNCATED" && f.severity == "error"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn index_lists_scenes_orphans_missing_and_truncation_flag() {
        let _g = test_lock();
        let root = temp_root("index");
        std::fs::write(root.join("main.uw"), "import sahneler\n").unwrap();
        std::fs::write(
            root.join("features/sahneler.uw"),
            "// test project\nnew scene kayitli like camp_scene {\n}\nnew scene dosyasiz like camp_scene {\n}\n",
        )
        .unwrap();
        std::fs::write(root.join("assets/scenes/kayitli.sco"), minimal_v4("x")).unwrap();
        std::fs::create_dir_all(root.join("assets/scenes/sub")).unwrap();
        std::fs::write(root.join("assets/scenes/sub/sahipsiz.sco"), minimal_v4("y")).unwrap();
        let root_s = root.to_string_lossy().into_owned();
        let idx = scene_index_inner(&root_s).unwrap();
        assert!(!idx.truncated);
        assert_eq!(idx.scanned_sco_files, 2);
        let ids: Vec<&str> = idx.scenes.iter().map(|s| s.scene_id.as_str()).collect();
        assert!(ids.contains(&"kayitli"));
        assert!(ids.contains(&"dosyasiz"));
        let kayitli = idx.scenes.iter().find(|s| s.scene_id == "kayitli").unwrap();
        assert_eq!(kayitli.status, "ok");
        assert!(kayitli.has_source);
        assert_eq!(kayitli.source_rel, "assets/scenes/kayitli.sco");
        assert_eq!(kayitli.sco.as_ref().unwrap().detect, "v4");
        assert_eq!(kayitli.sco.as_ref().unwrap().object_count, 1);
        let dosyasiz = idx.scenes.iter().find(|s| s.scene_id == "dosyasiz").unwrap();
        assert_eq!(dosyasiz.status, "missing_file");
        assert!(idx.missing_files.contains(&"dosyasiz".to_string()));
        assert_eq!(idx.orphan_scos.len(), 1);
        assert_eq!(idx.orphan_scos[0].rel_path, "assets/scenes/sub/sahipsiz.sco");
        assert!(idx.orphan_scos[0].orphan);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn edit_mode_probe_reads_source_installed_and_detects_change() {
        let _g = test_lock();
        let root = temp_root("probe");
        std::fs::write(root.join("assets/scenes/saha.sco"), minimal_v4("src")).unwrap();
        let exe_dir = root.join("game");
        let mod_dir = exe_dir.join("Modules").join("deneme_mod");
        std::fs::create_dir_all(mod_dir.join("SceneObj")).unwrap();
        std::fs::write(mod_dir.join("module.ini"), "module_name = \"x\"\n").unwrap();
        let exe = exe_dir.join("mb_warband.exe");
        std::fs::write(&exe, b"MZ").unwrap();
        let installed = mod_dir.join("SceneObj").join("scn_saha.sco");
        std::fs::write(&installed, minimal_v4("other")).unwrap();
        let root_s = root.to_string_lossy().into_owned();
        let probe = scene_edit_mode_probe_inner(
            &root_s,
            "saha",
            Some(&exe.to_string_lossy()),
            Some("deneme_mod"),
        )
        .unwrap();
        assert!(probe.source_exists);
        assert!(probe.source_sha256.is_some());
        assert_eq!(probe.source_version, Some(4));
        assert!(probe.exe_found);
        assert!(probe.module_dir_found);
        assert!(probe.module_ini_found);
        assert!(probe.installed_exists);
        assert_eq!(probe.installed_version, Some(4));
        assert!(probe.changed, "different bytes should be reported as changed");

        // Same bytes => not changed.
        std::fs::write(&installed, minimal_v4("src")).unwrap();
        let probe2 = scene_edit_mode_probe_inner(
            &root_s,
            "saha",
            Some(&exe.to_string_lossy()),
            Some("deneme_mod"),
        )
        .unwrap();
        assert!(!probe2.changed);

        // Empty exe path never panics and reports not found.
        let probe3 = scene_edit_mode_probe_inner(&root_s, "saha", None, None).unwrap();
        assert!(!probe3.exe_found);
        assert!(!probe3.installed_exists);
        assert_eq!(probe3.module_name, root_canon_basename(&root));
        let _ = std::fs::remove_dir_all(&root);
    }

    fn root_canon_basename(root: &Path) -> String {
        root.canonicalize()
            .ok()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_default()
    }

    #[test]
    fn preview_encodes_terrain_cells_and_v0_opens_read_only() {
        let _g = test_lock();
        let root = temp_root("terrain");
        // Minimal v4 + 2x2 one-layer terrain (all 255 cells, one RLE block).
        let mut bytes = minimal_v4("x");
        let mut content = Vec::new();
        u32w(&mut content, 1); // num_layers
        u32w(&mut content, 2); // width
        u32w(&mut content, 2); // height
        content.extend_from_slice(&2i32.to_le_bytes()); // spec_no turf
        u32w(&mut content, 4);
        content.extend_from_slice(b"turf");
        u32w(&mut content, 1); // enabled
        u32w(&mut content, 0); // rle empty cells
        u32w(&mut content, 4); // elem_count
        content.extend_from_slice(&[255u8; 4]);
        u32w(&mut bytes, uw_sco::TERRAIN_MAGIC);
        u32w(&mut bytes, content.len() as u32);
        bytes.extend_from_slice(&content);
        std::fs::write(root.join("assets/scenes/zemin.sco"), &bytes).unwrap();
        // Minimal v0: count 1 + 68-byte record.
        let mut v0 = Vec::new();
        u32w(&mut v0, 1);
        u32w(&mut v0, 1);
        u32w(&mut v0, 0);
        u32w(&mut v0, 0);
        for i in 0..9 {
            f32w(&mut v0, if i % 4 == 0 { 1.0 } else { 0.0 });
        }
        for v in [1.0f32, 2.0, 3.0, 0.0] {
            f32w(&mut v0, v);
        }
        u32w(&mut v0, 7);
        std::fs::write(root.join("assets/scenes/eski.sco"), &v0).unwrap();
        let root_s = root.to_string_lossy().into_owned();

        let dto = scene_open_inner(&root_s, None, Some("zemin")).unwrap();
        let preview = scene_preview_inner(&dto.doc_id).unwrap();
        let terrain = preview.terrain.expect("terrain preview");
        assert_eq!((terrain.width, terrain.height), (2, 2));
        assert_eq!(terrain.layers.len(), 1);
        let b64 = terrain.layers[0].cells_b64.as_ref().expect("cells");
        let decoded = base64::engine::general_purpose::STANDARD
            .decode(b64)
            .unwrap();
        assert_eq!(decoded, vec![255u8; 4]);
        scene_close_inner(&dto.doc_id).unwrap();

        let old = scene_open_inner(&root_s, None, Some("eski")).unwrap();
        assert_eq!(old.detect, "v0");
        assert_eq!(old.version, Some(0));
        assert!(!old.writable);
        assert_eq!(old.objects.len(), 1);
        assert_eq!(old.objects[0].variation1, 7);
        assert!(old.objects[0].scale.is_none());
        scene_close_inner(&old.doc_id).unwrap();
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn session_cap_refuses_fifth_document_until_one_closes() {
        let _g = test_lock();
        let root = temp_root("cap");
        let root_s = root.to_string_lossy().into_owned();
        let mut ids = Vec::new();
        for i in 0..MAX_OPEN_DOCS {
            let name = format!("s{i}.sco");
            std::fs::write(root.join("assets/scenes").join(&name), minimal_v4(&format!("t{i}")))
                .unwrap();
            let dto = scene_open_inner(&root_s, Some(&format!("assets/scenes/{name}")), None).unwrap();
            ids.push(dto.doc_id);
        }
        std::fs::write(root.join("assets/scenes/fazla.sco"), minimal_v4("fazla")).unwrap();
        let err = scene_open_inner(&root_s, Some("assets/scenes/fazla.sco"), None)
            .unwrap_err();
        assert!(err.starts_with("SCENE_SESSION_LIMIT"));
        scene_close_inner(&ids[0]).unwrap();
        let ok = scene_open_inner(&root_s, Some("assets/scenes/fazla.sco"), None);
        assert!(ok.is_ok());
        for id in ids.iter().skip(1) {
            let _ = scene_close_inner(id);
        }
        let _ = scene_close_inner(&ok.unwrap().doc_id);
        let _ = std::fs::remove_dir_all(&root);
    }

    // -- S19b tests ---------------------------------------------------------

    fn clear_docs() {
        if let Ok(mut g) = docs().lock() {
            g.clear();
        }
    }

    fn prop_v4_empty_tag() -> Vec<u8> {
        // Same bytes as minimal_v4 but type 0 (prop) with an empty tag -> the
        // parser reports SCO-W-TAG-EMPTY (a warning, not an error).
        let mut bytes = minimal_v4("");
        bytes[12..16].copy_from_slice(&0u32.to_le_bytes());
        bytes
    }

    fn minimal_v2(tag: &str, terrain: bool) -> Vec<u8> {
        let mut out = Vec::new();
        u32w(&mut out, uw_sco::SCO_MAGIC);
        u32w(&mut out, 2);
        u32w(&mut out, 1);
        u32w(&mut out, 0); // prop
        u32w(&mut out, 3); // id
        u32w(&mut out, 0x0930_f6c4);
        for i in 0..9 {
            f32w(&mut out, if i % 4 == 0 { 1.0 } else { 0.0 });
        }
        for v in [1.0f32, 2.0, 3.0] {
            f32w(&mut out, v);
        }
        u32w(&mut out, tag.len() as u32);
        out.extend_from_slice(tag.as_bytes());
        u32w(&mut out, 3);
        u32w(&mut out, 9);
        if terrain {
            let mut content = Vec::new();
            u32w(&mut content, 1); // layers
            u32w(&mut content, 2);
            u32w(&mut content, 2);
            content.extend_from_slice(&2i32.to_le_bytes());
            u32w(&mut content, 4);
            content.extend_from_slice(b"turf");
            u32w(&mut content, 1);
            u32w(&mut content, 0);
            u32w(&mut content, 4);
            content.extend_from_slice(&[255u8; 4]);
            u32w(&mut out, uw_sco::TERRAIN_MAGIC);
            u32w(&mut out, content.len() as u32);
            out.extend_from_slice(&content);
        }
        out
    }

    #[test]
    fn apply_undo_redo_preview_and_history_clear_redo() {
        let _g = test_lock();
        clear_docs();
        let root = temp_root("apply");
        let bytes = minimal_v4("a");
        let path = root.join("assets/scenes/saha.sco");
        std::fs::write(&path, &bytes).unwrap();
        let root_s = root.to_string_lossy().into_owned();
        let dto = scene_open_inner(&root_s, None, Some("saha")).unwrap();
        assert!(dto.writable && dto.capabilities.edit_objects);
        assert!(!dto.objects.is_empty());
        let doc_id = dto.doc_id.clone();

        let out = scene_apply_inner(
            &doc_id,
            SceneOpIn::SetPosition {
                ids: vec![0],
                pos: None,
                delta: Some([1.0, 0.0, 0.0]),
            },
        )
        .unwrap();
        assert!(out.state.dirty);
        assert!(out.state.can_undo);
        assert!(!out.state.can_redo);
        assert_eq!(out.state.objects[0].pos, [2.0, 2.0, 3.0]);
        assert!(out.state.undo_label.unwrap().contains("Taşı"));
        // Preview reflects the edited model with the same stable uid.
        let preview = scene_preview_inner(&doc_id).unwrap();
        assert_eq!(preview.objects[0].index, 0);
        assert_eq!(preview.objects[0].pos, [2.0, 2.0, 3.0]);
        // Disk untouched until save.
        assert_eq!(std::fs::read(&path).unwrap(), bytes);

        // Undo restores and clears dirty; redo re-applies.
        let st = scene_undo_inner(&doc_id).unwrap();
        assert_eq!(st.objects[0].pos, [1.0, 2.0, 3.0]);
        assert!(!st.dirty);
        assert!(st.can_redo);
        let st = scene_redo_inner(&doc_id).unwrap();
        assert_eq!(st.objects[0].pos, [2.0, 2.0, 3.0]);
        assert!(st.dirty);

        // Undo then a new op clears the redo stack.
        scene_undo_inner(&doc_id).unwrap();
        let out = scene_apply_inner(
            &doc_id,
            SceneOpIn::SetFields {
                ids: vec![0],
                fields: SceneFieldPatchIn {
                    variation1: Some(9),
                    tag: Some("yeni".to_string()),
                    ..Default::default()
                },
            },
        )
        .unwrap();
        assert!(out.redo_cleared);
        assert!(!out.state.can_redo);
        assert_eq!(out.state.objects[0].variation1, 9);
        assert_eq!(out.state.objects[0].tag, "yeni");

        // Duplicate appends with a new uid; delete removes; ids stay stable.
        let dup = scene_apply_inner(
            &doc_id,
            SceneOpIn::DuplicateObjects {
                ids: vec![0],
                offset: [0.5, 0.0, 0.0],
            },
        )
        .unwrap();
        assert_eq!(dup.added, vec![1]);
        assert_eq!(dup.state.objects.len(), 2);
        assert_eq!(dup.state.objects[0].index, 0);
        assert_eq!(dup.state.objects[1].index, 1);
        assert_eq!(dup.state.objects[1].pos, [1.5, 2.0, 3.0]);
        let del = scene_apply_inner(&doc_id, SceneOpIn::DeleteObjects { ids: vec![0] }).unwrap();
        assert_eq!(del.state.objects.len(), 1);
        assert_eq!(del.state.objects[0].index, 1);
        // Invalid op returns error and leaves state untouched.
        let before = scene_state_inner(&doc_id).unwrap();
        let err = scene_apply_inner(&doc_id, SceneOpIn::DeleteObjects { ids: vec![999] }).unwrap_err();
        assert!(err.starts_with("SCO-E-BAD-UID"));
        let after = scene_state_inner(&doc_id).unwrap();
        assert_eq!(before.objects.len(), after.objects.len());
        assert_eq!(before.undo_label, after.undo_label);
        // Read-only command on missing doc.
        assert!(scene_state_inner("nope").is_err());
        scene_close_inner(&doc_id).unwrap();
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn save_is_backed_up_atomic_conflict_checked_and_restorable() {
        let _g = test_lock();
        clear_docs();
        let root = temp_root("save");
        let path = root.join("assets/scenes/saha.sco");
        let original = minimal_v4("a");
        std::fs::write(&path, &original).unwrap();
        let root_s = root.to_string_lossy().into_owned();
        let dto = scene_open_inner(&root_s, None, Some("saha")).unwrap();
        let doc_id = dto.doc_id.clone();
        let open_sha = dto.sha256.clone().unwrap();

        let st = scene_apply_inner(
            &doc_id,
            SceneOpIn::SetPosition {
                ids: vec![0],
                pos: Some([5.0, 6.0, 7.0]),
                delta: None,
            },
        )
        .unwrap();
        assert!(st.state.dirty);
        let saved = scene_save_inner(&doc_id, Some(&open_sha), false, false, false).unwrap();
        assert!(saved.ok);
        assert_eq!(saved.errors, 0);
        assert!(saved.backup_id.is_some());
        assert!(!saved.state.dirty);
        assert_eq!(saved.state.base_sha256.as_deref(), Some(saved.sha256.as_str()));
        let disk = std::fs::read(&path).unwrap();
        assert_eq!(disk.len(), saved.bytes_written);
        assert_eq!(sha256_hex(&disk), saved.sha256);
        assert_ne!(disk, original);
        assert_eq!(parse_sco(&disk).objects[0].pos, [5.0, 6.0, 7.0]);
        // Backup holds the pre-save bytes and manifest exists in the shared spot.
        let bdir = root.join(".uw-studio/backups/scenes");
        assert!(bdir.join("manifest.json").is_file());
        let first_id = saved.backup_id.clone().unwrap();
        assert_eq!(std::fs::read(bdir.join(format!("{first_id}.sco"))).unwrap(), original);
        let listed = scene_backup_list_inner(&root_s, "saha").unwrap();
        assert_eq!(listed.entries.len(), 1);
        assert_eq!(listed.entries[0].id, first_id);
        assert_eq!(listed.entries[0].reason, "save");
        assert_eq!(listed.entries[0].object_count, Some(1));

        // Second save creates another backup holding the first saved bytes.
        let sha1 = saved.sha256.clone();
        scene_apply_inner(
            &doc_id,
            SceneOpIn::SetPosition {
                ids: vec![0],
                pos: None,
                delta: Some([0.0, 0.0, 1.0]),
            },
        )
        .unwrap();
        let saved2 = scene_save_inner(&doc_id, Some(&sha1), false, false, false).unwrap();
        let second_disk = std::fs::read(&path).unwrap();
        let id2 = saved2.backup_id.clone().unwrap();
        assert_eq!(std::fs::read(bdir.join(format!("{id2}.sco"))).unwrap(), disk);

        // Conflict: someone else changes the file on disk.
        let external = minimal_v4("dış");
        std::fs::write(&path, &external).unwrap();
        scene_apply_inner(
            &doc_id,
            SceneOpIn::SetPosition {
                ids: vec![0],
                pos: None,
                delta: Some([1.0, 0.0, 0.0]),
            },
        )
        .unwrap();
        let err = scene_save_inner(&doc_id, Some(&saved2.sha256), false, false, false).unwrap_err();
        assert!(err.starts_with("SCENE_CONFLICT"), "unexpected: {err}");
        assert!(err.contains(&sha256_hex(&external)));
        assert_eq!(std::fs::read(&path).unwrap(), external, "conflict must not touch disk");
        // "Overwrite" backs up the external bytes first, then writes.
        let saved3 = scene_save_inner(&doc_id, Some(&saved2.sha256), false, true, false).unwrap();
        let id3 = saved3.backup_id.clone().unwrap();
        assert_eq!(std::fs::read(bdir.join(format!("{id3}.sco"))).unwrap(), external);
        let listed = scene_backup_list_inner(&root_s, "saha").unwrap();
        assert_eq!(listed.entries[0].reason, "conflict-overwrite");
        assert_ne!(std::fs::read(&path).unwrap(), external);
        let _ = second_disk;

        // Dirty open session blocks whole-file restore until saved/closed.
        let dir_doc = scene_open_inner(&root_s, None, Some("saha")).unwrap();
        scene_apply_inner(&dir_doc.doc_id, SceneOpIn::DeleteObjects { ids: vec![0] }).unwrap();
        let before_dirty_restore = std::fs::read(&path).unwrap();
        let current_sha = sha256_hex(&before_dirty_restore);
        let err = scene_restore_backup_inner(&root_s, "saha", &first_id, Some(&current_sha), false).unwrap_err();
        assert!(err.starts_with("SCENE_DIRTY"), "unexpected: {err}");
        assert_eq!(std::fs::read(&path).unwrap(), before_dirty_restore);
        scene_close_inner(&dir_doc.doc_id).unwrap();
        // Restore the original backup: current file is backed up first (pre-restore).
        let restored = scene_restore_backup_inner(&root_s, "saha", &first_id, Some(&current_sha), false).unwrap();
        assert!(restored.ok);
        assert_eq!(std::fs::read(&path).unwrap(), original);
        assert_eq!(restored.version, Some(4));
        assert!(restored.pre_restore_backup_id.is_some());
        // Open session was closed by restore.
        assert!(scene_state_inner(&doc_id).is_err());
        let listed = scene_backup_list_inner(&root_s, "saha").unwrap();
        assert_eq!(listed.entries[0].reason, "pre-restore");

        // Corrupt backup bytes are rejected; bad ids rejected.
        let corrupt_id = listed.entries[1].id.clone();
        std::fs::write(bdir.join(format!("{corrupt_id}.sco")), b"bozuk").unwrap();
        let err = scene_restore_backup_inner(&root_s, "saha", &corrupt_id, None, false).unwrap_err();
        assert!(err.starts_with("SCENE_BACKUP_CORRUPT"), "unexpected: {err}");
        assert!(scene_restore_backup_inner(&root_s, "saha", "../x", None, false).is_err());
        assert!(scene_restore_backup_inner(&root_s, "saha", "yok", None, false).is_err());
        // Restore with wrong expected sha -> conflict, disk untouched.
        let err = scene_restore_backup_inner(&root_s, "saha", &first_id, Some("deadbeef"), false).unwrap_err();
        assert!(err.starts_with("SCENE_CONFLICT"));
        assert_eq!(std::fs::read(&path).unwrap(), original);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn warning_gate_and_backup_pruning_keep_twenty() {
        let _g = test_lock();
        clear_docs();
        let root = temp_root("warn");
        let path = root.join("assets/scenes/prop.sco");
        std::fs::write(&path, prop_v4_empty_tag()).unwrap();
        let root_s = root.to_string_lossy().into_owned();
        let dto = scene_open_inner(&root_s, None, Some("prop")).unwrap();
        let doc_id = dto.doc_id.clone();
        let mut sha = dto.sha256.clone().unwrap();
        assert!(dto.findings.iter().any(|f| f.code == "SCO-W-TAG-EMPTY"));
        scene_apply_inner(
            &doc_id,
            SceneOpIn::SetPosition {
                ids: vec![0],
                pos: None,
                delta: Some([0.25, 0.0, 0.0]),
            },
        )
        .unwrap();
        let err = scene_save_inner(&doc_id, Some(&sha), false, false, false).unwrap_err();
        assert!(err.starts_with("SCENE_WARNINGS"), "unexpected: {err}");
        let first_ok = scene_save_inner(&doc_id, Some(&sha), true, false, false).unwrap();
        sha = first_ok.sha256;

        // 24 more saves: backups are pruned to the newest 20 for this file.
        for i in 0..24 {
            let st = scene_state_inner(&doc_id).unwrap();
            sha = st.base_sha256.unwrap();
            scene_apply_inner(
                &doc_id,
                SceneOpIn::SetPosition {
                    ids: vec![0],
                    pos: None,
                    delta: Some([1.0, 0.0, 0.0]),
                },
            )
            .unwrap();
            let s = scene_save_inner(&doc_id, Some(&sha), true, false, false).unwrap();
            sha = s.sha256;
            let _ = (&sha, i);
        }
        let bdir = root.join(".uw-studio/backups/scenes");
        let files: Vec<_> = std::fs::read_dir(&bdir)
            .unwrap()
            .flatten()
            .filter(|e| e.path().extension().map(|x| x == "sco").unwrap_or(false))
            .collect();
        assert_eq!(files.len(), MAX_BACKUPS_PER_FILE);
        let listed = scene_backup_list_inner(&root_s, "prop").unwrap();
        assert_eq!(listed.entries.len(), 20);
        let manifest: BackupManifest =
            serde_json::from_slice(&std::fs::read(bdir.join("manifest.json")).unwrap()).unwrap();
        assert_eq!(manifest.entries.len(), 20);
        scene_close_inner(&doc_id).unwrap();
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn read_only_forms_and_missing_disk_file_are_refused() {
        let _g = test_lock();
        clear_docs();
        let root = temp_root("ro");
        // v0 file
        let mut v0 = Vec::new();
        u32w(&mut v0, 1);
        u32w(&mut v0, 1);
        u32w(&mut v0, 0);
        u32w(&mut v0, 0);
        for i in 0..9 {
            f32w(&mut v0, if i % 4 == 0 { 1.0 } else { 0.0 });
        }
        for v in [1.0f32, 2.0, 3.0, 0.0] {
            f32w(&mut v0, v);
        }
        u32w(&mut v0, 7);
        std::fs::write(root.join("assets/scenes/eski.sco"), &v0).unwrap();
        // orphan in a sub-folder -> read-only
        std::fs::create_dir_all(root.join("assets/scenes/sub")).unwrap();
        std::fs::write(root.join("assets/scenes/sub/sahipsiz.sco"), minimal_v4("x")).unwrap();
        // trailing garbage -> read-only
        let mut tail = minimal_v4("y");
        tail.extend_from_slice(&[9, 9, 9]);
        std::fs::write(root.join("assets/scenes/kuyruk.sco"), &tail).unwrap();
        let root_s = root.to_string_lossy().into_owned();

        let old = scene_open_inner(&root_s, None, Some("eski")).unwrap();
        assert!(!old.writable);
        assert!(!old.capabilities.edit_objects && !old.capabilities.save);
        assert!(old.reason.contains("v0"));
        assert!(scene_apply_inner(&old.doc_id, SceneOpIn::DeleteObjects { ids: vec![0] })
            .unwrap_err()
            .starts_with("SCENE_READONLY"));
        assert!(scene_save_inner(&old.doc_id, None, true, true, true)
            .unwrap_err()
            .starts_with("SCENE_READONLY"));
        scene_close_inner(&old.doc_id).unwrap();

        let orphan = scene_open_inner(&root_s, Some("assets/scenes/sub/sahipsiz.sco"), None).unwrap();
        assert!(!orphan.writable);
        assert!(!orphan.capabilities.edit_objects);
        assert!(orphan.reason.contains("assets/scenes"));
        scene_close_inner(&orphan.doc_id).unwrap();

        let tail_dto = scene_open_inner(&root_s, None, Some("kuyruk")).unwrap();
        assert!(!tail_dto.writable);
        assert!(tail_dto.reason.contains("SCO-E-READONLY-TAIL") || tail_dto.reason.contains("kuyruk"));
        scene_close_inner(&tail_dto.doc_id).unwrap();

        // Save when the target vanished requires explicit allow_create.
        let ok_path = root.join("assets/scenes/ucar.sco");
        std::fs::write(&ok_path, minimal_v4("z")).unwrap();
        let dto = scene_open_inner(&root_s, None, Some("ucar")).unwrap();
        let sha = dto.sha256.clone().unwrap();
        std::fs::remove_file(&ok_path).unwrap();
        let err = scene_save_inner(&dto.doc_id, Some(&sha), true, false, false).unwrap_err();
        assert!(err.starts_with("SCENE_MISSING"), "unexpected: {err}");
        assert!(!ok_path.exists());
        // allow_create writes without backup.
        scene_apply_inner(
            &dto.doc_id,
            SceneOpIn::SetPosition {
                ids: vec![0],
                pos: None,
                delta: Some([0.0, 0.0, 1.0]),
            },
        )
        .unwrap();
        let saved = scene_save_inner(&dto.doc_id, Some(&sha), true, false, true).unwrap();
        assert!(saved.ok && saved.backup_id.is_none());
        assert!(ok_path.is_file());
        scene_close_inner(&dto.doc_id).unwrap();
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn history_is_bounded_to_128_steps() {
        let _g = test_lock();
        clear_docs();
        let root = temp_root("hist");
        std::fs::write(root.join("assets/scenes/saha.sco"), minimal_v4("a")).unwrap();
        let root_s = root.to_string_lossy().into_owned();
        let dto = scene_open_inner(&root_s, None, Some("saha")).unwrap();
        let doc_id = dto.doc_id.clone();
        for _ in 0..140 {
            scene_apply_inner(
                &doc_id,
                SceneOpIn::SetPosition {
                    ids: vec![0],
                    pos: None,
                    delta: Some([1.0, 0.0, 0.0]),
                },
            )
            .unwrap();
        }
        let mut undone = 0usize;
        loop {
            match scene_undo_inner(&doc_id) {
                Ok(st) => {
                    undone += 1;
                    assert!(st.can_undo || undone == MAX_HISTORY_STEPS || !st.can_undo);
                }
                Err(e) => {
                    assert!(e.starts_with("SCENE_HISTORY_EMPTY"));
                    break;
                }
            }
            if undone > 200 {
                panic!("undo stack not bounded");
            }
        }
        assert_eq!(undone, MAX_HISTORY_STEPS);
        let st = scene_state_inner(&doc_id).unwrap();
        assert!(!st.can_undo && st.can_redo);
        // The oldest 12 steps were evicted, so the position is 12, not 1.
        assert_eq!(st.objects[0].pos, [13.0, 2.0, 3.0]);
        // Redo all 128 steps restores the final state.
        for _ in 0..MAX_HISTORY_STEPS {
            scene_redo_inner(&doc_id).unwrap();
        }
        assert!(scene_redo_inner(&doc_id).unwrap_err().starts_with("SCENE_HISTORY_EMPTY"));
        let st = scene_state_inner(&doc_id).unwrap();
        assert_eq!(st.objects[0].pos, [141.0, 2.0, 3.0]);
        scene_close_inner(&doc_id).unwrap();
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn import_adopt_conflicts_and_single_writer_lock() {
        let _g = test_lock();
        clear_docs();
        let root = temp_root("import");
        let root_s = root.to_string_lossy().into_owned();
        let outside = temp_root("import_src").join("kaynak.sco");
        let v2 = minimal_v2("spr_a", true);
        std::fs::write(&outside, &v2).unwrap();
        let outside_s = outside.to_string_lossy().into_owned();

        // Text stub / non-SCO source is rejected.
        let stub = temp_root("import_stub").join("stub.sco");
        std::fs::write(&stub, b"not a binary scene").unwrap();
        let err = scene_import_inner(&root_s, "yeni", &stub.to_string_lossy(), None, false).unwrap_err();
        assert!(err.starts_with("SCENE_NOT_SCO"), "unexpected: {err}");
        assert!(!root.join("assets/scenes/yeni.sco").exists());

        // Valid v2 import keeps bytes and version.
        let imp = scene_import_inner(&root_s, "yeni", &outside_s, None, false).unwrap();
        assert_eq!(imp.target_rel, "assets/scenes/yeni.sco");
        assert_eq!(imp.version, Some(2));
        assert_eq!(imp.object_count, 1);
        assert!(imp.backup_id.is_none());
        assert_eq!(std::fs::read(root.join("assets/scenes/yeni.sco")).unwrap(), v2);

        // Second import needs overwrite / matching expected sha.
        let err = scene_import_inner(&root_s, "yeni", &outside_s, None, false).unwrap_err();
        assert!(err.starts_with("SCENE_EXISTS"));
        let err = scene_import_inner(&root_s, "yeni", &outside_s, Some("0000"), false).unwrap_err();
        assert!(err.starts_with("SCENE_CONFLICT"));
        let imp2 = scene_import_inner(&root_s, "yeni", &outside_s, None, true).unwrap();
        assert!(imp2.backup_id.is_some());
        assert!(scene_import_inner(&root_s, "scn_x", &outside_s, None, false).is_err());
        // Imported v2 opens in its own version and stays v2 on save.
        let dto = scene_open_inner(&root_s, None, Some("yeni")).unwrap();
        assert!(dto.writable);
        assert_eq!(dto.version, Some(2));
        let sha = dto.sha256.clone().unwrap();
        scene_apply_inner(
            &dto.doc_id,
            SceneOpIn::SetFields {
                ids: vec![0],
                fields: SceneFieldPatchIn { variation2: Some(42), ..Default::default() },
            },
        )
        .unwrap();
        let saved = scene_save_inner(&dto.doc_id, Some(&sha), false, false, false).unwrap();
        assert_eq!(saved.sha256.len(), 64);
        let disk = std::fs::read(root.join("assets/scenes/yeni.sco")).unwrap();
        let parsed = parse_sco(&disk);
        assert_eq!(parsed.version, Some(uw_sco::ScoVersion::V2));
        assert_eq!(parsed.objects[0].variation_2, Some(42));
        assert!(parsed.terrain.is_some());
        let v2_terrain = parse_sco(&v2).terrain_span.unwrap();
        let now_terrain = parsed.terrain_span.unwrap();
        assert_eq!(&disk[now_terrain.0..now_terrain.1], &v2[v2_terrain.0..v2_terrain.1]);

        // Single writer lock: make the doc dirty, change disk externally, reopen.
        let current_sha = saved.sha256.clone();
        scene_apply_inner(
            &dto.doc_id,
            SceneOpIn::SetPosition {
                ids: vec![0],
                pos: None,
                delta: Some([1.0, 0.0, 0.0]),
            },
        )
        .unwrap();
        std::fs::write(root.join("assets/scenes/yeni.sco"), minimal_v4("external")).unwrap();
        let err = scene_open_inner(&root_s, None, Some("yeni")).unwrap_err();
        assert!(err.starts_with("SCENE_ALREADY_OPEN"), "unexpected: {err}");
        assert_eq!(sha.len(), 64);
        let _ = current_sha;
        scene_close_inner(&dto.doc_id).unwrap();

        // Edit Mode adopt: installed copy replaces source only after backup.
        let src_bytes = minimal_v4("src");
        std::fs::write(root.join("assets/scenes/saha.sco"), &src_bytes).unwrap();
        let src_sha = sha256_hex(&src_bytes);
        let exe_dir = root.join("game");
        let mod_dir = exe_dir.join("Modules/deneme_mod");
        std::fs::create_dir_all(mod_dir.join("SceneObj")).unwrap();
        std::fs::write(mod_dir.join("module.ini"), "module_name = \"x\"\n").unwrap();
        let exe = exe_dir.join("mb_warband.exe");
        std::fs::write(&exe, b"MZ").unwrap();
        let installed = minimal_v4("editmode");
        std::fs::write(mod_dir.join("SceneObj/scn_saha.sco"), &installed).unwrap();
        let err = scene_edit_mode_adopt_inner(
            &root_s,
            "saha",
            Some(&exe.to_string_lossy()),
            Some("deneme_mod"),
            Some("yanlis"),
            "installed",
        )
        .unwrap_err();
        assert!(err.starts_with("SCENE_CONFLICT"), "unexpected: {err}");
        let adopted = scene_edit_mode_adopt_inner(
            &root_s,
            "saha",
            Some(&exe.to_string_lossy()),
            Some("deneme_mod"),
            Some(&src_sha),
            "installed",
        )
        .unwrap();
        assert!(adopted.imported);
        assert!(adopted.backup_id.is_some());
        assert_eq!(adopted.diff.version_from, Some(4));
        assert_eq!(adopted.diff.version_to, Some(4));
        assert_eq!(std::fs::read(root.join("assets/scenes/saha.sco")).unwrap(), installed);
        let err = scene_edit_mode_adopt_inner(&root_s, "saha", None, None, None, "baska")
            .unwrap_err();
        assert!(err.starts_with("SCENE_BAD_REQUEST"));
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(outside.parent().unwrap());
        let _ = std::fs::remove_dir_all(stub.parent().unwrap());
    }

    fn parse_wire(json: &str) -> Result<SceneOpIn, String> {
        let wire: SceneOpInWire = serde_json::from_str(json).map_err(|e| e.to_string())?;
        wire.into_op()
    }

    #[test]
    fn scene_op_json_contract_matches_frontend_payloads() {
        let set_pos = parse_wire(
            r#"{"kind":"setPosition","ids":[0,2],"delta":[1.0,0.0,-0.5]}"#,
        )
        .unwrap();
        assert!(matches!(set_pos, SceneOpIn::SetPosition { .. }));
        let set_fields = parse_wire(
            r#"{"kind":"setFields","ids":[1],"fields":{"variation1":3,"variation2":4,"tag":"spr_x"}}"#,
        )
        .unwrap();
        match set_fields {
            SceneOpIn::SetFields { ids, fields } => {
                assert_eq!(ids, vec![1]);
                assert_eq!(fields.variation1, Some(3));
                assert_eq!(fields.variation2, Some(4));
                assert_eq!(fields.tag.as_deref(), Some("spr_x"));
                assert_eq!(fields.id, None);
            }
            _ => panic!("wrong op"),
        }
        let add = parse_wire(
            r#"{"kind":"addObjects","items":[{"typeRaw":0,"id":17,"pos":[1.0,2.0,3.0],"tag":"spr_a","scale":[1.0,1.0,1.0]}]}"#,
        )
        .unwrap();
        assert!(matches!(add, SceneOpIn::AddObjects { .. }));
        let dup = parse_wire(
            r#"{"kind":"duplicateObjects","ids":[0],"offset":[0.5,0.5,0.0]}"#,
        )
        .unwrap();
        assert!(matches!(dup, SceneOpIn::DuplicateObjects { .. }));
        let rnd = parse_wire(
            r#"{"kind":"randomize","ids":[0],"rotationDeg":[-45.0,45.0],"scaleRange":[0.75,1.5],"seed":42}"#,
        )
        .unwrap();
        match rnd {
            SceneOpIn::Randomize { rotation_deg, scale_range, seed, .. } => {
                assert_eq!(rotation_deg, Some([-45.0, 45.0]));
                assert_eq!(scale_range, Some([0.75, 1.5]));
                assert_eq!(seed, 42);
            }
            _ => panic!("wrong op"),
        }
        let rot = parse_wire(r#"{"kind":"rotate","ids":[0],"axis":"x","degrees":15.0}"#).unwrap();
        assert!(matches!(rot, SceneOpIn::Rotate { .. }));
        let euler = parse_wire(
            r#"{"kind":"setRotationEuler","ids":[0],"euler":[10.0,20.0,30.0]}"#,
        )
        .unwrap();
        assert!(matches!(euler, SceneOpIn::SetRotationEuler { .. }));
        let snap = parse_wire(r#"{"kind":"snapToGround","ids":[0],"zOffset":0.25}"#).unwrap();
        assert!(matches!(snap, SceneOpIn::SnapToGround { .. }));
        let del = parse_wire(r#"{"kind":"deleteObjects","ids":[0]}"#).unwrap();
        assert!(matches!(del, SceneOpIn::DeleteObjects { .. }));
        let scale = parse_wire(r#"{"kind":"scale","ids":[0],"scale":[2.0,2.0,2.0]}"#).unwrap();
        assert!(matches!(scale, SceneOpIn::Scale { .. }));
        let scale_by =
            parse_wire(r#"{"kind":"scaleBy","ids":[0],"factor":[1.5,1.5,1.5]}"#).unwrap();
        assert!(matches!(scale_by, SceneOpIn::ScaleBy { .. }));
        let reset_r = parse_wire(r#"{"kind":"resetRotation","ids":[0]}"#).unwrap();
        assert!(matches!(reset_r, SceneOpIn::ResetRotation { .. }));
        let reset_s = parse_wire(r#"{"kind":"resetScale","ids":[0]}"#).unwrap();
        assert!(matches!(reset_s, SceneOpIn::ResetScale { .. }));
        assert!(parse_wire(r#"{"kind":"bilinmeyen","ids":[0]}"#).is_err());
        assert!(parse_wire(r#"{"kind":"rotate","ids":[0]}"#).is_err());
        // S19c terrain wire ops.
        let ts = parse_wire(
            r#"{"kind":"terrainStroke","layerSpec":-7793,"mode":"raise","samples":[[1.0,2.0]],"radius":1.5,"weight":0.8,"hardness":0.5,"strength":0.25}"#,
        )
        .unwrap();
        match ts {
            SceneOpIn::TerrainStroke { layer_spec, mode, samples, radius, weight, hardness, strength, .. } => {
                assert_eq!(layer_spec, -7793);
                assert_eq!(mode, TerrainBrushMode::Raise);
                assert_eq!(samples, vec![[1.0, 2.0]]);
                assert_eq!(radius, 1.5);
                assert_eq!(weight, 0.8);
                assert_eq!(hardness, 0.5);
                assert_eq!(strength, Some(0.25));
            }
            _ => panic!("wrong terrain stroke op"),
        }
        let tf = parse_wire(
            r#"{"kind":"terrainFill","layerSpec":2,"mode":"paint","value":0.0}"#,
        )
        .unwrap();
        assert!(matches!(
            tf,
            SceneOpIn::TerrainFill { layer_spec: 2, mode: TerrainFillMode::TexturePaint, .. }
        ));
        assert!(parse_wire(
            r#"{"kind":"terrainStroke","layerSpec":2,"mode":"nope","samples":[],"radius":1.0,"weight":1.0,"hardness":1.0}"#
        )
        .is_err());
    }

    fn v4_with_terrain_section() -> Vec<u8> {
        use uw_sco::{
            encode_rle, LayerCells, LayerKind, COLOR_DEFAULT_HINT, SCO_MAGIC, TERRAIN_MAGIC,
        };
        let mut content = Vec::new();
        u32w(&mut content, 3);
        u32w(&mut content, 4); // w
        u32w(&mut content, 3); // h
        // turf u8 layer (12 cells)
        let turf = encode_rle(LayerKind::U8, &LayerCells::U8(vec![0; 12]), 4, 3).unwrap();
        i32w(&mut content, 2);
        u32w(&mut content, 4);
        content.extend_from_slice(b"turf");
        u32w(&mut content, 1);
        content.extend_from_slice(&turf);
        // elevation f32 layer
        let elev = encode_rle(LayerKind::F32Elevation, &LayerCells::F32(vec![0.0; 12]), 4, 3).unwrap();
        i32w(&mut content, -7793);
        u32w(&mut content, 16);
        content.extend_from_slice(b"ground_elevation");
        u32w(&mut content, 1);
        content.extend_from_slice(&elev);
        // color u32 layer
        let color =
            encode_rle(LayerKind::U32Color, &LayerCells::U32(vec![COLOR_DEFAULT_HINT; 12]), 4, 3)
                .unwrap();
        i32w(&mut content, -12565);
        u32w(&mut content, 15);
        content.extend_from_slice(b"ground_leveling");
        u32w(&mut content, 1);
        content.extend_from_slice(&color);
        let mut terrain = Vec::new();
        u32w(&mut terrain, TERRAIN_MAGIC);
        u32w(&mut terrain, content.len() as u32);
        terrain.extend_from_slice(&content);
        let base = minimal_v4("");
        let mut file = Vec::new();
        file.extend_from_slice(&base);
        file.extend_from_slice(&terrain);
        file
    }

    fn i32w(out: &mut Vec<u8>, v: i32) {
        out.extend_from_slice(&v.to_le_bytes());
    }

    #[test]
    fn terrain_stroke_preview_undo_save_and_color_gate() {
        let _g = test_lock();
        let root = temp_root("terrain_edit");
        let bytes = v4_with_terrain_section();
        let target = root.join("assets/scenes/tepe.sco");
        std::fs::write(&target, &bytes).unwrap();
        let root_s = root.to_string_lossy().into_owned();
        let dto = scene_open_inner(&root_s, None, Some("tepe")).unwrap();
        assert!(dto.writable);
        assert!(dto.capabilities.edit_terrain_texture);
        assert!(dto.capabilities.edit_terrain_elevation);
        assert!(!dto.capabilities.edit_terrain_color);
        let reason = dto.capabilities.edit_terrain_color_reason.clone().unwrap();
        assert!(reason.contains("CHECKUP #5"));
        let doc_id = dto.doc_id.clone();
        let orig = scene_preview_inner(&doc_id).unwrap();
        let orig_u8 = orig
            .terrain
            .as_ref()
            .unwrap()
            .layers
            .iter()
            .find(|l| l.spec_no == 2)
            .unwrap()
            .cells_b64
            .clone()
            .unwrap();

        // Paint with a stroke (one history entry), preview reflects session cells.
        let op: SceneOpInWire = serde_json::from_str(
            r#"{"kind":"terrainStroke","layerSpec":2,"mode":"paint","samples":[[1.0,1.0]],"radius":0.6,"weight":1.0,"hardness":1.0}"#,
        )
        .unwrap();
        let out = scene_apply_inner(&doc_id, op.into_op().unwrap()).unwrap();
        assert!(out.state.dirty);
        assert!(out.state.can_undo);
        assert!(out.state.undo_label.as_deref().unwrap().contains("doksu") || out.state.undo_label.is_some());
        assert!(!out.state.capabilities.edit_terrain_color);
        let preview = scene_preview_inner(&doc_id).unwrap();
        let new_u8 = preview
            .terrain
            .as_ref()
            .unwrap()
            .layers
            .iter()
            .find(|l| l.spec_no == 2)
            .unwrap()
            .cells_b64
            .clone()
            .unwrap();
        assert_ne!(orig_u8, new_u8);
        let decoded = base64::engine::general_purpose::STANDARD.decode(&new_u8).unwrap();
        assert_eq!(decoded[1 * 4 + 1], 255);

        // Elevation raise (second history entry), then undo twice.
        let elev_op: SceneOpInWire = serde_json::from_str(
            r#"{"kind":"terrainStroke","layerSpec":-7793,"mode":"raise","samples":[[2.0,2.0]],"radius":0.6,"weight":1.0,"hardness":1.0,"strength":1.5}"#,
        )
        .unwrap();
        let out2 = scene_apply_inner(&doc_id, elev_op.into_op().unwrap()).unwrap();
        assert!(out2.state.can_undo);
        let preview2 = scene_preview_inner(&doc_id).unwrap();
        let elev_b64 = preview2
            .terrain
            .as_ref()
            .unwrap()
            .layers
            .iter()
            .find(|l| l.kind == "f32")
            .unwrap()
            .cells_b64
            .clone()
            .unwrap();
        let elev_bytes = base64::engine::general_purpose::STANDARD.decode(&elev_b64).unwrap();
        let mut vals = Vec::new();
        for chunk in elev_bytes.chunks_exact(4) {
            vals.push(f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
        }
        assert!((vals[2 * 4 + 2] - 1.5).abs() < 1e-6);

        let st1 = scene_undo_inner(&doc_id).unwrap();
        assert!(st1.dirty && st1.can_redo);
        let preview_u = scene_preview_inner(&doc_id).unwrap();
        let elev_after_undo = preview_u
            .terrain
            .as_ref()
            .unwrap()
            .layers
            .iter()
            .find(|l| l.kind == "f32")
            .unwrap()
            .cells_b64
            .clone()
            .unwrap();
        let eb = base64::engine::general_purpose::STANDARD.decode(&elev_after_undo).unwrap();
        assert!(eb.iter().all(|b| *b == 0));
        let st2 = scene_undo_inner(&doc_id).unwrap();
        assert!(!st2.dirty && !st2.can_undo);
        let preview_undo = scene_preview_inner(&doc_id).unwrap();
        assert_eq!(
            preview_undo.terrain.as_ref().unwrap().layers.iter().find(|l| l.spec_no == 2).unwrap().cells_b64.as_deref(),
            Some(orig_u8.as_str())
        );
        let st3 = scene_redo_inner(&doc_id).unwrap();
        assert!(st3.dirty);

        // Color stroke is gated with clear reason, model unchanged.
        let color_op: SceneOpInWire = serde_json::from_str(
            r#"{"kind":"terrainStroke","layerSpec":-12565,"mode":"color","samples":[[0.0,0.0]],"radius":1.0,"weight":1.0,"hardness":1.0,"color":1122867}"#,
        )
        .unwrap();
        let before = scene_state_inner(&doc_id).unwrap();
        let err = scene_apply_inner(&doc_id, color_op.into_op().unwrap()).err().unwrap();
        assert!(err.contains("SCO-E-TERRAIN-COLOR-GATED"));
        let after = scene_state_inner(&doc_id).unwrap();
        assert_eq!(before.findings.len(), after.findings.len());
        assert_eq!(before.can_undo, after.can_undo);

        // Fill op applies as one history step and saves safely with backup.
        let fill_op: SceneOpInWire = serde_json::from_str(
            r#"{"kind":"terrainFill","layerSpec":2,"mode":"paint","value":0.0}"#,
        )
        .unwrap();
        let filled = scene_apply_inner(&doc_id, fill_op.into_op().unwrap()).unwrap();
        assert!(filled.state.dirty);
        let sha_before = sha256_hex(&std::fs::read(&target).unwrap());
        let saved = scene_save_inner(
            &doc_id,
            Some(&sha256_hex(&std::fs::read(&target).unwrap())),
            false,
            false,
            false,
        );
        assert!(saved.is_ok(), "save failed: {:?}", saved.err());
        let saved = saved.unwrap();
        assert!(saved.backup_id.is_some());
        assert_ne!(saved.sha256, sha_before);
        let disk = std::fs::read(&target).unwrap();
        let parsed = parse_sco(&disk);
        assert_eq!(parsed.tail_bytes, 0);
        let turf_layer = parsed
            .terrain
            .as_ref()
            .unwrap()
            .layers
            .iter()
            .find(|l| l.spec_no == 2)
            .unwrap();
        match turf_layer.cells.as_ref().unwrap() {
            LayerCells::U8(v) => assert!(v.iter().all(|c| *c == 255)),
            _ => panic!("expected u8"),
        }
        // Untouched elevation/color layer bytes equal original.
        let orig_parsed = parse_sco(&bytes);
        let ot = orig_parsed.terrain.as_ref().unwrap();
        let nt = parsed.terrain.as_ref().unwrap();
        for spec in [-7793, -12565] {
            let ol = ot.layers.iter().find(|l| l.spec_no == spec).unwrap();
            let nl = nt.layers.iter().find(|l| l.spec_no == spec).unwrap();
            assert_eq!(&disk[nl.rle_span.0..nl.rle_span.1], &bytes[ol.rle_span.0..ol.rle_span.1]);
        }
        // Backup file exists in the shared backup folder.
        assert!(root.join(".uw-studio/backups/scenes/manifest.json").exists());
        scene_close_inner(&doc_id).unwrap();
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn terrain_code_dto_uses_camel_case_and_reports_errors() {
        let decoded = terrain_code_result_out(decode_terrain_code(
            "0x0000000030015f2b000350d4000011a4000017ee000054af",
        ));
        assert!(decoded.valid);
        let f = decoded.fields.clone().unwrap();
        assert_eq!(f.seed_1, 0x54af);
        assert_eq!(f.region_type, 3);
        let json = serde_json::to_string(&f).unwrap();
        for key in ["\"seed1\"", "\"deepWater\"", "\"sizeX\"", "\"regionType\"", "\"disableGrass\""] {
            assert!(json.contains(key), "missing {key} in {json}");
        }
        let round = terrain_code_result_out(encode_terrain_code(&f.to_fields()));
        assert!(round.valid);
        assert_eq!(round.hex, decoded.hex);
        let bad = terrain_code_result_out(decode_terrain_code("0xzz"));
        assert!(!bad.valid && bad.fields.is_none() && !bad.errors.is_empty());
        let mut bad_fields = f.clone();
        bad_fields.seed_1 = 0x8000_0000;
        let bad_enc = terrain_code_result_out(encode_terrain_code(&bad_fields.to_fields()));
        assert!(!bad_enc.valid);
        assert_eq!(bad_enc.errors[0].field.as_deref(), Some("seed_1"));
    }

    fn v4_ai_terrain_fixture() -> Vec<u8> {
        let mut out = Vec::new();
        u32w(&mut out, uw_sco::SCO_MAGIC);
        u32w(&mut out, 4);
        u32w(&mut out, 1);
        // one prop object
        u32w(&mut out, 0);
        u32w(&mut out, 7);
        u32w(&mut out, 0x1234_5678);
        for v in [1.0f32, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] {
            f32w(&mut out, v);
        }
        for v in [4.0f32, 5.0, 6.0] {
            f32w(&mut out, v);
        }
        let tag = "prop_a";
        u32w(&mut out, tag.len() as u32);
        out.extend_from_slice(tag.as_bytes());
        u32w(&mut out, 0);
        u32w(&mut out, 0);
        for v in [1.0f32, 1.0, 1.0] {
            f32w(&mut out, v);
        }
        // AI mesh: 3 vertices, 3 edges all face_count=-1, 1 triangle has_more=1 + extra=0
        let mut ai = Vec::new();
        u32w(&mut ai, 3);
        for v in [[0.0f32, 0.0, 0.0], [2.0, 0.0, 0.0], [0.0, 2.0, 0.0]] {
            for c in v {
                f32w(&mut ai, c);
            }
        }
        u32w(&mut ai, 3);
        for e in [[-1, 0, 1, -1, -1], [-1, 1, 2, -1, -1], [-1, 2, 0, -1, -1]] {
            for x in e {
                i32w(&mut ai, x);
            }
        }
        u32w(&mut ai, 1);
        u32w(&mut ai, 3);
        for i in [0u32, 1, 2] {
            u32w(&mut ai, i);
        }
        for e in [0u32, 1, 2] {
            u32w(&mut ai, e);
        }
        u32w(&mut ai, 1);
        u32w(&mut ai, 0);
        u32w(&mut out, ai.len() as u32);
        out.extend_from_slice(&ai);
        // Terrain: 2x2 with elevation only.
        let mut body = Vec::new();
        u32w(&mut body, 1);
        u32w(&mut body, 2);
        u32w(&mut body, 2);
        i32w(&mut body, uw_sco::SPEC_ELEVATION);
        let name = "ground_elevation";
        u32w(&mut body, name.len() as u32);
        body.extend_from_slice(name.as_bytes());
        u32w(&mut body, 1);
        u32w(&mut body, 0);
        u32w(&mut body, 4);
        for c in [0.0f32, 1.0, 2.0, 3.0] {
            f32w(&mut body, c);
        }
        u32w(&mut out, uw_sco::TERRAIN_MAGIC);
        u32w(&mut out, body.len() as u32);
        out.extend_from_slice(&body);
        out
    }

    #[test]
    fn s19d_ai_vertices_obj_heightmap_prefab_flow() {
        let _lock = test_lock();
        clear_docs();
        let root = temp_root("s19d_flow");
        let rel = "assets/scenes/s19d_test.sco";
        let target = root.join("assets").join("scenes").join("s19d_test.sco");
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        let bytes = v4_ai_terrain_fixture();
        std::fs::write(&target, &bytes).unwrap();
        let opened = scene_open_inner(root.to_str().unwrap(), Some(rel), None).unwrap();
        assert!(opened.writable);
        assert!(opened.capabilities.edit_ai_vertices);
        assert!(!opened.capabilities.edit_ai_topology);
        assert!(opened
            .capabilities
            .edit_ai_topology_reason
            .as_deref()
            .unwrap()
            .contains("CHECKUP #11"));
        assert_eq!(opened.ai.vertices.len(), 3);
        let diag = opened.ai.diagnostics.as_ref().unwrap();
        assert_eq!(diag.components, 1);
        assert_eq!(diag.boundary_edges, 3);
        assert_eq!(diag.face_count_minus_one, 3);
        assert_eq!(diag.has_more_faces, 1);
        assert!(diag.topology_data_eligible);
        let doc_id = opened.doc_id.clone();

        // P1 AI vertex move via wire op + preview + save + undo/redo.
        let mv: SceneOpInWire = serde_json::from_str(
            r#"{"kind":"aiMoveVertices","ids":[1],"delta":[1.5,-0.5,2.0]}"#,
        )
        .unwrap();
        let applied = scene_apply_inner(&doc_id, mv.into_op().unwrap()).unwrap();
        assert!(applied.state.dirty);
        assert_eq!(applied.state.ai.vertices[1], [3.5, -0.5, 2.0]);
        let prev = scene_preview_inner(&doc_id).unwrap();
        let flat = base64::engine::general_purpose::STANDARD
            .decode(prev.ai.as_ref().unwrap().vertices_b64.as_bytes())
            .unwrap();
        let f: Vec<f32> = flat
            .chunks_exact(4)
            .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
            .collect();
        assert_eq!(&f[3..6], &[3.5, -0.5, 2.0]);
        // Topology wire op is gated and does not change state.
        let topo: SceneOpInWire =
            serde_json::from_str(r#"{"kind":"aiTopology","topologyOp":"weld"}"#).unwrap();
        let err = scene_apply_inner(&doc_id, topo.into_op().unwrap())
            .err()
            .unwrap();
        assert!(err.contains("SCO-E-AI-TOPOLOGY-GATED"), "{err}");
        assert_eq!(scene_state_inner(&doc_id).unwrap().ai.vertices[1], [3.5, -0.5, 2.0]);

        // OBJ export writes atomically; topology-changing import is refused.
        let obj_path = root.join("exports").join("ai.obj");
        let exported = scene_ai_obj_export_inner(&doc_id, obj_path.to_str()).unwrap();
        assert!(exported.text.contains("v 3.5 -0.5 2.0"));
        assert_eq!(std::fs::read(&obj_path).unwrap(), exported.text.as_bytes());
        let bad_obj = "v 0 0 0\nv 1 0 0\nv 0 1 0\nv 1 1 0\nf 1 2 3 4\n";
        let preview_bad =
            scene_ai_obj_import_inner(&doc_id, Some(bad_obj), None, false).unwrap();
        assert!(!preview_bad.applied && !preview_bad.topology_matches);
        let err = scene_ai_obj_import_inner(&doc_id, Some(bad_obj), None, true)
            .err()
            .unwrap();
        assert!(err.contains("SCO-E-AI-OBJ-TOPOLOGY"), "{err}");
        let good_obj = exported.text.replace("v 3.5 -0.5 2.0", "v 4.0 0.0 0.0");
        let preview_ok =
            scene_ai_obj_import_inner(&doc_id, Some(good_obj.as_str()), None, false).unwrap();
        assert!(preview_ok.topology_matches);
        let imported =
            scene_ai_obj_import_inner(&doc_id, Some(good_obj.as_str()), None, true).unwrap();
        assert!(imported.applied && imported.changed == 1);
        assert_eq!(scene_state_inner(&doc_id).unwrap().ai.vertices[1], [4.0, 0.0, 0.0]);
        let st_undo = scene_undo_inner(&doc_id).unwrap();
        assert_eq!(st_undo.ai.vertices[1], [3.5, -0.5, 2.0]);

        // Heightmap export (PNG + JSON) and gated/confirmed import.
        let hm_path = root.join("exports").join("hm.png");
        let hm = scene_heightmap_export_inner(&doc_id, hm_path.to_str()).unwrap();
        assert_eq!((hm.width, hm.height), (2, 2));
        assert!(hm_path.exists());
        assert!(hm_path.with_extension("json").exists());
        let preview_hm = scene_heightmap_import_inner(
            &doc_id,
            Some(&hm.png_b64),
            None,
            Some(&hm.meta_json),
            None,
            false,
            false,
        )
        .unwrap();
        assert!(!preview_hm.applied && preview_hm.cells == 4);
        let err = scene_heightmap_import_inner(
            &doc_id,
            Some(&hm.png_b64),
            None,
            Some(&hm.meta_json),
            None,
            true,
            false,
        )
        .err()
        .unwrap();
        assert!(err.contains("SCENE_CONFIRM_REQUIRED"), "{err}");
        // Change elevation via bulk offset, then import original heightmap.
        let off: SceneOpInWire =
            serde_json::from_str(r#"{"kind":"terrainOffset","amount":2.5}"#).unwrap();
        let off_applied = scene_apply_inner(&doc_id, off.into_op().unwrap()).unwrap();
        assert!(off_applied.state.dirty);
        let imp = scene_heightmap_import_inner(
            &doc_id,
            Some(&hm.png_b64),
            None,
            Some(&hm.meta_json),
            None,
            true,
            true,
        )
        .unwrap();
        assert!(imp.applied && imp.changed == 4 && imp.clipped == 0);

        // Prefab export/apply + undo.
        let pre = scene_prefab_export_inner(&doc_id, &[0], "tek", None, None).unwrap();
        assert!(pre.text.contains("\"uw-prefab/1\""));
        let placed = scene_prefab_apply_inner(&doc_id, Some(&pre.text), None, [10.0, 20.0, 30.0]).unwrap();
        assert_eq!(placed.added.len(), 1);
        assert_eq!(placed.state.objects.len(), 2);
        let added = placed.state.objects.iter().find(|o| o.index == placed.added[0]).unwrap();
        assert_eq!(added.pos, [10.0, 20.0, 30.0]);
        let after_undo_prefab = scene_undo_inner(&doc_id).unwrap();
        assert_eq!(after_undo_prefab.objects.len(), 1);

        // Save: backup + atomic write; AI edges/faces bytes preserved.
        let before_save_sha = sha256_hex(&std::fs::read(&target).unwrap());
        let saved = scene_save_inner(&doc_id, Some(&before_save_sha), true, false, false).unwrap();
        assert!(saved.ok && saved.backup_id.is_some());
        let disk = std::fs::read(&target).unwrap();
        assert_eq!(disk.len(), bytes.len());
        let parsed = parse_sco(&disk);
        assert_eq!(parsed.ai_mesh.as_ref().unwrap().vertices[1], [3.5, -0.5, 2.0]);
        assert_eq!(parsed.ai_mesh.as_ref().unwrap().edges[0][0], -1);
        assert_eq!(parsed.ai_mesh.as_ref().unwrap().faces[0].has_more, 1);
        assert_eq!(
            parsed.ai_mesh.as_ref().unwrap().faces[0].extra,
            Some(0)
        );
        // Heightmap import restored elevation to original values.
        match parsed.terrain.as_ref().unwrap().layers[0].cells.as_ref().unwrap() {
            LayerCells::F32(c) => {
                for (a, b) in c.iter().zip([0.0f32, 1.0, 2.0, 3.0].iter()) {
                    assert!((a - b).abs() < 1e-4, "{a} vs {b}");
                }
            }
            _ => panic!("elevation"),
        }
        // Forbidden export target is refused.
        let bad_dest = root.join("SceneObj").join("x.obj");
        let err = scene_ai_obj_export_inner(&doc_id, bad_dest.to_str()).err().unwrap();
        assert!(err.contains("SCENE_BAD_PATH"), "{err}");
        scene_close_inner(&doc_id).unwrap();
        let _ = std::fs::remove_dir_all(&root);
    }
}
