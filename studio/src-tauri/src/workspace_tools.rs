//! Workspace utility commands: watch snapshot and Monaco hover explanations.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::platform::*;

/// Repo root holding the staging atlas (`target/uw-staging/atlas.json`).
pub(crate) fn staging_atlas_cwd() -> PathBuf {
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Ok(current) = std::env::current_exe() {
        if let Some(target_dir) = current.parent() {
            if let Some(profile) = target_dir.parent() {
                if let Some(repo) = profile.parent() {
                    roots.push(repo.to_path_buf());
                }
                roots.push(profile.to_path_buf());
            }
            roots.push(target_dir.to_path_buf());
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        roots.push(cwd);
    }
    roots
        .iter()
        .find(|r| r.join("target").join("uw-staging").join("atlas.json").is_file())
        .cloned()
        .unwrap_or_else(|| roots.first().cloned().unwrap_or_else(|| PathBuf::from(".")))
}

/// Stateless snapshot of the project's `.uw` files (path + mtime + size).
pub(crate) fn watch_snapshot_inner(root: &Path) -> Result<crate::dto::WatchSnapshotOut, String> {
    const MAX_FILES: usize = 6000;

    fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if path.is_dir() {
                if matches!(name.as_str(), "target" | "node_modules" | ".git")
                    || name.starts_with('.')
                {
                    continue;
                }
                collect(&path, out);
            } else if path.extension().is_some_and(|x| x == "uw") {
                out.push(path);
            }
        }
    }

    if !root.is_dir() {
        return Err(format!("{} bir klasör değil", root.display()));
    }
    let mut files: Vec<PathBuf> = Vec::new();
    collect(root, &mut files);
    files.sort();
    let truncated = files.len() > MAX_FILES;
    let mut entries: Vec<crate::dto::WatchEntryOut> = Vec::new();
    for path in files.iter().take(MAX_FILES) {
        let Ok(meta) = std::fs::metadata(path) else {
            continue;
        };
        let mtime = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        entries.push(crate::dto::WatchEntryOut {
            path: path
                .strip_prefix(root)
                .unwrap_or(path.as_path())
                .to_string_lossy()
                .replace('\\', "/"),
            mtime,
            len: meta.len(),
        });
    }
    Ok(crate::dto::WatchSnapshotOut { entries, truncated })
}

#[tauri::command]
pub(crate) async fn watch_snapshot(
    root: String,
) -> Result<crate::dto::WatchSnapshotOut, String> {
    tauri::async_runtime::spawn_blocking(move || {
        watch_snapshot_inner(std::path::Path::new(&root))
    })
    .await
    .map_err(|e| format!("iş yürütülürken hata: {e}"))?
}

/// Calls `uw explain --json <word>` (for Monaco hover documentation & kit traps).
#[tauri::command]
pub(crate) async fn explain_word_json(
    word: String,
    root: Option<String>,
) -> Result<Option<String>, String> {
    let trimmed = word.trim().to_owned();
    if trimmed.is_empty() || trimmed.len() > 160 || trimmed.starts_with('-') {
        return Ok(None);
    }
    tauri::async_runtime::spawn_blocking(move || {
        let exe = locate_uw_inner()?;
        let cwd = staging_atlas_cwd();
        let mut cmd = Command::new(&exe);
        cmd.args(["explain", "--json", &trimmed]);
        if let Some(folder) = root.filter(|r| !r.trim().is_empty()) {
            cmd.arg(folder);
        }
        cmd.current_dir(&cwd).stdin(Stdio::null());
        hide_window(&mut cmd);
        let Ok(out) = cmd.output() else {
            return Ok(None);
        };
        if !out.status.success() {
            return Ok(None);
        }
        let text = String::from_utf8_lossy(&out.stdout);
        let Ok(val) = serde_json::from_str::<serde_json::Value>(text.trim()) else {
            return Ok(None);
        };
        Ok(val.get("text").and_then(|v| v.as_str()).map(str::to_owned))
    })
    .await
    .map_err(|e| format!("iş yürütülürken hata: {e}"))?
}

#[cfg(test)]
mod watch_snapshot_tests {
    use super::watch_snapshot_inner;
    use std::path::Path;

    #[test]
    fn snapshot_lists_uw_files_and_notices_changes() {
        let base = std::env::temp_dir().join(format!(
            "uw_studio_watch_snap_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("features")).unwrap();
        std::fs::write(base.join("main.uw"), "fn main() {}\n").unwrap();
        std::fs::write(base.join("features").join("a.uw"), "fn a() {}\n").unwrap();
        std::fs::write(base.join("notes.txt"), "not watched\n").unwrap();

        let first = watch_snapshot_inner(Path::new(&base)).expect("snapshot");
        let paths: Vec<&str> = first.entries.iter().map(|e| e.path.as_str()).collect();
        assert_eq!(paths, ["features/a.uw", "main.uw"]);
        assert!(!first.truncated);

        std::fs::write(
            base.join("features").join("a.uw"),
            "fn a() { let x = 1 }\n",
        )
        .unwrap();
        let second = watch_snapshot_inner(Path::new(&base)).expect("snapshot after edit");
        let before = first.entries.iter().find(|e| e.path == "features/a.uw").unwrap();
        let after = second.entries.iter().find(|e| e.path == "features/a.uw").unwrap();
        assert_ne!(before.len, after.len, "size change must be visible to the poll diff");

        assert!(watch_snapshot_inner(Path::new(&base.join("missing"))).is_err());
        let _ = std::fs::remove_dir_all(&base);
    }
}
