//! UW Studio Tauri backend — command implementations.
//! Part of the split of the former single-file lib.rs (2026-12-10, lane T9);
//! see `lib.rs` (entry) and `yeniduzen-tasari/07-backend-cekirdek.md`.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::io::Cursor;
use image::{DynamicImage, ImageFormat, RgbaImage};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use tauri::{Emitter, State};

use crate::dto::*;
use crate::platform::*;
use crate::state::{lock_loaded, AppState};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

// ---------------------------------------------------------------------------
// load_mod / cached-mod lookups
// ---------------------------------------------------------------------------

#[tauri::command]
pub(crate) fn load_mod(folder: String, state: State<'_, AppState>) -> Result<ModSummary, String> {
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
pub(crate) fn list_records(table: String, state: State<'_, AppState>) -> Result<Vec<RecordRow>, String> {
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
pub(crate) fn list_files(root: String) -> Result<Vec<FileEntry>, String> {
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

pub(crate) fn absolute_path(path: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map(|cwd| cwd.join(path))
            .unwrap_or_else(|_| path.to_path_buf())
    }
}

pub(crate) fn walk(dir: &Path, root: &Path, depth: usize, out: &mut Vec<FileEntry>) {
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

/// Upper bound for `read_text_file`: an editor surface never needs more, and
/// a stray huge/binary file must not be slurped whole into the webview.

/// The Module System kit folder name. Writing anywhere inside it is refused
/// (the kit is read-only reference material; see AGENTS.md rule 4).



#[tauri::command]
pub(crate) fn read_text_file(path: String) -> Result<String, String> {
    let meta = std::fs::metadata(&path).map_err(|e| format!("{path}: {e}"))?;
    ensure_text_readable(&path, meta.len())?;
    let bytes = std::fs::read(&path).map_err(|e| format!("{path}: {e}"))?;
    // Re-check after the read: the file may have grown since the metadata call.
    ensure_text_readable(&path, bytes.len() as u64)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

#[tauri::command]
pub(crate) fn write_text_file(path: String, content: String) -> Result<(), String> {
    ensure_write_allowed(&path)?;
    let p = Path::new(&path);
    if let Some(parent) = p.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
    }
    std::fs::write(p, content).map_err(|e| format!("{path}: {e}"))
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



#[tauri::command]
pub(crate) fn locate_uw() -> Result<String, String> {
    locate_uw_inner()
}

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
pub(crate) fn read_image_data_url(path: String) -> Result<String, String> {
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
pub(crate) fn decode_image_bytes(bytes: &[u8]) -> Result<DynamicImage, String> {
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
pub(crate) fn convert_image_to_png_data_url(path: String) -> Result<String, String> {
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
pub(crate) fn write_image_file(path: String, png_data_url: String, format: String) -> Result<(), String> {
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

pub(crate) fn dds_channel(px: u32, mask: u32) -> u8 {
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
#[tauri::command]
pub(crate) fn launch_exe(path: String, args: Vec<String>, cwd: Option<String>) -> Result<(), String> {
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
/// Streams the file keeping only the last N lines, so an unbounded log file
/// is never loaded whole into memory.
#[tauri::command]
pub(crate) fn read_log_tail(path: String, lines: usize) -> Result<String, String> {
    let file =
        std::fs::File::open(&path).map_err(|e| format!("log okunamadı ({path}): {e}"))?;
    let mut reader = BufReader::new(file);
    let want = lines.max(1);
    let mut tail: VecDeque<Vec<u8>> = VecDeque::new();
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
        tail.push_back(buf.clone());
        if tail.len() > want {
            tail.pop_front();
        }
    }
    Ok(tail
        .iter()
        .map(|b| String::from_utf8_lossy(b).into_owned())
        .collect::<Vec<_>>()
        .join("\n"))
}


/// Run the `uw` CLI and capture its full output (for panels that need
/// structured output: Atlas `words --json`, Team `git` via run_capture_git).
#[tauri::command]
pub(crate) async fn run_capture(args: Vec<String>, cwd: Option<String>) -> Result<CaptureResult, String> {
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
pub(crate) async fn run_capture_prog(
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
pub(crate) async fn atlas_words_json() -> Result<String, String> {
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
pub(crate) fn collect_uw_files(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut visited: BTreeSet<PathBuf> = BTreeSet::new();
    collect_uw_files_rec(root, 1, &mut visited, &mut out);
    out
}

pub(crate) fn collect_uw_files_rec(
    dir: &Path,
    depth: usize,
    visited: &mut BTreeSet<PathBuf>,
    out: &mut Vec<PathBuf>,
) {
    if depth > PROJECT_RECORDS_MAX_DEPTH || out.len() >= PROJECT_RECORDS_MAX_FILES {
        return;
    }
    if let Ok(canon) = dir.canonicalize() {
        if !visited.insert(canon) {
            return;
        }
    }
    let mut paths: Vec<PathBuf> = match std::fs::read_dir(dir) {
        Ok(rd) => rd.filter_map(|e| e.ok().map(|e| e.path())).collect(),
        Err(_) => return,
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
                collect_uw_files_rec(&path, depth + 1, visited, out);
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
#[tauri::command]
pub(crate) fn project_records(root: String) -> Result<BTreeMap<String, Vec<RecordRow>>, String> {
    let root_path = Path::new(&root);
    if !root_path.is_dir() {
        return Err(format!("not a folder: {root}"));
    }
    let mut tables: BTreeMap<String, Vec<RecordRow>> = BTreeMap::new();
    let mut total_bytes: u64 = 0;
    for path in collect_uw_files(root_path) {
        let Ok(meta) = std::fs::metadata(&path) else {
            continue;
        };
        if total_bytes >= PROJECT_RECORDS_MAX_BYTES {
            break;
        }
        if meta.len() > PROJECT_RECORDS_MAX_BYTES - total_bytes {
            continue; // over the remaining budget; a later smaller file may still fit
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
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
    Ok(tables)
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
    let lit_start = token_end + (line[token_end..].len() - line[token_end..].trim_start().len());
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

/// Write `content` over `path` via a temp file in the same directory +
/// rename, so a crash mid-write never leaves a truncated source behind. The
/// temp file is removed again when any step fails.
pub(crate) fn write_text_atomically(path: &Path, content: &str) -> Result<(), String> {
    let dir = path.parent().ok_or_else(|| format!("{}: dizini yok", path.display()))?;
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "file".to_string());
    let mut temp: Option<PathBuf> = None;
    for n in 0..100u32 {
        let candidate = dir.join(format!(".{file_name}.uw-studio-{}-{n}.tmp", std::process::id()));
        if !candidate.exists() {
            temp = Some(candidate);
            break;
        }
    }
    let temp = temp.ok_or_else(|| format!("{}: geçici dosya adı bulunamadı", path.display()))?;
    let cleanup = |e: String| {
        let _ = std::fs::remove_file(&temp);
        e
    };
    std::fs::write(&temp, content).map_err(|e| cleanup(format!("{}: {e}", temp.display())))?;
    std::fs::rename(&temp, path).map_err(|e| cleanup(format!("{}: {e}", path.display())))?;
    Ok(())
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
    for path in collect_uw_files(root_path) {
        let Ok(content) = std::fs::read_to_string(&path) else {
            continue;
        };
        for (start, end) in find_record_field_literals(&content, table, record_id, field) {
            matches.push((path.clone(), content.clone(), start, end));
        }
    }
    match matches.len() {
        0 => Err(format!(
            "kayıt `{record_id}` içinde `{field}` alanı dosyada bulunamadı — hiçbir .uw dosyası değiştirilmedi"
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
pub(crate) fn save_record_text(
    root: String,
    table: String,
    record_id: String,
    field: String,
    text: String,
) -> Result<String, String> {
    save_record_text_inner(&root, &table, &record_id, &field, &text)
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
// GitHub releases) and native embedding into the Studio window. The real
// upstream app runs as a child process whose top-level window is reparented
// into a rect of the main window (owner demand 2026-12-10: one Studio
// window, no separate Photocraft window).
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

/// Latest upstream release (tag + windows portable zip URL) via the GitHub
/// API, fetched with curl (no extra HTTP dependency). `None` on any failure.
fn photocraft_latest_release() -> Option<(String, String)> {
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
    let url = v
        .get("assets")?
        .as_array()?
        .iter()
        .find(|a| {
            a.get("name")
                .and_then(|n| n.as_str())
                .is_some_and(|n| n.contains(want))
        })?
        .get("browser_download_url")?
        .as_str()?
        .to_string();
    Some((tag, url))
}

/// Download the portable zip with curl and extract it (PowerShell
/// Expand-Archive) into `dir\app`, replacing any previous copy.
fn photocraft_download_and_extract(dir: &Path, url: &str) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("klasör kurulamadı: {e}"))?;
    let zip = dir.join("download.zip");
    let st = Command::new("curl")
        .args(["-L", "--fail", "--max-time", "900", "-o"])
        .arg(&zip)
        .arg(url)
        .status()
        .map_err(|e| format!("curl çalıştırılamadı: {e}"))?;
    if !st.success() {
        return Err("Photocraft indirilemedi (bağlantı sorunu olabilir)".into());
    }
    let fresh = dir.join("app_new");
    let _ = std::fs::remove_dir_all(&fresh);
    std::fs::create_dir_all(&fresh).map_err(|e| e.to_string())?;
    let script = format!(
        "Expand-Archive -Force -LiteralPath '{}' -DestinationPath '{}'",
        zip.display(),
        fresh.display()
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
    let app = dir.join("app");
    let _ = std::fs::remove_dir_all(&app);
    std::fs::rename(&fresh, &app).map_err(|e| format!("kurulum taşınamadı: {e}"))?;
    let _ = std::fs::remove_file(&zip);
    Ok(())
}

/// Ensure the managed Photocraft copy exists and matches the latest GitHub
/// release; downloads/updates it when needed. Returns the exe path.
/// Offline-tolerant: with an existing copy and no network, returns it as-is.
#[tauri::command]
pub(crate) fn photocraft_ensure() -> Result<String, String> {
    let (dir, exe, ver_file) = photocraft_managed_paths()?;
    let current = std::fs::read_to_string(&ver_file)
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    match photocraft_latest_release() {
        Some((tag, url)) => {
            if current != tag || !exe.exists() {
                // Update failures keep any working existing copy.
                match photocraft_download_and_extract(&dir, &url) {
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
    if exe.exists() {
        Ok(exe.to_string_lossy().into_owned())
    } else {
        Err("Photocraft kurulamadı".into())
    }
}

#[cfg(windows)]
static PC_EMBEDDED: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<u32, isize>>> =
    std::sync::OnceLock::new();

#[cfg(windows)]
fn pc_embedded() -> &'static std::sync::Mutex<std::collections::HashMap<u32, isize>> {
    PC_EMBEDDED.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}

#[cfg(windows)]
fn pc_find_top_window(pid: u32) -> Option<windows::Win32::Foundation::HWND> {
    use windows::Win32::Foundation::{HWND, LPARAM};
    use windows::Win32::UI::WindowsAndMessaging::*;
    struct Ctx {
        pid: u32,
        found: HWND,
    }
    unsafe extern "system" fn cb(hwnd: HWND, lp: LPARAM) -> windows::core::BOOL {
        let ctx = &mut *(lp.0 as *mut Ctx);
        let mut wpid: u32 = 0;
        let _ = GetWindowThreadProcessId(hwnd, Some(&mut wpid));
        if wpid == ctx.pid && IsWindowVisible(hwnd).as_bool() {
            ctx.found = hwnd;
            windows::core::BOOL(0)
        } else {
            windows::core::BOOL(1)
        }
    }
    let mut ctx = Ctx {
        pid,
        found: HWND(0 as *mut std::ffi::c_void),
    };
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut ctx as *mut Ctx as isize));
    }
    if ctx.found.0.is_null() {
        None
    } else {
        Some(ctx.found)
    }
}

#[cfg(windows)]
fn pc_place_hwnd(hwnd: windows::Win32::Foundation::HWND, rect: [i32; 4]) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::*;
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            None,
            rect[0],
            rect[1],
            rect[2].max(1),
            rect[3].max(1),
            SWP_FRAMECHANGED | SWP_SHOWWINDOW | SWP_NOZORDER,
        );
    }
}

#[cfg(windows)]
fn pc_kill(pid: u32) {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};
    unsafe {
        if let Ok(h) = OpenProcess(PROCESS_TERMINATE, false.into(), pid) {
            let _ = TerminateProcess(h, 1);
            let _ = CloseHandle(h);
        }
    }
}

/// Spawn Photocraft (optionally with a file) and parent its window into the
/// Studio window at `rect` (physical pixels, relative to the main window's
/// client area). Returns the child pid.
#[cfg(windows)]
#[tauri::command]
pub(crate) fn photocraft_embed(
    window: tauri::WebviewWindow,
    exe: String,
    file: Option<String>,
    rect: [i32; 4],
) -> Result<u32, String> {
    use windows::Win32::UI::WindowsAndMessaging::*;
    let mut cmd = Command::new(&exe);
    if let Some(f) = &file {
        if !f.trim().is_empty() {
            cmd.arg(f);
        }
    }
    let child = cmd
        .spawn()
        .map_err(|e| format!("Photocraft başlatılamadı: {e}"))?;
    let pid = child.id();
    let mut found = None;
    for _ in 0..100 {
        if let Some(h) = pc_find_top_window(pid) {
            found = Some(h);
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let Some(hwnd) = found else {
        pc_kill(pid);
        return Err("Photocraft penceresi bulunamadı".into());
    };
    let parent = window
        .hwnd()
        .map_err(|e| format!("ana pencere bulunamadı: {e}"))?;
    unsafe {
        let _ = SetParent(hwnd, Some(parent));
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
        let ns = (style & !(WS_CAPTION.0 | WS_THICKFRAME.0 | WS_POPUP.0))
            | WS_CHILD.0
            | WS_VISIBLE.0
            | WS_CLIPCHILDREN.0;
        SetWindowLongPtrW(hwnd, GWL_STYLE, ns as isize);
        pc_place_hwnd(hwnd, rect);
    }
    pc_embedded()
        .lock()
        .unwrap()
        .insert(pid, hwnd.0 as isize);
    // winit applies its creation-time size/position/style shortly after the
    // window first becomes visible (centered spawn rect, caption back),
    // which undoes the embed above. Re-apply for a few seconds until the
    // child settles into the requested rect.
    let raw = hwnd.0 as isize;
    let parent_raw = parent.0 as isize;
    std::thread::spawn(move || {
        let hwnd = windows::Win32::Foundation::HWND(raw as *mut std::ffi::c_void);
        let parent = windows::Win32::Foundation::HWND(parent_raw as *mut std::ffi::c_void);
        for _ in 0..14 {
            std::thread::sleep(std::time::Duration::from_millis(300));
            unsafe {
                if !IsWindowVisible(hwnd).as_bool() {
                    // Window gone (closed) — stop fighting.
                    pc_embedded().lock().unwrap().remove(&pid);
                    break;
                }
                let _ = SetParent(hwnd, Some(parent));
                let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
                let ns = (style & !(WS_CAPTION.0 | WS_THICKFRAME.0 | WS_POPUP.0))
                    | WS_CHILD.0
                    | WS_VISIBLE.0
                    | WS_CLIPCHILDREN.0;
                SetWindowLongPtrW(hwnd, GWL_STYLE, ns as isize);
                pc_place_hwnd(hwnd, rect);
            }
        }
    });
    Ok(pid)
}

/// Move/resize an embedded Photocraft window to `rect` (physical pixels).
#[cfg(windows)]
#[tauri::command]
pub(crate) fn photocraft_place(pid: u32, rect: [i32; 4]) -> Result<(), String> {
    use windows::Win32::Foundation::HWND;
    let map = pc_embedded().lock().unwrap();
    let Some(&raw) = map.get(&pid) else {
        return Err("gömülü Photocraft bulunamadı".into());
    };
    pc_place_hwnd(HWND(raw as *mut std::ffi::c_void), rect);
    Ok(())
}

/// Close an embedded Photocraft (WM_CLOSE, then terminate if it lingers).
#[cfg(windows)]
#[tauri::command]
pub(crate) fn photocraft_close(pid: u32) -> Result<(), String> {
    use windows::Win32::Foundation::{CloseHandle, HWND};
    use windows::Win32::System::Threading::{
        OpenProcess, TerminateProcess, PROCESS_QUERY_INFORMATION, PROCESS_TERMINATE,
        PROCESS_SYNCHRONIZE,
    };
    use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};
    let raw = pc_embedded().lock().unwrap().remove(&pid);
    if let Some(raw) = raw {
        let hwnd = HWND(raw as *mut std::ffi::c_void);
        unsafe {
            let _ = PostMessageW(Some(hwnd), WM_CLOSE, Default::default(), Default::default());
        }
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(900));
            unsafe {
                if let Ok(h) = OpenProcess(
                    PROCESS_TERMINATE | PROCESS_QUERY_INFORMATION,
                    false.into(),
                    pid,
                ) {
                    let mut code: u32 = 0;
                    let _ = windows::Win32::System::Threading::GetExitCodeProcess(h, &mut code);
                    if code == 259 {
                        // STILL_ACTIVE
                        let _ = TerminateProcess(h, 1);
                    }
                    let _ = CloseHandle(h);
                }
            }
        });
    }
    Ok(())
}

#[cfg(not(windows))]
#[tauri::command]
pub(crate) fn photocraft_embed(
    _window: tauri::WebviewWindow,
    _exe: String,
    _file: Option<String>,
    _rect: [i32; 4],
) -> Result<u32, String> {
    Err("Photocraft gömme yalnız Windows'ta desteklenir".into())
}

#[cfg(not(windows))]
#[tauri::command]
pub(crate) fn photocraft_place(_pid: u32, _rect: [i32; 4]) -> Result<(), String> {
    Err("Photocraft gömme yalnız Windows'ta desteklenir".into())
}

#[cfg(not(windows))]
#[tauri::command]
pub(crate) fn photocraft_close(_pid: u32) -> Result<(), String> {
    Ok(())
}

// ---------------------------------------------------------------------------
// BRF viewer: parse_brf_summary / parse_brf_mesh (docs/bilgi/brf-formati.md)
// ---------------------------------------------------------------------------

/// Read a `.brf` file under the 256 MB guard (checked from metadata first,
/// then again on the bytes actually read — the file may grow between calls).
pub(crate) fn read_brf_bytes(path: &str) -> Result<Vec<u8>, String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("{path}: {e}"))?;
    if meta.len() > uw_studio::brf::MAX_BRF_BYTES {
        return Err(format!(
            "{path}: {} bytes exceeds the {}-byte (256 MB) BRF limit",
            meta.len(),
            uw_studio::brf::MAX_BRF_BYTES
        ));
    }
    let bytes = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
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

pub(crate) fn brf_bbox_out(bbox: &Option<uw_studio::brf::BrfBbox>) -> Option<BrfBboxOut> {
    bbox.map(|b| BrfBboxOut {
        min: b.min,
        max: b.max,
    })
}

/// Summary warnings: the parser's own findings plus mesh→material references
/// that do not resolve inside this file (the material may still come from
/// another loaded `.brf`, hence a warning and not an error).
pub(crate) fn brf_summary_warnings(parsed: &uw_studio::brf::BrfFile) -> Vec<String> {
    let mut warnings = parsed.warnings.clone();
    for mesh in &parsed.meshes {
        if mesh.material_name.is_empty() {
            warnings.push(format!("mesh '{}' has no material name", mesh.name));
        } else if parsed.material(&mesh.material_name).is_none() {
            warnings.push(format!(
                "mesh '{}' references material '{}' which is not in this file \
                 (it may come from another loaded .brf)",
                mesh.name, mesh.material_name
            ));
        }
    }
    warnings
}

#[tauri::command]
pub(crate) fn parse_brf_summary(path: String) -> Result<BrfSummaryOut, String> {
    let (parsed, size_bytes) = parse_brf_file(&path)?;
    let file_name = Path::new(&path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    Ok(BrfSummaryOut {
        path: path.clone(),
        file_name,
        size_bytes,
        warband: parsed.warband(),
        rfver: parsed.rfver,
        meshes: parsed
            .meshes
            .iter()
            .map(|m| BrfMeshSummaryOut {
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
            })
            .collect(),
        materials: parsed
            .materials
            .iter()
            .map(|m| BrfMaterialOut {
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
            })
            .collect(),
        textures: parsed.textures.iter().map(|t| t.name.clone()).collect(),
        shaders: parsed.shaders.iter().map(|s| s.name.clone()).collect(),
        skeletons: parsed.skeletons.clone(),
        skeleton_anims: parsed.skeleton_anims.clone(),
        bodies: parsed.bodies.clone(),
        warnings: brf_summary_warnings(&parsed),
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
pub(crate) fn parse_brf_mesh(
    path: String,
    mesh_name: String,
) -> Result<BrfMeshDetailOut, String> {
    let (parsed, _size) = parse_brf_file(&path)?;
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
    let material = if mesh.material_name.is_empty() {
        None
    } else {
        parsed.material(&mesh.material_name)
    };
    if !mesh.material_name.is_empty() && material.is_none() {
        warnings.push(format!(
            "mesh '{}' references material '{}' which is not in this file \
             (it may come from another loaded .brf)",
            mesh.name, mesh.material_name
        ));
    }
    let texture_name = material
        .map(|m| m.diffuse_a.clone())
        .filter(|s| !s.is_empty());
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
mod create_dir_tests {
    use super::create_dir_inner;

    #[test]
    fn create_dir_creates_parents_and_rejects_empty_and_file_paths() {
        assert!(create_dir_inner("").is_err());
        assert!(create_dir_inner("   ").is_err());
        assert!(create_dir_inner(r"C:\x\Module_system 1.171\y").is_err());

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
        let tables = super::project_records(root.to_string_lossy().into_owned())
            .expect("project records parse after save");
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

