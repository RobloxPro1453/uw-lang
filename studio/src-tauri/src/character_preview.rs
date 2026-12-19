//! S27 Character preview: read-only BRF resource index and cross-file
//! skeleton lookup.
//!
//! The character preview needs to find meshes, skeletons and animations by
//! name across several `.brf` files (workspace resources + Native CommonRes),
//! because a skinned armor mesh rarely ships its skeleton in the same file.
//! Nothing here writes to disk; parsing is cached per file fingerprint
//! (size + mtime) for the lifetime of the process.
//!
//! Commands:
//! - `character_preview_scan(root, refresh)` -> [`CharacterPreviewIndexOut`]
//! - `character_preview_skeleton(path, skeleton_name)` -> [`BrfSkeletonOut`]
//!
//! Mesh views and animation keys keep using the existing S26 commands
//! (`parse_brf_mesh_view`, `parse_brf_animation`).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use uw_studio::brf_lossless::{BrfDoc, SectionBody};
use uw_studio::brf_model::decode_name;

use crate::dto::{BrfBoneOut, BrfSkeletonOut};

/// Hard caps so a huge workspace or an odd game directory can never stall the
/// window: the scan runs on a blocking thread and reports what it skipped.
const MAX_WORKSPACE_FILES: usize = 400;
const MAX_TOTAL_FILES: usize = 900;
const MAX_WALK_DEPTH: usize = 6;
const MAX_FAILED_REPORTED: usize = 24;
const MAX_WARNINGS: usize = 24;

const SKIP_DIRS: &[&str] = &[
    "node_modules",
    "target",
    ".git",
    ".svn",
    ".hg",
    ".evrim",
    ".uw-studio",
    "__pycache__",
    "dist",
    "out",
    "docs",
    "languages",
    "Music",
    "Sounds",
    "SceneObj",
    "Data",
];

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CharacterPreviewAnimationOut {
    pub(crate) name: String,
    pub(crate) path: String,
    /// `workspace`, `native` or `commonres`.
    pub(crate) source: String,
    pub(crate) bone_tracks: usize,
    pub(crate) rotation_keys: usize,
    pub(crate) root_keys: usize,
    pub(crate) min_frame: Option<i32>,
    pub(crate) max_frame: Option<i32>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CharacterPreviewSourceOut {
    pub(crate) kind: String,
    pub(crate) dir: String,
    pub(crate) files: usize,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CharacterPreviewIndexOut {
    pub(crate) game_root: Option<String>,
    pub(crate) scanned_files: usize,
    pub(crate) skipped_files: usize,
    pub(crate) failed_files: Vec<String>,
    pub(crate) sources: Vec<CharacterPreviewSourceOut>,
    /// Mesh name -> BRF path (first hit wins: workspace, then Native, then
    /// CommonRes, then alphabetical path order within one source).
    pub(crate) meshes: BTreeMap<String, String>,
    /// Skeleton name -> BRF path.
    pub(crate) skeletons: BTreeMap<String, String>,
    pub(crate) animations: Vec<CharacterPreviewAnimationOut>,
    pub(crate) warnings: Vec<String>,
    pub(crate) duration_ms: u64,
}

#[derive(Clone, Debug)]
struct AnimDesc {
    name: String,
    bone_tracks: usize,
    rotation_keys: usize,
    root_keys: usize,
    min_frame: Option<i32>,
    max_frame: Option<i32>,
}

#[derive(Clone, Debug, Default)]
struct FileIndex {
    meshes: Vec<String>,
    skeletons: Vec<String>,
    animations: Vec<AnimDesc>,
    error: Option<String>,
}

#[derive(Clone, Debug)]
struct CachedFile {
    size: u64,
    mtime_nanos: Option<u128>,
    index: FileIndex,
}

fn file_cache() -> &'static Mutex<HashMap<PathBuf, CachedFile>> {
    static CACHE: OnceLock<Mutex<HashMap<PathBuf, CachedFile>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn stat_fingerprint(path: &Path) -> Option<(u64, Option<u128>)> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() {
        return None;
    }
    let nanos = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_nanos());
    Some((meta.len(), nanos))
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Parse one BRF (cached by size + mtime). The fast parser gives mesh /
/// skeleton / animation names; animation sections are additionally read with
/// the lossless model to report track and frame counts for the picker.
fn read_file_index(path: &Path) -> FileIndex {
    let Some((size, mtime_nanos)) = stat_fingerprint(path) else {
        return FileIndex {
            error: Some("dosya okunamadı (silinmiş veya erişilemez)".to_string()),
            ..FileIndex::default()
        };
    };
    if let Ok(cache) = file_cache().lock() {
        if let Some(hit) = cache.get(path) {
            if hit.size == size && hit.mtime_nanos == mtime_nanos {
                return hit.index.clone();
            }
        }
    }
    let index = parse_file_index(path);
    if let Ok(mut cache) = file_cache().lock() {
        cache.insert(
            path.to_path_buf(),
            CachedFile {
                size,
                mtime_nanos,
                index: index.clone(),
            },
        );
    }
    index
}

fn parse_file_index(path: &Path) -> FileIndex {
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) => {
            return FileIndex {
                error: Some(format!("okuma hatası: {e}")),
                ..FileIndex::default()
            };
        }
    };
    let parsed = match uw_studio::brf::parse_brf(&bytes) {
        Ok(p) => p,
        Err(e) => {
            return FileIndex {
                error: Some(e),
                ..FileIndex::default()
            };
        }
    };
    let mut meshes: Vec<String> = parsed.meshes.iter().map(|m| m.name.clone()).collect();
    meshes.sort();
    meshes.dedup();
    let mut skeletons = parsed.skeletons.clone();
    skeletons.sort();
    skeletons.dedup();

    let mut animations: Vec<AnimDesc> = Vec::new();
    if !parsed.skeleton_anims.is_empty() {
        match uw_studio::brf_lossless::parse_brf_lossless(&bytes) {
            Ok(doc) => {
                for sec in &doc.sections {
                    if let SectionBody::SkeletonAnim(entries) = &sec.body {
                        for a in entries {
                            let mut rotation_keys = 0usize;
                            for track in &a.bone_tracks {
                                rotation_keys += track.len();
                            }
                            animations.push(AnimDesc {
                                name: decode_name(&a.name_raw),
                                bone_tracks: a.bone_tracks.len(),
                                rotation_keys,
                                root_keys: a.root_translation.len(),
                                min_frame: a.min_frame_index(),
                                max_frame: a.max_frame_index(),
                            });
                        }
                    }
                }
            }
            Err(_) => {
                for name in &parsed.skeleton_anims {
                    animations.push(AnimDesc {
                        name: name.clone(),
                        bone_tracks: 0,
                        rotation_keys: 0,
                        root_keys: 0,
                        min_frame: None,
                        max_frame: None,
                    });
                }
            }
        }
    }
    // Keep one entry per animation name inside a file (first wins).
    let mut seen = HashSet::new();
    animations.retain(|a| seen.insert(a.name.clone()));
    FileIndex {
        meshes,
        skeletons,
        animations,
        error: None,
    }
}

fn collect_brf_files(
    dir: &Path,
    out: &mut Vec<PathBuf>,
    depth: usize,
    cap: usize,
    skipped: &mut usize,
) {
    if out.len() >= cap || depth > MAX_WALK_DEPTH {
        return;
    }
    let Ok(read) = std::fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<(PathBuf, bool)> = Vec::new();
    for e in read.flatten() {
        let p = e.path();
        let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
        entries.push((p, is_dir));
    }
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    for (path, is_dir) in entries {
        if out.len() >= cap {
            *skipped += 1;
            break;
        }
        if is_dir {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().to_ascii_lowercase())
                .unwrap_or_default();
            if name.starts_with('.') || SKIP_DIRS.iter().any(|d| d.eq_ignore_ascii_case(&name)) {
                *skipped += 1;
                continue;
            }
            collect_brf_files(&path, out, depth + 1, cap, skipped);
        } else {
            let is_brf = path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("brf"));
            if is_brf {
                out.push(path);
            }
        }
    }
}

fn steam_library_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for vdf in [
        r"C:\Program Files (x86)\Steam\steamapps\libraryfolders.vdf",
        r"C:\Program Files\Steam\steamapps\libraryfolders.vdf",
    ] {
        let Ok(text) = std::fs::read_to_string(vdf) else {
            continue;
        };
        for line in text.lines() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("\"path\"") {
                let parts: Vec<&str> = rest.split('"').collect();
                if parts.len() >= 2 {
                    let lib = parts[1].replace("\\\\", "\\");
                    roots.push(
                        PathBuf::from(lib)
                            .join("steamapps")
                            .join("common")
                            .join("MountBlade Warband"),
                    );
                }
            }
        }
    }
    roots
}

/// Locate the Warband install: nearest ancestor that contains `CommonRes` (the
/// workspace is often `Modules/<mod>`), then `UW_WARBAND_DIR` / `UW_GAME_DIR`,
/// then the standard Steam/GOG locations. Only returned when `CommonRes`
/// actually exists.
pub(crate) fn detect_game_root(workspace: &Path) -> Option<PathBuf> {
    let mut cur: Option<&Path> = Some(workspace);
    while let Some(dir) = cur {
        if dir.join("CommonRes").is_dir() {
            return Some(dir.to_path_buf());
        }
        cur = dir.parent();
    }
    let mut candidates: Vec<PathBuf> = Vec::new();
    for var in ["UW_WARBAND_DIR", "UW_GAME_DIR"] {
        if let Ok(v) = std::env::var(var) {
            let v = v.trim();
            if !v.is_empty() {
                candidates.push(PathBuf::from(v));
            }
        }
    }
    candidates.extend([
        PathBuf::from(r"C:\Program Files (x86)\Steam\steamapps\common\MountBlade Warband"),
        PathBuf::from(r"C:\Program Files\Steam\steamapps\common\MountBlade Warband"),
        PathBuf::from(r"D:\SteamLibrary\steamapps\common\MountBlade Warband"),
        PathBuf::from(r"E:\SteamLibrary\steamapps\common\MountBlade Warband"),
        PathBuf::from(r"F:\SteamLibrary\steamapps\common\MountBlade Warband"),
        PathBuf::from(r"C:\Program Files (x86)\Mount&Blade Warband"),
        PathBuf::from(r"C:\Program Files\Mount&Blade Warband"),
        PathBuf::from(r"C:\GOG Games\Mount & Blade Warband"),
    ]);
    candidates.extend(steam_library_roots());
    candidates.into_iter().find(|c| c.join("CommonRes").is_dir())
}

struct ScanInput {
    kind: &'static str,
    path: PathBuf,
}

fn canonical_key(path: &Path) -> String {
    path.canonicalize()
        .unwrap_or_else(|_| path.to_path_buf())
        .to_string_lossy()
        .replace('/', "\\")
        .to_ascii_lowercase()
}

fn push_warning(warnings: &mut Vec<String>, msg: String) {
    if warnings.len() < MAX_WARNINGS {
        warnings.push(msg);
    }
}

/// Pure index assembly over already-collected files (order = priority).
fn build_index(
    game_root: Option<String>,
    inputs: &[ScanInput],
    skipped_files: usize,
    failed_out: &mut Vec<String>,
    duration_ms: u64,
) -> CharacterPreviewIndexOut {
    let mut meshes: BTreeMap<String, String> = BTreeMap::new();
    let mut skeletons: BTreeMap<String, String> = BTreeMap::new();
    let mut animations: Vec<CharacterPreviewAnimationOut> = Vec::new();
    let mut animation_names: BTreeSet<String> = BTreeSet::new();
    let mut warnings: Vec<String> = Vec::new();
    let mut source_counts: Vec<(String, String, usize)> = Vec::new();
    let mut mesh_conflicts = 0usize;
    let mut skeleton_conflicts = 0usize;
    let mut animation_conflicts = 0usize;
    let mut failed_total = 0usize;
    let mut scanned_files = 0usize;

    // Group source summaries by kind+dir, preserving priority order.
    let mut summary_idx: HashMap<(String, String), usize> = HashMap::new();
    for input in inputs {
        let dir_label = input
            .path
            .parent()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        let key = (input.kind.to_string(), dir_label.clone());
        let slot = match summary_idx.get(&key) {
            Some(&i) => i,
            None => {
                source_counts.push((input.kind.to_string(), dir_label, 0));
                summary_idx.insert(key, source_counts.len() - 1);
                source_counts.len() - 1
            }
        };
        source_counts[slot].2 += 1;
        scanned_files += 1;
        let path_str = input.path.to_string_lossy().into_owned();
        let index = read_file_index(&input.path);
        if let Some(err) = &index.error {
            failed_total += 1;
            if failed_out.len() < MAX_FAILED_REPORTED {
                failed_out.push(format!("{}: {err}", input.path.display()));
            }
            continue;
        }
        for mesh in &index.meshes {
            if meshes.contains_key(mesh) {
                mesh_conflicts += 1;
            } else {
                meshes.insert(mesh.clone(), path_str.clone());
            }
        }
        for skel in &index.skeletons {
            if skeletons.contains_key(skel) {
                skeleton_conflicts += 1;
            } else {
                skeletons.insert(skel.clone(), path_str.clone());
            }
        }
        for anim in &index.animations {
            if !animation_names.insert(anim.name.clone()) {
                animation_conflicts += 1;
                continue;
            }
            animations.push(CharacterPreviewAnimationOut {
                name: anim.name.clone(),
                path: path_str.clone(),
                source: input.kind.to_string(),
                bone_tracks: anim.bone_tracks,
                rotation_keys: anim.rotation_keys,
                root_keys: anim.root_keys,
                min_frame: anim.min_frame,
                max_frame: anim.max_frame,
            });
        }
    }
    animations.sort_by(|a, b| a.name.cmp(&b.name));
    if game_root.is_none() {
        push_warning(
            &mut warnings,
            "Warband kurulumu (CommonRes) bulunamadı; yalnız çalışma alanındaki BRF'ler tarandı. UW_WARBAND_DIR ortam değişkeniyle oyun klasörü belirtilebilir.".to_string(),
        );
    }
    if failed_total > failed_out.len() {
        push_warning(
            &mut warnings,
            format!(
                "{} BRF ayrıştırılamadı (ilk {} tanesi failedFiles listesinde).",
                failed_total,
                failed_out.len()
            ),
        );
    }
    if mesh_conflicts > 0 {
        push_warning(
            &mut warnings,
            format!(
                "{mesh_conflicts} mesh adı birden fazla BRF'de geçiyor; ilk kaynak (çalışma alanı, sonra Native/CommonRes) kullanıldı."
            ),
        );
    }
    if skeleton_conflicts > 0 {
        push_warning(
            &mut warnings,
            format!(
                "{skeleton_conflicts} iskelet adı birden fazla BRF'de geçiyor; ilk kaynak kullanıldı."
            ),
        );
    }
    if animation_conflicts > 0 {
        push_warning(
            &mut warnings,
            format!(
                "{animation_conflicts} animasyon adı birden fazla BRF'de geçiyor; ilk kaynak kullanıldı."
            ),
        );
    }

    CharacterPreviewIndexOut {
        game_root,
        scanned_files,
        skipped_files,
        failed_files: failed_out.clone(),
        sources: source_counts
            .into_iter()
            .map(|(kind, dir, files)| CharacterPreviewSourceOut { kind, dir, files })
            .collect(),
        meshes,
        skeletons,
        animations,
        warnings,
        duration_ms,
    }
}

/// Core of `character_preview_scan` (no Tauri state; unit-testable).
pub(crate) fn scan_character_resources(workspace: &Path) -> CharacterPreviewIndexOut {
    let started = Instant::now();
    let game_root_buf = detect_game_root(workspace);
    let mut inputs: Vec<ScanInput> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut skipped = 0usize;

    let mut push_dir = |kind: &'static str, dir: &Path, cap: usize, inputs: &mut Vec<ScanInput>| -> usize {
        let mut found: Vec<PathBuf> = Vec::new();
        let mut dir_skipped = 0usize;
        if dir.is_dir() {
            collect_brf_files(dir, &mut found, 0, cap, &mut dir_skipped);
        }
        skipped += dir_skipped;
        let mut added = 0usize;
        for p in found {
            if inputs.len() >= MAX_TOTAL_FILES {
                skipped += 1;
                continue;
            }
            let key = canonical_key(&p);
            if !seen.insert(key) {
                continue;
            }
            inputs.push(ScanInput { kind, path: p });
            added += 1;
        }
        added
    };

    if workspace.is_dir() {
        push_dir("workspace", workspace, MAX_WORKSPACE_FILES, &mut inputs);
    }
    if let Some(root) = &game_root_buf {
        let native_res = root.join("Modules").join("Native").join("Resource");
        push_dir("native", &native_res, 200, &mut inputs);
        let commonres = root.join("CommonRes");
        push_dir("commonres", &commonres, MAX_TOTAL_FILES, &mut inputs);
    }

    let mut failed = Vec::new();
    let mut out = build_index(
        game_root_buf.map(|p| p.to_string_lossy().into_owned()),
        &inputs,
        skipped,
        &mut failed,
        started.elapsed().as_millis() as u64,
    );
    out.duration_ms = started.elapsed().as_millis() as u64;
    out
}

/// Tauri command: scan workspace + game CommonRes for meshes, skeletons and
/// animations. Read-only; cached per file fingerprint in-process.
#[tauri::command]
pub(crate) async fn character_preview_scan(
    root: String,
    refresh: bool,
) -> Result<CharacterPreviewIndexOut, String> {
    tauri::async_runtime::spawn_blocking(move || {
        if refresh {
            // Fingerprints are re-stat'ed on every scan, so a stale entry is
            // already replaced; clearing additionally drops entries of files
            // that disappeared and frees memory.
            if let Ok(mut cache) = file_cache().lock() {
                cache.clear();
            }
        }
        scan_character_resources(Path::new(&root))
    })
    .await
    .map_err(|e| format!("character preview task panicked: {e}"))
}

fn sanitize3(v: [f32; 3]) -> [f32; 3] {
    [
        finite_or_zero(v[0]),
        finite_or_zero(v[1]),
        finite_or_zero(v[2]),
    ]
}

fn finite_or_zero(v: f32) -> f32 {
    if v.is_finite() {
        v
    } else {
        0.0
    }
}

fn skeleton_to_dto(skel: &uw_studio::brf_lossless::SkeletonEntry) -> BrfSkeletonOut {
    BrfSkeletonOut {
        name: decode_name(&skel.name_raw),
        bones: skel
            .bones
            .iter()
            .map(|b| BrfBoneOut {
                parent: b.parent,
                name: decode_name(&b.name_raw),
                translation: sanitize3(b.translation_f32()),
                axis_x: sanitize3(b.axis_x_f32()),
                axis_y: sanitize3(b.axis_y_f32()),
                axis_z: sanitize3(b.axis_z_f32()),
            })
            .collect(),
    }
}

/// Extract one named skeleton from a parsed lossless document.
pub(crate) fn skeleton_from_doc(doc: &BrfDoc, name: &str) -> Result<BrfSkeletonOut, String> {
    let mut available: Vec<String> = Vec::new();
    for sec in &doc.sections {
        if let SectionBody::Skeleton(skels) = &sec.body {
            for skel in skels {
                let skel_name = decode_name(&skel.name_raw);
                if skel_name == name {
                    return Ok(skeleton_to_dto(skel));
                }
                available.push(skel_name);
            }
        }
    }
    Err(format!(
        "skeleton '{name}' not found (skeletons in file: {})",
        if available.is_empty() {
            "<none>".to_string()
        } else {
            available.join(", ")
        }
    ))
}

pub(crate) fn character_preview_skeleton_inner(
    path: &str,
    skeleton_name: &str,
) -> Result<BrfSkeletonOut, String> {
    let doc = crate::brf::load_brf_lossless(path)?;
    skeleton_from_doc(&doc, skeleton_name).map_err(|e| format!("{path}: {e}"))
}

/// Tauri command: fetch one named skeleton from any `.brf` (cross-file lookup
/// for skinned meshes and `skins.skeleton_name`).
#[tauri::command]
pub(crate) async fn character_preview_skeleton(
    path: String,
    skeleton_name: String,
) -> Result<BrfSkeletonOut, String> {
    tauri::async_runtime::spawn_blocking(move || {
        character_preview_skeleton_inner(&path, &skeleton_name)
    })
    .await
    .map_err(|e| format!("character preview task panicked: {e}"))?
}

// ---------------------------------------------------------------------------
// Tests (own tiny fixture BRFs built with the lossless writer; no game files
// are needed)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use uw_studio::brf_lossless::{
        write_brf, AnimationEntry, Bone, BrfDoc, KeyTrans, MeshEntry, Section, SkeletonEntry,
    };

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "uw_charprev_{tag}_{}_{}",
            std::process::id(),
            now_unix()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn tag(name: &str) -> Vec<u8> {
        name.as_bytes().to_vec()
    }

    fn fixture_doc(skeleton: &str, anim: &str, mesh: &str) -> BrfDoc {
        let bone = Bone {
            parent: -1,
            name_raw: tag("root"),
            flag_b: 0,
            axis_x: [1.0f32.to_bits(), 0, 0],
            axis_z: [0, 1.0f32.to_bits(), 0],
            axis_y: [0, 0, 1.0f32.to_bits()],
            translation: [0, 0, 1.0f32.to_bits()],
        };
        BrfDoc {
            sections: vec![
                Section {
                    tag_raw: tag("rfver "),
                    body: SectionBody::Rfver(1),
                },
                Section {
                    tag_raw: tag("mesh"),
                    body: SectionBody::Mesh(vec![MeshEntry::new(
                        mesh.as_bytes(),
                        b"mat_a",
                        0,
                    )]),
                },
                Section {
                    tag_raw: tag("skeleton"),
                    body: SectionBody::Skeleton(vec![SkeletonEntry {
                        name_raw: tag(skeleton),
                        bones: vec![bone],
                    }]),
                },
                Section {
                    tag_raw: tag("skeleton_anim"),
                    body: SectionBody::SkeletonAnim(vec![AnimationEntry {
                        name_raw: tag(anim),
                        bone_tracks: vec![vec![]],
                        root_translation: vec![KeyTrans {
                            frame_index: 0,
                            translation: [0, 0, 0],
                        }],
                    }]),
                },
                Section {
                    tag_raw: tag("end"),
                    body: SectionBody::End,
                },
            ],
        }
    }

    fn write_fixture(path: &Path, skeleton: &str, anim: &str, mesh: &str) {
        let bytes = write_brf(&fixture_doc(skeleton, anim, mesh)).unwrap();
        std::fs::write(path, bytes).unwrap();
    }

    #[test]
    fn skeleton_command_reads_named_skeleton_and_lists_missing() {
        let dir = temp_dir("skel");
        let path = dir.join("skel_fixture.brf");
        write_fixture(&path, "skel_test", "anim_test", "mesh_test");
        let p = path.to_string_lossy().into_owned();
        let out = character_preview_skeleton_inner(&p, "skel_test").expect("skeleton");
        assert_eq!(out.name, "skel_test");
        assert_eq!(out.bones.len(), 1);
        assert_eq!(out.bones[0].name, "root");
        assert_eq!(out.bones[0].parent, -1);
        assert_eq!(out.bones[0].translation, [0.0, 0.0, 1.0]);
        let err = match character_preview_skeleton_inner(&p, "skel_yok") {
            Ok(_) => panic!("missing skeleton must fail"),
            Err(e) => e,
        };
        assert!(err.contains("skeleton 'skel_yok' not found"), "{err}");
        assert!(err.contains("skel_test"), "{err}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn scan_index_reads_own_fixture_and_reports_counts() {
        let dir = temp_dir("scan");
        let res = dir.join("Resource");
        std::fs::create_dir_all(&res).unwrap();
        write_fixture(&res.join("a.brf"), "skel_a", "anim_a", "mesh_a");
        let out = scan_character_resources(&dir);
        assert!(out.meshes.contains_key("mesh_a"), "meshes: {:?}", out.meshes);
        assert!(out.skeletons.contains_key("skel_a"));
        let anim = out
            .animations
            .iter()
            .find(|a| a.name == "anim_a")
            .expect("animation listed");
        assert_eq!(anim.source, "workspace");
        assert_eq!(anim.bone_tracks, 1);
        assert_eq!(anim.root_keys, 1);
        let ws = out
            .sources
            .iter()
            .find(|s| s.kind == "workspace")
            .expect("workspace source");
        assert_eq!(ws.files, 1);
        assert!(out.failed_files.is_empty(), "{:?}", out.failed_files);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn build_index_prefers_earlier_sources_and_warns_on_conflicts() {
        let dir = temp_dir("prio");
        let ws_file = dir.join("ws.brf");
        let cr_file = dir.join("cr.brf");
        write_fixture(&ws_file, "skel_shared", "anim_shared", "mesh_shared");
        write_fixture(&cr_file, "skel_shared", "anim_shared", "mesh_shared");
        let inputs = vec![
            ScanInput {
                kind: "workspace",
                path: ws_file.clone(),
            },
            ScanInput {
                kind: "commonres",
                path: cr_file.clone(),
            },
        ];
        let mut failed = Vec::new();
        let out = build_index(
            Some("C:/game".to_string()),
            &inputs,
            0,
            &mut failed,
            0,
        );
        assert_eq!(out.scanned_files, 2);
        assert_eq!(out.meshes.get("mesh_shared"), Some(&ws_file.to_string_lossy().into_owned()));
        assert_eq!(out.skeletons.get("skel_shared"), Some(&ws_file.to_string_lossy().into_owned()));
        assert_eq!(out.animations.len(), 1);
        assert_eq!(out.animations[0].source, "workspace");
        assert!(out.warnings.iter().any(|w| w.contains("mesh adı")));
        assert!(out.warnings.iter().any(|w| w.contains("iskelet adı")));
        assert!(out.warnings.iter().any(|w| w.contains("animasyon adı")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn broken_brf_is_reported_not_fatal() {
        let dir = temp_dir("broken");
        let bad = dir.join("bozuk.brf");
        std::fs::write(&bad, b"not a brf file").unwrap();
        // Detached from any game tree this still scans the installed game when
        // present, so only assert the broken file itself is reported.
        let out = scan_character_resources(&dir);
        assert!(out.failed_files.iter().any(|f| f.contains("bozuk.brf")));
        assert_eq!(out.sources.iter().find(|s| s.kind == "workspace").map(|s| s.files), Some(1));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn detect_game_root_from_workspace_ancestor() {
        let dir = temp_dir("gameroot");
        let game = dir.join("game");
        std::fs::create_dir_all(game.join("CommonRes")).unwrap();
        let ws = game.join("Modules").join("SomeMod");
        std::fs::create_dir_all(&ws).unwrap();
        let found = detect_game_root(&ws).expect("game root");
        assert_eq!(
            found.canonicalize().unwrap(),
            game.canonicalize().unwrap()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
