//! UW Studio Tauri backend — command implementations.
//! Part of the split of the former single-file lib.rs (2026-12-10, lane T9);
//! see `lib.rs` (entry) and `yeniduzen-tasari/07-backend-cekirdek.md`.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use tauri::{Emitter, State};

use crate::dto::*;
use crate::platform::*;
use crate::state::{lock_loaded, AppState};

// ---------------------------------------------------------------------------
// load_mod / cached-mod lookups
// ---------------------------------------------------------------------------

#[tauri::command]
pub(crate) async fn load_mod(folder: String, state: State<'_, AppState>) -> Result<ModSummary, String> {
    // Loading/parsing a decompile can take a while: keep it off the main
    // thread (spawn_blocking), then store the parsed mod under the lock.
    let (summary, loaded) = tauri::async_runtime::spawn_blocking(move || load_mod_inner(folder))
        .await
        .map_err(|e| format!("load task panicked: {e}"))??;
    let mut guard = lock_loaded(&state)?;
    *guard = Some(loaded);
    Ok(summary)
}

pub(crate) fn load_mod_inner(folder: String) -> Result<(ModSummary, uw_studio::storage::LoadedMod), String> {
    let loaded = uw_studio::storage::load_folder(Path::new(&folder))?;

    let doc = &loaded.doc;
    let table_names: BTreeSet<&String> = doc.tables.keys().chain(doc.records.keys()).collect();
    let mut tables = std::collections::BTreeMap::new();
    let mut block_count = 0usize;
    let mut record_count = 0usize;
    for name in &table_names {
        let blocks: Vec<ModBlockRef> = doc
            .tables
            .get(*name)
            .map(|bs| {
                bs.iter()
                    .map(|b| ModBlockRef {
                        id: b.id.clone(),
                        label: b.label.clone(),
                    })
                    .collect()
            })
            .unwrap_or_default();
        let records: Vec<ModRecordRef> = doc
            .records
            .get(*name)
            .map(|rs| {
                rs.iter()
                    .map(|r| ModRecordRef { id: r.id.clone() })
                    .collect()
            })
            .unwrap_or_default();
        block_count += blocks.len();
        record_count += records.len();
        tables.insert((*name).clone(), ModTableInfo { blocks, records });
    }

    let summary = ModSummary {
        folder: folder.clone(),
        uw_dir: loaded.uw_dir.to_string_lossy().into_owned(),
        tables,
        variables: doc.variables.clone(),
        report: loaded.report.clone(),
        block_count,
        record_count,
    };

    Ok((summary, loaded))
}

#[tauri::command]
pub(crate) fn get_block_text(label: String, state: State<'_, AppState>) -> Result<String, String> {
    let guard = lock_loaded(&state)?;
    let loaded = guard
        .as_ref()
        .ok_or_else(|| "no mod loaded yet (call load_mod first)".to_string())?;
    loaded
        .block_texts
        .get(&label)
        .cloned()
        .ok_or_else(|| format!("no block text for label `{label}` in the loaded mod"))
}

#[tauri::command]
pub(crate) fn get_record_text(id: String, state: State<'_, AppState>) -> Result<String, String> {
    let guard = lock_loaded(&state)?;
    let loaded = guard
        .as_ref()
        .ok_or_else(|| "no mod loaded yet (call load_mod first)".to_string())?;
    loaded
        .record_texts
        .get(&id)
        .cloned()
        .ok_or_else(|| format!("no record text for id `{id}` in the loaded mod"))
}

#[tauri::command]
pub(crate) fn xrefs_for(target: String, state: State<'_, AppState>) -> Result<Vec<XrefHitOut>, String> {
    let guard = lock_loaded(&state)?;
    let loaded = guard
        .as_ref()
        .ok_or_else(|| "no mod loaded yet (call load_mod first)".to_string())?;
    Ok(loaded
        .doc
        .xrefs(&target)
        .into_iter()
        .map(|hit| XrefHitOut {
            kind: hit_kind_name(&hit.kind).to_string(),
            op_name: hit.op_name,
            block_label: hit.block_label,
            table: hit.table,
        })
        .collect())
}

pub(crate) fn hit_kind_name(kind: &uw_studio::engine::HitKind) -> &'static str {
    use uw_studio::engine::HitKind;
    match kind {
        HitKind::CallsScript => "call",
        HitKind::JumpsToMenu => "jump",
        HitKind::Mentions => "mention",
    }
}

#[tauri::command]
pub(crate) fn list_records(
    table: String,
    folder: Option<String>,
    state: State<'_, AppState>,
) -> Result<Vec<RecordRow>, String> {
    let guard = lock_loaded(&state)?;
    let loaded = guard
        .as_ref()
        .ok_or_else(|| "no mod loaded yet (call load_mod first)".to_string())?;
    // Folder binding: a late loadMod(A) can replace the backend cache after
    // the UI already moved to B; serving A's rows under B's table list is
    // the failure this guards (the store re-caches the winner, this is the
    // belt under that suspender). No folder arg = legacy unguarded read.
    if let Some(want) = folder.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        // Case-fold only where the filesystem is case-insensitive: on
        // case-sensitive systems `Mod` and `mod` are different folders.
        let norm = |p: &str| {
            let base = p.replace('\\', "/").trim_end_matches('/').to_owned();
            if cfg!(windows) {
                base.to_lowercase()
            } else {
                base
            }
        };
        let have = if loaded.uw_dir.file_name().map(|n| n == "uw").unwrap_or(false) {
            loaded
                .uw_dir
                .parent()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_else(|| loaded.uw_dir.to_string_lossy().into_owned())
        } else {
            loaded.uw_dir.to_string_lossy().into_owned()
        };
        if norm(want) != norm(&have) {
            return Err(format!(
                "aktif mod değişti: kayıtlar {have} klasöründen, istenen {want}"
            ));
        }
    }
    Ok(loaded
        .doc
        .records
        .get(&table)
        .map(|rs| {
            rs.iter()
                .map(|r| RecordRow {
                    id: r.id.clone(),
                    value: r.value.clone(),
                })
                .collect()
        })
        .unwrap_or_default())
}

// ---------------------------------------------------------------------------
// Flow graphs
// ---------------------------------------------------------------------------

/// `uw_studio::data::Flow` has no `Serialize` derive (it carries lookup
/// tables); serialize the parts the frontend draws: the nodes verbatim
/// (they derive `Serialize`) and the edges as `[from_index, to_index, Edge]`
/// tuples, matching the `FlowData` shape in `api.ts`.
pub(crate) fn flow_to_json(flow: &uw_studio::data::Flow) -> serde_json::Value {
    serde_json::json!({
        "roots": flow.roots,
        "nodes": flow.nodes,
        "edges": flow
            .edges
            .iter()
            .map(|(from, to, edge)| serde_json::json!([from, to, edge]))
            .collect::<Vec<_>>(),
        "impact": flow.impact,
        "summary": flow.summary(),
        "clusters": flow.clusters(),
    })
}

#[tauri::command]
pub(crate) fn flow_from_mod(state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    let guard = lock_loaded(&state)?;
    let loaded = guard
        .as_ref()
        .ok_or_else(|| "no mod loaded yet (call load_mod first)".to_string())?;
    let flow = uw_studio::data::flow_from_rawops(&loaded.doc);
    Ok(flow_to_json(&flow))
}

#[tauri::command]
pub(crate) fn flow_demo() -> Result<serde_json::Value, String> {
    let flow = uw_studio::data::parse_flow(uw_studio::data::DEMO_TEXT)?;
    Ok(flow_to_json(&flow))
}

// ---------------------------------------------------------------------------
// Files
// ---------------------------------------------------------------------------

#[tauri::command]
pub(crate) async fn list_files(root: String) -> Result<ListFilesOut, String> {
    tauri::async_runtime::spawn_blocking(move || list_files_inner(root))
        .await
        .map_err(|e| format!("list task panicked: {e}"))?
}

pub(crate) fn list_files_inner(root: String) -> Result<ListFilesOut, String> {
    let root_path = absolute_path(Path::new(&root));
    if !root_path.is_dir() {
        return Err(format!(
            "not a folder: {} (exists: {})",
            root_path.display(),
            root_path.exists()
        ));
    }
    let mut out = Vec::new();
    let mut truncated = false;
    walk(&root_path, &root_path, 1, &mut out, &mut truncated);
    Ok(ListFilesOut { entries: out, truncated })
}

pub(crate) fn absolute_path(path: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map(|cwd| cwd.join(path))
            .unwrap_or_else(|_| path.to_path_buf())
    }
}

pub(crate) fn walk(dir: &Path, root: &Path, depth: usize, out: &mut Vec<FileEntry>, truncated: &mut bool) {
    if out.len() >= MAX_LIST_ENTRIES || depth > MAX_LIST_DEPTH {
        // Content below this folder (or beyond the entry cap) is not listed.
        if !*truncated {
            if let Ok(rd) = std::fs::read_dir(dir) {
                if rd.count() > 0 {
                    *truncated = true;
                }
            }
        }
        return;
    }
    let mut paths: Vec<PathBuf> = match std::fs::read_dir(dir) {
        Ok(rd) => rd.filter_map(|e| e.ok().map(|e| e.path())).collect(),
        Err(_) => return,
    };
    // Dirs first, then by name (case-insensitive), inside every folder.
    paths.sort_by(|a, b| {
        let ord = b.is_dir().cmp(&a.is_dir());
        if ord != std::cmp::Ordering::Equal {
            return ord;
        }
        a.file_name()
            .map(|n| n.to_string_lossy().to_lowercase())
            .cmp(&b.file_name().map(|n| n.to_string_lossy().to_lowercase()))
    });

    for path in paths {
        if out.len() >= MAX_LIST_ENTRIES {
            *truncated = true;
            return;
        }
        let is_dir = path.is_dir();
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        if is_dir && SKIP_DIRS.contains(&name.as_str()) {
            continue;
        }
        let rel_inner = path
            .strip_prefix(root)
            .unwrap_or(path.as_path())
            .to_string_lossy()
            .replace('\\', "/");
        let rel = if is_dir {
            format!("{rel_inner}/")
        } else {
            rel_inner
        };
        let ext = if is_dir {
            String::new()
        } else {
            path.extension()
                .map(|e| e.to_string_lossy().to_lowercase())
                .unwrap_or_default()
        };
        out.push(FileEntry {
            path: path.to_string_lossy().into_owned(),
            rel,
            name,
            kind: if is_dir { "dir" } else { "file" },
            ext,
        });
        if is_dir {
            walk(&path, root, depth + 1, out, truncated);
        }
    }
}

/// Upper bound for `read_text_file`: an editor surface never needs more, and
/// a stray huge/binary file must not be slurped whole into the webview.

/// The Module System kit folder name. Writing anywhere inside it is refused
/// (the kit is read-only reference material; see AGENTS.md rule 4).


#[tauri::command]
pub(crate) async fn read_text_file(path: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || read_text_file_inner(&path))
        .await
        .map_err(|e| format!("read task panicked: {e}"))?
}

pub(crate) fn read_text_file_inner(path: &str) -> Result<String, String> {
    use std::io::Read as _;
    let meta = std::fs::metadata(path).map_err(|e| format!("{path}: {e}"))?;
    ensure_text_readable(path, meta.len())?;
    // Bounded read (limit + 1): a file growing past the limit between the
    // metadata call and the read is stopped at limit+1 bytes instead of
    // being slurped whole into memory first.
    let file = std::fs::File::open(path).map_err(|e| format!("{path}: {e}"))?;
    let mut bytes = Vec::new();
    file.take(MAX_TEXT_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("{path}: {e}"))?;
    ensure_text_readable(path, bytes.len() as u64)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

#[tauri::command]
pub(crate) fn write_text_file(path: String, content: String) -> Result<(), String> {
    write_text_file_inner(&path, &content)
}

pub(crate) fn write_text_file_inner(path: &str, content: &str) -> Result<(), String> {
    ensure_write_allowed(path)?;
    let p = Path::new(path);
    if let Some(parent) = p.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
    }
    // Atomic (temp + rename, see platform::write_file_atomically): a crash
    // mid-save leaves the previous file intact, never a truncated one.
    write_file_atomically(p, content.as_bytes())
}

pub(crate) fn create_dir_inner(path: &str) -> Result<(), String> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err("klasör yolu boş olamaz".to_string());
    }
    ensure_write_allowed(trimmed)?;
    let p = Path::new(trimmed);
    if p.is_file() {
        return Err(format!("bu yol bir dosya, klasör değil: {trimmed}"));
    }
    std::fs::create_dir_all(p).map_err(|e| format!("{trimmed}: {e}"))
}

#[tauri::command]
pub(crate) fn create_dir(path: String) -> Result<(), String> {
    create_dir_inner(&path)
}

fn ensure_strictly_inside_workspace(
    target: &Path,
    workspace_root: &str,
) -> Result<(PathBuf, PathBuf), String> {
    let root_trimmed = workspace_root.trim();
    if root_trimmed.is_empty() {
        return Err("çalışma alanı kökü boş olamaz".to_string());
    }
    let canon_root = Path::new(root_trimmed)
        .canonicalize()
        .map_err(|e| format!("çalışma alanı açılamadı: {e}"))?;
    if !canon_root.is_dir() {
        return Err("çalışma alanı bir klasör değil".to_string());
    }
    let canon_target = target
        .canonicalize()
        .map_err(|e| format!("{}: {e}", target.display()))?;
    if canon_target == canon_root {
        return Err("çalışma alanı kök klasörünün kendisi değiştirilemez veya silinemez".to_string());
    }
    if !canon_target.starts_with(&canon_root) {
        return Err("işlem yalnızca açık çalışma alanı içindeki dosyalar için izinlidir".to_string());
    }
    Ok((canon_root, canon_target))
}

pub(crate) fn delete_entry_inner(path: &str, workspace_root: &str) -> Result<(), String> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err("silinecek yol boş olamaz".to_string());
    }
    ensure_write_allowed(trimmed)?;
    let p = Path::new(trimmed);
    let (_canon_root, _canon_target) = ensure_strictly_inside_workspace(p, workspace_root)?;
    let meta = std::fs::symlink_metadata(p).map_err(|e| format!("{trimmed}: {e}"))?;
    if !(meta.file_type().is_symlink() || meta.is_file() || meta.is_dir()) {
        return Err(format!("desteklenmeyen dosya türü: {trimmed}"));
    }
    remove_to_recycle_bin(p, meta.is_dir() && !meta.file_type().is_symlink())
        .map_err(|e| format!("{trimmed}: {e}"))
}

/// Studio is a Windows program: a deleted file or folder goes to the Recycle Bin, so a wrong
/// click never loses the modder's code (AGENTS rule 1). If the bin refuses (network drive, bin
/// turned off) nothing is deleted and the error says so: no silent fall back to a permanent delete.
#[cfg(windows)]
fn remove_to_recycle_bin(p: &Path, _is_dir: bool) -> Result<(), String> {
    trash::delete(p).map_err(|e| format!("Geri Dönüşüm Kutusu'na taşınamadı, hiçbir şey silinmedi: {e}"))
}

/// Off Windows (CI, development) there is no Recycle Bin the program can rely on.
#[cfg(not(windows))]
fn remove_to_recycle_bin(p: &Path, is_dir: bool) -> Result<(), String> {
    if is_dir {
        std::fs::remove_dir_all(p).map_err(|e| e.to_string())
    } else {
        std::fs::remove_file(p).map_err(|e| e.to_string())
    }
}

#[tauri::command]
pub(crate) fn delete_entry(path: String, workspace_root: String) -> Result<(), String> {
    delete_entry_inner(&path, &workspace_root)
}

/// A prepared `slots.lock` update (temporary file already written beside the lock).
struct LockUpdate {
    lock_path: PathBuf,
    fresh_path: PathBuf,
}

fn slash_rel(base: &Path, path: &Path) -> Option<String> {
    path.strip_prefix(base)
        .ok()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
}

/// The nearest folder containing `main.uw` for `path`, never above `workspace_root`.
/// `None` when the moved folder is itself a project root (its lock keys stay relative to it).
fn find_core_project_root(path: &Path, workspace_root: &Path) -> Option<PathBuf> {
    if path.is_dir() && path.join("main.uw").is_file() {
        return None;
    }
    let mut cur = path.parent().map(Path::to_path_buf);
    while let Some(dir) = cur {
        if dir.join("main.uw").is_file() {
            return Some(dir);
        }
        if dir == workspace_root || !dir.starts_with(workspace_root) {
            break;
        }
        cur = dir.parent().map(Path::to_path_buf);
    }
    None
}

/// The project folder a new destination path will belong to: the nearest
/// folder (starting at `start_dir`, never above `workspace_root`) that has
/// its own `main.uw`. `None` when the destination is outside every project.
fn nearest_project_root(start_dir: &Path, workspace_root: &Path) -> Option<PathBuf> {
    let mut cur = Some(start_dir.to_path_buf());
    while let Some(dir) = cur {
        if dir.join("main.uw").is_file() {
            return Some(dir);
        }
        if dir == workspace_root || !dir.starts_with(workspace_root) {
            break;
        }
        cur = dir.parent().map(Path::to_path_buf);
    }
    None
}

/// Human-readable project folder name for a move-boundary error (the folder's
/// last component, or its full path when it has none).
fn project_label(project_root: &Path) -> String {
    project_root
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| project_root.display().to_string())
}

fn uw_stem(path: &str) -> &str {
    let no_ext = path.strip_suffix(".uw").unwrap_or(path);
    no_ext.rsplit('/').next().unwrap_or(no_ext)
}

fn dir_contains_uw(dir: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            if !name.starts_with('.')
                && !matches!(name.as_str(), "target" | "node_modules")
                && dir_contains_uw(&path)
            {
                return true;
            }
        } else if path.extension().and_then(|e| e.to_str()) == Some("uw") {
            return true;
        }
    }
    false
}

fn write_lock_temp(lock_path: &Path, text: &str) -> Result<PathBuf, String> {
    write_lock_temp_with(lock_path, text, |file, text| {
        use std::io::Write as _;
        file.write_all(text.as_bytes()).and_then(|()| file.sync_all())
    })
}

/// Writes `text` into a uniquely named, exclusively created temporary file beside the lock
/// (`slots.lock.<pid>.<counter>.new`). A stale `slots.lock.new` left by an earlier crash can
/// never block a later move. On any failure the temporary file is removed again.
fn write_lock_temp_with<F>(lock_path: &Path, text: &str, write: F) -> Result<PathBuf, String>
where
    F: FnOnce(&mut std::fs::File, &str) -> std::io::Result<()>,
{
    use std::sync::atomic::{AtomicU64, Ordering};
    static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);
    let lock_s = lock_path.to_string_lossy().into_owned();
    ensure_write_allowed(&lock_s)?;
    let dir = lock_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    let file_name = lock_path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "slots.lock".to_owned());
    let mut created: Option<(PathBuf, std::fs::File)> = None;
    for _ in 0..1000u32 {
        let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let candidate = dir.join(format!("{file_name}.{}.{seq}.new", std::process::id()));
        let candidate_s = candidate.to_string_lossy().into_owned();
        ensure_write_allowed(&candidate_s)?;
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(file) => {
                created = Some((candidate, file));
                break;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => {
                return Err(format!(
                    "{candidate_s}: {e}; slots.lock yazılamadı, dosya taşınmadı"
                ))
            }
        }
    }
    let Some((fresh, mut file)) = created else {
        return Err(format!(
            "{lock_s}: geçici dosya adı bulunamadı; slots.lock yazılamadı, dosya taşınmadı"
        ));
    };
    let fresh_s = fresh.to_string_lossy().into_owned();
    if let Err(e) = write(&mut file, text) {
        drop(file);
        let _ = std::fs::remove_file(&fresh);
        return Err(format!("{fresh_s}: {e}; slots.lock yazılamadı, dosya taşınmadı"));
    }
    Ok(fresh)
}

/// Moves `slots.lock [modules]` entries for a renamed/moved `.uw` file (or a folder holding
/// `.uw` files), keeping each file's module name. The new lock text is written to a fresh
/// temporary file first; the caller swaps it in and rolls the file move back on failure.
fn plan_lock_update(
    old_abs: &Path,
    new_abs: &Path,
    core_root: &Path,
) -> Result<Option<LockUpdate>, String> {
    let core_root = core_root.to_path_buf();
    let old_is_dir = old_abs.is_dir();
    let Some(old_rel) = slash_rel(&core_root, old_abs).filter(|r| !r.is_empty()) else {
        return Ok(None);
    };
    let is_uw_file = !old_is_dir
        && old_rel
            .rsplit('/')
            .next()
            .is_some_and(|n| n.to_ascii_lowercase().ends_with(".uw"));
    let folder_has_uw = old_is_dir && dir_contains_uw(old_abs);
    if !is_uw_file && !folder_has_uw {
        return Ok(None);
    }
    let lock_path = core_root.join("slots.lock");
    match std::fs::metadata(&lock_path) {
        Ok(meta) if meta.is_file() => {}
        Ok(_) => return Err("slots.lock bir dosya değil; dosya taşınmadı".to_string()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("slots.lock okunamadı: {e}; dosya taşınmadı")),
    }
    let text = std::fs::read_to_string(&lock_path)
        .map_err(|e| format!("slots.lock okunamadı: {e}; dosya taşınmadı"))?;
    let mut lock = uw_core::slots::SlotLock::parse(&text)
        .map_err(|e| format!("{e}; dosya taşınmadı"))?;
    let new_rel = slash_rel(&core_root, new_abs).filter(|r| !r.is_empty());
    let legacy = lock.is_legacy();
    // (old lock key, new lock key, module name)
    let mut mappings: Vec<(String, String, String)> = Vec::new();

    if !old_is_dir {
        if legacy {
            let project_paths = crate::project_scan::project_uw_paths(&core_root);
            if !project_paths.iter().any(|p| p == &old_rel) {
                return Ok(None);
            }
            let Some(new_rel) = new_rel else {
                return Err("core proje dışına taşınamaz; dosya taşınmadı".to_string());
            };
            let old_part = uw_stem(&old_rel).to_string();
            for path in &project_paths {
                lock.set_module(path, uw_stem(path));
            }
            mappings.push((old_rel, new_rel, old_part));
        } else {
            let Some(part) = lock.module(&old_rel).map(str::to_owned) else {
                return Ok(None);
            };
            let Some(new_rel) = new_rel else {
                return Err("core proje dışına taşınamaz; dosya taşınmadı".to_string());
            };
            if lock.module(&new_rel).is_some() {
                return Err(format!(
                    "{new_rel} zaten slots.lock'ta kayıtlı; başka bir ad veya yer seçin (dosya taşınmadı)"
                ));
            }
            mappings.push((old_rel, new_rel, part));
        }
    } else if legacy {
        let project_paths = crate::project_scan::project_uw_paths(&core_root);
        let prefix = format!("{old_rel}/");
        let affected: Vec<String> = project_paths
            .iter()
            .filter(|p| p.starts_with(&prefix))
            .cloned()
            .collect();
        if affected.is_empty() {
            return Ok(None);
        }
        let Some(new_rel) = new_rel else {
            return Err("core proje dışına taşınamaz; dosya taşınmadı".to_string());
        };
        for path in &project_paths {
            lock.set_module(path, uw_stem(path));
        }
        for old_key in affected {
            let part = uw_stem(&old_key).to_string();
            let rest = old_key[old_rel.len()..].to_string();
            mappings.push((old_key, format!("{new_rel}{rest}"), part));
        }
    } else {
        let prefix = format!("{old_rel}/");
        let affected: Vec<(String, String)> = lock
            .modules()
            .filter(|(path, _)| path.starts_with(&prefix))
            .map(|(path, part)| (path.to_owned(), part.to_owned()))
            .collect();
        if affected.is_empty() {
            return Ok(None);
        }
        let Some(new_rel) = new_rel else {
            return Err("core proje dışına taşınamaz; dosya taşınmadı".to_string());
        };
        for (old_key, part) in affected {
            let rest = old_key[old_rel.len()..].to_string();
            mappings.push((old_key, format!("{new_rel}{rest}"), part));
        }
    }

    let old_keys: BTreeSet<String> = mappings.iter().map(|(old_key, _, _)| old_key.clone()).collect();
    for (_, new_key, _) in &mappings {
        if !old_keys.contains(new_key) && lock.module(new_key).is_some() {
            return Err(format!(
                "{new_key} zaten slots.lock'ta kayıtlı; başka bir ad veya yer seçin (dosya taşınmadı)"
            ));
        }
    }
    for (old_key, _, _) in &mappings {
        lock.remove_module(old_key);
    }
    for (_, new_key, part) in &mappings {
        if lock.module(new_key).is_some() {
            return Err(format!(
                "{new_key} zaten slots.lock'ta kayıtlı; başka bir ad veya yer seçin (dosya taşınmadı)"
            ));
        }
        lock.set_module(new_key, part);
    }
    let new_text = lock.to_text();
    if new_text == text {
        return Ok(None);
    }
    let fresh_path = write_lock_temp(&lock_path, &new_text)?;
    Ok(Some(LockUpdate {
        lock_path,
        fresh_path,
    }))
}

/// One project file whose import lines change in a rename/move: the original
/// text (read before the move) and the updated text, both already validated
/// by the parser. Nothing is written yet; [`stage_import_rewrites`] writes
/// them to temporary files beside the final targets.
struct PreparedImport {
    shown_before: String,
    path_after: PathBuf,
    original: String,
    updated: String,
}

/// A staged import rewrite: `new_temp_*` holds the updated text, `backup_*`
/// the original text, each created next to the target (or at the old place
/// when a folder move will carry it). The caller renames `new_temp_final`
/// over `path` only after the file move succeeded; a failure puts the backup
/// back and removes every remaining temporary file.
struct ImportRewrite {
    path: PathBuf,
    new_temp_created: PathBuf,
    new_temp_final: PathBuf,
    backup_created: PathBuf,
    backup_final: PathBuf,
    applied: bool,
}

/// Rewrites the import lines of one project file for moved modules, mirroring
/// `uw rename module` (`crates/uw_cli/src/core_build.rs`): only the dotted
/// path span changes, plus ` as <old bound>` when an unaliased import's bound
/// name would otherwise change. Comments, line order, BOM and CRLF stay
/// byte-for-byte; an explicit `as` alias is kept as written. Returns `None`
/// when no import names a moved module. The updated text must parse.
fn rewrite_import_lines(
    shown: &str,
    text: &str,
    every_path: &BTreeSet<String>,
    moved_new_dotted: &BTreeMap<String, String>,
) -> Result<Option<String>, String> {
    let feature = Path::new(shown)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("main");
    let parsed = uw_core::parse(feature, shown, text).map_err(|errors| {
        let first = errors
            .first()
            .map(|e| format!("{}:{}: {}", shown, e.line, e.message))
            .unwrap_or_else(|| shown.to_owned());
        format!("{first}; import satırları güncellenemedi, dosya taşınmadı")
    })?;
    let mut edits: Vec<(usize, usize, String)> = Vec::new();
    for import in &parsed.imports {
        let parts: Vec<&str> = import.path.parts.iter().map(|p| p.text.as_str()).collect();
        if parts.is_empty() || parts.first() == Some(&"std") {
            continue;
        }
        // Same resolution as `uw_cli::core_build::resolve_import`: direct from
        // the project root first, then the older `features/...` path.
        let direct = format!("{}.uw", parts.join("/"));
        let resolved = if every_path.contains(&direct) {
            Some(direct)
        } else {
            let legacy = format!("features/{direct}");
            if every_path.contains(&legacy) {
                Some(legacy)
            } else {
                None
            }
        };
        let Some(old_file) = resolved else {
            continue;
        };
        let Some(new_dotted) = moved_new_dotted.get(&old_file) else {
            continue;
        };
        let new_bound = new_dotted.rsplit('.').next().unwrap_or(new_dotted.as_str());
        let replacement = match &import.alias {
            Some(_) => new_dotted.clone(),
            None => {
                let old_bound = import.bound_name().unwrap_or("");
                if old_bound == new_bound {
                    new_dotted.clone()
                } else {
                    format!("{new_dotted} as {old_bound}")
                }
            }
        };
        let (start, end) = (import.path.span.start, import.path.span.end);
        if start > end || end > text.len() || !text.is_char_boundary(start) || !text.is_char_boundary(end) {
            return Err(format!(
                "{shown}: import satırının konumu dosya dışında; dosya taşınmadı"
            ));
        }
        edits.push((start, end, replacement));
    }
    if edits.is_empty() {
        return Ok(None);
    }
    edits.sort_by_key(|(start, _, _)| *start);
    for pair in edits.windows(2) {
        if pair[0].1 > pair[1].0 {
            return Err(format!(
                "{shown}: import satırları çakışıyor; dosya taşınmadı"
            ));
        }
    }
    let mut out = text.to_owned();
    for (start, end, replacement) in edits.into_iter().rev() {
        out.replace_range(start..end, &replacement);
    }
    if let Err(errors) = uw_core::parse(feature, shown, &out) {
        let first = errors
            .first()
            .map(|e| format!("{}:{}: {}", shown, e.line, e.message))
            .unwrap_or_else(|| shown.to_owned());
        return Err(format!(
            "{shown}: import satırı güncellenince ayrıştırılamıyor ({first}); dosya taşınmadı"
        ));
    }
    Ok(Some(out))
}

/// Prepares every import rewrite for moving `old_abs` to `new_abs` inside the
/// core project at `core_root`: rewrites project files that import a moved
/// `.uw` file (a folder move also rewrites moved files' own imports), matching
/// the exact dots-to-slashes path the new file will have. Reads and parses
/// all files before anything is written; any error leaves everything as is.
fn plan_import_rewrites(
    core_root: &Path,
    old_abs: &Path,
    new_abs: &Path,
) -> Result<Vec<PreparedImport>, String> {
    let project_paths = crate::project_scan::project_uw_paths(core_root);
    let Some(old_rel) = slash_rel(core_root, old_abs).filter(|r| !r.is_empty()) else {
        return Ok(Vec::new());
    };
    let Some(new_rel) = slash_rel(core_root, new_abs).filter(|r| !r.is_empty()) else {
        return Ok(Vec::new());
    };
    let old_is_dir = old_abs.is_dir();
    // (old shown path, new shown path) for every moved project `.uw` file.
    let mut moved: Vec<(String, String)> = Vec::new();
    if old_is_dir {
        let prefix = format!("{old_rel}/");
        for path in &project_paths {
            if let Some(rest) = path.strip_prefix(&prefix) {
                moved.push((path.clone(), format!("{new_rel}/{rest}")));
            }
        }
    } else if project_paths.iter().any(|path| path == &old_rel) {
        moved.push((old_rel.clone(), new_rel.clone()));
    }
    if moved.is_empty() {
        return Ok(Vec::new());
    }
    let every_path: BTreeSet<String> = project_paths.iter().cloned().collect();
    let moved_new_dotted: BTreeMap<String, String> = moved
        .iter()
        .map(|(old, new)| {
            (
                old.clone(),
                new.strip_suffix(".uw").unwrap_or(new).replace('/', "."),
            )
        })
        .collect();
    let mut rewrites = Vec::new();
    for shown in &project_paths {
        let source_path = core_root.join(shown);
        let text = std::fs::read_to_string(&source_path)
            .map_err(|e| format!("{shown}: okunamadı ({e}); dosya taşınmadı"))?;
        let Some(updated) = rewrite_import_lines(shown, &text, &every_path, &moved_new_dotted)?
        else {
            continue;
        };
        if updated == text {
            continue;
        }
        let shown_after = moved
            .iter()
            .find(|(old, _)| old == shown)
            .map(|(_, new)| new.clone())
            .unwrap_or_else(|| shown.clone());
        rewrites.push(PreparedImport {
            shown_before: shown.clone(),
            path_after: core_root.join(shown_after),
            original: text,
            updated,
        });
    }
    Ok(rewrites)
}

/// Creates a uniquely named, exclusively created temporary file holding
/// `bytes` in `stage_dir`, returning `(created path, final path after a folder
/// move)`. Existing files are never overwritten or followed.
fn create_stage_temp(
    stage_dir: &Path,
    final_parent: &Path,
    target_name: &str,
    tag: &str,
    bytes: &[u8],
) -> Result<(PathBuf, PathBuf), String> {
    use std::io::Write as _;
    use std::sync::atomic::{AtomicU64, Ordering};
    static STAGE_COUNTER: AtomicU64 = AtomicU64::new(0);
    for _ in 0..1000u32 {
        let seq = STAGE_COUNTER.fetch_add(1, Ordering::Relaxed);
        let name = format!(
            ".{target_name}.uw-rename-{tag}-{}-{seq}.tmp",
            std::process::id()
        );
        let candidate = stage_dir.join(&name);
        let candidate_s = candidate.to_string_lossy().into_owned();
        ensure_write_allowed(&candidate_s)?;
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(mut file) => {
                let written = file.write_all(bytes).and_then(|()| file.sync_all());
                drop(file);
                if let Err(e) = written {
                    let _ = std::fs::remove_file(&candidate);
                    return Err(format!(
                        "{candidate_s}: {e}; geçici dosya yazılamadı, dosya taşınmadı"
                    ));
                }
                return Ok((candidate, final_parent.join(&name)));
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => {
                return Err(format!(
                    "{candidate_s}: {e}; geçici dosya açılamadı, dosya taşınmadı"
                ))
            }
        }
    }
    Err(format!(
        "{}: geçici dosya adı bulunamadı; dosya taşınmadı",
        stage_dir.display()
    ))
}

/// Stages one prepared import rewrite as two temporary files (new text and a
/// backup of the original). A target whose final folder already exists is
/// staged beside it; a file inside a moved folder is staged at its old place
/// so the folder rename carries the temporary files with it.
fn stage_import_rewrite(
    prepared: &PreparedImport,
    core_root: &Path,
) -> Result<ImportRewrite, String> {
    let target = &prepared.path_after;
    let target_parent = target
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .unwrap_or_else(|| core_root.to_path_buf());
    let target_name = target
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "dosya.uw".to_owned());
    let (stage_dir, final_parent) = if target_parent.is_dir() {
        (target_parent.clone(), target_parent)
    } else {
        let old_path = core_root.join(&prepared.shown_before);
        let old_parent = old_path
            .parent()
            .map(Path::to_path_buf)
            .ok_or_else(|| format!("{}: klasör bulunamadı; dosya taşınmadı", prepared.shown_before))?;
        (old_parent, target_parent)
    };
    ensure_write_allowed(&target.to_string_lossy())?;
    let (new_temp_created, new_temp_final) = create_stage_temp(
        &stage_dir,
        &final_parent,
        &target_name,
        "new",
        prepared.updated.as_bytes(),
    )?;
    let (backup_created, backup_final) = match create_stage_temp(
        &stage_dir,
        &final_parent,
        &target_name,
        "old",
        prepared.original.as_bytes(),
    ) {
        Ok(pair) => pair,
        Err(e) => {
            let _ = std::fs::remove_file(&new_temp_created);
            let _ = std::fs::remove_file(&new_temp_final);
            return Err(e);
        }
    };
    Ok(ImportRewrite {
        path: target.clone(),
        new_temp_created,
        new_temp_final,
        backup_created,
        backup_final,
        applied: false,
    })
}

/// Stages every prepared import rewrite; if one cannot be staged, the temps
/// already written are removed and nothing is left behind.
fn stage_import_rewrites(
    prepared: &[PreparedImport],
    core_root: &Path,
) -> Result<Vec<ImportRewrite>, String> {
    let mut out = Vec::with_capacity(prepared.len());
    for item in prepared {
        match stage_import_rewrite(item, core_root) {
            Ok(rewrite) => out.push(rewrite),
            Err(e) => {
                for staged in &out {
                    cleanup_import_temps(staged);
                }
                return Err(e);
            }
        }
    }
    Ok(out)
}

/// Removes every temporary file an edit may have created (both the place it
/// was created and the place a folder move would have carried it to).
fn cleanup_import_temps(edit: &ImportRewrite) {
    let _ = std::fs::remove_file(&edit.new_temp_created);
    let _ = std::fs::remove_file(&edit.new_temp_final);
    let _ = std::fs::remove_file(&edit.backup_created);
    let _ = std::fs::remove_file(&edit.backup_final);
}

/// Renames each staged updated text over its target. Stops at the first
/// failure; the caller rolls back the edits already applied.
fn apply_import_rewrites(rewrites: &mut [ImportRewrite]) -> Result<(), (String, String)> {
    for edit in rewrites.iter_mut() {
        match std::fs::rename(&edit.new_temp_final, &edit.path) {
            Ok(()) => edit.applied = true,
            Err(e) => return Err((edit.path.display().to_string(), e.to_string())),
        }
    }
    Ok(())
}

/// Puts the original text back for every applied import edit (newest first,
/// by renaming the staged backup over it) and removes every temporary file
/// not needed anymore. A failed restore leaves its backup in place and is
/// reported, so the original text is never lost.
fn rollback_import_rewrites(rewrites: &mut [ImportRewrite]) -> Vec<String> {
    let mut errors = Vec::new();
    for edit in rewrites.iter_mut().rev() {
        if !edit.applied {
            continue;
        }
        match std::fs::rename(&edit.backup_final, &edit.path) {
            Ok(()) => edit.applied = false,
            Err(e) => errors.push(format!(
                "{}: önceki içerik geri konamadı ({e}); özgün içerik {} dosyasında korunuyor",
                edit.path.display(),
                edit.backup_final.display()
            )),
        }
    }
    for edit in rewrites.iter() {
        if edit.applied {
            continue; // its backup still holds the original text
        }
        cleanup_import_temps(edit);
    }
    errors
}

/// Removes the backup temps after every edit and the lock update succeeded.
fn cleanup_import_backups(rewrites: &[ImportRewrite]) {
    for edit in rewrites {
        let _ = std::fs::remove_file(&edit.backup_created);
        let _ = std::fs::remove_file(&edit.backup_final);
        let _ = std::fs::remove_file(&edit.new_temp_created);
        let _ = std::fs::remove_file(&edit.new_temp_final);
    }
}

/// Tries to put a moved file/folder back at its old path after a later step
/// failed; never overwrites a distinct item that appeared at the old path.
fn roll_back_file_move(new_p: &Path, old_p: &Path, new_name: &str) -> String {
    let distinct_at_old = if old_p.exists() {
        match (old_p.canonicalize(), new_p.canonicalize()) {
            (Ok(old_canon), Ok(new_canon)) => old_canon != new_canon,
            _ => true,
        }
    } else {
        false
    };
    if distinct_at_old {
        return "; eski konumda başka bir dosya veya klasör var, dosya geri alınamadı".to_string();
    }
    match std::fs::rename(new_p, old_p) {
        Ok(()) => "; dosya taşınmadı, eski yerinde kaldı".to_string(),
        Err(back) => format!(
            "; dosya geri alınamadı ({back}), {new_name} dosyasını eski yerine elle taşıyın"
        ),
    }
}

pub(crate) fn rename_entry_inner(
    old_path: &str,
    new_path: &str,
    workspace_root: &str,
) -> Result<(), String> {
    let old_t = old_path.trim();
    let new_t = new_path.trim();
    if old_t.is_empty() || new_t.is_empty() {
        return Err("dosya yolu boş olamaz".to_string());
    }
    ensure_write_allowed(old_t)?;
    ensure_write_allowed(new_t)?;
    let old_p = Path::new(old_t);
    let new_p = Path::new(new_t);
    let (canon_root, canon_old) = ensure_strictly_inside_workspace(old_p, workspace_root)?;

    let new_parent = new_p
        .parent()
        .ok_or_else(|| format!("hedef klasör bulunamadı: {new_t}"))?;
    let canon_new_parent = new_parent
        .canonicalize()
        .map_err(|e| format!("hedef klasör geçersiz: {e}"))?;
    if !canon_new_parent.starts_with(&canon_root) {
        return Err("hedef yol çalışma alanı dışına çıkamaz".to_string());
    }
    let Some(new_name) = new_p.file_name().and_then(|s| s.to_str()) else {
        return Err("geçersiz hedef adı".to_string());
    };
    if new_name.is_empty() || new_name == "." || new_name == ".." {
        return Err("geçersiz hedef adı".to_string());
    }
    if old_p == new_p {
        return Ok(());
    }
    // Allow case-only rename on Windows, but block overwriting a distinct existing file/dir.
    let same_ci = old_t.eq_ignore_ascii_case(new_t);
    if !same_ci && new_p.exists() {
        return Err(format!("hedef zaten mevcut: {new_name}"));
    }
    let new_abs = canon_new_parent.join(new_name);
    if canon_old.is_dir() && new_abs.starts_with(&canon_old) {
        return Err("bir klasör kendi içine taşınamaz".to_string());
    }
    // Moving a whole project folder keeps its identity (lock keys stay relative
    // to its own root). Any other move must stay inside the same core project:
    // crossing into/out of another project would put the wrong lock entries in
    // the wrong `slots.lock`, so it is refused before anything is touched.
    let old_is_project_root = canon_old.is_dir() && canon_old.join("main.uw").is_file();
    let core_root = if old_is_project_root {
        None
    } else {
        find_core_project_root(&canon_old, &canon_root)
    };
    if let Some(project_root) = &core_root {
        let dest_root = nearest_project_root(&canon_new_parent, &canon_root);
        if dest_root.as_deref() != Some(project_root.as_path()) {
            let old_rel = slash_rel(project_root, &canon_old).unwrap_or_default();
            let old_label = project_label(project_root);
            let message = match dest_root {
                Some(other) => format!(
                    "taşıma proje sınırını geçemez: “{old_rel}” “{old_label}” projesine ait, hedef “{}” ayrı projesinin içinde; dosya taşınmadı",
                    project_label(&other)
                ),
                None => format!(
                    "taşıma proje sınırını geçemez: “{old_rel}” “{old_label}” projesinin dışına çıkamaz; dosya taşınmadı"
                ),
            };
            return Err(message);
        }
    }
    // Prepare everything before touching the project: every rewritten import
    // (parsed and validated) and the new `slots.lock` text, then stage them in
    // temporary files. A failure at any step leaves the project as it was.
    let prepared_imports = match &core_root {
        Some(root) => plan_import_rewrites(root, &canon_old, &new_abs)?,
        None => Vec::new(),
    };
    let pending_lock = match &core_root {
        Some(root) => plan_lock_update(&canon_old, &new_abs, root)?,
        None => None,
    };
    let mut rewrites = match &core_root {
        Some(root) => match stage_import_rewrites(&prepared_imports, root) {
            Ok(rewrites) => rewrites,
            Err(e) => {
                if let Some(update) = &pending_lock {
                    let _ = std::fs::remove_file(&update.fresh_path);
                }
                return Err(e);
            }
        },
        None => Vec::new(),
    };
    if let Err(e) = std::fs::rename(old_p, new_p) {
        if let Some(update) = &pending_lock {
            let _ = std::fs::remove_file(&update.fresh_path);
        }
        for edit in &rewrites {
            cleanup_import_temps(edit);
        }
        return Err(format!("yeniden adlandırılamadı: {e}"));
    }
    if let Err((shown, e)) = apply_import_rewrites(&mut rewrites) {
        let mut message = format!("{shown}: import satırı güncellenemedi: {e}");
        let restore_errors = rollback_import_rewrites(&mut rewrites);
        if !restore_errors.is_empty() {
            message.push_str(&format!(
                "; import satırları geri alınamadı: {}",
                restore_errors.join(" | ")
            ));
        }
        if let Some(update) = &pending_lock {
            let _ = std::fs::remove_file(&update.fresh_path);
        }
        message.push_str(&roll_back_file_move(new_p, old_p, new_name));
        return Err(message);
    }
    if let Some(update) = pending_lock {
        if let Err(e) = std::fs::rename(&update.fresh_path, &update.lock_path) {
            let _ = std::fs::remove_file(&update.fresh_path);
            let mut message = format!("slots.lock güncellenemedi: {e}");
            let restore_errors = rollback_import_rewrites(&mut rewrites);
            if !restore_errors.is_empty() {
                message.push_str(&format!(
                    "; import satırları geri alınamadı: {}",
                    restore_errors.join(" | ")
                ));
            }
            message.push_str(&roll_back_file_move(new_p, old_p, new_name));
            return Err(message);
        }
    }
    cleanup_import_backups(&rewrites);
    Ok(())
}

#[tauri::command]
pub(crate) fn rename_entry(
    old_path: String,
    new_path: String,
    workspace_root: String,
) -> Result<(), String> {
    rename_entry_inner(&old_path, &new_path, &workspace_root)
}

/// Converts a project-relative `.uw` path into the module path `main.uw` imports:
/// `features/x.uw` -> `x`, `a/b/x.uw` -> `a.b.x`, `lib/sight.uw` -> `lib.sight`.
fn file_rel_to_import_module(file_rel: &str) -> Option<String> {
    let norm = file_rel.replace('\\', "/");
    let norm = norm.trim_start_matches("./");
    let file_name = norm.rsplit('/').next().unwrap_or(norm);
    if !file_name.to_ascii_lowercase().ends_with(".uw") {
        return None;
    }
    let no_ext = &norm[..norm.len() - 3];
    let stripped = no_ext.strip_prefix("features/").unwrap_or(no_ext);
    let module_ref = stripped.replace('/', ".");
    if module_ref.is_empty() || module_ref.split('.').any(|part| part.is_empty()) {
        return None;
    }
    Some(module_ref)
}

/// Adds `import <module_ref>` to `main.uw` inside `project_root` (never touching comments,
/// other lines, line order, CRLF or BOM). No-op for a legacy `mod` main, an already imported
/// module path (plain or aliased), or a missing main.uw. A bound-name clash gets
/// `as <folder>_<name>` (e.g. `deneme.stamina` -> `as deneme_stamina`). The updated text is
/// validated with `uw_core::parse` before the atomic write.
fn ensure_main_import_for_module_inner(project_root: &Path, module_ref: &str) -> Result<bool, String> {
    let main_path = project_root.join("main.uw");
    if !main_path.is_file() {
        return Ok(false);
    }
    ensure_write_allowed(&main_path.to_string_lossy())?;
    let source = std::fs::read_to_string(&main_path)
        .map_err(|e| format!("main.uw okunamadı: {e}"))?;
    let (bom, body) = match source.strip_prefix('\u{feff}') {
        Some(rest) => ("\u{feff}", rest),
        None => ("", source.as_str()),
    };
    let is_legacy = body.lines().any(|l| l.trim_start().starts_with("mod "));
    if is_legacy {
        return Ok(false);
    }
    let parsed = match uw_core::parse("main", "main.uw", body) {
        Ok(parsed) => parsed,
        Err(errs) => {
            let first = errs
                .first()
                .map(|e| e.message.clone())
                .unwrap_or_else(|| "sözdizimi hatası".to_owned());
            return Err(format!("main.uw import güncellemesi ayrıştırılamadı: {first}"));
        }
    };
    // Same module path already imported, whether plain or aliased.
    let already_imported = parsed.imports.iter().any(|import| {
        import
            .path
            .parts
            .iter()
            .map(|part| part.text.as_str())
            .collect::<Vec<_>>()
            .join(".")
            == module_ref
    });
    if already_imported {
        return Ok(false);
    }
    // Last part clashes with another import's bound name -> alias as `<folder>_<name>`.
    let parts: Vec<&str> = module_ref.split('.').collect();
    let last_part = parts.last().copied().unwrap_or(module_ref);
    let taken: BTreeSet<&str> = parsed
        .imports
        .iter()
        .filter_map(|import| import.bound_name())
        .collect();
    let import_stmt = if taken.contains(last_part) {
        let base = if parts.len() > 1 {
            parts.join("_")
        } else {
            last_part.to_owned()
        };
        let mut alias = base.clone();
        let mut n = 2;
        while alias == last_part || taken.contains(alias.as_str()) {
            alias = format!("{base}_{n}");
            n += 1;
        }
        format!("import {module_ref} as {alias}")
    } else {
        format!("import {module_ref}")
    };
    // Insert right after the last existing top-level import line (or at the top).
    let newline = if body.contains("\r\n") { "\r\n" } else { "\n" };
    let mut out_lines: Vec<String> = body.split_inclusive('\n').map(str::to_owned).collect();
    let after = parsed
        .imports
        .last()
        .map(|import| import.path.span.line as usize)
        .unwrap_or(0)
        .min(out_lines.len());
    if after > 0 && !out_lines[after - 1].ends_with('\n') {
        out_lines[after - 1].push_str(newline);
    }
    out_lines.insert(after, format!("{import_stmt}{newline}"));
    let next = format!("{bom}{}", out_lines.concat());
    if let Err(errs) = uw_core::parse("main", "main.uw", &next) {
        let first = errs
            .first()
            .map(|e| e.message.clone())
            .unwrap_or_else(|| "sözdizimi hatası".to_owned());
        return Err(format!("main.uw import güncellemesi ayrıştırılamadı: {first}"));
    }
    write_text_atomically(&main_path, &next)?;
    Ok(true)
}

/// Removes the `import <module_ref>` line for `module_ref` from `project_root/main.uw`.
/// Leaves comments, every other line, line order, CRLF/LF and BOM untouched; a trailing
/// comment on the removed import line stays on its line. Returns true only when a line
/// changed. The updated text is validated with `uw_core::parse` before the atomic write.
fn remove_main_import_for_module_inner(
    project_root: &Path,
    module_ref: &str,
) -> Result<bool, String> {
    let main_path = project_root.join("main.uw");
    if !main_path.is_file() {
        return Ok(false);
    }
    ensure_write_allowed(&main_path.to_string_lossy())?;
    let source = std::fs::read_to_string(&main_path)
        .map_err(|e| format!("main.uw okunamadı: {e}"))?;
    let (bom, body) = match source.strip_prefix('\u{feff}') {
        Some(rest) => ("\u{feff}", rest),
        None => ("", source.as_str()),
    };
    let parsed = match uw_core::parse("main", "main.uw", body) {
        Ok(parsed) => parsed,
        Err(errs) => {
            let first = errs
                .first()
                .map(|e| e.message.clone())
                .unwrap_or_else(|| "sözdizimi hatası".to_owned());
            return Err(format!("main.uw import güncellemesi ayrıştırılamadı: {first}"));
        }
    };
    let matching: Vec<&uw_core::ast::Import> = parsed
        .imports
        .iter()
        .filter(|import| {
            import
                .path
                .parts
                .iter()
                .map(|part| part.text.as_str())
                .collect::<Vec<_>>()
                .join(".")
                == module_ref
        })
        .collect();
    if matching.is_empty() {
        return Ok(false);
    }
    let mut line_starts: Vec<usize> = Vec::new();
    let mut next_line = 0usize;
    for line in body.split_inclusive('\n') {
        line_starts.push(next_line);
        next_line += line.len();
    }
    if next_line != body.len() {
        return Err("main.uw satırları çözümlenemedi; dosya değiştirilmedi".to_string());
    }
    // Line index -> byte range of the import statement to drop.
    let mut removals: BTreeMap<usize, (usize, usize)> = BTreeMap::new();
    for import in &matching {
        let line_idx = import.path.span.line.saturating_sub(1) as usize;
        let start = *line_starts.get(line_idx).ok_or_else(|| {
            "main.uw import satırı bulunamadı; dosya değiştirilmedi".to_string()
        })?;
        let end = line_starts.get(line_idx + 1).copied().unwrap_or(body.len());
        let raw_line = &body[start..end];
        let content_len = if raw_line.ends_with("\r\n") {
            raw_line.len() - 2
        } else if raw_line.ends_with('\n') {
            raw_line.len() - 1
        } else {
            raw_line.len()
        };
        let stmt_end = import
            .alias
            .as_ref()
            .map(|alias| alias.span.end)
            .unwrap_or(import.path.span.end);
        let content_end = start + content_len;
        if stmt_end < start || stmt_end > content_end {
            return Err("main.uw import konumu geçersiz; dosya değiştirilmedi".to_string());
        }
        let rest = &body[stmt_end..content_end];
        if rest.trim().is_empty() {
            // No trailing comment: drop the whole line including its line ending, so
            // add -> remove returns byte-for-byte to the original file.
            removals.insert(line_idx, (start, end));
        } else {
            // Keep a trailing comment on its line; drop only `import …` itself.
            let leading = body[start..content_end]
                .bytes()
                .take_while(|b| *b == b' ' || *b == b'\t')
                .count();
            removals.insert(line_idx, (start + leading, stmt_end));
        }
    }
    let mut out = String::with_capacity(body.len());
    let mut cursor = 0usize;
    for (del_start, del_end) in removals.values() {
        if *del_start < cursor || *del_start > *del_end || *del_end > body.len() {
            return Err("main.uw import aralıkları çakıştı; dosya değiştirilmedi".to_string());
        }
        out.push_str(&body[cursor..*del_start]);
        cursor = *del_end;
    }
    out.push_str(&body[cursor..]);
    let next = format!("{bom}{out}");
    if let Err(errs) = uw_core::parse("main", "main.uw", &next) {
        let first = errs
            .first()
            .map(|e| e.message.clone())
            .unwrap_or_else(|| "sözdizimi hatası".to_owned());
        return Err(format!("main.uw import güncellemesi ayrıştırılamadı: {first}"));
    }
    write_text_atomically(&main_path, &next)?;
    Ok(true)
}

/// Ensures the project `main.uw` imports `file_rel` (relative to `project_root`). Only
/// project `.uw` files (not `main.uw`, hidden/target folders or non-uw files) are considered.
pub(crate) fn ensure_project_file_import_inner(
    project_root: &Path,
    file_rel: &str,
) -> Result<bool, String> {
    let norm = file_rel.replace('\\', "/");
    let trimmed = norm.trim_start_matches("./");
    if trimmed.is_empty() {
        return Ok(false);
    }
    if trimmed
        .split('/')
        .any(|part| part.is_empty() || part.starts_with('.') || matches!(part, "target" | "node_modules"))
    {
        return Ok(false);
    }
    let file_name = trimmed.rsplit('/').next().unwrap_or(trimmed);
    if file_name.eq_ignore_ascii_case("main.uw") {
        return Ok(false);
    }
    let Some(module_ref) = file_rel_to_import_module(trimmed) else {
        return Ok(false);
    };
    if !project_root.join(trimmed).is_file() {
        return Ok(false);
    }
    ensure_main_import_for_module_inner(project_root, &module_ref)
}

/// Removes the `import` line for `file_rel` (relative to `project_root`) from that project's
/// `main.uw`, mirroring [`ensure_project_file_import_inner`]. Non-project files and `main.uw`
/// itself are a no-op; comments, line order, CRLF/LF and BOM are preserved.
pub(crate) fn remove_project_file_import_inner(
    project_root: &Path,
    file_rel: &str,
) -> Result<bool, String> {
    let norm = file_rel.replace('\\', "/");
    let trimmed = norm.trim_start_matches("./");
    if trimmed.is_empty() {
        return Ok(false);
    }
    if trimmed
        .split('/')
        .any(|part| part.is_empty() || part.starts_with('.') || matches!(part, "target" | "node_modules"))
    {
        return Ok(false);
    }
    let file_name = trimmed.rsplit('/').next().unwrap_or(trimmed);
    if file_name.eq_ignore_ascii_case("main.uw") {
        return Ok(false);
    }
    let Some(module_ref) = file_rel_to_import_module(trimmed) else {
        return Ok(false);
    };
    if !project_root.join(trimmed).is_file() {
        return Ok(false);
    }
    remove_main_import_for_module_inner(project_root, &module_ref)
}

/// Explorer "new .uw file" helper: finds the nearest core project root containing the
/// created file inside `workspace_root` and ensures that project's `main.uw` imports it.
pub(crate) fn ensure_file_import_inner(workspace_root: &str, file_path: &str) -> Result<bool, String> {
    let root_str = workspace_root.trim();
    if root_str.is_empty() {
        return Err("çalışma alanı kökü boş olamaz".to_string());
    }
    let canon_root = Path::new(root_str)
        .canonicalize()
        .map_err(|e| format!("çalışma alanı açılamadı: {e}"))?;
    if !canon_root.is_dir() {
        return Err("çalışma alanı bir klasör değil".to_string());
    }
    let path_str = file_path.trim();
    if path_str.is_empty() {
        return Err("dosya yolu boş olamaz".to_string());
    }
    let canon_file = Path::new(path_str)
        .canonicalize()
        .map_err(|e| format!("{path_str}: {e}"))?;
    if !canon_file.starts_with(&canon_root) {
        return Err("işlem yalnızca açık çalışma alanı içindeki dosyalar için izinlidir".to_string());
    }
    if !canon_file.is_file() {
        return Ok(false);
    }
    let Some(core_root) = find_core_project_root(&canon_file, &canon_root) else {
        return Ok(false);
    };
    let Some(rel) = slash_rel(&core_root, &canon_file).filter(|r| !r.is_empty()) else {
        return Ok(false);
    };
    ensure_project_file_import_inner(&core_root, &rel)
}

#[tauri::command]
pub(crate) async fn ensure_file_import(root: String, path: String) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || ensure_file_import_inner(&root, &path))
        .await
        .map_err(|e| format!("import task panicked: {e}"))?
}

/// Explorer context-menu helper: the counterpart of [`ensure_file_import_inner`]. Finds the
/// nearest core project root for the file and removes its `import` line from that main.uw.
pub(crate) fn remove_file_import_inner(workspace_root: &str, file_path: &str) -> Result<bool, String> {
    let root_str = workspace_root.trim();
    if root_str.is_empty() {
        return Err("çalışma alanı kökü boş olamaz".to_string());
    }
    let canon_root = Path::new(root_str)
        .canonicalize()
        .map_err(|e| format!("çalışma alanı açılamadı: {e}"))?;
    if !canon_root.is_dir() {
        return Err("çalışma alanı bir klasör değil".to_string());
    }
    let path_str = file_path.trim();
    if path_str.is_empty() {
        return Err("dosya yolu boş olamaz".to_string());
    }
    let canon_file = Path::new(path_str)
        .canonicalize()
        .map_err(|e| format!("{path_str}: {e}"))?;
    if !canon_file.starts_with(&canon_root) {
        return Err("işlem yalnızca açık çalışma alanı içindeki dosyalar için izinlidir".to_string());
    }
    if !canon_file.is_file() {
        return Ok(false);
    }
    let Some(core_root) = find_core_project_root(&canon_file, &canon_root) else {
        return Ok(false);
    };
    let Some(rel) = slash_rel(&core_root, &canon_file).filter(|r| !r.is_empty()) else {
        return Ok(false);
    };
    remove_project_file_import_inner(&core_root, &rel)
}

#[tauri::command]
pub(crate) async fn remove_file_import(root: String, path: String) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || remove_file_import_inner(&root, &path))
        .await
        .map_err(|e| format!("import task panicked: {e}"))?
}

#[tauri::command]
pub(crate) fn reveal_in_explorer(path: String) -> Result<(), String> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err("yol boş olamaz".to_string());
    }
    let p = Path::new(trimmed);
    if !p.exists() {
        return Err(format!("yol bulunamadı: {trimmed}"));
    }
    #[cfg(target_os = "windows")]
    {
        let mut cmd = Command::new("explorer.exe");
        if p.is_file() {
            cmd.arg(format!("/select,{}", p.display()));
        } else {
            cmd.arg(p);
        }
        cmd.spawn().map_err(|e| format!("Gezgin açılamadı: {e}"))?;
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg("-R")
            .arg(p)
            .spawn()
            .map_err(|e| format!("Finder açılamadı: {e}"))?;
        Ok(())
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let target = if p.is_dir() {
            p
        } else {
            p.parent().unwrap_or(p)
        };
        Command::new("xdg-open")
            .arg(target)
            .spawn()
            .map_err(|e| format!("Dosya yöneticisi açılamadı: {e}"))?;
        Ok(())
    }
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct EcosystemStatus {
    studio_version: String,
    studio_path: String,
    uw_version: Option<String>,
    uw_path: Option<String>,
    channel: String,
    install_bin_dir: String,
    in_path: bool,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct EcosystemUpdateInfo {
    current: String,
    latest: Option<String>,
    update_available: bool,
    url: String,
    error: Option<String>,
}

fn uw_install_bin_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("LOCALAPPDATA")
            .map(|v| PathBuf::from(v).join("UW").join("bin"))
            .unwrap_or_else(|| PathBuf::from(r"C:\UW\bin"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        std::env::var_os("HOME")
            .map(|v| PathBuf::from(v).join(".local").join("bin"))
            .unwrap_or_else(|| PathBuf::from("/usr/local/bin"))
    }
}

fn path_env_contains(dir: &Path) -> bool {
    let target = dir.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_ascii_lowercase();
    let path_var = std::env::var("PATH").unwrap_or_default();
    path_var.split(if cfg!(windows) { ';' } else { ':' }).any(|seg| {
        seg.trim().replace('/', "\\").trim_end_matches('\\').to_ascii_lowercase() == target
    })
}

fn swap_copy_binary(src: &Path, dst: &Path) -> Result<(), String> {
    if let Ok(a) = src.canonicalize() {
        if let Ok(b) = dst.canonicalize() {
            if a == b {
                return Ok(());
            }
        }
    }
    let old = dst.with_extension("old.exe");
    let _ = std::fs::remove_file(&old);
    if dst.exists() {
        let _ = std::fs::rename(dst, &old);
    }
    std::fs::copy(src, dst)
        .map(|_| ())
        .map_err(|e| format!("{} -> {} kopyalanamadı: {e}", src.display(), dst.display()))
}

#[tauri::command]
pub(crate) fn ecosystem_status() -> Result<EcosystemStatus, String> {
    let studio_exe = std::env::current_exe().unwrap_or_default();
    let channel = if studio_exe.components().any(|c| c.as_os_str() == "target") {
        "dev".to_string()
    } else {
        "release".to_string()
    };
    let uw_path = locate_uw_inner().ok();
    let uw_version = uw_path.as_deref().and_then(|exe| {
        let mut cmd = Command::new(exe);
        cmd.arg("--version")
            .env("UW_NO_SELF_UPDATE", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        hide_window(&mut cmd);
        let out = cmd.output().ok()?;
        if !out.status.success() {
            return None;
        }
        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if s.is_empty() { None } else { Some(s) }
    });
    let bin_dir = uw_install_bin_dir();
    let in_path = path_env_contains(&bin_dir) && bin_dir.join(if cfg!(windows) { "uw.exe" } else { "uw" }).is_file();
    Ok(EcosystemStatus {
        studio_version: env!("CARGO_PKG_VERSION").to_string(),
        studio_path: studio_exe.display().to_string(),
        uw_version,
        uw_path,
        channel,
        install_bin_dir: bin_dir.display().to_string(),
        in_path,
    })
}

#[tauri::command]
pub(crate) fn install_ecosystem_to_path() -> Result<String, String> {
    let bin_dir = uw_install_bin_dir();
    std::fs::create_dir_all(&bin_dir)
        .map_err(|e| format!("kurulum klasörü açılamadı ({}): {e}", bin_dir.display()))?;

    let uw_src = PathBuf::from(locate_uw_inner()?);
    let uw_dst = bin_dir.join(if cfg!(windows) { "uw.exe" } else { "uw" });
    swap_copy_binary(&uw_src, &uw_dst)?;

    if let Ok(studio_src) = std::env::current_exe() {
        let studio_dst = bin_dir.join(if cfg!(windows) { "uw-studio.exe" } else { "uw-studio" });
        let _ = swap_copy_binary(&studio_src, &studio_dst);
    }

    #[cfg(target_os = "windows")]
    {
        let bin_str = bin_dir.to_string_lossy().replace('\'', "''");
        let ps_script = format!(
            "$target = '{bin_str}'; \
             $cur = [Environment]::GetEnvironmentVariable('Path', 'User'); \
             $parts = @(); \
             if ($cur) {{ $parts = $cur -split ';' | Where-Object {{ $_.Trim() -ne '' }} }}; \
             $has = $false; \
             foreach ($p in $parts) {{ if ($p.Trim().TrimEnd('\\').ToLowerInvariant() -eq $target.TrimEnd('\\').ToLowerInvariant()) {{ $has = $true }} }}; \
             if (-not $has) {{ $next = ($parts + $target) -join ';'; [Environment]::SetEnvironmentVariable('Path', $next, 'User') }}"
        );
        let mut cmd = Command::new("powershell.exe");
        cmd.args(["-NoProfile", "-NonInteractive", "-Command", &ps_script])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        hide_window(&mut cmd);
        let out = cmd.output().map_err(|e| format!("PATH güncellenemedi: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "PATH yazma hatası: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
    }

    Ok(format!(
        "Eşitlendi: {} (uw + uw-studio). Yeni açılan terminalde 'uw' ve 'uw studio' komutları doğrudan çalışır.",
        bin_dir.display()
    ))
}

#[tauri::command]
pub(crate) fn check_ecosystem_update() -> Result<EcosystemUpdateInfo, String> {
    let current = env!("CARGO_PKG_VERSION").to_string();
    let default_url = "https://github.com/RobloxPro1453/uw-lang/releases".to_string();
    if let Ok(uw_exe) = locate_uw_inner() {
        let mut cmd = Command::new(&uw_exe);
        cmd.args(["update", "--check", "--json"])
            .env("UW_NO_SELF_UPDATE", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        hide_window(&mut cmd);
        if let Ok(out) = cmd.output() {
            if let Ok(val) = serde_json::from_slice::<serde_json::Value>(&out.stdout) {
                let latest = val.get("latest").and_then(|v| v.as_str()).map(|s| s.to_string());
                let update_available = val.get("updateAvailable").and_then(|v| v.as_bool()).unwrap_or(false);
                let url = val.get("url").and_then(|v| v.as_str()).unwrap_or(&default_url).to_string();
                let error = val.get("error").and_then(|v| v.as_str()).map(|s| s.to_string());
                return Ok(EcosystemUpdateInfo {
                    current,
                    latest,
                    update_available,
                    url,
                    error,
                });
            }
        }
    }
    Ok(EcosystemUpdateInfo {
        current,
        latest: None,
        update_available: false,
        url: default_url,
        error: Some("Güncelleme sunucusuna ulaşılamadı veya uw ikilisi bulunamadı.".to_string()),
    })
}

#[tauri::command]
pub(crate) fn apply_ecosystem_update() -> Result<String, String> {
    let uw_exe = locate_uw_inner()?;
    let norm = uw_exe.replace('\\', "/");
    if norm.split('/').any(|part| part == "target") {
        return Err(
            "Geliştirme derlemesi (target/) otomatik değiştirilmez. Önce 'PATH'e Kur / Eşitle' ile kurun veya kurulu kopyadan güncelleyin."
                .to_string(),
        );
    }
    let mut cmd = Command::new(&uw_exe);
    cmd.args(["update", "--force"])
        .env("UW_UPDATE_SOURCE", "github")
        .env("UW_NO_SELF_UPDATE", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    hide_window(&mut cmd);
    let out = cmd
        .output()
        .map_err(|e| format!("uw update başlatılamadı: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    if !out.status.success() {
        let detail = if !stderr.is_empty() { stderr } else { stdout };
        return Err(if detail.is_empty() {
            "Güncelleme başarısız oldu.".to_string()
        } else {
            detail
        });
    }
    if stdout.is_empty() {
        Ok("Güncelleme tamamlandı. Yeni sürüm için UW Studio'yu yeniden başlatın.".to_string())
    } else {
        Ok(format!(
            "{stdout} — Yeni sürüm için UW Studio'yu yeniden başlatın."
        ))
    }
}

// ---------------------------------------------------------------------------
// Locating the `uw` binary and running it
// ---------------------------------------------------------------------------


pub(crate) fn run_check_inner(root: String) -> Result<Vec<Diagnostic>, String> {
    let exe = locate_uw_inner()?;
    let mut cmd = Command::new(&exe);
    cmd.arg("check")
        .arg("--json")
        .arg(&root)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    hide_window(&mut cmd);
    // Exit code 1 only means "the mod has errors" — the diagnostics on
    // stdout are the result. Anything else about the run (unexpected exit
    // code, missing summary line, unparseable output lines) is audited by
    // parse_check_output: a broken/crashing `uw` must never read as a
    // clean check.
    let output = cmd
        .output()
        .map_err(|e| format!("failed to run `{exe} check --json {root}`: {e}"))?;

    parse_check_output(
        &String::from_utf8_lossy(&output.stdout),
        &String::from_utf8_lossy(&output.stderr),
        output.status.code(),
    )
}

/// Parse `uw check --json` output, auditing the whole run:
/// - exit code must be 0 (clean) or 1 (findings) — a panic/other code is an
///   Err carrying the stderr tail;
/// - the closing `{"summary": {...}}` line must be present (real `uw`
///   always emits it in --json mode, clean or not);
/// - every non-empty line must parse as JSON; malformed lines are counted
///   and surfaced, never silently skipped;
/// - exit 1 with a summary of 0 errors and no diagnostics is inconsistent
///   and also an Err.
/// `Err` is what the store turns into checkState "failed" — never "clean".
pub(crate) fn parse_check_output(stdout: &str, stderr: &str, code: Option<i32>) -> Result<Vec<Diagnostic>, String> {
    let stderr_tail = || -> String {
        let tail: Vec<&str> = stderr.lines().rev().take(3).collect();
        let tail: Vec<&str> = tail.into_iter().rev().collect();
        tail.join(" | ")
    };
    let fail = |why: String| -> String {
        let tail = stderr_tail();
        if tail.is_empty() {
            why
        } else {
            format!("{why} — stderr: {tail}")
        }
    };
    let code = match code {
        Some(0) => 0,
        Some(1) => 1,
        Some(other) => {
            return Err(fail(format!(
                "`uw check` beklenmeyen çıkış koduyla bitti ({other}) — sonuç güvenilir değil"
            )))
        }
        None => {
            return Err(fail(
                "`uw check` sinyal/kapatma ile bitti (çıkış kodu yok) — sonuç güvenilir değil".to_string(),
            ))
        }
    };

    let mut diags = Vec::new();
    let mut summary_errors: Option<u64> = None;
    let mut malformed = 0usize;
    for line in stdout.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let value: serde_json::Value = match serde_json::from_str(line) {
            Ok(v) => v,
            Err(_) => {
                malformed += 1;
                continue;
            }
        };
        if let Some(summary) = value.get("summary") {
            // A present-but-invalid error count is malformed output, not 0:
            // the reconciliation below must not bless a corrupt summary.
            match summary.get("errors").and_then(serde_json::Value::as_u64) {
                Some(n) => summary_errors = Some(n),
                None => malformed += 1,
            }
            continue;
        }
        if value.get("message").is_none() {
            malformed += 1;
            continue;
        }
        let u = |key: &str| {
            value
                .get(key)
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(0)
        };
        let s = |key: &str| {
            value
                .get(key)
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .to_string()
        };
        let help = value
            .get("help")
            .and_then(serde_json::Value::as_str)
            .filter(|h| !h.is_empty())
            .map(str::to_string);
        diags.push(Diagnostic {
            file: s("file"),
            line: u("line"),
            column: u("column"),
            end_line: u("end_line"),
            end_column: u("end_column"),
            severity: s("severity"),
            code: s("code"),
            message: s("message"),
            help,
        });
    }
    if malformed > 0 {
        return Err(fail(format!(
            "`uw check` çıktısında {malformed} çözümlenemeyen satır vardı — sonuç güvenilir değil"
        )));
    }
    let Some(summary_errors) = summary_errors else {
        return Err(fail(
            "`uw check` çıktısında özet (summary) satırı yok — sonuç güvenilir değil".to_string(),
        ));
    };
    if code == 1 && summary_errors == 0 && diags.is_empty() {
        return Err(fail(
            "`uw check` hata bildirdi (çıkış 1) ama özet 0 hata diyor ve tanı yok — sonuç tutarsız".to_string(),
        ));
    }
    // Özet ile tanı listesi çelişirse sonuç güvenilir değildir: sessizce
    // Ok([]) dönmek boş Sorunlar demekti.
    let error_diags = diags.iter().filter(|d| d.severity == "error").count() as u64;
    if code == 0 && (summary_errors > 0 || error_diags > 0) {
        return Err(fail(format!(
            "`uw check` temiz bitti (çıkış 0) ama özet {summary_errors} hata, {error_diags} hata tanısı diyor — sonuç tutarsız"
        )));
    }
    if code == 1 && summary_errors != error_diags {
        return Err(fail(format!(
            "`uw check` özeti {summary_errors} hata diyor ama {error_diags} hata tanısı geldi — sonuç tutarsız"
        )));
    }
    Ok(diags)
}

#[tauri::command]
pub(crate) async fn run_check(root: String) -> Result<Vec<Diagnostic>, String> {
    tauri::async_runtime::spawn_blocking(move || run_check_inner(root))
        .await
        .map_err(|e| format!("check task panicked: {e}"))?
}

#[tauri::command]
pub(crate) async fn run_job(
    args: Vec<String>,
    cwd: Option<String>,
    app: tauri::AppHandle,
) -> Result<i32, String> {
    tauri::async_runtime::spawn_blocking(move || run_job_inner(args, cwd, app))
        .await
        .map_err(|e| format!("job task panicked: {e}"))?
}

pub(crate) fn run_job_inner(
    args: Vec<String>,
    cwd: Option<String>,
    app: tauri::AppHandle,
) -> Result<i32, String> {
    let exe = locate_uw_inner()?;
    let mut cmd = Command::new(&exe);
    cmd.args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(dir) = &cwd {
        if !dir.is_empty() {
            cmd.current_dir(dir);
        }
    }
    hide_window(&mut cmd);
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("failed to run `{exe}`: {e}"))?;

    let mut threads = Vec::new();
    if let Some(stdout) = child.stdout.take() {
        let handle = app.clone();
        threads.push(std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                match line {
                    Ok(line) => {
                        let _ = handle.emit("uw-log", line);
                    }
                    Err(_) => break,
                }
            }
        }));
    }
    if let Some(stderr) = child.stderr.take() {
        let handle = app.clone();
        threads.push(std::thread::spawn(move || {
            for line in BufReader::new(stderr).lines() {
                match line {
                    Ok(line) => {
                        let _ = handle.emit("uw-log", line);
                    }
                    Err(_) => break,
                }
            }
        }));
    }

    let status = child
        .wait()
        .map_err(|e| format!("failed waiting for `{exe}`: {e}"))?;
    for thread in threads {
        let _ = thread.join();
    }
    Ok(status.code().unwrap_or(-1))
}


// ---------------------------------------------------------------------------
// Session helpers: CLI folder arg, game launch, log tail, capture runs
// ---------------------------------------------------------------------------

/// Folder passed on the command line (`--folder <dir>` or a positional
/// directory), so the app can be launched straight onto a mod folder.
#[tauri::command]
pub(crate) fn initial_folder() -> Option<String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if a == "--folder" {
            if let Some(next) = args.get(i + 1) {
                return Some(next.clone());
            }
            return None;
        }
        if let Some(rest) = a.strip_prefix("--folder=") {
            return Some(rest.to_string());
        }
        if !a.starts_with("--") && Path::new(a).is_dir() {
            return Some(a.clone());
        }
        i += 1;
    }
    None
}

/// Launch an external executable (the game) detached; used by the Play panel.
/// Narrowed surface: only an existing executable file may be launched —
/// `.exe` on Windows (extensionless files allowed elsewhere). Scripts,
/// documents and arbitrary paths are refused instead of handed to the OS.
#[tauri::command]
pub(crate) fn launch_exe(path: String, args: Vec<String>, cwd: Option<String>) -> Result<(), String> {
    validate_launchable_exe(&path)?;
    let mut cmd = Command::new(&path);
    cmd.args(&args).stdin(Stdio::null());
    if let Some(dir) = cwd {
        if !dir.is_empty() {
            cmd.current_dir(dir);
        }
    }
    hide_window(&mut cmd);
    cmd.spawn()
        .map(|_| ())
        .map_err(|e| format!("başlatılamadı ({path}): {e}"))
}

/// Launch guard for `launch_exe`: the path must be an existing file whose
/// extension is an executable one (pure check over the path shape plus
/// existence, so it is unit-testable without spawning anything).
pub(crate) fn validate_launchable_exe(path: &str) -> Result<(), String> {
    let p = Path::new(path);
    if !p.is_file() {
        return Err(format!("çalıştırılabilir dosya bulunamadı: {path}"));
    }
    let ext = p
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let allowed = if cfg!(windows) { ext == "exe" } else { ext == "exe" || ext.is_empty() };
    if !allowed {
        return Err(format!(
            "yalnız çalıştırılabilir dosyalar başlatılabilir (.exe): {path}"
        ));
    }
    Ok(())
}

/// Upper bound for `read_log_tail`'s `lines` parameter: the caller asks for
/// a tail, so an unbounded value must not grow the keep-buffer without limit.
pub(crate) const MAX_LOG_TAIL_LINES: usize = 100_000;

/// Last N lines of a text log file (rgl_log tail for the Play panel).
/// Streams the file keeping only the last N lines, so an unbounded log file
/// is never loaded whole into memory.
#[tauri::command]
pub(crate) async fn read_log_tail(path: String, lines: usize) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || read_log_tail_inner(path, lines))
        .await
        .map_err(|e| format!("log task panicked: {e}"))?
}

pub(crate) fn read_log_tail_inner(path: String, lines: usize) -> Result<String, String> {
    let file =
        std::fs::File::open(&path).map_err(|e| format!("log okunamadı ({path}): {e}"))?;
    let mut reader = BufReader::new(file);
    let want = lines.clamp(1, MAX_LOG_TAIL_LINES);
    // Byte budget alongside the line budget: one huge newline-less line
    // must not grow `buf` to the whole file length either.
    const MAX_TAIL_BYTES: usize = 4 * 1024 * 1024;
    let mut tail: VecDeque<Vec<u8>> = VecDeque::new();
    let mut tail_bytes: usize = 0;
    let mut buf: Vec<u8> = Vec::new();
    loop {
        buf.clear();
        let n = reader
            .read_until(b'\n', &mut buf)
            .map_err(|e| format!("log okunamadı ({path}): {e}"))?;
        if n == 0 {
            break;
        }
        while matches!(buf.last(), Some(b'\n' | b'\r')) {
            buf.pop();
        }
        if buf.len() > MAX_TAIL_BYTES {
            let keep = buf.len() - MAX_TAIL_BYTES;
            buf.drain(..keep);
        }
        tail_bytes += buf.len();
        tail.push_back(buf.clone());
        while tail.len() > want || tail_bytes > MAX_TAIL_BYTES {
            match tail.pop_front() {
                Some(front) => tail_bytes -= front.len(),
                None => break,
            }
        }
    }
    Ok(tail
        .iter()
        .map(|b| String::from_utf8_lossy(b).into_owned())
        .collect::<Vec<_>>()
        .join("\n"))
}


/// Program allowlist for `run_capture_prog`: the Team panel's `git` is the
/// only legitimate caller, so nothing else may run through this command.
/// The first argument must be a read/status subcommand from the list
/// (global-option-first forms like `git -C <dir> status` are refused).
pub(crate) fn validate_capture_prog(program: &str, args: &[String]) -> Result<(), String> {
    let base = Path::new(program)
        .file_name()
        .map(|n| n.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if base != "git" && base != "git.exe" {
        return Err(format!(
            "izin verilmeyen program: {program} (yalnız `git` çalıştırılabilir)"
        ));
    }
    const GIT_SUBCOMMANDS: [&str; 6] = ["status", "diff", "log", "show", "rev-parse", "branch"];
    match args.first().map(|a| a.as_str()) {
        Some(sub) if GIT_SUBCOMMANDS.contains(&sub) => {
            // `branch` yazılabilir bir komuttur: yalnız listeleme biçimleri
            // geçer. Silme/taşıma bayrakları ve `-` ile başlayan serbest
            // argümanlar reddedilir (kalan argümanlar çağırandan gelir).
            if sub == "branch" {
                for a in &args[1..] {
                    let ok = matches!(
                        a.as_str(),
                        "-a" | "--all" | "-l" | "--list" | "--show-current" | "--contains"
                            | "--merged" | "--no-merged"
                    ) || a.starts_with("--contains=")
                        || a.starts_with("--merged=")
                        || a.starts_with("--no-merged=")
                        || (!a.starts_with('-')
                            && !a.is_empty()
                            && a.chars()
                                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '/' | '-' | '*' | '?')));
                    if !ok {
                        return Err(format!(
                            "izin verilmeyen git branch argümanı: {a} (salt listeleme modu)"
                        ));
                    }
                }
            }
            Ok(())
        }
        Some(other) => Err(format!(
            "izin verilmeyen git alt komutu: {other} (izinliler: {})",
            GIT_SUBCOMMANDS.join(", ")
        )),
        None => Err("git alt komutu gerekli".to_string()),
    }
}

/// Trusted `git` resolution: the IPC-supplied program path is never executed
/// (a same-basename binary elsewhere must not be launchable) — git is found
/// on PATH and invoked by its resolved path.
pub(crate) fn resolve_git() -> Result<PathBuf, String> {
    for dir in std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()) {
        for name in ["git.exe", "git"] {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
    }
    Err("`git` PATH üzerinde bulunamadı".to_string())
}

/// Run `git` in a directory and capture output (Team panel: `git status` /
/// `git diff`). The program/subcommand surface is allowlisted above.
#[tauri::command]
pub(crate) async fn run_capture_prog(
    program: String,
    args: Vec<String>,
    cwd: Option<String>,
) -> Result<CaptureResult, String> {
    validate_capture_prog(&program, &args)?;
    let git = resolve_git()?;
    tauri::async_runtime::spawn_blocking(move || {
        // Repo yapılandırmasındaki diff/fsmonitor yardımcıları çalıştırılmasın:
        // salt-okur sorgular dış program koşturmaz.
        let sub = args.first().cloned().unwrap_or_default();
        let mut argv: Vec<String> = vec![
            "-c".to_string(),
            "core.fsmonitor=false".to_string(),
            sub.clone(),
        ];
        if matches!(sub.as_str(), "diff" | "log" | "show") {
            argv.push("--no-ext-diff".to_string());
            argv.push("--no-textconv".to_string());
        }
        argv.extend(args.iter().skip(1).cloned());
        let mut cmd = Command::new(&git);
        cmd.args(&argv).stdin(Stdio::null());
        if let Some(dir) = cwd {
            if !dir.is_empty() {
                cmd.current_dir(dir);
            }
        }
        hide_window(&mut cmd);
        let out = cmd
            .output()
            .map_err(|e| format!("{program} çalıştırılamadı: {e}"))?;
        Ok(CaptureResult {
            code: out.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        })
    })
    .await
    .map_err(|e| format!("iş yürütülürken hata: {e}"))?
}

// ---------------------------------------------------------------------------
// Project records (UW sources) and PhotoCraft detection
// ---------------------------------------------------------------------------

/// Caps for `project_records`: at most this many `.uw` files, this many
/// levels below the root, and this many total bytes read.
const PROJECT_RECORDS_MAX_FILES: usize = 200;
const PROJECT_RECORDS_MAX_DEPTH: usize = 4;
const PROJECT_RECORDS_MAX_BYTES: u64 = 8 * 1024 * 1024;
const PROJECT_RECORDS_SKIP_DIRS: [&str; 3] = ["target", "node_modules", ".git"];

/// Record kinds with an exact table name (all others get a naive plural).
const KNOWN_RECORD_KINDS: [&str; 16] = [
    "troop",
    "item",
    "faction",
    "string",
    "party",
    "party_template",
    "quest",
    "skill",
    "mesh",
    "music",
    "sound",
    "scene",
    "action",
    "tableau",
    "postfx",
    "town",
];

/// Header kind -> table name. `town` is intentionally NOT special-cased here:
/// the contract maps it through the naive plural (`towns`) like any unknown kind.
pub(crate) fn kind_to_table(kind: &str) -> String {
    match kind.to_ascii_lowercase().as_str() {
        "troop" => "troops".to_string(),
        "item" => "items".to_string(),
        "faction" => "factions".to_string(),
        "string" => "strings".to_string(),
        "party" => "parties".to_string(),
        "party_template" => "party_templates".to_string(),
        "quest" => "quests".to_string(),
        "skill" => "skills".to_string(),
        "mesh" => "meshes".to_string(),
        "music" => "music".to_string(),
        "sound" => "sounds".to_string(),
        "scene" => "scenes".to_string(),
        "action" => "actions".to_string(),
        "tableau" => "tableau_materials".to_string(),
        "postfx" => "postfx_params".to_string(),
        other => naive_plural(other),
    }
}

/// Naive plural for unknown kinds: append `s` unless the word already ends in `s`.
pub(crate) fn naive_plural(kind: &str) -> String {
    if kind.ends_with('s') {
        kind.to_string()
    } else {
        format!("{kind}s")
    }
}

pub(crate) fn is_ident(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Rewrites UW-source record headers that `split_records_text` cannot see —
/// `override <kind> <id> {`, `new <kind> <id> {` and `<kind> <id> like <base> {`
/// (optionally combined) — into the plain `<kind> <id> {` form the splitter
/// recognizes. Only lines whose whole shape matches (and whose kind is a
/// known record kind) are rewritten; everything else passes through verbatim,
/// so code headers like `on game.start {` or `fn f(...) -> item {` are untouched.
pub(crate) fn normalize_record_headers(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 16);
    for line in text.lines() {
        out.push_str(&normalize_record_header_line(line));
        out.push('\n');
    }
    out
}

pub(crate) fn normalize_record_header_line(line: &str) -> String {
    let trimmed = line.trim();
    let Some(body) = trimmed.strip_suffix('{') else {
        return line.to_string();
    };
    let toks: Vec<&str> = body.split_whitespace().collect();
    let known = |k: &str| KNOWN_RECORD_KINDS.contains(&k.to_ascii_lowercase().as_str());
    let plain = |kind: &str, id: &str| {
        let indent_len = line.len() - line.trim_start().len();
        format!("{}{} {} {{", &line[..indent_len], kind.to_ascii_lowercase(), id)
    };
    match toks.as_slice() {
        [prefix, kind, id]
            if (*prefix == "override" || *prefix == "new") && known(kind) && is_ident(id) =>
        {
            plain(kind, id)
        }
        [kind, id, like, base] if *like == "like" && known(kind) && is_ident(id) && is_ident(base) => {
            plain(kind, id)
        }
        [prefix, kind, id, like, base]
            if (*prefix == "override" || *prefix == "new")
                && *like == "like"
                && known(kind)
                && is_ident(id)
                && is_ident(base) =>
        {
            plain(kind, id)
        }
        // Core dotted forms: `override troop.<id> {`, `new troop.<id> {`,
        // `troop.<id> like <base> {`, `new troop.<id> like <base> {` — the
        // kind/id split is the first dot; without these the declaration
        // lands under a naive table ("overrides") in the raw scan.
        [prefix, dotted]
            if (*prefix == "override" || *prefix == "new") =>
        {
            match dotted.split_once('.') {
                Some((kind, id)) if known(kind) && is_ident(id) => plain(kind, id),
                _ => line.to_string(),
            }
        }
        [dotted, like, base] if *like == "like" => {
            match dotted.split_once('.') {
                Some((kind, id)) if known(kind) && is_ident(id) && is_ident(base) => {
                    plain(kind, id)
                }
                _ => line.to_string(),
            }
        }
        [prefix, dotted, like, base]
            if (*prefix == "override" || *prefix == "new") && *like == "like" =>
        {
            match dotted.split_once('.') {
                Some((kind, id)) if known(kind) && is_ident(id) && is_ident(base) => {
                    plain(kind, id)
                }
                _ => line.to_string(),
            }
        }
        _ => line.to_string(),
    }
}

/// The kind token of a record chunk's header line (`troop player {` -> `troop`),
/// lowercased. The chunk starts exactly at its header line.
pub(crate) fn record_kind(chunk: &str) -> Option<String> {
    let line = chunk.lines().next()?;
    let kind: String = line
        .trim_start()
        .chars()
        .take_while(|c| !c.is_whitespace() && *c != '{')
        .collect();
    if kind.is_empty() {
        None
    } else {
        Some(kind.to_ascii_lowercase())
    }
}

/// Token array of a record chunk's body (everything after the header line):
/// whitespace-split, respecting double quotes (a quoted string — quotes kept —
/// stays one token, `}`/`{` inside it are content). Structural braces outside
/// strings are dropped, and `//` comment text (to end of line) is dropped.
pub(crate) fn record_body_tokens(chunk: &str) -> Vec<String> {
    #[derive(PartialEq)]
    enum Mode {
        Normal,
        Str,
        Comment,
    }
    let body = chunk.split_once('\n').map(|(_, rest)| rest).unwrap_or("");
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut mode = Mode::Normal;
    let mut chars = body.chars().peekable();
    while let Some(c) = chars.next() {
        match mode {
            Mode::Comment => {
                if c == '\n' {
                    mode = Mode::Normal;
                }
            }
            Mode::Str => {
                cur.push(c);
                match c {
                    '\\' => {
                        if let Some(next) = chars.next() {
                            cur.push(next);
                        }
                    }
                    '"' => mode = Mode::Normal,
                    _ => {}
                }
            }
            Mode::Normal => match c {
                '"' => {
                    cur.push(c);
                    mode = Mode::Str;
                }
                '{' | '}' => {
                    if !cur.is_empty() {
                        out.push(std::mem::take(&mut cur));
                    }
                }
                '/' if chars.peek() == Some(&'/') => {
                    chars.next();
                    if !cur.is_empty() {
                        out.push(std::mem::take(&mut cur));
                    }
                    mode = Mode::Comment;
                }
                c if c.is_whitespace() => {
                    if !cur.is_empty() {
                        out.push(std::mem::take(&mut cur));
                    }
                }
                _ => cur.push(c),
            },
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// Collects `.uw` files under `root` (depth <= 4, skipping target /
/// node_modules / .git, at most 200 files), in deterministic path order.
/// Canonicalized directories are visited once, so symlink cycles cannot loop.
/// Returns the files plus whether the depth cap hid any `.uw` file, plus
/// whether any directory could not be read (both mark a scan incomplete).
pub(crate) fn collect_uw_files_with_flags(root: &Path) -> (Vec<PathBuf>, bool, bool) {
    let mut out = Vec::new();
    let mut visited: BTreeSet<PathBuf> = BTreeSet::new();
    let mut depth_truncated = false;
    let mut had_error = false;
    collect_uw_files_rec(
        root,
        1,
        &mut visited,
        &mut out,
        &mut depth_truncated,
        &mut had_error,
    );
    (out, depth_truncated, had_error)
}


pub(crate) fn collect_uw_files_rec(
    dir: &Path,
    depth: usize,
    visited: &mut BTreeSet<PathBuf>,
    out: &mut Vec<PathBuf>,
    depth_truncated: &mut bool,
    had_error: &mut bool,
) {
    if depth > PROJECT_RECORDS_MAX_DEPTH {
        // Only counts as truncation when a .uw file actually sits below —
        // at ANY depth below the prune point, not just direct children.
        fn any_uw_below(dir: &Path, budget: usize, seen: &mut BTreeSet<PathBuf>) -> bool {
            if budget == 0 {
                return false;
            }
            if let Ok(canon) = dir.canonicalize() {
                if !seen.insert(canon) {
                    return false;
                }
            }
            let Ok(rd) = std::fs::read_dir(dir) else {
                return false;
            };
            for entry in rd.filter_map(|e| e.ok()) {
                let path = entry.path();
                if path.is_dir() {
                    if any_uw_below(&path, budget - 1, seen) {
                        return true;
                    }
                } else if path
                    .extension()
                    .is_some_and(|x| x.to_string_lossy().eq_ignore_ascii_case("uw"))
                {
                    return true;
                }
            }
            false
        }
        let mut seen: BTreeSet<PathBuf> = BTreeSet::new();
        if any_uw_below(dir, 64, &mut seen) {
            *depth_truncated = true;
        }
        return;
    }
    if out.len() >= PROJECT_RECORDS_MAX_FILES {
        return;
    }
    if let Ok(canon) = dir.canonicalize() {
        if !visited.insert(canon) {
            return;
        }
    }
    let mut paths: Vec<PathBuf> = match std::fs::read_dir(dir) {
        Ok(rd) => rd.filter_map(|e| e.ok().map(|e| e.path())).collect(),
        Err(_) => {
            // An unreadable directory makes the scan incomplete; callers
            // that write must refuse on this flag instead of guessing.
            *had_error = true;
            return;
        }
    };
    paths.sort();
    for path in paths {
        if out.len() >= PROJECT_RECORDS_MAX_FILES {
            return;
        }
        if path.is_dir() {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            if !PROJECT_RECORDS_SKIP_DIRS.contains(&name.as_str()) {
                collect_uw_files_rec(&path, depth + 1, visited, out, depth_truncated, had_error);
            }
        } else if path
            .extension()
            .is_some_and(|e| e.to_string_lossy().eq_ignore_ascii_case("uw"))
        {
            out.push(path);
        }
    }
}

/// Records parsed directly from a UW project's own `.uw` sources (no decompile
/// output needed): `{ tableName: [{id, value}] }` where `value` is the array
/// of field tokens from the record body. See `record_body_tokens`.
///
/// The scan caps (200 files / depth 4 / 8 MB) and every skipped file are
/// reported in the result instead of being silently swallowed: Forge /
/// Translate must never present a cut-off scan as the whole project.
#[tauri::command]
pub(crate) async fn project_records(root: String) -> Result<ProjectRecordsOut, String> {
    tauri::async_runtime::spawn_blocking(move || project_records_inner(root))
        .await
        .map_err(|e| format!("scan task panicked: {e}"))?
}

pub(crate) fn project_records_inner(root: String) -> Result<ProjectRecordsOut, String> {
    let root_path = Path::new(&root);
    if !root_path.is_dir() {
        return Err(format!("not a folder: {root}"));
    }
    let mut tables: BTreeMap<String, Vec<RecordRow>> = BTreeMap::new();
    let mut warnings: Vec<String> = Vec::new();
    let mut skipped_files: usize = 0;
    let mut truncated = false;
    let mut total_bytes: u64 = 0;
    let (files, depth_truncated, scan_had_error) = collect_uw_files_with_flags(root_path);
    if depth_truncated {
        truncated = true;
        warnings.push(format!(
            "bazı .uw dosyaları derinlik sınırının altında kaldı (en fazla {PROJECT_RECORDS_MAX_DEPTH} katman taranır)"
        ));
    }
    if scan_had_error {
        truncated = true;
        warnings.push(
            "Bazı klasörler okunamadı; kayıt listesi eksik olabilir.".to_owned(),
        );
    }
    if files.len() >= PROJECT_RECORDS_MAX_FILES {
        truncated = true;
        warnings.push(format!(
            "tarama dosya sınırına ulaştı (en fazla {PROJECT_RECORDS_MAX_FILES} .uw dosyası taranır; kalan dosyalar listede yok)"
        ));
    }
    for path in files {
        let shown = path.display().to_string();
        let meta = match std::fs::metadata(&path) {
            Ok(m) => m,
            Err(e) => {
                skipped_files += 1;
                if skipped_files <= 10 {
                    warnings.push(format!("dosya okunamadı, atlandı: {shown} ({e})"));
                }
                continue;
            }
        };
        if total_bytes >= PROJECT_RECORDS_MAX_BYTES {
            truncated = true;
            break;
        }
        if meta.len() > PROJECT_RECORDS_MAX_BYTES - total_bytes {
            skipped_files += 1;
            truncated = true;
            if skipped_files <= 10 {
                warnings.push(format!(
                    "dosya boyut bütçesini aşıyor, atlandı: {shown} ({} bayt)",
                    meta.len()
                ));
            }
            continue; // over the remaining budget; a later smaller file may still fit
        }
        // Metadata denetimine ek olarak okumanın kendisi bütçeyle sınırlı:
        // büyüyen bir dosya EOF'a okunmaz.
        let remaining = (PROJECT_RECORDS_MAX_BYTES - total_bytes) as usize;
        let text = match read_bytes_capped(&path, remaining) {
            Some(bytes) => match String::from_utf8(bytes) {
                Ok(t) => t,
                Err(e) => {
                    skipped_files += 1;
                    if skipped_files <= 10 {
                        warnings.push(format!("dosya okunamadı (UTF-8 değil ya da erişim yok), atlandı: {shown} ({e})"));
                    }
                    continue;
                }
            },
            None => {
                skipped_files += 1;
                truncated = true;
                if skipped_files <= 10 {
                    warnings.push(format!(
                        "dosya boyut bütçesini aşıyor (büyüdü), atlandı: {shown} ({} bayt)",
                        meta.len()
                    ));
                }
                continue;
            }
        };
        total_bytes += text.len() as u64;
        let normalized = normalize_record_headers(&text);
        for (id, chunk) in uw_studio::storage::split_records_text(&normalized) {
            let Some(kind) = record_kind(&chunk) else {
                continue;
            };
            let table = kind_to_table(&kind);
            let value = serde_json::Value::Array(
                record_body_tokens(&chunk)
                    .into_iter()
                    .map(serde_json::Value::String)
                    .collect(),
            );
            tables.entry(table).or_default().push(RecordRow { id, value });
        }
    }
    if total_bytes >= PROJECT_RECORDS_MAX_BYTES {
        truncated = true;
    }
    if skipped_files > 10 {
        warnings.push(format!(
            "…ve {skipped_files} dosya daha atlandı (toplam atlanan: {skipped_files})"
        ));
    }
    Ok(ProjectRecordsOut {
        tables,
        warnings,
        skipped_files,
        truncated,
    })
}

/// Escape `text` as a `.uw` string literal, following the decompiler printer's
/// `write_str` (`crates/uw_decomp/src/records.rs`): `"` -> `\"`, `\` -> `\\`,
/// newline -> `\n` (two chars); every other char passes through. CRLF / CR are
/// normalized to `\n` first so the written literal stays on one source line.
pub(crate) fn escape_uw_string_literal(text: &str) -> String {
    let normalized: String = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut out = String::with_capacity(normalized.len() + 2);
    out.push('"');
    for c in normalized.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}

/// `(kind, id)` of a record header line after `normalize_record_header_line`
/// (so `override`/`new`/`<kind> <id> like <base>` forms are recognized too);
/// the id token may be quoted (decoded like `record_header_id` in the core
/// storage splitter). Anything else is not a header.
pub(crate) fn record_header_kind_id(line: &str) -> Option<(String, String)> {
    let normalized = normalize_record_header_line(line);
    let t = normalized.trim().strip_suffix('{')?.trim_end();
    let split_at = t.find(|c: char| c.is_whitespace())?;
    let kind = &t[..split_at];
    let rest = t[split_at..].trim_start();
    if kind.is_empty() || rest.is_empty() {
        return None;
    }
    if let Some(quoted) = rest.strip_prefix('"') {
        let mut id = String::new();
        let mut chars = quoted.chars();
        loop {
            match chars.next()? {
                '\\' => match chars.next()? {
                    'n' => id.push('\n'),
                    c => id.push(c),
                },
                '"' => break,
                c => id.push(c),
            }
        }
        let after: String = chars.collect();
        if after.trim().is_empty() && !id.is_empty() {
            Some((kind.to_ascii_lowercase(), id))
        } else {
            None
        }
    } else if !rest.chars().any(char::is_whitespace) {
        Some((kind.to_ascii_lowercase(), rest.to_string()))
    } else {
        None
    }
}

/// Brace/string state update for one source line (mirrors `scan_braces` in
/// `uw_studio::storage`: braces inside a quoted string or a `//` comment do
/// not count, and `\"` does not close a string).
pub(crate) fn scan_line_braces(line: &str, depth: &mut i32, in_string: &mut bool) {
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if *in_string {
            match c {
                '\\' => {
                    chars.next();
                }
                '"' => *in_string = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => *in_string = true,
            '/' if chars.peek() == Some(&'/') => return,
            '{' => *depth += 1,
            '}' => *depth -= 1,
            _ => {}
        }
    }
}

/// Byte range (within `line`) of the string literal on a `<field> "..."` line,
/// quotes included; `None` when the line is not exactly that shape (or the
/// literal is not closed on this line).
pub(crate) fn field_literal_range(line: &str, field: &str) -> Option<(usize, usize)> {
    let after_indent = line.len() - line.trim_start().len();
    let token_end = after_indent
        + line[after_indent..]
            .find(|c: char| c.is_whitespace())
            .unwrap_or(line.len() - after_indent);
    if &line[after_indent..token_end] != field {
        return None;
    }
    let mut lit_start =
        token_end + (line[token_end..].len() - line[token_end..].trim_start().len());
    // Core spelling `name = "..."`: one optional `=` before the literal.
    if line[lit_start..].starts_with('=') {
        let after_eq = lit_start + 1;
        lit_start = after_eq + (line[after_eq..].len() - line[after_eq..].trim_start().len());
    }
    if line[lit_start..].chars().next() != Some('"') {
        return None;
    }
    let bytes = line.as_bytes();
    let mut i = lit_start + 1;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b'"' => return Some((lit_start, i + 1)),
            _ => i += 1,
        }
    }
    None
}

/// All `(byte_start, byte_end)` string-literal ranges in `content` that belong
/// to `field` inside the record identified by header + id for `table`.
/// Header lines are matched on the normalized shape, so `override`/`new`/
/// `like` forms count; the file itself is never rewritten here.
pub(crate) fn find_record_field_literals(
    content: &str,
    table: &str,
    record_id: &str,
    field: &str,
) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut depth: i32 = 0;
    let mut in_string = false;
    let mut in_target = false;
    let mut offset = 0usize;
    for raw_line in content.split_inclusive('\n') {
        let line = raw_line.strip_suffix('\n').unwrap_or(raw_line);
        let line = line.strip_suffix('\r').unwrap_or(line);
        let mut is_header = false;
        if depth == 0 && !in_string {
            if let Some((kind, id)) = record_header_kind_id(line) {
                is_header = true;
                in_target = id == record_id && kind_to_table(&kind).eq_ignore_ascii_case(table);
            }
        }
        if in_target && !is_header {
            if let Some((start, end)) = field_literal_range(line, field) {
                out.push((offset + start, offset + end));
            }
        }
        scan_line_braces(line, &mut depth, &mut in_string);
        if depth < 0 {
            depth = 0;
        }
        if in_target && depth == 0 {
            in_target = false;
        }
        offset += raw_line.len();
    }
    out
}

/// Write `content` over `path` atomically (temp file in the same directory,
/// flushed + synced, then renamed over the target), so a crash mid-write
/// never leaves a truncated source behind. Thin wrapper over the shared
/// `platform::write_file_atomically` used by every write path.
pub(crate) fn write_text_atomically(path: &Path, content: &str) -> Result<(), String> {
    write_file_atomically(path, content.as_bytes())
}

/// Write ONE edited text field back into its `.uw` source file under `root`.
///
/// The anchor is the record header (kind mapped to `table`, plus record id —
/// `override`/`new`/`like` header forms included) and the field name: the
/// record's `<field> "..."` line whose string literal is replaced, and nothing
/// else (line endings, comments and every other field stay byte-identical).
/// When the anchor matches zero lines — or more than one (duplicate record
/// headers across files, or the field repeated inside the record) — the save
/// is refused instead of guessing, and no file is touched. The write itself
/// is atomic (temp file in the same folder + rename) and refuses the kit
/// folder like every other write. Returns the saved file's path.
pub(crate) fn save_record_text_inner(
    root: &str,
    table: &str,
    record_id: &str,
    field: &str,
    text: &str,
) -> Result<String, String> {
    let root_path = Path::new(root);
    if !root_path.is_dir() {
        return Err(format!("not a folder: {root}"));
    }
    if table.trim().is_empty() {
        return Err("tablo boş olamaz".to_string());
    }
    if record_id.is_empty() {
        return Err("kayıt kimliği boş olamaz".to_string());
    }
    if field.is_empty()
        || field.chars().any(|c| c.is_whitespace() || matches!(c, '"' | '{' | '}'))
        || field.starts_with('/')
    {
        return Err(format!("geçersiz alan adı: {field}"));
    }

    let mut matches: Vec<(PathBuf, String, usize, usize)> = Vec::new();
    let mut skipped: Vec<String> = Vec::new();
    let (scan_files, scan_depth_truncated, scan_had_error) =
        collect_uw_files_with_flags(root_path);
    let scan_file_capped = scan_files.len() >= PROJECT_RECORDS_MAX_FILES;
    for path in scan_files {
        let content = match std::fs::read_to_string(&path) {
            Ok(c) => c,
            Err(e) => {
                skipped.push(format!("{} ({e})", path.display()));
                continue;
            }
        };
        for (start, end) in find_record_field_literals(&content, table, record_id, field) {
            matches.push((path.clone(), content.clone(), start, end));
        }
    }
    // Unreadable sources are surfaced, not swallowed: an anchor that lives
    // in a skipped file must not read as "field does not exist".
    let skipped_note = if skipped.is_empty() {
        String::new()
    } else {
        let shown: Vec<&str> = skipped.iter().take(5).map(String::as_str).collect();
        format!(
            " Ayrıca {} dosya okunamadı (içlerinde olabilir): {}",
            skipped.len(),
            shown.join(", ")
        )
    };
    // Tarama eksikse tek eşleşme de kanıtlanmış sayılmaz: ikinci kopya
    // sınırın ötesinde (veya okunamayan dosyada) olabilir.
    let scan_incomplete =
        scan_depth_truncated || scan_file_capped || scan_had_error || !skipped.is_empty();
    match matches.len() {
        0 => Err(format!(
            "kayıt `{record_id}` içinde `{field}` alanı dosyada bulunamadı{skipped_note} — hiçbir .uw dosyası değiştirilmedi"
        )),
        1 if scan_incomplete => Err(format!(
            "tarama tamamlanamadı{skipped_note} — tek eşleşme kanıtlanamadığı için yazma iptal edildi (dosya/derinlik sınırı dolduysa projeyi daraltın)"
        )),
        1 => {
            let (path, content, start, end) = matches.into_iter().next().expect("one match");
            let path_str = path.to_string_lossy().into_owned();
            ensure_write_allowed(&path_str)?;
            let mut updated = String::with_capacity(content.len());
            updated.push_str(&content[..start]);
            updated.push_str(&escape_uw_string_literal(text));
            updated.push_str(&content[end..]);
            write_text_atomically(&path, &updated)?;
            Ok(path_str)
        }
        n => Err(format!(
            "belirsiz kayıt: `{record_id}` + `{field}` {n} yerde eşleşti — tahmin edilmedi, hiçbir dosya değiştirilmedi"
        )),
    }
}

/// Save one edited record text field back to its `.uw` source (Translate /
/// Forge panels). See `save_record_text_inner` for the anchor contract.
#[tauri::command]
pub(crate) async fn save_record_text(
    root: String,
    table: String,
    record_id: String,
    field: String,
    text: String,
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || save_record_text_inner(&root, &table, &record_id, &field, &text))
        .await
        .map_err(|e| format!("save task panicked: {e}"))?
}

/** Replaces the quoted text of one `talk`/`reply` line in a project source
 *  file (Dialog Graph write side: graph dialog nodes are states, their
 *  lines' `origin` points at these source lines). The target line must
 *  still be a `talk`/`reply` line — drifted line numbers are refused
 *  instead of editing whatever moved there. The candidate file is
 *  re-parsed with the core parser before the atomic write; `{hole}`
 *  expression text passes through untouched (only quote/backslash/newline
 *  are escaped). Returns the saved file's path. */
pub(crate) fn talk_line_save_inner(
    root: &str,
    file: &str,
    line_no: usize,
    text: &str,
    from_state: &str,
    to_state: &str,
    player: bool,
) -> Result<String, String> {
    let root_path = Path::new(root);
    if !root_path.is_dir() {
        return Err(format!("not a folder: {root}"));
    }
    let rel = Path::new(file);
    if rel.is_absolute() || file.trim().is_empty() {
        return Err(format!("geçersiz dosya yolu: {file}"));
    }
    if line_no == 0 {
        return Err("satır numarası 0 olamaz".to_string());
    }
    let path = root_path.join(rel);
    let root_canon = root_path
        .canonicalize()
        .map_err(|e| format!("{}: {e}", root_path.display()))?;
    let canon = path
        .canonicalize()
        .map_err(|e| format!("{}: {e}", path.display()))?;
    if !canon.starts_with(&root_canon) {
        return Err(format!("dosya proje klasörünün dışında: {file}"));
    }
    let path_str = path.to_string_lossy().into_owned();
    ensure_write_allowed(&path_str)?;
    let bytes = read_bytes_capped(&path, 8 * 1024 * 1024)
        .ok_or_else(|| format!("dosya okunamadı ya da 8 MB üst sınırını aşıyor: {file}"))?;
    let content = String::from_utf8(bytes)
        .map_err(|e| format!("dosya UTF-8 değil ({}): {e}", path.display()))?;

    let mut chunks: Vec<&str> = content.split_inclusive('\n').collect();
    if line_no > chunks.len() {
        return Err(format!(
            "satır {line_no} dosyada yok ({} satır): {file}",
            chunks.len()
        ));
    }
    let line = chunks[line_no - 1];
    let trimmed = line.trim_start();
    let is_talk = trimmed.starts_with("talk ") || trimmed.starts_with("talk\t");
    let is_reply = trimmed.starts_with("reply ") || trimmed.starts_with("reply\t");
    if !is_talk && !is_reply {
        return Err(format!(
            "satır {line_no} bir talk/reply satırı değil — yazma iptal (satırlar kaymış olabilir)"
        ));
    }
    // Identity, not just shape: the drifted line could be a DIFFERENT
    // talk/reply. `talk <from> -> <to> "…"` / `reply <from> -> <to> "…"`
    // must match the state pair (and speaker) the editor opened.
    let tokens: Vec<&str> = trimmed.split_whitespace().collect();
    let identity_ok = tokens.len() >= 4
        && tokens[0] == if player { "reply" } else { "talk" }
        && tokens[1] == from_state
        && tokens[2] == "->"
        && tokens[3] == to_state;
    if !identity_ok {
        return Err(format!(
            "satır {line_no} beklenen konuşma satırı değil ({from_state} -> {to_state}) — yazma iptal (satırlar kaymış olabilir)"
        ));
    }
    // First quoted literal of the line (escape-aware).
    let bytes_line = line.as_bytes();
    let Some(open) = bytes_line.iter().position(|&b| b == b'"') else {
        return Err(format!("satır {line_no} içinde tırnaklı metin bulunamadı"));
    };
    let mut i = open + 1;
    let mut close: Option<usize> = None;
    while i < bytes_line.len() {
        match bytes_line[i] {
            b'\\' => i += 2,
            b'"' => {
                close = Some(i);
                break;
            }
            _ => i += 1,
        }
    }
    let Some(close) = close else {
        return Err(format!("satır {line_no} içinde kapanmamış tırnaklı metin"));
    };
    let mut new_line = String::with_capacity(line.len() + text.len());
    new_line.push_str(&line[..open]);
    new_line.push_str(&escape_uw_string_literal(text));
    new_line.push_str(&line[close + 1..]);
    chunks[line_no - 1] = &new_line;
    let candidate: String = chunks.concat();
    let stem = rel
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    if let Err(errors) = uw_core::parse(&stem, file, &candidate) {
        let first = errors
            .first()
            .map(|e| e.message.clone())
            .unwrap_or_else(|| "bilinmeyen ayrıştırma hatası".to_owned());
        return Err(format!("aday metin ayrıştırılamadı, yazma iptal: {first}"));
    }
    write_text_atomically(&path, &candidate)?;
    Ok(path_str)
}

/// Replaces the quoted text of one `talk`/`reply` source line (Dialog
/// Graph write side). See `talk_line_save_inner`.
#[tauri::command]
pub(crate) async fn talk_line_save(
    root: String,
    file: String,
    line: usize,
    text: String,
    from_state: String,
    to_state: String,
    player: bool,
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        talk_line_save_inner(&root, &file, line, &text, &from_state, &to_state, player)
    })
    .await
    .map_err(|e| format!("save task panicked: {e}"))?
}

/// First existing file named like the `where`/`which` lookup for `name`.
pub(crate) fn which_program(name: &str) -> Option<PathBuf> {
    let finder = if cfg!(windows) { "where" } else { "which" };
    let mut cmd = Command::new(finder);
    cmd.arg(name).stdout(Stdio::piped()).stderr(Stdio::null());
    hide_window(&mut cmd);
    let output = cmd.output().ok()?;
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        let line = line.trim();
        if !line.is_empty() {
            if let Some(found) = existing_file(Path::new(line)) {
                return Some(found);
            }
        }
    }
    None
}

/// Candidate install locations for the PhotoCraft executable under each base
/// folder, for each plausible executable name.
pub(crate) fn photocraft_candidates_from_bases(bases: &[PathBuf]) -> Vec<PathBuf> {
    const NAMES: [&str; 4] = ["photocraft.exe", "PhotoCraft.exe", "photocraft", "PhotoCraft"];
    let mut out = Vec::new();
    for base in bases {
        for name in NAMES {
            out.push(base.join(name));
        }
    }
    out
}

pub(crate) fn photocraft_install_bases() -> Vec<PathBuf> {
    let mut bases: Vec<PathBuf> = Vec::new();
    if let Ok(v) = std::env::var("LOCALAPPDATA") {
        if !v.trim().is_empty() {
            let root = PathBuf::from(v.trim());
            // UW Studio's own managed copy (auto-downloaded portable
            // release, kept current by `photocraft_ensure`).
            bases.push(root.join("UWStudio").join("photocraft").join("app"));
            bases.push(root.join("Programs").join("PhotoCraft"));
            bases.push(root.join("Programs").join("photocraft"));
            bases.push(root.join("Programs").join("storytold").join("photocraft"));
            bases.push(root.join("PhotoCraft"));
        }
    }
    if let Ok(v) = std::env::var("USERPROFILE") {
        if !v.trim().is_empty() {
            // `cargo install photocraft` drops the binary here.
            bases.push(PathBuf::from(v.trim()).join(".cargo").join("bin"));
        }
    }
    for var in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Ok(v) = std::env::var(var) {
            if !v.trim().is_empty() {
                let root = PathBuf::from(v.trim());
                bases.push(root.join("PhotoCraft"));
                bases.push(root.join("photocraft"));
                bases.push(root.join("storytold").join("photocraft"));
                bases.push(root.join("storytold").join("PhotoCraft"));
            }
        }
    }
    bases
}

/// Detected PhotoCraft executable: `$PHOTOCRAFT_EXE` first, then PATH
/// (`where photocraft`), then the common per-user / Program Files installs.
/// First existing file wins; `None` when PhotoCraft is not installed.
pub(crate) fn photocraft_path_inner() -> Option<PathBuf> {
    if let Ok(value) = std::env::var("PHOTOCRAFT_EXE") {
        let trimmed = value.trim();
        if !trimmed.is_empty() {
            if let Some(found) = existing_file(Path::new(trimmed)) {
                return Some(found);
            }
        }
    }
    for name in ["photocraft", "photocraft.exe"] {
        if let Some(found) = which_program(name) {
            return Some(found);
        }
    }
    for candidate in photocraft_candidates_from_bases(&photocraft_install_bases()) {
        if let Some(found) = existing_file(&candidate) {
            return Some(found);
        }
    }
    None
}

#[tauri::command]
pub(crate) fn photocraft_path() -> Option<String> {
    photocraft_path_inner().map(|p| p.to_string_lossy().into_owned())
}

// ---------------------------------------------------------------------------
// Photocraft: managed portable copy (auto-downloaded, auto-updated from
// GitHub releases). The upstream app runs as its own process/window — the
// old native HWND embedding was removed (it never worked reliably; see the
// photo panel's openInPhotocraft note). Downloads are verified against the
// release asset's published SHA-256 digest when GitHub provides one.
// ---------------------------------------------------------------------------

/// `%LOCALAPPDATA%\UWStudio\photocraft` (dir, app\photocraft.exe, version.txt).
fn photocraft_managed_paths() -> Result<(PathBuf, PathBuf, PathBuf), String> {
    let base = match std::env::var("LOCALAPPDATA") {
        Ok(v) if !v.trim().is_empty() => PathBuf::from(v.trim()),
        _ => std::env::temp_dir(),
    };
    let dir = base.join("UWStudio").join("photocraft");
    Ok((
        dir.clone(),
        dir.join("app").join("photocraft.exe"),
        dir.join("version.txt"),
    ))
}

/// Latest upstream release (tag + windows portable zip URL + asset SHA-256
/// hex digest when the API publishes one) via the GitHub API, fetched with
/// curl (no extra HTTP dependency). `None` on any failure.
fn photocraft_latest_release() -> Option<(String, String, Option<String>)> {
    let out = Command::new("curl")
        .args([
            "-fsSL",
            "--max-time",
            "20",
            "-H",
            "User-Agent: UWStudio",
            "https://api.github.com/repos/storytold/photocraft/releases/latest",
        ])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
    let tag = v.get("tag_name")?.as_str()?.to_string();
    let want = match std::env::consts::ARCH {
        "aarch64" => "windows-arm64-portable.zip",
        _ => "windows-x64-portable.zip",
    };
    let asset = v
        .get("assets")?
        .as_array()?
        .iter()
        .find(|a| {
            a.get("name")
                .and_then(|n| n.as_str())
                .is_some_and(|n| n.contains(want))
        })?;
    let url = asset.get("browser_download_url")?.as_str()?.to_string();
    // GitHub publishes asset digests as "sha256:<hex>" (newer API); older
    // assets have none — then the download can only be sanity-checked.
    let digest = asset
        .get("digest")
        .and_then(|d| d.as_str())
        .and_then(|d| d.strip_prefix("sha256:"))
        .map(|h| h.trim().to_ascii_lowercase())
        .filter(|h| !h.is_empty());
    Some((tag, url, digest))
}

/// Escape a path for a PowerShell single-quoted string literal (a single
/// quote inside the literal is written doubled). Paths come from env vars
/// (user name etc.), so a `'` must never break out of the literal.
fn ps_single_quote(s: &str) -> String {
    s.replace('\'', "''")
}

/// True when any `photocraft.exe`/`PhotoCraft.exe` sits within 3 levels of
/// `root` — the extracted tree must actually contain the executable before
/// it may replace the working managed copy.
fn extracted_dir_has_photocraft_exe(root: &Path) -> bool {
    fn walk(dir: &Path, depth: usize) -> bool {
        if depth > 3 {
            return false;
        }
        let Ok(rd) = std::fs::read_dir(dir) else { return false };
        for entry in rd.filter_map(|e| e.ok()) {
            let p = entry.path();
            if p.is_file() {
                let name = p.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
                if name == "photocraft.exe" {
                    return true;
                }
            } else if p.is_dir() && walk(&p, depth + 1) {
                return true;
            }
        }
        false
    }
    walk(root, 0)
}

/// Download the portable zip with curl, verify it, and extract it
/// (PowerShell Expand-Archive) into `dir\app`, replacing any previous copy.
///
/// Integrity: when GitHub publishes the asset's SHA-256 digest
/// (`expected_sha256`), the downloaded zip's hash must match before
/// anything is extracted — a mismatch aborts and keeps the old copy.
/// Residual risk (accepted, documented): releases without a published
/// digest can only be sanity-checked here (curl success, non-empty file,
/// executable present after extraction); there is no signature to verify
/// against. Zip-slip protection is delegated to Expand-Archive itself.
fn photocraft_download_and_extract(dir: &Path, url: &str, expected_sha256: Option<&str>) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("klasör kurulamadı: {e}"))?;
    let zip = dir.join("download.zip");
    let st = Command::new("curl")
        .args(["-L", "--fail", "--max-time", "900", "-o"])
        .arg(&zip)
        .arg(url)
        .status()
        .map_err(|e| format!("curl çalıştırılamadı: {e}"))?;
    if !st.success() {
        let _ = std::fs::remove_file(&zip);
        return Err("Photocraft indirilemedi (bağlantı sorunu olabilir)".into());
    }
    let zip_len = std::fs::metadata(&zip).map(|m| m.len()).unwrap_or(0);
    if zip_len == 0 {
        let _ = std::fs::remove_file(&zip);
        return Err("indirilen dosya boş — kurulum iptal edildi".into());
    }
    if let Some(expected) = expected_sha256 {
        let actual = sha256_hex_of_file(&zip)?;
        if !actual.eq_ignore_ascii_case(expected) {
            let _ = std::fs::remove_file(&zip);
            return Err(format!(
                "indirilen dosyanın bütünlüğü doğrulanamadı (sha256 uyumsuz) — kurulum iptal edildi (beklenen {expected}, bulunan {actual})"
            ));
        }
    }
    let fresh = dir.join("app_new");
    let _ = std::fs::remove_dir_all(&fresh);
    std::fs::create_dir_all(&fresh).map_err(|e| e.to_string())?;
    let script = format!(
        "Expand-Archive -Force -LiteralPath '{}' -DestinationPath '{}'",
        ps_single_quote(&zip.to_string_lossy()),
        ps_single_quote(&fresh.to_string_lossy())
    );
    let st = Command::new("powershell")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &script])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map_err(|e| format!("açma çalıştırılamadı: {e}"))?;
    if !st.success() {
        return Err("indirilen dosya açılamadı".into());
    }
    if !extracted_dir_has_photocraft_exe(&fresh) {
        let _ = std::fs::remove_dir_all(&fresh);
        return Err("indirilen arşivde photocraft.exe bulunamadı — kurulum iptal edildi".into());
    }
    // Promotion keeps the previous installation until the new one is in
    // place: move it aside first, restore it if the rename fails.
    let app = dir.join("app");
    let backup = dir.join("app_backup");
    let _ = std::fs::remove_dir_all(&backup);
    let had_app = app.exists();
    if had_app {
        std::fs::rename(&app, &backup).map_err(|e| format!("mevcut kurulum yedeklenemedi: {e}"))?;
    }
    match std::fs::rename(&fresh, &app) {
        Ok(()) => {
            let _ = std::fs::remove_dir_all(&backup);
        }
        Err(e) => {
            if had_app {
                let _ = std::fs::rename(&backup, &app);
            }
            return Err(format!("kurulum taşınamadı: {e}"));
        }
    }
    let _ = std::fs::remove_file(&zip);
    Ok(())
}

/// Ensure the managed Photocraft copy exists and matches the latest GitHub
/// release; downloads/updates it when needed. Returns the exe path.
/// Offline-tolerant: with an existing copy and no network, returns it as-is.
/// The download itself can take minutes: the command runs on a blocking
/// thread so the window never freezes.
#[tauri::command]
pub(crate) async fn photocraft_ensure() -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(photocraft_ensure_inner)
        .await
        .map_err(|e| format!("photocraft task panicked: {e}"))?
}

pub(crate) fn photocraft_ensure_inner() -> Result<String, String> {
    // Serialize updates: marker read → download → extract → promote must be
    // one critical section (two calls would share download.zip/app_new and
    // one could delete the other's staging mid-flight).
    static INSTALL_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _install_guard = INSTALL_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let (dir, exe, ver_file) = photocraft_managed_paths()?;
    let current = std::fs::read_to_string(&ver_file)
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    match photocraft_latest_release() {
        Some((tag, url, digest)) => {
            if photocraft_update_needed(&current, &tag, exe.exists()) {
                // Update failures keep any working existing copy.
                match photocraft_download_and_extract(&dir, &url, digest.as_deref()) {
                    Ok(()) => {
                        let _ = std::fs::write(&ver_file, &tag);
                    }
                    Err(e) => {
                        if !exe.exists() {
                            return Err(e);
                        }
                    }
                }
            }
        }
        None => {
            if !exe.exists() {
                return Err(
                    "Photocraft bulunamadı ve indirilemedi (internet bağlantısı gerekli)"
                        .into(),
                );
            }
        }
    }
    // The returned path must be the executable FILE itself — an extracted
    // layout that nests it deeper (or a stray directory of that name)
    // must not read as a successful install.
    if exe.is_file() {
        Ok(exe.to_string_lossy().into_owned())
    } else {
        Err("Photocraft kurulamadı".into())
    }
}


// ---------------------------------------------------------------------------
// BRF viewer: parse_brf_summary / parse_brf_mesh (docs/bilgi/brf-formati.md)
// ---------------------------------------------------------------------------

/// Reads at most `max + 1` bytes; `None` when the file is larger than `max`
/// (or cannot be read). Scan budgets must bound the read itself, not just
/// metadata checked beforehand — a growing file must not slurp to EOF.
pub(crate) fn read_bytes_capped(path: &Path, max: usize) -> Option<Vec<u8>> {
    use std::io::Read as _;
    let mut file = std::fs::File::open(path).ok()?;
    let mut buf = Vec::new();
    file.by_ref()
        .take(max as u64 + 1)
        .read_to_end(&mut buf)
        .ok()?;
    if buf.len() > max {
        None
    } else {
        Some(buf)
    }
}

#[cfg(test)]
mod talk_line_tests {
    use super::talk_line_save_inner;
    use std::path::PathBuf;

    fn project(tag: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "uw-talk-line-test-{}-{tag}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("features")).unwrap();
        std::fs::write(root.join("main.uw"), "fn main() {}\n").unwrap();
        std::fs::write(
            root.join("features").join("demo.uw"),
            "var gold = 5\ntalk start -> lord_start \"Selam, {gold} altın!\" when gold > 0 {\n  gold += 1\n}\nreply lord_start -> close_window \"Hoşça kal.\"\n",
        )
        .unwrap();
        root
    }

    #[test]
    fn talk_line_text_is_replaced_and_escaped() {
        let root = project("save");
        let root_s = root.to_string_lossy().into_owned();
        talk_line_save_inner(
            &root_s,
            "features/demo.uw",
            2,
            "Merhaba \"dostum\", {gold} altınla hoş geldin!",
            "start",
            "lord_start",
            false,
        )
        .expect("talk line save");
        let text = std::fs::read_to_string(root.join("features").join("demo.uw")).unwrap();
        assert!(
            text.contains("Merhaba \\\"dostum\\\", {gold} altınla hoş geldin!"),
            "{text}"
        );
        // The rest of the line (condition/body) is untouched.
        assert!(text.contains("when gold > 0"), "{text}");
        assert!(text.contains("reply lord_start -> close_window \"Hoşça kal.\""), "{text}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn non_talk_line_is_refused_without_touching_the_file() {
        let root = project("refuse");
        let root_s = root.to_string_lossy().into_owned();
        let before = std::fs::read_to_string(root.join("features").join("demo.uw")).unwrap();
        // Line 1 is `var gold = 5` — a drifted line number must not edit it.
        assert!(talk_line_save_inner(&root_s, "features/demo.uw", 1, "x", "start", "lord_start", false).is_err());
        // Right line, wrong identity (state pair / speaker) also refuses.
        assert!(talk_line_save_inner(&root_s, "features/demo.uw", 2, "x", "start", "lord_start", true).is_err());
        assert!(talk_line_save_inner(&root_s, "features/demo.uw", 2, "x", "other", "lord_start", false).is_err());
        assert!(talk_line_save_inner(&root_s, "features/demo.uw", 4, "x", "start", "lord_start", false).is_err());
        // Absolute paths are refused too.
        let abs = root.join("features").join("demo.uw");
        assert!(
            talk_line_save_inner(&root_s, &abs.to_string_lossy(), 2, "x", "start", "lord_start", false).is_err()
        );
        let after = std::fs::read_to_string(root.join("features").join("demo.uw")).unwrap();
        assert_eq!(before, after);
        let _ = std::fs::remove_dir_all(&root);
    }
}

#[cfg(test)]
mod create_dir_tests {
    use super::{create_dir_inner, delete_entry_inner, rename_entry_inner, write_lock_temp_with};

    fn fresh_root(tag: &str) -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!(
            "uw_studio_rename_{}_{}_{}",
            tag,
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("features")).unwrap();
        std::fs::write(root.join("main.uw"), "fn main() {}\n").unwrap();
        root
    }

    #[test]
    fn rename_in_core_project_moves_slots_lock_module_names() {
        let root = fresh_root("lock_moves");
        let root_s = root.to_string_lossy().to_string();
        std::fs::create_dir_all(root.join("features").join("sistemler")).unwrap();
        std::fs::create_dir_all(root.join("features").join("core")).unwrap();
        let old = root.join("features").join("sistemler").join("stamina.uw");
        let new = root.join("features").join("core").join("stamina.uw");
        std::fs::write(&old, "fn drain() {}\n").unwrap();
        std::fs::write(
            root.join("slots.lock"),
            "[agent]\nstamina = 7\n\n[modules]\n\"features/sistemler/stamina.uw\" = \"sistemler_stamina\"\n\"main.uw\" = \"main\"\n",
        )
        .unwrap();

        rename_entry_inner(
            &old.to_string_lossy(),
            &new.to_string_lossy(),
            &root_s,
        )
        .expect("rename file in core project");
        assert!(!old.exists());
        assert!(new.exists());
        let lock = uw_core::slots::SlotLock::parse(
            &std::fs::read_to_string(root.join("slots.lock")).unwrap(),
        )
        .unwrap();
        assert_eq!(lock.module("features/core/stamina.uw"), Some("sistemler_stamina"));
        assert_eq!(lock.module("features/sistemler/stamina.uw"), None);
        assert_eq!(lock.module("main.uw"), Some("main"));
        assert_eq!(lock.get("agent", "stamina"), Some(7));

        // Renaming a folder moves every `.uw` lock key under it, keeping module names.
        std::fs::write(root.join("features").join("core").join("extra.uw"), "fn x() {}\n").unwrap();
        let mut lock = lock;
        lock.set_module("features/core/extra.uw", "core_extra");
        std::fs::write(root.join("slots.lock"), lock.to_text()).unwrap();
        let old_dir = root.join("features").join("core");
        let new_dir = root.join("features").join("cekirdek");
        rename_entry_inner(
            &old_dir.to_string_lossy(),
            &new_dir.to_string_lossy(),
            &root_s,
        )
        .expect("rename folder in core project");
        assert!(!old_dir.exists());
        assert!(new_dir.join("stamina.uw").is_file());
        let lock = uw_core::slots::SlotLock::parse(
            &std::fs::read_to_string(root.join("slots.lock")).unwrap(),
        )
        .unwrap();
        assert_eq!(lock.module("features/cekirdek/stamina.uw"), Some("sistemler_stamina"));
        assert_eq!(lock.module("features/cekirdek/extra.uw"), Some("core_extra"));
        assert_eq!(lock.module("features/core/stamina.uw"), None);
        assert_eq!(lock.module("features/core/extra.uw"), None);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn rename_in_core_project_keeps_file_when_slots_lock_cannot_be_written() {
        let root = fresh_root("lock_fails");
        let root_s = root.to_string_lossy().to_string();
        let old = root.join("features").join("a.uw");
        let new = root.join("features").join("b.uw");
        std::fs::write(&old, "fn a() {}\n").unwrap();
        // A directory at `slots.lock` cannot be read as the lock file: the move must fail.
        std::fs::create_dir_all(root.join("slots.lock")).unwrap();

        let refused = rename_entry_inner(
            &old.to_string_lossy(),
            &new.to_string_lossy(),
            &root_s,
        );
        assert!(refused.is_err(), "lock could not be read: move must fail");
        assert!(old.is_file(), "the file must stay at its old path");
        assert!(!new.exists());

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn rename_in_core_project_allows_same_stem_in_another_folder() {
        let root = fresh_root("same_stem");
        let root_s = root.to_string_lossy().to_string();
        std::fs::create_dir_all(root.join("features").join("a")).unwrap();
        std::fs::create_dir_all(root.join("features").join("b")).unwrap();
        std::fs::create_dir_all(root.join("features").join("c")).unwrap();
        let old = root.join("features").join("a").join("x.uw");
        let other = root.join("features").join("b").join("x.uw");
        let new = root.join("features").join("c").join("x.uw");
        std::fs::write(&old, "fn a() {}\n").unwrap();
        std::fs::write(&other, "fn b() {}\n").unwrap();
        std::fs::write(
            root.join("slots.lock"),
            "[modules]\n\"features/a/x.uw\" = \"a_x\"\n\"features/b/x.uw\" = \"b_x\"\n\"main.uw\" = \"main\"\n",
        )
        .unwrap();

        rename_entry_inner(
            &old.to_string_lossy(),
            &new.to_string_lossy(),
            &root_s,
        )
        .expect("same-named files in different folders are allowed");
        assert!(!old.exists());
        assert!(new.is_file());
        assert!(other.is_file());
        let lock = uw_core::slots::SlotLock::parse(
            &std::fs::read_to_string(root.join("slots.lock")).unwrap(),
        )
        .unwrap();
        assert_eq!(lock.module("features/c/x.uw"), Some("a_x"));
        assert_eq!(lock.module("features/b/x.uw"), Some("b_x"));
        assert_eq!(lock.module("features/a/x.uw"), None);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn rename_in_core_project_ignores_stale_slots_lock_new() {
        let root = fresh_root("stale_new");
        let root_s = root.to_string_lossy().to_string();
        let old = root.join("features").join("a.uw");
        let new = root.join("features").join("b.uw");
        std::fs::write(&old, "fn a() {}\n").unwrap();
        std::fs::write(
            root.join("slots.lock"),
            "[modules]\n\"features/a.uw\" = \"a\"\n",
        )
        .unwrap();
        // A crash leftover at the old fixed temp name (even a directory) must not block the move.
        std::fs::create_dir_all(root.join("slots.lock.new")).unwrap();
        std::fs::write(root.join("slots.lock.new").join("junk"), "").unwrap();

        rename_entry_inner(
            &old.to_string_lossy(),
            &new.to_string_lossy(),
            &root_s,
        )
        .expect("stale slots.lock.new must not block the move");
        assert!(!old.exists());
        assert!(new.is_file());
        let lock = uw_core::slots::SlotLock::parse(
            &std::fs::read_to_string(root.join("slots.lock")).unwrap(),
        )
        .unwrap();
        assert_eq!(lock.module("features/b.uw"), Some("a"));
        assert_eq!(lock.module("features/a.uw"), None);
        let leftovers: Vec<String> = std::fs::read_dir(&root)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.starts_with("slots.lock.") && n.ends_with(".new") && n != "slots.lock.new")
            .collect();
        assert!(leftovers.is_empty(), "temporary lock file left behind: {leftovers:?}");

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn lock_temp_write_failure_removes_partial_file() {
        let root = fresh_root("temp_fail");
        let lock_path = root.join("slots.lock");
        std::fs::write(&lock_path, "[modules]\n").unwrap();
        let err = write_lock_temp_with(&lock_path, "new text", |_, _| {
            Err(std::io::Error::new(std::io::ErrorKind::Other, "disk full"))
        })
        .expect_err("write failure must surface");
        assert!(err.contains("disk full"), "{err}");
        let leftovers: Vec<String> = std::fs::read_dir(&root)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.starts_with("slots.lock.") && n.ends_with(".new"))
            .collect();
        assert!(leftovers.is_empty(), "failed write left a temp file: {leftovers:?}");
        assert_eq!(std::fs::read_to_string(&lock_path).unwrap(), "[modules]\n");

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn delete_and_rename_enforce_workspace_boundary_and_safe_ops() {
        let root = std::env::temp_dir().join(format!(
            "uw_studio_fs_ops_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let outside = std::env::temp_dir().join(format!(
            "uw_studio_fs_outside_{}.txt",
            std::process::id()
        ));
        std::fs::create_dir_all(root.join("features")).unwrap();
        let f1 = root.join("features").join("a.uw");
        let f2 = root.join("features").join("b.uw");
        let f_existing = root.join("features").join("keep.uw");
        std::fs::write(&f1, "fn a() {}").unwrap();
        std::fs::write(&f_existing, "fn keep() {}").unwrap();
        std::fs::write(&outside, "do not touch").unwrap();

        let root_s = root.to_string_lossy().to_string();
        let f1_s = f1.to_string_lossy().to_string();
        let f2_s = f2.to_string_lossy().to_string();
        let keep_s = f_existing.to_string_lossy().to_string();
        let out_s = outside.to_string_lossy().to_string();

        // Refuses deleting root or outside workspace.
        assert!(delete_entry_inner(&root_s, &root_s).is_err());
        assert!(delete_entry_inner(&out_s, &root_s).is_err());
        assert!(outside.exists());

        // Refuses overwriting existing distinct file on rename.
        assert!(rename_entry_inner(&f1_s, &keep_s, &root_s).is_err());
        assert!(f1.exists());

        // Happy-path rename within workspace.
        rename_entry_inner(&f1_s, &f2_s, &root_s).expect("rename file");
        assert!(!f1.exists());
        assert!(f2.exists());

        // Happy-path delete file and directory within workspace.
        delete_entry_inner(&f2_s, &root_s).expect("delete file");
        assert!(!f2.exists());
        delete_entry_inner(&root.join("features").to_string_lossy(), &root_s).expect("delete dir");
        assert!(!root.join("features").exists());

        let _ = std::fs::remove_file(&outside);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn create_dir_creates_parents_and_rejects_empty_and_file_paths() {
        assert!(create_dir_inner("").is_err());
        assert!(create_dir_inner("   ").is_err());
        // Native components (backslash literals are one filename on Unix).
        let kit_path = std::path::PathBuf::from("x")
            .join("Module_system 1.171")
            .join("y")
            .to_string_lossy()
            .into_owned();
        assert!(create_dir_inner(&kit_path).is_err());

        let base = std::env::temp_dir().join(format!(
            "uw_studio_create_dir_{}_{}",
            std::process::id(),
            "parents"
        ));
        let _ = std::fs::remove_dir_all(&base);
        let nested = base.join("a").join("b").join("c");
        create_dir_inner(&nested.to_string_lossy()).expect("nested dir creation");
        assert!(nested.is_dir());
        // Idempotent on an existing directory.
        create_dir_inner(&nested.to_string_lossy()).expect("existing dir is ok");

        let file = base.join("file.txt");
        std::fs::write(&file, "x").expect("write temp file");
        assert!(create_dir_inner(&file.to_string_lossy()).is_err());

        let _ = std::fs::remove_dir_all(&base);
    }
}

#[cfg(test)]
mod save_record_text_tests {
    use super::{
        escape_uw_string_literal, find_record_field_literals, save_record_text_inner,
    };
    use std::path::{Path, PathBuf};

    fn fresh_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "uw_studio_save_record_text_{}_{}",
            std::process::id(),
            tag
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    fn write_file(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().expect("temp file has a parent"))
            .expect("create temp parent");
        std::fs::write(path, text).expect("write temp file");
    }

    fn read(path: &Path) -> String {
        std::fs::read_to_string(path).expect("read temp file")
    }

    #[test]
    fn roundtrip_replaces_only_the_target_literal_escapes_included() {
        let root = fresh_dir("roundtrip");
        let file = root.join("main.uw");
        let original = "troop knight_1 {\r\n  name \"Ser Knight\" // keep {me}\r\n  level 25\r\n}\r\n\r\ntroop other_1 {\r\n  name \"Other\"\r\n}\r\n";
        write_file(&file, original);

        // Quotes, a backslash and a newline in the new text must survive as
        // .uw escapes, exactly like the decompiler's write_str.
        let saved = save_record_text_inner(
            &root.to_string_lossy(),
            "troops",
            "knight_1",
            "name",
            "Şövalye \"Yeni\"\nC:\\yol",
        )
        .expect("save must succeed");
        assert_eq!(saved, file.to_string_lossy().into_owned());

        let expected = "troop knight_1 {\r\n  name \"Şövalye \\\"Yeni\\\"\\nC:\\\\yol\" // keep {me}\r\n  level 25\r\n}\r\n\r\ntroop other_1 {\r\n  name \"Other\"\r\n}\r\n";
        assert_eq!(read(&file), expected);

        // Reading back through project_records yields the escaped token, so
        // the panel preview shows exactly what was written.
        let tables = super::project_records_inner(root.to_string_lossy().into_owned())
            .expect("project records parse after save")
            .tables;
        let tokens: Vec<String> = tables["troops"][0]
            .value
            .as_array()
            .expect("token array")
            .iter()
            .map(|v| v.as_str().expect("token").to_string())
            .collect();
        assert_eq!(
            tokens,
            ["name", "\"Şövalye \\\"Yeni\\\"\\nC:\\\\yol\"", "level", "25"]
        );
        assert_eq!(tables["troops"][1].id, "other_1");

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn override_and_like_headers_are_found() {
        let root = fresh_dir("headers");
        let file = root.join("f.uw");
        write_file(
            &file,
            "override faction kingdom_1 {\n  name \"Eski\"\n}\n\nitem my_sword like iron_shield {\n  name \"Kılıç\"\n}\n",
        );
        save_record_text_inner(&root.to_string_lossy(), "factions", "kingdom_1", "name", "Yeni Krallık")
            .expect("override header save");
        save_record_text_inner(&root.to_string_lossy(), "items", "my_sword", "name", "")
            .expect("like header save to empty text");
        assert_eq!(
            read(&file),
            "override faction kingdom_1 {\n  name \"Yeni Krallık\"\n}\n\nitem my_sword like iron_shield {\n  name \"\"\n}\n"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn ambiguous_anchor_is_refused_and_files_stay_untouched() {
        // Duplicate record header across two files.
        let root = fresh_dir("ambig_header");
        let a = root.join("a.uw");
        let b = root.join("sub").join("b.uw");
        let text_a = "troop dup {\n  name \"A\"\n}\n";
        let text_b = "troop dup {\n  name \"B\"\n}\n";
        write_file(&a, text_a);
        write_file(&b, text_b);
        let err = save_record_text_inner(&root.to_string_lossy(), "troops", "dup", "name", "X")
            .expect_err("duplicate header must be refused");
        assert!(err.contains("belirsiz"), "unexpected error: {err}");
        assert_eq!(read(&a), text_a);
        assert_eq!(read(&b), text_b);
        let _ = std::fs::remove_dir_all(&root);

        // Same field twice inside one record (incl. a nested block).
        let root = fresh_dir("ambig_field");
        let file = root.join("main.uw");
        let original = "troop knight_1 {\n  name \"Dış\"\n  nested {\n    name \"İç\"\n  }\n}\n";
        write_file(&file, original);
        let err = save_record_text_inner(&root.to_string_lossy(), "troops", "knight_1", "name", "X")
            .expect_err("repeated field must be refused");
        assert!(err.contains("belirsiz"), "unexpected error: {err}");
        assert_eq!(read(&file), original);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn missing_record_or_field_is_refused_without_touching_the_file() {
        let root = fresh_dir("missing");
        let file = root.join("main.uw");
        let original = "troop knight_1 {\n  name \"Ser\"\n}\n";
        write_file(&file, original);
        assert!(save_record_text_inner(&root.to_string_lossy(), "troops", "yok", "name", "X").is_err());
        assert!(save_record_text_inner(&root.to_string_lossy(), "troops", "knight_1", "title", "X").is_err());
        // Wrong table for the header kind must not match either.
        assert!(save_record_text_inner(&root.to_string_lossy(), "items", "knight_1", "name", "X").is_err());
        assert!(save_record_text_inner(&root.to_string_lossy(), "troops", "knight_1", "a b", "X").is_err());
        assert_eq!(read(&file), original);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn literal_finding_skips_strings_and_comments() {
        let content = "troop knight_1 {\n  // name \"yorumdaki\"\n  note \"name \\\"sahte\\\" {\"\n  name \"Gerçek {s10} Ad\"\n}\n";
        let ranges = find_record_field_literals(content, "troops", "knight_1", "name");
        assert_eq!(ranges.len(), 1);
        let (start, end) = ranges[0];
        assert_eq!(&content[start..end], "\"Gerçek {s10} Ad\"");
        assert_eq!(
            escape_uw_string_literal("a\"b\\c\nd\r\ne"),
            "\"a\\\"b\\\\c\\nd\\ne\""
        );
    }
}

#[cfg(test)]
mod check_output_and_guards_tests {
    use super::{
        parse_check_output, validate_capture_prog, validate_launchable_exe, write_text_file_inner,
    };

    const CLEAN: &str = "{\"summary\":{\"errors\":0,\"warnings\":0}}\n";
    const ONE_ERROR: &str = "{\"file\":\"main.uw\",\"line\":1,\"column\":1,\"end_line\":1,\"end_column\":2,\"severity\":\"error\",\"code\":\"E1\",\"message\":\"bozuk\"}\n{\"summary\":{\"errors\":1,\"warnings\":0}}\n";

    #[test]
    fn clean_and_findings_outputs_parse() {
        let clean = parse_check_output(CLEAN, "", Some(0)).expect("clean parse");
        assert!(clean.is_empty());
        let findings = parse_check_output(ONE_ERROR, "", Some(1)).expect("findings parse");
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].message, "bozuk");
    }

    #[test]
    fn crashing_binary_is_never_clean() {
        // Panic exit code with noise on stderr.
        let err = parse_check_output("", "thread 'main' panicked at src/main.rs:1", Some(101))
            .expect_err("panic code must fail");
        assert!(err.contains("101"), "{err}");
        assert!(err.contains("panicked"), "{err}");
        // No summary line (e.g. /bin/true or a wrong binary): not clean.
        assert!(parse_check_output("", "", Some(0)).is_err());
        assert!(parse_check_output("hello\n", "", Some(0)).is_err());
        // Killed by signal: no code.
        assert!(parse_check_output(CLEAN, "", None).is_err());
        // Exit 1 but summary says 0 errors and no diagnostics: inconsistent.
        assert!(parse_check_output(CLEAN, "", Some(1)).is_err());
    }

    #[test]
    fn malformed_lines_are_surfaced_not_skipped() {
        let mixed = format!("{ONE_ERROR}bu satır json değil\n");
        let err = parse_check_output(&mixed, "", Some(1)).expect_err("malformed must fail");
        assert!(err.contains("çözümlenemeyen"), "{err}");
        // JSON but not a diagnostic (no message, no summary): also malformed.
        let odd = format!("{ONE_ERROR}{{\"bir\":\"nesne\"}}\n");
        assert!(parse_check_output(&odd, "", Some(1)).is_err());
    }

    #[test]
    fn capture_prog_allowlist_is_git_readonly_only() {
        let ok = |p: &str, a: &[&str]| {
            validate_capture_prog(p, &a.iter().map(|s| s.to_string()).collect::<Vec<_>>()).is_ok()
        };
        assert!(ok("git", &["status", "--porcelain"]));
        assert!(ok("git.exe", &["diff", "--", "x.uw"]));
        // Native path components (a backslash literal is one filename on Unix).
        let git_path = std::path::PathBuf::from("tools")
            .join("git.exe")
            .to_string_lossy()
            .into_owned();
        assert!(ok(&git_path, &["log", "-1"]));
        assert!(!ok("powershell", &["-Command", "x"]));
        assert!(!ok("git", &["push"]));
        assert!(!ok("git", &["checkout", "."]));
        assert!(!ok("git", &["-C", "dir", "status"]));
        assert!(!ok("git", &[]));
        assert!(!ok("rm", &["-rf", "/"]));
    }

    #[test]
    fn launch_exe_requires_existing_executable_file() {
        let dir = std::env::temp_dir().join(format!("uw_studio_launch_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        let exe = dir.join("game.exe");
        std::fs::write(&exe, b"MZ").expect("fake exe");
        let txt = dir.join("notes.txt");
        std::fs::write(&txt, b"hi").expect("txt file");
        assert!(validate_launchable_exe(&exe.to_string_lossy()).is_ok());
        assert!(validate_launchable_exe(&txt.to_string_lossy()).is_err());
        assert!(validate_launchable_exe(&dir.join("missing.exe").to_string_lossy()).is_err());
        assert!(validate_launchable_exe(&dir.to_string_lossy()).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn write_text_file_is_atomic_and_creates_parents() {
        let dir = std::env::temp_dir().join(format!(
            "uw_studio_write_atomic_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let nested = dir.join("a").join("b").join("main.uw");
        write_text_file_inner(&nested.to_string_lossy(), "ilk içerik").expect("first write");
        assert_eq!(std::fs::read_to_string(&nested).expect("read"), "ilk içerik");
        write_text_file_inner(&nested.to_string_lossy(), "ikinci içerik").expect("rewrite");
        assert_eq!(std::fs::read_to_string(&nested).expect("read"), "ikinci içerik");
        let leftovers: Vec<String> = std::fs::read_dir(nested.parent().expect("parent"))
            .expect("list")
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.contains(".uw-studio-"))
            .collect();
        assert!(leftovers.is_empty(), "temp residue: {leftovers:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod main_import_tests {
    use super::{
        ensure_file_import_inner, ensure_project_file_import_inner, remove_file_import_inner,
        remove_project_file_import_inner,
    };
    use std::path::{Path, PathBuf};

    fn fresh_project(tag: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "uw_studio_main_import_{}_{}_{}",
            tag,
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    fn touch(root: &Path, rel: &str) {
        let path = root.join(rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(path, "fn demo() {}\n").unwrap();
    }

    #[test]
    fn file_import_maps_free_paths_and_preserves_bom_crlf_comments() {
        // features/x.uw -> `import x`, a/b/x.uw -> `import a.b.x`; comments, line order,
        // CRLF and the BOM of main.uw stay byte-for-byte intact.
        let root = fresh_project("paths");
        touch(&root, "a/b/x.uw");
        touch(&root, "features/y.uw");
        let before = "\u{feff}// Başlık yorumu\r\nimport alpha.first // satır sonu yorumu\r\n\r\n// import beta.sahte (yorum satırı)\r\n// orta yorum\r\nimport beta.second\r\n\r\n// kod öncesi yorum\r\nvar x = 0\r\n";
        std::fs::write(root.join("main.uw"), before).unwrap();

        let root_s = root.to_string_lossy().into_owned();
        let nested = root.join("a").join("b").join("x.uw");
        assert!(ensure_file_import_inner(&root_s, &nested.to_string_lossy()).expect("nested import"));
        let after = std::fs::read_to_string(root.join("main.uw")).unwrap();
        let expected = "\u{feff}// Başlık yorumu\r\nimport alpha.first // satır sonu yorumu\r\n\r\n// import beta.sahte (yorum satırı)\r\n// orta yorum\r\nimport beta.second\r\nimport a.b.x\r\n\r\n// kod öncesi yorum\r\nvar x = 0\r\n";
        assert_eq!(after, expected);
        uw_core::parse("main", "main.uw", &after).expect("updated main parses cleanly");

        assert!(ensure_project_file_import_inner(&root, "features/y.uw").expect("features import"));
        let after2 = std::fs::read_to_string(root.join("main.uw")).unwrap();
        let expected2 = expected.replace("import a.b.x\r\n", "import a.b.x\r\nimport y\r\n");
        assert_eq!(after2, expected2);
        uw_core::parse("main", "main.uw", &after2).expect("updated main parses cleanly");

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn file_import_aliases_conflicting_bound_name_with_folder_and_name() {
        let root = fresh_project("alias");
        touch(&root, "deneme/stamina.uw");
        touch(&root, "yeni/harita.uw");
        let initial = "import ozellikler.stamina\nimport baska.mod as harita\n\nvar x = 0\n";
        std::fs::write(root.join("main.uw"), initial).unwrap();

        assert!(ensure_project_file_import_inner(&root, "deneme/stamina.uw").expect("alias add"));
        let text = std::fs::read_to_string(root.join("main.uw")).unwrap();
        assert!(text.contains("import deneme.stamina as deneme_stamina\n"), "{text}");
        // Another import's `as` alias is a bound name too and must be avoided as well.
        assert!(ensure_project_file_import_inner(&root, "yeni/harita.uw").expect("alias add 2"));
        let text = std::fs::read_to_string(root.join("main.uw")).unwrap();
        assert!(text.contains("import yeni.harita as yeni_harita\n"), "{text}");
        assert!(text.contains("import ozellikler.stamina\n"), "{text}");
        assert!(text.contains("import baska.mod as harita\n"), "{text}");
        uw_core::parse("main", "main.uw", &text).expect("aliased imports parse cleanly");

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn file_import_skips_duplicates_and_non_project_files() {
        let root = fresh_project("skip");
        touch(&root, "deneme/stamina.uw");
        touch(&root, "baska/stamina.uw");
        touch(&root, "notes.txt");
        touch(&root, "features/solo.uw");
        let original = "// kullanıcı yorumu\nimport deneme.stamina\nimport baska.stamina as bs\n\nvar x = 0\n";
        std::fs::write(root.join("main.uw"), original).unwrap();

        // Already imported plain or aliased: no new line, file byte-identical.
        assert!(!ensure_project_file_import_inner(&root, "deneme/stamina.uw").expect("plain duplicate"));
        assert!(!ensure_project_file_import_inner(&root, "baska/stamina.uw").expect("aliased duplicate"));
        assert_eq!(std::fs::read_to_string(root.join("main.uw")).unwrap(), original);

        // Non-uw files and main.uw itself are never imported.
        assert!(!ensure_project_file_import_inner(&root, "notes.txt").expect("non-uw no-op"));
        assert!(!ensure_project_file_import_inner(&root, "main.uw").expect("main no-op"));
        assert_eq!(std::fs::read_to_string(root.join("main.uw")).unwrap(), original);

        // A project without main.uw is left untouched.
        let bare = fresh_project("no_main");
        touch(&bare, "features/solo.uw");
        assert!(!ensure_project_file_import_inner(&bare, "features/solo.uw").expect("no main.uw no-op"));
        assert!(!bare.join("main.uw").exists());

        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&bare);
    }

    #[test]
    fn add_then_remove_import_restores_file_byte_for_byte() {
        let root = fresh_project("roundtrip");
        touch(&root, "a/b/x.uw");
        let before = "\u{feff}// Başlık yorumu\r\nimport alpha.first // satır sonu yorumu\r\n\r\n// import beta.sahte (yorum satırı)\r\n// orta yorum\r\nimport beta.second\r\n\r\n// kod öncesi yorum\r\nvar x = 0\r\n";
        std::fs::write(root.join("main.uw"), before).unwrap();
        let root_s = root.to_string_lossy().into_owned();
        let nested = root.join("a").join("b").join("x.uw");
        let nested_s = nested.to_string_lossy().into_owned();

        assert!(ensure_file_import_inner(&root_s, &nested_s).expect("add import"));
        let after_add = std::fs::read_to_string(root.join("main.uw")).unwrap();
        assert_ne!(after_add, before);
        assert!(after_add.contains("import a.b.x\r\n"), "{after_add}");
        assert!(after_add.starts_with('\u{feff}'), "BOM kept");

        assert!(remove_file_import_inner(&root_s, &nested_s).expect("remove import"));
        let after_remove = std::fs::read_to_string(root.join("main.uw")).unwrap();
        assert_eq!(after_remove, before, "add then remove must restore the original bytes");

        // Removing again (no matching import left) changes nothing.
        assert!(!remove_file_import_inner(&root_s, &nested_s).expect("second remove"));
        assert_eq!(std::fs::read_to_string(root.join("main.uw")).unwrap(), before);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn remove_import_keeps_trailing_comment_other_lines_and_aliased_match() {
        let root = fresh_project("comment");
        touch(&root, "features/demo.uw");
        touch(&root, "features/keep.uw");
        let before = "// üst yorum\r\nimport keep\r\n  import demo as d // bu yorum kalsın\r\nimport alpha.beta\r\n\r\nvar x = 0 // kod yorumu\r\n";
        std::fs::write(root.join("main.uw"), before).unwrap();

        assert!(remove_project_file_import_inner(&root, "features/demo.uw").expect("remove alias"));
        let after = std::fs::read_to_string(root.join("main.uw")).unwrap();
        let expected = "// üst yorum\r\nimport keep\r\n   // bu yorum kalsın\r\nimport alpha.beta\r\n\r\nvar x = 0 // kod yorumu\r\n";
        assert_eq!(after, expected);
        uw_core::parse("main", "main.uw", &after).expect("updated main parses cleanly");

        // Non-project paths, main.uw itself, files not imported and a missing main are no-ops.
        assert!(!remove_project_file_import_inner(&root, "notes.txt").expect("non-uw no-op"));
        assert!(!remove_project_file_import_inner(&root, "main.uw").expect("main no-op"));
        touch(&root, "features/never.uw");
        assert!(!remove_project_file_import_inner(&root, "features/never.uw").expect("not imported"));
        assert_eq!(std::fs::read_to_string(root.join("main.uw")).unwrap(), after);
        let bare = fresh_project("remove_no_main");
        touch(&bare, "features/solo.uw");
        assert!(!remove_project_file_import_inner(&bare, "features/solo.uw").expect("no main no-op"));
        assert!(!bare.join("main.uw").exists());

        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&bare);
    }
}

#[cfg(test)]
mod rename_import_tests {
    use super::rename_entry_inner;
    use std::path::{Path, PathBuf};

    fn fresh_project(tag: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "uw_studio_rename_imports_{}_{}_{}",
            tag,
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    fn write_file(root: &Path, rel: &str, text: &str) {
        let path = root.join(rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(path, text).unwrap();
    }

    fn read(root: &Path, rel: &str) -> String {
        std::fs::read_to_string(root.join(rel)).unwrap()
    }

    fn parse_ok(rel: &str, text: &str) {
        let stem = Path::new(rel)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("main");
        uw_core::parse(stem, rel, text).unwrap_or_else(|errs| {
            panic!("{rel} must parse: {:?}\n{text}", errs.iter().map(|e| &e.message).collect::<Vec<_>>())
        });
    }

    fn temp_leftovers(root: &Path) -> Vec<String> {
        let mut out = Vec::new();
        let mut stack = vec![root.to_path_buf()];
        while let Some(dir) = stack.pop() {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                let name = entry.file_name().to_string_lossy().into_owned();
                if path.is_dir() {
                    stack.push(path);
                } else if name.contains(".uw-rename-") {
                    out.push(path.display().to_string());
                }
            }
        }
        out
    }

    fn lock_text(root: &Path) -> String {
        std::fs::read_to_string(root.join("slots.lock")).unwrap()
    }

    #[test]
    fn rename_uw_file_rewrites_all_imports_and_keeps_bound_names() {
        let root = fresh_project("file");
        let root_s = root.to_string_lossy().into_owned();
        std::fs::create_dir_all(root.join("lib")).unwrap();
        let main_before = "\u{feff}// main comment\r\nimport old\r\nimport old as h\r\n\r\nvar marker = 1\r\n";
        write_file(&root, "main.uw", main_before);
        write_file(&root, "features/old.uw", "const N = 7\n");
        write_file(
            &root,
            "features/user.uw",
            "import old // keep this comment\r\nfn doubled() -> number {\r\n    return old.N + old.N\r\n}\r\n",
        );
        write_file(
            &root,
            "slots.lock",
            "[modules]\n\"features/old.uw\" = \"old\"\n\"features/user.uw\" = \"user\"\n\"main.uw\" = \"main\"\n",
        );

        let old = root.join("features").join("old.uw");
        let new = root.join("lib").join("renamed.uw");
        rename_entry_inner(&old.to_string_lossy(), &new.to_string_lossy(), &root_s)
            .expect("rename rewrites imports");
        assert!(!old.exists());
        assert!(new.is_file());
        let main_after = read(&root, "main.uw");
        assert_eq!(
            main_after,
            "\u{feff}// main comment\r\nimport lib.renamed as old\r\nimport lib.renamed as h\r\n\r\nvar marker = 1\r\n",
            "BOM, CRLF, comments and order kept; changed bound name gets `as old`, explicit alias stays"
        );
        parse_ok("main.uw", &main_after);
        let user_after = read(&root, "features/user.uw");
        assert_eq!(
            user_after,
            "import lib.renamed as old // keep this comment\r\nfn doubled() -> number {\r\n    return old.N + old.N\r\n}\r\n"
        );
        parse_ok("features/user.uw", &user_after);
        let lock = uw_core::slots::SlotLock::parse(&lock_text(&root)).unwrap();
        assert_eq!(lock.module("lib/renamed.uw"), Some("old"));
        assert_eq!(lock.module("features/old.uw"), None);
        assert_eq!(lock.module("features/user.uw"), Some("user"));
        assert_eq!(lock.module("main.uw"), Some("main"));
        assert!(temp_leftovers(&root).is_empty(), "{:?}", temp_leftovers(&root));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn rename_without_lock_still_rewrites_imports_and_keeps_same_bound_name_unaliased() {
        let root = fresh_project("nolock");
        let root_s = root.to_string_lossy().into_owned();
        std::fs::create_dir_all(root.join("other")).unwrap();
        write_file(&root, "main.uw", "import sub.x\n");
        write_file(&root, "features/sub/x.uw", "const N = 1\n");
        let old = root.join("features").join("sub").join("x.uw");
        let new = root.join("other").join("x.uw");
        rename_entry_inner(&old.to_string_lossy(), &new.to_string_lossy(), &root_s)
            .expect("rename without slots.lock");
        assert!(new.is_file() && !old.exists());
        assert!(!root.join("slots.lock").exists());
        let main_after = read(&root, "main.uw");
        assert_eq!(
            main_after, "import other.x\n",
            "same last name keeps binding without `as`"
        );
        parse_ok("main.uw", &main_after);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn rename_folder_rewrites_imports_inside_and_outside_and_moves_lock_keys() {
        let root = fresh_project("folder");
        let root_s = root.to_string_lossy().into_owned();
        write_file(
            &root,
            "main.uw",
            "import lib.old.a\nimport lib.old.a as b\nimport lib.old.user\n",
        );
        write_file(&root, "lib/old/a.uw", "const N = 1\n");
        write_file(
            &root,
            "lib/old/user.uw",
            "import lib.old.a as aa // içerideki import\r\nfn f() -> number {\r\n    return aa.N\r\n}\r\n",
        );
        write_file(
            &root,
            "slots.lock",
            "[modules]\n\"lib/old/a.uw\" = \"old_a\"\n\"lib/old/user.uw\" = \"old_user\"\n\"main.uw\" = \"main\"\n",
        );
        let old = root.join("lib").join("old");
        let new = root.join("lib").join("yeni");
        rename_entry_inner(&old.to_string_lossy(), &new.to_string_lossy(), &root_s)
            .expect("rename folder");
        assert!(!old.exists());
        assert!(new.join("a.uw").is_file());
        assert!(new.join("user.uw").is_file());
        let main_after = read(&root, "main.uw");
        assert_eq!(
            main_after,
            "import lib.yeni.a\nimport lib.yeni.a as b\nimport lib.yeni.user\n"
        );
        parse_ok("main.uw", &main_after);
        let user_after = read(&root, "lib/yeni/user.uw");
        assert_eq!(
            user_after,
            "import lib.yeni.a as aa // içerideki import\r\nfn f() -> number {\r\n    return aa.N\r\n}\r\n",
            "a moved file's own import is rewritten too"
        );
        parse_ok("lib/yeni/user.uw", &user_after);
        let lock = uw_core::slots::SlotLock::parse(&lock_text(&root)).unwrap();
        assert_eq!(lock.module("lib/yeni/a.uw"), Some("old_a"));
        assert_eq!(lock.module("lib/yeni/user.uw"), Some("old_user"));
        assert_eq!(lock.module("lib/old/a.uw"), None);
        assert_eq!(lock.module("lib/old/user.uw"), None);
        assert_eq!(lock.module("main.uw"), Some("main"));
        assert!(temp_leftovers(&root).is_empty(), "{:?}", temp_leftovers(&root));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn rename_with_legacy_lock_writes_names_for_other_files_and_rewrites_imports() {
        let root = fresh_project("legacy");
        let root_s = root.to_string_lossy().into_owned();
        write_file(&root, "main.uw", "import x\n");
        write_file(&root, "features/x.uw", "const N = 1\n");
        write_file(&root, "features/y.uw", "const M = 2\n");
        write_file(&root, "slots.lock", "[agent]\n");
        let old = root.join("features").join("x.uw");
        let new = root.join("features").join("z.uw");
        rename_entry_inner(&old.to_string_lossy(), &new.to_string_lossy(), &root_s)
            .expect("legacy lock rename");
        let lock = uw_core::slots::SlotLock::parse(&lock_text(&root)).unwrap();
        assert!(!lock.is_legacy());
        assert_eq!(lock.module("features/z.uw"), Some("x"));
        assert_eq!(lock.module("features/y.uw"), Some("y"));
        assert_eq!(lock.module("main.uw"), Some("main"));
        let main_after = read(&root, "main.uw");
        assert_eq!(main_after, "import features.z as x\n");
        parse_ok("main.uw", &main_after);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn rename_in_nested_project_updates_only_that_projects_lock_and_imports() {
        let root = fresh_project("nested");
        let root_s = root.to_string_lossy().into_owned();
        write_file(&root, "main.uw", "var outer = 1\n");
        write_file(&root, "features/outer.uw", "var o = 1\n");
        write_file(
            &root,
            "slots.lock",
            "[modules]\n\"features/outer.uw\" = \"outer\"\n\"main.uw\" = \"main\"\n",
        );
        write_file(&root, "inner/main.uw", "import old\n");
        write_file(&root, "inner/old.uw", "const N = 1\n");
        write_file(&root, "inner/user.uw", "import old\nfn f() { }\n");
        write_file(
            &root,
            "inner/slots.lock",
            "[modules]\n\"old.uw\" = \"old\"\n\"user.uw\" = \"user\"\n\"main.uw\" = \"main\"\n",
        );
        let outer_lock_before = lock_text(&root);
        let outer_main_before = read(&root, "main.uw");
        let old = root.join("inner").join("old.uw");
        let new = root.join("inner").join("yeni.uw");
        rename_entry_inner(&old.to_string_lossy(), &new.to_string_lossy(), &root_s)
            .expect("rename inside nested project");
        assert!(new.is_file() && !old.exists());
        let inner_lock = uw_core::slots::SlotLock::parse(&lock_text(&root.join("inner"))).unwrap();
        assert_eq!(inner_lock.module("yeni.uw"), Some("old"));
        assert_eq!(inner_lock.module("old.uw"), None);
        assert_eq!(inner_lock.module("user.uw"), Some("user"));
        let main_after = read(&root, "inner/main.uw");
        assert_eq!(main_after, "import yeni as old\n");
        assert_eq!(read(&root, "inner/user.uw"), "import yeni as old\nfn f() { }\n");
        assert_eq!(lock_text(&root), outer_lock_before, "outer lock untouched");
        assert_eq!(read(&root, "main.uw"), outer_main_before);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn move_across_nested_project_boundary_is_refused_with_turkish_warning() {
        let root = fresh_project("boundary");
        let root_s = root.to_string_lossy().into_owned();
        write_file(&root, "main.uw", "import features.x\nvar outer = 1\n");
        write_file(&root, "features/x.uw", "var x = 1\n");
        let outer_lock_before = "[modules]\n\"features/x.uw\" = \"x\"\n\"main.uw\" = \"main\"\n".to_string();
        write_file(&root, "slots.lock", &outer_lock_before);
        write_file(&root, "inner/main.uw", "var inner = 1\n");
        write_file(&root, "inner/a.uw", "var a = 1\n");
        let inner_lock_before = "[modules]\n\"a.uw\" = \"a\"\n\"main.uw\" = \"main\"\n".to_string();
        write_file(&root, "inner/slots.lock", &inner_lock_before);

        // Outer project file into the nested separate project: refused.
        let outer_file = root.join("features").join("x.uw");
        let into_nested = root.join("inner").join("x.uw");
        let err = rename_entry_inner(
            &outer_file.to_string_lossy(),
            &into_nested.to_string_lossy(),
            &root_s,
        )
        .expect_err("crossing into a nested project must be refused");
        assert!(err.contains("proje sınırını geçemez"), "{err}");
        assert!(err.contains("dosya taşınmadı"), "{err}");
        assert!(outer_file.is_file() && !into_nested.exists());
        assert_eq!(lock_text(&root), outer_lock_before);
        assert_eq!(read(&root, "main.uw"), "import features.x\nvar outer = 1\n");

        // Nested project file out into the outer project: refused too.
        let inner_file = root.join("inner").join("a.uw");
        let out_to_outer = root.join("a.uw");
        let err = rename_entry_inner(
            &inner_file.to_string_lossy(),
            &out_to_outer.to_string_lossy(),
            &root_s,
        )
        .expect_err("crossing out of a nested project must be refused");
        assert!(err.contains("proje sınırını geçemez"), "{err}");
        assert!(err.contains("dosya taşınmadı"), "{err}");
        assert!(inner_file.is_file() && !out_to_outer.exists());
        assert_eq!(lock_text(&root.join("inner")), inner_lock_before);
        assert_eq!(lock_text(&root), outer_lock_before);

        // A folder of the outer project moved into the nested project is refused as well.
        let outer_folder = root.join("features");
        let folder_into_nested = root.join("inner").join("features");
        let err = rename_entry_inner(
            &outer_folder.to_string_lossy(),
            &folder_into_nested.to_string_lossy(),
            &root_s,
        )
        .expect_err("crossing folder into nested project must be refused");
        assert!(err.contains("proje sınırını geçemez"), "{err}");
        assert!(outer_folder.join("x.uw").is_file() && !folder_into_nested.exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn moving_whole_nested_project_folder_keeps_its_relative_lock_and_imports() {
        let root = fresh_project("whole_nested");
        let root_s = root.to_string_lossy().into_owned();
        write_file(&root, "main.uw", "var outer = 1\n");
        write_file(&root, "inner/main.uw", "import old\n");
        write_file(&root, "inner/old.uw", "const N = 1\n");
        let inner_lock = "[modules]\n\"old.uw\" = \"old\"\n\"main.uw\" = \"main\"\n".to_string();
        write_file(&root, "inner/slots.lock", &inner_lock);
        let old = root.join("inner");
        let new = root.join("tasindi");
        rename_entry_inner(&old.to_string_lossy(), &new.to_string_lossy(), &root_s)
            .expect("moving a whole separate project folder keeps its own lock relative");
        assert!(!old.exists());
        assert_eq!(lock_text(&new), inner_lock);
        assert_eq!(read(&new, "main.uw"), "import old\n");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn prepare_error_before_move_changes_nothing() {
        let root = fresh_project("prepare_error");
        let root_s = root.to_string_lossy().into_owned();
        // main.uw does not parse: the import rewrite cannot be validated, so
        // the file must not move and slots.lock must stay byte-identical.
        write_file(&root, "main.uw", "import old\nfn broken( {\n");
        write_file(&root, "features/old.uw", "const N = 1\n");
        let lock_before = "[modules]\n\"features/old.uw\" = \"old\"\n\"main.uw\" = \"main\"\n".to_string();
        write_file(&root, "slots.lock", &lock_before);
        let old = root.join("features").join("old.uw");
        let new = root.join("features").join("yeni.uw");
        let err = rename_entry_inner(
            &old.to_string_lossy(),
            &new.to_string_lossy(),
            &root_s,
        )
        .expect_err("unparseable project file refuses the move");
        assert!(err.contains("dosya taşınmadı"), "{err}");
        assert!(old.is_file() && !new.exists());
        assert_eq!(lock_text(&root), lock_before);
        assert_eq!(read(&root, "main.uw"), "import old\nfn broken( {\n");
        assert!(temp_leftovers(&root).is_empty(), "{:?}", temp_leftovers(&root));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(windows)]
    #[test]
    fn failed_import_write_rolls_back_imports_file_move_and_lock_temp() {
        let root = fresh_project("rollback_import");
        let root_s = root.to_string_lossy().into_owned();
        std::fs::create_dir_all(root.join("hedef")).unwrap();
        write_file(&root, "main.uw", "import old\nvar m = 1\n");
        write_file(&root, "features/old.uw", "var v = 1\n");
        write_file(&root, "features/user.uw", "import old\nvar u = 1\n");
        let lock_before = "[modules]\n\"features/old.uw\" = \"old\"\n\"features/user.uw\" = \"user\"\n\"main.uw\" = \"main\"\n".to_string();
        write_file(&root, "slots.lock", &lock_before);
        let before_main = std::fs::read(root.join("main.uw")).unwrap();
        let before_user = std::fs::read(root.join("features").join("user.uw")).unwrap();
        let before_old = std::fs::read(root.join("features").join("old.uw")).unwrap();
        // main.uw is rewritten after features/user.uw (sorted paths), so the
        // first edit is applied and must be put back when the second fails.
        let main_path = root.join("main.uw");
        let mut perms = std::fs::metadata(&main_path).unwrap().permissions();
        perms.set_readonly(true);
        std::fs::set_permissions(&main_path, perms).unwrap();
        let old = root.join("features").join("old.uw");
        let new = root.join("hedef").join("yeni.uw");
        let err = rename_entry_inner(
            &old.to_string_lossy(),
            &new.to_string_lossy(),
            &root_s,
        )
        .expect_err("read-only importing file must fail the move");
        let mut perms = std::fs::metadata(&main_path).unwrap().permissions();
        perms.set_readonly(false);
        std::fs::set_permissions(&main_path, perms).unwrap();
        assert!(err.contains("import satırı güncellenemedi"), "{err}");
        assert!(err.contains("dosya taşınmadı, eski yerinde kaldı"), "{err}");
        assert!(old.is_file() && !new.exists());
        assert_eq!(std::fs::read(root.join("main.uw")).unwrap(), before_main);
        assert_eq!(std::fs::read(root.join("features").join("user.uw")).unwrap(), before_user);
        assert_eq!(std::fs::read(root.join("features").join("old.uw")).unwrap(), before_old);
        assert_eq!(lock_text(&root), lock_before);
        assert!(temp_leftovers(&root).is_empty(), "{:?}", temp_leftovers(&root));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(windows)]
    #[test]
    fn failed_lock_swap_rolls_back_imports_and_file_move() {
        let root = fresh_project("rollback_lock");
        let root_s = root.to_string_lossy().into_owned();
        std::fs::create_dir_all(root.join("hedef")).unwrap();
        write_file(&root, "main.uw", "import old\nvar m = 1\n");
        write_file(&root, "features/old.uw", "var v = 1\n");
        write_file(&root, "features/user.uw", "import old\nvar u = 1\n");
        let lock_before = "[modules]\n\"features/old.uw\" = \"old\"\n\"features/user.uw\" = \"user\"\n\"main.uw\" = \"main\"\n".to_string();
        write_file(&root, "slots.lock", &lock_before);
        let before_main = std::fs::read(root.join("main.uw")).unwrap();
        let before_user = std::fs::read(root.join("features").join("user.uw")).unwrap();
        let before_old = std::fs::read(root.join("features").join("old.uw")).unwrap();
        // A read-only slots.lock refuses the swap-in after the move and the
        // import rewrites were applied: everything must go back.
        let lock_path = root.join("slots.lock");
        let mut perms = std::fs::metadata(&lock_path).unwrap().permissions();
        perms.set_readonly(true);
        std::fs::set_permissions(&lock_path, perms).unwrap();
        let old = root.join("features").join("old.uw");
        let new = root.join("hedef").join("yeni.uw");
        let err = rename_entry_inner(
            &old.to_string_lossy(),
            &new.to_string_lossy(),
            &root_s,
        )
        .expect_err("read-only slots.lock must fail the move");
        let mut perms = std::fs::metadata(&lock_path).unwrap().permissions();
        perms.set_readonly(false);
        std::fs::set_permissions(&lock_path, perms).unwrap();
        assert!(err.contains("slots.lock güncellenemedi"), "{err}");
        assert!(err.contains("dosya taşınmadı, eski yerinde kaldı"), "{err}");
        assert!(old.is_file() && !new.exists());
        assert_eq!(std::fs::read(root.join("main.uw")).unwrap(), before_main);
        assert_eq!(std::fs::read(root.join("features").join("user.uw")).unwrap(), before_user);
        assert_eq!(std::fs::read(root.join("features").join("old.uw")).unwrap(), before_old);
        assert_eq!(lock_text(&root), lock_before);
        assert!(temp_leftovers(&root).is_empty(), "{:?}", temp_leftovers(&root));
        let _ = std::fs::remove_dir_all(&root);
    }
}

