//! External Warband tool orchestration bridge (Faz 2):
//! - Isolated staging workspace (`.uw-studio/tool-staging/<tool>/`) + SHA-256 manifest
//! - Backed-up, reversible config injection for Morgh's Editor (`config.ini`)
//!   and Thorgrim's Map Editor (`settings.cfg`)
//! - Live child process + file-change watcher emitting `uw-tool-event`
//! - Warband built-in Edit Mode bridge (`rgl_config.txt` backup/patch + `SceneObj/*.sco` watcher)
//! - WSE2 game-folder safety backup & one-click restore

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::{Emitter, State};

use crate::commands::validate_launchable_exe;
use crate::game_art::detect_game_root;
use crate::platform::{
    ensure_write_allowed, hide_window, locate_uw_inner, sha256_hex_of_file, write_file_atomically,
};
use crate::tool_hub::{entry, exe_of, install_dir};

const TRACKED_TXT_FILES: &[&str] = &[
    "troops.txt",
    "item_kinds1.txt",
    "factions.txt",
    "parties.txt",
    "party_templates.txt",
    "map.txt",
    "module.ini",
    "strings.txt",
    "quests.txt",
    "scripts.txt",
    "menus.txt",
    "conversation.txt",
    "scenes.txt",
    "scene_props.txt",
    "variables.txt",
    "quick_strings.txt",
    "dialog_states.txt",
];

const WSE2_BACKUP_TARGETS: &[&str] = &[
    "mb_warband.exe",
    "mb_warband_dedicated.exe",
    "fmodex.dll",
    "lua51.dll",
    "binkw32.dll",
    "steam_api.dll",
    "rgl_config.txt",
    "wse_settings.ini",
];

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FileFingerprint {
    pub(crate) size: u64,
    pub(crate) sha256: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ChangedToolFile {
    pub(crate) rel_path: String,
    /// `"added"` | `"modified"` | `"deleted"`
    pub(crate) kind: String,
    pub(crate) size_bytes: u64,
    pub(crate) sha256: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ToolSessionInfo {
    pub(crate) session_id: String,
    pub(crate) tool_id: String,
    pub(crate) tool_name: String,
    pub(crate) workspace: String,
    pub(crate) staging_dir: String,
    pub(crate) baseline_dir: String,
    pub(crate) watch_dir: String,
    pub(crate) pid: Option<u32>,
    /// `"running"` | `"exited"`
    pub(crate) status: String,
    pub(crate) changed_files: Vec<ChangedToolFile>,
    pub(crate) started_at_ms: u64,
    pub(crate) exited_at_ms: Option<u64>,
    pub(crate) config_backup_path: Option<String>,
    pub(crate) note: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ToolSessionEvent {
    pub(crate) session_id: String,
    pub(crate) tool_id: String,
    /// `"started"` | `"changed"` | `"exited"`
    pub(crate) kind: String,
    pub(crate) changed_count: usize,
    pub(crate) note: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Wse2BackupManifest {
    pub(crate) game_root: String,
    pub(crate) backup_dir: String,
    pub(crate) created_at_ms: u64,
    pub(crate) files: BTreeMap<String, String>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Wse2BackupStatus {
    pub(crate) has_backup: bool,
    pub(crate) game_root: Option<String>,
    pub(crate) backup_dir: Option<String>,
    pub(crate) file_count: usize,
    pub(crate) created_at_ms: Option<u64>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct EditModeStatus {
    pub(crate) warband_found: bool,
    pub(crate) game_root: Option<String>,
    pub(crate) rgl_config_path: Option<String>,
    pub(crate) scene_obj_count: usize,
}

pub(crate) struct ToolSessionRegistry {
    next_id: AtomicU64,
    sessions: Mutex<Vec<ToolSessionInfo>>,
}

impl Default for ToolSessionRegistry {
    fn default() -> Self {
        Self {
            next_id: AtomicU64::new(1),
            sessions: Mutex::new(Vec::new()),
        }
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

impl ToolSessionRegistry {
    pub(crate) fn next_session_id(&self, tool_id: &str) -> String {
        let seq = self.next_id.fetch_add(1, Ordering::Relaxed);
        format!("tool-{tool_id}-{seq}")
    }

    pub(crate) fn insert(&self, info: ToolSessionInfo) {
        if let Ok(mut guard) = self.sessions.lock() {
            guard.retain(|s| !(s.tool_id == info.tool_id && s.status == "exited"));
            guard.insert(0, info);
            if guard.len() > 24 {
                guard.truncate(24);
            }
        }
    }

    pub(crate) fn update_changes(&self, session_id: &str, changed: Vec<ChangedToolFile>, note: Option<String>) {
        if let Ok(mut guard) = self.sessions.lock() {
            if let Some(s) = guard.iter_mut().find(|s| s.session_id == session_id) {
                s.changed_files = changed;
                if let Some(n) = note {
                    s.note = n;
                }
            }
        }
    }

    pub(crate) fn mark_exited(&self, session_id: &str, changed: Vec<ChangedToolFile>, note: String) {
        if let Ok(mut guard) = self.sessions.lock() {
            if let Some(s) = guard.iter_mut().find(|s| s.session_id == session_id) {
                s.status = "exited".into();
                s.exited_at_ms = Some(now_ms());
                s.changed_files = changed;
                s.note = note;
            }
        }
    }

    pub(crate) fn list(&self) -> Result<Vec<ToolSessionInfo>, String> {
        let guard = self
            .sessions
            .lock()
            .map_err(|e| format!("araç oturumu kilidi bozuldu: {e}"))?;
        Ok(guard.clone())
    }

    pub(crate) fn get(&self, session_id: &str) -> Result<Option<ToolSessionInfo>, String> {
        let guard = self
            .sessions
            .lock()
            .map_err(|e| format!("araç oturumu kilidi bozuldu: {e}"))?;
        Ok(guard.iter().find(|s| s.session_id == session_id).cloned())
    }

    pub(crate) fn dismiss(&self, session_id: &str) -> Result<bool, String> {
        let mut guard = self
            .sessions
            .lock()
            .map_err(|e| format!("araç oturumu kilidi bozuldu: {e}"))?;
        let before = guard.len();
        guard.retain(|s| s.session_id != session_id);
        Ok(guard.len() < before)
    }
}

/// Snapshot files matching allowed extensions inside `dir` (non-recursive + 1 level for SceneObj/Resource).
pub(crate) fn snapshot_dir_files(
    dir: &Path,
    allowed_exts: &[&str],
) -> BTreeMap<String, FileFingerprint> {
    let mut out = BTreeMap::new();
    fn walk(
        base: &Path,
        cur: &Path,
        depth: usize,
        allowed_exts: &[&str],
        out: &mut BTreeMap<String, FileFingerprint>,
    ) {
        if depth > 2 {
            return;
        }
        let Ok(rd) = std::fs::read_dir(cur) else {
            return;
        };
        for entry in rd.flatten() {
            let p = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            if p.is_dir() {
                walk(base, &p, depth + 1, allowed_exts, out);
            } else if p.is_file() {
                let ext = p
                    .extension()
                    .map(|e| e.to_string_lossy().to_ascii_lowercase())
                    .unwrap_or_default();
                if !allowed_exts.is_empty() && !allowed_exts.iter().any(|a| *a == ext) {
                    continue;
                }
                let Ok(meta) = std::fs::metadata(&p) else {
                    continue;
                };
                if meta.len() > 128 * 1024 * 1024 {
                    continue;
                }
                let Ok(hash) = sha256_hex_of_file(&p) else {
                    continue;
                };
                let rel = p
                    .strip_prefix(base)
                    .unwrap_or(&p)
                    .to_string_lossy()
                    .replace('\\', "/");
                out.insert(
                    rel,
                    FileFingerprint {
                        size: meta.len(),
                        sha256: hash,
                    },
                );
            }
        }
    }
    if dir.is_dir() {
        walk(dir, dir, 0, allowed_exts, &mut out);
    }
    out
}

/// Compute added, modified, and deleted files between two SHA-256 manifests.
pub(crate) fn diff_fingerprints(
    before: &BTreeMap<String, FileFingerprint>,
    after: &BTreeMap<String, FileFingerprint>,
) -> Vec<ChangedToolFile> {
    let mut changed = Vec::new();
    for (rel, af) in after {
        match before.get(rel) {
            None => changed.push(ChangedToolFile {
                rel_path: rel.clone(),
                kind: "added".into(),
                size_bytes: af.size,
                sha256: Some(af.sha256.clone()),
            }),
            Some(bf) if bf.sha256 != af.sha256 => changed.push(ChangedToolFile {
                rel_path: rel.clone(),
                kind: "modified".into(),
                size_bytes: af.size,
                sha256: Some(af.sha256.clone()),
            }),
            _ => {}
        }
    }
    for rel in before.keys() {
        if !after.contains_key(rel) {
            changed.push(ChangedToolFile {
                rel_path: rel.clone(),
                kind: "deleted".into(),
                size_bytes: 0,
                sha256: None,
            });
        }
    }
    changed
}

/// Upsert INI/CFG key=value pairs while preserving unrelated lines and creating a
/// one-time `.uw-bak` backup of the original file.
pub(crate) fn patch_kv_file_with_backup(
    file: &Path,
    updates: &[(&str, String)],
    separator: &str,
) -> Result<Option<PathBuf>, String> {
    ensure_write_allowed(&file.to_string_lossy())?;
    let mut backup_created = None;
    let existing = if file.is_file() {
        let bak = file.with_file_name(format!(
            "{}.uw-bak",
            file.file_name().unwrap_or_default().to_string_lossy()
        ));
        if !bak.exists() {
            let orig = std::fs::read(file)
                .map_err(|e| format!("ayar yedeği alınamadı ({}): {e}", file.display()))?;
            write_file_atomically(&bak, &orig)?;
        }
        backup_created = Some(bak);
        std::fs::read_to_string(file).unwrap_or_default()
    } else {
        if let Some(parent) = file.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("ayar klasörü oluşturulamadı ({}): {e}", parent.display()))?;
        }
        String::new()
    };

    let line_ending = if existing.contains("\r\n") { "\r\n" } else { "\n" };
    let mut seen: Vec<bool> = vec![false; updates.len()];
    let mut out_lines: Vec<String> = Vec::new();

    for raw_line in existing.lines() {
        let trimmed = raw_line.trim();
        let mut replaced = None;
        if !trimmed.starts_with('#') && !trimmed.starts_with(';') && !trimmed.starts_with('[') {
            if let Some((lhs, _)) = raw_line.split_once('=') {
                let key = lhs.trim();
                for (idx, (target_key, val)) in updates.iter().enumerate() {
                    if key.eq_ignore_ascii_case(target_key) {
                        seen[idx] = true;
                        replaced = Some(format!("{target_key}{separator}{val}"));
                        break;
                    }
                }
            }
        }
        out_lines.push(replaced.unwrap_or_else(|| raw_line.to_string()));
    }

    for (idx, (target_key, val)) in updates.iter().enumerate() {
        if !seen[idx] {
            out_lines.push(format!("{target_key}{separator}{val}"));
        }
    }

    let mut final_text = out_lines.join(line_ending);
    final_text.push_str(line_ending);
    write_file_atomically(file, final_text.as_bytes())?;
    Ok(backup_created)
}

/// Patch Morgh's Editor `config.ini` to point to `staging_dir`.
pub(crate) fn patch_morgh_config(tool_dir: &Path, staging_dir: &Path) -> Result<Option<PathBuf>, String> {
    let mut path_str = staging_dir.display().to_string();
    if !path_str.ends_with('\\') && !path_str.ends_with('/') {
        path_str.push(std::path::MAIN_SEPARATOR);
    }
    let config = tool_dir.join("config.ini");
    patch_kv_file_with_backup(
        &config,
        &[
            ("ModulePath", path_str.clone()),
            ("txt_path", path_str),
        ],
        "=",
    )
}

/// Patch Thorgrim's Map Editor `editorData/settings.cfg` (or `settings.cfg`).
pub(crate) fn patch_thorgrim_settings(
    tool_dir: &Path,
    game_root: Option<&Path>,
    mod_name: &str,
) -> Result<Option<PathBuf>, String> {
    let nested = tool_dir.join("editorData").join("settings.cfg");
    let cfg = if nested.is_file() || tool_dir.join("editorData").is_dir() {
        nested
    } else {
        tool_dir.join("settings.cfg")
    };
    let mut updates: Vec<(&str, String)> = vec![("Mod", mod_name.to_string())];
    if let Some(root) = game_root {
        updates.push(("mbPath", root.display().to_string()));
    }
    patch_kv_file_with_backup(&cfg, &updates, "=")
}

/// Patch Cartographer `cartographer.ini` to point `module_path` to `staging_dir`.
pub(crate) fn patch_cartographer_config(
    tool_dir: &Path,
    staging_dir: &Path,
) -> Result<Option<PathBuf>, String> {
    let cfg = tool_dir.join("cartographer.ini");
    patch_kv_file_with_backup(
        &cfg,
        &[("module_path", staging_dir.display().to_string())],
        "=",
    )
}

/// Prepare Thorgrim's target `<WarbandRoot>/Modules/<ModName>/` directory and
/// capture a baseline copy of `map.txt` + `parties.txt` before Thorgrim edits them.
pub(crate) fn prepare_thorgrim_workspace(
    workspace: &Path,
    game_root: &Path,
    mod_name: &str,
) -> Result<(PathBuf, PathBuf, BTreeMap<String, FileFingerprint>), String> {
    let target_mod_dir = game_root.join("Modules").join(mod_name);
    ensure_write_allowed(&target_mod_dir.to_string_lossy())?;
    std::fs::create_dir_all(&target_mod_dir)
        .map_err(|e| format!("Thorgrim mod klasörü açılamadı ({}): {e}", target_mod_dir.display()))?;

    // Seed missing map.txt / parties.txt / module.ini from workspace or compiled build if needed.
    if let Some(src_dir) = find_compiled_source_dir(workspace) {
        for name in ["map.txt", "parties.txt", "module.ini"] {
            let dst = target_mod_dir.join(name);
            let src = src_dir.join(name);
            if !dst.is_file() && src.is_file() {
                let _ = std::fs::copy(&src, &dst);
            }
        }
    }
    if !target_mod_dir.join("map.txt").is_file() && workspace.join("map.txt").is_file() {
        let _ = std::fs::copy(workspace.join("map.txt"), target_mod_dir.join("map.txt"));
    }

    let baseline_dir = workspace
        .join(".uw-studio")
        .join("tool-staging")
        .join("thorgrim-baseline");
    ensure_write_allowed(&baseline_dir.to_string_lossy())?;
    if baseline_dir.is_dir() {
        let _ = std::fs::remove_dir_all(&baseline_dir);
    }
    std::fs::create_dir_all(&baseline_dir)
        .map_err(|e| format!("Thorgrim başlangıç kopyası açılamadı: {e}"))?;

    for name in ["map.txt", "parties.txt", "party_templates.txt", "module.ini"] {
        let src = target_mod_dir.join(name);
        if src.is_file() {
            let _ = std::fs::copy(&src, baseline_dir.join(name));
        }
    }

    let manifest = snapshot_dir_files(&target_mod_dir, &["txt", "ini"]);
    Ok((target_mod_dir, baseline_dir, manifest))
}

/// Patch Warband's `rgl_config.txt` to enable windowed Edit Mode (preserving backup).
pub(crate) fn patch_rgl_config_for_edit_mode(rgl_config: &Path) -> Result<Option<PathBuf>, String> {
    patch_kv_file_with_backup(
        rgl_config,
        &[
            ("start_windowed", "1".into()),
            ("cheat_mode", "1".into()),
            ("enable_edit_mode", "1".into()),
        ],
        " = ",
    )
}

/// Locate a compiled `.txt` directory for `workspace` (direct compiled mod, `target/build`,
/// `build`, or the installed Warband `Modules/<mod>` folder).
fn find_compiled_source_dir(workspace: &Path) -> Option<PathBuf> {
    let has_txt = |d: &Path| d.join("troops.txt").is_file() || d.join("item_kinds1.txt").is_file();
    if has_txt(workspace) {
        return Some(workspace.to_path_buf());
    }
    for rel in [
        "target/build",
        "target/uw-build",
        "target/module",
        "build",
        "out",
    ] {
        let cand = workspace.join(rel);
        if has_txt(&cand) {
            return Some(cand);
        }
    }
    if let Some(game) = detect_game_root(workspace) {
        if let Some(name) = workspace.file_name() {
            let installed = game.join("Modules").join(name);
            if has_txt(&installed) {
                return Some(installed);
            }
        }
    }
    None
}

/// Prepare an isolated `.uw-studio/tool-staging/<tool_id>/` copy + immutable
/// `.uw-studio/tool-staging/<tool_id>-baseline/` copy so Faz 3 (`tool_sync.rs`)
/// can compute exact record-level diffs after the tool saves!
pub(crate) fn prepare_txt_staging(
    workspace: &Path,
    tool_id: &str,
) -> Result<(PathBuf, PathBuf, BTreeMap<String, FileFingerprint>), String> {
    let source = find_compiled_source_dir(workspace).ok_or_else(|| {
        "Derlenmiş .txt dosyaları bulunamadı. Önce projeyi Derle (`uw build`) ile derleyin."
            .to_string()
    })?;
    let staging_root = workspace.join(".uw-studio").join("tool-staging");
    let work_dir = staging_root.join(tool_id);
    let baseline_dir = staging_root.join(format!("{tool_id}-baseline"));
    ensure_write_allowed(&work_dir.to_string_lossy())?;
    ensure_write_allowed(&baseline_dir.to_string_lossy())?;

    if work_dir.is_dir() {
        let _ = std::fs::remove_dir_all(&work_dir);
    }
    if baseline_dir.is_dir() {
        let _ = std::fs::remove_dir_all(&baseline_dir);
    }
    std::fs::create_dir_all(&work_dir)
        .map_err(|e| format!("çalışma kopyası oluşturulamadı: {e}"))?;
    std::fs::create_dir_all(&baseline_dir)
        .map_err(|e| format!("başlangıç kopyası oluşturulamadı: {e}"))?;

    for name in TRACKED_TXT_FILES {
        let src = source.join(name);
        if src.is_file() {
            std::fs::copy(&src, work_dir.join(name))
                .map_err(|e| format!("{name} kopyalanamadı: {e}"))?;
            std::fs::copy(&src, baseline_dir.join(name))
                .map_err(|e| format!("{name} başlangıç kopyası alınamadı: {e}"))?;
        }
    }

    let manifest = snapshot_dir_files(&work_dir, &["txt", "ini"]);
    let manifest_json = serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?;
    write_file_atomically(&work_dir.join(".manifest.json"), manifest_json.as_bytes())?;
    Ok((work_dir, baseline_dir, manifest))
}

fn rgl_config_location() -> Option<PathBuf> {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))?;
    let p = PathBuf::from(home)
        .join("Documents")
        .join("Mount&Blade Warband")
        .join("rgl_config.txt");
    Some(p)
}

struct SessionMonitorSpec {
    registry: Arc<ToolSessionRegistry>,
    app: tauri::AppHandle,
    session_id: String,
    tool_id: String,
    tool_name: String,
    watch_dir: PathBuf,
    allowed_exts: Vec<&'static str>,
    initial_manifest: BTreeMap<String, FileFingerprint>,
}

fn spawn_session_monitor(spec: SessionMonitorSpec, mut child: std::process::Child) {
    let SessionMonitorSpec {
        registry,
        app,
        session_id,
        tool_id,
        tool_name,
        watch_dir,
        allowed_exts,
        initial_manifest,
    } = spec;
    std::thread::spawn(move || {
        let mut last_count = 0usize;
        loop {
            match child.try_wait() {
                Ok(Some(_)) => {
                    let after = snapshot_dir_files(&watch_dir, &allowed_exts);
                    let changes = diff_fingerprints(&initial_manifest, &after);
                    let count = changes.len();
                    let note = if count == 0 {
                        format!("{tool_name} kapandı — dosya değişikliği yok.")
                    } else {
                        let preview = changes
                            .iter()
                            .take(3)
                            .map(|c| c.rel_path.as_str())
                            .collect::<Vec<_>>()
                            .join(", ");
                        format!("{tool_name} kapandı — {count} dosya değişti ({preview})")
                    };
                    registry.mark_exited(&session_id, changes, note.clone());
                    let _ = app.emit(
                        "uw-tool-event",
                        ToolSessionEvent {
                            session_id: session_id.clone(),
                            tool_id: tool_id.clone(),
                            kind: "exited".into(),
                            changed_count: count,
                            note,
                        },
                    );
                    break;
                }
                Ok(None) => {
                    std::thread::sleep(Duration::from_secs(2));
                    let current = snapshot_dir_files(&watch_dir, &allowed_exts);
                    let changes = diff_fingerprints(&initial_manifest, &current);
                    if changes.len() != last_count {
                        last_count = changes.len();
                        let note = if last_count == 0 {
                            format!("{tool_name} açık")
                        } else {
                            format!("{tool_name} açık · {last_count} dosya değişti")
                        };
                        registry.update_changes(&session_id, changes, Some(note.clone()));
                        let _ = app.emit(
                            "uw-tool-event",
                            ToolSessionEvent {
                                session_id: session_id.clone(),
                                tool_id: tool_id.clone(),
                                kind: "changed".into(),
                                changed_count: last_count,
                                note,
                            },
                        );
                    }
                }
                Err(_) => break,
            }
        }
    });
}

/// Launch an external tool with full staging, backed-up config injection,
/// and live PID + file-change monitoring.
#[tauri::command]
pub(crate) async fn tool_launch_session(
    id: String,
    workspace: Option<String>,
    app: tauri::AppHandle,
    state: State<'_, Arc<ToolSessionRegistry>>,
) -> Result<ToolSessionInfo, String> {
    let registry = Arc::clone(state.inner());
    tauri::async_runtime::spawn_blocking(move || {
        let t = entry(&id)?;
        let (exe, _) = exe_of(&t).ok_or_else(|| {
            let expected = t.exe.as_deref().unwrap_or("çalıştırılabilir dosya");
            format!(
                "{} bulunamadı (beklenen: {} içinde {}). Aracı kurun ya da mevcut .exe dosyasını bağlayın.",
                t.name,
                install_dir(&t).display(),
                expected
            )
        })?;
        let exe_str = exe.display().to_string();
        validate_launchable_exe(&exe_str)?;

        let ws = workspace
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from)
            .filter(|p| p.is_dir());

        let mut staging_dir = PathBuf::new();
        let mut baseline_dir = PathBuf::new();
        let mut watch_dir = PathBuf::new();
        let mut allowed_exts: Vec<&'static str> = Vec::new();
        let mut initial_manifest = BTreeMap::new();
        let mut config_backup: Option<PathBuf> = None;
        let mut note = format!("{} başlatıldı", t.name);

        let mut cmd = Command::new(&exe);
        cmd.args(&t.args).stdin(Stdio::null());

        if let Some(mod_dir) = ws.as_deref() {
            let mod_name = mod_dir
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "Native".into());
            match t.id.as_str() {
                "thorgrim" => {
                    let game_root = detect_game_root(mod_dir);
                    if let Some(root) = game_root.as_deref() {
                        if let Ok((target_mod, base, snap)) =
                            prepare_thorgrim_workspace(mod_dir, root, &mod_name)
                        {
                            staging_dir = target_mod.clone();
                            baseline_dir = base;
                            watch_dir = target_mod.clone();
                            allowed_exts = vec!["txt", "ini"];
                            initial_manifest = snap;
                            if let Some(tool_dir) = exe.parent() {
                                config_backup =
                                    patch_thorgrim_settings(tool_dir, Some(root), &mod_name)
                                        .ok()
                                        .flatten();
                            }
                            note = format!(
                                "{} başlatıldı (Mod={}, settings.cfg bağlandı, map.txt/parties.txt izleniyor)",
                                t.name, mod_name
                            );
                        }
                    } else if let Ok((work, base, snap)) = prepare_txt_staging(mod_dir, &t.id) {
                        staging_dir = work.clone();
                        baseline_dir = base;
                        watch_dir = work;
                        allowed_exts = vec!["txt", "ini"];
                        initial_manifest = snap;
                        if let Some(tool_dir) = exe.parent() {
                            config_backup = patch_thorgrim_settings(tool_dir, None, &mod_name)
                                .ok()
                                .flatten();
                        }
                        note = format!(
                            "{} çalışma kopyasıyla başlatıldı (Warband yolu algılanmadı — UW_WARBAND_DIR ayarlayabilirsin)",
                            t.name
                        );
                    } else {
                        note = format!(
                            "{} başlatıldı (önce uw build ile derleyip map.txt oluşturabilirsin)",
                            t.name
                        );
                    }
                    if let Some(dir) = exe.parent() {
                        cmd.current_dir(dir);
                    }
                }
                "morgh" | "cartographer" => {
                    if let Ok((work, base, snap)) = prepare_txt_staging(mod_dir, &t.id) {
                        staging_dir = work.clone();
                        baseline_dir = base;
                        watch_dir = work.clone();
                        allowed_exts = vec!["txt", "ini"];
                        initial_manifest = snap;
                        if let Some(tool_dir) = exe.parent() {
                            if t.id == "morgh" {
                                config_backup = patch_morgh_config(tool_dir, &work).ok().flatten();
                            } else {
                                config_backup =
                                    patch_cartographer_config(tool_dir, &work).ok().flatten();
                            }
                        }
                        note = format!("{} çalışma kopyasıyla başlatıldı (değişiklikler izleniyor)", t.name);
                    } else {
                        note = format!(
                            "{} başlatıldı (çalışma kopyası yok — önce uw build ile derleyin)",
                            t.name
                        );
                    }
                    if let Some(dir) = exe.parent() {
                        cmd.current_dir(dir);
                    }
                }
                "openbrf" => {
                    let res_dir = mod_dir.join("Resource");
                    let _ = std::fs::create_dir_all(&res_dir);
                    watch_dir = res_dir.clone();
                    staging_dir = res_dir.clone();
                    allowed_exts = vec!["brf", "dds"];
                    initial_manifest = snapshot_dir_files(&watch_dir, &allowed_exts);
                    let brfs = crate::tool_hub::find_workspace_brfs(mod_dir);
                    if let Some(first) = brfs.first() {
                        cmd.arg(first);
                        note = format!("{} başlatıldı: {}", t.name, first.display());
                    }
                    cmd.current_dir(&res_dir);
                }
                "wse2" => {
                    cmd.args(["--module", &mod_name]);
                    note = format!("{} başlatıldı (--module {})", t.name, mod_name);
                    if let Some(dir) = exe.parent() {
                        cmd.current_dir(dir);
                    }
                }
                _ => {
                    if let Some(dir) = exe.parent() {
                        cmd.current_dir(dir);
                    }
                }
            }
        } else if let Some(dir) = exe.parent() {
            cmd.current_dir(dir);
        }

        let child = cmd
            .spawn()
            .map_err(|e| format!("{} başlatılamadı ({exe_str}): {e}", t.name))?;
        let pid = child.id();
        let session_id = registry.next_session_id(&t.id);
        let info = ToolSessionInfo {
            session_id: session_id.clone(),
            tool_id: t.id.clone(),
            tool_name: t.name.clone(),
            workspace: ws
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_default(),
            staging_dir: staging_dir.display().to_string(),
            baseline_dir: baseline_dir.display().to_string(),
            watch_dir: watch_dir.display().to_string(),
            pid: Some(pid),
            status: "running".into(),
            changed_files: Vec::new(),
            started_at_ms: now_ms(),
            exited_at_ms: None,
            config_backup_path: config_backup.map(|p| p.display().to_string()),
            note: note.clone(),
        };
        registry.insert(info.clone());
        let _ = app.emit(
            "uw-tool-event",
            ToolSessionEvent {
                session_id: session_id.clone(),
                tool_id: t.id.clone(),
                kind: "started".into(),
                changed_count: 0,
                note,
            },
        );
        spawn_session_monitor(
            SessionMonitorSpec {
                registry,
                app,
                session_id,
                tool_id: t.id,
                tool_name: t.name,
                watch_dir,
                allowed_exts,
                initial_manifest,
            },
            child,
        );
        Ok(info)
    })
    .await
    .map_err(|e| format!("tool session task panicked: {e}"))?
}

/// List active and recently exited external tool sessions.
#[tauri::command]
pub(crate) fn tool_sessions_list(
    state: State<'_, Arc<ToolSessionRegistry>>,
) -> Result<Vec<ToolSessionInfo>, String> {
    state.list()
}

/// Dismiss a finished tool session banner from the list.
#[tauri::command]
pub(crate) fn tool_session_dismiss(
    session_id: String,
    state: State<'_, Arc<ToolSessionRegistry>>,
) -> Result<bool, String> {
    state.dismiss(&session_id)
}

/// Check whether Warband and `rgl_config.txt` are available for Edit Mode.
#[tauri::command]
pub(crate) fn edit_mode_status(workspace: Option<String>) -> EditModeStatus {
    let ws = workspace
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(Path::new)
        .unwrap_or_else(|| Path::new("."));
    let game_root = detect_game_root(ws);
    let rgl = rgl_config_location().filter(|p| p.is_file());
    let scene_dir = ws.join("SceneObj");
    let scene_obj_count = snapshot_dir_files(&scene_dir, &["sco"]).len();
    EditModeStatus {
        warband_found: game_root.is_some(),
        game_root: game_root.map(|p| p.display().to_string()),
        rgl_config_path: rgl.map(|p| p.display().to_string()),
        scene_obj_count,
    }
}

/// Enable windowed Edit Mode in `rgl_config.txt` (with `.uw-bak` backup),
/// launch `uw run <workspace> --windowed`, and monitor `SceneObj/*.sco` changes.
#[tauri::command]
pub(crate) async fn launch_edit_mode(
    workspace: String,
    app: tauri::AppHandle,
    state: State<'_, Arc<ToolSessionRegistry>>,
) -> Result<ToolSessionInfo, String> {
    let registry = Arc::clone(state.inner());
    tauri::async_runtime::spawn_blocking(move || {
        let ws = PathBuf::from(&workspace);
        if !ws.is_dir() {
            return Err(format!("Mod klasörü bulunamadı: {workspace}"));
        }
        let mut config_backup = None;
        if let Some(rgl) = rgl_config_location() {
            if rgl.is_file() {
                config_backup = patch_rgl_config_for_edit_mode(&rgl)?;
            }
        }
        let game_root = detect_game_root(&ws);
        let mod_name = ws
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Native".into());
        let watch_dir = game_root
            .as_ref()
            .map(|g| g.join("Modules").join(&mod_name).join("SceneObj"))
            .filter(|d| d.is_dir())
            .unwrap_or_else(|| ws.join("SceneObj"));
        let _ = std::fs::create_dir_all(&watch_dir);

        let initial_manifest = snapshot_dir_files(&watch_dir, &["sco"]);
        let uw_exe = locate_uw_inner()?;
        let mut cmd = Command::new(&uw_exe);
        cmd.args(["run", &workspace, "--windowed"])
            .current_dir(&ws)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        hide_window(&mut cmd);
        let child = cmd
            .spawn()
            .map_err(|e| format!("Edit Mode başlatılamadı (`uw run --windowed`): {e}"))?;
        let pid = child.id();
        let session_id = registry.next_session_id("edit_mode");
        let note = "Warband Edit Mode başlatıldı (Ctrl+E ile sahne düzenle)".to_string();
        let info = ToolSessionInfo {
            session_id: session_id.clone(),
            tool_id: "edit_mode".into(),
            tool_name: "Warband Edit Mode".into(),
            workspace: workspace.clone(),
            staging_dir: watch_dir.display().to_string(),
            baseline_dir: String::new(),
            watch_dir: watch_dir.display().to_string(),
            pid: Some(pid),
            status: "running".into(),
            changed_files: Vec::new(),
            started_at_ms: now_ms(),
            exited_at_ms: None,
            config_backup_path: config_backup.map(|p| p.display().to_string()),
            note: note.clone(),
        };
        registry.insert(info.clone());
        let _ = app.emit(
            "uw-tool-event",
            ToolSessionEvent {
                session_id: session_id.clone(),
                tool_id: "edit_mode".into(),
                kind: "started".into(),
                changed_count: 0,
                note,
            },
        );
        spawn_session_monitor(
            SessionMonitorSpec {
                registry,
                app,
                session_id,
                tool_id: "edit_mode".into(),
                tool_name: "Warband Edit Mode".into(),
                watch_dir,
                allowed_exts: vec!["sco"],
                initial_manifest,
            },
            child,
        );
        Ok(info)
    })
    .await
    .map_err(|e| format!("edit mode task panicked: {e}"))?
}

fn default_wse2_backup_root() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(|v| PathBuf::from(v).join("UW").join("backups").join("wse2"))
        .unwrap_or_else(|| std::env::temp_dir().join("UW").join("backups").join("wse2"))
}

pub(crate) fn wse2_backup_in(
    game_root: &Path,
    backup_root: &Path,
) -> Result<Wse2BackupManifest, String> {
    if !game_root.is_dir() {
        return Err(format!("Warband klasörü bulunamadı: {}", game_root.display()));
    }
    let backup_dir = backup_root.join("latest");
    ensure_write_allowed(&backup_dir.to_string_lossy())?;
    std::fs::create_dir_all(&backup_dir)
        .map_err(|e| format!("WSE2 yedek klasörü açılamadı: {e}"))?;

    let mut files = BTreeMap::new();
    for name in WSE2_BACKUP_TARGETS {
        let src = game_root.join(name);
        if src.is_file() {
            let dst = backup_dir.join(name);
            let bytes = std::fs::read(&src)
                .map_err(|e| format!("yedeklenecek dosya okunamadı ({name}): {e}"))?;
            write_file_atomically(&dst, &bytes)?;
            let hash = sha256_hex_of_file(&dst)?;
            files.insert((*name).to_string(), hash);
        }
    }
    if files.is_empty() {
        return Err("Warband klasöründe yedeklenecek oyun dosyası bulunamadı.".into());
    }
    let manifest = Wse2BackupManifest {
        game_root: game_root.display().to_string(),
        backup_dir: backup_dir.display().to_string(),
        created_at_ms: now_ms(),
        files,
    };
    let json = serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?;
    write_file_atomically(&backup_dir.join("manifest.json"), json.as_bytes())?;
    Ok(manifest)
}

pub(crate) fn wse2_restore_in(backup_root: &Path) -> Result<usize, String> {
    let backup_dir = backup_root.join("latest");
    let manifest_path = backup_dir.join("manifest.json");
    let raw = std::fs::read_to_string(&manifest_path)
        .map_err(|_| "WSE2 yedeği bulunamadı. Önce yedek alın.".to_string())?;
    let manifest: Wse2BackupManifest =
        serde_json::from_str(&raw).map_err(|e| format!("WSE2 yedek manifesti bozuk: {e}"))?;
    let game_root = PathBuf::from(&manifest.game_root);
    if !game_root.is_dir() {
        return Err(format!("Hedef Warband klasörü yok: {}", game_root.display()));
    }
    let mut restored = 0usize;
    for (name, expected_sha) in &manifest.files {
        let src = backup_dir.join(name);
        if !src.is_file() {
            return Err(format!("Yedek dosyası eksik: {name}"));
        }
        let actual = sha256_hex_of_file(&src)?;
        if &actual != expected_sha {
            return Err(format!("Yedek bütünlük doğrulaması başarısız: {name}"));
        }
        let dst = game_root.join(name);
        ensure_write_allowed(&dst.to_string_lossy())?;
        let bytes = std::fs::read(&src).map_err(|e| format!("{name} okunamadı: {e}"))?;
        write_file_atomically(&dst, &bytes)?;
        restored += 1;
    }
    Ok(restored)
}

#[tauri::command]
pub(crate) fn wse2_backup_status(workspace: Option<String>) -> Wse2BackupStatus {
    let backup_dir = default_wse2_backup_root().join("latest");
    let manifest_path = backup_dir.join("manifest.json");
    if let Ok(raw) = std::fs::read_to_string(&manifest_path) {
        if let Ok(m) = serde_json::from_str::<Wse2BackupManifest>(&raw) {
            return Wse2BackupStatus {
                has_backup: true,
                game_root: Some(m.game_root),
                backup_dir: Some(m.backup_dir),
                file_count: m.files.len(),
                created_at_ms: Some(m.created_at_ms),
            };
        }
    }
    let ws = workspace
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(Path::new)
        .unwrap_or_else(|| Path::new("."));
    Wse2BackupStatus {
        has_backup: false,
        game_root: detect_game_root(ws).map(|p| p.display().to_string()),
        backup_dir: None,
        file_count: 0,
        created_at_ms: None,
    }
}

#[tauri::command]
pub(crate) async fn wse2_backup_game(workspace: Option<String>) -> Result<Wse2BackupManifest, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let ws = workspace
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(Path::new)
            .unwrap_or_else(|| Path::new("."));
        let game_root = detect_game_root(ws)
            .ok_or_else(|| "Warband kurulum klasörü bulunamadı (UW_WARBAND_DIR ayarlayın).".to_string())?;
        wse2_backup_in(&game_root, &default_wse2_backup_root())
    })
    .await
    .map_err(|e| format!("wse2 backup task panicked: {e}"))?
}

#[tauri::command]
pub(crate) async fn wse2_restore_game() -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let n = wse2_restore_in(&default_wse2_backup_root())?;
        Ok(format!("{n} orijinal Warband dosyası geri yüklendi."))
    })
    .await
    .map_err(|e| format!("wse2 restore task panicked: {e}"))?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "uw_tool_bridge_{}_{}",
            tag,
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn morgh_config_ini_patch_and_backup_roundtrip() {
        let dir = temp_dir("morgh_cfg");
        let cfg = dir.join("config.ini");
        std::fs::write(&cfg, "Language=EN\nModulePath=C:\\Old\\\nKeepMe=42\n").unwrap();
        let staging = dir.join("staging");
        std::fs::create_dir_all(&staging).unwrap();

        let bak = patch_morgh_config(&dir, &staging)
            .expect("patch")
            .expect("backup created");
        assert!(bak.is_file());
        let orig = std::fs::read_to_string(&bak).unwrap();
        assert!(orig.contains("ModulePath=C:\\Old\\"));

        let updated = std::fs::read_to_string(&cfg).unwrap();
        assert!(updated.contains("Language=EN"));
        assert!(updated.contains("KeepMe=42"));
        assert!(updated.contains(&format!("ModulePath={}", staging.display())));
        assert!(updated.contains(&format!("txt_path={}", staging.display())));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn thorgrim_settings_cfg_patch_preserves_other_keys() {
        let dir = temp_dir("thorgrim_cfg");
        let ed = dir.join("editorData");
        std::fs::create_dir_all(&ed).unwrap();
        let cfg = ed.join("settings.cfg");
        std::fs::write(&cfg, "# comment\nMod=Native\nWindowWidth=1280\n").unwrap();

        let game = dir.join("Warband");
        let bak = patch_thorgrim_settings(&dir, Some(&game), "MyMod")
            .expect("patch")
            .expect("backup");
        assert!(bak.is_file());
        let updated = std::fs::read_to_string(&cfg).unwrap();
        assert!(updated.contains("# comment"));
        assert!(updated.contains("Mod=MyMod"));
        assert!(updated.contains("WindowWidth=1280"));
        assert!(updated.contains(&format!("mbPath={}", game.display())));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rgl_config_edit_mode_patch_preserves_other_keys() {
        let dir = temp_dir("rgl_cfg");
        let rgl = dir.join("rgl_config.txt");
        std::fs::write(&rgl, "first_time = 0\nstart_windowed = 0\nmusic_volume = 0.5\n").unwrap();

        let bak = patch_rgl_config_for_edit_mode(&rgl)
            .expect("patch")
            .expect("bak");
        assert!(bak.is_file());
        let updated = std::fs::read_to_string(&rgl).unwrap();
        assert!(updated.contains("first_time = 0"));
        assert!(updated.contains("start_windowed = 1"));
        assert!(updated.contains("enable_edit_mode = 1"));
        assert!(updated.contains("music_volume = 0.5"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn staging_manifest_diff_detects_added_modified_deleted() {
        let dir = temp_dir("staging_diff");
        std::fs::write(dir.join("troops.txt"), "v1").unwrap();
        std::fs::write(dir.join("factions.txt"), "keep").unwrap();
        std::fs::write(dir.join("old.txt"), "bye").unwrap();

        let before = snapshot_dir_files(&dir, &["txt"]);
        assert_eq!(before.len(), 3);

        std::fs::write(dir.join("troops.txt"), "v2-edited").unwrap();
        std::fs::remove_file(dir.join("old.txt")).unwrap();
        std::fs::write(dir.join("item_kinds1.txt"), "new-item").unwrap();

        let after = snapshot_dir_files(&dir, &["txt"]);
        let diff = diff_fingerprints(&before, &after);
        assert_eq!(diff.len(), 3);
        assert!(diff.iter().any(|c| c.rel_path == "troops.txt" && c.kind == "modified"));
        assert!(diff.iter().any(|c| c.rel_path == "item_kinds1.txt" && c.kind == "added"));
        assert!(diff.iter().any(|c| c.rel_path == "old.txt" && c.kind == "deleted"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn wse2_backup_and_restore_roundtrip() {
        let dir = temp_dir("wse2_bak");
        let game = dir.join("game");
        let backups = dir.join("backups");
        std::fs::create_dir_all(&game).unwrap();
        std::fs::write(game.join("mb_warband.exe"), b"ORIGINAL_EXE").unwrap();
        std::fs::write(game.join("fmodex.dll"), b"ORIGINAL_DLL").unwrap();

        let manifest = wse2_backup_in(&game, &backups).expect("backup");
        assert_eq!(manifest.files.len(), 2);

        // Simulate WSE2 overwriting game files
        std::fs::write(game.join("mb_warband.exe"), b"WSE2_MODIFIED").unwrap();
        std::fs::write(game.join("fmodex.dll"), b"WSE2_DLL").unwrap();

        let count = wse2_restore_in(&backups).expect("restore");
        assert_eq!(count, 2);
        assert_eq!(std::fs::read(game.join("mb_warband.exe")).unwrap(), b"ORIGINAL_EXE");
        assert_eq!(std::fs::read(game.join("fmodex.dll")).unwrap(), b"ORIGINAL_DLL");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn session_registry_tracks_and_updates_changes() {
        let reg = ToolSessionRegistry::default();
        let sid = reg.next_session_id("morgh");
        reg.insert(ToolSessionInfo {
            session_id: sid.clone(),
            tool_id: "morgh".into(),
            tool_name: "Morgh's Editor".into(),
            workspace: "C:/mod".into(),
            staging_dir: "C:/mod/.uw-studio/tool-staging/morgh".into(),
            baseline_dir: "C:/mod/.uw-studio/tool-staging/morgh-baseline".into(),
            watch_dir: "C:/mod/.uw-studio/tool-staging/morgh".into(),
            pid: Some(1234),
            status: "running".into(),
            changed_files: vec![],
            started_at_ms: 1,
            exited_at_ms: None,
            config_backup_path: None,
            note: "başladı".into(),
        });
        assert_eq!(reg.list().unwrap().len(), 1);
        reg.mark_exited(
            &sid,
            vec![ChangedToolFile {
                rel_path: "troops.txt".into(),
                kind: "modified".into(),
                size_bytes: 99,
                sha256: Some("abc".into()),
            }],
            "kapandı".into(),
        );
        let got = reg.get(&sid).unwrap().unwrap();
        assert_eq!(got.status, "exited");
        assert_eq!(got.changed_files.len(), 1);
        assert!(reg.dismiss(&sid).unwrap());
        assert!(reg.list().unwrap().is_empty());
    }

    #[test]
    fn thorgrim_prepares_game_modules_dir_and_baselines_map_txt() {
        let dir = temp_dir("thorgrim_ws");
        let ws = dir.join("MyMapMod");
        let game = dir.join("Warband");
        std::fs::create_dir_all(&ws).unwrap();
        std::fs::create_dir_all(game.join("Modules")).unwrap();
        std::fs::write(ws.join("map.txt"), "INITIAL_MAP_VERTS").unwrap();

        let (target_mod, base, snap) =
            prepare_thorgrim_workspace(&ws, &game, "MyMapMod").expect("prepare thorgrim");
        assert_eq!(target_mod, game.join("Modules").join("MyMapMod"));
        assert!(target_mod.join("map.txt").is_file());
        assert!(base.join("map.txt").is_file());
        assert!(snap.contains_key("map.txt"));

        // Simulate Thorgrim saving an edited map.txt
        std::fs::write(target_mod.join("map.txt"), "EDITED_MAP_VERTS").unwrap();
        let after = snapshot_dir_files(&target_mod, &["txt", "ini"]);
        let diff = diff_fingerprints(&snap, &after);
        assert_eq!(diff.len(), 1);
        assert_eq!(diff[0].rel_path, "map.txt");
        assert_eq!(diff[0].kind, "modified");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
