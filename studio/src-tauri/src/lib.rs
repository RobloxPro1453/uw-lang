//! UW Studio Tauri backend.
//!
//! Implements exactly the command contract in `studio/src/api.ts` on top of
//! the headless `uw_studio` core library (model/loaders). Long `uw` jobs
//! stream their output lines as `uw-log` events (payload: one line, string).

use std::collections::BTreeSet;
use std::io::{BufRead, BufReader, Cursor};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;

use image::{DynamicImage, ImageFormat, RgbaImage};
use serde::Serialize;
use tauri::{Emitter, State};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Directories the file walker never descends into, at any depth.
const SKIP_DIRS: [&str; 4] = [".git", "target", "node_modules", ".evrim"];
const MAX_LIST_DEPTH: usize = 6;
const MAX_LIST_ENTRIES: usize = 4000;

// ---------------------------------------------------------------------------
// Shared state
// ---------------------------------------------------------------------------

pub struct AppState {
    loaded: Mutex<Option<uw_studio::storage::LoadedMod>>,
}

impl Default for AppState {
    fn default() -> Self {
        AppState {
            loaded: Mutex::new(None),
        }
    }
}

fn lock_loaded<'a>(
    state: &'a State<'_, AppState>,
) -> Result<std::sync::MutexGuard<'a, Option<uw_studio::storage::LoadedMod>>, String> {
    state
        .loaded
        .lock()
        .map_err(|e| format!("internal state lock poisoned: {e}"))
}

// ---------------------------------------------------------------------------
// Payload shapes (must match `studio/src/api.ts`)
// ---------------------------------------------------------------------------

#[derive(Serialize)]
struct ModBlockRef {
    id: String,
    label: String,
}

#[derive(Serialize)]
struct ModRecordRef {
    id: String,
}

#[derive(Serialize)]
struct ModTableInfo {
    blocks: Vec<ModBlockRef>,
    records: Vec<ModRecordRef>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ModSummary {
    folder: String,
    uw_dir: String,
    tables: std::collections::BTreeMap<String, ModTableInfo>,
    variables: Vec<String>,
    report: Option<String>,
    block_count: usize,
    record_count: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct XrefHitOut {
    kind: String,
    op_name: String,
    block_label: String,
    table: String,
}

#[derive(Serialize)]
struct RecordRow {
    id: String,
    value: serde_json::Value,
}

#[derive(Serialize)]
struct FileEntry {
    path: String,
    rel: String,
    name: String,
    kind: &'static str,
    ext: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Diagnostic {
    file: String,
    line: u64,
    column: u64,
    end_line: u64,
    end_column: u64,
    severity: String,
    code: String,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    help: Option<String>,
}

// ---------------------------------------------------------------------------
// load_mod / cached-mod lookups
// ---------------------------------------------------------------------------

#[tauri::command]
fn load_mod(folder: String, state: State<'_, AppState>) -> Result<ModSummary, String> {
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

    let mut guard = lock_loaded(&state)?;
    *guard = Some(loaded);
    Ok(summary)
}

#[tauri::command]
fn get_block_text(label: String, state: State<'_, AppState>) -> Result<String, String> {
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
fn get_record_text(id: String, state: State<'_, AppState>) -> Result<String, String> {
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
fn xrefs_for(target: String, state: State<'_, AppState>) -> Result<Vec<XrefHitOut>, String> {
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

fn hit_kind_name(kind: &uw_studio::engine::HitKind) -> &'static str {
    use uw_studio::engine::HitKind;
    match kind {
        HitKind::CallsScript => "call",
        HitKind::JumpsToMenu => "jump",
        HitKind::Mentions => "mention",
    }
}

#[tauri::command]
fn list_records(table: String, state: State<'_, AppState>) -> Result<Vec<RecordRow>, String> {
    let guard = lock_loaded(&state)?;
    let loaded = guard
        .as_ref()
        .ok_or_else(|| "no mod loaded yet (call load_mod first)".to_string())?;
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
fn flow_to_json(flow: &uw_studio::data::Flow) -> serde_json::Value {
    serde_json::json!({
        "roots": flow.roots,
        "nodes": flow.nodes,
        "edges": flow
            .edges
            .iter()
            .map(|(from, to, edge)| serde_json::json!([from, to, edge]))
            .collect::<Vec<_>>(),
        "impact": flow.impact,
    })
}

#[tauri::command]
fn flow_from_mod(state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    let guard = lock_loaded(&state)?;
    let loaded = guard
        .as_ref()
        .ok_or_else(|| "no mod loaded yet (call load_mod first)".to_string())?;
    let flow = uw_studio::data::flow_from_rawops(&loaded.doc);
    Ok(flow_to_json(&flow))
}

#[tauri::command]
fn flow_demo() -> Result<serde_json::Value, String> {
    let flow = uw_studio::data::parse_flow(uw_studio::data::DEMO_TEXT)?;
    Ok(flow_to_json(&flow))
}

// ---------------------------------------------------------------------------
// Files
// ---------------------------------------------------------------------------

#[tauri::command]
fn list_files(root: String) -> Result<Vec<FileEntry>, String> {
    let root_path = absolute_path(Path::new(&root));
    if !root_path.is_dir() {
        return Err(format!(
            "not a folder: {} (exists: {})",
            root_path.display(),
            root_path.exists()
        ));
    }
    let mut out = Vec::new();
    walk(&root_path, &root_path, 1, &mut out);
    Ok(out)
}

fn absolute_path(path: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map(|cwd| cwd.join(path))
            .unwrap_or_else(|_| path.to_path_buf())
    }
}

fn walk(dir: &Path, root: &Path, depth: usize, out: &mut Vec<FileEntry>) {
    if out.len() >= MAX_LIST_ENTRIES || depth > MAX_LIST_DEPTH {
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
            walk(&path, root, depth + 1, out);
        }
    }
}

#[tauri::command]
fn read_text_file(path: String) -> Result<String, String> {
    let bytes = std::fs::read(&path).map_err(|e| format!("{path}: {e}"))?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

#[tauri::command]
fn write_text_file(path: String, content: String) -> Result<(), String> {
    let p = Path::new(&path);
    if let Some(parent) = p.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
    }
    std::fs::write(p, content).map_err(|e| format!("{path}: {e}"))
}

// ---------------------------------------------------------------------------
// Locating the `uw` binary and running it
// ---------------------------------------------------------------------------

fn hide_window(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    {
        let _ = cmd;
    }
}

fn existing_file(path: &Path) -> Option<PathBuf> {
    if path.is_file() {
        Some(path.to_path_buf())
    } else {
        None
    }
}

fn locate_uw_inner() -> Result<String, String> {
    // 1) Explicit override.
    if let Ok(value) = std::env::var("UW_EXE") {
        let trimmed = value.trim();
        if !trimmed.is_empty() {
            if let Some(found) = existing_file(Path::new(trimmed)) {
                return Ok(found.to_string_lossy().into_owned());
            }
        }
    }

    // 2) Next to this app's own executable.
    let exe_names: &[&str] = if cfg!(windows) {
        &["uw.exe", "uw"]
    } else {
        &["uw", "uw.exe"]
    };
    if let Ok(current) = std::env::current_exe() {
        if let Some(dir) = current.parent() {
            for name in exe_names {
                if let Some(found) = existing_file(&dir.join(name)) {
                    return Ok(found.to_string_lossy().into_owned());
                }
            }
        }
    }

    // 3) Dev fallback: <repo>/target/{debug,release}/uw.exe, relative to this
    //    crate's manifest dir (studio/src-tauri).
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    for profile in ["debug", "release"] {
        for name in exe_names {
            let candidate = manifest_dir
                .join("..")
                .join("..")
                .join("target")
                .join(profile)
                .join(name);
            if let Some(found) = existing_file(&candidate) {
                return Ok(found.to_string_lossy().into_owned());
            }
        }
    }

    // 4) PATH lookup (`where uw` on Windows, `which uw` elsewhere).
    let finder = if cfg!(windows) { "where" } else { "which" };
    let mut cmd = Command::new(finder);
    cmd.arg("uw").stdout(Stdio::piped()).stderr(Stdio::null());
    hide_window(&mut cmd);
    if let Ok(output) = cmd.output() {
        let text = String::from_utf8_lossy(&output.stdout);
        for line in text.lines() {
            let line = line.trim();
            if !line.is_empty() && Path::new(line).is_file() {
                return Ok(line.to_string());
            }
        }
    }

    Err(
        "could not find the `uw` binary. Set the UW_EXE environment variable to its \
         full path, or build it with `cargo build -p uw_cli` (looked next to this app, \
         in ../../target/debug and ../../target/release relative to studio/src-tauri, \
         and on PATH)."
            .to_string(),
    )
}

#[tauri::command]
fn locate_uw() -> Result<String, String> {
    locate_uw_inner()
}

fn run_check_inner(root: String) -> Result<Vec<Diagnostic>, String> {
    let exe = locate_uw_inner()?;
    let mut cmd = Command::new(&exe);
    cmd.arg("check")
        .arg("--json")
        .arg(&root)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    hide_window(&mut cmd);
    // A nonzero exit here only means "the mod has errors" — the diagnostics
    // on stdout are the result. Only a spawn failure is an Err.
    let output = cmd
        .output()
        .map_err(|e| format!("failed to run `{exe} check --json {root}`: {e}"))?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut diags = Vec::new();
    for line in stdout.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let value: serde_json::Value = match serde_json::from_str(line) {
            Ok(v) => v,
            Err(_) => continue,
        };
        // Skip the trailing {"summary": {...}} line and anything that is
        // not a diagnostic object (needs at least file + message).
        if value.get("summary").is_some() || value.get("message").is_none() {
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
    Ok(diags)
}

#[tauri::command]
async fn run_check(root: String) -> Result<Vec<Diagnostic>, String> {
    tauri::async_runtime::spawn_blocking(move || run_check_inner(root))
        .await
        .map_err(|e| format!("check task panicked: {e}"))?
}

#[tauri::command]
async fn run_job(
    args: Vec<String>,
    cwd: Option<String>,
    app: tauri::AppHandle,
) -> Result<i32, String> {
    tauri::async_runtime::spawn_blocking(move || run_job_inner(args, cwd, app))
        .await
        .map_err(|e| format!("job task panicked: {e}"))?
}

fn run_job_inner(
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

fn base64_encode(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    for chunk in data.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(TABLE[(n >> 18) as usize & 63] as char);
        out.push(TABLE[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 { TABLE[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[n as usize & 63] as char } else { '=' });
    }
    out
}

/// Read an image file as a `data:` URL for direct <img> use (avoids needing
/// the Tauri asset protocol for arbitrary user paths).
#[tauri::command]
fn read_image_data_url(path: String) -> Result<String, String> {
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
    let bytes = std::fs::read(&path).map_err(|e| format!("dosya okunamadı ({path}): {e}"))?;
    Ok(format!("data:{mime};base64,{}", base64_encode(&bytes)))
}

// ---------------------------------------------------------------------------
// Image editor: decode any image to a PNG data URL, write PNG / DDS (BC1)
// ---------------------------------------------------------------------------

const MAX_IMAGE_BYTES: u64 = 25 * 1024 * 1024;

/// Decode image bytes (PNG/JPG/BMP/TGA/DDS-DXT1/DXT3/DXT5) via the `image`
/// crate. The crate's DDS decoder has no uncompressed-DDS support, so those
/// fall back to `decode_uncompressed_dds` below.
fn decode_image_bytes(bytes: &[u8]) -> Result<DynamicImage, String> {
    match image::load_from_memory(bytes) {
        Ok(img) => Ok(img),
        Err(e) => {
            if bytes.starts_with(b"DDS ") {
                decode_uncompressed_dds(bytes).map_err(|fe| format!("{e} ({fe})"))
            } else {
                Err(e.to_string())
            }
        }
    }
}

/// Decode any image file (incl. .dds/.tga) to a PNG data URL for the editor.
#[tauri::command]
fn convert_image_to_png_data_url(path: String) -> Result<String, String> {
    let meta =
        std::fs::metadata(&path).map_err(|e| format!("dosya okunamadı ({path}): {e}"))?;
    if meta.len() > MAX_IMAGE_BYTES {
        return Err("görsel 25 MB üzerinde — önizleme için çok büyük".to_string());
    }
    let bytes = std::fs::read(&path).map_err(|e| format!("dosya okunamadı ({path}): {e}"))?;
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
fn png_bytes_from_data_url(s: &str) -> Result<Vec<u8>, String> {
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

fn write_bytes_with_parents(path: &str, bytes: &[u8]) -> Result<(), String> {
    let p = Path::new(path);
    if let Some(parent) = p.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
    }
    std::fs::write(p, bytes).map_err(|e| format!("{path}: {e}"))
}

/// Write an edited PNG data URL to disk: as PNG, or encoded to DDS (BC1/DXT1
/// with a full mip chain, classic D3D header like the game's own textures).
#[tauri::command]
fn write_image_file(path: String, png_data_url: String, format: String) -> Result<(), String> {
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

fn quantize_565(r: u8, g: u8, b: u8) -> u16 {
    (((r as u16 >> 3) & 0x1F) << 11) | (((g as u16 >> 2) & 0x3F) << 5) | ((b as u16 >> 3) & 0x1F)
}

fn expand_565(c: u16) -> [i32; 3] {
    let r5 = ((c >> 11) & 0x1F) as i32;
    let g6 = ((c >> 5) & 0x3F) as i32;
    let b5 = (c & 0x1F) as i32;
    [r5 * 255 / 31, g6 * 255 / 63, b5 * 255 / 31]
}

fn pixel_luma(p: &[u8; 4]) -> i32 {
    (p[0] as i32 * 54 + p[1] as i32 * 183 + p[2] as i32 * 19) >> 8
}

/// Encode one 4x4 block. Endpoints are the min/max-luma colors quantized to
/// RGB565; each pixel takes the nearest interpolated palette color. When
/// every pixel is transparent (alpha < 128) the block uses BC1's 1-bit-alpha
/// mode (c0 <= c1) with index 3 = transparent.
fn encode_bc1_block(px: &[[u8; 4]; 16]) -> [u8; 8] {
    let transparent = px.iter().all(|p| p[3] < 128);
    let mut min_i = 0usize;
    let mut max_i = 0usize;
    let (mut min_l, mut max_l) = (i32::MAX, i32::MIN);
    for (i, p) in px.iter().enumerate() {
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

fn encode_bc1_level(img: &RgbaImage) -> Vec<u8> {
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
fn encode_dds_bc1(img: &RgbaImage) -> Vec<u8> {
    // Mip chain by successive 2x downscaling (ceil-halving per axis).
    let mut levels: Vec<RgbaImage> = vec![img.clone()];
    loop {
        let cur = levels.last().expect("level 0 exists");
        let (w, h) = (cur.width(), cur.height());
        if w == 1 && h == 1 {
            break;
        }
        let nw = ((w + 1) / 2).max(1);
        let nh = ((h + 1) / 2).max(1);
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

fn dds_channel(px: u32, mask: u32) -> u8 {
    if mask == 0 {
        return 255;
    }
    let shift = mask.trailing_zeros();
    let bits = mask.count_ones();
    let max = (1u32 << bits) - 1;
    if max == 0 {
        return 255;
    }
    (((px & mask) >> shift) * 255 / max) as u8
}

/// Minimal mask-based decoder for uncompressed DDS (16/24/32 bpp). Only used
/// when the `image` crate rejects the file but it still has DDS magic.
fn decode_uncompressed_dds(bytes: &[u8]) -> Result<DynamicImage, String> {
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
fn initial_folder() -> Option<String> {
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
#[tauri::command]
fn launch_exe(path: String, args: Vec<String>, cwd: Option<String>) -> Result<(), String> {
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

/// Last N lines of a text log file (rgl_log tail for the Play panel).
#[tauri::command]
fn read_log_tail(path: String, lines: usize) -> Result<String, String> {
    let text = std::fs::read(&path)
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .map_err(|e| format!("log okunamadı ({path}): {e}"))?;
    let all: Vec<&str> = text.lines().collect();
    let start = all.len().saturating_sub(lines.max(1));
    Ok(all[start..].join("\n"))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CaptureResult {
    code: i32,
    stdout: String,
    stderr: String,
}

/// Run the `uw` CLI and capture its full output (for panels that need
/// structured output: Atlas `words --json`, Team `git` via run_capture_git).
#[tauri::command]
async fn run_capture(args: Vec<String>, cwd: Option<String>) -> Result<CaptureResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let exe = locate_uw_inner()?;
        let mut cmd = Command::new(&exe);
        cmd.args(&args).stdin(Stdio::null());
        if let Some(dir) = cwd {
            if !dir.is_empty() {
                cmd.current_dir(dir);
            }
        }
        hide_window(&mut cmd);
        let out = cmd
            .output()
            .map_err(|e| format!("komut çalıştırılamadı: {e}"))?;
        Ok(CaptureResult {
            code: out.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        })
    })
    .await
    .map_err(|e| format!("iş yürütülürken hata: {e}"))?
}

/// Run an arbitrary program (git) in a directory and capture output.
/// Used by the Team panel (`git status` / `git diff`).
#[tauri::command]
async fn run_capture_prog(
    program: String,
    args: Vec<String>,
    cwd: Option<String>,
) -> Result<CaptureResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut cmd = Command::new(&program);
        cmd.args(&args).stdin(Stdio::null());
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
#[tauri::command]
async fn atlas_words_json() -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let exe = locate_uw_inner()?;
        let mut roots: Vec<PathBuf> = Vec::new();
        if let Ok(current) = std::env::current_exe() {
            // exe in <repo>/target/<profile>/uw.exe -> repo root is two up.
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
        let cwd = roots
            .iter()
            .find(|r| r.join("target").join("uw-staging").join("atlas.json").is_file())
            .cloned()
            .unwrap_or_else(|| roots.first().cloned().unwrap_or_else(|| PathBuf::from(".")));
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

// ---------------------------------------------------------------------------
// App entry point
// ---------------------------------------------------------------------------

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            load_mod,
            get_block_text,
            get_record_text,
            xrefs_for,
            list_records,
            flow_from_mod,
            flow_demo,
            list_files,
            read_text_file,
            write_text_file,
            run_check,
            run_job,
            locate_uw,
            initial_folder,
            read_image_data_url,
            convert_image_to_png_data_url,
            write_image_file,
            launch_exe,
            read_log_tail,
            run_capture,
            run_capture_prog,
            atlas_words_json
        ])
        .run(tauri::generate_context!())
        .expect("error while running UW Studio");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u32le(bytes: &[u8], off: usize) -> u32 {
        u32::from_le_bytes([bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]])
    }

    #[test]
    fn dds_bc1_header_8x8() {
        let mut img = RgbaImage::new(8, 8);
        for y in 0..8u32 {
            for x in 0..8u32 {
                img.put_pixel(x, y, image::Rgba([(x * 36) as u8, (y * 36) as u8, 128, 255]));
            }
        }
        let dds = encode_dds_bc1(&img);
        // 128-byte header + levels 8x8 (32) + 4x4 (8) + 2x2 (8) + 1x1 (8)
        assert_eq!(dds.len(), 128 + 32 + 8 + 8 + 8);
        assert_eq!(&dds[0..4], b"DDS ");
        assert_eq!(u32le(&dds, 4), 124, "dwSize");
        assert_eq!(u32le(&dds, 8), 0x000A_1007, "dwFlags (mips)");
        assert_eq!(u32le(&dds, 12), 8, "dwHeight");
        assert_eq!(u32le(&dds, 16), 8, "dwWidth");
        assert_eq!(u32le(&dds, 20), 32, "dwPitchOrLinearSize (top level)");
        assert_eq!(u32le(&dds, 24), 0, "dwDepth");
        assert_eq!(u32le(&dds, 28), 4, "dwMipMapCount");
        assert!(dds[32..76].iter().all(|&b| b == 0), "reserved1 zero");
        assert_eq!(u32le(&dds, 76), 32, "pf dwSize");
        assert_eq!(u32le(&dds, 80), 0x4, "pf flags FOURCC");
        assert_eq!(&dds[84..88], b"DXT1");
        assert_eq!(u32le(&dds, 88), 0, "pf bitcount");
        assert!(dds[92..108].iter().all(|&b| b == 0), "pf masks zero");
        assert_eq!(u32le(&dds, 108), 0x0040_1008, "dwCaps TEXTURE|COMPLEX|MIPMAP");
        assert!(dds[112..128].iter().all(|&b| b == 0), "caps2..reserved zero");
    }

    #[test]
    fn dds_bc1_1x1_single_level() {
        let img = RgbaImage::from_pixel(1, 1, image::Rgba([200, 40, 90, 255]));
        let dds = encode_dds_bc1(&img);
        assert_eq!(dds.len(), 128 + 8);
        assert_eq!(u32le(&dds, 8), 0x0008_1007, "dwFlags (no mips)");
        assert_eq!(u32le(&dds, 28), 0, "dwMipMapCount 0 without chain");
        assert_eq!(u32le(&dds, 108), 0x0000_1000, "dwCaps TEXTURE only");
    }

    #[test]
    fn dds_bc1_roundtrip_solid_color() {
        let img = RgbaImage::from_pixel(4, 4, image::Rgba([255, 0, 0, 255]));
        let dds = encode_dds_bc1(&img);
        let decoded = image::load_from_memory_with_format(&dds, ImageFormat::Dds)
            .expect("image crate must decode our classic DXT1")
            .to_rgba8();
        for p in decoded.pixels() {
            assert!(p[0] > 240 && p[1] < 16 && p[2] < 16 && p[3] == 255, "got {p:?}");
        }
    }

    #[test]
    fn dds_bc1_transparent_block_uses_1bit_alpha() {
        let img = RgbaImage::from_pixel(4, 4, image::Rgba([255, 0, 0, 0]));
        let dds = encode_dds_bc1(&img);
        let c0 = u16::from_le_bytes([dds[128], dds[129]]);
        let c1 = u16::from_le_bytes([dds[130], dds[131]]);
        assert!(c0 <= c1, "1-bit alpha mode needs c0 <= c1 (c0={c0:#06x} c1={c1:#06x})");
        let indices = u32le(&dds, 132);
        assert_eq!(indices, u32::MAX, "every pixel index 3 (transparent)");
    }

    #[test]
    fn dds_uncompressed_32bpp_decode() {
        // Build a tiny 2x2 uncompressed DDS (standard BGRA byte order in
        // memory: masks R=0x00FF0000 G=0x0000FF00 B=0x000000FF A=0xFF000000).
        let mut dds = Vec::new();
        dds.extend_from_slice(b"DDS ");
        let w32 = |v: &mut Vec<u8>, x: u32| v.extend_from_slice(&x.to_le_bytes());
        w32(&mut dds, 124);
        w32(&mut dds, 0x100F); // CAPS|HEIGHT|WIDTH|PITCH|PIXELFORMAT
        w32(&mut dds, 2); // height
        w32(&mut dds, 2); // width
        w32(&mut dds, 8); // pitch
        w32(&mut dds, 0); // depth
        w32(&mut dds, 0); // mipmaps
        dds.extend_from_slice(&[0u8; 44]);
        w32(&mut dds, 32);
        w32(&mut dds, 0x41); // RGB | ALPHAPIXELS
        dds.extend_from_slice(b"\0\0\0\0"); // no FOURCC
        w32(&mut dds, 32);
        w32(&mut dds, 0x00FF_0000);
        w32(&mut dds, 0x0000_FF00);
        w32(&mut dds, 0x0000_00FF);
        w32(&mut dds, 0xFF00_0000);
        w32(&mut dds, 0x1000); // caps
        dds.extend_from_slice(&[0u8; 16]);
        assert_eq!(dds.len(), 128);
        // pixels (BGRA bytes): red, green / blue, semi-transparent white
        dds.extend_from_slice(&[0, 0, 255, 255]);
        dds.extend_from_slice(&[0, 255, 0, 255]);
        dds.extend_from_slice(&[255, 0, 0, 255]);
        dds.extend_from_slice(&[255, 255, 255, 128]);

        let img = decode_uncompressed_dds(&dds)
            .expect("uncompressed decode")
            .to_rgba8();
        assert_eq!(img.get_pixel(0, 0).0, [255, 0, 0, 255]);
        assert_eq!(img.get_pixel(1, 0).0, [0, 255, 0, 255]);
        assert_eq!(img.get_pixel(0, 1).0, [0, 0, 255, 255]);
        assert_eq!(img.get_pixel(1, 1).0, [255, 255, 255, 128]);
    }

    #[test]
    fn data_url_prefix_and_raw_base64() {
        // "hello" in base64, with prefix, raw, and unpadded.
        assert_eq!(png_bytes_from_data_url("data:image/png;base64,aGVsbG8=").unwrap(), b"hello");
        assert_eq!(png_bytes_from_data_url("aGVsbG8=").unwrap(), b"hello");
        assert_eq!(png_bytes_from_data_url("aGVsbG8").unwrap(), b"hello");
        assert!(png_bytes_from_data_url("!!!").is_err());
    }
}
