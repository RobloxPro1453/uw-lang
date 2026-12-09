//! UW Studio Tauri backend.
//!
//! Implements exactly the command contract in `studio/src/api.ts` on top of
//! the headless `uw_studio` core library (model/loaders). Long `uw` jobs
//! stream their output lines as `uw-log` events (payload: one line, string).

use std::collections::BTreeSet;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;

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
            locate_uw
        ])
        .run(tauri::generate_context!())
        .expect("error while running UW Studio");
}
