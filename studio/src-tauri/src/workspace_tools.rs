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

#[tauri::command]
pub(crate) async fn atlas_words_json() -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let exe = locate_uw_inner()?;
        let cwd = staging_atlas_cwd();
        let mut cmd = Command::new(&exe);
        cmd.args(["words", "--json"])
            .current_dir(&cwd)
            .stdin(Stdio::null());
        hide_window(&mut cmd);
        let out = cmd
            .output()
            .map_err(|e| format!("uw words çalıştırılamadı: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "uw words --json çıkış {}: {}",
                out.status.code().unwrap_or(-1),
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    })
    .await
    .map_err(|e| format!("iş yürütülürken hata: {e}"))?
}

/** `uw coverage --json` captured as one string (Coverage panel). Runs in the
 *  staging-atlas repo root like `atlas_words_json`; `all` adds `--all` so the
 *  empty list also carries hook/op cells (bigger output — opt-in from the UI). */
#[tauri::command]
pub(crate) async fn coverage_json(all: bool) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let exe = locate_uw_inner()?;
        let cwd = staging_atlas_cwd();
        let mut cmd = Command::new(&exe);
        cmd.arg("coverage").arg("--json");
        if all {
            cmd.arg("--all");
        }
        cmd.current_dir(&cwd).stdin(Stdio::null());
        hide_window(&mut cmd);
        let out = cmd
            .output()
            .map_err(|e| format!("uw coverage çalıştırılamadı: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "uw coverage --json çıkış {}: {}",
                out.status.code().unwrap_or(-1),
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    })
    .await
    .map_err(|e| format!("iş yürütülürken hata: {e}"))?
}

/** Raw line search over the open project's `.uw` sources and
 *  `languages/**/*.csv` (References panel): every line containing the
 *  needle — whole word by default (word chars are `[A-Za-z0-9_]`), plain
 *  substring with `part`. This replaces shelling to `uw find`, which only
 *  scans *quoted* record texts and so misses id mentions entirely
 *  (`swadian_recruit` in a decompiled mod: 0 hits there, found here).
 *  Caps keep huge decompile trees responsive; `truncated` says when hit. */
pub(crate) fn references_search_inner(
    root: &Path,
    needle: &str,
    part: bool,
) -> Result<crate::dto::ReferencesOut, String> {
    {
        const MAX_FILES: usize = 6000;
        const MAX_BYTES: usize = 96 * 1024 * 1024;
        const SNIPPET: usize = 220;

        fn word_boundary_match(line_lower: &str, needle_lower: &str) -> bool {
            let is_word = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
            let bytes = line_lower.as_bytes();
            let n = needle_lower.len();
            if n == 0 || bytes.len() < n {
                return false;
            }
            let mut start = 0usize;
            while let Some(found) = line_lower[start..].find(needle_lower) {
                let at = start + found;
                let before_ok = at == 0 || !is_word(bytes[at - 1]);
                let after = at + n;
                let after_ok = after >= bytes.len() || !is_word(bytes[after]);
                if before_ok && after_ok {
                    return true;
                }
                // Advance by one CHAR, not one byte: at+1 can land inside a
                // multibyte character and the next slice would panic.
                start = at + line_lower[at..].chars().next().map_or(1, char::len_utf8);
            }
            false
        }

        fn collect(dir: &Path, root: &Path, out: &mut Vec<PathBuf>) {
            // Bound the walk itself, not just the reads: an unbounded tree
            // (wrong folder picked) must terminate promptly. The caller
            // reads at most MAX_FILES anyway and reports truncation.
            const COLLECT_CAP: usize = 20_000;
            if out.len() >= COLLECT_CAP {
                return;
            }
            let Ok(entries) = std::fs::read_dir(dir) else {
                return;
            };
            for entry in entries.flatten() {
                if out.len() >= COLLECT_CAP {
                    return;
                }
                let path = entry.path();
                let name = entry.file_name().to_string_lossy().into_owned();
                if path.is_dir() {
                    if matches!(name.as_str(), "target" | "node_modules" | ".git")
                        || name.starts_with('.')
                    {
                        continue;
                    }
                    collect(&path, root, out);
                } else {
                    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
                    let in_languages = path
                        .strip_prefix(root)
                        .map(|rel| {
                            rel.components()
                                .next()
                                .map(|c| c.as_os_str() == "languages")
                                .unwrap_or(false)
                        })
                        .unwrap_or(false);
                    if ext == "uw" || (ext == "csv" && in_languages) {
                        out.push(path);
                    }
                }
            }
        }

        let root_path = root;
        if !root_path.is_dir() {
            return Err(format!("{} bir klasör değil", root_path.display()));
        }
        let needle_trimmed = needle.trim();
        if needle_trimmed.is_empty() {
            return Err("aranacak metin boş".to_owned());
        }
        let needle_lower = needle_trimmed.to_lowercase();

        let mut files: Vec<PathBuf> = Vec::new();
        collect(root_path, root_path, &mut files);
        files.sort();
        let total_files = files.len();

        let mut hits: Vec<crate::dto::ReferenceHitOut> = Vec::new();
        let mut truncated = false;
        let mut bytes_read = 0usize;
        for (index, path) in files.iter().enumerate() {
            if index >= MAX_FILES || bytes_read > MAX_BYTES {
                truncated = true;
                break;
            }
            // Bütçe okumanın kendisini sınırlar (büyüyen dosya EOF'a okunmaz).
            let Some(bytes) = read_bytes_capped(path, MAX_BYTES - bytes_read) else {
                truncated = true;
                break;
            };
            bytes_read += bytes.len();
            let text = String::from_utf8_lossy(&bytes);
            let relative = path
                .strip_prefix(root_path)
                .unwrap_or(path.as_path())
                .to_string_lossy()
                .replace('\\', "/");
            for (line_no, line) in text.lines().enumerate() {
                let lower = line.to_lowercase();
                let matched = if part {
                    lower.contains(&needle_lower)
                } else {
                    word_boundary_match(&lower, &needle_lower)
                };
                if matched {
                    let trimmed = line.trim();
                    let snippet: String = trimmed.chars().take(SNIPPET).collect();
                    hits.push(crate::dto::ReferenceHitOut {
                        file: relative.clone(),
                        line: (line_no + 1) as u64,
                        text: snippet,
                    });
                }
            }
        }
        if total_files > MAX_FILES {
            truncated = true;
        }
        Ok(crate::dto::ReferencesOut { hits, truncated })
    }
}

#[tauri::command]
pub(crate) async fn references_search(
    root: String,
    needle: String,
    part: bool,
) -> Result<crate::dto::ReferencesOut, String> {
    tauri::async_runtime::spawn_blocking(move || {
        references_search_inner(std::path::Path::new(&root), &needle, part)
    })
    .await
    .map_err(|e| format!("iş yürütülürken hata: {e}"))?
}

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
pub(crate) fn package_zip_inner(root: &Path, dest: &Path) -> Result<String, String> {
    const MAX_FILES: usize = 20000;

    fn collect(
        dir: &Path,
        root_canon: &Path,
        dest_canon: Option<&Path>,
        out: &mut Vec<PathBuf>,
    ) -> Result<(), String> {
        let entries = std::fs::read_dir(dir)
            .map_err(|e| format!("klasör okunamadı ({}): {e}", dir.display()))?;
        for entry in entries {
            let entry = entry.map_err(|e| format!("{}: {e}", dir.display()))?;
            let path = entry.path();
            let file_type = entry
                .file_type()
                .map_err(|e| format!("{}: {e}", path.display()))?;
            if file_type.is_symlink() {
                return Err(format!(
                    "bağlantı (symlink) paketlemede yasak: {}",
                    path.display()
                ));
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            if file_type.is_dir() {
                if matches!(name.as_str(), "target" | "node_modules" | ".git" | "__pycache__")
                    || name.starts_with('.')
                {
                    continue;
                }
                collect(&path, root_canon, dest_canon, out)?;
            } else {
                let canon = path
                    .canonicalize()
                    .map_err(|e| format!("{}: {e}", path.display()))?;
                // The destination itself (when it lives inside the module
                // folder) is an output, never an input.
                if dest_canon == Some(canon.as_path()) {
                    continue;
                }
                if !canon.starts_with(root_canon) {
                    return Err(format!(
                        "kayıt modül dışında bir dosyaya çözülüyor: {}",
                        path.display()
                    ));
                }
                out.push(path);
            }
        }
        Ok(())
    }

    if !root.is_dir() {
        return Err(format!("{} bir klasör değil", root.display()));
    }
    ensure_write_allowed(&dest.display().to_string())?;
    if let Some(parent) = dest.parent() {
        if !parent.as_os_str().is_empty() && !parent.is_dir() {
            return Err(format!("hedef klasör yok: {}", parent.display()));
        }
    }
    let root_canon = root
        .canonicalize()
        .map_err(|e| format!("{}: {e}", root.display()))?;
    let dest_canon_owned: Option<PathBuf> = dest.canonicalize().ok().or_else(|| {
        // Destination may not exist yet: canonical parent + file name.
        let parent = dest.parent()?;
        let name = dest.file_name()?;
        Some(parent.canonicalize().ok()?.join(name))
    });
    let mut files: Vec<PathBuf> = Vec::new();
    collect(root, &root_canon, dest_canon_owned.as_deref(), &mut files)?;
    files.sort();
    if files.len() > MAX_FILES {
        return Err(format!(
            "çok fazla dosya var ({} > {MAX_FILES}); paketleme iptal",
            files.len()
        ));
    }
    if files.is_empty() {
        return Err("paketlenecek dosya yok".to_owned());
    }
    let prefix = root
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "module".to_owned());

    // Temp beside the destination; publish only after finish() succeeds so
    // a previous export survives any failure untouched.
    let dest_name = dest
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "package.zip".to_owned());
    let temp = dest.with_file_name(format!(
        ".{dest_name}.uw-studio-{}-{}.tmp",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    let dest_file = std::fs::File::create(&temp)
        .map_err(|e| format!("zip oluşturulamadı ({}): {e}", temp.display()))?;
    let mut writer = zip::ZipWriter::new(dest_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    let mut failure: Option<String> = None;
    for path in &files {
        let rel = match path.strip_prefix(root) {
            Ok(rel) => rel.to_string_lossy().replace('\\', "/"),
            Err(e) => {
                failure = Some(format!("{}: {e}", path.display()));
                break;
            }
        };
        let entry_name = format!("{prefix}/{rel}");
        if let Err(e) = writer.start_file(&entry_name, options) {
            failure = Some(format!("zip kaydı açılamadı ({entry_name}): {e}"));
            break;
        }
        match std::fs::File::open(path) {
            Ok(mut file) => {
                if let Err(e) = std::io::copy(&mut file, &mut writer) {
                    failure = Some(format!("{}: {e}", path.display()));
                    break;
                }
            }
            Err(e) => {
                failure = Some(format!("{}: {e}", path.display()));
                break;
            }
        }
    }
    if let Some(message) = failure {
        drop(writer);
        let _ = std::fs::remove_file(&temp);
        return Err(message);
    }
    if let Err(e) = writer.finish() {
        let _ = std::fs::remove_file(&temp);
        return Err(format!("zip bitirilemedi: {e}"));
    }
    // Replace without a delete-first window: move the previous export
    // aside, move the new archive in, then drop the backup. A failed
    // publish restores the previous export untouched.
    let backup = dest.with_file_name(format!(
        ".{dest_name}.uw-studio-{}.bak",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&backup);
    let had_dest = dest.exists();
    if had_dest {
        std::fs::rename(dest, &backup)
            .map_err(|e| format!("önceki zip yedeklenemedi ({}): {e}", dest.display()))?;
    }
    match std::fs::rename(&temp, dest) {
        Ok(()) => {
            let _ = std::fs::remove_file(&backup);
        }
        Err(e) => {
            let _ = std::fs::remove_file(&temp);
            if had_dest {
                let _ = std::fs::rename(&backup, dest);
            }
            return Err(format!("zip hedefe taşınamadı ({}): {e}", dest.display()));
        }
    }
    Ok(dest.display().to_string())
}

#[tauri::command]
pub(crate) async fn package_zip(root: String, dest: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        package_zip_inner(std::path::Path::new(&root), std::path::Path::new(&dest))
    })
    .await
    .map_err(|e| format!("iş yürütülürken hata: {e}"))?
}

/** Typed record declarations of a UW project for the Table Editor panel:
 *  schema fields with written flags, effective (atlas-decoded) values, and
 *  per-record validation verdicts. Logic lives in `table_records`. */
#[tauri::command]
pub(crate) async fn table_project_records(
    root: String,
    table: Option<String>,
) -> Result<crate::dto::TableProjectRecordsOut, String> {
    tauri::async_runtime::spawn_blocking(move || {
        crate::table_records::table_project_records_inner(
            std::path::Path::new(&root),
            table.as_deref(),
        )
    })
    .await
    .map_err(|e| format!("iş yürütülürken hata: {e}"))?
}

/** Native-base parties from the atlas (Map Editor base layer; logic in
 *  `table_records`). Read-only by nature: base parties move only through
 *  project records that define/override them. */
#[tauri::command]
pub(crate) async fn native_parties(
    root: String,
) -> Result<crate::dto::NativePartiesOut, String> {
    tauri::async_runtime::spawn_blocking(move || {
        crate::table_records::native_parties_inner(std::path::Path::new(&root))
    })
    .await
    .map_err(|e| format!("iş yürütülürken hata: {e}"))?
}

/** Writes edited field values of one Table Editor declaration back to its
 *  source file (span splice + reparse + record-layer validation; logic in
 *  `table_records`). Resolves with the saved file's absolute path. */
#[tauri::command]
pub(crate) async fn table_save_record_fields(
    root: String,
    file: String,
    mode: String,
    kind: String,
    id: String,
    fields: Vec<crate::dto::TableSaveFieldIn>,
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        crate::table_records::table_save_record_fields_inner(
            std::path::Path::new(&root),
            &file,
            &mode,
            &kind,
            &id,
            &fields,
        )
    })
    .await
    .map_err(|e| format!("iş yürütülürken hata: {e}"))?
}

/** Reads one Native atlas record (schema-typed fields) for `+ Yeni` like
 *  bases, override drafts and inherited-field displays. */
#[tauri::command]
pub(crate) async fn table_base_record(
    root: String,
    table: String,
    id: String,
) -> Result<crate::dto::TableRecordOut, String> {
    tauri::async_runtime::spawn_blocking(move || {
        crate::table_records::table_base_record_inner(
            std::path::Path::new(&root),
            &table,
            &id,
        )
    })
    .await
    .map_err(|e| format!("iş yürütülürken hata: {e}"))?
}

/** Decodes every entry of one Native atlas table (item palette / filter chips). */
#[tauri::command]
pub(crate) async fn table_atlas_records(
    root: String,
    table: String,
) -> Result<Vec<crate::dto::TableRecordOut>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        crate::table_records::table_atlas_records_inner(std::path::Path::new(&root), &table)
    })
    .await
    .map_err(|e| format!("iş yürütülürken hata: {e}"))?
}

/** All-or-nothing multi-record / multi-file save (S06 Record Workshop):
 *  edit / clear / create / restore operations, record-layer validation,
 *  TOCTOU hash checks, backups and atomic writes. */
#[tauri::command]
pub(crate) async fn table_apply_changes(
    root: String,
    ops: Vec<crate::dto::TableChangeIn>,
    reason: Option<String>,
) -> Result<crate::dto::TableApplyOut, String> {
    tauri::async_runtime::spawn_blocking(move || {
        crate::table_records::table_apply_changes_inner(
            std::path::Path::new(&root),
            &ops,
            reason.as_deref().unwrap_or("Kaydet"),
        )
    })
    .await
    .map_err(|e| format!("iş yürütülürken hata: {e}"))?
}

/** Lists the Record Workshop backup manifest (`.uw-studio/backups/kayit/manifest.json`). */
#[tauri::command]
pub(crate) async fn table_backups(
    root: String,
) -> Result<crate::dto::TableBackupsOut, String> {
    tauri::async_runtime::spawn_blocking(move || {
        crate::table_records::table_backups_inner(std::path::Path::new(&root))
    })
    .await
    .map_err(|e| format!("iş yürütülürken hata: {e}"))?
}

/** `uw graph --project <root> --json <temp>` captured as an `uw-flow/1`
 *  document (Dialog Graph panel). The CLI writes the document to a file
 *  (stdout carries only a summary line), so: temp file → run → read back →
 *  parse → delete. Returns the document as generic JSON. */
#[tauri::command]
pub(crate) async fn graph_flow_json(root: String) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let exe = locate_uw_inner()?;
        let temp = std::env::temp_dir().join(format!(
            "uw-flow-{}-{}.json",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let mut cmd = Command::new(&exe);
        cmd.arg("graph")
            .arg("--project")
            .arg(&root)
            .arg("--json")
            .arg(&temp)
            .stdin(Stdio::null());
        hide_window(&mut cmd);
        let out = cmd
            .output()
            .map_err(|e| format!("uw graph çalıştırılamadı: {e}"))?;
        if !out.status.success() {
            let _ = std::fs::remove_file(&temp);
            return Err(format!(
                "uw graph çıkış {}: {}",
                out.status.code().unwrap_or(-1),
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        let text = std::fs::read_to_string(&temp)
            .map_err(|e| format!("graf dosyası okunamadı ({}): {e}", temp.display()));
        let _ = std::fs::remove_file(&temp);
        let text = text?;
        serde_json::from_str(&text).map_err(|e| format!("graf belgesi çözümlenemedi: {e}"))
    })
    .await
    .map_err(|e| format!("iş yürütülürken hata: {e}"))?
}


#[cfg(test)]
mod references_search_tests {
    use super::references_search_inner;
    use std::path::Path;

    #[test]
    fn finds_bare_id_mentions_whole_word_and_part() {
        let base = std::env::temp_dir().join(format!(
            "uw_studio_ref_search_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("features")).unwrap();
        std::fs::write(
            base.join("features").join("demo.uw"),
            "new troop veteran like swadian_recruit {\n  upgrade_1 = troop.swadian_recruit\n  name = \"Veteran\"\n}\n",
        )
        .unwrap();

        // Whole word: the bare ref mention is found (this is what `uw find`
        // missed — it only scans quoted texts).
        let whole = references_search_inner(Path::new(&base), "swadian_recruit", false)
            .expect("whole-word search");
        assert_eq!(whole.hits.len(), 2);
        assert_eq!(whole.hits[0].file, "features/demo.uw");
        assert_eq!(whole.hits[0].line, 1);
        assert_eq!(whole.hits[1].line, 2);

        // Whole word must not match inside a longer word.
        let partial_word =
            references_search_inner(Path::new(&base), "swadian", false).expect("no partial hit");
        assert!(partial_word.hits.is_empty());

        // Part mode matches the substring.
        let part = references_search_inner(Path::new(&base), "swadian", true).expect("part search");
        assert_eq!(part.hits.len(), 2);

        assert!(references_search_inner(Path::new(&base), "  ", false).is_err());
        let _ = std::fs::remove_dir_all(&base);
    }
}

#[cfg(test)]
mod package_zip_tests {
    use super::package_zip_inner;
    use std::io::Read;

    #[test]
    fn zips_module_layout_and_skips_tooling_dirs() {
        let base = std::env::temp_dir().join(format!(
            "uw_studio_package_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&base);
        let src = base.join("mymod");
        std::fs::create_dir_all(src.join("sub")).unwrap();
        std::fs::create_dir_all(src.join("target")).unwrap();
        std::fs::write(src.join("module.ini"), "[module]\n").unwrap();
        std::fs::write(src.join("sub").join("b.uw"), "fn b() {}\n").unwrap();
        std::fs::write(src.join("target").join("skip.txt"), "nope\n").unwrap();
        let dest = base.join("mymod.zip");

        let written = package_zip_inner(&src, &dest).expect("zip");
        assert_eq!(written, dest.display().to_string());

        let file = std::fs::File::open(&dest).unwrap();
        let mut archive = zip::ZipArchive::new(file).unwrap();
        let mut names: Vec<String> = (0..archive.len())
            .map(|i| archive.by_index(i).unwrap().name().to_owned())
            .collect();
        names.sort();
        assert_eq!(names, ["mymod/module.ini", "mymod/sub/b.uw"]);
        let mut content = String::new();
        archive
            .by_name("mymod/sub/b.uw")
            .unwrap()
            .read_to_string(&mut content)
            .unwrap();
        assert_eq!(content, "fn b() {}\n");

        // Missing dest parent refuses without creating anything.
        assert!(package_zip_inner(&src, &base.join("nope").join("x.zip")).is_err());
        let _ = std::fs::remove_dir_all(&base);
    }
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

/// Extracts contiguous leading `//` comment lines immediately above `decl_line` (1-based).
fn extract_leading_doc(lines: &[&str], decl_line: usize) -> Option<String> {
    if decl_line <= 1 {
        return None;
    }
    let mut collected: Vec<String> = Vec::new();
    let mut idx = decl_line.saturating_sub(2);
    loop {
        let trimmed = lines.get(idx).map(|s| s.trim()).unwrap_or("");
        if let Some(rest) = trimmed.strip_prefix("///").or_else(|| trimmed.strip_prefix("//")) {
            let clean = rest.trim();
            if !clean.is_empty() && !clean.starts_with("===") && !clean.starts_with("---") {
                collected.push(clean.to_owned());
            }
            if collected.len() >= 8 || idx == 0 {
                break;
            }
            idx -= 1;
        } else {
            break;
        }
    }
    if collected.is_empty() {
        return None;
    }
    collected.reverse();
    Some(collected.join("\n"))
}

fn format_expr_preview(expr: &uw_core::ast::Expr) -> String {
    use uw_core::ast::{Expr, TextPart};
    match expr {
        Expr::Number { milli, .. } => {
            if milli % 1000 == 0 {
                format!("{}", milli / 1000)
            } else {
                let sign = if *milli < 0 { "-" } else { "" };
                let abs = milli.unsigned_abs();
                let frac = format!("{:03}", abs % 1000);
                format!("{sign}{}.{}", abs / 1000, frac.trim_end_matches('0'))
            }
        }
        Expr::Percent { value, .. } => format!("{value}%"),
        Expr::Bool { value, .. } => if *value { "true" } else { "false" }.to_owned(),
        Expr::Color { rgb, .. } => format!("#{rgb:06X}"),
        Expr::Text { parts, .. } => {
            let mut s = String::new();
            for p in parts {
                match p {
                    TextPart::Literal(t) => s.push_str(t),
                    TextPart::Expr(_) => s.push_str("{…}"),
                }
            }
            let clipped: String = s.chars().take(42).collect();
            if s.chars().count() > 42 {
                format!("\"{clipped}…\"")
            } else {
                format!("\"{clipped}\"")
            }
        }
        Expr::Path(p) => p
            .parts
            .iter()
            .map(|x| x.text.as_str())
            .collect::<Vec<_>>()
            .join("."),
        Expr::Tuple { items, .. } => {
            let inner: Vec<String> = items.iter().take(4).map(format_expr_preview).collect();
            let suffix = if items.len() > 4 { ", …" } else { "" };
            format!("({}{suffix})", inner.join(", "))
        }
        _ => "…".to_owned(),
    }
}

/// Scans `.uw` files in `root` with `uw_core::parse` (with a lightweight line-scanner fallback for
/// files with in-progress syntax errors) and returns all top-level declarations for Monaco
/// Completion, Hover and F12 Go-to-Definition.
pub(crate) fn workspace_symbols_inner(
    root: &Path,
) -> Result<Vec<crate::dto::WorkspaceSymbolOut>, String> {
    use crate::dto::WorkspaceSymbolOut;
    if !root.is_dir() {
        return Err(format!("Klasör bulunamadı: {}", root.display()));
    }
    const MAX_FILES: usize = 1000;
    const MAX_FILE_BYTES: u64 = 1024 * 1024;
    let mut uw_files: Vec<PathBuf> = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        let mut children: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
        children.sort();
        for p in children {
            if uw_files.len() >= MAX_FILES {
                break;
            }
            if p.is_dir() {
                let skip = p
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| matches!(n, "target" | ".git" | "node_modules" | ".decompile"));
                if !skip {
                    stack.push(p);
                }
            } else if p
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("uw"))
            {
                uw_files.push(p);
            }
        }
    }

    let mut out: Vec<WorkspaceSymbolOut> = Vec::new();
    for file_path in uw_files {
        let Ok(meta) = std::fs::metadata(&file_path) else { continue };
        if meta.len() > MAX_FILE_BYTES {
            continue;
        }
        let Ok(src) = std::fs::read_to_string(&file_path) else { continue };
        let src_lines: Vec<&str> = src.lines().collect();
        let rel = file_path
            .strip_prefix(root)
            .unwrap_or(&file_path)
            .display()
            .to_string()
            .replace('\\', "/");
        let stem = file_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("main")
            .to_owned();
        if let Ok(parsed) = uw_core::parse(&stem, &rel, &src) {
            for item in &parsed.items {
                match item {
                    uw_core::ast::Item::Fn {
                        inline,
                        name,
                        params,
                        param_kinds,
                        param_defaults,
                        ret_kind,
                        ret_tuple,
                        max,
                        span,
                        ..
                    } => {
                        let (line, col) = uw_core::error::line_col(&src, name.span.start.min(src.len()));
                        let formatted_params: Vec<String> = params
                            .iter()
                            .enumerate()
                            .map(|(i, p)| {
                                let mut s = p.text.clone();
                                if let Some(Some(k)) = param_kinds.get(i) {
                                    s.push_str(": ");
                                    s.push_str(&k.text);
                                }
                                if let Some(Some(def)) = param_defaults.get(i) {
                                    s.push_str(" = ");
                                    s.push_str(&format_expr_preview(def));
                                }
                                s
                            })
                            .collect();
                        let ret = if !ret_tuple.is_empty() {
                            let ts: Vec<&str> = ret_tuple.iter().map(|t| t.text.as_str()).collect();
                            format!(" -> ({})", ts.join(", "))
                        } else if let Some(r) = ret_kind {
                            format!(" -> {}", r.text)
                        } else {
                            String::new()
                        };
                        let kw = if *inline { "inline fn" } else { "fn" };
                        let mut meta_parts: Vec<String> = Vec::new();
                        if *inline {
                            meta_parts.push("satır içi (inline)".to_owned());
                        }
                        if let Some(m) = max {
                            meta_parts.push(format!("akış kapasitesi: max {}", format_expr_preview(m)));
                        }
                        out.push(WorkspaceSymbolOut {
                            name: name.text.clone(),
                            qualified: format!("{stem}.{}", name.text),
                            kind: "fn".to_owned(),
                            detail: format!("{kw} {}({}){ret}", name.text, formatted_params.join(", ")),
                            doc: extract_leading_doc(&src_lines, span.line as usize),
                            meta: if meta_parts.is_empty() { None } else { Some(meta_parts.join(" · ")) },
                            file: rel.clone(),
                            line: line as u32,
                            column: col as u32,
                        });
                    }
                    uw_core::ast::Item::Const { name, value, span, .. } => {
                        let (line, col) = uw_core::error::line_col(&src, name.span.start.min(src.len()));
                        let val_preview = format_expr_preview(value);
                        out.push(WorkspaceSymbolOut {
                            name: name.text.clone(),
                            qualified: format!("{stem}.{}", name.text),
                            kind: "const".to_owned(),
                            detail: format!("const {} = {val_preview}", name.text),
                            doc: extract_leading_doc(&src_lines, span.line as usize),
                            meta: Some("derleme zamanı sabiti".to_owned()),
                            file: rel.clone(),
                            line: line as u32,
                            column: col as u32,
                        });
                    }
                    uw_core::ast::Item::Var(decl) => {
                        let (line, col) = uw_core::error::line_col(&src, decl.name.span.start.min(src.len()));
                        let qualified = match &decl.kind {
                            Some(k) => format!("{}.{}", k.text, decl.name.text),
                            None => format!("{stem}.{}", decl.name.text),
                        };
                        let ty = decl
                            .ty
                            .as_ref()
                            .map(|t| {
                                if let Some(sz) = &t.size {
                                    let of_s = t.of.as_ref().map(|o| format!(" of {}", o.text)).unwrap_or_default();
                                    format!(": {}[{}]{of_s}", t.name.text, format_expr_preview(sz))
                                } else {
                                    format!(": {}", t.name.text)
                                }
                            })
                            .unwrap_or_default();
                        let init = decl
                            .init
                            .as_ref()
                            .map(|e| format!(" = {}", format_expr_preview(e)))
                            .unwrap_or_default();
                        let target_prefix = decl
                            .kind
                            .as_ref()
                            .map(|k| format!("{}.", k.text))
                            .unwrap_or_default();
                        let meta = match &decl.kind {
                            Some(k) => format!("kalıcı `{}` slot alanı", k.text),
                            None => "kalıcı kayıt (save) değişkeni".to_owned(),
                        };
                        out.push(WorkspaceSymbolOut {
                            name: decl.name.text.clone(),
                            qualified,
                            kind: "var".to_owned(),
                            detail: format!("var {target_prefix}{}{ty}{init}", decl.name.text),
                            doc: extract_leading_doc(&src_lines, decl.span.line as usize),
                            meta: Some(meta),
                            file: rel.clone(),
                            line: line as u32,
                            column: col as u32,
                        });
                    }
                    uw_core::ast::Item::Class { name, max, fields, span } => {
                        let (line, col) = uw_core::error::line_col(&src, name.span.start.min(src.len()));
                        let fnames: Vec<&str> = fields.iter().take(6).map(|f| f.name.text.as_str()).collect();
                        let more = if fields.len() > 6 { ", …" } else { "" };
                        let max_s = format_expr_preview(max);
                        out.push(WorkspaceSymbolOut {
                            name: name.text.clone(),
                            qualified: name.text.clone(),
                            kind: "class".to_owned(),
                            detail: format!("class {} max {max_s}", name.text),
                            doc: extract_leading_doc(&src_lines, span.line as usize),
                            meta: Some(format!("{} alan: {}{more}", fields.len(), fnames.join(", "))),
                            file: rel.clone(),
                            line: line as u32,
                            column: col as u32,
                        });
                    }
                    uw_core::ast::Item::Event { name, params, param_kinds, span } => {
                        let (line, col) = uw_core::error::line_col(&src, name.span.start.min(src.len()));
                        let formatted: Vec<String> = params
                            .iter()
                            .enumerate()
                            .map(|(i, p)| {
                                if let Some(Some(k)) = param_kinds.get(i) {
                                    format!("{}: {}", p.text, k.text)
                                } else {
                                    p.text.clone()
                                }
                            })
                            .collect();
                        out.push(WorkspaceSymbolOut {
                            name: name.text.clone(),
                            qualified: format!("{stem}.{}", name.text),
                            kind: "event".to_owned(),
                            detail: format!("event {}({})", name.text, formatted.join(", ")),
                            doc: extract_leading_doc(&src_lines, span.line as usize),
                            meta: Some("özel pub/sub olayı (`emit` / `on`)".to_owned()),
                            file: rel.clone(),
                            line: line as u32,
                            column: col as u32,
                        });
                    }
                    uw_core::ast::Item::NewRecord { kind, id, like, body, span, .. } => {
                        let (line, col) = uw_core::error::line_col(&src, id.span.start.min(src.len()));
                        let q = format!("{}.{}", kind.text, id.text);
                        let like_part = if like.text.is_empty() || like.text == "none" {
                            String::new()
                        } else {
                            format!(" like {}", like.text)
                        };
                        let preview_fields: Vec<String> = body
                            .iter()
                            .take(4)
                            .map(|(fk, fv)| format!("{} = {}", fk.text, format_expr_preview(fv)))
                            .collect();
                        let meta = if preview_fields.is_empty() {
                            Some(format!("{} kaydı", kind.text))
                        } else {
                            Some(preview_fields.join(" · "))
                        };
                        out.push(WorkspaceSymbolOut {
                            name: id.text.clone(),
                            qualified: q.clone(),
                            kind: "record".to_owned(),
                            detail: format!("new {q}{like_part}"),
                            doc: extract_leading_doc(&src_lines, span.line as usize),
                            meta,
                            file: rel.clone(),
                            line: line as u32,
                            column: col as u32,
                        });
                    }
                    uw_core::ast::Item::Override { target, disable, span, .. } => {
                        let (line, col) = uw_core::error::line_col(&src, target.span.start.min(src.len()));
                        let dotted: String = target
                            .parts
                            .iter()
                            .map(|p| p.text.as_str())
                            .collect::<Vec<_>>()
                            .join(".");
                        let suffix = if *disable { " when false" } else { "" };
                        out.push(WorkspaceSymbolOut {
                            name: dotted.clone(),
                            qualified: dotted.clone(),
                            kind: "override".to_owned(),
                            detail: format!("override {dotted}{suffix}"),
                            doc: extract_leading_doc(&src_lines, span.line as usize),
                            meta: Some(if *disable {
                                "Native hedefi kapatıldı".to_owned()
                            } else {
                                "Native hedefi ezildi / sarmalandı".to_owned()
                            }),
                            file: rel.clone(),
                            line: line as u32,
                            column: col as u32,
                        });
                    }
                    uw_core::ast::Item::Menu { name, fields, options, span, .. } => {
                        let (line, col) = uw_core::error::line_col(&src, name.span.start.min(src.len()));
                        let mut parts: Vec<String> = vec![format!("{} seçenek", options.len())];
                        for (fk, fv) in fields {
                            if fk.text == "mesh_name" || fk.text == "text" {
                                parts.push(format!("{} = {}", fk.text, format_expr_preview(fv)));
                            }
                        }
                        out.push(WorkspaceSymbolOut {
                            name: name.text.clone(),
                            qualified: format!("menu.{}", name.text),
                            kind: "menu".to_owned(),
                            detail: format!("menu {}", name.text),
                            doc: extract_leading_doc(&src_lines, span.line as usize),
                            meta: Some(parts.join(" · ")),
                            file: rel.clone(),
                            line: line as u32,
                            column: col as u32,
                        });
                    }
                    uw_core::ast::Item::Screen { name, fields, handlers, span } => {
                        let (line, col) = uw_core::error::line_col(&src, name.span.start.min(src.len()));
                        let mut parts: Vec<String> = vec![format!("{} olay işleyici", handlers.len())];
                        for (fk, fv) in fields {
                            if fk.text == "background_mesh" {
                                parts.push(format!("arka plan: {}", format_expr_preview(fv)));
                            }
                        }
                        out.push(WorkspaceSymbolOut {
                            name: name.text.clone(),
                            qualified: format!("screen.{}", name.text),
                            kind: "screen".to_owned(),
                            detail: format!("screen {}", name.text),
                            doc: extract_leading_doc(&src_lines, span.line as usize),
                            meta: Some(parts.join(" · ")),
                            file: rel.clone(),
                            line: line as u32,
                            column: col as u32,
                        });
                    }
                    _ => {}
                }
            }
        } else {
            // Lightweight fallback for files currently being edited with partial syntax.
            for (idx, line_text) in src.lines().enumerate() {
                let trimmed = line_text.trim_start();
                let (kind, rest) = if let Some(r) = trimmed.strip_prefix("inline fn ") {
                    ("fn", r)
                } else if let Some(r) = trimmed.strip_prefix("fn ") {
                    ("fn", r)
                } else if let Some(r) = trimmed.strip_prefix("const ") {
                    ("const", r)
                } else if let Some(r) = trimmed.strip_prefix("var ") {
                    ("var", r)
                } else if let Some(r) = trimmed.strip_prefix("class ") {
                    ("class", r)
                } else if let Some(r) = trimmed.strip_prefix("event ") {
                    ("event", r)
                } else {
                    continue;
                };
                let tok: String = rest
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect();
                if tok.is_empty() {
                    continue;
                }
                out.push(WorkspaceSymbolOut {
                    name: tok.clone(),
                    qualified: format!("{stem}.{tok}"),
                    kind: kind.to_owned(),
                    detail: format!("{kind} {tok}"),
                    doc: extract_leading_doc(&src_lines, idx + 1),
                    meta: None,
                    file: rel.clone(),
                    line: (idx + 1) as u32,
                    column: 1,
                });
            }
        }
    }
    Ok(out)
}

#[tauri::command]
pub(crate) async fn workspace_symbols(
    root: String,
) -> Result<Vec<crate::dto::WorkspaceSymbolOut>, String> {
    tauri::async_runtime::spawn_blocking(move || workspace_symbols_inner(Path::new(&root)))
        .await
        .map_err(|e| format!("sembol taraması başarısız: {e}"))?
}

/// Lists entries of a Warband Atlas table (`factions`, `map_icons`, `menus`, `scenes`,
/// `meshes`, `mission_templates`, `parties`, or `brf_meshes`) combining project-defined
/// `.uw` declarations first and Native Atlas records second. Used by Studio SearchSelect pickers.
pub(crate) fn atlas_table_entries_inner(
    root: Option<&Path>,
    table: &str,
) -> Result<Vec<crate::dto::AtlasTableEntryOut>, String> {
    use crate::dto::AtlasTableEntryOut;
    use std::collections::BTreeSet;

    let mut out: Vec<AtlasTableEntryOut> = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();

    if table == "brf_meshes" {
        if let Some(ws) = root {
            let res_dir = ws.join("Resource");
            if res_dir.is_dir() {
                if let Ok(entries) = std::fs::read_dir(&res_dir) {
                    let mut brf_files: Vec<PathBuf> = entries
                        .flatten()
                        .map(|e| e.path())
                        .filter(|p| {
                            p.extension()
                                .and_then(|e| e.to_str())
                                .is_some_and(|e| e.eq_ignore_ascii_case("brf"))
                        })
                        .collect();
                    brf_files.sort();
                    for brf in brf_files.into_iter().take(64) {
                        let fname = brf
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or("resource.brf")
                            .to_owned();
                        if let Ok((parsed, _)) = crate::brf::parse_brf_file(&brf.to_string_lossy()) {
                            for m in parsed.meshes {
                                if seen.insert(m.name.clone()) {
                                    out.push(AtlasTableEntryOut {
                                        id: m.name.clone(),
                                        label: m.name,
                                        source: "brf".to_owned(),
                                        detail: Some(fname.clone()),
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }
        // Also append Native map_icons mesh names as ready-to-use Warband built-in 3D meshes.
        let base = root.map(Path::to_path_buf).unwrap_or_else(staging_atlas_cwd);
        if let Ok((atlas, _)) = cached_atlas_and_viewer(&base) {
            if let Some(tbl) = atlas.tables.get("map_icons") {
                for entry in &tbl.entries {
                    if let Some(fields) = studio_value_list(&entry.value) {
                        if let Some(mesh_name) = fields.get(2).and_then(serde_json::Value::as_str) {
                            if !mesh_name.is_empty() && mesh_name != "0" && seen.insert(mesh_name.to_owned()) {
                                out.push(AtlasTableEntryOut {
                                    id: mesh_name.to_owned(),
                                    label: mesh_name.to_owned(),
                                    source: "native".to_owned(),
                                    detail: entry.name.clone(),
                                });
                            }
                        }
                    }
                }
            }
        }
        return Ok(out);
    }

    let singular = match table {
        "factions" => "faction",
        "map_icons" => "map_icon",
        "menus" => "menu",
        "scenes" => "scene",
        "meshes" => "mesh",
        "mission_templates" => "mission_template",
        "parties" => "party",
        other => other,
    };

    // 1. Project-defined records / menus first (so modder's own creations appear at top).
    if let Some(ws) = root {
        if let Ok(syms) = workspace_symbols_inner(ws) {
            for s in syms {
                let matches = (table == "menus" && s.kind == "menu")
                    || (s.kind == "record" && s.qualified.starts_with(&format!("{singular}.")));
                if matches && seen.insert(s.name.clone()) {
                    out.push(AtlasTableEntryOut {
                        id: s.name.clone(),
                        label: s.name,
                        source: "project".to_owned(),
                        detail: Some(format!("{}:{}", s.file, s.line)),
                    });
                }
            }
        }
    }

    // 2. Native Atlas records.
    let base = root.map(Path::to_path_buf).unwrap_or_else(staging_atlas_cwd);
    if let Ok((atlas, _)) = cached_atlas_and_viewer(&base) {
        if let Some(tbl) = atlas.tables.get(table) {
            for entry in &tbl.entries {
                let Some(name) = entry.name.as_deref() else { continue };
                if name.is_empty() || !seen.insert(name.to_owned()) {
                    continue;
                }
                let fields = studio_value_list(&entry.value);
                let display = match table {
                    "factions" | "parties" => fields
                        .and_then(|f| f.get(1))
                        .and_then(serde_json::Value::as_str)
                        .filter(|s| !s.is_empty() && !s.starts_with("{!}"))
                        .map(|s| format!("{s} ({name})")),
                    "map_icons" => fields
                        .and_then(|f| f.get(2))
                        .and_then(serde_json::Value::as_str)
                        .filter(|s| !s.is_empty())
                        .map(|mesh| format!("{name} · {mesh}")),
                    "menus" => fields
                        .and_then(|f| f.get(2))
                        .and_then(serde_json::Value::as_str)
                        .filter(|s| !s.is_empty() && !s.starts_with("{!}"))
                        .map(|txt| {
                            let clipped: String = txt.chars().take(34).collect();
                            format!("{name} — {clipped}")
                        }),
                    _ => None,
                };
                out.push(AtlasTableEntryOut {
                    id: name.to_owned(),
                    label: display.unwrap_or_else(|| name.to_owned()),
                    source: "native".to_owned(),
                    detail: entry.id.clone(),
                });
            }
        }
    }

    Ok(out)
}

#[tauri::command]
pub(crate) async fn atlas_table_entries(
    root: Option<String>,
    table: String,
) -> Result<Vec<crate::dto::AtlasTableEntryOut>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let p = root.filter(|s| !s.trim().is_empty()).map(PathBuf::from);
        atlas_table_entries_inner(p.as_deref(), &table)
    })
    .await
    .map_err(|e| format!("atlas tablosu okunamadı: {e}"))?
}

// ---------------------------------------------------------------------------
// In-process Native Code Inspector (`uw view`) & 1-Click `override` Scaffold
// ---------------------------------------------------------------------------

const REG0_CODE: i64 = 72057594037927936;

fn studio_core_op(atlas: &uw_atlas::Atlas, raw: &uw_decomp::RawOp) -> Option<uw_core::Op> {
    let bit = |name: &str| atlas.op(name).map_or(0, |op| op.code);
    let (neg, ton) = (bit("neg"), bit("this_or_next"));
    let op = atlas.op_for_code(raw.code)?;
    let args = raw
        .args
        .iter()
        .map(|arg| match arg {
            uw_decomp::RawArg::Int(n) if (REG0_CODE..REG0_CODE + 64).contains(n) => {
                uw_core::Arg::Reg((n - REG0_CODE) as u8)
            }
            uw_decomp::RawArg::Int(n) => uw_core::Arg::Int(*n),
            uw_decomp::RawArg::Str(s) if s.starts_with(':') => uw_core::Arg::Local(s.clone()),
            uw_decomp::RawArg::Str(s) if s.starts_with('$') => uw_core::Arg::Global(s.clone()),
            uw_decomp::RawArg::Str(s) if s.starts_with('@') => uw_core::Arg::Text(s.clone()),
            uw_decomp::RawArg::Str(s) => uw_core::Arg::Name(s.clone()),
        })
        .collect();
    Some(uw_core::Op {
        name: op.name.clone(),
        args,
        neg: neg != 0 && raw.code & neg != 0,
        this_or_next: ton != 0 && raw.code & ton != 0,
    })
}

fn studio_value_list(value: &serde_json::Value) -> Option<&Vec<serde_json::Value>> {
    value
        .as_array()
        .or_else(|| value.get("list").and_then(serde_json::Value::as_array))
}

fn studio_trigger_label(atlas: &uw_atlas::Atlas, val: &serde_json::Value) -> String {
    let as_whole = |v: &serde_json::Value| -> Option<i64> {
        v.as_i64().or_else(|| {
            v.as_f64()
                .filter(|f| f.is_finite() && (f - f.trunc()).abs() < 1e-6)
                .map(|f| f as i64)
        })
    };
    if let Some(code) = as_whole(val) {
        if code < 0 {
            if let Some(c) = atlas.constants.iter().find(|c| {
                c.name.starts_with("ti_") && as_whole(&c.value) == Some(code)
            }) {
                return c.name.clone();
            }
        }
        return code.to_string();
    }
    if let Some(f) = val.as_f64() {
        return format!("{f}");
    }
    val.to_string()
}

fn studio_render_ops(
    atlas: &uw_atlas::Atlas,
    viewer: &uw_core::view::Viewer,
    raw_ops: &[uw_decomp::RawOp],
    indent: &str,
    written_total: &mut usize,
    op_total: &mut usize,
) -> String {
    let core_ops: Vec<uw_core::Op> = raw_ops
        .iter()
        .map(|raw| {
            studio_core_op(atlas, raw).unwrap_or_else(|| uw_core::Op {
                name: format!("unknown_op_{}", raw.code),
                args: Vec::new(),
                neg: false,
                this_or_next: false,
            })
        })
        .collect();
    let bm = viewer.block_measure(atlas, &core_ops);
    *written_total += bm.written;
    *op_total += bm.total;
    let mut out = String::new();
    for line in viewer.block(atlas, &core_ops) {
        let pad = "  ".repeat(line.depth);
        out.push_str(&format!("{indent}{pad}{}\n", line.text));
    }
    out
}

pub(crate) fn cached_atlas_and_viewer(
    root: &Path,
) -> Result<(&'static uw_atlas::Atlas, &'static std::sync::Mutex<uw_core::view::Viewer>), String> {
    static VIEWER: std::sync::OnceLock<std::sync::Mutex<uw_core::view::Viewer>> =
        std::sync::OnceLock::new();
    static ATLAS: std::sync::OnceLock<Result<uw_atlas::Atlas, String>> = std::sync::OnceLock::new();
    let viewer = VIEWER.get_or_init(|| std::sync::Mutex::new(uw_core::view::Viewer::new()));
    let atlas_res = ATLAS.get_or_init(|| {
        let path = crate::table_records::find_atlas(root)
            .or_else(|| crate::table_records::find_atlas(&staging_atlas_cwd()))
            .ok_or_else(|| "Native atlas.json bulunamadı (önce `uw build` veya kurulum yapın)".to_owned())?;
        uw_atlas::Atlas::from_path(&path).map_err(|e| format!("{}: {e}", path.display()))
    });
    match atlas_res {
        Ok(atlas) => Ok((atlas, viewer)),
        Err(e) => Err(e.clone()),
    }
}

pub(crate) fn view_native_record_in_atlas(
    atlas: &uw_atlas::Atlas,
    viewer: &uw_core::view::Viewer,
    target: &str,
) -> Result<crate::dto::NativeViewOut, String> {
    let target = target.trim();
    let Some((kind_raw, raw_name)) = target.split_once('.') else {
        return Err(format!("geçersiz hedef '{target}' (`script.<ad>`, `menu.<ad>`, `presentation.<ad>` vb. beklenir)"));
    };
    let table_name = match kind_raw {
        "script" | "scripts" => "scripts",
        "menu" | "menus" => "menus",
        "presentation" | "presentations" => "presentations",
        "mission_template" | "mission_templates" => "mission_templates",
        "scene_prop" | "scene_props" => "scene_props",
        "item" | "items" => "items",
        "tableau_material" | "tableau_materials" => "tableau_materials",
        "dialog" | "dialogs" => "dialogs",
        "simple_trigger" | "simple_triggers" => "simple_triggers",
        "trigger" | "triggers" => "triggers",
        other => other,
    };

    let mut out = String::new();
    let mut written_ops = 0usize;
    let mut total_ops = 0usize;

    if table_name == "dialogs" {
        let table = atlas
            .tables
            .get("dialogs")
            .ok_or_else(|| "atlasta `dialogs` tablosu yok".to_owned())?;
        let lines: Vec<&Vec<serde_json::Value>> = table
            .entries
            .iter()
            .filter_map(|e| studio_value_list(&e.value))
            .filter(|f| f.get(1).and_then(serde_json::Value::as_str) == Some(raw_name))
            .collect();
        if lines.is_empty() {
            return Err(format!("Native diyalog durumu bulunamadı: '{raw_name}'"));
        }
        out.push_str(&format!("// dialog.{raw_name} ({} satır)\n", lines.len()));
        for (idx, fields) in lines.iter().enumerate() {
            let text = fields.get(3).and_then(serde_json::Value::as_str).unwrap_or("");
            let next = fields.get(4).and_then(serde_json::Value::as_str).unwrap_or("");
            out.push_str(&format!("dialog.{raw_name}[{idx}] -> {next}\n  text: {text:?}\n"));
            if let Some(cond) = fields.get(2).and_then(uw_decomp::parse_ops) {
                if !cond.is_empty() {
                    out.push_str("  when:\n");
                    out.push_str(&studio_render_ops(atlas, viewer, &cond, "    ", &mut written_ops, &mut total_ops));
                }
            }
            if let Some(body) = fields.get(5).and_then(uw_decomp::parse_ops) {
                if !body.is_empty() {
                    out.push_str("  body:\n");
                    out.push_str(&studio_render_ops(atlas, viewer, &body, "    ", &mut written_ops, &mut total_ops));
                }
            }
        }
        return Ok(crate::dto::NativeViewOut {
            target: format!("dialog.{raw_name}"),
            code: out,
            written_ops,
            total_ops,
        });
    }

    let table = atlas
        .tables
        .get(table_name)
        .ok_or_else(|| format!("atlasta `{table_name}` tablosu yok"))?;
    let entry = if table_name == "simple_triggers" || table_name == "triggers" {
        let idx = raw_name
            .parse::<usize>()
            .map_err(|_| format!("geçersiz indeks '{raw_name}'"))?;
        table
            .entries
            .get(idx)
            .ok_or_else(|| format!("{table_name}[{idx}] bulunamadı"))?
    } else {
        table
            .entries
            .iter()
            .find(|e| {
                e.name.as_deref() == Some(raw_name)
                    || e.id.as_deref() == Some(raw_name)
                    || e.name
                        .as_deref()
                        .is_some_and(|n| n.eq_ignore_ascii_case(raw_name))
            })
            .ok_or_else(|| format!("Native `{table_name}` kaydı bulunamadı: '{raw_name}'"))?
    };
    let fields = studio_value_list(&entry.value)
        .ok_or_else(|| format!("'{target}' kayıt verisi okunamadı"))?;
    let resolved = entry.name.as_deref().unwrap_or(raw_name);

    match table_name {
        "scripts" => {
            out.push_str(&format!("script.{resolved} {{\n"));
            if let Some(ops) = fields.get(1).and_then(uw_decomp::parse_ops) {
                out.push_str(&studio_render_ops(atlas, viewer, &ops, "  ", &mut written_ops, &mut total_ops));
            }
            out.push_str("}\n");
        }
        "menus" => {
            let text = fields.get(2).and_then(serde_json::Value::as_str).unwrap_or("");
            out.push_str(&format!("menu.{resolved} {{\n  text = {text:?}\n"));
            if let Some(enter) = fields.get(4).and_then(uw_decomp::parse_ops) {
                if !enter.is_empty() {
                    out.push_str("  on enter {\n");
                    out.push_str(&studio_render_ops(atlas, viewer, &enter, "    ", &mut written_ops, &mut total_ops));
                    out.push_str("  }\n");
                }
            }
            if let Some(opts) = fields.get(5).and_then(studio_value_list) {
                for opt in opts {
                    let Some(parts) = studio_value_list(opt) else { continue };
                    let oid = parts.first().and_then(serde_json::Value::as_str).unwrap_or("?");
                    let otext = parts.get(2).and_then(serde_json::Value::as_str).unwrap_or("");
                    out.push_str(&format!("\n  option {oid} {otext:?} {{\n"));
                    if let Some(cond) = parts.get(1).and_then(uw_decomp::parse_ops) {
                        if !cond.is_empty() {
                            out.push_str("    // when:\n");
                            out.push_str(&studio_render_ops(atlas, viewer, &cond, "    ", &mut written_ops, &mut total_ops));
                        }
                    }
                    if let Some(body) = parts.get(3).and_then(uw_decomp::parse_ops) {
                        if !body.is_empty() {
                            out.push_str("    // body:\n");
                            out.push_str(&studio_render_ops(atlas, viewer, &body, "    ", &mut written_ops, &mut total_ops));
                        }
                    }
                    out.push_str("  }\n");
                }
            }
            out.push_str("}\n");
        }
        "presentations" | "scene_props" | "items" => {
            let trig_idx = match table_name {
                "presentations" => 3,
                "scene_props" => 4,
                _ => 8,
            };
            out.push_str(&format!("{kind_raw}.{resolved} {{\n"));
            if let Some(trigs) = fields.get(trig_idx).and_then(studio_value_list) {
                for (i, trig) in trigs.iter().enumerate() {
                    let Some(parts) = studio_value_list(trig) else { continue };
                    let head = parts.first().map(|v| studio_trigger_label(atlas, v)).unwrap_or_else(|| format!("#{i}"));
                    out.push_str(&format!("  // trigger[{i}] ({head})\n"));
                    if let Some(body) = parts.get(1).and_then(uw_decomp::parse_ops) {
                        out.push_str(&studio_render_ops(atlas, viewer, &body, "  ", &mut written_ops, &mut total_ops));
                    }
                }
            }
            out.push_str("}\n");
        }
        "mission_templates" => {
            out.push_str(&format!("mission_template.{resolved} {{\n"));
            if let Some(trigs) = fields.get(5).and_then(studio_value_list) {
                for (i, trig) in trigs.iter().enumerate() {
                    let Some(parts) = studio_value_list(trig) else { continue };
                    let head = parts.first().map(|v| studio_trigger_label(atlas, v)).unwrap_or_else(|| format!("#{i}"));
                    out.push_str(&format!("  // trigger[{i}] ({head})\n"));
                    if let Some(cond) = parts.get(3).and_then(uw_decomp::parse_ops) {
                        if !cond.is_empty() {
                            out.push_str("  // when:\n");
                            out.push_str(&studio_render_ops(atlas, viewer, &cond, "    ", &mut written_ops, &mut total_ops));
                        }
                    }
                    if let Some(body) = parts.get(4).and_then(uw_decomp::parse_ops) {
                        if !body.is_empty() {
                            out.push_str("  // body:\n");
                            out.push_str(&studio_render_ops(atlas, viewer, &body, "    ", &mut written_ops, &mut total_ops));
                        }
                    }
                }
            }
            out.push_str("}\n");
        }
        "tableau_materials" => {
            out.push_str(&format!("tableau_material.{resolved} {{\n"));
            if let Some(ops) = fields.get(9).and_then(uw_decomp::parse_ops) {
                out.push_str(&studio_render_ops(atlas, viewer, &ops, "  ", &mut written_ops, &mut total_ops));
            }
            out.push_str("}\n");
        }
        "simple_triggers" => {
            let interval = fields.first().map(|v| studio_trigger_label(atlas, v)).unwrap_or_else(|| "?".into());
            out.push_str(&format!("// simple_trigger.{raw_name} (interval={interval})\n"));
            if let Some(ops) = fields.get(1).and_then(uw_decomp::parse_ops) {
                out.push_str(&studio_render_ops(atlas, viewer, &ops, "", &mut written_ops, &mut total_ops));
            }
        }
        "triggers" => {
            let check = fields.first().map(|v| studio_trigger_label(atlas, v)).unwrap_or_else(|| "?".into());
            out.push_str(&format!("// trigger.{raw_name} (check={check})\n"));
            if let Some(cond) = fields.get(3).and_then(uw_decomp::parse_ops) {
                if !cond.is_empty() {
                    out.push_str("// when:\n");
                    out.push_str(&studio_render_ops(atlas, viewer, &cond, "  ", &mut written_ops, &mut total_ops));
                }
            }
            if let Some(body) = fields.get(4).and_then(uw_decomp::parse_ops) {
                if !body.is_empty() {
                    out.push_str("// body:\n");
                    out.push_str(&studio_render_ops(atlas, viewer, &body, "  ", &mut written_ops, &mut total_ops));
                }
            }
        }
        _ => {
            // Non-executable data record: print readable JSON summary.
            out.push_str(&format!("// {kind_raw}.{resolved} (Native veri kaydı)\n"));
            out.push_str(
                &serde_json::to_string_pretty(&entry.value)
                    .unwrap_or_else(|_| entry.value.to_string()),
            );
            out.push('\n');
        }
    }

    Ok(crate::dto::NativeViewOut {
        target: target.to_owned(),
        code: out,
        written_ops,
        total_ops,
    })
}

#[tauri::command]
pub(crate) async fn view_native_record(
    root: Option<String>,
    target: String,
) -> Result<crate::dto::NativeViewOut, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let base = root
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(staging_atlas_cwd);
        let (atlas, viewer_mu) = cached_atlas_and_viewer(&base)?;
        let viewer = viewer_mu
            .lock()
            .map_err(|_| "Native görüntüleyici kilidi alınamadı".to_owned())?;
        view_native_record_in_atlas(atlas, &viewer, &target)
    })
    .await
    .map_err(|e| format!("Native kod görüntüleme başarısız: {e}"))?
}

fn is_valid_uw_ident(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

pub(crate) fn scaffold_native_override_inner(
    root: &Path,
    target: &str,
    mode: &str,
) -> Result<crate::dto::ScaffoldOverrideOut, String> {
    let target = target.trim();
    let Some((kind_raw, id)) = target.split_once('.') else {
        return Err(format!("geçersiz hedef '{target}' (`script.<ad>` veya `menu.<ad>` beklenir)"));
    };
    let kind = match kind_raw {
        "script" | "scripts" => "script",
        "menu" | "menus" => "menu",
        "troop" | "troops" => "troop",
        "item" | "items" => "item",
        "party" | "parties" => "party",
        "faction" | "factions" => "faction",
        "scene" | "scenes" => "scene",
        "scene_prop" | "scene_props" => "scene_prop",
        "presentation" | "presentations" => "presentation",
        "mission_template" | "mission_templates" => "mission_template",
        other => return Err(format!("override için desteklenmeyen tür: '{other}'")),
    };
    if !is_valid_uw_ident(id) {
        return Err(format!("geçersiz kimlik '{id}'"));
    }
    let normalized = format!("{kind}.{id}");

    let rel = crate::map_zones::resolve_generated_uw_path(root, "overrides.uw");
    let dest = root.join(&rel);
    ensure_write_allowed(&dest.to_string_lossy())?;
    let existing = std::fs::read_to_string(&dest).unwrap_or_default();

    // Check if this exact override header already exists in the resolved overrides.uw.
    let needle = format!("override {normalized}");
    for (idx, line) in existing.lines().enumerate() {
        let trimmed = line.trim_start();
        if let Some(after) = trimmed.strip_prefix(&needle) {
            if after.is_empty()
                || after.starts_with(' ')
                || after.starts_with('{')
                || after.starts_with('(')
            {
                return Ok(crate::dto::ScaffoldOverrideOut {
                    path: rel.to_owned(),
                    line: (idx + 1) as u32,
                    target: normalized,
                    already_existed: true,
                });
            }
        }
    }

    let snippet = match (mode, kind) {
        ("disable", "script" | "menu") => format!("override {normalized} when false\n"),
        ("disable", _) => {
            return Err(format!(
                "`when false` ile kapatma yalnızca `script` ve `menu` hedeflerinde kullanılır ('{kind}' değil)"
            ));
        }
        ("wrap", "script" | "menu") => format!(
            "override {normalized} {{\n    // Native gövdesinden önce\n    native()\n    // Native gövdesinden sonra\n}}\n"
        ),
        ("replace", "script" | "menu") => format!(
            "override {normalized} {{\n    // Özel gövde\n}}\n"
        ),
        ("wrap" | "replace", _) => format!(
            "override {normalized} {{\n    // Değiştirmek istediğiniz alanları buraya yazın\n}}\n"
        ),
        (other, _) => return Err(format!("geçersiz override kipi: '{other}'")),
    };

    let mut candidate = existing.clone();
    if candidate.is_empty() {
        candidate.push_str("// Native ezme (override) blokları — UW Studio tarafından eklendi.\n\n");
    } else if !candidate.ends_with("\n\n") {
        if !candidate.ends_with('\n') {
            candidate.push('\n');
        }
        candidate.push('\n');
    }
    let start_line = (candidate.lines().count() + 1) as u32;
    candidate.push_str(&snippet);

    // Validate full candidate file with core parser before touching disk.
    uw_core::parse("overrides", &rel, &candidate).map_err(|errs| {
        let first = errs
            .first()
            .map(|e| e.message.clone())
            .unwrap_or_else(|| "sözdizimi hatası".to_owned());
        format!("üretilen override dosyası ayrıştırılamadı: {first}")
    })?;

    write_file_atomically(&dest, candidate.as_bytes())?;
    Ok(crate::dto::ScaffoldOverrideOut {
        path: rel,
        line: start_line,
        target: normalized,
        already_existed: false,
    })
}

#[tauri::command]
pub(crate) async fn scaffold_native_override(
    root: String,
    target: String,
    mode: String,
) -> Result<crate::dto::ScaffoldOverrideOut, String> {
    tauri::async_runtime::spawn_blocking(move || {
        scaffold_native_override_inner(Path::new(&root), &target, &mode)
    })
    .await
    .map_err(|e| format!("override taslağı yazılamadı: {e}"))?
}

#[cfg(test)]
mod workspace_symbols_tests {
    use super::{scaffold_native_override_inner, view_native_record_in_atlas, workspace_symbols_inner};

    #[test]
    fn extracts_functions_consts_records_and_classes() {
        let base = std::env::temp_dir().join(format!(
            "uw_studio_ws_syms_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("features")).unwrap();
        std::fs::write(
            base.join("main.uw"),
            "const TAX = 10\nvar gold_pool = 0\nfn start_mod() {\n  gold_pool += TAX\n}\n",
        )
        .unwrap();
        std::fs::write(
            base.join("features").join("caravan.uw"),
            "class Caravan max 8 {\n  gold = 0\n}\nnew party.guild_caravan like town_1 {\n  name = \"Lonca\"\n}\n",
        )
        .unwrap();

        let syms = workspace_symbols_inner(&base).expect("symbols");
        assert!(syms.iter().any(|s| s.name == "TAX" && s.kind == "const" && s.file == "main.uw"));
        assert!(syms.iter().any(|s| s.name == "start_mod" && s.kind == "fn" && s.line == 3));
        assert!(syms.iter().any(|s| s.name == "Caravan" && s.kind == "class"));
        assert!(syms.iter().any(|s| s.qualified == "party.guild_caravan" && s.kind == "record"));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn view_native_and_scaffold_override_are_parseable_and_idempotent() {
        let json = r#"{
            "schema": 1,
            "ops": [
                {"name": "assign", "code": 2133, "line": null, "signature": "", "lhs": true, "can_fail": false, "global_lhs": true}
            ],
            "hooks": [],
            "ranges": [],
            "constants": [],
            "globals": ["g_x"],
            "tables": {
                "scripts": {
                    "module": "module_scripts",
                    "var": "scripts",
                    "entries": [
                        {"index": 0, "name": "game_start", "id": "script_game_start", "value": ["game_start", [[2133, "$g_x", 42]]]}
                    ]
                }
            }
        }"#;
        let atlas = uw_atlas::Atlas::from_str(json).expect("atlas");
        let viewer = uw_core::view::Viewer::new();
        let viewed = view_native_record_in_atlas(&atlas, &viewer, "script.game_start").expect("view");
        assert!(viewed.code.contains("global.g_x = 42"), "got: {}", viewed.code);
        assert_eq!(viewed.written_ops, 1);
        assert_eq!(viewed.total_ops, 1);

        let base = std::env::temp_dir().join(format!(
            "uw_studio_scaffold_ov_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();

        let first = scaffold_native_override_inner(&base, "script.game_start", "wrap").expect("wrap");
        assert!(!first.already_existed);
        assert_eq!(first.path, "overrides.uw");
        assert!(!base.join("features").exists(), "must not create a features/ folder");

        // Second call is idempotent and points to the existing line.
        let again = scaffold_native_override_inner(&base, "script.game_start", "wrap").expect("idempotent");
        assert!(again.already_existed);
        assert_eq!(again.line, first.line);

        // Disable mode works on menus, rejects non-script/menu.
        let dis = scaffold_native_override_inner(&base, "menu.camp", "disable").expect("disable menu");
        assert!(!dis.already_existed);
        assert!(scaffold_native_override_inner(&base, "troop.player", "disable").is_err());

        // Resulting file parses cleanly.
        let text = std::fs::read_to_string(base.join("overrides.uw")).unwrap();
        uw_core::parse("overrides", "overrides.uw", &text).expect("valid UW");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn scaffold_override_reuses_existing_file_and_features_folder() {
        // Existing file anywhere in the project wins over features/.
        let base = std::env::temp_dir().join(format!(
            "uw_studio_scaffold_ov_existing_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("features")).unwrap();
        std::fs::create_dir_all(base.join("sistemler")).unwrap();
        std::fs::write(
            base.join("sistemler").join("overrides.uw"),
            "// mevcut ezmeler\n",
        )
        .unwrap();

        let reused = scaffold_native_override_inner(&base, "script.game_start", "wrap")
            .expect("existing override file");
        assert_eq!(reused.path, "sistemler/overrides.uw");
        let text = std::fs::read_to_string(base.join("sistemler").join("overrides.uw")).unwrap();
        assert!(text.contains("override script.game_start"), "{text}");
        assert!(!base.join("features").join("overrides.uw").exists());
        let _ = std::fs::remove_dir_all(&base);

        // With no existing file, a present features/ folder is used.
        let base = std::env::temp_dir().join(format!(
            "uw_studio_scaffold_ov_features_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("features")).unwrap();
        let feat = scaffold_native_override_inner(&base, "script.game_start", "wrap")
            .expect("features folder");
        assert_eq!(feat.path, "features/overrides.uw");
        assert!(base.join("features").join("overrides.uw").is_file());
        let _ = std::fs::remove_dir_all(&base);
    }
}

