//! Payload shapes shared with the frontend (must match `studio/src/api.ts`).

use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// Payload shapes (must match `studio/src/api.ts`)
// ---------------------------------------------------------------------------

#[derive(Serialize)]
pub(crate) struct ModBlockRef {
    pub(crate) id: String,
    pub(crate) label: String,
}

#[derive(Serialize)]
pub(crate) struct ModRecordRef {
    pub(crate) id: String,
}

#[derive(Serialize)]
pub(crate) struct ModTableInfo {
    pub(crate) blocks: Vec<ModBlockRef>,
    pub(crate) records: Vec<ModRecordRef>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ModSummary {
    pub(crate) folder: String,
    pub(crate) uw_dir: String,
    pub(crate) tables: std::collections::BTreeMap<String, ModTableInfo>,
    pub(crate) variables: Vec<String>,
    pub(crate) report: Option<String>,
    pub(crate) block_count: usize,
    pub(crate) record_count: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct XrefHitOut {
    pub(crate) kind: String,
    pub(crate) op_name: String,
    pub(crate) block_label: String,
    pub(crate) table: String,
}

#[derive(Serialize)]
pub(crate) struct RecordRow {
    pub(crate) id: String,
    pub(crate) value: serde_json::Value,
}

#[derive(Serialize)]
pub(crate) struct FileEntry {
    pub(crate) path: String,
    pub(crate) rel: String,
    pub(crate) name: String,
    pub(crate) kind: &'static str,
    pub(crate) ext: String,
}

/// `list_files` result: the entries plus whether the backend caps
/// (`MAX_LIST_ENTRIES = 100_000` entries / `MAX_LIST_DEPTH = 16`, see
/// `platform.rs`) cut the listing short, so the tree can say
/// "liste kısaltıldı" instead of silently showing a partial folder.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ListFilesOut {
    pub(crate) entries: Vec<FileEntry>,
    pub(crate) truncated: bool,
}

/// `project_records` result: the tables plus what the scan had to skip or
/// cut, so Forge/Translate never present a partial scan as the whole
/// project. `warnings` names skipped files (capped in the backend message)
/// and the budget/cap notes.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ProjectRecordsOut {
    pub(crate) tables: std::collections::BTreeMap<String, Vec<RecordRow>>,
    pub(crate) warnings: Vec<String>,
    pub(crate) skipped_files: usize,
    pub(crate) truncated: bool,
}

/// One field of a `table_project_records` record: schema type text, whether
/// the project file writes it, the effective value (decoded JSON when the
/// atlas base could be read, else the written literal), and its kit-layout
/// text (what a later save writes back).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TableFieldOut {
    pub(crate) name: String,
    pub(crate) ty: String,
    pub(crate) written: bool,
    pub(crate) value: serde_json::Value,
    pub(crate) text: String,
}

/// One project record declaration (`new … like …` or `override …`) with its
/// fields. `error` carries the record-layer validation verdict when one ran.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TableRecordOut {
    pub(crate) kind: String,
    pub(crate) id: String,
    pub(crate) mode: String,
    pub(crate) like: Option<String>,
    pub(crate) file: String,
    pub(crate) line: u64,
    pub(crate) error: Option<String>,
    pub(crate) fields: Vec<TableFieldOut>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TableSchemaPartOut {
    pub(crate) name: String,
    pub(crate) ty: Option<String>,
    pub(crate) shift: u32,
    pub(crate) width: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TableSchemaEnumOut {
    /// Mask number, or `null` when it named a constant the atlas lacks.
    pub(crate) mask: Option<u64>,
    pub(crate) mask_text: String,
    pub(crate) prefix: String,
    /// Kit constants selectable for this masked group (value fits the mask).
    pub(crate) options: Vec<TableFlagConstantOut>,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TableFlagConstantOut {
    pub(crate) name: String,
    /// Integer value of the kit constant; `null` when it is not an integer.
    pub(crate) value: Option<i64>,
    /// Bit position when the constant is a single bit, else `null`.
    pub(crate) bit: Option<u32>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TableSchemaFieldOut {
    pub(crate) name: String,
    pub(crate) ty: String,
    pub(crate) optional: bool,
    /// True when the field has no schema default and must be written from scratch.
    pub(crate) required: bool,
    pub(crate) source: String,
    /// Schema `default` column (empty value), or `null`.
    pub(crate) default: serde_json::Value,
    pub(crate) none: serde_json::Value,
    pub(crate) zero: Option<String>,
    pub(crate) enums: Vec<TableSchemaEnumOut>,
    /// Kit constants named by a `flags:` field's prefixes (deduplicated by value).
    pub(crate) flag_constants: Vec<TableFlagConstantOut>,
    pub(crate) parts: Vec<TableSchemaPartOut>,
}

/// One record table's schema descriptor (kind word + ordered fields).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TableInfoOut {
    pub(crate) table: String,
    pub(crate) kind: String,
    pub(crate) id_prefix: String,
    pub(crate) list: bool,
    pub(crate) fields: Vec<TableSchemaFieldOut>,
}

/// `table_project_records` result. `atlasFound=false` means typed decode was
/// impossible (no atlas reachable): fields then carry written values only
/// and `warnings` says so — inherited values are never fabricated.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TableProjectRecordsOut {
    pub(crate) tables: std::collections::BTreeMap<String, Vec<TableRecordOut>>,
    pub(crate) schemas: Vec<TableInfoOut>,
    pub(crate) warnings: Vec<String>,
    pub(crate) atlas_found: bool,
    pub(crate) truncated: bool,
    /// FNV-1a content hash per project-relative `.uw` file shown in `tables`,
    /// used as the optimistic-concurrency token for save operations.
    pub(crate) file_hashes: std::collections::BTreeMap<String, String>,
    /// True when the folder is a core UW project (`main.uw` present and not
    /// an old-syntax `mod …` file) — the shape this reader understands.
    pub(crate) core_project: bool,
}

/// One line containing the needle (`references_search` result row).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ReferenceHitOut {
    pub(crate) file: String,
    pub(crate) line: u64,
    pub(crate) text: String,
}

/// `references_search` result: matching lines plus whether the scan caps
/// (files/bytes) cut the walk short, so a partial scan never reads complete.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ReferencesOut {
    pub(crate) hits: Vec<ReferenceHitOut>,
    pub(crate) truncated: bool,
}

/// One watched file's identity (`watch_snapshot` row): project-relative
/// path, modification time (epoch seconds), and size — the Watch panel
/// diffs snapshots itself, so the backend stays stateless.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WatchEntryOut {
    pub(crate) path: String,
    pub(crate) mtime: u64,
    pub(crate) len: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WatchSnapshotOut {
    pub(crate) entries: Vec<WatchEntryOut>,
    pub(crate) truncated: bool,
}

/// One edited field for `table_save_record_fields`: the field (or packed
/// `bits` part) name and its new kit-layout value text.
#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TableSaveFieldIn {
    pub(crate) name: String,
    pub(crate) text: String,
}

/// One operation of `table_apply_changes` (all-or-nothing multi-file save).
/// `op` selects the operation:
/// - `edit`: splice `fields` into an existing declaration.
/// - `clear`: remove field `field` from an existing declaration.
/// - `create`: append a new `new … like …` / `new … like none` / `override …`
///   declaration (or create the file when it does not exist yet).
/// - `delete` (S09): remove a project `new` declaration from its source file
///   (mode must be `new`; Native records are never deleted).
/// - `revert_override` (S09): remove one project `override` declaration so the
///   underlying Native record applies again (mode must be `override`).
/// - `restore`: replace (content `Some`) or delete (content `None`) a file,
///   validating restored content through the parser and the record layer.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TableChangeIn {
    pub(crate) op: String,
    pub(crate) file: String,
    /// Optimistic-concurrency token: the file hash seen at read time, or
    /// `"absent"` when the file must not exist yet.
    #[serde(default)]
    pub(crate) expected_hash: Option<String>,
    #[serde(default)]
    pub(crate) mode: Option<String>,
    #[serde(default)]
    pub(crate) kind: Option<String>,
    #[serde(default)]
    pub(crate) id: Option<String>,
    #[serde(default)]
    pub(crate) like: Option<String>,
    #[serde(default)]
    pub(crate) fields: Vec<TableSaveFieldIn>,
    #[serde(default)]
    pub(crate) field: Option<String>,
    /// Restore only: `None` deletes the file.
    #[serde(default)]
    pub(crate) content: Option<String>,
}

/// Per-file outcome of `table_apply_changes`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TableSavedFileOut {
    pub(crate) file: String,
    pub(crate) changed: bool,
    /// Content hash after the operation (`null` when the file ended deleted).
    pub(crate) after_hash: Option<String>,
    pub(crate) before_exists: bool,
    /// Exact previous content (for the undo step); `null` when absent.
    pub(crate) before_content: Option<String>,
    /// Project-relative backup file written before the change, when any.
    pub(crate) backup: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TableApplyOut {
    pub(crate) files: Vec<TableSavedFileOut>,
    pub(crate) warnings: Vec<String>,
}

/// One entry of the Record Workshop backup manifest.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TableBackupEntryOut {
    pub(crate) file: String,
    pub(crate) backup: String,
    pub(crate) at: u64,
    pub(crate) bytes: usize,
    pub(crate) reason: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TableBackupsOut {
    pub(crate) tool: String,
    pub(crate) keep_per_file: usize,
    pub(crate) entries: Vec<TableBackupEntryOut>,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Diagnostic {
    pub(crate) file: String,
    pub(crate) line: u64,
    pub(crate) column: u64,
    pub(crate) end_line: u64,
    pub(crate) end_column: u64,
    pub(crate) severity: String,
    pub(crate) code: String,
    pub(crate) message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) help: Option<String>,
}


#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CaptureResult {
    pub(crate) code: i32,
    pub(crate) stdout: String,
    pub(crate) stderr: String,
}

// ---------------------------------------------------------------------------
// BRF (parse_brf_summary / parse_brf_mesh) — see `docs/bilgi/brf-formati.md`
// ---------------------------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BrfBboxOut {
    pub(crate) min: [f32; 3],
    pub(crate) max: [f32; 3],
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BrfMeshSummaryOut {
    pub(crate) name: String,
    pub(crate) material_name: String,
    pub(crate) flags: u32,
    pub(crate) vertex_count: usize,
    pub(crate) position_count: usize,
    pub(crate) triangle_count: usize,
    pub(crate) extra_frames: u32,
    pub(crate) bone_groups: u32,
    pub(crate) bbox: Option<BrfBboxOut>,
    pub(crate) has_tangents: bool,
    pub(crate) warband_format: bool,
    /// The mesh material's `diffuse_a` texture name, when resolvable —
    /// local material first, then the summary's sibling resolution
    /// (`resolution.found`), exactly as in mesh detail; `null` when the
    /// mesh has no material, the material is unknown, or `diffuse_a`
    /// is empty.
    pub(crate) texture_name: Option<String>,
    /// First existing `<name>.dds` next to the origin `.brf`
    /// (resolution order in `commands::resolve_brf_texture_path`);
    /// `null` when none exists (or `texture_name` is `null`). Lets the
    /// panel badge a missing texture before mesh detail loads.
    pub(crate) texture_path: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BrfMaterialOut {
    pub(crate) name: String,
    pub(crate) flags: u32,
    pub(crate) shader_name: String,
    pub(crate) diffuse_a: String,
    pub(crate) diffuse_b: String,
    pub(crate) bump: String,
    pub(crate) environ: String,
    pub(crate) specular: String,
    pub(crate) specular_coeff: f32,
    pub(crate) specular_color: [f32; 3],
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BrfSummaryOut {
    pub(crate) path: String,
    pub(crate) file_name: String,
    pub(crate) size_bytes: u64,
    pub(crate) warband: bool,
    pub(crate) rfver: Option<u32>,
    pub(crate) meshes: Vec<BrfMeshSummaryOut>,
    /// This file's own materials first, then — appended in first-reference
    /// order — sibling-resolved materials that this file's meshes reference
    /// but that live in another `.brf` in the same folder (e.g.
    /// `materials.brf`; lane W6-4). No shape change: the frontend already
    /// treats this as a plain material list. Unreferenced sibling materials
    /// are not included; provenance is in `warnings`.
    pub(crate) materials: Vec<BrfMaterialOut>,
    pub(crate) textures: Vec<String>,
    pub(crate) shaders: Vec<String>,
    pub(crate) skeletons: Vec<String>,
    pub(crate) skeleton_anims: Vec<String>,
    pub(crate) bodies: Vec<String>,
    pub(crate) warnings: Vec<String>,
}

/// One expanded mesh (base frame). Buffer fields are base64-encoded
/// little-endian: `positions`/`normals`/`tangents` are `f32` triples per
/// vertex, `uvs` are raw `f32` pairs per vertex, `indices` are `u32` per
/// triangle corner, `colors` (when present) are `u32` per vertex and
/// `tangent_handedness` (when present) is one `u8` per vertex.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BrfMeshDetailOut {
    pub(crate) path: String,
    pub(crate) file_name: String,
    pub(crate) name: String,
    pub(crate) material_name: String,
    pub(crate) flags: u32,
    pub(crate) vertex_count: usize,
    pub(crate) triangle_count: usize,
    pub(crate) bbox: Option<BrfBboxOut>,
    /// Expanded positions: `pos[vertex.pos_idx]` per vertex (base frame).
    pub(crate) positions: String,
    pub(crate) normals: String,
    /// Raw BRF UVs — `v` is deliberately NOT flipped; the flip decision is
    /// pending a Phase-0 screenshot check (k-item, see
    /// `docs/bilgi/brf-formati.md` §5).
    pub(crate) uvs: String,
    pub(crate) indices: String,
    /// Per-vertex colors, present only when at least one stored color is not
    /// opaque white (`0xFFFFFFFF`); `null` otherwise.
    pub(crate) colors: Option<String>,
    /// Per-vertex tangents, present only for Warband tangent-space meshes.
    pub(crate) tangents: Option<String>,
    /// Per-vertex tangent handedness byte, paired with `tangents`.
    pub(crate) tangent_handedness: Option<String>,
    /// The mesh material's `diffuse_a` texture name, when resolvable —
    /// including when the material itself was resolved from a sibling
    /// `.brf` in the same folder (see `warnings` for the source file).
    pub(crate) texture_name: Option<String>,
    /// First existing `<name>.dds` next to the `.brf` (resolution order in
    /// `commands::resolve_brf_texture_path`); `null` when none exists.
    pub(crate) texture_path: Option<String>,
    pub(crate) warnings: Vec<String>,
}

// --- S26: richer 3D viewer data (lossless document, see `brf.rs`) ---------

/// One extra vertex frame (morph target): base64 LE f32 triples.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BrfExtraFrameOut {
    pub(crate) time: i32,
    /// `positions` count (matches the base position array in real files).
    pub(crate) position_count: usize,
    /// `normals` count (matches the vertex count in real files).
    pub(crate) normal_count: usize,
    pub(crate) positions: String,
    pub(crate) normals: String,
}

/// One skinning group: base64 LE buffers, one element per influence.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BrfSkinGroupOut {
    pub(crate) bone_id: u32,
    /// `i32` LE vertex indices into the mesh vertex array.
    pub(crate) vertex_indices: String,
    /// `f32` LE raw weights.
    pub(crate) weights: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BrfBoneOut {
    pub(crate) parent: i32,
    pub(crate) name: String,
    pub(crate) translation: [f32; 3],
    pub(crate) axis_x: [f32; 3],
    pub(crate) axis_y: [f32; 3],
    pub(crate) axis_z: [f32; 3],
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BrfSkeletonOut {
    pub(crate) name: String,
    pub(crate) bones: Vec<BrfBoneOut>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BrfAnimationInfoOut {
    pub(crate) name: String,
    pub(crate) bone_tracks: usize,
    pub(crate) rotation_keys: usize,
    pub(crate) root_keys: usize,
    pub(crate) min_frame: Option<i32>,
    pub(crate) max_frame: Option<i32>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BrfMaterialSlotOut {
    pub(crate) name: String,
    pub(crate) flags: u32,
    pub(crate) shader_name: String,
    pub(crate) diffuse_a: String,
    pub(crate) diffuse_b: String,
    pub(crate) bump: String,
    pub(crate) environ: String,
    pub(crate) specular: String,
    pub(crate) specular_coeff: f32,
    pub(crate) specular_color: [f32; 3],
    pub(crate) diffuse_a_path: Option<String>,
    pub(crate) diffuse_b_path: Option<String>,
    pub(crate) bump_path: Option<String>,
    pub(crate) environ_path: Option<String>,
    pub(crate) specular_path: Option<String>,
}

/// Full 3D-viewer payload for one mesh: the base-frame detail fields plus
/// morph frames, skinning groups, skeletons, animation summaries and the
/// resolved material slots (+ `.dds` paths for every slot).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BrfMeshViewOut {
    #[serde(flatten)]
    pub(crate) detail: BrfMeshDetailOut,
    /// `pos_idx` per vertex (`i32` LE), used to expand morph frames.
    pub(crate) pos_indices: String,
    pub(crate) extra_frames: Vec<BrfExtraFrameOut>,
    pub(crate) skin_groups: Vec<BrfSkinGroupOut>,
    pub(crate) skeletons: Vec<BrfSkeletonOut>,
    pub(crate) animations: Vec<BrfAnimationInfoOut>,
    pub(crate) material: Option<BrfMaterialSlotOut>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BrfRotKeyOut {
    pub(crate) frame: i32,
    pub(crate) quaternion: [f32; 4],
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BrfTransKeyOut {
    pub(crate) frame: i32,
    pub(crate) translation: [f32; 3],
}

/// One skeleton animation with all raw keys (quaternion component order is
/// preserved as stored; the viewer treats it as experimental).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BrfAnimationOut {
    pub(crate) name: String,
    pub(crate) bone_tracks: Vec<Vec<BrfRotKeyOut>>,
    pub(crate) root_translation: Vec<BrfTransKeyOut>,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub(crate) enum BrfBodyPartOut {
    Composite {
        children: Vec<BrfBodyPartOut>,
    },
    Sphere {
        radius: f32,
        center: [f32; 3],
        flags: u32,
    },
    Capsule {
        radius: f32,
        end_a: [f32; 3],
        end_b: [f32; 3],
        flags: u32,
    },
    Face {
        vertices: Vec<[f32; 3]>,
        flags: u32,
    },
    Manifold {
        vertices: Vec<[f32; 3]>,
        polygons: Vec<Vec<i32>>,
    },
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BrfBodyOut {
    pub(crate) name: String,
    pub(crate) root: BrfBodyPartOut,
    pub(crate) part_count: usize,
    pub(crate) polygon_count: usize,
    pub(crate) bbox: Option<BrfBboxOut>,
}

/// One lowered script of the open project (Sim panel list).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SimScriptOut {
    pub(crate) name: String,
    pub(crate) ops: usize,
    pub(crate) origin: Option<String>,
}

/// The project's lowered scripts (`sim_project`): every `fn` the core
/// compiler lowered, with op counts. Running one feeds the `uw_sim` Vm.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SimProjectOut {
    pub(crate) scripts: Vec<SimScriptOut>,
    pub(crate) warnings: Vec<String>,
}

/// One Native-base party from the atlas (Map Editor overlay): bare id,
/// display name, kind from the id prefix (`town`/`castle`/`village`, else
/// `party`), world coordinates, and `system` (true for `{!}` / `pf_disabled`
/// hidden engine placeholders that must not clutter the campaign map).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct NativePartyOut {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) kind: String,
    pub(crate) x: f64,
    pub(crate) y: f64,
    pub(crate) system: bool,
}

/// Atlas Native parties for the Map Editor base layer (`native_parties`).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct NativePartiesOut {
    pub(crate) parties: Vec<NativePartyOut>,
    pub(crate) skipped: usize,
}

/// Rasterized Warband `map.txt` terrain image + exact world coordinate bounds.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MapTerrainOut {
    pub(crate) data_url: String,
    pub(crate) min_x: f64,
    pub(crate) max_x: f64,
    pub(crate) min_y: f64,
    pub(crate) max_y: f64,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) vertices: usize,
    pub(crate) faces: usize,
    pub(crate) source_path: String,
}

/// Observable end state of one sim run (`sim_run`). `completed` is `None`
/// when the run errored (`error` set); caps bound the wire payload.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SimRunOut {
    pub(crate) script: String,
    pub(crate) completed: Option<bool>,
    pub(crate) error: Option<String>,
    pub(crate) steps: usize,
    pub(crate) messages: Vec<String>,
    pub(crate) log_messages: Vec<String>,
    /// `(name, value)` global pairs, sorted by name, capped.
    pub(crate) globals: Vec<(String, i64)>,
    pub(crate) current_menu: Option<i64>,
    pub(crate) current_scene: Option<i64>,
    pub(crate) trigger_result: i64,
    pub(crate) unbound_names: Vec<String>,
}

/// One declared UW symbol in the active workspace (Monaco Completion, Hover & F12 Go-to-Definition).
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WorkspaceSymbolOut {
    pub(crate) name: String,
    pub(crate) qualified: String,
    /// `"fn" | "var" | "const" | "class" | "event" | "record" | "override" | "menu" | "screen"`
    pub(crate) kind: String,
    pub(crate) detail: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) doc: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) meta: Option<String>,
    pub(crate) file: String,
    pub(crate) line: u32,
    pub(crate) column: u32,
}

/// Lightweight Atlas or project table item for Studio SearchSelect pickers.
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AtlasTableEntryOut {
    pub(crate) id: String,
    pub(crate) label: String,
    /// `"project"` | `"native"` | `"brf"`
    pub(crate) source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) detail: Option<String>,
}

/// Result of scaffolding a map location asset (custom map_icon, scene, or menu) into project `.uw`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MapLocationAssetOut {
    pub(crate) path: String,
    pub(crate) line: u32,
    pub(crate) id: String,
    pub(crate) kind: String,
    pub(crate) code: String,
}

/// Interactive 3D terrain mesh extracted directly from Warband's `map.txt`
/// (Map Editor 2.0 Phase 2 — Three.js WebGL 3D Calradia viewport).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MapTerrainMeshOut {
    /// Base64 little-endian `f32` triples `[worldX, worldY, worldZ]` per triangle corner (3 * faces).
    pub(crate) positions: String,
    /// Base64 `u8` RGB triples per triangle corner (3 * faces), pre-shaded with Warband biome + hillshade.
    pub(crate) colors: String,
    pub(crate) face_count: usize,
    pub(crate) vertex_count: usize,
    pub(crate) min_x: f64,
    pub(crate) max_x: f64,
    pub(crate) min_y: f64,
    pub(crate) max_y: f64,
    pub(crate) min_z: f64,
    pub(crate) max_z: f64,
    /// `gridSize x gridSize` row-major elevation lookup (world Z) for draping 3D pins & zones.
    pub(crate) grid_size: usize,
    pub(crate) height_grid: Vec<f32>,
    pub(crate) source_path: String,
}

/// Result of creating a new settlement or overriding a Native settlement from Map Editor.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MapPartyWriteOut {
    pub(crate) path: String,
    pub(crate) line: u32,
    pub(crate) id: String,
    pub(crate) mode: String,
}

/// Rendered UW-readable view of a Native atlas record (`uw view` in-process).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct NativeViewOut {
    pub(crate) target: String,
    pub(crate) code: String,
    pub(crate) written_ops: usize,
    pub(crate) total_ops: usize,
}

/// Result of scaffolding an `override <target>` block into `features/overrides.uw`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ScaffoldOverrideOut {
    pub(crate) path: String,
    pub(crate) line: u32,
    pub(crate) target: String,
    pub(crate) already_existed: bool,
}
