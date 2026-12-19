//! BRF viewer commands (`parse_brf_summary`, `parse_brf_mesh`) and sibling
//! material/texture resolution (see `docs/bilgi/brf-formati.md`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use tauri::State;

use crate::dto::*;
use crate::state::AppState;

/// Read a `.brf` file under the 256 MB guard: metadata pre-check, then a
/// bounded read of at most limit+1 bytes (a file growing between the two
/// is stopped instead of being slurped whole).
pub(crate) fn read_brf_bytes(path: &str) -> Result<Vec<u8>, String> {
    use std::io::Read as _;
    let meta = std::fs::metadata(path).map_err(|e| format!("{path}: {e}"))?;
    if meta.len() > uw_studio::brf::MAX_BRF_BYTES {
        return Err(format!(
            "{path}: {} bytes exceeds the {}-byte (256 MB) BRF limit",
            meta.len(),
            uw_studio::brf::MAX_BRF_BYTES
        ));
    }
    let file = std::fs::File::open(path).map_err(|e| format!("{path}: {e}"))?;
    let mut bytes = Vec::new();
    file.take(uw_studio::brf::MAX_BRF_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("{path}: {e}"))?;
    if bytes.len() as u64 > uw_studio::brf::MAX_BRF_BYTES {
        return Err(format!(
            "{path}: {} bytes exceeds the {}-byte (256 MB) BRF limit",
            bytes.len(),
            uw_studio::brf::MAX_BRF_BYTES
        ));
    }
    Ok(bytes)
}

pub(crate) fn parse_brf_file(path: &str) -> Result<(uw_studio::brf::BrfFile, u64), String> {
    let bytes = read_brf_bytes(path)?;
    let size = bytes.len() as u64;
    let parsed = uw_studio::brf::parse_brf(&bytes).map_err(|e| format!("{path}: {e}"))?;
    Ok((parsed, size))
}

/// --- Origin-file cache (lane W8-39) ---------------------------------------
///
/// The sibling-material cache (below) removes repeat parses of the
/// *other* `.brf` files in the folder; this removes repeat parses of
/// the origin file itself, which both `parse_brf_summary` and
/// `parse_brf_mesh` used to re-read and re-parse on every call. The
/// parsed file is cached whole as `Arc<BrfFile>` in
/// `AppState::brf_origin_files` (see `crate::state` for the choice and
/// the memory bound: at most 4 entries and 128 MiB of on-disk size
/// retained, clear-all on overflow).
///
/// Cache key: canonical path + (mtime, size) from a fresh stat, built
/// by [`brf_origin_cache_key`]. A stat failure (file gone, mtime
/// unavailable) bypasses the cache entirely — no lookup, no store —
/// and the file is parsed exactly as before the cache existed (so a
/// deleted file still errors from the read instead of being served
/// stale). A successful parse is stored only if a post-parse stat
/// shows the file unchanged since the pre-parse fingerprint (a
/// mid-parse rewrite is served for this call but re-parsed next
/// time). Parse failures are never cached: no entry is written, so
/// the next call retries (and re-errors) as before.

/// Cache key for the origin `.brf` as it exists *right now*: canonical
/// path plus (mtime, size) from a fresh stat. `None` when the file
/// cannot be statted or its mtime is unavailable — callers then
/// bypass the cache (parse, never store).
pub(crate) fn brf_origin_cache_key(path: &Path) -> Option<crate::state::BrfOriginCacheKey> {
    let meta = std::fs::metadata(path).ok()?;
    let mtime = meta.modified().ok()?;
    // Canonical path makes the key stable across `./`-style spellings
    // of the same path between calls; fall back to the raw path.
    let canonical = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    Some(crate::state::BrfOriginCacheKey {
        path: canonical,
        mtime,
        size: meta.len(),
    })
}

/// Load the parsed origin `.brf` at `path`, serving the cross-call
/// cache when the file's (canonical path, mtime, size) fingerprint is
/// unchanged. Returns the parsed file plus its on-disk size in bytes
/// (the key's size on a hit, the bytes read on a miss — the summary's
/// `size_bytes` either way). `cache` is the cross-call `AppState`
/// cache in production (`None` = parse fresh, the pre-W8-39
/// behaviour). Parse failures propagate and are never cached.
pub(crate) fn load_brf_origin_with_parser(
    path: &str,
    cache: Option<&crate::state::BrfOriginCache>,
    parse_origin: &dyn Fn(&str) -> Result<(uw_studio::brf::BrfFile, u64), String>,
) -> Result<(Arc<uw_studio::brf::BrfFile>, u64), String> {
    let fingerprint = brf_origin_cache_key(Path::new(path));
    if let (Some(cache), Some(key)) = (cache, &fingerprint) {
        if let Some(hit) = cache.get(key) {
            return Ok((hit, key.size));
        }
    }
    let (parsed, size) = parse_origin(path)?;
    let parsed = Arc::new(parsed);
    // Cache only if the file is unchanged since the stat that produced
    // the fingerprint; a file rewritten mid-parse is served now but
    // re-parsed next call.
    if let (Some(cache), Some(key)) = (cache, &fingerprint) {
        if brf_origin_cache_key(Path::new(path)).as_ref() == Some(key) {
            cache.put(key.clone(), Arc::clone(&parsed));
        }
    }
    Ok((parsed, size))
}

pub(crate) fn brf_bbox_out(bbox: &Option<uw_studio::brf::BrfBbox>) -> Option<BrfBboxOut> {
    bbox.map(|b| BrfBboxOut {
        min: b.min,
        max: b.max,
    })
}

/// --- Cross-file (sibling) material resolution (BRF K2, lane W6-4) -------
///
/// Evidence (W5-9): mesh `.brf` files carry no material section in practice;
/// materials live in sibling files in the same folder (`materials.brf` and
/// kin). A single-file lookup named 0/1233 sampled Native meshes, while a
/// folder-wide material map named 1233/1233 — so a mesh's `materialName`
/// usually resolves only through a sibling file.
///
/// Resolution algorithm (cross-call material cache, lane W7-8 — sibling
/// parses are shared between the summary and mesh-detail calls via
/// `AppState::brf_sibling_materials`; see `crate::state`):
/// 1. Collect the wanted material names (mesh detail: the one mesh's
///    material; summary: every material referenced by this file's meshes but
///    absent locally). Local materials always win and are never shadowed.
/// 2. List sibling `*.brf` files in the same directory, excluding the origin
///    file itself. Order: files whose stem contains `material`
///    (case-insensitive, e.g. `materials.brf`) first, then the rest —
///    alphabetical (case-insensitive file name) inside each tier. This
///    heuristic finds the usual materials file in one parse instead of
///    parsing every mesh file in the folder first.
/// 3. Parse siblings lazily, one at a time, name-matching exactly
///    (`BrfFile::material`). Stop as soon as every wanted name is found.
///    At most [`BRF_SIBLING_SCAN_MAX_FILES`] siblings are consulted per
///    call (cache hits included, so `searched`/`capped` and the warning
///    texts are unchanged by the cache); if the cap stops the scan with
///    names still wanted, that is reported. Before parsing, a sibling is
///    statted and its (dir, path, mtime, size) key looked up in the
///    cross-call cache: a hit serves the materials parsed by an earlier
///    call without re-reading the file. A successful parse is cached
///    under the pre-parse fingerprint only if a post-parse stat shows
///    the file unchanged while it was read (a mid-read rewrite is served
///    for this call but never cached). A sibling whose stat fails (gone,
///    mtime unavailable) bypasses the cache and is parsed as before.
///    Still open (k-item): a materials-only fast scan in
///    `uw_studio::brf` that skips mesh bodies — the cache removes repeat
///    parses across calls, not the mesh parsing inside a first parse.
/// 4. A sibling that fails to parse (oversize, truncated, unknown section…)
///    is skipped with a warning; it never fails the mesh/summary command.
///    Failures are never cached (no negative caching): the next call
///    retries the file, so fixing it is picked up immediately.
/// Each sibling is parsed at most once per call, so the summary's many
/// missing names are resolved in a single pass.

/// Cap on sibling `.brf` files consulted per command call (see above).
pub(crate) const BRF_SIBLING_SCAN_MAX_FILES: usize = 64;

/// Outcome of one [`resolve_brf_sibling_materials`] pass.
#[derive(Default)]
pub(crate) struct BrfSiblingResolution {
    /// Material name -> (material cloned out of the sibling, sibling path).
    pub(crate) found: BTreeMap<String, (uw_studio::brf::BrfMaterial, PathBuf)>,
    /// Warnings for sibling files that failed to parse (scan continued).
    pub(crate) warnings: Vec<String>,
    /// Sibling files actually attempted (parsed or failed) in this pass.
    pub(crate) searched: usize,
    /// True when the cap stopped the scan while wanted names remained.
    pub(crate) capped: bool,
    /// Directory that was searched (for warning messages).
    pub(crate) dir: PathBuf,
}

/// Sibling `.brf` files of `brf_path` (same directory, origin excluded),
/// in scan order: `*material*` stems first, then alphabetical.
pub(crate) fn sibling_brf_files(brf_path: &Path) -> Vec<PathBuf> {
    let dir: &Path = match brf_path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    let mut paths: Vec<PathBuf> = match std::fs::read_dir(dir) {
        Ok(rd) => rd.filter_map(|e| e.ok().map(|e| e.path())).collect(),
        Err(_) => return Vec::new(),
    };
    paths.retain(|p| {
        p.is_file()
            && p.extension()
                .is_some_and(|e| e.to_string_lossy().eq_ignore_ascii_case("brf"))
    });
    // Exclude the origin file itself (canonical compare tolerates `./`/`..`
    // spellings of the same path; fall back to plain equality).
    match brf_path.canonicalize() {
        Ok(origin) => {
            paths.retain(|p| p.canonicalize().map(|c| c != origin).unwrap_or(true))
        }
        Err(_) => paths.retain(|p| p != brf_path),
    }
    let lower_name = |p: &Path| {
        p.file_name()
            .map(|n| n.to_string_lossy().to_lowercase())
            .unwrap_or_default()
    };
    let tier = |p: &Path| -> u8 {
        let stem = p
            .file_stem()
            .map(|n| n.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        if stem.contains("material") {
            0
        } else {
            1
        }
    };
    paths.sort_by(|a, b| {
        tier(a)
            .cmp(&tier(b))
            .then_with(|| lower_name(a).cmp(&lower_name(b)))
            .then_with(|| a.cmp(b))
    });
    paths
}

/// Cache key for one sibling file as it exists *right now*: canonical
/// (dir, sibling path) plus (mtime, size) from a fresh stat. `None` when
/// the file cannot be statted or its mtime is unavailable — callers then
/// bypass the cache entirely (parse, never store), which is the
/// pre-cache behaviour for a sibling that vanished mid-scan.
pub(crate) fn brf_sibling_cache_key(
    dir: &Path,
    sibling: &Path,
) -> Option<crate::state::BrfSiblingCacheKey> {
    let meta = std::fs::metadata(sibling).ok()?;
    let mtime = meta.modified().ok()?;
    // Canonical paths make the key stable across `./`-style spellings of
    // the same origin path between calls; fall back to the raw paths.
    let sibling_key = sibling.canonicalize().unwrap_or_else(|_| sibling.to_path_buf());
    let dir_key = sibling_key
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| dir.to_path_buf());
    Some(crate::state::BrfSiblingCacheKey {
        dir: dir_key,
        sibling: sibling_key,
        mtime,
        size: meta.len(),
    })
}

/// The materials of a parsed sibling as a name map (first entry wins on
/// duplicate names, matching `BrfFile::material`) — the/an shape cached
/// across calls. Only materials are kept; meshes/textures of the sibling
/// are dropped here, which is the point of the cache.
pub(crate) fn brf_sibling_materials_of(
    parsed: &uw_studio::brf::BrfFile,
) -> crate::state::BrfSiblingMaterials {
    let mut materials = crate::state::BrfSiblingMaterials::new();
    for mat in &parsed.materials {
        materials.entry(mat.name.clone()).or_insert_with(|| mat.clone());
    }
    materials
}

/// Materials of one sibling file: the materials-only fast scan first
/// (`parse_brf_materials_fast`, W8-13 — mesh bodies are skipped, not
/// decoded); on any fast-scan error, the full parse, so a sibling the
/// full parser rejects still warns and skips exactly as before. The
/// conscious behaviour change: a sibling whose only fault lies in mesh
/// bodies (e.g. an out-of-range vertex index) now yields its materials
/// instead of being skipped — its materials section is sound.
pub(crate) fn parse_brf_sibling_materials(
    path: &str,
) -> Result<crate::state::BrfSiblingMaterials, String> {
    let bytes = read_brf_bytes(path)?;
    match uw_studio::brf::parse_brf_materials_fast(&bytes) {
        Ok(materials) => Ok(materials),
        Err(_) => {
            let parsed =
                uw_studio::brf::parse_brf(&bytes).map_err(|e| format!("{path}: {e}"))?;
            Ok(brf_sibling_materials_of(&parsed))
        }
    }
}

/// Resolve `wanted` material names from sibling `.brf` files of `brf_path`
/// (see the algorithm note above). Parse failures become warnings.
/// `cache` is the cross-call `AppState` cache in production (`None` in
/// tests that want the pre-cache behaviour); a hit still counts as a
/// searched sibling, exactly as a parse did.
pub(crate) fn resolve_brf_sibling_materials(
    brf_path: &Path,
    wanted: &BTreeSet<String>,
    cache: Option<&crate::state::BrfMaterialCache>,
) -> BrfSiblingResolution {
    resolve_brf_sibling_materials_with_parser(brf_path, wanted, cache, &|p| {
        parse_brf_sibling_materials(p)
    })
}

/// [`resolve_brf_sibling_materials`] with an injectable sibling parser.
/// Production passes [`parse_brf_sibling_materials`] (fast scan with
/// full-parse fallback, via the wrapper above); tests pass a counting
/// delegate around it so a cache hit is observable as "the parser was
/// not called again" — the honest way to prove no re-parse happened
/// without faking file mtimes.
pub(crate) fn resolve_brf_sibling_materials_with_parser(
    brf_path: &Path,
    wanted: &BTreeSet<String>,
    cache: Option<&crate::state::BrfMaterialCache>,
    parse_sibling: &dyn Fn(&str) -> Result<crate::state::BrfSiblingMaterials, String>,
) -> BrfSiblingResolution {
    let mut resolution = BrfSiblingResolution {
        dir: brf_path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from(".")),
        ..Default::default()
    };
    if wanted.is_empty() {
        return resolution;
    }
    for sibling in sibling_brf_files(brf_path) {
        if resolution.found.len() >= wanted.len() {
            break;
        }
        if resolution.searched >= BRF_SIBLING_SCAN_MAX_FILES {
            resolution.capped = true;
            break;
        }
        resolution.searched += 1;
        let sibling_name = sibling
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let fingerprint = brf_sibling_cache_key(&resolution.dir, &sibling);
        let cached = fingerprint
            .as_ref()
            .and_then(|key| cache.and_then(|c| c.get(key)));
        let materials = match cached {
            Some(materials) => materials,
            None => match parse_sibling(&sibling.to_string_lossy()) {
                Ok(materials) => {
                    // Cache only if the file is unchanged since the stat
                    // that produced the fingerprint; a file rewritten
                    // mid-read is served now but re-parsed next call.
                    if let (Some(cache), Some(key)) = (cache, &fingerprint) {
                        if brf_sibling_cache_key(&resolution.dir, &sibling).as_ref() == Some(key)
                        {
                            cache.put(key.clone(), materials.clone());
                        }
                    }
                    materials
                }
                // Failures are never cached: no entry is written, so the
                // next call retries the parse (and re-warns) as before.
                Err(e) => {
                    resolution.warnings.push(format!(
                        "sibling .brf '{sibling_name}' could not be parsed and was skipped: {e}"
                    ));
                    continue;
                }
            },
        };
        for name in wanted {
            if !resolution.found.contains_key(name) {
                if let Some(mat) = materials.get(name) {
                    resolution
                        .found
                        .insert(name.clone(), (mat.clone(), sibling.clone()));
                }
            }
        }
    }
    resolution
}

/// Informative warning: the material was found, but in another file.
pub(crate) fn brf_cross_file_material_warning(
    mesh_name: &str,
    material_name: &str,
    source: &Path,
) -> String {
    let source_name = source
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| source.display().to_string());
    format!(
        "mesh '{mesh_name}' material '{material_name}' is not in this file; \
         resolved from sibling file '{source_name}'"
    )
}

/// Warning: the material is in neither this file nor any searched sibling.
pub(crate) fn brf_missing_material_warning(
    mesh_name: &str,
    material_name: &str,
    resolution: &BrfSiblingResolution,
) -> String {
    format!(
        "mesh '{mesh_name}' references material '{material_name}' which is not \
         in this file and was not found in {} sibling .brf file(s) searched in \
         '{}'{}",
        resolution.searched,
        resolution.dir.display(),
        if resolution.capped {
            " (scan stopped at the sibling-file cap)"
        } else {
            ""
        }
    )
}

pub(crate) fn brf_material_out(m: &uw_studio::brf::BrfMaterial) -> BrfMaterialOut {
    BrfMaterialOut {
        name: m.name.clone(),
        flags: m.flags,
        shader_name: m.shader_name.clone(),
        diffuse_a: m.diffuse_a.clone(),
        diffuse_b: m.diffuse_b.clone(),
        bump: m.bump.clone(),
        environ: m.environ.clone(),
        specular: m.specular.clone(),
        specular_coeff: m.specular_coeff,
        specular_color: m.specular_color,
    }
}

/// Summary warnings: the parser's own findings plus, per mesh, either the
/// cross-file note (material resolved from a named sibling) or the
/// not-found warning. Sibling parse failures and a cap note follow.
pub(crate) fn brf_summary_warnings(
    parsed: &uw_studio::brf::BrfFile,
    resolution: &BrfSiblingResolution,
) -> Vec<String> {
    let mut warnings = parsed.warnings.clone();
    for mesh in &parsed.meshes {
        if mesh.material_name.is_empty() {
            warnings.push(format!("mesh '{}' has no material name", mesh.name));
        } else if parsed.material(&mesh.material_name).is_none() {
            match resolution.found.get(&mesh.material_name) {
                Some((_mat, source)) => warnings.push(brf_cross_file_material_warning(
                    &mesh.name,
                    &mesh.material_name,
                    source,
                )),
                None => warnings.push(brf_missing_material_warning(
                    &mesh.name,
                    &mesh.material_name,
                    resolution,
                )),
            }
        }
    }
    if resolution.capped {
        warnings.push(format!(
            "sibling .brf scan stopped after {BRF_SIBLING_SCAN_MAX_FILES} files \
             (cap); some materials may be in a sibling file that was not searched"
        ));
    }
    warnings.extend(resolution.warnings.iter().cloned());
    warnings
}

#[tauri::command]
pub(crate) async fn parse_brf_summary(
    path: String,
    state: State<'_, AppState>,
) -> Result<BrfSummaryOut, String> {
    // Parsing up to 256 MB (plus sibling scans) must not freeze the window:
    // run on a blocking thread with cheap clones of the cross-call caches.
    let sibling_cache = state.brf_sibling_materials.clone();
    let origin_cache = state.brf_origin_files.clone();
    tauri::async_runtime::spawn_blocking(move || {
        parse_brf_summary_with_parser(
            path,
            Some(&sibling_cache),
            Some(&origin_cache),
            &parse_brf_file,
        )
    })
    .await
    .map_err(|e| format!("brf task panicked: {e}"))?
}

/// [`parse_brf_summary`] without Tauri state: `cache` is the cross-call
/// sibling-material cache (`None` = parse siblings fresh, the pre-W7-8
/// behaviour). The origin file itself is parsed fresh, as before
/// lane W8-39; tests that want the origin cache call
/// [`parse_brf_summary_with_parser`] with a local origin cache.
/// Tests call this directly with a local cache.
#[cfg(test)]
pub(crate) fn parse_brf_summary_inner(
    path: String,
    cache: Option<&crate::state::BrfMaterialCache>,
) -> Result<BrfSummaryOut, String> {
    parse_brf_summary_with_parser(path, cache, None, &parse_brf_file)
}

/// [`parse_brf_summary`] with both cross-call caches and an injectable
/// origin parser. `origin_cache` is the W8-39 origin-file cache
/// (`None` = parse the origin fresh). Production passes the real
/// `parse_brf_file`; tests pass a counting delegate around it so an
/// origin-cache hit is observable as "the parser was not called
/// again" — the honest way to prove no re-parse happened without
/// faking file mtimes (same seam shape as the sibling cache's tests).
pub(crate) fn parse_brf_summary_with_parser(
    path: String,
    cache: Option<&crate::state::BrfMaterialCache>,
    origin_cache: Option<&crate::state::BrfOriginCache>,
    parse_origin: &dyn Fn(&str) -> Result<(uw_studio::brf::BrfFile, u64), String>,
) -> Result<BrfSummaryOut, String> {
    let (parsed, size_bytes) = load_brf_origin_with_parser(&path, origin_cache, parse_origin)?;
    let file_name = Path::new(&path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    // Materials this file's meshes reference but that live in a sibling file
    // (the usual Native layout; see `resolve_brf_sibling_materials`). No
    // missing names -> no sibling scan at all, so single-file behaviour is
    // unchanged.
    let missing: BTreeSet<String> = parsed
        .meshes
        .iter()
        .map(|m| m.material_name.clone())
        .filter(|n| !n.is_empty() && parsed.material(n).is_none())
        .collect();
    let resolution = if missing.is_empty() {
        BrfSiblingResolution::default()
    } else {
        resolve_brf_sibling_materials(Path::new(&path), &missing, cache)
    };
    // Local materials first (they win); sibling-resolved materials that this
    // file's meshes actually reference are appended in first-reference
    // order. Unreferenced sibling materials are NOT pulled in, so the
    // summary payload and the panel's material count stay about this file.
    let mut materials: Vec<BrfMaterialOut> =
        parsed.materials.iter().map(brf_material_out).collect();
    let mut appended: BTreeSet<String> = BTreeSet::new();
    for mesh in &parsed.meshes {
        let name = &mesh.material_name;
        if name.is_empty() || parsed.material(name).is_some() || !appended.insert(name.clone())
        {
            continue;
        }
        if let Some((mat, _source)) = resolution.found.get(name) {
            materials.push(brf_material_out(mat));
        }
    }
    // Per-mesh texture fields, resolved exactly like mesh detail
    // (`parse_brf_mesh_with_parser`): the local material's `diffuse_a`
    // first, else the material this summary pass already resolved from
    // a sibling (`resolution.found`) — no extra sibling scan — filtered
    // to `None` when empty, then `resolve_brf_texture_path` against the
    // origin `.brf` path (same helper/order as detail). The path lookup
    // is memoised per texture name within this call, so meshes sharing
    // a material do not repeat the same filesystem probes.
    let brf_path = Path::new(&path);
    let mut texture_path_cache: BTreeMap<String, Option<String>> = BTreeMap::new();
    let mut mesh_summaries: Vec<BrfMeshSummaryOut> = Vec::with_capacity(parsed.meshes.len());
    for m in &parsed.meshes {
        let texture_name = if m.material_name.is_empty() {
            None
        } else if let Some(mat) = parsed.material(&m.material_name) {
            Some(mat.diffuse_a.clone()).filter(|s| !s.is_empty())
        } else if let Some((mat, _source)) = resolution.found.get(&m.material_name) {
            Some(mat.diffuse_a.clone()).filter(|s| !s.is_empty())
        } else {
            None
        };
        let texture_path = texture_name.as_ref().and_then(|name| {
            texture_path_cache
                .entry(name.clone())
                .or_insert_with(|| {
                    resolve_brf_texture_path(brf_path, name)
                        .map(|p| p.to_string_lossy().into_owned())
                })
                .clone()
        });
        mesh_summaries.push(BrfMeshSummaryOut {
            name: m.name.clone(),
            material_name: m.material_name.clone(),
            flags: m.flags,
            vertex_count: m.vertices.len(),
            position_count: m.positions.len(),
            triangle_count: m.triangles.len(),
            extra_frames: m.extra_frames,
            bone_groups: m.bone_groups,
            bbox: brf_bbox_out(&m.bbox()),
            has_tangents: m.has_tangents(),
            warband_format: m.warband_format(),
            texture_name,
            texture_path,
        });
    }
    Ok(BrfSummaryOut {
        path: path.clone(),
        file_name,
        size_bytes,
        warband: parsed.warband(),
        rfver: parsed.rfver,
        meshes: mesh_summaries,
        materials,
        textures: parsed.textures.iter().map(|t| t.name.clone()).collect(),
        shaders: parsed.shaders.iter().map(|s| s.name.clone()).collect(),
        skeletons: parsed.skeletons.clone(),
        skeleton_anims: parsed.skeleton_anims.clone(),
        bodies: parsed.bodies.clone(),
        warnings: brf_summary_warnings(&parsed, &resolution),
    })
}

/// Resolve a material texture name to the first existing `.dds` next to the
/// `.brf`, in order: `<dir>/../Textures/<name>.dds`, `<dir>/Textures/<name>.dds`,
/// `<dir>/<name>.dds` (`<dir>` = the directory containing the `.brf`).
/// A name already carrying the `.dds` extension is used as-is.
pub(crate) fn resolve_brf_texture_path(brf_path: &Path, texture_name: &str) -> Option<PathBuf> {
    let file_name = if texture_name.to_ascii_lowercase().ends_with(".dds") {
        texture_name.to_string()
    } else {
        format!("{texture_name}.dds")
    };
    let dir = brf_path.parent().unwrap_or_else(|| Path::new(""));
    let candidates = [
        dir.join("..").join("Textures").join(&file_name),
        dir.join("Textures").join(&file_name),
        dir.join(&file_name),
    ];
    candidates.into_iter().find(|p| p.is_file())
}

pub(crate) fn f32s_to_base64_le(values: &[f32]) -> String {
    use base64::Engine as _;
    let mut bytes = Vec::with_capacity(values.len() * 4);
    for v in values {
        bytes.extend_from_slice(&v.to_le_bytes());
    }
    base64::engine::general_purpose::STANDARD.encode(&bytes)
}

pub(crate) fn u32s_to_base64_le(values: &[u32]) -> String {
    use base64::Engine as _;
    let mut bytes = Vec::with_capacity(values.len() * 4);
    for v in values {
        bytes.extend_from_slice(&v.to_le_bytes());
    }
    base64::engine::general_purpose::STANDARD.encode(&bytes)
}

#[tauri::command]
pub(crate) async fn parse_brf_mesh(
    path: String,
    mesh_name: String,
    state: State<'_, AppState>,
) -> Result<BrfMeshDetailOut, String> {
    let sibling_cache = state.brf_sibling_materials.clone();
    let origin_cache = state.brf_origin_files.clone();
    tauri::async_runtime::spawn_blocking(move || {
        parse_brf_mesh_with_parser(
            path,
            mesh_name,
            Some(&sibling_cache),
            Some(&origin_cache),
            &parse_brf_file,
        )
    })
    .await
    .map_err(|e| format!("brf task panicked: {e}"))?
}

/// [`parse_brf_mesh`] without Tauri state: `cache` is the cross-call
/// sibling-material cache (`None` = parse siblings fresh, the pre-W7-8
/// behaviour). The origin file itself is parsed fresh, as before
/// lane W8-39; tests that want the origin cache call
/// [`parse_brf_mesh_with_parser`] with a local origin cache.
/// Tests call this directly with a local cache.
#[cfg(test)]
pub(crate) fn parse_brf_mesh_inner(
    path: String,
    mesh_name: String,
    cache: Option<&crate::state::BrfMaterialCache>,
) -> Result<BrfMeshDetailOut, String> {
    parse_brf_mesh_with_parser(path, mesh_name, cache, None, &parse_brf_file)
}

/// [`parse_brf_mesh`] with both cross-call caches and an injectable
/// origin parser (see [`parse_brf_summary_with_parser`] for the seam).
pub(crate) fn parse_brf_mesh_with_parser(
    path: String,
    mesh_name: String,
    cache: Option<&crate::state::BrfMaterialCache>,
    origin_cache: Option<&crate::state::BrfOriginCache>,
    parse_origin: &dyn Fn(&str) -> Result<(uw_studio::brf::BrfFile, u64), String>,
) -> Result<BrfMeshDetailOut, String> {
    let (parsed, _size) = load_brf_origin_with_parser(&path, origin_cache, parse_origin)?;
    let mesh = parsed.mesh(&mesh_name).ok_or_else(|| {
        let names: Vec<&str> = parsed.meshes.iter().map(|m| m.name.as_str()).collect();
        format!(
            "no mesh '{mesh_name}' in {path} (meshes in file: {})",
            if names.is_empty() {
                "<none>".to_string()
            } else {
                names.join(", ")
            }
        )
    })?;

    let mut warnings = Vec::new();
    if let Some(warning) = uw_studio::brf::mesh_flag_warning(mesh) {
        warnings.push(warning);
    }
    // Local material first; only when it is absent do we scan sibling .brf
    // files in the same folder (the usual Native layout — see
    // `resolve_brf_sibling_materials`). A missing material and a sibling
    // parse failure are warnings, never errors: the mesh itself is shown
    // either way.
    let texture_name = if mesh.material_name.is_empty() {
        None
    } else if let Some(mat) = parsed.material(&mesh.material_name) {
        Some(mat.diffuse_a.clone()).filter(|s| !s.is_empty())
    } else {
        let wanted: BTreeSet<String> = std::iter::once(mesh.material_name.clone()).collect();
        let resolution = resolve_brf_sibling_materials(Path::new(&path), &wanted, cache);
        warnings.extend(resolution.warnings.iter().cloned());
        match resolution.found.get(&mesh.material_name) {
            Some((mat, source)) => {
                warnings.push(brf_cross_file_material_warning(
                    &mesh.name,
                    &mesh.material_name,
                    source,
                ));
                Some(mat.diffuse_a.clone()).filter(|s| !s.is_empty())
            }
            None => {
                warnings.push(brf_missing_material_warning(
                    &mesh.name,
                    &mesh.material_name,
                    &resolution,
                ));
                None
            }
        }
    };
    let texture_path = texture_name
        .as_ref()
        .and_then(|name| resolve_brf_texture_path(Path::new(&path), name));
    if let Some(name) = &texture_name {
        if texture_path.is_none() {
            warnings.push(format!(
                "texture '{name}' not found next to the .brf (looked in \
                 ../Textures, Textures and the .brf folder itself)"
            ));
        }
    }

    // Expanded per-vertex buffers (base frame). `pos_idx` was range-checked
    // by the parser; the fallback keeps this total even on a logic slip.
    let mut positions = Vec::with_capacity(mesh.vertices.len() * 3);
    let mut normals = Vec::with_capacity(mesh.vertices.len() * 3);
    let mut uvs = Vec::with_capacity(mesh.vertices.len() * 2);
    let mut tangents = Vec::new();
    let mut handedness = Vec::new();
    let mut colors: Vec<u32> = Vec::with_capacity(mesh.vertices.len());
    let mut any_non_white = false;
    for v in &mesh.vertices {
        let p = mesh
            .positions
            .get(v.pos_idx.max(0) as usize)
            .copied()
            .unwrap_or([0.0; 3]);
        positions.extend_from_slice(&p);
        normals.extend_from_slice(&v.normal);
        // Raw UVs: v is NOT flipped (pending Phase-0 screenshot decision).
        uvs.extend_from_slice(&v.uv);
        colors.push(v.color);
        if v.color != 0xFFFF_FFFF {
            any_non_white = true;
        }
        if let Some((t, hand)) = v.tangent {
            tangents.extend_from_slice(&t);
            handedness.push(hand);
        }
    }
    let indices: Vec<u32> = mesh.triangles.iter().flatten().copied().collect();

    let file_name = Path::new(&path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    Ok(BrfMeshDetailOut {
        path: path.clone(),
        file_name,
        name: mesh.name.clone(),
        material_name: mesh.material_name.clone(),
        flags: mesh.flags,
        vertex_count: mesh.vertices.len(),
        triangle_count: mesh.triangles.len(),
        bbox: brf_bbox_out(&mesh.bbox()),
        positions: f32s_to_base64_le(&positions),
        normals: f32s_to_base64_le(&normals),
        uvs: f32s_to_base64_le(&uvs),
        indices: u32s_to_base64_le(&indices),
        colors: if any_non_white {
            Some(u32s_to_base64_le(&colors))
        } else {
            None
        },
        tangents: (!tangents.is_empty()).then(|| f32s_to_base64_le(&tangents)),
        tangent_handedness: (!handedness.is_empty()).then(|| {
            use base64::Engine as _;
            base64::engine::general_purpose::STANDARD.encode(&handedness)
        }),
        texture_name,
        texture_path: texture_path.map(|p| p.to_string_lossy().into_owned()),
        warnings,
    })
}


// ---------------------------------------------------------------------------
// S26: full 3D-viewer bridge over the lossless BRF document (S22 model)
// ---------------------------------------------------------------------------

/// Bound for the lossless-document cache (same policy as the old origin
/// cache in `state.rs`: 4 entries, 128 MiB of on-disk size, clear on
/// overflow, failures never cached).
const BRF_LOSSLESS_CACHE_MAX_ENTRIES: usize = 4;
const BRF_LOSSLESS_CACHE_MAX_TOTAL_BYTES: u64 = 128 * 1024 * 1024;

static BRF_LOSSLESS_CACHE: std::sync::LazyLock<
    std::sync::Mutex<BTreeMap<crate::state::BrfOriginCacheKey, Arc<uw_studio::brf_lossless::BrfDoc>>>,
> = std::sync::LazyLock::new(|| std::sync::Mutex::new(BTreeMap::new()));

/// Parse (or serve from the bounded cache) the lossless document at `path`.
/// A fresh stat builds the cache key; parse failures are never stored.
pub(crate) fn load_brf_lossless(path: &str) -> Result<Arc<uw_studio::brf_lossless::BrfDoc>, String> {
    let fingerprint = brf_origin_cache_key(Path::new(path));
    if let Some(key) = &fingerprint {
        if let Ok(entries) = BRF_LOSSLESS_CACHE.lock() {
            if let Some(hit) = entries.get(key) {
                return Ok(Arc::clone(hit));
            }
        }
    }
    let bytes = read_brf_bytes(path)?;
    let size = bytes.len() as u64;
    let doc = uw_studio::brf_lossless::parse_brf_lossless(&bytes)
        .map_err(|e| format!("{path}: {e}"))?;
    let doc = Arc::new(doc);
    if let Some(key) = fingerprint {
        if brf_origin_cache_key(Path::new(path)).as_ref() == Some(&key) {
            if let Ok(mut entries) = BRF_LOSSLESS_CACHE.lock() {
                entries.retain(|k, _| k.path != key.path);
                if size <= BRF_LOSSLESS_CACHE_MAX_TOTAL_BYTES {
                    let total: u64 = entries.keys().map(|k| k.size).sum();
                    if entries.len() >= BRF_LOSSLESS_CACHE_MAX_ENTRIES
                        || total + size > BRF_LOSSLESS_CACHE_MAX_TOTAL_BYTES
                    {
                        entries.clear();
                    }
                    entries.insert(key, Arc::clone(&doc));
                }
            }
        }
    }
    Ok(doc)
}

fn finite_or_zero(v: f32) -> f32 {
    if v.is_finite() {
        v
    } else {
        0.0
    }
}

fn vec3_out(v: [f32; 3]) -> [f32; 3] {
    [finite_or_zero(v[0]), finite_or_zero(v[1]), finite_or_zero(v[2])]
}

fn i32s_to_base64_le(values: &[i32]) -> String {
    use base64::Engine as _;
    let mut bytes = Vec::with_capacity(values.len() * 4);
    for v in values {
        bytes.extend_from_slice(&v.to_le_bytes());
    }
    base64::engine::general_purpose::STANDARD.encode(&bytes)
}

fn brf_slot_texture_path(brf_path: &Path, name: &str) -> Option<String> {
    if name.is_empty() || name.eq_ignore_ascii_case("none") {
        return None;
    }
    resolve_brf_texture_path(brf_path, name).map(|p| p.to_string_lossy().into_owned())
}

#[allow(clippy::too_many_arguments)]
fn brf_material_slot_out(
    brf_path: &Path,
    name: String,
    flags: u32,
    shader_name: String,
    diffuse_a: String,
    diffuse_b: String,
    bump: String,
    environ: String,
    specular: String,
    specular_coeff: f32,
    specular_color: [f32; 3],
) -> BrfMaterialSlotOut {
    let path_of = |slot: &str| brf_slot_texture_path(brf_path, slot);
    BrfMaterialSlotOut {
        diffuse_a_path: path_of(&diffuse_a),
        diffuse_b_path: path_of(&diffuse_b),
        bump_path: path_of(&bump),
        environ_path: path_of(&environ),
        specular_path: path_of(&specular),
        name,
        flags,
        shader_name,
        diffuse_a,
        diffuse_b,
        bump,
        environ,
        specular,
        specular_coeff: finite_or_zero(specular_coeff),
        specular_color: vec3_out(specular_color),
    }
}

/// Resolve the material (local section first, then sibling `.brf` files) for
/// the viewer: every texture slot plus its resolved `.dds` path. Returns the
/// material (if found) and any warnings (missing material / sibling errors).
fn resolve_brf_view_material(
    doc: &uw_studio::brf_lossless::BrfDoc,
    brf_path: &Path,
    material_name: &str,
    sibling_cache: Option<&crate::state::BrfMaterialCache>,
) -> (Option<BrfMaterialSlotOut>, Vec<String>) {
    use uw_studio::brf_lossless::SectionBody;
    use uw_studio::brf_model::decode_name;
    let mut warnings = Vec::new();
    if material_name.is_empty() {
        return (None, warnings);
    }
    let local = doc.sections.iter().find_map(|sec| match &sec.body {
        SectionBody::Material(mats) => mats
            .iter()
            .find(|m| decode_name(&m.name_raw) == material_name),
        _ => None,
    });
    if let Some(m) = local {
        let rgb = m.specular_rgb();
        let out = brf_material_slot_out(
            brf_path,
            material_name.to_string(),
            m.flags,
            decode_name(&m.shader_raw),
            decode_name(&m.diffuse_a_raw),
            decode_name(&m.diffuse_b_raw),
            decode_name(&m.bump_raw),
            decode_name(&m.environ_raw),
            decode_name(&m.specular_raw),
            m.coeff(),
            rgb,
        );
        return (Some(out), warnings);
    }
    let wanted: BTreeSet<String> = std::iter::once(material_name.to_string()).collect();
    let resolution = resolve_brf_sibling_materials(brf_path, &wanted, sibling_cache);
    warnings.extend(resolution.warnings.iter().cloned());
    match resolution.found.get(material_name) {
        Some((mat, source)) => {
            warnings.push(format!(
                "mesh material '{material_name}' is not in this file; resolved from sibling file '{}'",
                source
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| source.display().to_string())
            ));
            let out = brf_material_slot_out(
                brf_path,
                mat.name.clone(),
                mat.flags,
                mat.shader_name.clone(),
                mat.diffuse_a.clone(),
                mat.diffuse_b.clone(),
                mat.bump.clone(),
                mat.environ.clone(),
                mat.specular.clone(),
                mat.specular_coeff,
                mat.specular_color,
            );
            (Some(out), warnings)
        }
        None => {
            warnings.push(format!(
                "material '{material_name}' was not found in this file or in {} sibling .brf file(s) searched in '{}'",
                resolution.searched,
                resolution.dir.display()
            ));
            (None, warnings)
        }
    }
}

fn brf_skeletons_out(doc: &uw_studio::brf_lossless::BrfDoc) -> Vec<BrfSkeletonOut> {
    use uw_studio::brf_lossless::SectionBody;
    use uw_studio::brf_model::decode_name;
    let mut out = Vec::new();
    for sec in &doc.sections {
        if let SectionBody::Skeleton(skels) = &sec.body {
            for skel in skels {
                out.push(BrfSkeletonOut {
                    name: decode_name(&skel.name_raw),
                    bones: skel
                        .bones
                        .iter()
                        .map(|b| BrfBoneOut {
                            parent: b.parent,
                            name: decode_name(&b.name_raw),
                            translation: vec3_out(b.translation_f32()),
                            axis_x: vec3_out(b.axis_x_f32()),
                            axis_y: vec3_out(b.axis_y_f32()),
                            axis_z: vec3_out(b.axis_z_f32()),
                        })
                        .collect(),
                });
            }
        }
    }
    out
}

fn brf_animation_infos_out(doc: &uw_studio::brf_lossless::BrfDoc) -> Vec<BrfAnimationInfoOut> {
    use uw_studio::brf_lossless::SectionBody;
    use uw_studio::brf_model::decode_name;
    let mut out = Vec::new();
    for sec in &doc.sections {
        if let SectionBody::SkeletonAnim(anims) = &sec.body {
            for a in anims {
                let (rot, root) = a.key_counts();
                out.push(BrfAnimationInfoOut {
                    name: decode_name(&a.name_raw),
                    bone_tracks: a.bone_tracks.len(),
                    rotation_keys: rot,
                    root_keys: root,
                    min_frame: a.min_frame_index(),
                    max_frame: a.max_frame_index(),
                });
            }
        }
    }
    out
}

fn body_part_out(part: &uw_studio::brf_lossless::BodyPart) -> BrfBodyPartOut {
    use uw_studio::brf_lossless::BodyPart;
    let to_f32 = |v: [u32; 3]| -> [f32; 3] {
        vec3_out([
            f32::from_bits(v[0]),
            f32::from_bits(v[1]),
            f32::from_bits(v[2]),
        ])
    };
    match part {
        BodyPart::Composite(children) => BrfBodyPartOut::Composite {
            children: children.iter().map(body_part_out).collect(),
        },
        BodyPart::Sphere {
            radius_bits,
            center,
            flags,
        } => BrfBodyPartOut::Sphere {
            radius: finite_or_zero(f32::from_bits(*radius_bits)),
            center: to_f32(*center),
            flags: *flags,
        },
        BodyPart::Capsule {
            radius_bits,
            end_a,
            end_b,
            flags,
        } => BrfBodyPartOut::Capsule {
            radius: finite_or_zero(f32::from_bits(*radius_bits)),
            end_a: to_f32(*end_a),
            end_b: to_f32(*end_b),
            flags: *flags,
        },
        BodyPart::Face { vertices, flags } => BrfBodyPartOut::Face {
            vertices: vertices.iter().map(|v| to_f32(*v)).collect(),
            flags: *flags,
        },
        BodyPart::Manifold {
            vertices,
            polygons,
        } => BrfBodyPartOut::Manifold {
            vertices: vertices.iter().map(|v| to_f32(*v)).collect(),
            polygons: polygons.iter().map(|p| p.indices.clone()).collect(),
        },
    }
}

/// Core of `parse_brf_mesh_view` (no Tauri state; unit-testable).
pub(crate) fn parse_brf_mesh_view_inner(
    path: String,
    mesh_name: String,
    sibling_cache: Option<&crate::state::BrfMaterialCache>,
) -> Result<BrfMeshViewOut, String> {
    use uw_studio::brf_lossless::SectionBody;
    use uw_studio::brf_model::decode_name;
    let doc = load_brf_lossless(&path)?;
    let mesh = doc
        .sections
        .iter()
        .find_map(|sec| match &sec.body {
            SectionBody::Mesh(meshes) => {
                meshes.iter().find(|m| decode_name(&m.name_raw) == mesh_name)
            }
            _ => None,
        })
        .ok_or_else(|| {
            let names: Vec<String> = doc
                .sections
                .iter()
                .filter_map(|sec| match &sec.body {
                    SectionBody::Mesh(meshes) => Some(
                        meshes
                            .iter()
                            .map(|m| decode_name(&m.name_raw))
                            .collect::<Vec<_>>(),
                    ),
                    _ => None,
                })
                .flatten()
                .collect();
            format!(
                "no mesh '{mesh_name}' in {path} (meshes in file: {})",
                if names.is_empty() {
                    "<none>".to_string()
                } else {
                    names.join(", ")
                }
            )
        })?;

    let material_name = decode_name(&mesh.material_raw);
    let (material, mut warnings) =
        resolve_brf_view_material(&doc, Path::new(&path), &material_name, sibling_cache);

    let mut positions = Vec::with_capacity(mesh.vertices.len() * 3);
    let mut normals = Vec::with_capacity(mesh.vertices.len() * 3);
    let mut uvs = Vec::with_capacity(mesh.vertices.len() * 2);
    let mut tangents = Vec::new();
    let mut handedness = Vec::new();
    let mut colors: Vec<u32> = Vec::with_capacity(mesh.vertices.len());
    let mut pos_indices: Vec<i32> = Vec::with_capacity(mesh.vertices.len());
    let mut any_non_white = false;
    for v in &mesh.vertices {
        let p = if v.pos_idx >= 0 {
            mesh.position_f32(v.pos_idx as usize).unwrap_or([0.0; 3])
        } else {
            [0.0; 3]
        };
        positions.extend_from_slice(&vec3_out(p));
        normals.extend_from_slice(&vec3_out(v.normal_f32()));
        uvs.extend_from_slice(&v.uv_f32());
        colors.push(v.color);
        pos_indices.push(v.pos_idx);
        if v.color != 0xFFFF_FFFF {
            any_non_white = true;
        }
        if let Some((t, hand)) = v.tangent_f32() {
            tangents.extend_from_slice(&vec3_out(t));
            handedness.push(hand);
        }
    }
    let indices: Vec<u32> = mesh
        .triangles
        .iter()
        .flatten()
        .map(|&i| if i < 0 { 0 } else { i as u32 })
        .collect();
    let extra_frames: Vec<BrfExtraFrameOut> = mesh
        .extra_frames
        .iter()
        .map(|f| {
            let pos: Vec<f32> = f
                .positions
                .iter()
                .flat_map(|v| vec3_out(vec3_raw(*v)))
                .collect();
            let nrm: Vec<f32> = f
                .normals
                .iter()
                .flat_map(|v| vec3_out(vec3_raw(*v)))
                .collect();
            BrfExtraFrameOut {
                time: f.time,
                position_count: f.positions.len(),
                normal_count: f.normals.len(),
                positions: f32s_to_base64_le(&pos),
                normals: f32s_to_base64_le(&nrm),
            }
        })
        .collect();
    let skin_groups: Vec<BrfSkinGroupOut> = mesh
        .bone_groups
        .iter()
        .map(|g| {
            let verts: Vec<i32> = g.entries.iter().map(|e| e.vertex_idx).collect();
            let weights: Vec<f32> = g
                .entries
                .iter()
                .map(|e| finite_or_zero(f32::from_bits(e.weight_bits)))
                .collect();
            BrfSkinGroupOut {
                bone_id: g.bone_id,
                vertex_indices: i32s_to_base64_le(&verts),
                weights: f32s_to_base64_le(&weights),
            }
        })
        .collect();

    let texture_name = material
        .as_ref()
        .map(|m| m.diffuse_a.clone())
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("none"));
    let texture_path = texture_name
        .as_ref()
        .and_then(|name| resolve_brf_texture_path(Path::new(&path), name))
        .map(|p| p.to_string_lossy().into_owned());
    if material.is_some() && texture_name.is_none() {
        warnings.push(format!(
            "mesh '{}' material '{material_name}' has no diffuse texture",
            decode_name(&mesh.name_raw)
        ));
    }
    if let Some(name) = &texture_name {
        if texture_path.is_none() {
            warnings.push(format!(
                "texture '{name}' not found next to the .brf (looked in ../Textures, Textures and the .brf folder itself)"
            ));
        }
    }
    let bbox = mesh.bbox().map(|b| BrfBboxOut {
        min: b.min,
        max: b.max,
    });
    let file_name = Path::new(&path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let detail = BrfMeshDetailOut {
        path: path.clone(),
        file_name,
        name: decode_name(&mesh.name_raw),
        material_name,
        flags: mesh.flags,
        vertex_count: mesh.vertices.len(),
        triangle_count: mesh.triangles.len(),
        bbox,
        positions: f32s_to_base64_le(&positions),
        normals: f32s_to_base64_le(&normals),
        uvs: f32s_to_base64_le(&uvs),
        indices: u32s_to_base64_le(&indices),
        colors: if any_non_white {
            Some(u32s_to_base64_le(&colors))
        } else {
            None
        },
        tangents: (!tangents.is_empty()).then(|| f32s_to_base64_le(&tangents)),
        tangent_handedness: (!handedness.is_empty()).then(|| {
            use base64::Engine as _;
            base64::engine::general_purpose::STANDARD.encode(&handedness)
        }),
        texture_name,
        texture_path,
        warnings,
    };
    Ok(BrfMeshViewOut {
        detail,
        pos_indices: i32s_to_base64_le(&pos_indices),
        extra_frames,
        skin_groups,
        skeletons: brf_skeletons_out(&doc),
        animations: brf_animation_infos_out(&doc),
        material,
    })
}

fn vec3_raw(v: [u32; 3]) -> [f32; 3] {
    [
        f32::from_bits(v[0]),
        f32::from_bits(v[1]),
        f32::from_bits(v[2]),
    ]
}

#[tauri::command]
pub(crate) async fn parse_brf_mesh_view(
    path: String,
    mesh_name: String,
    state: State<'_, AppState>,
) -> Result<BrfMeshViewOut, String> {
    let sibling_cache = state.brf_sibling_materials.clone();
    tauri::async_runtime::spawn_blocking(move || {
        parse_brf_mesh_view_inner(path, mesh_name, Some(&sibling_cache))
    })
    .await
    .map_err(|e| format!("brf task panicked: {e}"))?
}

/// Core of `parse_brf_animation` (one skeleton animation with all raw keys).
pub(crate) fn parse_brf_animation_inner(
    path: String,
    animation_name: String,
) -> Result<BrfAnimationOut, String> {
    use uw_studio::brf_lossless::SectionBody;
    use uw_studio::brf_model::decode_name;
    let doc = load_brf_lossless(&path)?;
    let anim = doc
        .sections
        .iter()
        .find_map(|sec| match &sec.body {
            SectionBody::SkeletonAnim(anims) => anims
                .iter()
                .find(|a| decode_name(&a.name_raw) == animation_name),
            _ => None,
        })
        .ok_or_else(|| {
            let names: Vec<String> = doc
                .sections
                .iter()
                .filter_map(|sec| match &sec.body {
                    SectionBody::SkeletonAnim(anims) => Some(
                        anims
                            .iter()
                            .map(|a| decode_name(&a.name_raw))
                            .collect::<Vec<_>>(),
                    ),
                    _ => None,
                })
                .flatten()
                .collect();
            format!(
                "no animation '{animation_name}' in {path} (animations in file: {})",
                if names.is_empty() {
                    "<none>".to_string()
                } else {
                    names.join(", ")
                }
            )
        })?;
    Ok(BrfAnimationOut {
        name: decode_name(&anim.name_raw),
        bone_tracks: anim
            .bone_tracks
            .iter()
            .map(|track| {
                track
                    .iter()
                    .map(|k| {
                        let q = k.quaternion_f32();
                        BrfRotKeyOut {
                            frame: k.frame_index,
                            quaternion: [
                                finite_or_zero(q[0]),
                                finite_or_zero(q[1]),
                                finite_or_zero(q[2]),
                                finite_or_zero(q[3]),
                            ],
                        }
                    })
                    .collect()
            })
            .collect(),
        root_translation: anim
            .root_translation
            .iter()
            .map(|k| BrfTransKeyOut {
                frame: k.frame_index,
                translation: vec3_out(k.translation_f32()),
            })
            .collect(),
    })
}

#[tauri::command]
pub(crate) async fn parse_brf_animation(
    path: String,
    animation_name: String,
) -> Result<BrfAnimationOut, String> {
    tauri::async_runtime::spawn_blocking(move || {
        parse_brf_animation_inner(path, animation_name)
    })
    .await
    .map_err(|e| format!("brf task panicked: {e}"))?
}

/// Core of `parse_brf_bodies` (collision geometry for X-ray overlay).
pub(crate) fn parse_brf_bodies_inner(path: String) -> Result<Vec<BrfBodyOut>, String> {
    use uw_studio::brf_lossless::SectionBody;
    use uw_studio::brf_model::decode_name;
    let doc = load_brf_lossless(&path)?;
    let mut out = Vec::new();
    for sec in &doc.sections {
        if let SectionBody::Body(bodies) = &sec.body {
            for b in bodies {
                out.push(BrfBodyOut {
                    name: decode_name(&b.name_raw),
                    part_count: b.root.part_count(),
                    polygon_count: b.root.polygon_count(),
                    bbox: b.bbox().map(|bb| BrfBboxOut {
                        min: bb.min,
                        max: bb.max,
                    }),
                    root: body_part_out(&b.root),
                });
            }
        }
    }
    Ok(out)
}

#[tauri::command]
pub(crate) async fn parse_brf_bodies(path: String) -> Result<Vec<BrfBodyOut>, String> {
    tauri::async_runtime::spawn_blocking(move || parse_brf_bodies_inner(path))
        .await
        .map_err(|e| format!("brf task panicked: {e}"))?
}

#[cfg(test)]
mod brf_sibling_material_tests {
    use super::{
        load_brf_origin_with_parser, parse_brf_mesh_inner, parse_brf_mesh_with_parser,
        parse_brf_summary_inner, parse_brf_summary_with_parser,
        resolve_brf_sibling_materials_with_parser, sibling_brf_files,
    };
    use crate::state::{BrfMaterialCache, BrfOriginCache};
    use std::collections::BTreeSet;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::path::PathBuf;

    // -- tiny own-written BRF builders (layout per docs/bilgi/brf-formati.md;
    //    same shape as the lib.rs end-to-end fixture, split across files) --

    fn tag(b: &mut Vec<u8>, s: &str) {
        b.extend_from_slice(&(s.len() as u32).to_le_bytes());
        b.extend_from_slice(s.as_bytes());
    }
    fn u32w(b: &mut Vec<u8>, v: u32) {
        b.extend_from_slice(&v.to_le_bytes());
    }
    fn i32w(b: &mut Vec<u8>, v: i32) {
        b.extend_from_slice(&v.to_le_bytes());
    }
    fn f32w(b: &mut Vec<u8>, v: f32) {
        b.extend_from_slice(&v.to_le_bytes());
    }

    fn material_section(b: &mut Vec<u8>, name: &str, diffuse_a: &str) {
        tag(b, "material");
        u32w(b, 1);
        tag(b, name);
        u32w(b, 0);
        tag(b, "uw_test_shader");
        tag(b, diffuse_a);
        tag(b, "");
        tag(b, "");
        tag(b, "");
        tag(b, "");
        f32w(b, 1.0);
        f32w(b, 0.0);
        f32w(b, 0.0);
        f32w(b, 0.0);
    }

    /// Mesh-only file: one triangle named `uw_cross_tri` referencing
    /// `material`, optionally also carrying one local material section.
    fn mesh_brf(material: &str, local: Option<(&str, &str)>) -> Vec<u8> {
        let mut b = Vec::new();
        tag(&mut b, "rfver");
        u32w(&mut b, 1);
        if let Some((lname, diffuse)) = local {
            material_section(&mut b, lname, diffuse);
        }
        tag(&mut b, "mesh");
        u32w(&mut b, 1);
        tag(&mut b, "uw_cross_tri");
        u32w(&mut b, 0x2_0000); // standard base 0 + Warband layout bit
        tag(&mut b, material);
        u32w(&mut b, 3);
        for p in [[0.0f32, 0.0, 0.0], [2.0, 0.0, 0.0], [0.0, 3.0, 0.0]] {
            for c in p {
                f32w(&mut b, c);
            }
        }
        u32w(&mut b, 0); // bone groups
        u32w(&mut b, 0); // extra frames
        u32w(&mut b, 3); // vertices
        for (i, uv) in [(0.0f32, 0.0f32), (1.0, 0.0), (0.0, 1.0)].iter().enumerate() {
            i32w(&mut b, i as i32); // pos_idx
            u32w(&mut b, 0xFFFF_FFFF); // color
            for c in [0.0f32, 0.0, 1.0] {
                f32w(&mut b, c);
            }
            f32w(&mut b, uv.0);
            f32w(&mut b, uv.1);
        }
        i32w(&mut b, 1);
        for i in [0i32, 1, 2] {
            i32w(&mut b, i);
        }
        tag(&mut b, "end");
        b
    }

    /// Materials-only sibling file (`materials.brf`-style).
    fn materials_brf(material: &str, diffuse_a: &str) -> Vec<u8> {
        let mut b = Vec::new();
        tag(&mut b, "rfver");
        u32w(&mut b, 1);
        material_section(&mut b, material, diffuse_a);
        tag(&mut b, "end");
        b
    }

    /// `<root>/Resource` (the .brf folder) + `<root>/Textures` (the first
    /// texture-probe location, `../Textures` from the .brf folder).
    fn layout(tagname: &str) -> (PathBuf, PathBuf, PathBuf) {
        let root = std::env::temp_dir().join(format!(
            "uw_studio_brf_sibling_{}_{}",
            std::process::id(),
            tagname
        ));
        let _ = std::fs::remove_dir_all(&root);
        let resource = root.join("Resource");
        let textures = root.join("Textures");
        std::fs::create_dir_all(&resource).expect("resource dir");
        std::fs::create_dir_all(&textures).expect("textures dir");
        (root, resource, textures)
    }

    #[test]
    fn cross_file_material_resolves_texture_and_warns_with_source_file() {
        let (root, resource, textures) = layout("cross_detail");
        std::fs::write(
            textures.join("uw_cross_diffuse.dds"),
            b"DDS ",
        )
        .expect("texture");
        // Also a local material, proving the local one is untouched and the
        // cross-file one is appended after it in the summary.
        std::fs::write(
            resource.join("meshes.brf"),
            mesh_brf("uw_cross_mat", Some(("uw_local_mat", "uw_local_diffuse"))),
        )
        .expect("mesh file");
        std::fs::write(
            resource.join("materials.brf"),
            materials_brf("uw_cross_mat", "uw_cross_diffuse"),
        )
        .expect("materials file");
        let path = resource
            .join("meshes.brf")
            .to_string_lossy()
            .into_owned();

        let detail = parse_brf_mesh_inner(path.clone(), "uw_cross_tri".to_string(), None)
            .expect("mesh detail must succeed via the sibling material");
        assert_eq!(detail.material_name, "uw_cross_mat");
        assert_eq!(detail.texture_name.as_deref(), Some("uw_cross_diffuse"));
        let tex = detail.texture_path.expect("texture path resolves");
        assert!(
            tex.replace('\\', "/").ends_with("Textures/uw_cross_diffuse.dds"),
            "got {tex}"
        );
        assert!(
            detail
                .warnings
                .iter()
                .any(|w| w.contains("materials.brf") && w.contains("uw_cross_mat")),
            "cross-file warning naming the source file expected: {:?}",
            detail.warnings
        );
        assert!(
            !detail.warnings.iter().any(|w| w.contains("was not found")),
            "found material must not warn as missing: {:?}",
            detail.warnings
        );

        let summary = parse_brf_summary_inner(path, None).expect("summary");
        assert_eq!(summary.materials.len(), 2, "{:?}", summary.warnings);
        assert_eq!(summary.materials[0].name, "uw_local_mat");
        assert_eq!(summary.materials[0].diffuse_a, "uw_local_diffuse");
        assert_eq!(summary.materials[1].name, "uw_cross_mat");
        assert_eq!(summary.materials[1].diffuse_a, "uw_cross_diffuse");
        assert!(
            summary
                .warnings
                .iter()
                .any(|w| w.contains("materials.brf")),
            "{:?}",
            summary.warnings
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn missing_material_is_a_warning_not_an_error() {
        let (root, resource, _textures) = layout("missing_mat");
        std::fs::write(
            resource.join("meshes.brf"),
            mesh_brf("uw_absent_mat", None),
        )
        .expect("mesh file");
        // A sibling exists but does not carry the wanted material.
        std::fs::write(
            resource.join("materials.brf"),
            materials_brf("uw_other_mat", "uw_other_diffuse"),
        )
        .expect("materials file");
        let path = resource
            .join("meshes.brf")
            .to_string_lossy()
            .into_owned();

        let detail = parse_brf_mesh_inner(path.clone(), "uw_cross_tri".to_string(), None)
            .expect("missing material must not fail the mesh command");
        assert_eq!(detail.material_name, "uw_absent_mat");
        assert!(detail.texture_name.is_none(), "{:?}", detail.texture_name);
        assert!(detail.texture_path.is_none(), "{:?}", detail.texture_path);
        assert!(
            detail.warnings.iter().any(|w| w.contains("uw_absent_mat")
                && w.contains("sibling")),
            "missing-material warning expected: {:?}",
            detail.warnings
        );

        let summary = parse_brf_summary_inner(path, None).expect("summary must succeed");
        assert!(
            summary.materials.is_empty(),
            "no material may be invented: {:?}",
            summary.materials.iter().map(|m| &m.name).collect::<Vec<_>>()
        );
        assert!(
            summary
                .warnings
                .iter()
                .any(|w| w.contains("uw_absent_mat")),
            "{:?}",
            summary.warnings
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn bad_sibling_is_skipped_with_a_warning_and_scan_continues() {
        let (root, resource, textures) = layout("bad_sibling");
        std::fs::write(textures.join("uw_cross_diffuse.dds"), b"DDS ").expect("texture");
        std::fs::write(
            resource.join("meshes.brf"),
            mesh_brf("uw_cross_mat", None),
        )
        .expect("mesh file");
        // Garbage bytes: the first rgltag length runs past EOF -> parse error.
        // The name sorts in the material tier before `materials.brf`, so the
        // scan meets (and survives) it before reaching the good file.
        std::fs::write(resource.join("material_bad.brf"), b"not a brf at all")
            .expect("bad sibling");
        std::fs::write(
            resource.join("materials.brf"),
            materials_brf("uw_cross_mat", "uw_cross_diffuse"),
        )
        .expect("materials file");
        let mesh_path = resource.join("meshes.brf");

        // Scan order: material-tier first (alphabetical), origin excluded.
        let siblings = sibling_brf_files(&mesh_path);
        let names: Vec<String> = siblings
            .iter()
            .map(|p| {
                p.file_name()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        assert_eq!(
            names,
            ["material_bad.brf", "materials.brf"],
            "origin excluded, material tier first: {names:?}"
        );

        let detail = parse_brf_mesh_inner(
            mesh_path.to_string_lossy().into_owned(),
            "uw_cross_tri".to_string(),
            None,
        )
        .expect("bad sibling must not fail the mesh command");
        assert_eq!(detail.texture_name.as_deref(), Some("uw_cross_diffuse"));
        assert!(detail.texture_path.is_some(), "{:?}", detail.warnings);
        assert!(
            detail
                .warnings
                .iter()
                .any(|w| w.contains("material_bad.brf") && w.contains("skipped")),
            "parse-failure warning expected: {:?}",
            detail.warnings
        );
        assert!(
            detail
                .warnings
                .iter()
                .any(|w| w.contains("materials.brf")),
            "cross-file source warning expected: {:?}",
            detail.warnings
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn single_file_summary_and_detail_are_unchanged() {
        // Bench sanity: material present in the same file, no other .brf in
        // the folder -> no sibling scan, no new warnings, same payload.
        let (root, resource, textures) = layout("single_file");
        std::fs::write(textures.join("uw_local_diffuse.dds"), b"DDS ").expect("texture");
        std::fs::write(
            resource.join("only.brf"),
            mesh_brf("uw_local_mat", Some(("uw_local_mat", "uw_local_diffuse"))),
        )
        .expect("mesh file");
        let path = resource.join("only.brf").to_string_lossy().into_owned();

        let summary = parse_brf_summary_inner(path.clone(), None).expect("summary");
        assert_eq!(summary.materials.len(), 1);
        assert_eq!(summary.materials[0].name, "uw_local_mat");
        assert_eq!(summary.materials[0].diffuse_a, "uw_local_diffuse");
        assert_eq!(summary.meshes.len(), 1);
        assert!(
            summary.warnings.is_empty(),
            "single-file fixture must stay warning-free: {:?}",
            summary.warnings
        );

        let detail = parse_brf_mesh_inner(path, "uw_cross_tri".to_string(), None).expect("detail");
        assert_eq!(detail.texture_name.as_deref(), Some("uw_local_diffuse"));
        assert!(detail.texture_path.is_some());
        assert!(
            detail.warnings.is_empty(),
            "single-file fixture must stay warning-free: {:?}",
            detail.warnings
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn summary_mesh_texture_fields_match_detail_resolution() {
        // Lane W9-23 (W8-21 K4): summary meshes carry the same
        // texture_name/texture_path detail resolves, so the panel can
        // badge a missing texture before detail loads. Three cases:
        // local material + present file, sibling material + absent
        // file (name present, path null), and unknown material (both
        // null) — with the JSON shape checked in each.
        // Local material, texture present in ../Textures.
        let (root, resource, textures) = layout("summary_tex_local");
        std::fs::write(textures.join("uw_local_diffuse.dds"), b"DDS ").expect("texture");
        std::fs::write(
            resource.join("only.brf"),
            mesh_brf("uw_local_mat", Some(("uw_local_mat", "uw_local_diffuse"))),
        )
        .expect("mesh file");
        let path = resource.join("only.brf").to_string_lossy().into_owned();
        let summary = parse_brf_summary_inner(path.clone(), None).expect("summary");
        assert_eq!(summary.meshes.len(), 1);
        assert_eq!(
            summary.meshes[0].texture_name.as_deref(),
            Some("uw_local_diffuse")
        );
        let tex_path = summary.meshes[0]
            .texture_path
            .clone()
            .expect("summary texture path resolves");
        assert!(
            tex_path.replace('\\', "/").ends_with("Textures/uw_local_diffuse.dds"),
            "got {tex_path}"
        );
        let detail = parse_brf_mesh_inner(path, "uw_cross_tri".to_string(), None).expect("detail");
        assert_eq!(detail.texture_name, summary.meshes[0].texture_name);
        assert_eq!(detail.texture_path, summary.meshes[0].texture_path);
        let value = serde_json::to_value(&summary).expect("summary serializes");
        let mesh_json = &value["meshes"][0];
        assert_eq!(
            mesh_json.get("textureName").expect("textureName key present"),
            &serde_json::json!("uw_local_diffuse")
        );
        assert_eq!(
            mesh_json.get("texturePath").expect("texturePath key present"),
            &serde_json::json!(tex_path)
        );
        let _ = std::fs::remove_dir_all(&root);

        // Sibling-resolved material, texture file absent: name without a
        // path — the pre-detail missing-texture badge case.
        let (root, resource, _textures) = layout("summary_tex_sibling_missing_file");
        std::fs::write(
            resource.join("meshes.brf"),
            mesh_brf("uw_cross_mat", None),
        )
        .expect("mesh file");
        std::fs::write(
            resource.join("materials.brf"),
            materials_brf("uw_cross_mat", "uw_cross_diffuse"),
        )
        .expect("materials file");
        let path = resource.join("meshes.brf").to_string_lossy().into_owned();
        let summary = parse_brf_summary_inner(path.clone(), None).expect("summary");
        assert_eq!(
            summary.meshes[0].texture_name.as_deref(),
            Some("uw_cross_diffuse"),
            "sibling diffuse_a reaches the summary mesh: {:?}",
            summary.warnings
        );
        assert!(summary.meshes[0].texture_path.is_none());
        let detail = parse_brf_mesh_inner(path, "uw_cross_tri".to_string(), None).expect("detail");
        assert_eq!(detail.texture_name, summary.meshes[0].texture_name);
        assert_eq!(detail.texture_path, summary.meshes[0].texture_path);
        let value = serde_json::to_value(&summary).expect("summary serializes");
        let mesh_json = &value["meshes"][0];
        assert_eq!(
            mesh_json.get("textureName").expect("textureName key present"),
            &serde_json::json!("uw_cross_diffuse")
        );
        assert!(
            mesh_json
                .get("texturePath")
                .expect("texturePath key present")
                .is_null(),
            "absent texture file must serialize as texturePath null: {mesh_json}"
        );
        let _ = std::fs::remove_dir_all(&root);

        // Unknown material: both fields null, keys still present.
        let (root, resource, _textures) = layout("summary_tex_missing_mat");
        std::fs::write(
            resource.join("meshes.brf"),
            mesh_brf("uw_absent_mat", None),
        )
        .expect("mesh file");
        std::fs::write(
            resource.join("materials.brf"),
            materials_brf("uw_other_mat", "uw_other_diffuse"),
        )
        .expect("materials file");
        let path = resource.join("meshes.brf").to_string_lossy().into_owned();
        let summary = parse_brf_summary_inner(path, None).expect("summary");
        assert!(summary.meshes[0].texture_name.is_none());
        assert!(summary.meshes[0].texture_path.is_none());
        let value = serde_json::to_value(&summary).expect("summary serializes");
        let mesh_json = &value["meshes"][0];
        for key in ["textureName", "texturePath"] {
            assert!(
                mesh_json.get(key).expect("key present").is_null(),
                "{key} must be null for an unknown material: {mesh_json}"
            );
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    // -- Cross-call cache (lane W7-8) -------------------------------------
    //
    // Hit observability: std cannot set a file's mtime (no filetime
    // crate), so a "corrupt the file but keep its fingerprint" test is
    // impossible through the filesystem alone. Instead the tests below
    // resolve through a counting delegate around the real parser: a
    // cache hit is proven by the parser NOT being called again, against
    // real files with real stats. Invalidation is proven with a size
    // change, which changes the key regardless of mtime granularity.

    /// Materials-only sibling carrying two materials (two sections).
    fn materials_brf_two(a: &str, a_diffuse: &str, b: &str, b_diffuse: &str) -> Vec<u8> {
        let mut out = Vec::new();
        tag(&mut out, "rfver");
        u32w(&mut out, 1);
        material_section(&mut out, a, a_diffuse);
        material_section(&mut out, b, b_diffuse);
        tag(&mut out, "end");
        out
    }

    #[test]
    fn cache_hit_avoids_reparse_and_serves_a_second_material_from_the_same_sibling() {
        let (root, resource, _textures) = layout("cache_hit");
        let mesh_path = resource.join("meshes.brf");
        std::fs::write(&mesh_path, mesh_brf("uw_cache_a", None)).expect("mesh file");
        std::fs::write(
            resource.join("materials.brf"),
            materials_brf_two("uw_cache_a", "uw_diff_a", "uw_cache_b", "uw_diff_b"),
        )
        .expect("materials file");

        let parses = AtomicUsize::new(0);
        let counting = |p: &str| {
            parses.fetch_add(1, Ordering::SeqCst);
            super::parse_brf_sibling_materials(p)
        };
        let cache = BrfMaterialCache::new();
        let wanted = |n: &str| BTreeSet::from([n.to_string()]);

        let first = resolve_brf_sibling_materials_with_parser(
            &mesh_path,
            &wanted("uw_cache_a"),
            Some(&cache),
            &counting,
        );
        assert_eq!(parses.load(Ordering::SeqCst), 1, "first call parses the sibling");
        assert_eq!(first.found["uw_cache_a"].0.diffuse_a, "uw_diff_a");
        assert_eq!(first.searched, 1);

        // Second material, same sibling file, fingerprint unchanged: the
        // cached materials of the whole file serve it with no re-parse.
        let second = resolve_brf_sibling_materials_with_parser(
            &mesh_path,
            &wanted("uw_cache_b"),
            Some(&cache),
            &counting,
        );
        assert_eq!(
            parses.load(Ordering::SeqCst),
            1,
            "cache hit must not re-parse the sibling"
        );
        assert_eq!(second.found["uw_cache_b"].0.diffuse_a, "uw_diff_b");
        assert_eq!(second.searched, 1, "a hit still counts as searched (cap/warnings unchanged)");
        assert!(second.warnings.is_empty(), "{:?}", second.warnings);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn size_change_invalidates_the_cache_entry_and_reparses() {
        let (root, resource, _textures) = layout("cache_invalidate");
        let mesh_path = resource.join("meshes.brf");
        std::fs::write(&mesh_path, mesh_brf("uw_cache_mat", None)).expect("mesh file");
        let materials_path = resource.join("materials.brf");
        std::fs::write(&materials_path, materials_brf("uw_cache_mat", "uw_old_diffuse"))
            .expect("materials v1");

        let parses = AtomicUsize::new(0);
        let counting = |p: &str| {
            parses.fetch_add(1, Ordering::SeqCst);
            super::parse_brf_sibling_materials(p)
        };
        let cache = BrfMaterialCache::new();
        let wanted = BTreeSet::from(["uw_cache_mat".to_string()]);

        let first = resolve_brf_sibling_materials_with_parser(
            &mesh_path,
            &wanted,
            Some(&cache),
            &counting,
        );
        assert_eq!(first.found["uw_cache_mat"].0.diffuse_a, "uw_old_diffuse");
        assert_eq!(parses.load(Ordering::SeqCst), 1);

        // Same material name, longer diffuse name -> the file's size (and
        // almost certainly mtime) changed, so the old key must miss.
        std::fs::write(
            &materials_path,
            materials_brf("uw_cache_mat", "uw_new_diffuse_much_longer"),
        )
        .expect("materials v2");
        let second = resolve_brf_sibling_materials_with_parser(
            &mesh_path,
            &wanted,
            Some(&cache),
            &counting,
        );
        assert_eq!(parses.load(Ordering::SeqCst), 2, "changed file must be re-parsed");
        assert_eq!(
            second.found["uw_cache_mat"].0.diffuse_a,
            "uw_new_diffuse_much_longer",
            "stale cached material must not be served"
        );

        // And the new fingerprint is the cached one now.
        let third = resolve_brf_sibling_materials_with_parser(
            &mesh_path,
            &wanted,
            Some(&cache),
            &counting,
        );
        assert_eq!(parses.load(Ordering::SeqCst), 2, "new entry must hit");
        assert_eq!(third.found["uw_cache_mat"].0.diffuse_a, "uw_new_diffuse_much_longer");
        assert_eq!(cache.len(), 1, "stale entry replaced, not accumulated");

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn parse_failures_are_never_cached() {
        let (root, resource, _textures) = layout("cache_failure");
        let mesh_path = resource.join("meshes.brf");
        std::fs::write(&mesh_path, mesh_brf("uw_cache_mat", None)).expect("mesh file");
        let materials_path = resource.join("materials.brf");
        std::fs::write(&materials_path, b"not a brf at all").expect("bad sibling");

        let parses = AtomicUsize::new(0);
        let counting = |p: &str| {
            parses.fetch_add(1, Ordering::SeqCst);
            super::parse_brf_sibling_materials(p)
        };
        let cache = BrfMaterialCache::new();
        let wanted = BTreeSet::from(["uw_cache_mat".to_string()]);

        for call in 1..=2 {
            let res = resolve_brf_sibling_materials_with_parser(
                &mesh_path,
                &wanted,
                Some(&cache),
                &counting,
            );
            assert!(res.found.is_empty(), "call {call}: nothing found in a bad file");
            assert_eq!(
                parses.load(Ordering::SeqCst),
                call,
                "call {call}: a failure must be retried, never served from a negative cache entry"
            );
            assert!(
                res.warnings
                    .iter()
                    .any(|w| w.contains("materials.brf") && w.contains("skipped")),
                "call {call}: failure warning must repeat identically: {:?}",
                res.warnings
            );
        }
        assert_eq!(cache.len(), 0, "failures leave no cache entry");

        // Fixing the file is picked up on the very next call.
        std::fs::write(&materials_path, materials_brf("uw_cache_mat", "uw_fixed_diffuse"))
            .expect("fixed sibling");
        let res = resolve_brf_sibling_materials_with_parser(
            &mesh_path,
            &wanted,
            Some(&cache),
            &counting,
        );
        assert_eq!(res.found["uw_cache_mat"].0.diffuse_a, "uw_fixed_diffuse");
        assert_eq!(parses.load(Ordering::SeqCst), 3);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn summary_and_detail_share_one_cache_across_calls() {
        let (root, resource, textures) = layout("cache_commands");
        std::fs::write(textures.join("uw_cross_diffuse.dds"), b"DDS ").expect("texture");
        std::fs::write(resource.join("meshes.brf"), mesh_brf("uw_cross_mat", None))
            .expect("mesh file");
        std::fs::write(
            resource.join("materials.brf"),
            materials_brf("uw_cross_mat", "uw_cross_diffuse"),
        )
        .expect("materials file");
        let path = resource.join("meshes.brf").to_string_lossy().into_owned();

        // One local cache standing in for AppState's: summary first (as
        // the panel does on open), then a mesh detail, then summary again.
        let cache = BrfMaterialCache::new();
        let summary = parse_brf_summary_inner(path.clone(), Some(&cache)).expect("summary");
        assert_eq!(summary.materials.len(), 1);
        assert_eq!(summary.materials[0].diffuse_a, "uw_cross_diffuse");
        assert_eq!(cache.len(), 1, "the parsed sibling is cached for later calls");

        let detail = parse_brf_mesh_inner(path.clone(), "uw_cross_tri".to_string(), Some(&cache))
            .expect("detail via cached sibling");
        assert_eq!(detail.texture_name.as_deref(), Some("uw_cross_diffuse"));
        assert!(detail.texture_path.is_some(), "{:?}", detail.warnings);
        assert!(
            detail.warnings.iter().any(|w| w.contains("materials.brf")),
            "cross-file source warning unchanged on a cache hit: {:?}",
            detail.warnings
        );
        assert!(
            !detail.warnings.iter().any(|w| w.contains("skipped")),
            "no parse-failure warning may appear on a hit: {:?}",
            detail.warnings
        );

        let summary2 = parse_brf_summary_inner(path, Some(&cache)).expect("summary again");
        let names = |s: &super::BrfSummaryOut| {
            s.materials
                .iter()
                .map(|m| (m.name.clone(), m.diffuse_a.clone()))
                .collect::<Vec<_>>()
        };
        assert_eq!(names(&summary2), names(&summary));
        assert_eq!(summary2.warnings, summary.warnings);

        let _ = std::fs::remove_dir_all(&root);
    }

    // -- Origin-file cache (lane W8-39) ------------------------------------
    //
    // Same observability trick as the sibling cache tests above: a
    // counting delegate around the real parser, so a hit is proven by
    // the parser NOT being called again, against real files with real
    // stats. Invalidation is proven with a size change.

    #[test]
    fn origin_cache_is_shared_by_summary_and_detail_with_one_parse() {
        let (root, resource, textures) = layout("origin_hit");
        std::fs::write(textures.join("uw_local_diffuse.dds"), b"DDS ").expect("texture");
        // Local material: no sibling scan, so the counting parser sees
        // origin parses only.
        let origin_path = resource.join("only.brf");
        std::fs::write(
            &origin_path,
            mesh_brf("uw_local_mat", Some(("uw_local_mat", "uw_local_diffuse"))),
        )
        .expect("origin file");
        let path = origin_path.to_string_lossy().into_owned();

        let parses = AtomicUsize::new(0);
        let counting = |p: &str| {
            parses.fetch_add(1, Ordering::SeqCst);
            super::parse_brf_file(p)
        };
        let origin_cache = BrfOriginCache::new();

        let summary = parse_brf_summary_with_parser(path.clone(), None, Some(&origin_cache), &counting)
            .expect("summary");
        assert_eq!(parses.load(Ordering::SeqCst), 1, "first call parses the origin");
        assert_eq!(summary.materials[0].diffuse_a, "uw_local_diffuse");
        assert_eq!(summary.meshes.len(), 1);

        let detail = parse_brf_mesh_with_parser(
            path.clone(),
            "uw_cross_tri".to_string(),
            None,
            Some(&origin_cache),
            &counting,
        )
        .expect("detail");
        assert_eq!(
            parses.load(Ordering::SeqCst),
            1,
            "mesh detail must reuse the summary's origin parse"
        );
        assert_eq!(detail.texture_name.as_deref(), Some("uw_local_diffuse"));
        assert!(detail.texture_path.is_some(), "{:?}", detail.warnings);

        let summary2 =
            parse_brf_summary_with_parser(path, None, Some(&origin_cache), &counting)
                .expect("summary again");
        assert_eq!(parses.load(Ordering::SeqCst), 1, "repeat summary must hit the cache");
        assert_eq!(summary2.size_bytes, summary.size_bytes);
        assert_eq!(summary2.warnings, summary.warnings);
        assert_eq!(
            summary2
                .materials
                .iter()
                .map(|m| (m.name.clone(), m.diffuse_a.clone()))
                .collect::<Vec<_>>(),
            summary
                .materials
                .iter()
                .map(|m| (m.name.clone(), m.diffuse_a.clone()))
                .collect::<Vec<_>>()
        );
        assert_eq!(origin_cache.len(), 1, "one cached origin entry");

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn origin_size_change_invalidates_the_cache_entry_and_reparses() {
        let (root, resource, _textures) = layout("origin_invalidate");
        let origin_path = resource.join("only.brf");
        std::fs::write(
            &origin_path,
            mesh_brf("uw_origin_mat", Some(("uw_origin_mat", "uw_old_diffuse"))),
        )
        .expect("origin v1");
        let path = origin_path.to_string_lossy().into_owned();

        let parses = AtomicUsize::new(0);
        let counting = |p: &str| {
            parses.fetch_add(1, Ordering::SeqCst);
            super::parse_brf_file(p)
        };
        let origin_cache = BrfOriginCache::new();

        let first =
            parse_brf_summary_with_parser(path.clone(), None, Some(&origin_cache), &counting)
                .expect("summary v1");
        assert_eq!(first.materials[0].diffuse_a, "uw_old_diffuse");
        assert_eq!(parses.load(Ordering::SeqCst), 1);

        // Same material/mesh names, longer diffuse name -> the file's
        // size (and almost certainly mtime) changed, so the old key
        // must miss.
        std::fs::write(
            &origin_path,
            mesh_brf("uw_origin_mat", Some(("uw_origin_mat", "uw_new_diffuse_much_longer"))),
        )
        .expect("origin v2");
        let second =
            parse_brf_summary_with_parser(path.clone(), None, Some(&origin_cache), &counting)
                .expect("summary v2");
        assert_eq!(parses.load(Ordering::SeqCst), 2, "changed origin must be re-parsed");
        assert_eq!(
            second.materials[0].diffuse_a,
            "uw_new_diffuse_much_longer",
            "stale cached origin must not be served"
        );

        let third =
            parse_brf_summary_with_parser(path, None, Some(&origin_cache), &counting)
                .expect("summary v2 again");
        assert_eq!(parses.load(Ordering::SeqCst), 2, "new fingerprint must hit");
        assert_eq!(third.materials[0].diffuse_a, "uw_new_diffuse_much_longer");
        assert_eq!(origin_cache.len(), 1, "stale entry replaced, not accumulated");

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn origin_parse_failures_are_never_cached() {
        let (root, resource, _textures) = layout("origin_failure");
        let origin_path = resource.join("bad.brf");
        std::fs::write(&origin_path, b"not a brf at all").expect("bad origin");
        let path = origin_path.to_string_lossy().into_owned();

        let parses = AtomicUsize::new(0);
        let counting = |p: &str| {
            parses.fetch_add(1, Ordering::SeqCst);
            super::parse_brf_file(p)
        };
        let origin_cache = BrfOriginCache::new();

        for call in 1..=2 {
            let res = load_brf_origin_with_parser(&path, Some(&origin_cache), &counting);
            assert!(res.is_err(), "call {call}: a bad origin must error");
            assert_eq!(
                parses.load(Ordering::SeqCst),
                call,
                "call {call}: a failure must be retried, never served from a negative cache entry"
            );
        }
        assert_eq!(origin_cache.len(), 0, "failures leave no cache entry");

        // Fixing the file is picked up on the very next call, and the
        // successful parse is then cached.
        std::fs::write(
            &origin_path,
            mesh_brf("uw_local_mat", Some(("uw_local_mat", "uw_local_diffuse"))),
        )
        .expect("fixed origin");
        let fixed = load_brf_origin_with_parser(&path, Some(&origin_cache), &counting)
            .expect("fixed origin must parse");
        assert_eq!(fixed.0.meshes.len(), 1);
        assert_eq!(parses.load(Ordering::SeqCst), 3);
        let again = load_brf_origin_with_parser(&path, Some(&origin_cache), &counting)
            .expect("cached origin");
        assert_eq!(parses.load(Ordering::SeqCst), 3, "successful parse must be cached");
        assert_eq!(again.1, fixed.1, "hit reports the same on-disk size");

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn stat_fail_bypasses_the_cache_a_deleted_file_is_not_served_stale() {
        let (root, resource, _textures) = layout("origin_deleted");
        let origin_path = resource.join("only.brf");
        std::fs::write(
            &origin_path,
            mesh_brf("uw_local_mat", Some(("uw_local_mat", "uw_local_diffuse"))),
        )
        .expect("origin file");
        let path = origin_path.to_string_lossy().into_owned();

        let parses = AtomicUsize::new(0);
        let counting = |p: &str| {
            parses.fetch_add(1, Ordering::SeqCst);
            super::parse_brf_file(p)
        };
        let origin_cache = BrfOriginCache::new();

        load_brf_origin_with_parser(&path, Some(&origin_cache), &counting).expect("first load");
        assert_eq!(parses.load(Ordering::SeqCst), 1);
        assert_eq!(origin_cache.len(), 1);

        std::fs::remove_file(&origin_path).expect("delete origin");
        // The stat now fails, so the cache is bypassed: the parse is
        // attempted (and fails on the missing file) instead of the
        // stale cached copy being served. Same on every retry.
        for call in 2..=3 {
            let res = load_brf_origin_with_parser(&path, Some(&origin_cache), &counting);
            assert!(res.is_err(), "call {call}: a deleted origin must error, not serve stale");
            assert_eq!(
                parses.load(Ordering::SeqCst),
                call,
                "call {call}: stat-fail must bypass the cache and attempt the parse"
            );
        }

        let _ = std::fs::remove_dir_all(&root);
    }
}


#[cfg(test)]
mod brf_view_tests {
    use super::{
        parse_brf_animation_inner, parse_brf_bodies_inner, parse_brf_mesh_view_inner,
    };
    use uw_studio::brf_lossless::{
        write_brf, AnimationEntry, BodyEntry, BodyPart, Bone, BoneGroup, BoneInfluence, BrfDoc,
        ExtraFrame, KeyRot, KeyTrans, MaterialEntry, MeshEntry, Polygon, SkeletonEntry,
        TextureEntry, Vertex,
    };
    use uw_studio::brf_model::vec3_bits;

    fn bone(name: &[u8], parent: i32, t: [f32; 3]) -> Bone {
        Bone {
            parent,
            name_raw: name.to_vec(),
            flag_b: 0,
            axis_x: vec3_bits([1.0, 0.0, 0.0]),
            axis_z: vec3_bits([0.0, 1.0, 0.0]),
            axis_y: vec3_bits([0.0, 0.0, 1.0]),
            translation: vec3_bits(t),
        }
    }

    fn fixture() -> BrfDoc {
        let mut doc = BrfDoc::new_warband();
        doc.add_texture(TextureEntry::new(b"tex_a", 0)).unwrap();
        doc.add_shader(uw_studio::brf_lossless::ShaderEntry::new(b"shader_std"))
            .unwrap();
        let mut mat = MaterialEntry::new(b"mat_a", 0, b"shader_std", b"tex_a");
        mat.bump_raw = b"tex_bump".to_vec();
        mat.specular_raw = b"none".to_vec();
        mat.spec_rgb_bits = vec3_bits([0.5, 0.25, 1.0]);
        doc.add_material(mat).unwrap();
        let mut mesh = MeshEntry::new(b"mesh_a", b"mat_a", 0x0003_0001);
        for p in [[0.0f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]] {
            mesh.positions.push(vec3_bits(p));
        }
        mesh.extra_frames.push(ExtraFrame {
            time: 10,
            positions: vec![
                vec3_bits([0.0, 0.0, 1.0]),
                vec3_bits([1.0, 0.0, 1.0]),
                vec3_bits([0.0, 1.0, 1.0]),
            ],
            normals: vec![
                vec3_bits([0.0, 0.0, 1.0]),
                vec3_bits([0.0, 0.0, 1.0]),
                vec3_bits([0.0, 0.0, 1.0]),
            ],
        });
        mesh.bone_groups.push(BoneGroup {
            bone_id: 1,
            entries: vec![
                BoneInfluence { vertex_idx: 0, weight_bits: 0.5f32.to_bits() },
                BoneInfluence { vertex_idx: 2, weight_bits: 1.0f32.to_bits() },
            ],
        });
        for (i, uv) in [(0.0f32, 0.0f32), (1.0, 0.0), (0.0, 1.0)].into_iter().enumerate() {
            mesh.vertices.push(Vertex::tangent(
                i as i32,
                0xFFFF_FFFF,
                [0.0, 0.0, 1.0],
                [1.0, 0.0, 0.0],
                0,
                [uv.0, uv.1],
            ));
        }
        mesh.triangles.push([0, 1, 2]);
        doc.add_mesh(mesh).unwrap();
        doc.add_skeleton(SkeletonEntry {
            name_raw: b"skel_a".to_vec(),
            bones: vec![
                bone(b"root", -1, [0.0, 0.0, 0.0]),
                bone(b"child", 0, [0.0, 0.0, 1.0]),
            ],
        })
        .unwrap();
        let identity = [0u32, 0, 0, 1.0f32.to_bits()];
        doc.add_animation(AnimationEntry {
            name_raw: b"anim_walk".to_vec(),
            bone_tracks: vec![
                vec![KeyRot { frame_index: 0, quaternion: identity }],
                vec![
                    KeyRot { frame_index: 0, quaternion: identity },
                    KeyRot { frame_index: 10, quaternion: identity },
                ],
            ],
            root_translation: vec![KeyTrans {
                frame_index: 0,
                translation: vec3_bits([0.0, 0.0, 0.5]),
            }],
        })
        .unwrap();
        doc.add_body(BodyEntry {
            name_raw: b"bo_test".to_vec(),
            root: BodyPart::Composite(vec![
                BodyPart::Sphere {
                    radius_bits: 0.5f32.to_bits(),
                    center: vec3_bits([0.0, 0.0, 1.0]),
                    flags: 0,
                },
                BodyPart::Manifold {
                    vertices: vec![
                        vec3_bits([0.0, 0.0, 0.0]),
                        vec3_bits([1.0, 0.0, 0.0]),
                        vec3_bits([0.0, 1.0, 0.0]),
                    ],
                    polygons: vec![Polygon { orientation: -1, flags: 0, indices: vec![0, 1, 2] }],
                },
            ]),
        })
        .unwrap();
        doc
    }

    fn write_fixture(tagname: &str) -> (std::path::PathBuf, std::path::PathBuf) {
        let root = std::env::temp_dir().join(format!(
            "uw_studio_brf_view_{}_{}",
            std::process::id(),
            tagname
        ));
        let _ = std::fs::remove_dir_all(&root);
        let resource = root.join("Resource");
        let textures = root.join("Textures");
        std::fs::create_dir_all(&resource).unwrap();
        std::fs::create_dir_all(&textures).unwrap();
        std::fs::write(textures.join("tex_a.dds"), b"DDS ").unwrap();
        std::fs::write(textures.join("tex_bump.dds"), b"DDS ").unwrap();
        let bytes = write_brf(&fixture()).expect("writer accepts fixture");
        let path = resource.join("test.brf");
        std::fs::write(&path, bytes).unwrap();
        (root, path)
    }

    #[test]
    fn mesh_view_exposes_frames_skin_skeleton_animations_and_material_slots() {
        let (root, path) = write_fixture("view");
        let p = path.to_string_lossy().into_owned();
        let view = parse_brf_mesh_view_inner(p.clone(), "mesh_a".to_string(), None)
            .expect("view");
        assert_eq!(view.detail.name, "mesh_a");
        assert_eq!(view.detail.vertex_count, 3);
        assert_eq!(view.detail.triangle_count, 1);
        assert_eq!(view.extra_frames.len(), 1);
        assert_eq!(view.extra_frames[0].time, 10);
        assert_eq!(view.extra_frames[0].position_count, 3);
        assert_eq!(view.extra_frames[0].normal_count, 3);
        assert_eq!(view.skin_groups.len(), 1);
        assert_eq!(view.skin_groups[0].bone_id, 1);
        {
            use base64::Engine as _;
            let verts = base64::engine::general_purpose::STANDARD
                .decode(&view.skin_groups[0].vertex_indices)
                .unwrap();
            assert_eq!(verts.len(), 2 * 4);
            assert_eq!(i32::from_le_bytes([verts[0], verts[1], verts[2], verts[3]]), 0);
            let weights = base64::engine::general_purpose::STANDARD
                .decode(&view.skin_groups[0].weights)
                .unwrap();
            assert_eq!(f32::from_le_bytes([weights[0], weights[1], weights[2], weights[3]]), 0.5);
            let pos_idx = base64::engine::general_purpose::STANDARD
                .decode(&view.pos_indices)
                .unwrap();
            assert_eq!(pos_idx.len(), 3 * 4);
        }
        assert_eq!(view.skeletons.len(), 1);
        assert_eq!(view.skeletons[0].name, "skel_a");
        assert_eq!(view.skeletons[0].bones.len(), 2);
        assert_eq!(view.skeletons[0].bones[0].parent, -1);
        assert_eq!(view.skeletons[0].bones[1].parent, 0);
        assert_eq!(view.skeletons[0].bones[1].translation, [0.0, 0.0, 1.0]);
        assert_eq!(view.animations.len(), 1);
        assert_eq!(view.animations[0].name, "anim_walk");
        assert_eq!(view.animations[0].bone_tracks, 2);
        assert_eq!(view.animations[0].rotation_keys, 3);
        assert_eq!(view.animations[0].root_keys, 1);
        assert_eq!(view.animations[0].min_frame, Some(0));
        assert_eq!(view.animations[0].max_frame, Some(10));
        let mat = view.material.as_ref().expect("material");
        assert_eq!(mat.name, "mat_a");
        assert_eq!(mat.specular_color, [0.5, 0.25, 1.0]);
        assert!(mat.diffuse_a_path.as_deref().unwrap().replace('\\', "/").ends_with("Textures/tex_a.dds"));
        assert!(mat.bump_path.as_deref().unwrap().replace('\\', "/").ends_with("Textures/tex_bump.dds"));
        assert!(mat.specular_path.is_none());
        assert_eq!(view.detail.texture_name.as_deref(), Some("tex_a"));
        assert!(view.detail.texture_path.is_some());
        let json = serde_json::to_value(&view).expect("serializes");
        for key in ["extraFrames", "skinGroups", "posIndices", "skeletons", "animations", "material", "positions"] {
            assert!(json.get(key).is_some(), "missing JSON key {key}");
        }
        assert!(json["material"].get("diffuseAPath").is_some(), "missing material.diffuseAPath");
        assert!(json["material"].get("bumpPath").is_some(), "missing material.bumpPath");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn animation_and_bodies_commands_return_raw_keys_and_geometry() {
        let (root, path) = write_fixture("anim_body");
        let p = path.to_string_lossy().into_owned();
        let anim = parse_brf_animation_inner(p.clone(), "anim_walk".to_string()).expect("anim");
        assert_eq!(anim.name, "anim_walk");
        assert_eq!(anim.bone_tracks.len(), 2);
        assert_eq!(anim.bone_tracks[1].len(), 2);
        assert_eq!(anim.bone_tracks[1][1].frame, 10);
        assert_eq!(anim.bone_tracks[1][1].quaternion, [0.0, 0.0, 0.0, 1.0]);
        assert_eq!(anim.root_translation.len(), 1);
        assert_eq!(anim.root_translation[0].translation, [0.0, 0.0, 0.5]);
        let missing = match parse_brf_animation_inner(p.clone(), "nope".to_string()) {
            Ok(_) => panic!("missing animation must error"),
            Err(e) => e,
        };
        assert!(missing.contains("no animation 'nope'") && missing.contains("anim_walk"), "{missing}");

        let bodies = parse_brf_bodies_inner(p).expect("bodies");
        assert_eq!(bodies.len(), 1);
        assert_eq!(bodies[0].name, "bo_test");
        assert_eq!(bodies[0].part_count, 3);
        assert_eq!(bodies[0].polygon_count, 1);
        let json = serde_json::to_value(&bodies[0]).expect("serializes");
        assert_eq!(json["root"]["kind"], "composite");
        assert_eq!(json["root"]["children"][0]["kind"], "sphere");
        assert_eq!(json["root"]["children"][0]["radius"], 0.5);
        assert_eq!(json["root"]["children"][1]["kind"], "manifold");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn corrupt_unknown_section_and_missing_mesh_errors_are_clear() {
        let (root, path) = write_fixture("errors");
        let p = path.to_string_lossy().into_owned();
        let missing = match parse_brf_mesh_view_inner(p.clone(), "yok".to_string(), None) {
            Ok(_) => panic!("missing mesh must error"),
            Err(e) => e,
        };
        assert!(missing.contains("no mesh 'yok'") && missing.contains("mesh_a"), "{missing}");

        // Unknown section tag: length + bytes, then end.
        let mut bad = Vec::new();
        bad.extend_from_slice(&(16u32).to_le_bytes());
        bad.extend_from_slice(b"physics_material");
        bad.extend_from_slice(&(3u32).to_le_bytes());
        bad.extend_from_slice(b"end");
        let bad_path = root.join("Resource").join("unknown.brf");
        std::fs::write(&bad_path, &bad).unwrap();
        let err = match parse_brf_mesh_view_inner(
            bad_path.to_string_lossy().into_owned(),
            "mesh_a".to_string(),
            None,
        ) {
            Ok(_) => panic!("unknown section must error"),
            Err(e) => e,
        };
        assert!(
            err.contains("unknown BRF section tag `physics_material`"),
            "unknown-section error must name the tag: {err}"
        );

        let trunc = root.join("Resource").join("trunc.brf");
        std::fs::write(&trunc, b"\x05\x00\x00").unwrap();
        let err = match parse_brf_mesh_view_inner(
            trunc.to_string_lossy().into_owned(),
            "mesh_a".to_string(),
            None,
        ) {
            Ok(_) => panic!("truncated file must error"),
            Err(e) => e,
        };
        assert!(err.contains("truncated") || err.contains("unknown BRF"), "clear parse error: {err}");
        let _ = std::fs::remove_dir_all(&root);
    }
}
