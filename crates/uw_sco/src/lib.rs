//! `uw_sco` — Mount & Blade: Warband SceneObj (`.sco`) parser and
//! raw-section-preserving editor/writer.
//!
//! S19a added the panic-free read-only parser. S19b added the edit model and
//! object writer (`edit`), the terrain RLE encoder (`rle`) and kept the crate
//! free of I/O, dependencies and `unsafe`: callers pass byte slices and
//! receive candidate byte buffers; only the Tauri layer touches the disk.
//! S19c adds editable terrain layers (brushes/fill in `terrain`), the
//! layout-preserving RLE encoder, and the `terrain_code` hex key codec.
//! Format layout and risk notes live in `docs/bilgi/studio_tasarim/SCO_BICIMI.md`
//! (S18) and `SAHNE_ATOLYESI.md` (S19).

pub mod ai;
pub mod edit;
pub mod heightmap;
pub mod parse;
pub mod prefab;
pub mod rle;
pub mod sha256;
pub mod terrain;
pub mod terrain_code;
pub mod types;

pub use ai::{
    ai_topology_gated_error, diagnose_ai, export_ai_obj, obj_matches_ai_topology,
    obj_topology_diff, parse_ai_obj, AiDiagnostics, AiEdit, ParsedAiObj,
    AI_TOPOLOGY_GATE_REASON_TR, MAX_AI_COORD, MAX_AI_OBJ_BYTES,
};
pub use edit::{
    axis_rotation, euler_zyx_to_matrix, matrix_to_euler_zyx, AddObjectSpec, DocSnapshot,
    EditDoc, EditError, EditObject, FieldPatch, RotationAxis, SplitMix64,
};
pub use heightmap::{
    decode_png_gray, elevation_to_heightmap, encode_png_gray16, heightmap_to_elevation,
    parse_heightmap_meta, HeightmapMeta, PngGray,
};
pub use prefab::{
    prefab_from_json, prefab_to_json, Prefab, PrefabObject, PREFAB_FORMAT,
};
pub use parse::parse_sco;
pub use rle::{encode_rle, encode_rle_with_runs};
pub use sha256::sha256_hex;
pub use terrain::{
    apply_fill, apply_stroke, falloff, color_gated_error, TerrainBrushMode, TerrainFillMode,
    TerrainFillSpec, TerrainStrokeSpec, ELEV_MAX, ELEV_MIN, MAX_BRUSH_RADIUS, MAX_BRUSH_STRENGTH,
};
pub use terrain_code::{
    decode_terrain_code, encode_terrain_code, TerrainCodeError, TerrainCodeFields,
    TerrainCodeResult, MAX_SEED,
};
pub use types::*;
