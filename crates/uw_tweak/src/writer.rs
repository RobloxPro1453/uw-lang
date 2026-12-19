//! Atomic writer, per-tool backups (`.uw-studio/backups/tweak/` + `manifest.json`,
//! last 20 per file), TOCTOU guard and external override conflict scan.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uw_core::native_lock::NativeLock;

use crate::error::TweakError;
use crate::generator::{Generated, TemplateUse};
use crate::template::Templates;

/// Tool folder inside `.uw-studio/backups/` (shared backup rule for all studios).
pub const BACKUP_TOOL: &str = "tweak";
/// Backup manifest file name inside the tool folder.
pub const BACKUP_MANIFEST: &str = "manifest.json";
/// Maximum retained backups per original file.
pub const MAX_BACKUPS_PER_FILE: usize = 20;

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct BackupEntry {
    pub file: String,
    pub original: String,
    pub created_at: String,
    pub bytes: u64,
    pub sha256: String,
}

#[derive(Debug, Clone)]
pub struct BackupManager {
    dir: PathBuf,
    manifest: PathBuf,
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    let mut out = String::with_capacity(64);
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

/// Formats Unix seconds as `(YYYYMMDD_HHMMSS, YYYY-MM-DDTHH:MM:SSZ)` in UTC.
fn format_unix(secs: u64) -> (String, String) {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    if month <= 2 {
        year += 1;
    }
    let hour = rem / 3_600;
    let minute = (rem % 3_600) / 60;
    let second = rem % 60;
    (
        format!("{year:04}{month:02}{day:02}_{hour:02}{minute:02}{second:02}"),
        format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z"),
    )
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

impl BackupManager {
    pub fn new(project_root: &Path) -> BackupManager {
        let dir = project_root.join(".uw-studio").join("backups").join(BACKUP_TOOL);
        let manifest = dir.join(BACKUP_MANIFEST);
        BackupManager { dir, manifest }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn manifest_path(&self) -> &Path {
        &self.manifest
    }

    /// Reads the manifest; a missing manifest is empty, a corrupt one is an error.
    pub fn list(&self) -> Result<Vec<BackupEntry>, TweakError> {
        match fs::read(&self.manifest) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| {
                TweakError::Backup(format!(
                    "manifest {} is not valid JSON: {e}",
                    self.manifest.display()
                ))
            }),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(err) => Err(TweakError::Backup(format!(
                "cannot read {}: {err}",
                self.manifest.display()
            ))),
        }
    }

    fn save_manifest(&self, entries: &[BackupEntry]) -> Result<(), TweakError> {
        let mut text = serde_json::to_string_pretty(entries)
            .map_err(|e| TweakError::Backup(format!("serialize manifest: {e}")))?;
        text.push('\n');
        atomic_write(&self.manifest, text.as_bytes())
            .map_err(|e| TweakError::Backup(format!("write manifest: {e}")))
    }

    /// Takes a timestamped backup now (UTC).
    pub fn backup(&self, original_rel: &str, content: &[u8]) -> Result<BackupEntry, TweakError> {
        self.backup_at(original_rel, content, now_secs())
    }

    /// Deterministic backup for a given Unix second (tests use fixed times).
    pub fn backup_at(
        &self,
        original_rel: &str,
        content: &[u8],
        now_secs: u64,
    ) -> Result<BackupEntry, TweakError> {
        fs::create_dir_all(&self.dir).map_err(|e| {
            TweakError::Backup(format!("create {}: {e}", self.dir.display()))
        })?;
        let mut entries = self.list()?;
        let original = original_rel.replace('\\', "/");
        let (compact, iso) = format_unix(now_secs);
        let original_path = Path::new(&original);
        let stem = original_path
            .file_stem()
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("denge");
        let ext = original_path.extension().and_then(|s| s.to_str()).unwrap_or("uw");
        let mut suffix = 0u32;
        let file = loop {
            let candidate = if suffix == 0 {
                format!("{stem}_{compact}.{ext}")
            } else {
                format!("{stem}_{compact}_{suffix}.{ext}")
            };
            if !self.dir.join(&candidate).exists() && !entries.iter().any(|e| e.file == candidate) {
                break candidate;
            }
            suffix += 1;
        };
        let dest = self.dir.join(&file);
        atomic_write(&dest, content)
            .map_err(|e| TweakError::Backup(format!("write backup {}: {e}", dest.display())))?;
        let entry = BackupEntry {
            file,
            original: original.clone(),
            created_at: iso,
            bytes: content.len() as u64,
            sha256: sha256_hex(content),
        };
        entries.push(entry.clone());
        // Keep only the newest MAX_BACKUPS_PER_FILE entries for this original file.
        let mut seen = 0usize;
        let mut removed: Vec<BackupEntry> = Vec::new();
        let mut kept: Vec<BackupEntry> = Vec::with_capacity(entries.len());
        for e in entries.into_iter().rev() {
            if e.original == original {
                seen += 1;
                if seen > MAX_BACKUPS_PER_FILE {
                    removed.push(e);
                    continue;
                }
            }
            kept.push(e);
        }
        kept.reverse();
        self.save_manifest(&kept)?;
        for old in removed {
            let _ = fs::remove_file(self.dir.join(&old.file));
        }
        Ok(entry)
    }

    /// Reads a backup file's bytes by its manifest file name.
    pub fn read_backup(&self, file: &str) -> Result<Vec<u8>, TweakError> {
        fs::read(self.dir.join(file)).map_err(|e| {
            TweakError::Backup(format!("read backup '{}': {e}", self.dir.join(file).display()))
        })
    }
}

/// Test hook to simulate a crash before the atomic rename without touching disk code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[doc(hidden)]
pub enum AtomicFault {
    None,
    BeforeRename,
}

/// Writes `bytes` atomically: temp file in the same directory, `sync_all`, rename over
/// `path`; on any failure the temp file is removed and the target keeps its old bytes.
pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), TweakError> {
    atomic_write_with_fault(path, bytes, AtomicFault::None)
}

/// Same as [`atomic_write`] with optional injected pre-rename failure (tests only).
#[doc(hidden)]
pub fn atomic_write_with_fault(path: &Path, bytes: &[u8], fault: AtomicFault) -> Result<(), TweakError> {
    let parent = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent).map_err(|e| TweakError::AtomicWriteFailed {
        path: path.display().to_string(),
        reason: format!("create parent {}: {e}", parent.display()),
    })?;
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| TweakError::AtomicWriteFailed {
            path: path.display().to_string(),
            reason: "path has no file name".into(),
        })?;
    for _ in 0..100 {
        let n = TEMP_COUNTER.fetch_add(1, Ordering::SeqCst);
        let candidate = parent.join(format!(
            ".{file_name}.tmp-{}-{n}",
            std::process::id()
        ));
        match OpenOptions::new().write(true).create_new(true).open(&candidate) {
            Ok(mut file) => {
                let temp = candidate;
                let result = (|| -> Result<(), String> {
                    file.write_all(bytes).map_err(|e| format!("write temp: {e}"))?;
                    file.sync_all().map_err(|e| format!("sync temp: {e}"))?;
                    drop(file);
                    if fault == AtomicFault::BeforeRename {
                        return Err("injected failure before rename".into());
                    }
                    fs::rename(&temp, path).map_err(|e| format!("rename over target: {e}"))?;
                    Ok(())
                })();
                if let Err(reason) = result {
                    let _ = fs::remove_file(&temp);
                    return Err(TweakError::AtomicWriteFailed {
                        path: path.display().to_string(),
                        reason,
                    });
                }
                // Best-effort directory sync (ignored where the OS refuses to open a directory).
                if let Ok(dir) = fs::File::open(parent) {
                    let _ = dir.sync_all();
                }
                return Ok(());
            }
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(err) => {
                return Err(TweakError::AtomicWriteFailed {
                    path: path.display().to_string(),
                    reason: format!("create temp: {err}"),
                })
            }
        }
    }
    Err(TweakError::AtomicWriteFailed {
        path: path.display().to_string(),
        reason: "could not allocate a unique temp file name".into(),
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalConflict {
    pub file: String,
    pub line: usize,
    pub target: String,
}

fn collect_uw_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), TweakError> {
    let entries = fs::read_dir(dir).map_err(|e| TweakError::Io(format!("read {}: {e}", dir.display())))?;
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        let file_type = match entry.file_type() {
            Ok(t) => t,
            Err(_) => continue,
        };
        if file_type.is_dir() {
            if name.starts_with('.') || name == "target" || name == "node_modules" {
                continue;
            }
            collect_uw_files(&path, out)?;
        } else if file_type.is_file() && path.extension().is_some_and(|ext| ext == "uw") {
            out.push(path);
        }
    }
    Ok(())
}

/// Scans the project's `.uw` files (except `target_rel`) for `override <target>` lines
/// naming any of `targets` (e.g. `script.game_get_troop_wage`).
pub fn scan_external_overrides(
    project_root: &Path,
    target_rel: &str,
    targets: &[String],
) -> Result<Vec<ExternalConflict>, TweakError> {
    if targets.is_empty() {
        return Ok(Vec::new());
    }
    let target_norm = target_rel.replace('\\', "/");
    let mut files = Vec::new();
    if project_root.is_dir() {
        collect_uw_files(project_root, &mut files)?;
    }
    files.sort();
    let mut conflicts = Vec::new();
    for path in files {
        let rel = path
            .strip_prefix(project_root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        if rel == target_norm {
            continue;
        }
        let text = match fs::read(&path) {
            Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
            Err(_) => continue,
        };
        for (index, raw) in text.lines().enumerate() {
            let line = raw.trim();
            if line.starts_with("//") {
                continue;
            }
            let Some(rest) = line.strip_prefix("override") else {
                continue;
            };
            if !rest.starts_with(char::is_whitespace) {
                continue;
            }
            let token: String = rest
                .trim_start()
                .chars()
                .take_while(|c| !c.is_whitespace() && *c != '{' && *c != '(')
                .collect();
            if targets.iter().any(|t| t == &token) {
                conflicts.push(ExternalConflict {
                    file: rel.clone(),
                    line: index + 1,
                    target: token,
                });
            }
        }
    }
    Ok(conflicts)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplyResult {
    pub path: PathBuf,
    pub backup: Option<BackupEntry>,
    pub bytes_written: usize,
    pub created: bool,
}

/// The safe writer used by Studio and CLI: stale/lock checks, external override scan,
/// TOCTOU comparison, backup before overwrite and atomic rename.
pub struct Writer<'a> {
    pub project_root: &'a Path,
    pub templates: &'a Templates,
    pub kit_dir: Option<&'a Path>,
    pub native_lock: Option<&'a NativeLock>,
}

impl<'a> Writer<'a> {
    pub fn new(
        project_root: &'a Path,
        templates: &'a Templates,
        kit_dir: Option<&'a Path>,
        native_lock: Option<&'a NativeLock>,
    ) -> Writer<'a> {
        Writer { project_root, templates, kit_dir, native_lock }
    }

    /// Refuses if any used template's kit span or `native.lock` fingerprint is stale.
    pub fn check_stale(&self, used: &[TemplateUse]) -> Result<(), TweakError> {
        for usage in used {
            let template = self.templates.get(&usage.name).ok_or_else(|| {
                TweakError::Template(format!("unknown template '{}' in generated plan", usage.name))
            })?;
            let reasons = template.stale_reasons(self.kit_dir, self.native_lock);
            if !reasons.is_empty() {
                return Err(TweakError::StaleTemplate {
                    template: template.name.clone(),
                    reasons: reasons.iter().map(|r| r.to_string()).collect(),
                });
            }
        }
        Ok(())
    }

    /// Refuses if another `.uw` file (other than the target) already overrides a target
    /// this plan writes.
    pub fn check_external(&self, target_rel: &str, used: &[TemplateUse]) -> Result<(), TweakError> {
        let targets: Vec<String> = used.iter().map(|u| u.kit_target.clone()).collect();
        let conflicts = scan_external_overrides(self.project_root, target_rel, &targets)?;
        if let Some(first) = conflicts.first() {
            return Err(TweakError::ExternalOverride {
                file: first.file.clone(),
                line: first.line,
                target: first.target.clone(),
            });
        }
        Ok(())
    }

    /// Applies a generated plan to `target_rel` (e.g. `ayarlar/denge.uw`).
    ///
    /// `expected_before` is the bytes the caller read when it loaded the grid (`None` means
    /// the file did not exist then). If the file on disk now differs (or appeared /
    /// disappeared) the write stops with [`TweakError::ConcurrentModification`].
    pub fn apply(
        &self,
        target_rel: &str,
        generated: &Generated,
        expected_before: Option<&[u8]>,
    ) -> Result<ApplyResult, TweakError> {
        self.check_stale(&generated.templates)?;
        self.check_external(target_rel, &generated.templates)?;
        let path = self.project_root.join(target_rel);
        let current = match fs::read(&path) {
            Ok(bytes) => Some(bytes),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => None,
            Err(err) => {
                return Err(TweakError::Io(format!(
                    "read {}: {err}",
                    path.display()
                )))
            }
        };
        let matches = match (expected_before, &current) {
            (None, None) => true,
            (Some(expected), Some(actual)) => expected == actual.as_slice(),
            _ => false,
        };
        if !matches {
            return Err(TweakError::ConcurrentModification {
                path: path.display().to_string(),
            });
        }
        let mut backup = None;
        if let Some(bytes) = &current {
            let manager = BackupManager::new(self.project_root);
            backup = Some(manager.backup(target_rel, bytes)?);
        }
        atomic_write(&path, generated.source.as_bytes())?;
        Ok(ApplyResult {
            path,
            backup,
            bytes_written: generated.source.len(),
            created: current.is_none(),
        })
    }
}
