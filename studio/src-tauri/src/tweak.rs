//! Game Settings (Oyun Ayarları) backend for Studio (S29b).
//!
//! Thin Tauri bridge over `uw_tweak`: the embedded 491-record catalog
//! (`tweak-catalog/ayarlar-1171.json`), its UW templates, the fail-closed
//! generator and the safe writer (`ayarlar/denge.uw`, atomic rename, backup
//! manifest under `.uw-studio/backups/tweak/`, last 20 per file, TOCTOU and
//! external override checks). The backend additionally keeps `main.uw` importing
//! `ayarlar.denge` (atomic + backed up, rolled back if the target write fails),
//! lists backups and restores one with a checksum check and pre-restore backup.
//!
//! Only `.uw` sources inside the open project are written. The kit folder
//! (`Module_system 1.171/`) and generated `records/` are never touched.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};
use uw_core::native_lock::NativeLock;
use uw_tweak::writer::scan_external_overrides;
use uw_tweak::{
    generate, read_assignments, BackupEntry, BackupManager, Catalog, Generated, StaleReason,
    Template, TemplateStatus, Templates, TweakError, Writer,
};

const TARGET_REL: &str = "ayarlar/denge.uw";
const MAIN_REL: &str = "main.uw";
const KIT_DIR_NAME: &str = "Module_system 1.171";

// ---------------------------------------------------------------------------
// Paths, kit and native.lock
// ---------------------------------------------------------------------------

fn resolve_root(root: &str) -> Result<PathBuf, String> {
    let given = PathBuf::from(root);
    if !given.is_dir() {
        return Err(format!("project folder not found: {}", given.display()));
    }
    given
        .canonicalize()
        .map_err(|e| format!("project folder could not be resolved ({}): {e}", given.display()))
}

fn kit_candidate(base: &Path) -> Option<PathBuf> {
    let dir = base.join(KIT_DIR_NAME);
    dir.join("module_scripts.py").is_file().then_some(dir)
}

/// Resolves the 1.171 Module System kit folder: `UW_KIT`, the project folder,
/// then ancestors of the running executable and the current directory.
fn find_kit_dir(root: &Path) -> Option<PathBuf> {
    if let Some(env_kit) = std::env::var_os("UW_KIT").filter(|v| !v.is_empty()) {
        let p = PathBuf::from(env_kit);
        if p.join("module_scripts.py").is_file() {
            return Some(p);
        }
    }
    if let Some(found) = kit_candidate(root) {
        return Some(found);
    }
    if let Ok(exe) = std::env::current_exe() {
        for anc in exe.ancestors().skip(1).take(8) {
            if let Some(found) = kit_candidate(anc) {
                return Some(found);
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        for anc in cwd.ancestors().take(8) {
            if let Some(found) = kit_candidate(anc) {
                return Some(found);
            }
        }
    }
    None
}

enum LockState {
    Missing,
    Ok(NativeLock),
    Invalid(String),
}

fn load_native_lock(root: &Path) -> LockState {
    let path = root.join("native.lock");
    match fs::read_to_string(&path) {
        Ok(text) => match NativeLock::parse(&text) {
            Ok(lock) => LockState::Ok(lock),
            Err(e) => LockState::Invalid(e),
        },
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => LockState::Missing,
        Err(err) => LockState::Invalid(format!("cannot read native.lock: {err}")),
    }
}

fn lock_json(state: &LockState) -> Value {
    match state {
        LockState::Missing => json!({ "state": "missing" }),
        LockState::Ok(_) => json!({ "state": "ok" }),
        LockState::Invalid(message) => json!({ "state": "invalid", "message": message }),
    }
}

fn lock_reason_json(reason: &StaleReason) -> String {
    reason.to_string()
}

fn template_json(t: &Template, kit: Option<&Path>, lock: &LockState) -> Value {
    let kit_reasons: Vec<String> = match kit {
        Some(dir) => t
            .stale_against_kit(dir)
            .iter()
            .map(lock_reason_json)
            .collect(),
        None => Vec::new(),
    };
    let lock_reasons: Vec<String> = match lock {
        LockState::Ok(l) => t
            .stale_against_lock(l)
            .iter()
            .map(lock_reason_json)
            .collect(),
        _ => Vec::new(),
    };
    json!({
        "name": t.name,
        "file": t.file,
        "uwForm": t.uw_form,
        "status": match t.status {
            TemplateStatus::Enabled => "enabled",
            TemplateStatus::DisabledPendingE6 => "disabled_pending_e6",
        },
        "disabledReason": t.disabled_reason,
        "kitTarget": t.kit_target,
        "kitSpan": t.kit_span,
        "placeholders": t.placeholders,
        "nativeLock": {
            "table": t.native_lock.table,
            "id": t.native_lock.id,
            "fingerprint": t.native_lock.fingerprint,
        },
        "kitStaleReasons": kit_reasons,
        "lockStaleReasons": lock_reasons,
        "body": t.body,
    })
}

// ---------------------------------------------------------------------------
// Error mapping (structured JSON stays English; the UI localizes by `kind`)
// ---------------------------------------------------------------------------

fn tweak_error_json(e: &TweakError) -> Value {
    let message = e.to_string();
    match e {
        TweakError::Catalog(_) => json!({ "kind": "catalog", "message": message }),
        TweakError::Template(_) => json!({ "kind": "template", "message": message }),
        TweakError::UnknownSetting(id) => {
            json!({ "kind": "unknown_setting", "message": message, "id": id })
        }
        TweakError::ReadOnly { id, safety } => {
            json!({ "kind": "read_only", "message": message, "id": id, "safety": safety })
        }
        TweakError::OutOfRange { id, value, min, max, step } => json!({
            "kind": "out_of_range",
            "message": message,
            "id": id,
            "value": value,
            "min": min,
            "max": max,
            "step": step,
        }),
        TweakError::MissingTemplate { id } => {
            json!({ "kind": "missing_template", "message": message, "id": id })
        }
        TweakError::TemplateDisabled { template, reason } => json!({
            "kind": "template_disabled",
            "message": message,
            "template": template,
            "reason": reason,
        }),
        TweakError::Conflict { target, settings } => json!({
            "kind": "conflict",
            "message": message,
            "target": target,
            "settings": settings,
        }),
        TweakError::TargetMismatch { id, setting_target, template_target } => json!({
            "kind": "target_mismatch",
            "message": message,
            "id": id,
            "settingTarget": setting_target,
            "templateTarget": template_target,
        }),
        TweakError::StaleTemplate { template, reasons } => json!({
            "kind": "stale_template",
            "message": message,
            "template": template,
            "reasons": reasons,
        }),
        TweakError::ExternalOverride { file, line, target } => json!({
            "kind": "external_override",
            "message": message,
            "file": file,
            "line": line,
            "target": target,
        }),
        TweakError::ConcurrentModification { path } => json!({
            "kind": "concurrent_modification",
            "message": message,
            "path": path,
        }),
        TweakError::Readback(m) => json!({ "kind": "readback", "message": message, "detail": m }),
        TweakError::Backup(m) => json!({ "kind": "backup", "message": message, "detail": m }),
        TweakError::Io(m) => json!({ "kind": "io", "message": message, "detail": m }),
        TweakError::AtomicWriteFailed { path, reason } => json!({
            "kind": "atomic_write_failed",
            "message": message,
            "path": path,
            "reason": reason,
        }),
    }
}

fn error_reply(e: &TweakError) -> Value {
    json!({ "ok": false, "error": tweak_error_json(e) })
}

fn simple_error(kind: &str, message: &str) -> Value {
    json!({ "ok": false, "error": { "kind": kind, "message": message } })
}

// ---------------------------------------------------------------------------
// Catalog helpers
// ---------------------------------------------------------------------------

struct Base {
    catalog: Catalog,
    templates: Templates,
}

fn base() -> Result<Base, String> {
    let catalog = Catalog::builtin().map_err(|e| format!("catalog: {e}"))?;
    let templates = Templates::builtin().map_err(|e| format!("templates: {e}"))?;
    Ok(Base { catalog, templates })
}

fn counts_json(catalog: &Catalog, templates: &Templates) -> Value {
    let c = catalog.counts();
    let enabled = templates.all().iter().filter(|t| t.is_enabled()).count();
    let writable = catalog
        .settings
        .iter()
        .filter(|s| {
            s.is_editable()
                && s.uw_template
                    .as_deref()
                    .and_then(|name| templates.get(name))
                    .is_some_and(|t| t.is_enabled())
        })
        .count();
    json!({
        "g": c.g,
        "r": c.r,
        "d": c.d,
        "unverified": c.unverified,
        "kitLine": c.kit_line,
        "catalogMismatch": c.catalog_mismatch,
        "verified": c.kit_line + c.catalog_mismatch,
        "total": catalog.settings.len(),
        "enabledTemplates": enabled,
        "writableNow": writable,
    })
}

fn generated_json(g: &Generated) -> Value {
    let templates: Vec<Value> = g
        .templates
        .iter()
        .map(|u| {
            json!({
                "name": u.name,
                "kitTarget": u.kit_target,
                "kitSpan": u.kit_span,
                "changedSettings": u.changed_settings,
                "values": u.values,
            })
        })
        .collect();
    json!({
        "source": g.source,
        "changed": g.changed,
        "skeleton": g.skeleton,
        "templates": templates,
    })
}

fn backups_json(manager: &BackupManager, catalog: &Catalog) -> Result<Vec<Value>, TweakError> {
    let mut entries = manager.list()?;
    entries.reverse();
    let mut out = Vec::with_capacity(entries.len());
    for e in entries {
        let mut v = serde_json::to_value(&e).unwrap_or(Value::Null);
        if e.original == TARGET_REL {
            // Enrich denge.uw backups with the assignment summary for the restore list.
            let summary = manager
                .read_backup(&e.file)
                .ok()
                .and_then(|bytes| String::from_utf8(bytes).ok())
                .and_then(|text| read_assignments(&text, catalog).ok());
            match summary {
                Some(map) => {
                    v["settingCount"] = json!(map.len());
                    v["assignments"] = json!(map);
                }
                None => {
                    v["settingCount"] = Value::Null;
                    v["assignments"] = Value::Null;
                }
            }
        }
        out.push(v);
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// main.uw import line
// ---------------------------------------------------------------------------

fn imports_denge(text: &str) -> bool {
    for line in text.lines() {
        let t = line.trim();
        let Some(rest) = t.strip_prefix("import") else {
            continue;
        };
        if !rest.starts_with(char::is_whitespace) {
            continue;
        }
        let module = rest.trim_start().split_whitespace().next().unwrap_or("");
        if module == "ayarlar.denge" {
            return true;
        }
    }
    false
}

/// Inserts `import ayarlar.denge` after the last existing `import` line (or at
/// the top), preserving BOM and the file's line ending style.
fn add_denge_import(text: &str) -> String {
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let bom = if text.starts_with('\u{feff}') { 3 } else { 0 };
    let bytes = text.as_bytes();
    let mut pos = bom;
    // (insert_at, needs_trailing_newline_before_insert)
    let mut last_import: Option<(usize, bool)> = None;
    while pos < bytes.len() {
        let start = pos;
        while pos < bytes.len() && bytes[pos] != b'\n' {
            pos += 1;
        }
        let content_end = if pos > start && bytes[pos - 1] == b'\r' { pos - 1 } else { pos };
        let content = &text[start..content_end];
        let trimmed = content.trim();
        if trimmed.starts_with("import ") && !trimmed.starts_with("//") {
            if pos < bytes.len() {
                last_import = Some((pos + 1, false));
            } else {
                last_import = Some((content_end, true));
            }
        }
        if pos < bytes.len() {
            pos += 1;
        }
    }
    let line = format!("import ayarlar.denge{nl}");
    match last_import {
        Some((at, true)) => {
            let mut out = String::with_capacity(text.len() + line.len() + nl.len());
            out.push_str(&text[..at]);
            out.push_str(nl);
            out.push_str(&line);
            out.push_str(&text[at..]);
            out
        }
        Some((at, false)) => {
            let mut out = String::with_capacity(text.len() + line.len());
            out.push_str(&text[..at]);
            out.push_str(&line);
            out.push_str(&text[at..]);
            out
        }
        None => {
            let mut out = String::with_capacity(text.len() + line.len());
            out.push_str(&text[..bom]);
            out.push_str(&line);
            out.push_str(&text[bom..]);
            out
        }
    }
}

fn read_optional(path: &Path) -> Result<Option<Vec<u8>>, String> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(format!("read {}: {err}", path.display())),
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    crate::map_backups::sha256_hex_bytes(bytes)
}

// ---------------------------------------------------------------------------
// Relative `.uw` guard (backup restore)
// ---------------------------------------------------------------------------

fn normalize_rel_uw(rel: &str) -> Result<String, String> {
    let norm = rel.replace('\\', "/");
    let norm = norm.trim_start_matches("./").to_string();
    if norm.trim().is_empty() || norm.starts_with('/') || norm.contains(':') {
        return Err(format!("invalid relative path: {rel}"));
    }
    let parts: Vec<&str> = norm.split('/').collect();
    for part in &parts {
        if part.is_empty() || *part == "." || *part == ".." {
            return Err(format!("invalid relative path: {rel}"));
        }
        if part.starts_with('.') {
            return Err(format!("hidden folders/files cannot be written: {rel}"));
        }
    }
    if parts.first().is_some_and(|p| p.eq_ignore_ascii_case("records")) {
        return Err(format!("`records/` is generated output and cannot be written: {rel}"));
    }
    if !norm.to_ascii_lowercase().ends_with(".uw") {
        return Err(format!("only `.uw` project files can be written: {rel}"));
    }
    Ok(parts.join("/"))
}

fn resolve_uw_rel(canon_root: &Path, rel: &str) -> Result<(String, PathBuf), String> {
    let norm = normalize_rel_uw(rel)?;
    let path = canon_root.join(norm.replace('/', std::path::MAIN_SEPARATOR_STR));
    let path_str = path.to_string_lossy().into_owned();
    crate::platform::ensure_write_allowed(&path_str)?;
    let mut probe = path.clone();
    loop {
        if probe.exists() {
            let cp = probe
                .canonicalize()
                .map_err(|e| format!("{}: {e}", probe.display()))?;
            if !cp.starts_with(canon_root) {
                return Err(format!("file is outside the project folder: {rel}"));
            }
            break;
        }
        match probe.parent() {
            Some(p) if p != probe => probe = p.to_path_buf(),
            _ => return Err(format!("file path could not be resolved: {rel}")),
        }
    }
    Ok((norm, path))
}

// ---------------------------------------------------------------------------
// Load (catalog + templates + project state)
// ---------------------------------------------------------------------------

fn main_import_state(root: &Path) -> (Value, Option<Vec<u8>>) {
    let path = root.join(MAIN_REL);
    match read_optional(&path) {
        Ok(Some(bytes)) => {
            let text = String::from_utf8_lossy(&bytes).into_owned();
            let imported = imports_denge(&text);
            (
                json!({
                    "file": MAIN_REL,
                    "exists": true,
                    "imported": imported,
                    "line": if imported { import_line_number(&text) } else { Value::Null },
                }),
                Some(bytes),
            )
        }
        Ok(None) => (
            json!({ "file": MAIN_REL, "exists": false, "imported": false, "line": Value::Null }),
            None,
        ),
        Err(message) => (
            json!({ "file": MAIN_REL, "exists": false, "imported": false, "line": Value::Null, "error": message }),
            None,
        ),
    }
}

fn import_line_number(text: &str) -> Value {
    for (i, line) in text.lines().enumerate() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("import") {
            if rest.starts_with(char::is_whitespace) {
                let module = rest.trim_start().split_whitespace().next().unwrap_or("");
                if module == "ayarlar.denge" {
                    return json!(i + 1);
                }
            }
        }
    }
    Value::Null
}

fn all_template_targets(templates: &Templates) -> Vec<String> {
    let mut set = BTreeSet::new();
    for t in templates.all() {
        set.insert(t.kit_target.clone());
    }
    set.into_iter().collect()
}

fn external_conflicts_json(root: &Path, templates: &Templates) -> Vec<Value> {
    let targets = all_template_targets(templates);
    match scan_external_overrides(root, TARGET_REL, &targets) {
        Ok(list) => list
            .into_iter()
            .map(|c| json!({ "file": c.file, "line": c.line, "target": c.target }))
            .collect(),
        Err(_) => Vec::new(),
    }
}

pub(crate) fn tweak_load_at(root: &str, kit_override: Option<Option<&Path>>) -> Result<Value, String> {
    let canon = resolve_root(root)?;
    let Base { catalog, templates } = base()?;
    let owned_kit = match kit_override {
        Some(Some(p)) => Some(p.to_path_buf()),
        Some(None) => None,
        None => find_kit_dir(&canon),
    };
    let kit = owned_kit.as_deref();
    let lock = load_native_lock(&canon);

    let kit_status = match kit {
        None => "missing",
        Some(dir) => {
            if templates.all().iter().any(|t| !t.stale_against_kit(dir).is_empty()) {
                "stale"
            } else {
                "ok"
            }
        }
    };

    let templates_json: Vec<Value> = templates
        .all()
        .iter()
        .map(|t| template_json(t, kit, &lock))
        .collect();

    let target_path = canon.join(TARGET_REL);
    let target_bytes = read_optional(&target_path)?;
    let (exists, source, sha) = match &target_bytes {
        Some(bytes) => (
            true,
            String::from_utf8(bytes.clone())
                .map_err(|e| format!("{TARGET_REL} is not valid UTF-8: {e}"))?,
            Some(sha256_hex(bytes)),
        ),
        None => (false, String::new(), None),
    };
    let manager = BackupManager::new(&canon);
    let (changed, readback_error) = if exists {
        match read_assignments(&source, &catalog) {
            Ok(map) => (map, Value::Null),
            Err(e) => (BTreeMap::new(), json!(e.to_string())),
        }
    } else {
        (BTreeMap::new(), Value::Null)
    };

    let (main_import, _) = main_import_state(&canon);
    let backups = backups_json(&manager, &catalog).map_err(|e| e.to_string())?;

    let mut warnings: Vec<String> = Vec::new();
    if kit_status == "missing" {
        warnings.push("Kit kaynağı (Module_system 1.171) bulunamadı; şablon kit satırı denetlenemedi.".to_owned());
    } else if kit_status == "stale" {
        warnings.push("Kit sürümü değişti — şablonlar yeniden doğrulanmalı (yazma reddedilir).".to_owned());
    }
    match &lock {
        LockState::Missing => {
            warnings.push("native.lock henüz yok; ilk derlemede oluşur.".to_owned());
        }
        LockState::Invalid(message) => {
            warnings.push(format!("native.lock okunamadı; yazma reddedilir: {message}"));
        }
        LockState::Ok(_) => {}
    }
    if !readback_error.is_null() {
        warnings.push(format!(
            "{TARGET_REL} geri okunamadı: {}",
            readback_error.as_str().unwrap_or("")
        ));
    }
    if let Some(err) = main_import.get("error").and_then(Value::as_str) {
        warnings.push(format!("main.uw okunamadı: {err}"));
    }
    for c in external_conflicts_json(&canon, &templates) {
        warnings.push(format!(
            "Çakışma: {}:{} zaten {} hedefini override ediyor.",
            c["file"].as_str().unwrap_or("?"),
            c["line"].as_u64().unwrap_or(0),
            c["target"].as_str().unwrap_or("?")
        ));
    }

    Ok(json!({
        "ok": true,
        "root": canon.to_string_lossy(),
        "catalog": serde_json::to_value(&catalog).map_err(|e| e.to_string())?,
        "counts": counts_json(&catalog, &templates),
        "templates": templates_json,
        "kitDir": kit.map(|p| p.to_string_lossy().replace('\\', "/")),
        "kitStatus": kit_status,
        "nativeLock": lock_json(&lock),
        "target": {
            "rel": TARGET_REL,
            "exists": exists,
            "bytes": target_bytes.as_ref().map(|b| b.len()).unwrap_or(0),
            "sha256": sha,
            "source": source,
            "changed": changed,
            "readbackError": readback_error,
        },
        "mainImport": main_import,
        "externalConflicts": external_conflicts_json(&canon, &templates),
        "backups": backups,
        "warnings": warnings,
    }))
}

// ---------------------------------------------------------------------------
// Preview
// ---------------------------------------------------------------------------

fn tweak_preview_inner(root: &str, state: &BTreeMap<String, i64>) -> Result<Value, String> {
    resolve_root(root)?;
    let Base { catalog, templates } = base()?;
    match generate(&catalog, &templates, state) {
        Ok(generated) => {
            let mut out = generated_json(&generated);
            out["ok"] = json!(true);
            Ok(out)
        }
        Err(e) => Ok(error_reply(&e)),
    }
}

// ---------------------------------------------------------------------------
// Apply
// ---------------------------------------------------------------------------

fn rollback_target(path: &Path, previous: Option<&[u8]>) -> Result<(), String> {
    match previous {
        Some(bytes) => uw_tweak::atomic_write(path, bytes).map_err(|e| e.to_string()),
        None => match fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(err) => Err(format!("remove {}: {err}", path.display())),
        },
    }
}

fn tweak_apply_at(
    root: &str,
    state: &BTreeMap<String, i64>,
    expected_sha: Option<&str>,
    kit_override: Option<Option<&Path>>,
) -> Result<Value, String> {
    let canon = resolve_root(root)?;
    let Base { catalog, templates } = base()?;
    let owned_kit = match kit_override {
        Some(Some(p)) => Some(p.to_path_buf()),
        Some(None) => None,
        None => find_kit_dir(&canon),
    };
    let kit = owned_kit.as_deref();
    let lock = load_native_lock(&canon);
    if let LockState::Invalid(message) = &lock {
        return Ok(simple_error(
            "native_lock_invalid",
            &format!("native.lock could not be parsed; write refused: {message}"),
        ));
    }

    let generated = match generate(&catalog, &templates, state) {
        Ok(g) => g,
        Err(e) => return Ok(error_reply(&e)),
    };

    let target_path = canon.join(TARGET_REL);
    let current = read_optional(&target_path)?;
    let current_sha = current.as_ref().map(|b| sha256_hex(b));
    let expected_norm = expected_sha.map(|s| s.trim().to_ascii_lowercase());
    match (&expected_norm, &current_sha) {
        (Some(exp), Some(actual)) if exp == actual => {}
        (None, None) => {}
        _ => {
            return Ok(simple_error(
                "concurrent_modification",
                &format!(
                    "CONFLICT: {TARGET_REL} changed on disk since it was read; reload before writing (no write was made)"
                ),
            ));
        }
    }

    // Preflight main.uw import edit before touching the target; a syntax error
    // in the candidate aborts the whole apply.
    let main_path = canon.join(MAIN_REL);
    let main_before = read_optional(&main_path)?;
    let main_plan: Option<Vec<u8>> = match &main_before {
        Some(bytes) => {
            let text = String::from_utf8(bytes.clone())
                .map_err(|e| format!("{MAIN_REL} is not valid UTF-8: {e}"))?;
            if imports_denge(&text) {
                None
            } else {
                let candidate = add_denge_import(&text);
                uw_core::parse("main", MAIN_REL, &candidate).map_err(|errs| {
                    format!(
                        "main.uw could not be parsed after adding the import; nothing was written: {}",
                        errs.first().map(|e| e.message.clone()).unwrap_or_default()
                    )
                })?;
                Some(candidate.into_bytes())
            }
        }
        None => None,
    };

    let writer = Writer::new(
        &canon,
        &templates,
        kit,
        match &lock {
            LockState::Ok(l) => Some(l),
            _ => None,
        },
    );
    let result = match writer.apply(TARGET_REL, &generated, current.as_deref()) {
        Ok(r) => r,
        Err(e) => return Ok(error_reply(&e)),
    };

    let mut import_added = false;
    let mut import_backup: Option<BackupEntry> = None;
    if let Some(candidate) = &main_plan {
        let now = read_optional(&main_path)?;
        let unchanged = now.as_ref() == main_before.as_ref();
        if !unchanged {
            let _ = rollback_target(&target_path, current.as_deref());
            return Ok(simple_error(
                "concurrent_modification",
                "CONFLICT: main.uw changed on disk while applying; denge.uw was restored and no import was added",
            ));
        }
        let manager = BackupManager::new(&canon);
        let backup_res = match &main_before {
            Some(bytes) => manager.backup(MAIN_REL, bytes).map_err(|e| e.to_string()),
            None => Ok(BackupEntry {
                file: String::new(),
                original: MAIN_REL.to_owned(),
                created_at: String::new(),
                bytes: 0,
                sha256: String::new(),
            }),
        };
        match backup_res.and_then(|b| {
            uw_tweak::atomic_write(&main_path, candidate)
                .map(|_| b)
                .map_err(|e| e.to_string())
        }) {
            Ok(backup) => {
                import_added = true;
                import_backup = Some(backup).filter(|b| !b.file.is_empty());
            }
            Err(message) => {
                let _ = rollback_target(&target_path, current.as_deref());
                return Ok(simple_error(
                    "atomic_write_failed",
                    &format!("main.uw import could not be written ({message}); denge.uw was rolled back"),
                ));
            }
        }
    }

    // Read back the written target and verify it matches the generated plan.
    let written = fs::read(&target_path)
        .map_err(|e| format!("read back {}: {e}", target_path.display()))?;
    if written != generated.source.as_bytes() {
        return Ok(simple_error(
            "readback",
            "written ayarlar/denge.uw does not match the generated plan; inspect the file and backups",
        ));
    }
    let new_sha = sha256_hex(&written);
    let manager = BackupManager::new(&canon);
    let backups = backups_json(&manager, &catalog).map_err(|e| e.to_string())?;
    let (main_import, _) = main_import_state(&canon);

    let mut out = generated_json(&generated);
    out["ok"] = json!(true);
    out["sha256"] = json!(new_sha);
    out["bytesWritten"] = json!(written.len());
    out["created"] = json!(result.created);
    out["backup"] = match result.backup {
        Some(b) => serde_json::to_value(b).unwrap_or(Value::Null),
        None => Value::Null,
    };
    out["importAdded"] = json!(import_added);
    out["importBackup"] = match import_backup {
        Some(b) => serde_json::to_value(b).unwrap_or(Value::Null),
        None => Value::Null,
    };
    out["mainImport"] = main_import;
    out["backups"] = json!(backups);
    out["path"] = json!(TARGET_REL);
    if main_before.is_none() {
        out["mainMissing"] = json!(true);
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Backups / restore
// ---------------------------------------------------------------------------

fn tweak_backups_inner(root: &str) -> Result<Value, String> {
    let canon = resolve_root(root)?;
    let Base { catalog, templates: _ } = base()?;
    let manager = BackupManager::new(&canon);
    let backups = backups_json(&manager, &catalog).map_err(|e| e.to_string())?;
    Ok(json!({
        "ok": true,
        "dir": manager.dir().to_string_lossy().replace('\\', "/"),
        "manifest": manager.manifest_path().to_string_lossy().replace('\\', "/"),
        "backups": backups,
    }))
}

fn tweak_restore_backup_inner(
    root: &str,
    file: &str,
    expected_sha: Option<&str>,
) -> Result<Value, String> {
    let canon = resolve_root(root)?;
    let Base { catalog, templates: _ } = base()?;
    let manager = BackupManager::new(&canon);
    let entries = manager.list().map_err(|e| e.to_string())?;
    // (restores use the same manifest entries as the list above)
    let entry = entries
        .iter()
        .find(|e| e.file == file)
        .cloned()
        .ok_or_else(|| format!("backup '{file}' is not in the tweak manifest"))?;
    let (rel, target_path) = match resolve_uw_rel(&canon, &entry.original) {
        Ok(v) => v,
        Err(e) => return Ok(simple_error("invalid_backup_path", &e)),
    };
    let bytes = manager.read_backup(&entry.file).map_err(|e| e.to_string())?;
    let actual_sha = sha256_hex(&bytes);
    if actual_sha != entry.sha256 {
        return Ok(simple_error(
            "backup_corrupt",
            &format!("backup '{}' is corrupt (checksum mismatch); restore refused", entry.file),
        ));
    }
    let text = match String::from_utf8(bytes.clone()) {
        Ok(t) => t,
        Err(e) => {
            return Ok(simple_error(
                "backup_corrupt",
                &format!("backup '{}' is not valid UTF-8: {e}", entry.file),
            ))
        }
    };
    let mut restored_changed = BTreeMap::new();
    if rel == TARGET_REL {
        match read_assignments(&text, &catalog) {
            Ok(map) => restored_changed = map,
            Err(e) => {
                return Ok(simple_error(
                    "backup_invalid",
                    &format!("backup would not parse as settings ({e}); restore refused"),
                ))
            }
        }
    } else if rel == MAIN_REL {
        if let Err(errs) = uw_core::parse("main", MAIN_REL, &text) {
            return Ok(simple_error(
                "backup_invalid",
                &format!(
                    "backup would not parse; restore refused: {}",
                    errs.first().map(|e| e.message.clone()).unwrap_or_default()
                ),
            ));
        }
    }

    let current = read_optional(&target_path)?;
    let current_sha = current.as_ref().map(|b| sha256_hex(b));
    let expected_norm = expected_sha.map(|s| s.trim().to_ascii_lowercase());
    match (&expected_norm, &current_sha) {
        (Some(exp), Some(actual)) if exp == actual => {}
        (None, None) => {}
        _ => {
            return Ok(simple_error(
                "concurrent_modification",
                &format!("CONFLICT: {rel} changed on disk since it was read; reload before restoring (no write was made)"),
            ));
        }
    }

    let pre_restore = match &current {
        Some(old) => match manager.backup(&rel, old) {
            Ok(b) => Some(b),
            Err(e) => return Ok(error_reply(&e)),
        },
        None => None,
    };
    crate::platform::ensure_write_allowed(&target_path.to_string_lossy())?;
    if let Err(e) = uw_tweak::atomic_write(&target_path, &bytes) {
        return Ok(error_reply(&e));
    }
    let written = fs::read(&target_path).map_err(|e| format!("read back {}: {e}", target_path.display()))?;
    if written != bytes {
        return Ok(simple_error("readback", "restored file does not match the backup bytes"));
    }
    let backups = backups_json(&manager, &catalog).map_err(|e| e.to_string())?;
    let mut out = json!({
        "ok": true,
        "original": rel,
        "restoredFrom": entry.file,
        "sha256": actual_sha,
        "bytes": bytes.len(),
        "preRestore": pre_restore.map(|b| serde_json::to_value(b).unwrap_or(Value::Null)),
        "backups": backups,
    });
    if rel == TARGET_REL {
        out["source"] = json!(text);
        out["changed"] = json!(restored_changed);
    }
    if rel == MAIN_REL {
        let (main_import, _) = main_import_state(&canon);
        out["mainImport"] = main_import;
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Tauri commands
// ---------------------------------------------------------------------------

#[tauri::command]
pub(crate) async fn tweak_load(root: String) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || tweak_load_at(&root, None))
        .await
        .map_err(|e| format!("tweak load task failed: {e}"))?
}

#[tauri::command]
pub(crate) async fn tweak_preview(
    root: String,
    state: BTreeMap<String, i64>,
) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || tweak_preview_inner(&root, &state))
        .await
        .map_err(|e| format!("tweak preview task failed: {e}"))?
}

#[tauri::command]
pub(crate) async fn tweak_apply(
    root: String,
    state: BTreeMap<String, i64>,
    expected_sha: Option<String>,
) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        tweak_apply_at(&root, &state, expected_sha.as_deref(), None)
    })
    .await
    .map_err(|e| format!("tweak apply task failed: {e}"))?
}

#[tauri::command]
pub(crate) async fn tweak_backups(root: String) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || tweak_backups_inner(&root))
        .await
        .map_err(|e| format!("tweak backups task failed: {e}"))?
}

#[tauri::command]
pub(crate) async fn tweak_restore_backup(
    root: String,
    file: String,
    expected_sha: Option<String>,
) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        tweak_restore_backup_inner(&root, &file, expected_sha.as_deref())
    })
    .await
    .map_err(|e| format!("tweak restore task failed: {e}"))?
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn repo_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .canonicalize()
            .expect("repo root")
    }

    fn repo_kit() -> Option<PathBuf> {
        let kit = repo_root().join(KIT_DIR_NAME);
        kit.join("module_scripts.py").is_file().then_some(kit)
    }

    fn pinned_lock_text() -> String {
        Templates::builtin().unwrap().pinned_lock().to_text()
    }

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "uw_studio_tweak_{tag}_{}_{}",
            std::process::id(),
            crate::map_backups::utc_stamp()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create scratch project");
        dir
    }

    fn project_with_lock(tag: &str) -> PathBuf {
        let dir = scratch(tag);
        fs::write(dir.join("main.uw"), "import a\n\non game.start {\n}\n").unwrap();
        fs::write(dir.join("native.lock"), pinned_lock_text()).unwrap();
        dir
    }

    fn state(pairs: &[(&str, i64)]) -> BTreeMap<String, i64> {
        pairs.iter().map(|(k, v)| ((*k).to_owned(), *v)).collect()
    }

    #[test]
    fn catalog_load_reports_honest_counts_and_templates() {
        let dir = project_with_lock("load");
        let kit = repo_kit();
        let load = tweak_load_at(&dir.to_string_lossy(), Some(kit.as_deref())).unwrap();
        assert_eq!(load["ok"], true);
        assert_eq!(load["catalog"]["settings"].as_array().unwrap().len(), 491);
        assert_eq!(load["counts"]["g"], 152);
        assert_eq!(load["counts"]["r"], 224);
        assert_eq!(load["counts"]["d"], 115);
        assert_eq!(load["counts"]["verified"], 152);
        assert_eq!(load["counts"]["writableNow"], 10);
        assert_eq!(load["counts"]["enabledTemplates"], 2);
        assert_eq!(load["templates"].as_array().unwrap().len(), 3);
        assert_eq!(load["nativeLock"]["state"], "ok");
        assert_eq!(load["target"]["exists"], false);
        assert_eq!(load["mainImport"]["imported"], false);
        assert!(load["kitDir"].is_string());
        if let Some(_kit) = &kit {
            assert_eq!(load["kitStatus"], "ok");
            let wage = load["templates"]
                .as_array()
                .unwrap()
                .iter()
                .find(|t| t["name"] == "game_get_troop_wage")
                .unwrap();
            assert_eq!(wage["status"], "enabled");
            assert!(wage["kitStaleReasons"].as_array().unwrap().is_empty());
            let ideal = load["templates"]
                .as_array()
                .unwrap()
                .iter()
                .find(|t| t["name"] == "party_get_ideal_size")
                .unwrap();
            assert_eq!(ideal["status"], "disabled_pending_e6");
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn preview_and_apply_roundtrip_with_backup_import_and_readback() {
        let dir = project_with_lock("apply");
        let root = dir.to_string_lossy().into_owned();
        let kit = repo_kit();
        let kit_opt = Some(kit.as_deref());

        // Preview of a template-less G setting fails closed with missing_template.
        let prev_bad = tweak_preview_inner(&root, &state(&[("Arena_Round1Reward", 9)])).unwrap();
        assert_eq!(prev_bad["ok"], false);
        assert_eq!(prev_bad["error"]["kind"], "missing_template");
        // Preview of a writable setting renders the hook.
        let st = state(&[("PartySize_BaseSize", 40), ("TroopWages_BaseWageDivider", 20)]);
        let prev = tweak_preview_inner(&root, &st).unwrap();
        assert_eq!(prev["ok"], true);
        assert_eq!(prev["changed"]["PartySize_BaseSize"], 40);
        assert_eq!(prev["templates"].as_array().unwrap().len(), 2);
        assert!(prev["source"]
            .as_str()
            .unwrap()
            .contains("let limit = 40"));

        // First apply creates target, adds import, no backup for a brand-new target.
        let applied = tweak_apply_at(&root, &st, None, kit_opt).unwrap();
        assert_eq!(applied["ok"], true, "{applied}");
        assert_eq!(applied["created"], true);
        assert_eq!(applied["importAdded"], true);
        assert!(applied["backup"].is_null());
        let target = fs::read_to_string(dir.join(TARGET_REL)).unwrap();
        assert_eq!(target, prev["source"].as_str().unwrap());
        let main = fs::read_to_string(dir.join(MAIN_REL)).unwrap();
        assert_eq!(main, "import a\nimport ayarlar.denge\n\non game.start {\n}\n");
        assert_eq!(applied["mainImport"]["imported"], true);
        assert_eq!(applied["sha256"], sha256_hex(target.as_bytes()));

        // Roundtrip readback.
        let catalog = Catalog::builtin().unwrap();
        assert_eq!(read_assignments(&target, &catalog).unwrap(), st);

        // Second apply with stale expected sha is refused (TOCTOU) and target keeps bytes.
        let stale = tweak_apply_at(
            &root,
            &state(&[("PartySize_BaseSize", 41)]),
            Some("0000000000000000000000000000000000000000000000000000000000000000"),
            kit_opt,
        )
        .unwrap();
        assert_eq!(stale["ok"], false);
        assert_eq!(stale["error"]["kind"], "concurrent_modification");
        assert_eq!(fs::read_to_string(dir.join(TARGET_REL)).unwrap(), target);

        // Undo-style apply back to skeleton: backs up previous denge.uw, keeps import once.
        let skeleton = tweak_apply_at(
            &root,
            &BTreeMap::new(),
            applied["sha256"].as_str(),
            kit_opt,
        )
        .unwrap();
        assert_eq!(skeleton["ok"], true, "{skeleton}");
        assert_eq!(skeleton["skeleton"], true);
        assert_eq!(skeleton["importAdded"], false);
        let backup = &skeleton["backup"];
        assert!(backup.is_object(), "{skeleton}");
        assert_eq!(backup["original"], TARGET_REL);
        let backup_bytes = fs::read(manager_dir(&dir).join(backup["file"].as_str().unwrap())).unwrap();
        assert_eq!(backup_bytes, target.as_bytes(), "backup holds the pre-apply bytes");
        let manifest: Value =
            serde_json::from_str(&fs::read_to_string(manager_dir(&dir).join("manifest.json")).unwrap())
                .unwrap();
        // main.uw backup + denge.uw backup.
        assert_eq!(manifest.as_array().unwrap().len(), 2);
        let main_after = fs::read_to_string(dir.join(MAIN_REL)).unwrap();
        assert_eq!(main_after.matches("import ayarlar.denge").count(), 1);
        assert!(!fs::read_to_string(dir.join(TARGET_REL)).unwrap().contains("override script."));
        let _ = fs::remove_dir_all(&dir);
    }

    fn manager_dir(root: &Path) -> PathBuf {
        BackupManager::new(root).dir().to_path_buf()
    }

    #[test]
    fn external_override_and_stale_lock_fail_closed() {
        let dir = project_with_lock("conflicts");
        let root = dir.to_string_lossy().into_owned();
        let kit = repo_kit();
        let kit_opt = Some(kit.as_deref());
        fs::write(
            dir.join("features.uw"),
            "// override script.game_get_troop_wage -> comment ignored\n",
        )
        .unwrap();
        fs::create_dir_all(dir.join("ozellikler")).unwrap();
        fs::write(
            dir.join("ozellikler/baska.uw"),
            "override script.game_get_troop_wage(t: troop, p: party) -> number {\n  return 1\n}\n",
        )
        .unwrap();
        let load = tweak_load_at(&root, kit_opt).unwrap();
        let conflicts = load["externalConflicts"].as_array().unwrap();
        assert_eq!(conflicts.len(), 1);
        assert_eq!(conflicts[0]["file"], "ozellikler/baska.uw");
        assert_eq!(conflicts[0]["line"], 1);
        assert_eq!(conflicts[0]["target"], "script.game_get_troop_wage");

        let res = tweak_apply_at(
            &root,
            &state(&[("TroopWages_BaseWageDivider", 20)]),
            None,
            kit_opt,
        )
        .unwrap();
        assert_eq!(res["ok"], false);
        assert_eq!(res["error"]["kind"], "external_override");
        assert!(!dir.join(TARGET_REL).exists());
        assert!(!fs::read_to_string(dir.join("main.uw")).unwrap().contains("ayarlar.denge"));

        // Fresh project with a changed lock fingerprint refuses stale template.
        let dir2 = project_with_lock("stale_lock");
        fs::write(
            dir2.join("native.lock"),
            "[scripts]\ngame_get_party_companion_limit = \"0000000000000000000000000000000000000000\"\n",
        )
        .unwrap();
        let res = tweak_apply_at(
            &dir2.to_string_lossy(),
            &state(&[("PartySize_BaseSize", 40)]),
            None,
            kit_opt,
        )
        .unwrap();
        assert_eq!(res["ok"], false);
        assert_eq!(res["error"]["kind"], "stale_template");
        assert!(!dir2.join(TARGET_REL).exists());
        // Invalid native.lock is refused before any write.
        fs::write(dir2.join("native.lock"), "this is not toml = ").unwrap();
        let res = tweak_apply_at(
            &dir2.to_string_lossy(),
            &state(&[("PartySize_BaseSize", 40)]),
            None,
            kit_opt,
        )
        .unwrap();
        assert_eq!(res["ok"], false);
        assert_eq!(res["error"]["kind"], "native_lock_invalid");
        assert!(!dir2.join(TARGET_REL).exists());
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::remove_dir_all(&dir2);
    }

    #[test]
    fn restored_backup_is_checksum_verified_and_backs_up_current_first() {
        let dir = project_with_lock("restore");
        let root = dir.to_string_lossy().into_owned();
        let kit = repo_kit();
        let kit_opt = Some(kit.as_deref());
        let first = tweak_apply_at(&root, &state(&[("PartySize_BaseSize", 40)]), None, kit_opt).unwrap();
        assert_eq!(first["ok"], true);
        let after_first = fs::read_to_string(dir.join(TARGET_REL)).unwrap();
        let second = tweak_apply_at(
            &root,
            &state(&[("PartySize_BaseSize", 45)]),
            first["sha256"].as_str(),
            kit_opt,
        )
        .unwrap();
        assert_eq!(second["ok"], true);
        let backup_file = second["backup"]["file"].as_str().unwrap().to_owned();
        let after_second = fs::read_to_string(dir.join(TARGET_REL)).unwrap();
        assert_ne!(after_first, after_second);
        // Expected-sha mismatch -> restore must refuse via TOCTOU.
        let bad = tweak_restore_backup_inner(&root, &backup_file, None).unwrap();
        assert_eq!(bad["ok"], false);
        assert_eq!(bad["error"]["kind"], "concurrent_modification");
        let cur_sha = second["sha256"].as_str().unwrap().to_owned();
        let restored = tweak_restore_backup_inner(&root, &backup_file, Some(&cur_sha)).unwrap();
        assert_eq!(restored["ok"], true, "{restored}");
        assert_eq!(restored["original"], TARGET_REL);
        assert_eq!(restored["sha256"], first["sha256"]);
        assert_eq!(fs::read_to_string(dir.join(TARGET_REL)).unwrap(), after_first);
        assert_eq!(restored["changed"]["PartySize_BaseSize"], 40);
        assert!(restored["preRestore"].is_object(), "current file backed up before restore");
        // Corrupt backup refused, target untouched.
        let manifest = manager_dir(&dir).join("manifest.json");
        let entries: Vec<Value> = serde_json::from_str(&fs::read_to_string(&manifest).unwrap()).unwrap();
        let some = entries
            .iter()
            .find(|e| e["original"] == TARGET_REL)
            .unwrap()["file"]
            .as_str()
            .unwrap()
            .to_owned();
        let mut bytes = fs::read(manager_dir(&dir).join(&some)).unwrap();
        bytes.push(b'x');
        fs::write(manager_dir(&dir).join(&some), &bytes).unwrap();
        let cur = sha256_hex(fs::read(dir.join(TARGET_REL)).unwrap().as_slice());
        let refused = tweak_restore_backup_inner(&root, &some, Some(&cur)).unwrap();
        assert_eq!(refused["ok"], false);
        assert_eq!(refused["error"]["kind"], "backup_corrupt");
        assert_eq!(fs::read_to_string(dir.join(TARGET_REL)).unwrap(), after_first);
        // Unknown backup id and path traversal names are refused.
        assert!(tweak_restore_backup_inner(&root, "no-such.uw", None).is_err());
        assert!(tweak_restore_backup_inner(&root, "../manifest.json", None).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn import_insertion_preserves_crlf_bom_and_detects_duplicates() {
        let crlf = "import b\r\n\r\non game.start {\r\n}\r\n";
        let out = add_denge_import(crlf);
        assert_eq!(
            out,
            "import b\r\nimport ayarlar.denge\r\n\r\non game.start {\r\n}\r\n"
        );
        assert!(imports_denge(&out));
        assert_eq!(import_line_number(&out), json!(2));
        let bom = "\u{feff}on game.start {\n}\n";
        let out = add_denge_import(bom);
        assert_eq!(out, "\u{feff}import ayarlar.denge\non game.start {\n}\n");
        let already = "import a\nimport ayarlar.denge as ayar\n";
        assert!(imports_denge(already));
        let mut catalog = Catalog::builtin().unwrap();
        let _ = &mut catalog;
    }

    #[test]
    fn main_import_rolls_back_when_main_is_unwritable_or_not_utf8() {
        // Non-UTF8 main.uw: preflight fails before target is written.
        let dir = project_with_lock("bad_main");
        let root = dir.to_string_lossy().into_owned();
        let kit = repo_kit();
        fs::write(dir.join("main.uw"), [0xFFu8, 0xFE, 0x00]).unwrap();
        let res = tweak_apply_at(
            &root,
            &state(&[("PartySize_BaseSize", 40)]),
            None,
            Some(kit.as_deref()),
        );
        assert!(res.is_err(), "non-UTF8 main must abort apply: {res:?}");
        assert!(!dir.join(TARGET_REL).exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn backup_list_returns_newest_first() {
        let dir = project_with_lock("list");
        let root = dir.to_string_lossy().into_owned();
        let kit = repo_kit();
        let kit_opt = Some(kit.as_deref());
        let a = tweak_apply_at(&root, &state(&[("PartySize_BaseSize", 40)]), None, kit_opt).unwrap();
        let b = tweak_apply_at(
            &root,
            &state(&[("PartySize_BaseSize", 41)]),
            a["sha256"].as_str(),
            kit_opt,
        )
        .unwrap();
        let list = tweak_backups_inner(&root).unwrap();
        let backups = list["backups"].as_array().unwrap();
        assert_eq!(backups.len(), 2);
        assert_eq!(backups[0]["file"], b["backup"]["file"]);
        assert_eq!(backups[0]["original"], TARGET_REL, "newest is the denge.uw overwrite backup");
        assert_eq!(backups[0]["settingCount"], 1);
        assert_eq!(backups[0]["assignments"]["PartySize_BaseSize"], 40);
        assert_eq!(backups[1]["original"], MAIN_REL, "older is the first main.uw import backup");
        assert!(backups[1].get("settingCount").is_none());
        let _ = fs::remove_dir_all(&dir);
    }
}
