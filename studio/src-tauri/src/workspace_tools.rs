//! Workspace utility commands: atlas words, coverage, references search,
//! watch snapshot, release zip packaging, table record wrappers, and flow graph.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::commands::read_bytes_capped;
use crate::platform::*;

/// `uw words --json` run from a directory that actually has the atlas
/// (`target/uw-staging/atlas.json` in it or a parent). The workspace folder
/// usually has none, so we search upward from the uw binary location first.
/** Repo root holding the staging atlas (the dir `uw coverage`/`uw words`
 *  resolve their atlas from). Candidates derived from this exe's location
 *  (`<repo>/target/<profile>/uw-studio.exe` -> repo root is two levels up)
 *  plus the process cwd; falls back to the first candidate. Shared by the
 *  capture commands that must run `uw` against the repo atlas. */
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

/** `uw coverage --json` captured as one string (Coverage panel). Runs in the
 *  staging-atlas repo root like `atlas_words_json`; `all` adds `--all` so the
 *  empty list also carries hook/op cells (bigger output — opt-in from the UI). */

/** Raw line search over the open project's `.uw` sources and
 *  `languages/**/*.csv` (References panel): every line containing the
 *  needle — whole word by default (word chars are `[A-Za-z0-9_]`), plain
 *  substring with `part`. This replaces shelling to `uw find`, which only
 *  scans *quoted* record texts and so misses id mentions entirely
 *  (`swadian_recruit` in a decompiled mod: 0 hits there, found here).
 *  Caps keep huge decompile trees responsive; `truncated` says when hit. */

/** Stateless snapshot of the project's `.uw` files (path + mtime + size)
 *  for the Watch panel's poll-diff loop. Same walk discipline as
 *  `references_search` (skip target/node_modules/dot-dirs), capped. */
pub(crate) fn watch_snapshot_inner(root: &Path) -> Result<crate::dto::WatchSnapshotOut, String> {
    const MAX_FILES: usize = 6000;

    fn collect(dir: &Path, root: &Path, out: &mut Vec<PathBuf>) {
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
                collect(&path, root, out);
            } else if path.extension().is_some_and(|x| x == "uw") {
                out.push(path);
            }
        }
    }

    if !root.is_dir() {
        return Err(format!("{} bir klasör değil", root.display()));
    }
    let mut files: Vec<PathBuf> = Vec::new();
    collect(root, root, &mut files);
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

/** Zips a module folder for publishing (Packaging wizard): entries live
 *  under the folder's own name (`<ModName>/…`, the layout Warband's Modules
 *  folder expects). Build/tooling dirs (`target`, `.git`, `node_modules`,
 *  `__pycache__`, dot-dirs) are skipped. Any walk/read error fails the
 *  packaging (a partial zip must never read as a complete publish);
 *  symlinks are refused and every entry's canonical path must stay inside
 *  the root. The archive is built beside the destination and only replaces
 *  it after finishing successfully. */

/** Typed record declarations of a UW project for the Table Editor panel:
 *  schema fields with written flags, effective (atlas-decoded) values, and
 *  per-record validation verdicts. Logic lives in `table_records`. */

/** Native-base parties from the atlas (Map Editor base layer; logic in
 *  `table_records`). Read-only by nature: base parties move only through
 *  project records that define/override them. */

/** Writes edited field values of one Table Editor declaration back to its
 *  source file (span splice + reparse + record-layer validation; logic in
 *  `table_records`). Resolves with the saved file's absolute path. */

/** Reads one Native atlas record (schema-typed fields) for `+ Yeni` like
 *  bases, override drafts and inherited-field displays. */

/** Decodes every entry of one Native atlas table (item palette / filter chips). */

/** All-or-nothing multi-record / multi-file save (S06 Record Workshop):
 *  edit / clear / create / restore operations, record-layer validation,
 *  TOCTOU hash checks, backups and atomic writes. */

/** Lists the Record Workshop backup manifest (`.uw-studio/backups/kayit/manifest.json`). */

/** `uw graph --project <root> --json <temp>` captured as an `uw-flow/1`
 *  document (Dialog Graph panel). The CLI writes the document to a file
 *  (stdout carries only a summary line), so: temp file → run → read back →
 *  parse → delete. Returns the document as generic JSON. */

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

// ---------------------------------------------------------------------------
// In-process Native Code Inspector (`uw view`) & 1-Click `override` Scaffold
// ---------------------------------------------------------------------------

