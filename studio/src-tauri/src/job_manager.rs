//! Managed background job registry for UW Studio.
//!
//! Replaces fire-and-forget process spawning with tracked jobs that support:
//! - Live status (`running`, `succeeded`, `failed`, `cancelled`) and stage updates
//! - Structured `uw-job-event` Tauri events + backwards-compatible `uw-log` lines
//! - Cooperative + process-tree cancellation (`cancel_job`)
//! - Parsing `uw build --json` NDJSON stage lines and plain Turkish/English progress output

use std::collections::VecDeque;
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tauri::{Emitter, State};

use crate::platform::{hide_window, locate_uw_inner};

const MAX_RETAINED_JOBS: usize = 40;

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct JobInfo {
    pub(crate) id: String,
    pub(crate) label: String,
    pub(crate) args: Vec<String>,
    pub(crate) cwd: Option<String>,
    /// `"running"` | `"succeeded"` | `"failed"` | `"cancelled"`
    pub(crate) status: String,
    pub(crate) stage: Option<String>,
    pub(crate) exit_code: Option<i32>,
    pub(crate) started_at_ms: u64,
    pub(crate) finished_at_ms: Option<u64>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct JobEvent {
    pub(crate) job_id: String,
    /// `"started"` | `"stage"` | `"log"` | `"finished"` | `"cancelled"`
    pub(crate) kind: String,
    pub(crate) label: String,
    pub(crate) line: Option<String>,
    pub(crate) stage: Option<String>,
    pub(crate) exit_code: Option<i32>,
}

struct RunningHandle {
    pid: Option<u32>,
    cancelled: Arc<AtomicBool>,
}

struct JobEntry {
    info: JobInfo,
    handle: Option<RunningHandle>,
}

pub(crate) struct JobRegistry {
    next_id: AtomicU64,
    entries: Mutex<VecDeque<JobEntry>>,
}

impl Default for JobRegistry {
    fn default() -> Self {
        Self {
            next_id: AtomicU64::new(1),
            entries: Mutex::new(VecDeque::new()),
        }
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Extract a concise Turkish progress stage from either `uw build --json`
/// NDJSON lines or plain-text CLI status lines.
pub(crate) fn parse_job_stage(line: &str) -> Option<String> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.starts_with('{') && trimmed.ends_with('}') {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed) {
            let raw = val
                .get("stage")
                .or_else(|| val.get("phase"))
                .or_else(|| val.get("step"))
                .or_else(|| val.get("event"))
                .and_then(|v| v.as_str());
            if let Some(s) = raw {
                return Some(normalize_stage_label(s));
            }
        }
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.contains("denetleniyor") || lower.starts_with("checking") || lower.contains("stage: check") {
        return Some("Denetleniyor".into());
    }
    if lower.contains("üretiliyor") || lower.contains("uretiliyor") || lower.contains("emitting") || lower.contains("lowering") {
        return Some("Üretiliyor".into());
    }
    if lower.contains("derleniyor") || lower.contains("compiling") || lower.contains("build_module") {
        return Some("Derleniyor".into());
    }
    if lower.contains("kuruluyor") || lower.contains("installing") || lower.contains("copying to modules") {
        return Some("Kuruluyor".into());
    }
    if lower.contains("test ediliyor") || lower.contains("running tests") {
        return Some("Test ediliyor".into());
    }
    if lower.contains("decompile") && (lower.contains("reading") || lower.contains("okunuyor")) {
        return Some("Okunuyor".into());
    }
    None
}

fn normalize_stage_label(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "check" | "checking" | "parse" | "resolve" => "Denetleniyor".into(),
        "emit" | "emitting" | "lower" | "lowering" | "generate" => "Üretiliyor".into(),
        "compile" | "compiling" | "kit" | "build" => "Derleniyor".into(),
        "install" | "installing" | "deploy" | "copy" => "Kuruluyor".into(),
        "test" | "testing" => "Test ediliyor".into(),
        "done" | "complete" | "completed" | "finished" | "ok" => "Tamamlandı".into(),
        other if !other.is_empty() => raw.trim().to_string(),
        _ => "Çalışıyor".into(),
    }
}

fn terminate_process(pid: u32) {
    #[cfg(windows)]
    {
        let mut cmd = Command::new("taskkill");
        cmd.args(["/PID", &pid.to_string(), "/T", "/F"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        hide_window(&mut cmd);
        let _ = cmd.status();
    }
    #[cfg(not(windows))]
    {
        let mut cmd = Command::new("kill");
        cmd.args(["-TERM", &pid.to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let _ = cmd.status();
    }
}

impl JobRegistry {
    pub(crate) fn create_job(
        &self,
        label: String,
        args: Vec<String>,
        cwd: Option<String>,
    ) -> Result<(JobInfo, Arc<AtomicBool>), String> {
        let seq = self.next_id.fetch_add(1, Ordering::Relaxed);
        let id = format!("job-{seq}");
        let cancelled = Arc::new(AtomicBool::new(false));
        let info = JobInfo {
            id,
            label,
            args,
            cwd,
            status: "running".into(),
            stage: Some("Başlatılıyor".into()),
            exit_code: None,
            started_at_ms: now_ms(),
            finished_at_ms: None,
        };
        let mut guard = self
            .entries
            .lock()
            .map_err(|e| format!("iş kaydı kilidi bozuldu: {e}"))?;
        guard.push_front(JobEntry {
            info: info.clone(),
            handle: Some(RunningHandle {
                pid: None,
                cancelled: Arc::clone(&cancelled),
            }),
        });
        while guard.len() > MAX_RETAINED_JOBS {
            if let Some(pos) = guard.iter().rposition(|e| e.info.status != "running") {
                guard.remove(pos);
            } else {
                break;
            }
        }
        Ok((info, cancelled))
    }

    pub(crate) fn attach_pid(&self, job_id: &str, pid: u32) {
        if let Ok(mut guard) = self.entries.lock() {
            if let Some(entry) = guard.iter_mut().find(|e| e.info.id == job_id) {
                if let Some(handle) = entry.handle.as_mut() {
                    handle.pid = Some(pid);
                    if handle.cancelled.load(Ordering::SeqCst) {
                        terminate_process(pid);
                    }
                }
            }
        }
    }

    pub(crate) fn set_stage(&self, job_id: &str, stage: String) {
        if let Ok(mut guard) = self.entries.lock() {
            if let Some(entry) = guard.iter_mut().find(|e| e.info.id == job_id) {
                entry.info.stage = Some(stage);
            }
        }
    }

    pub(crate) fn finish_job(&self, job_id: &str, exit_code: i32, was_cancelled: bool) {
        if let Ok(mut guard) = self.entries.lock() {
            if let Some(entry) = guard.iter_mut().find(|e| e.info.id == job_id) {
                entry.handle = None;
                entry.info.exit_code = Some(exit_code);
                entry.info.finished_at_ms = Some(now_ms());
                if was_cancelled {
                    entry.info.status = "cancelled".into();
                    entry.info.stage = Some("İptal edildi".into());
                } else if exit_code == 0 {
                    entry.info.status = "succeeded".into();
                    entry.info.stage = Some("Tamamlandı".into());
                } else {
                    entry.info.status = "failed".into();
                    entry.info.stage = Some(format!("Hata (çıkış {exit_code})"));
                }
            }
        }
    }

    pub(crate) fn cancel(&self, job_id: &str) -> Result<bool, String> {
        let target_pid = {
            let mut guard = self
                .entries
                .lock()
                .map_err(|e| format!("iş kaydı kilidi bozuldu: {e}"))?;
            let Some(entry) = guard.iter_mut().find(|e| e.info.id == job_id) else {
                return Ok(false);
            };
            if entry.info.status != "running" {
                return Ok(false);
            }
            entry.info.stage = Some("İptal ediliyor…".into());
            if let Some(handle) = entry.handle.as_ref() {
                handle.cancelled.store(true, Ordering::SeqCst);
                handle.pid
            } else {
                None
            }
        };
        if let Some(pid) = target_pid {
            terminate_process(pid);
        }
        Ok(true)
    }

    pub(crate) fn list(&self) -> Result<Vec<JobInfo>, String> {
        let guard = self
            .entries
            .lock()
            .map_err(|e| format!("iş kaydı kilidi bozuldu: {e}"))?;
        Ok(guard.iter().map(|e| e.info.clone()).collect())
    }

    pub(crate) fn clear_finished(&self) -> Result<(), String> {
        let mut guard = self
            .entries
            .lock()
            .map_err(|e| format!("iş kaydı kilidi bozuldu: {e}"))?;
        guard.retain(|e| e.info.status == "running");
        Ok(())
    }
}

fn infer_job_label(args: &[String]) -> String {
    match args.first().map(String::as_str) {
        Some("build") => "Derle".into(),
        Some("decompile") => "Decompile".into(),
        Some("test") => "Test".into(),
        Some("run") => "Oyunda Başlat".into(),
        Some("check") => "Kontrol".into(),
        Some(other) => format!("uw {other}"),
        None => "uw".into(),
    }
}

fn emit_event(app: &tauri::AppHandle, event: JobEvent) {
    let _ = app.emit("uw-job-event", event);
}

fn execute_tracked_job(
    registry: Arc<JobRegistry>,
    job_id: String,
    label: String,
    args: Vec<String>,
    cwd: Option<String>,
    cancelled: Arc<AtomicBool>,
    app: tauri::AppHandle,
) -> Result<i32, String> {
    emit_event(
        &app,
        JobEvent {
            job_id: job_id.clone(),
            kind: "started".into(),
            label: label.clone(),
            line: None,
            stage: Some("Başlatılıyor".into()),
            exit_code: None,
        },
    );

    let exe = match locate_uw_inner() {
        Ok(e) => e,
        Err(err) => {
            registry.finish_job(&job_id, -1, false);
            emit_event(
                &app,
                JobEvent {
                    job_id,
                    kind: "finished".into(),
                    label,
                    line: Some(err.clone()),
                    stage: Some("Başlatılamadı".into()),
                    exit_code: Some(-1),
                },
            );
            return Err(err);
        }
    };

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

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            let msg = format!("`{exe}` başlatılamadı: {e}");
            registry.finish_job(&job_id, -1, false);
            emit_event(
                &app,
                JobEvent {
                    job_id,
                    kind: "finished".into(),
                    label,
                    line: Some(msg.clone()),
                    stage: Some("Başlatılamadı".into()),
                    exit_code: Some(-1),
                },
            );
            return Err(msg);
        }
    };

    registry.attach_pid(&job_id, child.id());

    let mut threads = Vec::new();
    for stream in [
        child.stdout.take().map(|s| Box::new(s) as Box<dyn std::io::Read + Send>),
        child.stderr.take().map(|s| Box::new(s) as Box<dyn std::io::Read + Send>),
    ]
    .into_iter()
    .flatten()
    {
        let handle = app.clone();
        let reg = Arc::clone(&registry);
        let jid = job_id.clone();
        let lbl = label.clone();
        threads.push(std::thread::spawn(move || {
            for line in BufReader::new(stream).lines() {
                match line {
                    Ok(line) => {
                        if let Some(stage) = parse_job_stage(&line) {
                            reg.set_stage(&jid, stage.clone());
                            emit_event(
                                &handle,
                                JobEvent {
                                    job_id: jid.clone(),
                                    kind: "stage".into(),
                                    label: lbl.clone(),
                                    line: None,
                                    stage: Some(stage),
                                    exit_code: None,
                                },
                            );
                        }
                        let _ = handle.emit("uw-log", line.clone());
                        emit_event(
                            &handle,
                            JobEvent {
                                job_id: jid.clone(),
                                kind: "log".into(),
                                label: lbl.clone(),
                                line: Some(line),
                                stage: None,
                                exit_code: None,
                            },
                        );
                    }
                    Err(_) => break,
                }
            }
        }));
    }

    let status = child
        .wait()
        .map_err(|e| format!("`{exe}` beklenirken hata: {e}"))?;
    for thread in threads {
        let _ = thread.join();
    }

    let was_cancelled = cancelled.load(Ordering::SeqCst);
    let code = if was_cancelled {
        -1
    } else {
        status.code().unwrap_or(-1)
    };
    registry.finish_job(&job_id, code, was_cancelled);
    emit_event(
        &app,
        JobEvent {
            job_id,
            kind: if was_cancelled { "cancelled" } else { "finished" }.into(),
            label,
            line: None,
            stage: Some(if was_cancelled {
                "İptal edildi".into()
            } else if code == 0 {
                "Tamamlandı".into()
            } else {
                format!("Hata (çıkış {code})")
            }),
            exit_code: Some(code),
        },
    );
    Ok(code)
}

/// Start a managed background job and return its metadata immediately.
#[tauri::command]
pub(crate) fn start_job(
    label: Option<String>,
    args: Vec<String>,
    cwd: Option<String>,
    app: tauri::AppHandle,
    state: State<'_, Arc<JobRegistry>>,
) -> Result<JobInfo, String> {
    let resolved_label = label
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| infer_job_label(&args));
    let registry = Arc::clone(state.inner());
    let (info, cancelled) = registry.create_job(resolved_label.clone(), args.clone(), cwd.clone())?;
    let job_id = info.id.clone();
    std::thread::spawn(move || {
        let _ = execute_tracked_job(registry, job_id, resolved_label, args, cwd, cancelled, app);
    });
    Ok(info)
}

/// Cancel a running background job by ID. Returns `true` if cancellation was signalled.
#[tauri::command]
pub(crate) fn cancel_job(
    job_id: String,
    state: State<'_, Arc<JobRegistry>>,
) -> Result<bool, String> {
    state.cancel(&job_id)
}

/// List currently active and recently finished background jobs.
#[tauri::command]
pub(crate) fn list_jobs(state: State<'_, Arc<JobRegistry>>) -> Result<Vec<JobInfo>, String> {
    state.list()
}

/// Remove completed/failed/cancelled jobs from the list.
#[tauri::command]
pub(crate) fn clear_finished_jobs(state: State<'_, Arc<JobRegistry>>) -> Result<(), String> {
    state.clear_finished()
}

/// Backwards-compatible awaiting job runner (`uw <args>`) registered inside
/// `JobRegistry` so the StatusBar can display live stages and cancel it.
#[tauri::command]
pub(crate) async fn run_job(
    args: Vec<String>,
    cwd: Option<String>,
    app: tauri::AppHandle,
    state: State<'_, Arc<JobRegistry>>,
) -> Result<i32, String> {
    let label = infer_job_label(&args);
    let registry = Arc::clone(state.inner());
    let (info, cancelled) = registry.create_job(label.clone(), args.clone(), cwd.clone())?;
    let job_id = info.id;
    tauri::async_runtime::spawn_blocking(move || {
        execute_tracked_job(registry, job_id, label, args, cwd, cancelled, app)
    })
    .await
    .map_err(|e| format!("job task panicked: {e}"))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_stage_from_ndjson_and_text() {
        assert_eq!(
            parse_job_stage(r#"{"stage":"check","files":12}"#).as_deref(),
            Some("Denetleniyor")
        );
        assert_eq!(
            parse_job_stage(r#"{"phase":"emit"}"#).as_deref(),
            Some("Üretiliyor")
        );
        assert_eq!(
            parse_job_stage(r#"{"step":"compile"}"#).as_deref(),
            Some("Derleniyor")
        );
        assert_eq!(
            parse_job_stage(r#"{"event":"install"}"#).as_deref(),
            Some("Kuruluyor")
        );
        assert_eq!(
            parse_job_stage("Denetleniyor: main.uw").as_deref(),
            Some("Denetleniyor")
        );
        assert_eq!(
            parse_job_stage("Compiling module_scripts.py...").as_deref(),
            Some("Derleniyor")
        );
        assert_eq!(parse_job_stage("plain log output"), None);
    }

    #[test]
    fn registry_lifecycle_tracks_stage_finish_and_clear() {
        let reg = JobRegistry::default();
        let (job, _) = reg
            .create_job("Derle".into(), vec!["build".into()], None)
            .expect("create");
        assert_eq!(job.status, "running");
        reg.set_stage(&job.id, "Derleniyor".into());
        let listed = reg.list().expect("list");
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].stage.as_deref(), Some("Derleniyor"));

        reg.finish_job(&job.id, 0, false);
        let listed = reg.list().expect("list after finish");
        assert_eq!(listed[0].status, "succeeded");
        assert_eq!(listed[0].exit_code, Some(0));
        assert!(listed[0].finished_at_ms.is_some());

        reg.clear_finished().expect("clear");
        assert!(reg.list().expect("list empty").is_empty());
    }

    #[test]
    fn cancel_is_idempotent_and_marks_flag() {
        let reg = JobRegistry::default();
        assert!(!reg.cancel("job-999").expect("unknown cancel"));

        let (job, flag) = reg
            .create_job("Test".into(), vec!["test".into()], None)
            .expect("create");
        assert!(!flag.load(Ordering::SeqCst));
        assert!(reg.cancel(&job.id).expect("cancel running"));
        assert!(flag.load(Ordering::SeqCst));

        reg.finish_job(&job.id, -1, true);
        assert!(!reg.cancel(&job.id).expect("cancel finished is false"));
        let listed = reg.list().expect("list");
        assert_eq!(listed[0].status, "cancelled");
    }

    #[test]
    fn registry_caps_finished_history() {
        let reg = JobRegistry::default();
        for i in 0..(MAX_RETAINED_JOBS + 10) {
            let (job, _) = reg
                .create_job(format!("Job {i}"), vec!["check".into()], None)
                .expect("create");
            reg.finish_job(&job.id, 0, false);
        }
        assert_eq!(reg.list().expect("list").len(), MAX_RETAINED_JOBS);
    }
}
