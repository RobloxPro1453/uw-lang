//! UW Studio Tauri backend — command implementations.
//! Part of the split of the former single-file lib.rs (2026-12-10, lane T9);
//! see `lib.rs` (entry) and `yeniduzen-tasari/07-backend-cekirdek.md`.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::io::Cursor;
use image::{DynamicImage, ImageFormat, RgbaImage};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;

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


/// Read an image file as a `data:` URL for direct <img> use (avoids needing
/// the Tauri asset protocol for arbitrary user paths).
#[tauri::command]
pub(crate) async fn read_image_data_url(path: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || read_image_data_url_inner(path))
        .await
        .map_err(|e| format!("read task panicked: {e}"))?
}

pub(crate) fn read_image_data_url_inner(path: String) -> Result<String, String> {
    let mime = match Path::new(&path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        other => return Err(format!("desteklenmeyen görsel biçimi: .{other}")),
    };
    let meta = std::fs::metadata(&path).map_err(|e| format!("dosya okunamadı ({path}): {e}"))?;
    if meta.len() > 25 * 1024 * 1024 {
        return Err("görsel 25 MB üzerinde — önizleme için çok büyük".to_string());
    }
    let bytes = read_file_bounded(&path, 25 * 1024 * 1024)?;
    Ok(format!("data:{mime};base64,{}", base64_encode(&bytes)))
}

/// Read at most `limit + 1` bytes from `path` (metadata pre-check by the
/// caller stays the fast path; this bounds the read itself so a file that
/// grows after the check cannot exhaust memory).
pub(crate) fn read_file_bounded(path: &str, limit: u64) -> Result<Vec<u8>, String> {
    use std::io::Read as _;
    let display_path = path.to_string();
    let file = std::fs::File::open(path).map_err(|e| format!("dosya okunamadı ({display_path}): {e}"))?;
    let mut bytes = Vec::new();
    file.take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("dosya okunamadı ({display_path}): {e}"))?;
    if bytes.len() as u64 > limit {
        return Err("görsel 25 MB üzerinde — önizleme için çok büyük".to_string());
    }
    Ok(bytes)
}

// ---------------------------------------------------------------------------
// Image editor: decode any image to a PNG data URL, write PNG / DDS (BC1)
// ---------------------------------------------------------------------------

const MAX_IMAGE_BYTES: u64 = 25 * 1024 * 1024;

/// Decode image bytes (PNG/JPG/BMP/TGA/DDS-DXT1/DXT3/DXT5) via the `image`
/// crate. The crate's DDS decoder has no uncompressed-DDS support, so those
/// fall back to `decode_uncompressed_dds` below.
pub(crate) fn decode_image_bytes(bytes: &[u8]) -> Result<DynamicImage, String> {
    match image::load_from_memory(bytes) {
        Ok(img) => Ok(img),
        Err(e) => {
            if bytes.starts_with(b"DDS ") {
                decode_uncompressed_dds(bytes).map_err(|fe| format!("{e} ({fe})"))
            } else if let Ok(img) =
                image::load_from_memory_with_format(bytes, image::ImageFormat::Tga)
            {
                // TGA has no magic bytes for the format guesser; try it
                // explicitly before giving up.
                Ok(img)
            } else {
                Err(e.to_string())
            }
        }
    }
}

/// Decode any image file (incl. .dds/.tga) to a PNG data URL for the editor.
#[tauri::command]
pub(crate) async fn convert_image_to_png_data_url(path: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || convert_image_to_png_data_url_inner(path))
        .await
        .map_err(|e| format!("image task panicked: {e}"))?
}

pub(crate) fn convert_image_to_png_data_url_inner(path: String) -> Result<String, String> {
    let meta =
        std::fs::metadata(&path).map_err(|e| format!("dosya okunamadı ({path}): {e}"))?;
    if meta.len() > MAX_IMAGE_BYTES {
        return Err("görsel 25 MB üzerinde — önizleme için çok büyük".to_string());
    }
    let bytes = read_file_bounded(&path, MAX_IMAGE_BYTES)?;
    let img = decode_image_bytes(&bytes)?;
    let mut cursor = Cursor::new(Vec::new());
    img.write_to(&mut cursor, ImageFormat::Png)
        .map_err(|e| format!("PNG oluşturulamadı: {e}"))?;
    Ok(format!(
        "data:image/png;base64,{}",
        base64_encode(cursor.get_ref())
    ))
}

/// Strip a `data:<mime>;base64,` prefix (if any) and base64-decode.
pub(crate) fn png_bytes_from_data_url(s: &str) -> Result<Vec<u8>, String> {
    use base64::Engine as _;
    let trimmed = s.trim();
    let payload = match trimmed.strip_prefix("data:") {
        Some(rest) => rest.split_once(',').map(|(_, p)| p).unwrap_or(rest),
        None => trimmed,
    }
    .trim();
    base64::engine::general_purpose::STANDARD
        .decode(payload)
        .or_else(|_| {
            // Tolerate missing padding (some canvas encoders omit it).
            let mut padded = payload.to_string();
            while padded.len() % 4 != 0 {
                padded.push('=');
            }
            base64::engine::general_purpose::STANDARD.decode(&padded)
        })
        .map_err(|e| format!("base64 çözülemedi: {e}"))
}


/// Write an edited PNG data URL to disk: as PNG, or encoded to DDS (BC1/DXT1
/// with a full mip chain, classic D3D header like the game's own textures).
#[tauri::command]
pub(crate) async fn write_image_file(path: String, png_data_url: String, format: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || write_image_file_inner(path, png_data_url, format))
        .await
        .map_err(|e| format!("image task panicked: {e}"))?
}

pub(crate) fn write_image_file_inner(path: String, png_data_url: String, format: String) -> Result<(), String> {
    let bytes = png_bytes_from_data_url(&png_data_url)?;
    let out: Vec<u8> = match format.trim().to_ascii_lowercase().as_str() {
        "png" => bytes,
        "dds" => {
            let img = image::load_from_memory_with_format(&bytes, ImageFormat::Png)
                .or_else(|_| image::load_from_memory(&bytes))
                .map_err(|e| format!("PNG çözülemedi: {e}"))?;
            encode_dds_bc1(&img.to_rgba8())
        }
        other => {
            return Err(format!(
                "desteklenmeyen çıktı biçimi: .{other} (\"png\" | \"dds\")"
            ))
        }
    };
    write_bytes_with_parents(&path, &out)
}

// --- DDS (BC1/DXT1) encoding -------------------------------------------------
//
// Hand-rolled on purpose: the `image_dds` crate's encoder pulls
// `intel_tex_2`, whose build links a native static lib that does not exist
// for the x86_64-pc-windows-gnullvm target (`cargo build` fails there even
// though `cargo check` passes). The header layout below mirrors the game's
// own textures exactly (verified against Steam Warband sample .dds files):
// flags 0x81007 (no mips) / 0xA1007 (mip chain), caps 0x1000 / 0x401008,
// dwMipMapCount 0 or the full level count down to 1x1.

pub(crate) fn quantize_565(r: u8, g: u8, b: u8) -> u16 {
    (((r as u16 >> 3) & 0x1F) << 11) | (((g as u16 >> 2) & 0x3F) << 5) | ((b as u16 >> 3) & 0x1F)
}

pub(crate) fn expand_565(c: u16) -> [i32; 3] {
    let r5 = ((c >> 11) & 0x1F) as i32;
    let g6 = ((c >> 5) & 0x3F) as i32;
    let b5 = (c & 0x1F) as i32;
    [r5 * 255 / 31, g6 * 255 / 63, b5 * 255 / 31]
}

pub(crate) fn pixel_luma(p: &[u8; 4]) -> i32 {
    (p[0] as i32 * 54 + p[1] as i32 * 183 + p[2] as i32 * 19) >> 8
}

/// Encode one 4x4 block. Endpoints are the min/max-luma colors quantized to
/// RGB565; each pixel takes the nearest interpolated palette color. When
/// every pixel is transparent (alpha < 128) the block uses BC1's 1-bit-alpha
/// mode (c0 <= c1) with index 3 = transparent.
pub(crate) fn encode_bc1_block(px: &[[u8; 4]; 16]) -> [u8; 8] {
    // Karışık blok (opak + saydam piksel): 1-bit alfa modu seçilir; renk
    // uçları yalnız opak piksellerden alınır (saydamlar ucu bozmasın ya da
    // alfa kenarları silinmesin). Tamamen saydam blok eskisi gibi.
    let transparent = px.iter().any(|p| p[3] < 128);
    let mut min_i = 0usize;
    let mut max_i = 0usize;
    let (mut min_l, mut max_l) = (i32::MAX, i32::MIN);
    for (i, p) in px.iter().enumerate() {
        if transparent && p[3] < 128 {
            continue;
        }
        let l = pixel_luma(p);
        if l < min_l {
            min_l = l;
            min_i = i;
        }
        if l > max_l {
            max_l = l;
            max_i = i;
        }
    }
    let mut c0 = quantize_565(px[max_i][0], px[max_i][1], px[max_i][2]);
    let mut c1 = quantize_565(px[min_i][0], px[min_i][1], px[min_i][2]);
    if transparent {
        if c0 > c1 {
            std::mem::swap(&mut c0, &mut c1);
        }
    } else if c0 < c1 {
        std::mem::swap(&mut c0, &mut c1);
    }

    let a = expand_565(c0);
    let b = expand_565(c1);
    // Palette entries 0..=2 are reachable in both modes; entry 3 is the
    // opaque-mode quarter interpolation, or the transparent slot.
    let mut palette = [[0i32; 3]; 4];
    palette[0] = a;
    palette[1] = b;
    palette[2] = if transparent {
        [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2, (a[2] + b[2]) / 2]
    } else {
        [
            (2 * a[0] + b[0]) / 3,
            (2 * a[1] + b[1]) / 3,
            (2 * a[2] + b[2]) / 3,
        ]
    };
    palette[3] = [
        (a[0] + 2 * b[0]) / 3,
        (a[1] + 2 * b[1]) / 3,
        (a[2] + 2 * b[2]) / 3,
    ];
    let reachable = if transparent { 3 } else { 4 };

    let mut indices: u32 = 0;
    for (i, p) in px.iter().enumerate() {
        let idx = if transparent && p[3] < 128 {
            3u32
        } else {
            let mut best = 0u32;
            let mut best_d = i32::MAX;
            for (c, pal) in palette.iter().take(reachable).enumerate() {
                let d = (p[0] as i32 - pal[0]).pow(2)
                    + (p[1] as i32 - pal[1]).pow(2)
                    + (p[2] as i32 - pal[2]).pow(2);
                if d < best_d {
                    best_d = d;
                    best = c as u32;
                }
            }
            best
        };
        indices |= idx << (2 * i);
    }

    let mut out = [0u8; 8];
    out[0..2].copy_from_slice(&c0.to_le_bytes());
    out[2..4].copy_from_slice(&c1.to_le_bytes());
    out[4..8].copy_from_slice(&indices.to_le_bytes());
    out
}

pub(crate) fn encode_bc1_level(img: &RgbaImage) -> Vec<u8> {
    let (w, h) = (img.width(), img.height());
    let mut out = Vec::with_capacity(
        (w.div_ceil(4) as usize) * (h.div_ceil(4) as usize) * 8,
    );
    for by in 0..h.div_ceil(4) {
        for bx in 0..w.div_ceil(4) {
            let mut px = [[0u8; 4]; 16];
            for y in 0..4u32 {
                for x in 0..4u32 {
                    // Edge pixels replicate into partial edge blocks.
                    let sx = (bx * 4 + x).min(w - 1);
                    let sy = (by * 4 + y).min(h - 1);
                    px[(y * 4 + x) as usize] = img.get_pixel(sx, sy).0;
                }
            }
            out.extend_from_slice(&encode_bc1_block(&px));
        }
    }
    out
}

/// Encode an RGBA image as a classic (D3D9-style) DXT1 DDS file with a full
/// mip chain down to 1x1 (or a single level for a 1x1 input).
pub(crate) fn encode_dds_bc1(img: &RgbaImage) -> Vec<u8> {
    // Mip chain by successive 2x downscaling (floor-halving per axis —
    // DDS readers derive level sizes by halving, ceiling would shift blocks).
    let mut levels: Vec<RgbaImage> = vec![img.clone()];
    loop {
        let cur = levels.last().expect("level 0 exists");
        let (w, h) = (cur.width(), cur.height());
        if w == 1 && h == 1 {
            break;
        }
        let nw = (w / 2).max(1);
        let nh = (h / 2).max(1);
        levels.push(image::imageops::resize(
            cur,
            nw,
            nh,
            image::imageops::FilterType::Triangle,
        ));
    }
    let encoded: Vec<Vec<u8>> = levels.iter().map(encode_bc1_level).collect();
    let has_mips = encoded.len() > 1;

    let mut out = Vec::with_capacity(128 + encoded.iter().map(Vec::len).sum::<usize>());
    out.extend_from_slice(b"DDS ");
    let push32 = |out: &mut Vec<u8>, v: u32| out.extend_from_slice(&v.to_le_bytes());
    push32(&mut out, 124); // dwSize
    push32(&mut out, if has_mips { 0x000A_1007 } else { 0x0008_1007 }); // dwFlags
    push32(&mut out, img.height());
    push32(&mut out, img.width());
    push32(&mut out, encoded[0].len() as u32); // dwPitchOrLinearSize (top level)
    push32(&mut out, 0); // dwDepth
    push32(&mut out, if has_mips { encoded.len() as u32 } else { 0 }); // dwMipMapCount
    out.extend_from_slice(&[0u8; 44]); // dwReserved1
    push32(&mut out, 32); // pixel format dwSize
    push32(&mut out, 0x4); // pixel format flags: DDPF_FOURCC
    out.extend_from_slice(b"DXT1");
    push32(&mut out, 0); // dwRGBBitCount
    out.extend_from_slice(&[0u8; 16]); // R/G/B/A masks
    push32(&mut out, if has_mips { 0x0040_1008 } else { 0x0000_1000 }); // dwCaps
    out.extend_from_slice(&[0u8; 16]); // dwCaps2, dwCaps3, dwCaps4, dwReserved2
    debug_assert_eq!(out.len(), 128);
    for level in &encoded {
        out.extend_from_slice(level);
    }
    out
}

// --- Uncompressed DDS decoding (fallback; the `image` crate is DXT-only) ----

pub(crate) fn dds_channel(px: u32, mask: u32) -> u8 {
    if mask == 0 {
        return 255;
    }
    let shift = mask.trailing_zeros();
    let bits = mask.count_ones();
    if bits >= 32 {
        // A corrupt/clamped mask with all bits set would overflow the
        // (1 << bits) computation below; the channel is the raw byte.
        return (px & mask) as u8;
    }
    let max = (1u32 << bits) - 1;
    if max == 0 {
        return 255;
    }
    (((px & mask) >> shift) * 255 / max) as u8
}

/// Minimal mask-based decoder for uncompressed DDS (16/24/32 bpp). Only used
/// when the `image` crate rejects the file but it still has DDS magic.
pub(crate) fn decode_uncompressed_dds(bytes: &[u8]) -> Result<DynamicImage, String> {
    if bytes.len() < 128 || !bytes.starts_with(b"DDS ") {
        return Err("geçersiz DDS başlığı".to_string());
    }
    let u32le = |off: usize| -> u32 {
        u32::from_le_bytes([bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]])
    };
    let (width, height) = (u32le(16) as usize, u32le(12) as usize);
    let pitch_field = u32le(20) as usize;
    if u32le(80) & 0x4 != 0 {
        return Err("sıkıştırılmış (DXT) DDS bu çözücüde desteklenmiyor".to_string());
    }
    let bit_count = u32le(88) as usize;
    let masks = [u32le(92), u32le(96), u32le(100), u32le(104)];
    let bpp = bit_count / 8;
    if !(2..=4).contains(&bpp) || bit_count % 8 != 0 {
        return Err(format!("desteklenmeyen DDS bpp: {bit_count}"));
    }
    if width == 0 || height == 0 {
        return Err("geçersiz DDS boyutları".to_string());
    }
    let pitch = if pitch_field >= width * bpp {
        pitch_field
    } else {
        width * bpp
    };
    let data = &bytes[128..];
    let needed = pitch
        .checked_mul(height.saturating_sub(1))
        .and_then(|v| v.checked_add(width * bpp))
        .ok_or_else(|| "DDS boyutları çok büyük".to_string())?;
    if data.len() < needed {
        return Err("DDS verisi eksik/kesik".to_string());
    }
    let luminance_only = masks[0] != 0 && masks[1] == 0 && masks[2] == 0;
    let mut img = RgbaImage::new(width as u32, height as u32);
    for y in 0..height {
        let row = &data[y * pitch..y * pitch + width * bpp];
        for x in 0..width {
            let mut px: u32 = 0;
            for i in 0..bpp {
                px |= (row[x * bpp + i] as u32) << (8 * i);
            }
            let r = dds_channel(px, masks[0]);
            let (g, b) = if luminance_only {
                (r, r)
            } else {
                (dds_channel(px, masks[1]), dds_channel(px, masks[2]))
            };
            let a = dds_channel(px, masks[3]);
            img.put_pixel(x as u32, y as u32, image::Rgba([r, g, b, a]));
        }
    }
    Ok(DynamicImage::ImageRgba8(img))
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

pub(crate) fn collect_uw_files(root: &Path) -> Vec<PathBuf> {
    collect_uw_files_with_flags(root).0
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
    use std::path::Path;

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

#[cfg(test)]
mod create_dir_tests {
    use super::create_dir_inner;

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

