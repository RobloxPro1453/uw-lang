//! Workspace-wide diagnostics and file watching for `uw lsp`.
//!
//! One checker run per project folder (`uw check --json <folder>`) covers every project `.uw`
//! file, following `uw_core::project` rules: the entry file from `uw.toml` (else `main.uw`),
//! `.uw` files in any folder, while hidden folders, `target`, `node_modules`, the root `std/`
//! folder and nested projects (a subfolder with its own entry file) are skipped. The check runs
//! on a background worker so edits and file-watcher bursts are debounced and superseded checks
//! are cancelled (their child process is killed); open dirty buffers are never overwritten.

use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use serde_json::Value;

use super::{Diag, MAX_PROJECT_UW_FILES, parse_only_diag, path_key, same_file};

/// How long a project of thousands of files waits for its first check.
pub(super) const OPEN_DELAY: Duration = Duration::from_secs(8);
/// Debounce delay before a full workspace check after `didChange` (typing burst coalescing).
pub(super) const WORKSPACE_DEBOUNCE: Duration = Duration::from_millis(250);
/// Debounce delay before refreshing after `workspace/didChangeWatchedFiles` notifications.
pub(super) const WATCH_DEBOUNCE: Duration = Duration::from_millis(120);

/// One workspace-wide check: project folder plus a cancellation flag (set when a newer edit or
/// file event supersedes this run). Returns every project file with its diagnostics (empty for
/// clean files) plus any extra file the checker reported.
pub(super) type WorkspaceProvider =
    Arc<dyn Fn(&Path, &AtomicBool) -> Vec<(PathBuf, Vec<Diag>)> + Send + Sync>;

/// Events multiplexed to the main loop on one channel: client messages from the reader thread,
/// end of input, and finished (or cancelled) workspace checks from the worker thread.
pub(super) enum Event {
    Message(Value),
    Eof,
    WorkspaceDone(WorkspaceDone),
    /// a `uw new <mod>` project whose files were read again
    ReadAgain(Box<super::native_text::Again>),
}

pub(super) struct WorkspaceDone {
    pub folder: PathBuf,
    pub generation: u64,
    pub results: Vec<(PathBuf, Vec<Diag>)>,
}

/// Commands sent to the background diagnostics worker.
pub(super) enum WorkerCmd {
    Check {
        folder: PathBuf,
        generation: u64,
        delay: Duration,
        cancel: Arc<AtomicBool>,
    },
    /// Run every pending (debounced) check immediately; used when the server shuts down.
    Flush,
    Shutdown,
}

struct PendingJob {
    folder: PathBuf,
    generation: u64,
    due: Instant,
    cancel: Arc<AtomicBool>,
}

/// Spawns the background diagnostics worker. It owns no server state: results come back as
/// [`Event::WorkspaceDone`] on the shared event channel.
pub(super) fn spawn_worker(
    rx: Receiver<WorkerCmd>,
    tx: Sender<Event>,
    provider: WorkspaceProvider,
) {
    let _ = std::thread::Builder::new()
        .name("uw-lsp-workspace".to_owned())
        .spawn(move || worker_loop(rx, tx, provider));
}

fn apply_command(cmd: WorkerCmd, pending: &mut BTreeMap<String, PendingJob>, stop: &mut bool) {
    match cmd {
        WorkerCmd::Check { folder, generation, delay, cancel } => {
            let key = path_key(&folder);
            if let Some(old) = pending.insert(
                key,
                PendingJob {
                    folder,
                    generation,
                    due: Instant::now() + delay,
                    cancel,
                },
            ) {
                old.cancel.store(true, Ordering::SeqCst);
            }
        }
        WorkerCmd::Flush => {
            let now = Instant::now();
            for job in pending.values_mut() {
                if job.due > now {
                    job.due = now;
                }
            }
        }
        WorkerCmd::Shutdown => {
            *stop = true;
            for job in pending.values() {
                job.cancel.store(true, Ordering::SeqCst);
            }
        }
    }
}

fn worker_loop(rx: Receiver<WorkerCmd>, tx: Sender<Event>, provider: WorkspaceProvider) {
    let mut pending: BTreeMap<String, PendingJob> = BTreeMap::new();
    let mut stop = false;
    while !stop {
        if pending.is_empty() {
            match rx.recv() {
                Ok(cmd) => apply_command(cmd, &mut pending, &mut stop),
                Err(_) => break,
            }
            continue;
        }
        // Earliest-due job wins; while waiting, newer commands replace pending jobs (debounce).
        let Some(next_key) = pending.iter().min_by_key(|(_, job)| job.due).map(|(key, _)| key.clone())
        else {
            continue;
        };
        let due = pending[&next_key].due;
        let now = Instant::now();
        if due > now {
            match rx.recv_timeout(due - now) {
                Ok(cmd) => apply_command(cmd, &mut pending, &mut stop),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
            continue;
        }
        let Some(job) = pending.remove(&next_key) else { continue };
        if job.cancel.load(Ordering::SeqCst) {
            continue;
        }
        let results = call_workspace_provider(&provider, &job.folder, &job.cancel);
        if job.cancel.load(Ordering::SeqCst) {
            continue;
        }
        if tx
            .send(Event::WorkspaceDone(WorkspaceDone {
                folder: job.folder,
                generation: job.generation,
                results,
            }))
            .is_err()
        {
            break;
        }
        // Pick up any commands queued while the checker ran before choosing the next job.
        while let Ok(cmd) = rx.try_recv() {
            apply_command(cmd, &mut pending, &mut stop);
        }
    }
    for job in pending.values() {
        job.cancel.store(true, Ordering::SeqCst);
    }
}

/// Runs a workspace provider, turning a panic into an empty result so the server keeps serving.
pub(super) fn call_workspace_provider(
    provider: &WorkspaceProvider,
    folder: &Path,
    cancel: &AtomicBool,
) -> Vec<(PathBuf, Vec<Diag>)> {
    catch_unwind(AssertUnwindSafe(|| provider(folder, cancel))).unwrap_or_default()
}

/// Runs the single-document provider, turning a panic into no diagnostics.
pub(super) fn call_single_provider(
    provider: &super::Provider,
    path: &Path,
    buffer: Option<&str>,
) -> Vec<Diag> {
    catch_unwind(AssertUnwindSafe(|| provider(path, buffer))).unwrap_or_default()
}

/// The workspace provider used by `Server::new` (tests that inject one single-file provider):
/// applies that provider to every project file in the folder.
#[cfg(test)]
pub(super) fn single_provider_workspace(
    provider: &Arc<super::Provider>,
    folder: &Path,
    _cancel: &AtomicBool,
) -> Vec<(PathBuf, Vec<Diag>)> {
    workspace_uw_files(folder)
        .into_iter()
        .map(|file| {
            let diags = call_single_provider(provider, &file, None);
            (file, diags)
        })
        .collect()
}

/// Whether `dir` is a real project folder (core entry, `uw.toml`, whole-Native export, or a
/// legacy folder holding `.uw`/`module_*.py` files). Prevents treating a non-existent or plain
/// parent folder as a workspace.
pub(super) fn is_project_folder(dir: &Path) -> bool {
    if !dir.is_dir() {
        return false;
    }
    if uw_core::project::has_entry_file(dir) {
        return true;
    }
    if dir.join(uw_core::project::UW_TOML_FILE).is_file() || dir.join("uw.lock").is_file() {
        return true;
    }
    let Ok(entries) = std::fs::read_dir(dir) else { return false };
    entries.flatten().any(|entry| {
        let path = entry.path();
        if path.is_dir() {
            return false;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("uw"))
            || (name.starts_with("module_") && name.ends_with(".py"))
    })
}

/// Every `.uw` file belonging to the project in `folder`: the entry file (`uw.toml` `entry`, else
/// `main.uw`) plus the non-entry project files from `uw_core::project::project_uw_files`. Sorted,
/// deduplicated and capped at [`MAX_PROJECT_UW_FILES`].
pub(super) fn workspace_uw_files(folder: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let entry = folder.join(uw_core::project::entry_file(folder));
    if entry.is_file() {
        out.push(entry);
    }
    for (_, path) in uw_core::project::project_uw_files(folder) {
        if out.len() >= MAX_PROJECT_UW_FILES {
            break;
        }
        out.push(path);
    }
    out.sort();
    out.dedup();
    out.truncate(MAX_PROJECT_UW_FILES.max(1));
    out
}

/// Project folders under one workspace root: the root itself when it is a project, otherwise
/// nested project folders (a directory holding its own entry file) found by a bounded walk, so a
/// workspace root containing several mods diagnoses each without descending into nested projects.
pub(super) fn discover_projects(root: &Path) -> Vec<PathBuf> {
    if !root.is_dir() {
        return Vec::new();
    }
    if uw_core::project::has_entry_file(root)
        || root.join(uw_core::project::UW_TOML_FILE).is_file()
        || root.join("uw.lock").is_file()
        || crate::core_build::is_core_project(root)
    {
        return vec![root.to_path_buf()];
    }
    let mut found: Vec<PathBuf> = Vec::new();
    let mut stack: Vec<(PathBuf, usize)> = vec![(root.to_path_buf(), 0)];
    while let Some((dir, depth)) = stack.pop() {
        if found.len() >= 64 {
            break;
        }
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        let mut children: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
        children.sort();
        for child in children {
            if !child.is_dir() {
                continue;
            }
            let name = child.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if name.starts_with('.') || matches!(name, "target" | "node_modules") {
                continue;
            }
            if uw_core::project::has_entry_file(&child)
                || child.join(uw_core::project::UW_TOML_FILE).is_file()
                || child.join("uw.lock").is_file()
            {
                found.push(child);
            } else if depth < 4 {
                stack.push((child, depth + 1));
            }
        }
    }
    found.sort();
    if found.is_empty() && is_project_folder(root) {
        found.push(root.to_path_buf());
    }
    found
}

/// A content fingerprint of a project folder (settings, lock file, entry and project `.uw`
/// files): unchanged projects reuse the cached diagnostics instead of spawning the checker again.
pub(super) fn project_fingerprint(folder: &Path) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    path_key(folder).hash(&mut hasher);
    for special in [uw_core::project::UW_TOML_FILE, "slots.lock"] {
        let path = folder.join(special);
        if let Ok(bytes) = std::fs::read(&path) {
            special.hash(&mut hasher);
            bytes.hash(&mut hasher);
        }
    }
    for file in workspace_uw_files(folder) {
        path_key(&file).hash(&mut hasher);
        match std::fs::read(&file) {
            Ok(bytes) => {
                1u8.hash(&mut hasher);
                bytes.hash(&mut hasher);
            }
            Err(_) => 0u8.hash(&mut hasher),
        }
    }
    hasher.finish()
}

/// One `uw check --json` line (before `summary`) as a `(file, diagnostic)` pair.
pub(super) fn parse_check_json(text: &str) -> Vec<(PathBuf, Diag)> {
    let mut out = Vec::new();
    for line in text.lines() {
        let Ok(value) = serde_json::from_str::<Value>(line) else { continue };
        if value.get("summary").is_some() {
            continue;
        }
        let Some(file) = value.get("file").and_then(Value::as_str) else { continue };
        let get = |key: &str, fallback: usize| {
            value.get(key).and_then(Value::as_u64).map(|n| n as usize).unwrap_or(fallback)
        };
        let line_no = get("line", 1).max(1);
        let column = get("column", 1).max(1);
        let end_line = get("end_line", line_no).max(line_no);
        let mut end_column = get("end_column", column).max(column);
        // A line-only warning (the checker reports it at 1..1) still needs a visible range.
        if end_line == line_no && end_column <= column {
            end_column = column + 1;
        }
        let mut message = value.get("message").and_then(Value::as_str).unwrap_or_default().to_owned();
        let help = value.get("help").and_then(Value::as_str).unwrap_or("");
        if !help.is_empty() {
            message.push('\n');
            message.push_str(help);
        }
        out.push((
            PathBuf::from(file),
            Diag {
                line: line_no,
                column,
                end_line,
                end_column,
                severity: if value.get("severity").and_then(Value::as_str) == Some("warning") { 2 } else { 1 },
                code: value.get("code").and_then(Value::as_str).unwrap_or_default().to_owned(),
                message,
            },
        ));
    }
    out
}

/// Runs `uw check --json <folder>` through this binary (`UW_NO_SELF_UPDATE=1` so the child never
/// tries to rebuild itself). When `cancel` is set the child process is killed promptly.
/// `None` means the checker could not be started or printed nothing; callers fall back to the
/// parse-only path.
pub(super) fn run_check_json(folder: &Path, cancel: Option<&AtomicBool>) -> Option<Vec<(PathBuf, Diag)>> {
    use std::io::Read;
    use std::process::{Command, Stdio};
    let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("uw"));
    let mut child = Command::new(exe)
        .args(["check", "--json"])
        .arg(folder)
        .env("UW_NO_SELF_UPDATE", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdout = child.stdout.take();
    let reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(pipe) = stdout.as_mut() {
            let _ = pipe.read_to_end(&mut buf);
        }
        buf
    });
    let mut cancelled = false;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {
                if cancel.is_some_and(|flag| flag.load(Ordering::SeqCst)) {
                    cancelled = true;
                    let _ = child.kill();
                    let _ = child.wait();
                    break;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(_) => {
                let _ = child.kill();
                break;
            }
        }
    }
    let buf = reader.join().unwrap_or_default();
    if cancelled {
        return Some(Vec::new());
    }
    let text = String::from_utf8_lossy(&buf);
    if text.trim().is_empty() {
        return None;
    }
    Some(parse_check_json(&text))
}

/// The default single-document provider: one `uw check --json` run over the document's project
/// folder, filtered to the document's file. Falls back to the in-memory parse when there is no
/// project folder or the checker cannot run.
pub(super) fn check_json_provider(path: &Path, buffer: Option<&str>) -> Vec<Diag> {
    let Some(folder) = super::project_folder_for(path) else {
        return parse_only_diag(path, buffer);
    };
    match run_check_json(&folder, None) {
        Some(entries) => entries
            .into_iter()
            .filter(|(file, _)| same_file(&file.display().to_string(), path))
            .map(|(_, diag)| diag)
            .collect(),
        None => parse_only_diag(path, buffer),
    }
}

/// The default workspace provider: one `uw check --json` run per project folder, grouped by
/// file and returned for every project file (clean files carry an empty list so stale
/// diagnostics clear). Reported files outside the scanned set are kept so their errors surface.
pub(super) fn check_workspace_provider(folder: &Path, cancel: &AtomicBool) -> Vec<(PathBuf, Vec<Diag>)> {
    let files = workspace_uw_files(folder);
    let Some(entries) = run_check_json(folder, Some(cancel)) else {
        return files
            .into_iter()
            .map(|file| {
                let diags = parse_only_diag(&file, None);
                (file, diags)
            })
            .collect();
    };
    let mut by_file: BTreeMap<String, (PathBuf, Vec<Diag>)> = BTreeMap::new();
    for (path, diag) in entries {
        let key = path_key(&path);
        by_file.entry(key).or_insert_with(|| (path.clone(), Vec::new())).1.push(diag);
    }
    let mut out = Vec::new();
    for file in files {
        let key = path_key(&file);
        if let Some((path, diags)) = by_file.remove(&key) {
            out.push((path, diags));
        } else {
            out.push((file, Vec::new()));
        }
    }
    for (_, (path, diags)) in by_file {
        out.push((path, diags));
    }
    out.sort_by(|a, b| path_key(&a.0).cmp(&path_key(&b.0)));
    out
}
