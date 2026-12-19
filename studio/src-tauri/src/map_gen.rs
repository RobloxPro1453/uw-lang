//! Procedural map generator service (S17): preview/commit commands, heavy
//! noise-layer cache, cancellation/progress plumbing, recipe persistence
//! (`.uw-studio/map_recipe.json`) and the bridge into the S16 terrain editing
//! session (`map_doc`). The generator itself lives in `map_gen_core.rs`.
//!
//! Safety: preview never touches the disk. Commit only updates the in-memory
//! S16 session as one undoable dirty draft (or opens a new session when the
//! workspace has no project `map.txt`); writing `map.txt` happens exclusively
//! through the S16 `map_doc_preflight` + `map_doc_save` pipeline (TOCTOU hash,
//! `.uw-studio/backups/map/` backup, atomic rename, read-back verification and
//! rollback). Recipes are written atomically inside `<workspace>/.uw-studio/`
//! and never inside the Module System kit folder.
#![allow(dead_code)]

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

use base64::Engine as _;
use serde::{Deserialize, Serialize};

use super::map_backups::sha256_hex_bytes;
use super::map_doc::{self, MapDocSnapshot};
use super::map_io::MapTextDoc;

#[path = "map_gen_core.rs"]
pub(crate) mod core;

pub(crate) use core::{CANCELLED_MSG, MAP_GEN_VERSION, RECIPE_SCHEMA_VERSION};
#[cfg(test)]
use core::{EROSION_MODES, NOISE_TYPES};
use core::{
    compute_noise_layer, decode_constraints, derive_fields, heights_fingerprint, noise_key_source,
    parse_generated_doc, MapGenParams, MapGenStats, NoiseLayer,
};

const RECIPE_REL_PATH: &str = ".uw-studio/map_recipe.json";
const CONSTRAINTS_FILE_NAME: &str = "map_recipe_constraints.b64";

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MapGenRequest {
    #[serde(default)]
    pub(crate) params: MapGenParams,
    /// Optional base64 little-endian f32 `N×N` constraint grid (-1..1).
    #[serde(default)]
    pub(crate) constraints: Option<String>,
    /// Client request id used for progress events and cooperative cancel.
    #[serde(default)]
    pub(crate) request_id: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MapGenBounds {
    pub(crate) min_x: f64,
    pub(crate) max_x: f64,
    pub(crate) min_y: f64,
    pub(crate) max_y: f64,
}

/// Saved generation recipe (`.uw-studio/map_recipe.json`). The same recipe +
/// generator version always yields the same `map.txt` bytes.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MapGenRecipe {
    pub(crate) version: u32,
    pub(crate) generator_version: u32,
    pub(crate) seed: u64,
    pub(crate) size: u32,
    pub(crate) bounds: MapGenBounds,
    pub(crate) params: MapGenParams,
    #[serde(default)]
    pub(crate) constraints_ref: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MapGenRecipeLoaded {
    pub(crate) recipe: MapGenRecipe,
    pub(crate) constraints: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MapGenPreviewOut {
    pub(crate) generator_version: u32,
    pub(crate) schema_version: u32,
    pub(crate) request_id: Option<String>,
    pub(crate) noise_key: String,
    pub(crate) preview_key: String,
    pub(crate) noise_cache_hit: bool,
    pub(crate) size: u32,
    pub(crate) vertex_count: usize,
    pub(crate) face_count: usize,
    pub(crate) min_x: f32,
    pub(crate) max_x: f32,
    pub(crate) min_y: f32,
    pub(crate) max_y: f32,
    pub(crate) min_z: f32,
    pub(crate) max_z: f32,
    /// Indexed vertex buffer: f32 little-endian x, y, z per vertex (base64).
    pub(crate) vertices: String,
    /// Triangle index buffer (base64 u32 little-endian).
    pub(crate) faces: String,
    /// Face offset buffer into `faces` (`face_count + 1` u32, base64).
    pub(crate) face_offsets: String,
    pub(crate) face_terrain: Vec<u32>,
    pub(crate) candidate_sha256: String,
    pub(crate) candidate_bytes: usize,
    pub(crate) heights_fingerprint: String,
    pub(crate) stats: MapGenStats,
    pub(crate) noise_ms: u64,
    pub(crate) derived_ms: u64,
    pub(crate) total_ms: u64,
    pub(crate) warnings: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MapGenCommitOut {
    pub(crate) snapshot: MapDocSnapshot,
    pub(crate) recipe_saved: bool,
    pub(crate) recipe_path: Option<String>,
    pub(crate) recipe_warning: Option<String>,
    pub(crate) preview_key: String,
    pub(crate) noise_cache_hit: bool,
    pub(crate) candidate_sha256: String,
    pub(crate) candidate_bytes: usize,
    pub(crate) total_ms: u64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct MapGenProgressEvent {
    request_id: Option<String>,
    stage: String,
    progress: f32,
}

// ---------------------------------------------------------------------------
// Heavy noise layer cache (key = version + seed + size + bounds + noise/shape)
// ---------------------------------------------------------------------------

static NOISE_CACHE: OnceLock<Mutex<HashMap<String, Arc<NoiseLayer>>>> = OnceLock::new();
const NOISE_CACHE_SLOTS: usize = 4;

fn noise_cache() -> &'static Mutex<HashMap<String, Arc<NoiseLayer>>> {
    NOISE_CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn get_noise_layer(
    params: &MapGenParams,
    key: &str,
    cancelled: &dyn Fn() -> bool,
) -> Result<(Arc<NoiseLayer>, bool), String> {
    if let Ok(guard) = noise_cache().lock() {
        if let Some(layer) = guard.get(key) {
            return Ok((layer.clone(), true));
        }
    }
    if cancelled() {
        return Err(CANCELLED_MSG.to_owned());
    }
    let layer = Arc::new(compute_noise_layer(params, key.to_owned()));
    if cancelled() {
        return Err(CANCELLED_MSG.to_owned());
    }
    if let Ok(mut guard) = noise_cache().lock() {
        if guard.len() >= NOISE_CACHE_SLOTS {
            guard.clear();
        }
        guard.insert(key.to_owned(), layer.clone());
    }
    Ok((layer, false))
}

fn derived_key_source(params: &MapGenParams, noise_key: &str, constraints: Option<&[f32]>) -> String {
    let constraint_hash = match constraints {
        Some(c) => {
            let mut raw = Vec::with_capacity(c.len() * 4);
            for v in c {
                raw.extend_from_slice(&v.to_le_bytes());
            }
            sha256_hex_bytes(&raw)
        }
        None => "none".to_owned(),
    };
    format!(
        "{noise_key}|derived|v{MAP_GEN_VERSION}|constraints={constraint_hash}|sea={:.6}|balance={:.6}|rain={:.6}|wind={:.6}|river={:.6}|erosion={}|estr={:.6}|smooth={}|forest={:.6}|temp={:.6}",
        params.sea_level,
        params.balance,
        params.rainfall,
        params.wind_dir,
        params.river_threshold,
        params.erosion,
        params.erosion_strength,
        params.smooth_passes,
        params.forest,
        params.temperature
    )
}

// ---------------------------------------------------------------------------
// Generation driver
// ---------------------------------------------------------------------------

struct GenerationOutcome {
    bytes: Vec<u8>,
    doc: MapTextDoc,
    fields: core::GenFields,
    fingerprint: u64,
    noise_key: String,
    derived_key: String,
    noise_hit: bool,
    constraints_canonical: Option<String>,
    noise_ms: u64,
    derived_ms: u64,
    total_ms: u64,
}

fn encode_constraints_canonical(c: &[f32]) -> String {
    let mut raw = Vec::with_capacity(c.len() * 4);
    for v in c {
        raw.extend_from_slice(&v.to_le_bytes());
    }
    base64::engine::general_purpose::STANDARD.encode(raw)
}

fn generate_document(
    params: &MapGenParams,
    constraints_b64: Option<&str>,
    cancelled: &dyn Fn() -> bool,
    progress: &dyn Fn(&str, f32),
) -> Result<GenerationOutcome, String> {
    let total_start = Instant::now();
    params.validate()?;
    if cancelled() {
        return Err(CANCELLED_MSG.to_owned());
    }
    let constraints = decode_constraints(params.size, constraints_b64)?;
    let constraints_canonical = constraints.as_ref().map(|c| encode_constraints_canonical(c));
    let noise_source = noise_key_source(params);
    let noise_key = sha256_hex_bytes(noise_source.as_bytes());
    let derived_source = derived_key_source(params, &noise_key, constraints.as_deref());
    let derived_key = sha256_hex_bytes(derived_source.as_bytes());

    progress("noise", 0.08);
    let noise_start = Instant::now();
    let (layer, noise_hit) = get_noise_layer(params, &noise_key, cancelled)?;
    let noise_ms = noise_start.elapsed().as_millis() as u64;
    if cancelled() {
        return Err(CANCELLED_MSG.to_owned());
    }
    progress("terrain", 0.42);
    let derived_start = Instant::now();
    let fields = derive_fields(params, constraints.as_deref(), &layer, cancelled)?;
    let derived_ms = derived_start.elapsed().as_millis() as u64;
    if cancelled() {
        return Err(CANCELLED_MSG.to_owned());
    }
    progress("build", 0.88);
    let (bytes, doc) = parse_generated_doc(params, &fields)?;
    let fingerprint = heights_fingerprint(&fields);
    let total_ms = total_start.elapsed().as_millis() as u64;
    progress("done", 1.0);
    Ok(GenerationOutcome {
        bytes,
        doc,
        fields,
        fingerprint,
        noise_key,
        derived_key,
        noise_hit,
        constraints_canonical,
        noise_ms,
        derived_ms,
        total_ms,
    })
}

fn encode_f32_b64(values: &[f32]) -> String {
    let mut raw = Vec::with_capacity(values.len() * 4);
    for v in values {
        raw.extend_from_slice(&v.to_le_bytes());
    }
    base64::engine::general_purpose::STANDARD.encode(raw)
}

fn encode_u32_b64(values: &[u32]) -> String {
    let mut raw = Vec::with_capacity(values.len() * 4);
    for v in values {
        raw.extend_from_slice(&v.to_le_bytes());
    }
    base64::engine::general_purpose::STANDARD.encode(raw)
}

fn preview_out(
    out: &GenerationOutcome,
    params: &MapGenParams,
    request_id: Option<String>,
) -> MapGenPreviewOut {
    let verts = out.doc.vertices();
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
    let mut indices = Vec::new();
    let mut offsets = Vec::with_capacity(out.doc.faces().len() + 1);
    let mut terrain = Vec::with_capacity(out.doc.faces().len());
    offsets.push(0u32);
    for face in out.doc.faces() {
        for &i in &face.indices {
            indices.push(i);
        }
        offsets.push(indices.len() as u32);
        terrain.push(face.terrain_raw);
    }
    let candidate_sha256 = sha256_hex_bytes(&out.bytes);
    let mut warnings = Vec::new();
    if out.fields.stats.lake_faces > 0 {
        warnings.push(format!(
            "{} göl yüzü (kapalı çanak) su kodu 0 ile üretildi.",
            out.fields.stats.lake_faces
        ));
    }
    if out.fields.stats.forest_faces > 4990 {
        warnings.push(format!(
            "Orman yüzü sayısı {} (TME'nin 4990 karo eşiği üçgen sayımıyla doğrulanmadı; bilgi).",
            out.fields.stats.forest_faces
        ));
    }
    if params.max_height > 32.0 {
        warnings.push(format!(
            "Zirve yüksekliği {} oyun görünümünde beklenenden yüksek olabilir.",
            params.max_height
        ));
    }
    MapGenPreviewOut {
        generator_version: MAP_GEN_VERSION,
        schema_version: RECIPE_SCHEMA_VERSION,
        request_id,
        noise_key: out.noise_key.clone(),
        preview_key: out.derived_key.clone(),
        noise_cache_hit: out.noise_hit,
        size: params.size,
        vertex_count: out.doc.vertex_count(),
        face_count: out.doc.face_count(),
        min_x,
        max_x,
        min_y,
        max_y,
        min_z,
        max_z,
        vertices: encode_f32_b64(&f32s),
        faces: encode_u32_b64(&indices),
        face_offsets: encode_u32_b64(&offsets),
        face_terrain: terrain,
        candidate_sha256,
        candidate_bytes: out.bytes.len(),
        heights_fingerprint: format!("{:016x}", out.fingerprint),
        stats: out.fields.stats.clone(),
        noise_ms: out.noise_ms,
        derived_ms: out.derived_ms,
        total_ms: out.total_ms,
        warnings,
    }
}

fn preview_inner(
    params: &MapGenParams,
    constraints_b64: Option<&str>,
    request_id: Option<String>,
    cancelled: &dyn Fn() -> bool,
    progress: &dyn Fn(&str, f32),
) -> Result<MapGenPreviewOut, String> {
    let out = generate_document(params, constraints_b64, cancelled, progress)?;
    Ok(preview_out(&out, params, request_id))
}

// ---------------------------------------------------------------------------
// Cooperative cancellation + progress events
// ---------------------------------------------------------------------------

static CANCEL_FLAGS: OnceLock<Mutex<HashMap<String, Arc<AtomicBool>>>> = OnceLock::new();

fn cancel_registry() -> &'static Mutex<HashMap<String, Arc<AtomicBool>>> {
    CANCEL_FLAGS.get_or_init(|| Mutex::new(HashMap::new()))
}

struct CancelSlot {
    request_id: Option<String>,
    flag: Arc<AtomicBool>,
}

impl CancelSlot {
    fn register(request_id: Option<String>) -> Self {
        let flag = Arc::new(AtomicBool::new(false));
        if let Some(id) = &request_id {
            if let Ok(mut map) = cancel_registry().lock() {
                // Keep the registry bounded; previews are single-flight per UI.
                if map.len() > 64 {
                    map.clear();
                }
                map.insert(id.clone(), flag.clone());
            }
        }
        Self { request_id, flag }
    }
}

impl Drop for CancelSlot {
    fn drop(&mut self) {
        if let Some(id) = &self.request_id {
            if let Ok(mut map) = cancel_registry().lock() {
                map.remove(id);
            }
        }
    }
}

async fn blocking<T: Send + 'static>(
    label: &'static str,
    f: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| format!("{label} task failed: {e}"))?
}

/// Cancels an in-flight preview identified by `request_id` (cooperative: the
/// generator checks the flag between stages and inside erosion loops).
#[tauri::command]
pub(crate) fn map_gen_cancel(request_id: String) -> Result<bool, String> {
    let map = cancel_registry()
        .lock()
        .map_err(|_| "generator cancel registry lock poisoned".to_owned())?;
    if let Some(flag) = map.get(&request_id) {
        flag.store(true, Ordering::SeqCst);
        Ok(true)
    } else {
        Ok(false)
    }
}

/// Generates a preview without touching the disk. Progress is emitted as
/// `map_gen_progress` events (`{ requestId, stage, progress }`); a newer
/// request may cancel this one via `map_gen_cancel`.
#[tauri::command]
pub(crate) async fn map_gen_preview(
    app: tauri::AppHandle,
    root: String,
    req: MapGenRequest,
) -> Result<MapGenPreviewOut, String> {
    let _ = root;
    let slot = CancelSlot::register(req.request_id.clone());
    let flag = slot.flag.clone();
    let req_id = req.request_id.clone();
    let app_handle = app.clone();
    let progress = move |stage: &str, progress: f32| {
        use tauri::Emitter as _;
        let _ = app_handle.emit(
            "map_gen_progress",
            MapGenProgressEvent {
                request_id: req_id.clone(),
                stage: stage.to_owned(),
                progress,
            },
        );
    };
    blocking("map_gen_preview", move || {
        // Keep the cancel slot registered until the blocking task finishes.
        let _slot = slot;
        let params = req.params.clone();
        let constraints = req.constraints.clone();
        let rid = req.request_id.clone();
        preview_inner(
            &params,
            constraints.as_deref(),
            rid,
            &|| flag.load(Ordering::SeqCst),
            &progress,
        )
    })
    .await
}

// ---------------------------------------------------------------------------
// Recipe persistence (atomic, inside `<workspace>/.uw-studio/`)
// ---------------------------------------------------------------------------

fn recipe_path(root: &Path) -> Result<PathBuf, String> {
    if !root.is_dir() {
        return Err(format!("Workspace folder not found: {}", root.display()));
    }
    let canon = fs::canonicalize(root)
        .map_err(|e| format!("Workspace path could not be resolved: {e}"))?;
    let dir = canon.join(".uw-studio");
    let path = dir.join("map_recipe.json");
    let shown = path.to_string_lossy().into_owned();
    if crate::platform::path_is_in_kit(&shown) {
        return Err("refusing to write the map recipe inside the Module System kit folder".to_owned());
    }
    Ok(path)
}

fn safe_constraints_ref(name: &str) -> Option<&str> {
    if name.is_empty() || name.len() > 128 {
        return None;
    }
    if name.contains('/') || name.contains('\\') || name.contains("..") {
        return None;
    }
    if name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')) {
        Some(name)
    } else {
        None
    }
}

fn save_recipe_inner(
    root: &Path,
    params: &MapGenParams,
    constraints_canonical: Option<&str>,
) -> Result<PathBuf, String> {
    let path = recipe_path(root)?;
    let dir = path.parent().ok_or_else(|| "recipe folder could not be resolved".to_owned())?;
    fs::create_dir_all(dir).map_err(|e| format!("recipe folder could not be created: {e}"))?;
    let mut constraints_ref = None;
    if let Some(b64) = constraints_canonical {
        let cpath = dir.join(CONSTRAINTS_FILE_NAME);
        let cbytes = b64.as_bytes();
        crate::platform::write_file_atomically(&cpath, cbytes)
            .map_err(|e| format!("constraint layer could not be written atomically: {e}"))?;
        let back = fs::read(&cpath).map_err(|e| format!("constraint layer verify failed: {e}"))?;
        if back != cbytes {
            return Err("constraint layer did not verify on read-back".to_owned());
        }
        constraints_ref = Some(CONSTRAINTS_FILE_NAME.to_owned());
    }
    let recipe = MapGenRecipe {
        version: RECIPE_SCHEMA_VERSION,
        generator_version: MAP_GEN_VERSION,
        seed: params.seed,
        size: params.size,
        bounds: MapGenBounds {
            min_x: params.min_x,
            max_x: params.max_x,
            min_y: params.min_y,
            max_y: params.max_y,
        },
        params: params.clone(),
        constraints_ref,
    };
    let json = serde_json::to_vec_pretty(&recipe)
        .map_err(|e| format!("recipe could not be serialized: {e}"))?;
    crate::platform::write_file_atomically(&path, &json)
        .map_err(|e| format!("recipe could not be written atomically: {e}"))?;
    let back = fs::read(&path).map_err(|e| format!("recipe verify failed: {e}"))?;
    if back != json {
        return Err("recipe did not verify on read-back".to_owned());
    }
    Ok(path)
}

fn load_recipe_inner(root: &Path) -> Result<Option<MapGenRecipeLoaded>, String> {
    let path = recipe_path(root)?;
    if !path.is_file() {
        return Ok(None);
    }
    let text = fs::read_to_string(&path).map_err(|e| format!("recipe could not be read: {e}"))?;
    let recipe: MapGenRecipe = serde_json::from_str(&text)
        .map_err(|e| format!("recipe is not valid JSON: {e}"))?;
    let mut constraints = None;
    if let Some(name) = &recipe.constraints_ref {
        if let Some(safe) = safe_constraints_ref(name) {
            let cpath = path
                .parent()
                .map(|d| d.join(safe))
                .ok_or_else(|| "recipe folder could not be resolved".to_owned())?;
            if cpath.is_file() {
                let raw = fs::read_to_string(&cpath)
                    .map_err(|e| format!("constraint layer could not be read: {e}"))?;
                let trimmed = raw.trim();
                if !trimmed.is_empty() {
                    constraints = Some(trimmed.to_owned());
                }
            }
        }
    }
    Ok(Some(MapGenRecipeLoaded { recipe, constraints }))
}

/// Loads the last saved recipe (`.uw-studio/map_recipe.json`) plus its
/// optional constraint layer; `None` when no recipe exists yet.
#[tauri::command]
pub(crate) async fn map_gen_recipe_load(root: String) -> Result<Option<MapGenRecipeLoaded>, String> {
    blocking("map_gen_recipe_load", move || load_recipe_inner(Path::new(&root))).await
}

// ---------------------------------------------------------------------------
// Commit: apply the generated draft into the S16 session + save the recipe
// ---------------------------------------------------------------------------

fn no_progress(_stage: &str, _progress: f32) {}

fn commit_inner(root: &str, doc_id: u64, req: &MapGenRequest) -> Result<MapGenCommitOut, String> {
    let outcome = generate_document(&req.params, req.constraints.as_deref(), &|| false, &no_progress)?;
    let snapshot = map_doc::apply_generated_document_inner(root, doc_id, &outcome.bytes, "Prosedürel üret")?;
    let candidate_sha256 = sha256_hex_bytes(&outcome.bytes);
    let candidate_bytes = outcome.bytes.len();
    // Recipe is written only after the draft was accepted by the session, and
    // only inside <workspace>/.uw-studio/; a recipe failure never blocks the
    // in-memory draft and is surfaced as a warning.
    let (recipe_saved, recipe_path, recipe_warning) = match save_recipe_inner(
        Path::new(root),
        &req.params,
        outcome.constraints_canonical.as_deref(),
    ) {
        Ok(_p) => (true, Some(RECIPE_REL_PATH.to_owned()), None),
        Err(e) => (false, None, Some(e)),
    };
    Ok(MapGenCommitOut {
        snapshot,
        recipe_saved,
        recipe_path,
        recipe_warning,
        preview_key: outcome.derived_key,
        noise_cache_hit: outcome.noise_hit,
        candidate_sha256,
        candidate_bytes,
        total_ms: outcome.total_ms,
    })
}

/// Generates the final document and applies it into the S16 terrain session
/// as one undoable dirty draft (no `map.txt` write; saving uses the S16
/// preflight/save pipeline with backup, TOCTOU, atomic write and verify).
/// `doc_id == 0` attaches to the live session of the workspace, or opens a
/// new generated session when no project `map.txt` exists yet.
#[tauri::command]
pub(crate) async fn map_gen_commit(
    root: String,
    doc_id: u64,
    req: MapGenRequest,
) -> Result<MapGenCommitOut, String> {
    blocking("map_gen_commit", move || commit_inner(&root, doc_id, &req)).await
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    static TEST_SERIAL: Mutex<()> = Mutex::new(());
    fn test_guard() -> std::sync::MutexGuard<'static, ()> {
        TEST_SERIAL.lock().unwrap_or_else(|e| e.into_inner())
    }


    fn scratch(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("uw-map-gen-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        root
    }

    fn small_params(size: u32, seed: u64) -> MapGenParams {
        MapGenParams {
            size,
            seed,
            ..MapGenParams::default()
        }
    }

    fn req(params: MapGenParams) -> MapGenRequest {
        MapGenRequest {
            params,
            constraints: None,
            request_id: None,
        }
    }

    const SIMPLE: &str = "4\n0 0 0\n4 0 4\n4 4 0\n0 4 0\n2\n3 0 3 0 1 2\n3 0 3 0 2 3\n";

    #[test]
    fn golden_determinism_same_seed_same_bytes_different_seed_differs() {
        let _serial = test_guard();
        let params = small_params(65, 12345);
        let a = preview_inner(&params, None, None, &|| false, &no_progress).unwrap();
        let b = preview_inner(&params, None, None, &|| false, &no_progress).unwrap();
        assert_eq!(a.candidate_sha256, b.candidate_sha256, "same recipe must give identical bytes");
        assert_eq!(a.vertices, b.vertices);
        assert_eq!(a.face_terrain, b.face_terrain);
        assert_eq!(a.heights_fingerprint, b.heights_fingerprint);
        assert_eq!(a.candidate_bytes, b.candidate_bytes);
        assert_eq!(a.vertex_count, 65 * 65);
        assert_eq!(a.face_count, 2 * 64 * 64);
        // Different seed -> different map; same second seed is stable too.
        let other = small_params(65, 12346);
        let c = preview_inner(&other, None, None, &|| false, &no_progress).unwrap();
        let c2 = preview_inner(&other, None, None, &|| false, &no_progress).unwrap();
        // Pinned golden for (seed=12345, size=65, default params, no constraints):
        // any change to the noise/generator must be a conscious golden update.
        assert_eq!(
            a.candidate_sha256, "15f3f7232ae38ffa6fd3d825ddb89b63f63766ddc4a1c2ad9f0cdc67525579a5",
            "golden hash changed; update only with a deliberate generator version bump"
        );
        assert_eq!(a.heights_fingerprint, "17d57bd19d6ae8e9");
        assert_ne!(a.candidate_sha256, c.candidate_sha256);
        assert_ne!(a.noise_key, c.noise_key);
        assert_eq!(c.candidate_sha256, c2.candidate_sha256);
        // Pinned golden for the second seed (catches accidental seed-only drift).
        assert_eq!(c.candidate_sha256, "4ad1ad218b7101fa0c3df3d9592126050c2d4877719dd9864ca31a2102af2a2e");
    }

    #[test]
    fn invalid_parameters_and_constraints_are_rejected() {
        let _serial = test_guard();
        let base = small_params(33, 7);
        let mut bad = base.clone();
        bad.size = 16;
        assert!(bad.validate().unwrap_err().contains("size"));
        bad.size = 258;
        assert!(bad.validate().unwrap_err().contains("size"));
        let mut bad = base.clone();
        bad.frequency = f32::NAN;
        assert!(bad.validate().unwrap_err().contains("frequency"));
        let mut bad = base.clone();
        bad.frequency = 0.0;
        assert!(bad.validate().unwrap_err().contains("frequency"));
        let mut bad = base.clone();
        bad.octaves = 0;
        assert!(bad.validate().unwrap_err().contains("octaves"));
        bad.octaves = 9;
        assert!(bad.validate().unwrap_err().contains("octaves"));
        let mut bad = base.clone();
        bad.gain = 1.5;
        assert!(bad.validate().unwrap_err().contains("gain"));
        let mut bad = base.clone();
        bad.noise_type = "fractal-magic".into();
        assert!(bad.validate().unwrap_err().contains("noise type"));
        let mut bad = base.clone();
        bad.erosion = "wind".into();
        assert!(bad.validate().unwrap_err().contains("erosion"));
        let mut bad = base.clone();
        bad.min_x = 10.0;
        bad.max_x = 10.0;
        assert!(bad.validate().unwrap_err().contains("bounds"));
        let mut bad = base.clone();
        bad.max_height = 0.0;
        assert!(bad.validate().unwrap_err().contains("maxHeight"));
        let mut bad = base.clone();
        bad.sea_level = 2.0;
        assert!(bad.validate().unwrap_err().contains("seaLevel"));
        let mut bad = base.clone();
        bad.smooth_passes = 9;
        assert!(bad.validate().unwrap_err().contains("smoothPasses"));
        let mut bad = base.clone();
        bad.min_y = f64::INFINITY;
        assert!(bad.validate().unwrap_err().contains("minY"));
        let mut bad = base.clone();
        bad.wind_dir = 361.0;
        assert!(bad.validate().unwrap_err().contains("windDir"));

        // Constraint grid validation.
        assert!(decode_constraints(33, Some("%%%not-base64")).is_err());
        let short = base64::engine::general_purpose::STANDARD.encode([0u8; 8]);
        assert!(decode_constraints(33, Some(&short)).unwrap_err().contains("f32"));
        let mut raw = Vec::new();
        for _ in 0..33 * 33 {
            raw.extend_from_slice(&0.5f32.to_le_bytes());
        }
        let ok_b64 = base64::engine::general_purpose::STANDARD.encode(&raw);
        assert!(decode_constraints(33, Some(&ok_b64)).unwrap().is_some());
        let mut nan_raw = raw.clone();
        nan_raw[..4].copy_from_slice(&f32::NAN.to_le_bytes());
        let nan_b64 = base64::engine::general_purpose::STANDARD.encode(&nan_raw);
        assert!(decode_constraints(33, Some(&nan_b64)).unwrap_err().contains("invalid value"));
        let mut oob_raw = raw.clone();
        oob_raw[..4].copy_from_slice(&1.5f32.to_le_bytes());
        let oob_b64 = base64::engine::general_purpose::STANDARD.encode(&oob_raw);
        assert!(decode_constraints(33, Some(&oob_b64)).unwrap_err().contains("invalid value"));
        // All-zero layer is neutral -> None.
        let zero_b64 = base64::engine::general_purpose::STANDARD.encode(vec![0u8; 33 * 33 * 4]);
        assert!(decode_constraints(33, Some(&zero_b64)).unwrap().is_none());
        // Preview surfaces parameter errors instead of panicking.
        let mut reqp = req(base.clone());
        reqp.params.size = 3;
        assert!(preview_inner(&reqp.params, None, None, &|| false, &no_progress).is_err());
    }

    /// Rules of `validate_map_text` (uw_cli) checked independently here: line
    /// counts, 3-token vertices, 6-token faces, kit terrain codes only, second
    /// field any integer but generated as 0, `3` vertices per face, indices in
    /// range and no trailing bytes after the last face.
    fn assert_cli_style_validation(text: &str, size: u32) {
        let lines: Vec<&str> = text.lines().collect();
        let nverts = size as usize * size as usize;
        let nfaces = 2 * (size as usize - 1) * (size as usize - 1);
        assert_eq!(lines[0].parse::<usize>().unwrap(), nverts);
        for line in &lines[1..=nverts] {
            let toks: Vec<&str> = line.split_whitespace().collect();
            assert_eq!(toks.len(), 3, "vertex line must have 3 tokens: {line}");
            for t in toks {
                let v: f64 = t.parse().unwrap();
                assert!(v.is_finite());
                assert!(!t.contains('e') && !t.contains('E'), "no scientific notation: {t}");
            }
        }
        assert_eq!(lines[nverts + 1].parse::<usize>().unwrap(), nfaces);
        assert_eq!(lines.len(), nverts + 2 + nfaces, "no trailing lines after faces");
        for line in &lines[nverts + 2..] {
            let toks: Vec<&str> = line.split_whitespace().collect();
            assert_eq!(toks.len(), 6, "face line must have 6 tokens: {line}");
            let terrain: i64 = toks[0].parse().unwrap();
            assert!(
                [0i64, 1, 2, 3, 4, 5, 7, 8, 9, 10, 11, 12, 13].contains(&terrain),
                "terrain code {terrain} is not a kit code"
            );
            let second: i64 = toks[1].parse().unwrap();
            assert_eq!(second, 0);
            assert_eq!(toks[2], "3");
            for t in &toks[3..6] {
                let idx: usize = t.parse().unwrap();
                assert!(idx < nverts, "index {idx} out of range");
            }
        }
    }

    #[test]
    fn feature_invariants_all_noise_types_and_sizes() {
        let _serial = test_guard();
        for size in [17u32, 33, 65] {
            for noise in NOISE_TYPES {
                let mut params = small_params(size, 4242 + size as u64);
                params.noise_type = noise.to_owned();
                params.octaves = 4;
                let checked = preview_inner(&params, None, None, &|| false, &no_progress).unwrap();
                assert_eq!(checked.vertex_count, (size * size) as usize);
                assert_eq!(checked.face_count, 2 * (size as usize - 1) * (size as usize - 1));
                let out = generate_document(&params, None, &|| false, &no_progress).unwrap();
                let text = String::from_utf8(out.bytes.clone()).unwrap();
                assert_cli_style_validation(&text, size);
                assert_eq!(out.doc.vertex_count(), checked.vertex_count);
                assert_eq!(out.doc.face_count(), checked.face_count);
                assert!(out.doc.faces().iter().all(|f| f.terrain_raw != 6 && f.terrain_raw != 7
                    && f.terrain_raw <= 13 && f.nverts == 3 && f.second_raw == 0));
                // All coordinates finite, z within 0..=max_height.
                let mut min_z = f64::INFINITY;
                let mut max_z = f64::NEG_INFINITY;
                for v in out.doc.vertices() {
                    assert!(v[0].is_finite() && v[1].is_finite() && v[2].is_finite());
                    assert!(v[2] >= 0.0 && v[2] <= params.max_height as f64 + 1e-4, "z {} out of range", v[2]);
                    min_z = min_z.min(v[2]);
                    max_z = max_z.max(v[2]);
                }
                assert!(max_z <= params.max_height as f64 + 1e-4);
                // Winding: every triangle must have a positive XY cross product
                // (Native winding). Check the first 400 faces of each grid.
                let verts = out.doc.vertices();
                for face in out.doc.faces().iter().take(400) {
                    let a = verts[face.indices[0] as usize];
                    let b = verts[face.indices[1] as usize];
                    let c = verts[face.indices[2] as usize];
                    let cross = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
                    assert!(cross > 0.0, "triangle must wind CCW like Native (cross={cross})");
                }
                let _ = min_z;
                // Depth: terrain counts cover all faces and match the full list.
                let total: usize = out.fields.stats.terrain_counts.values().sum();
                assert_eq!(total, checked.face_count);
                assert_eq!(out.fields.stats.water_faces, out.fields.stats.terrain_counts.get(&0).copied().unwrap_or(0));
                assert_eq!(out.fields.stats.river_faces, out.fields.stats.terrain_counts.get(&8).copied().unwrap_or(0));
            }
        }
    }

    #[test]
    fn default_world_has_water_land_relief_and_rivers_and_is_fast_enough() {
        let _serial = test_guard();
        // Performance + sanity on the 145×145 default (≈ Native 41,387 faces).
        let params = MapGenParams::default();
        let start = Instant::now();
        let out = generate_document(&params, None, &|| false, &no_progress).unwrap();
        let elapsed = start.elapsed();
        println!(
            "145x145 default generation: {} ms (noise {} ms, derived {} ms), {} vertices, {} faces, {} bytes",
            elapsed.as_millis(),
            out.noise_ms,
            out.derived_ms,
            out.doc.vertex_count(),
            out.doc.face_count(),
            out.bytes.len()
        );
        println!("terrain counts: {:?}", out.fields.stats.terrain_counts);
        {
            let mut ms: Vec<f32> = (0..out.fields.moisture.len())
                .filter(|&i| !out.fields.is_water[i])
                .map(|i| out.fields.moisture[i])
                .collect();
            ms.sort_by(f32::total_cmp);
            let q = |p: f32| ms[((ms.len() - 1) as f32 * p) as usize];
            println!(
                "land moisture p10={:.2} p25={:.2} p50={:.2} p75={:.2} p90={:.2}",
                q(0.10), q(0.25), q(0.50), q(0.75), q(0.90)
            );
            let mut ts: Vec<f32> = (0..out.fields.temperature.len())
                .filter(|&i| !out.fields.is_water[i])
                .map(|i| out.fields.temperature[i])
                .collect();
            ts.sort_by(f32::total_cmp);
            let qt = |p: f32| ts[((ts.len() - 1) as f32 * p) as usize];
            println!(
                "land temperature p10={:.2} p25={:.2} p50={:.2} p75={:.2} p90={:.2}",
                qt(0.10), qt(0.25), qt(0.50), qt(0.75), qt(0.90)
            );
        }
        println!(
            "water_faces={} lake_faces={} river_faces={} forest_faces={} peaks={}",
            out.fields.stats.water_faces,
            out.fields.stats.lake_faces,
            out.fields.stats.river_faces,
            out.fields.stats.forest_faces,
            out.fields.stats.peak_count
        );
        assert!(out.fields.stats.water_faces > 0, "default world must have ocean");
        assert!(
            out.fields.stats.water_faces < out.doc.face_count() / 2,
            "default world must be mostly land (water {} of {})",
            out.fields.stats.water_faces,
            out.doc.face_count()
        );
        assert!(out.fields.stats.forest_faces > 0, "default world must have forests");
        assert!(out.fields.stats.river_faces > 0, "default world must have rivers");
        assert!(out.fields.stats.terrain_counts.len() >= 4, "biome variety");
        assert!(out.fields.stats.max_z > 6.0, "relief must reach mountains");
        assert!(elapsed.as_secs() < 20, "generation should be comfortably fast even in debug: {elapsed:?}");
        // Re-running hits the heavy noise cache.
        let second = generate_document(&params, None, &|| false, &no_progress).unwrap();
        assert!(second.noise_hit, "same heavy parameters must reuse the noise layer");
        assert_eq!(second.bytes, out.bytes);
    }

    #[test]
    fn constraints_change_only_derived_stage_and_cache_reuses_noise_layer() {
        let _serial = test_guard();
        let params = small_params(33, 99);
        let raw_none = preview_inner(&params, None, None, &|| false, &no_progress).unwrap();
        // Painting constraints keeps the heavy noise key; derived key changes.
        let mut cons = vec![0.0f32; 33 * 33];
        // Paint a 5x5 ocean patch near the center (grid row 16, col 16).
        for y in 14..19 {
            for x in 14..19 {
                cons[y * 33 + x] = -1.0;
            }
        }
        let b64 = encode_constraints_canonical(&cons);
        let raw_cons = preview_inner(&params, Some(&b64), None, &|| false, &no_progress).unwrap();
        assert_eq!(raw_none.noise_key, raw_cons.noise_key, "noise key must not depend on constraints");
        assert_ne!(raw_none.preview_key, raw_cons.preview_key, "derived key must include constraints");
        assert!(raw_cons.noise_cache_hit, "constraint edit must reuse the cached noise layer");
        assert_ne!(raw_none.candidate_sha256, raw_cons.candidate_sha256);
        assert_eq!(raw_cons.stats.constraint_cells, 25);
        // The painted centre vertex is ocean (z = 0) and surrounding faces are water.
        let verts = {
            let out = generate_document(&params, Some(&b64), &|| false, &no_progress).unwrap();
            out.doc.vertices().to_vec()
        };
        let center = 16 * 33 + 16;
        assert_eq!(verts[center][2], 0.0, "painted ocean vertex must be at sea level");
        // Changing a climate slider also reuses the heavy layer.
        let mut windy = params.clone();
        windy.wind_dir = 90.0;
        let raw_wind = preview_inner(&windy, None, None, &|| false, &no_progress).unwrap();
        assert_eq!(raw_wind.noise_key, raw_none.noise_key);
        assert!(raw_wind.noise_cache_hit);
        assert_ne!(raw_wind.preview_key, raw_none.preview_key);
        // Changing the seed invalidates the heavy layer.
        let other_seed = small_params(33, 100);
        let raw_seed = preview_inner(&other_seed, None, None, &|| false, &no_progress).unwrap();
        assert_ne!(raw_seed.noise_key, raw_none.noise_key);
        assert!(!raw_seed.noise_cache_hit);
        // Erosion / smoothing modes run deterministically and change heights.
        for mode in EROSION_MODES {
            let mut ep = params.clone();
            ep.erosion = mode.to_owned();
            ep.erosion_strength = 0.5;
            let one = preview_inner(&ep, None, None, &|| false, &no_progress).unwrap();
            let two = preview_inner(&ep, None, None, &|| false, &no_progress).unwrap();
            assert_eq!(one.candidate_sha256, two.candidate_sha256, "erosion mode {mode} must be deterministic");
            if mode != "none" {
                assert_ne!(one.candidate_sha256, raw_none.candidate_sha256, "erosion mode {mode} must affect terrain");
            }
        }
        let mut sp = params.clone();
        sp.smooth_passes = 0;
        let unsmoothed = preview_inner(&sp, None, None, &|| false, &no_progress).unwrap();
        assert_ne!(unsmoothed.candidate_sha256, raw_none.candidate_sha256, "smoothing passes must affect terrain");
    }

    #[test]
    fn preview_progress_and_cancel_steps_are_reported() {
        let _serial = test_guard();
        let params = small_params(33, 5);
        let stages = Mutex::new(Vec::<String>::new());
        let out = preview_inner(&params, None, None, &|| false, &|stage, progress| {
            assert!((0.0..=1.0).contains(&progress));
            stages.lock().unwrap().push(stage.to_owned());
        })
        .unwrap();
        let stages = stages.into_inner().unwrap();
        assert_eq!(stages.first().map(String::as_str), Some("noise"));
        assert_eq!(stages.last().map(String::as_str), Some("done"));
        assert!(stages.iter().any(|s| s == "terrain"));
        assert!(stages.iter().any(|s| s == "build"));
        assert!(out.total_ms < 60_000);
        // Cooperatively cancelled generation returns the sentinel error.
        let err = preview_inner(&params, None, None, &|| true, &no_progress).unwrap_err();
        assert_eq!(err, CANCELLED_MSG);
        let mut ep = params.clone();
        ep.erosion = "both".into();
        ep.erosion_strength = 0.8;
        let count = std::sync::atomic::AtomicUsize::new(0);
        let err = preview_inner(&ep, None, None, &|| {
            // Cancel after the noise layer check passes (inside erosion loops).
            count.fetch_add(1, Ordering::SeqCst) > 2
        }, &no_progress)
        .unwrap_err();
        assert_eq!(err, CANCELLED_MSG);
    }

    #[test]
    fn apply_to_existing_project_keeps_disk_until_save_backs_up_undoes_and_redoes() {
        let _serial = test_guard();
        let root = scratch("apply-existing");
        let root_s = root.to_string_lossy().into_owned();
        fs::write(root.join("map.txt"), SIMPLE).unwrap();
        let snap = map_doc::open_session_inner(&root).unwrap();
        let id = snap.doc_id;
        assert_eq!(snap.vertex_count, 4);
        assert_eq!(snap.source_kind, "project");

        let params = small_params(17, 2024);
        let preview = preview_inner(&params, None, None, &|| false, &no_progress).unwrap();
        let committed = commit_inner(&root_s, id, &req(params.clone())).unwrap();
        let snap = &committed.snapshot;
        assert_eq!(snap.doc_id, id, "apply must reuse the live session");
        assert_eq!(snap.vertex_count, 17 * 17);
        assert_eq!(snap.face_count, 2 * 16 * 16);
        assert!(snap.dirty && snap.can_undo && !snap.can_redo);
        assert_eq!(snap.undo_label.as_deref(), Some("Prosedürel üret"));
        assert_eq!(snap.stats.non_kit_faces, 0);
        assert_eq!(snap.stats.non_triangle_faces, 0);
        assert_eq!(snap.vertices.len(), preview.vertices.len());
        // Nothing was written to disk by the apply itself.
        assert_eq!(fs::read(root.join("map.txt")).unwrap(), SIMPLE.as_bytes());

        // Preflight: explicit replacement summary, backup required, old SHA expected.
        let pre = map_doc::preflight_inner(&root_s, id).unwrap();
        assert!(pre.can_save, "{:?}", pre.errors);
        assert!(pre.backup_required);
        assert_eq!(pre.expected_sha256.as_deref(), Some(sha256_hex_bytes(SIMPLE.as_bytes()).as_str()));
        assert_eq!(pre.summary.changed_vertices, 17 * 17);
        assert_eq!(pre.summary.changed_faces, 2 * 16 * 16);
        assert_eq!(pre.candidate_sha256, preview.candidate_sha256);
        assert!(pre.summary.min_z_after >= 0.0 && pre.summary.max_z_after <= 16.0 + 1e-3);

        // Stale plan token is refused; valid save writes the generated document.
        assert!(map_doc::save_inner(&root_s, id, "stale-token").is_err());
        assert_eq!(fs::read(root.join("map.txt")).unwrap(), SIMPLE.as_bytes());
        let saved = map_doc::save_inner(&root_s, id, &pre.plan_token).unwrap();
        assert!(!saved.history.dirty);
        assert_eq!(saved.saved.vertices, 17 * 17);
        assert_eq!(saved.saved.faces, 2 * 16 * 16);
        let disk = fs::read(root.join("map.txt")).unwrap();
        assert_eq!(sha256_hex_bytes(&disk), preview.candidate_sha256);
        assert_cli_style_validation(&String::from_utf8(disk.clone()).unwrap(), 17);
        // Backup lives under .uw-studio/backups/map/ and is the exact old file.
        let backup_id = saved.saved.backup_id.clone().expect("backup id");
        assert_eq!(
            fs::read(root.join(".uw-studio/backups/map").join(&backup_id)).unwrap(),
            SIMPLE.as_bytes()
        );
        assert!(!root.join("map.txt.OLD-anything").exists());

        // Undo after save restores the original 4-vertex document in memory;
        // saving it replaces the generated map with a backup of the generated one.
        let undone = map_doc::undo_inner(&root_s, id).unwrap();
        assert_eq!(undone.vertex_count, 4);
        assert_eq!(undone.face_count, 2);
        assert!(undone.dirty && undone.can_redo && !undone.can_undo);
        assert_eq!(fs::read(root.join("map.txt")).unwrap(), disk);
        let pre_undo = map_doc::preflight_inner(&root_s, id).unwrap();
        assert!(pre_undo.can_save, "{:?}", pre_undo.errors);
        assert!(pre_undo.summary.changed_vertices == 4 && pre_undo.summary.changed_faces == 2);
        let saved_undo = map_doc::save_inner(&root_s, id, &pre_undo.plan_token).unwrap();
        assert_eq!(fs::read(root.join("map.txt")).unwrap(), SIMPLE.as_bytes());
        let undo_backup = saved_undo.saved.backup_id.clone().unwrap();
        assert_eq!(fs::read(root.join(".uw-studio/backups/map").join(&undo_backup)).unwrap(), disk);
        assert!(!saved_undo.history.dirty);

        // Redo brings the generated document back; save works again.
        let redone = map_doc::redo_inner(&root_s, id).unwrap();
        assert_eq!(redone.vertex_count, 17 * 17);
        let pre_redo = map_doc::preflight_inner(&root_s, id).unwrap();
        assert!(pre_redo.can_save, "{:?}", pre_redo.errors);
        let saved_redo = map_doc::save_inner(&root_s, id, &pre_redo.plan_token).unwrap();
        assert!(!saved_redo.history.dirty);
        assert_eq!(sha256_hex_bytes(&fs::read(root.join("map.txt")).unwrap()), preview.candidate_sha256);

        // Reload from disk gives the same generated document without history.
        let reloaded = map_doc::reload_inner(&root_s, id).unwrap();
        assert_eq!(reloaded.vertex_count, 17 * 17);
        assert!(!reloaded.dirty && !reloaded.can_undo && !reloaded.can_redo);
        assert_eq!(reloaded.sha256, preview.candidate_sha256);
        map_doc::close_session_inner(&root_s, id).unwrap();
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn apply_then_external_change_aborts_save_without_touching_disk() {
        let _serial = test_guard();
        let root = scratch("apply-toctou");
        let root_s = root.to_string_lossy().into_owned();
        fs::write(root.join("map.txt"), SIMPLE).unwrap();
        let snap = map_doc::open_session_inner(&root).unwrap();
        let id = snap.doc_id;
        let params = small_params(17, 77);
        commit_inner(&root_s, id, &req(params)).unwrap();
        let external = "4\n0 0 9\n4 0 4\n4 4 0\n0 4 0\n2\n3 0 3 0 1 2\n3 0 3 0 2 3\n";
        fs::write(root.join("map.txt"), external).unwrap();
        let pre = map_doc::preflight_inner(&root_s, id).unwrap();
        assert!(!pre.can_save);
        assert!(pre.errors.iter().any(|e| e.contains("changed outside Studio")), "{:?}", pre.errors);
        assert!(map_doc::save_inner(&root_s, id, &pre.plan_token).is_err());
        assert_eq!(fs::read_to_string(root.join("map.txt")).unwrap(), external);
        // Undo still works locally; the external file stays untouched.
        let undone = map_doc::undo_inner(&root_s, id).unwrap();
        assert_eq!(undone.vertex_count, 4);
        assert_eq!(fs::read_to_string(root.join("map.txt")).unwrap(), external);
        map_doc::close_session_inner(&root_s, id).unwrap();
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn apply_in_empty_workspace_creates_new_session_and_save_creates_map_txt() {
        let _serial = test_guard();
        let root = scratch("apply-new");
        let root_s = root.to_string_lossy().into_owned();
        assert!(!root.join("map.txt").exists());
        let params = small_params(17, 31415);
        let preview = preview_inner(&params, None, None, &|| false, &no_progress).unwrap();
        // doc_id == 0 with no session: opens a new generated session.
        let committed = commit_inner(&root_s, 0, &req(params.clone())).unwrap();
        let snap = &committed.snapshot;
        let id = snap.doc_id;
        assert_eq!(snap.source_kind, "project");
        assert!(snap.dirty && !snap.can_undo && !snap.can_redo);
        assert_eq!(snap.vertex_count, 17 * 17);
        assert!(!root.join("map.txt").exists(), "commit must not write map.txt");
        let pre = map_doc::preflight_inner(&root_s, id).unwrap();
        assert!(pre.can_save, "{:?}", pre.errors);
        assert!(!pre.backup_required, "new file has nothing to back up");
        assert_eq!(pre.expected_sha256, None);
        let saved = map_doc::save_inner(&root_s, id, &pre.plan_token).unwrap();
        assert!(!saved.history.dirty);
        assert_eq!(saved.saved.backup_id, None);
        let disk = fs::read(root.join("map.txt")).unwrap();
        assert_eq!(sha256_hex_bytes(&disk), preview.candidate_sha256);
        assert_cli_style_validation(&String::from_utf8(disk).unwrap(), 17);
        // Second commit reuses the same session; identical draft is a no-op.
        let again = commit_inner(&root_s, 0, &req(params)).unwrap();
        assert_eq!(again.snapshot.doc_id, id);
        assert_eq!(again.snapshot.vertex_count, 17 * 17);
        assert_eq!(again.noise_cache_hit, true);
        map_doc::close_session_inner(&root_s, id).unwrap();
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn apply_on_borrowed_session_switches_to_project_and_undo_returns_to_borrowed() {
        let _serial = test_guard();
        let parent = scratch("borrow-parent");
        let workspace = parent.join("workspace");
        fs::create_dir_all(&workspace).unwrap();
        fs::create_dir_all(parent.join("Native")).unwrap();
        fs::write(parent.join("Native/map.txt"), SIMPLE).unwrap();
        let native_before = fs::read(parent.join("Native/map.txt")).unwrap();
        let ws = workspace.to_string_lossy().into_owned();
        let snap = map_doc::open_session_inner(&workspace).unwrap();
        assert_eq!(snap.source_kind, "borrowed");
        let id = snap.doc_id;
        let params = small_params(17, 555);
        let preview = preview_inner(&params, None, None, &|| false, &no_progress).unwrap();
        let committed = commit_inner(&ws, id, &req(params)).unwrap();
        let snap = &committed.snapshot;
        assert_eq!(snap.source_kind, "project");
        assert!(snap.borrowed_path.is_none());
        assert!(snap.dirty);
        assert_eq!(snap.vertex_count, 17 * 17);
        assert!(!workspace.join("map.txt").exists(), "generated draft does not write map.txt");
        assert_eq!(fs::read(parent.join("Native/map.txt")).unwrap(), native_before);
        let pre = map_doc::preflight_inner(&ws, id).unwrap();
        assert!(pre.can_save, "{:?}", pre.errors);
        assert_eq!(pre.expected_sha256, None);
        assert!(!pre.backup_required);
        let saved = map_doc::save_inner(&ws, id, &pre.plan_token).unwrap();
        assert!(!saved.history.dirty);
        assert_eq!(sha256_hex_bytes(&fs::read(workspace.join("map.txt")).unwrap()), preview.candidate_sha256);
        assert_eq!(fs::read(parent.join("Native/map.txt")).unwrap(), native_before, "borrowed file is never modified");

        // Undo after save returns to the borrowed read-only source; redo brings
        // the saved generated document back with the saved SHA-256 as base.
        let undone = map_doc::undo_inner(&ws, id).unwrap();
        assert_eq!(undone.source_kind, "borrowed");
        assert_eq!(undone.vertex_count, 4);
        let pre_borrowed = map_doc::preflight_inner(&ws, id).unwrap();
        assert!(!pre_borrowed.can_save);
        assert!(pre_borrowed.errors.iter().any(|e| e.contains("Borrowed")));
        let redone = map_doc::redo_inner(&ws, id).unwrap();
        assert_eq!(redone.source_kind, "project");
        assert_eq!(redone.vertex_count, 17 * 17);
        assert_eq!(redone.sha256, preview.candidate_sha256);
        map_doc::close_session_inner(&ws, id).unwrap();
        let _ = fs::remove_dir_all(&parent);
    }

    #[test]
    fn recipe_roundtrip_reproduces_identical_map_and_invalid_recipe_is_reported() {
        let _serial = test_guard();
        let root = scratch("recipe");
        let root_s = root.to_string_lossy().into_owned();
        let params = MapGenParams {
            seed: 8888,
            erosion: "thermal".into(),
            erosion_strength: 0.4,
            wind_dir: 90.0,
            river_threshold: 0.35,
            ..small_params(33, 8888)
        };
        let mut cons = vec![0.0f32; 33 * 33];
        for y in 20..24 {
            for x in 8..12 {
                cons[y * 33 + x] = 1.0; // mountain paint
            }
        }
        let b64 = encode_constraints_canonical(&cons);
        let request = MapGenRequest {
            params: params.clone(),
            constraints: Some(b64.clone()),
            request_id: Some("req-recipe".into()),
        };
        assert!(load_recipe_inner(&root).unwrap().is_none());
        let committed = commit_inner(&root_s, 0, &request).unwrap();
        assert!(committed.recipe_saved, "{:?}", committed.recipe_warning);
        assert_eq!(committed.recipe_path.as_deref(), Some(RECIPE_REL_PATH));
        let recipe_file = root.join(RECIPE_REL_PATH);
        assert!(recipe_file.is_file());
        let value: serde_json::Value = serde_json::from_slice(&fs::read(&recipe_file).unwrap()).unwrap();
        assert_eq!(value["version"], RECIPE_SCHEMA_VERSION);
        assert_eq!(value["generatorVersion"], MAP_GEN_VERSION);
        assert_eq!(value["seed"], 8888);
        assert_eq!(value["size"], 33);
        assert_eq!(value["constraintsRef"], CONSTRAINTS_FILE_NAME);
        assert_eq!(value["bounds"]["minX"], -400.0);
        assert_eq!(value["params"]["erosion"], "thermal");
        let loaded = load_recipe_inner(&root).unwrap().unwrap();
        assert_eq!(loaded.recipe.seed, 8888);
        assert_eq!(loaded.recipe.size, 33);
        assert_eq!(loaded.recipe.params, params);
        assert_eq!(loaded.constraints.as_deref(), Some(b64.as_str()));
        // Re-running the loaded recipe yields byte-identical output.
        let p1 = preview_inner(&loaded.recipe.params, loaded.constraints.as_deref(), None, &|| false, &no_progress).unwrap();
        let p2 = preview_inner(&params, Some(&b64), None, &|| false, &no_progress).unwrap();
        assert_eq!(p1.candidate_sha256, p2.candidate_sha256);
        assert_eq!(p1.candidate_sha256, committed.candidate_sha256);
        let id = committed.snapshot.doc_id;
        map_doc::close_session_inner(&root_s, id).unwrap();

        // A broken recipe file is reported as an error (not silently ignored).
        fs::write(&recipe_file, b"{ not json").unwrap();
        assert!(load_recipe_inner(&root).unwrap_err().contains("not valid JSON"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn second_generated_draft_same_size_backs_up_previous_and_undo_redo_roundtrips() {
        let _serial = test_guard();
        let root = scratch("same-topology");
        let root_s = root.to_string_lossy().into_owned();
        let p1 = small_params(17, 41);
        let c1 = commit_inner(&root_s, 0, &req(p1)).unwrap();
        let id = c1.snapshot.doc_id;
        let first_sha = c1.candidate_sha256.clone();
        let pre1 = map_doc::preflight_inner(&root_s, id).unwrap();
        assert!(pre1.can_save, "{:?}", pre1.errors);
        let save1 = map_doc::save_inner(&root_s, id, &pre1.plan_token).unwrap();
        assert!(save1.saved.backup_id.is_none(), "first save creates the file, no backup");
        assert_eq!(sha256_hex_bytes(&fs::read(root.join("map.txt")).unwrap()), first_sha);
        let disk1 = fs::read(root.join("map.txt")).unwrap();

        // Second draft (different seed, same 17×17 topology): same topology as
        // the saved baseline, so it saves as an ordinary edit with a backup.
        let p2 = small_params(17, 42);
        let c2 = commit_inner(&root_s, id, &req(p2)).unwrap();
        assert!(c2.snapshot.dirty && c2.snapshot.can_undo && c2.candidate_sha256 != first_sha);
        assert_eq!(fs::read(root.join("map.txt")).unwrap(), disk1, "apply did not write");
        let pre2 = map_doc::preflight_inner(&root_s, id).unwrap();
        assert!(pre2.can_save, "{:?}", pre2.errors);
        assert!(pre2.backup_required);
        assert_eq!(pre2.expected_sha256.as_deref(), Some(first_sha.as_str()));
        assert!(pre2.summary.changed_vertices > 0);
        let save2 = map_doc::save_inner(&root_s, id, &pre2.plan_token).unwrap();
        let disk2 = fs::read(root.join("map.txt")).unwrap();
        assert_eq!(sha256_hex_bytes(&disk2), c2.candidate_sha256);
        assert_eq!(
            fs::read(root.join(".uw-studio/backups/map").join(save2.saved.backup_id.clone().unwrap())).unwrap(),
            disk1,
            "backup must be the exact previous map.txt bytes"
        );

        // Undo -> save brings the first draft back and backs up the second.
        let undone = map_doc::undo_inner(&root_s, id).unwrap();
        assert_eq!(undone.vertex_count, 17 * 17);
        assert_eq!(undone.can_undo, false);
        let pre_u = map_doc::preflight_inner(&root_s, id).unwrap();
        assert!(pre_u.can_save, "{:?}", pre_u.errors);
        assert_eq!(pre_u.candidate_sha256, first_sha);
        let save_u = map_doc::save_inner(&root_s, id, &pre_u.plan_token).unwrap();
        assert_eq!(fs::read(root.join("map.txt")).unwrap(), disk1);
        assert_eq!(
            fs::read(root.join(".uw-studio/backups/map").join(save_u.saved.backup_id.clone().unwrap())).unwrap(),
            disk2
        );
        // Redo -> save brings the second draft back again.
        let redone = map_doc::redo_inner(&root_s, id).unwrap();
        assert_eq!(redone.vertex_count, 17 * 17);
        let pre_r = map_doc::preflight_inner(&root_s, id).unwrap();
        assert!(pre_r.can_save, "{:?}", pre_r.errors);
        assert_eq!(pre_r.candidate_sha256, c2.candidate_sha256);
        let save_r = map_doc::save_inner(&root_s, id, &pre_r.plan_token).unwrap();
        assert!(!save_r.history.dirty);
        assert_eq!(fs::read(root.join("map.txt")).unwrap(), disk2);
        map_doc::close_session_inner(&root_s, id).unwrap();
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn replace_over_variant_polygon_map_succeeds_and_preserves_exact_backup() {
        let _serial = test_guard();
        let root = scratch("replace-variant");
        let root_s = root.to_string_lossy().into_owned();
        let variant = "4\n0 0 0\n4 0 0\n4 4 0\n0 4 0\n2\n267 5 4 0 1 2 3\n3 0 3 0 1 2\n";
        fs::write(root.join("map.txt"), variant).unwrap();
        let snap = map_doc::open_session_inner(&root).unwrap();
        assert_eq!(snap.source_kind, "project");
        assert_eq!(snap.stats.non_kit_faces, 1);
        assert_eq!(snap.stats.non_triangle_faces, 1);
        let id = snap.doc_id;
        let params = small_params(17, 606);
        let preview = preview_inner(&params, None, None, &|| false, &no_progress).unwrap();
        let committed = commit_inner(&root_s, id, &req(params)).unwrap();
        assert_eq!(committed.snapshot.stats.non_kit_faces, 0);
        assert_eq!(fs::read_to_string(root.join("map.txt")).unwrap(), variant);
        let pre = map_doc::preflight_inner(&root_s, id).unwrap();
        assert!(pre.can_save, "explicit generated replacement must be saveable: {:?}", pre.errors);
        assert!(pre.backup_required);
        assert_eq!(pre.summary.non_kit_faces, 0);
        let saved = map_doc::save_inner(&root_s, id, &pre.plan_token).unwrap();
        assert!(!saved.history.dirty);
        let disk = fs::read(root.join("map.txt")).unwrap();
        assert_eq!(sha256_hex_bytes(&disk), preview.candidate_sha256);
        let backup_id = saved.saved.backup_id.unwrap();
        assert_eq!(
            fs::read(root.join(".uw-studio/backups/map").join(&backup_id)).unwrap(),
            variant.as_bytes(),
            "the old variant/polygon bytes must be backed up verbatim"
        );
        // Undo restores the variant document in memory; saving that old document
        // back through the whole-document path is refused (non-kit code 267),
        // leaving the generated map.txt intact (the backup is the restore path).
        let undone = map_doc::undo_inner(&root_s, id).unwrap();
        assert_eq!(undone.vertex_count, 4);
        assert_eq!(undone.stats.non_kit_faces, 1);
        let pre_undo = map_doc::preflight_inner(&root_s, id).unwrap();
        assert!(!pre_undo.can_save);
        assert!(pre_undo.errors.iter().any(|e| e.contains("267")), "{:?}", pre_undo.errors);
        assert_eq!(fs::read(root.join("map.txt")).unwrap(), disk);
        map_doc::close_session_inner(&root_s, id).unwrap();
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn cancel_command_sets_flag_for_registered_request_and_cleans_up() {
        let _serial = test_guard();
        let slot = CancelSlot::register(Some("req-test-cancel".into()));
        assert!(!slot.flag.load(Ordering::SeqCst));
        assert!(map_gen_cancel("req-test-cancel".into()).unwrap());
        assert!(slot.flag.load(Ordering::SeqCst));
        drop(slot);
        assert!(!map_gen_cancel("req-test-cancel".into()).unwrap());
        // Requests without an id still generate and are never registered.
        let slot2 = CancelSlot::register(None);
        assert!(!slot2.flag.load(Ordering::SeqCst));
    }
}
