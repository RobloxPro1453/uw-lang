//! Manual UW body templates and their kit-line / `native.lock` fingerprints.
//!
//! Each template pins the exact kit source span it was written against (SHA-256 of the
//! normalised lines) and the `native.lock` fingerprint of the Native entry it overrides.
//! The writer refuses to emit a template whose span no longer matches the kit or whose
//! lock entry is missing, unused or holds a different fingerprint.

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uw_core::native_lock::NativeLock;

use crate::error::TweakError;

const INDEX_JSON: &str = include_str!("../../../tweak-catalog/templates/index.json");
const BODY_TROOP_WAGE: &str = include_str!("../../../tweak-catalog/templates/game_get_troop_wage.uw");
const BODY_COMPANION_LIMIT: &str = include_str!("../../../tweak-catalog/templates/game_get_party_companion_limit.uw");
const BODY_IDEAL_SIZE: &str = include_str!("../../../tweak-catalog/templates/party_get_ideal_size.uw");

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct TemplateIndex {
    pub schema: u32,
    pub templates: Vec<TemplateMeta>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct TemplateMeta {
    pub name: String,
    pub file: String,
    pub uw_form: String,
    pub status: String,
    #[serde(default)]
    pub disabled_reason: Option<String>,
    pub kit_target: String,
    pub kit_span: String,
    pub kit_span_sha256: String,
    pub native_lock: NativeLockMeta,
    pub placeholders: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct NativeLockMeta {
    pub table: String,
    pub id: String,
    pub fingerprint: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TemplateStatus {
    Enabled,
    DisabledPendingE6,
}

impl TemplateStatus {
    fn parse(s: &str) -> Option<TemplateStatus> {
        match s {
            "enabled" => Some(TemplateStatus::Enabled),
            "disabled_pending_e6" => Some(TemplateStatus::DisabledPendingE6),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StaleReason {
    KitSpanChanged { expected: String, found: String },
    KitSourceMissing { file: String, reason: String },
    LockMissing { table: String, id: String },
    LockUnused { table: String, id: String },
    LockFingerprintChanged { table: String, id: String, expected: String, locked: String },
}

impl fmt::Display for StaleReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StaleReason::KitSpanChanged { expected, found } => write!(
                f,
                "kit source span changed (expected sha256 {expected}, found {found})"
            ),
            StaleReason::KitSourceMissing { file, reason } => {
                write!(f, "kit source {file} unreadable: {reason}")
            }
            StaleReason::LockMissing { table, id } => {
                write!(f, "native.lock has no entry {table}.{id}")
            }
            StaleReason::LockUnused { table, id } => {
                write!(f, "native.lock entry {table}.{id} is marked unused")
            }
            StaleReason::LockFingerprintChanged { table, id, expected, locked } => write!(
                f,
                "native.lock entry {table}.{id} fingerprint changed (template {expected}, locked {locked})"
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Template {
    pub name: String,
    pub file: String,
    pub uw_form: String,
    pub status: TemplateStatus,
    pub disabled_reason: Option<String>,
    pub kit_target: String,
    pub kit_span: String,
    pub kit_span_sha256: String,
    pub native_lock: NativeLockMeta,
    pub placeholders: Vec<String>,
    pub body: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Templates {
    templates: Vec<Template>,
}

fn sha256_hex(text: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(text.as_bytes());
    let digest = hasher.finalize();
    let mut out = String::with_capacity(64);
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

/// Normalises a source text to LF line endings and hashes lines `start..=end` (1-based).
pub fn span_sha256(text: &str, start: usize, end: usize) -> Result<String, String> {
    let normal = text.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = normal.split('\n').collect();
    if start == 0 || end < start || end > lines.len() {
        return Err(format!(
            "span {start}..={end} is outside the file ({} lines)",
            lines.len()
        ));
    }
    Ok(sha256_hex(&lines[start - 1..end].join("\n")))
}

/// Parses `file:start-end` from a template's `kit_span`.
pub fn parse_span(span: &str) -> Result<(String, usize, usize), String> {
    let (file, range) = span
        .rsplit_once(':')
        .ok_or_else(|| format!("kit_span '{span}' must be file:start-end"))?;
    let (start, end) = range
        .split_once('-')
        .ok_or_else(|| format!("kit_span '{span}' must be file:start-end"))?;
    let start = start
        .parse::<usize>()
        .map_err(|_| format!("kit_span '{span}': bad start line"))?;
    let end = end
        .parse::<usize>()
        .map_err(|_| format!("kit_span '{span}': bad end line"))?;
    Ok((file.to_owned(), start, end))
}

impl Template {
    /// Reads the pinned kit span from `kit_dir` and checks its SHA-256.
    pub fn stale_against_kit(&self, kit_dir: &Path) -> Vec<StaleReason> {
        let Ok((file, start, end)) = parse_span(&self.kit_span) else {
            return vec![StaleReason::KitSourceMissing {
                file: self.kit_span.clone(),
                reason: "malformed kit_span metadata".into(),
            }];
        };
        let path = kit_dir.join(&file);
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(err) => {
                return vec![StaleReason::KitSourceMissing {
                    file,
                    reason: err.to_string(),
                }]
            }
        };
        let text = String::from_utf8_lossy(&bytes);
        match span_sha256(&text, start, end) {
            Ok(found) if found != self.kit_span_sha256 => vec![StaleReason::KitSpanChanged {
                expected: self.kit_span_sha256.clone(),
                found,
            }],
            Ok(_) => Vec::new(),
            Err(reason) => vec![StaleReason::KitSourceMissing { file, reason }],
        }
    }

    /// Checks the locked fingerprint of the overridden Native entry.
    pub fn stale_against_lock(&self, lock: &NativeLock) -> Vec<StaleReason> {
        let table = &self.native_lock.table;
        let id = &self.native_lock.id;
        let Some(entry) = lock.get(table, id) else {
            return vec![StaleReason::LockMissing {
                table: table.clone(),
                id: id.clone(),
            }];
        };
        if entry.unused {
            return vec![StaleReason::LockUnused {
                table: table.clone(),
                id: id.clone(),
            }];
        }
        if entry.fingerprint != self.native_lock.fingerprint {
            return vec![StaleReason::LockFingerprintChanged {
                table: table.clone(),
                id: id.clone(),
                expected: self.native_lock.fingerprint.clone(),
                locked: entry.fingerprint.clone(),
            }];
        }
        Vec::new()
    }

    /// Runs both stale checks that were supplied (`None` skips that source of truth).
    pub fn stale_reasons(&self, kit_dir: Option<&Path>, lock: Option<&NativeLock>) -> Vec<StaleReason> {
        let mut out = Vec::new();
        if let Some(kit_dir) = kit_dir {
            out.extend(self.stale_against_kit(kit_dir));
        }
        if let Some(lock) = lock {
            out.extend(self.stale_against_lock(lock));
        }
        out
    }

    /// Substitutes `{{id}}` placeholders without checking the template's status (use
    /// [`Template::render`] for generation, which refuses disabled templates).
    pub fn substitute(&self, values: &BTreeMap<String, i64>) -> Result<String, TweakError> {
        let mut out = self.body.clone();
        for id in &self.placeholders {
            let Some(value) = values.get(id) else {
                return Err(TweakError::Template(format!(
                    "missing placeholder value for '{id}' in template '{}'",
                    self.name
                )));
            };
            out = out.replace(&format!("{{{{{id}}}}}"), &value.to_string());
        }
        if out.contains("{{") || out.contains("}}") {
            return Err(TweakError::Template(format!(
                "template '{}' has an unresolved placeholder after substitution",
                self.name
            )));
        }
        if !out.ends_with('\n') {
            out.push('\n');
        }
        Ok(out)
    }

    /// Renders an enabled template; disabled templates are always refused.
    pub fn render(&self, values: &BTreeMap<String, i64>) -> Result<String, TweakError> {
        if self.status != TemplateStatus::Enabled {
            return Err(TweakError::TemplateDisabled {
                template: self.name.clone(),
                reason: self
                    .disabled_reason
                    .clone()
                    .unwrap_or_else(|| "disabled template".into()),
            });
        }
        self.substitute(values)
    }

    pub fn is_enabled(&self) -> bool {
        self.status == TemplateStatus::Enabled
    }
}

impl Templates {
    /// Loads the committed template index and bodies.
    pub fn builtin() -> Result<Templates, TweakError> {
        let mut bodies = BTreeMap::new();
        bodies.insert("game_get_troop_wage.uw".to_owned(), BODY_TROOP_WAGE.to_owned());
        bodies.insert(
            "game_get_party_companion_limit.uw".to_owned(),
            BODY_COMPANION_LIMIT.to_owned(),
        );
        bodies.insert("party_get_ideal_size.uw".to_owned(), BODY_IDEAL_SIZE.to_owned());
        Self::from_parts(INDEX_JSON, &bodies)
    }

    /// Parses an index with a body map (used by tests for synthetic template sets).
    pub fn from_parts(index_json: &str, bodies: &BTreeMap<String, String>) -> Result<Templates, TweakError> {
        let index: TemplateIndex = serde_json::from_str(index_json)
            .map_err(|e| TweakError::Template(format!("index json: {e}")))?;
        if index.schema != 1 {
            return Err(TweakError::Template(format!(
                "unsupported template index schema {}",
                index.schema
            )));
        }
        let mut templates = Vec::new();
        for meta in index.templates {
            let status = TemplateStatus::parse(&meta.status).ok_or_else(|| {
                TweakError::Template(format!(
                    "template '{}' has unknown status '{}'",
                    meta.name, meta.status
                ))
            })?;
            let body = bodies.get(&meta.file).cloned().ok_or_else(|| {
                TweakError::Template(format!(
                    "template '{}' names missing body file '{}'",
                    meta.name, meta.file
                ))
            })?;
            let (_, start, end) = parse_span(&meta.kit_span).map_err(TweakError::Template)?;
            if end < start || start == 0 {
                return Err(TweakError::Template(format!(
                    "template '{}' has an invalid kit_span '{}'",
                    meta.name, meta.kit_span
                )));
            }
            if meta.kit_span_sha256.len() != 64
                || !meta.kit_span_sha256.bytes().all(|b| b.is_ascii_hexdigit())
            {
                return Err(TweakError::Template(format!(
                    "template '{}' kit_span_sha256 is not a sha256 hex digest",
                    meta.name
                )));
            }
            if meta.native_lock.fingerprint.len() != 40
                || !meta.native_lock.fingerprint.bytes().all(|b| b.is_ascii_hexdigit())
            {
                return Err(TweakError::Template(format!(
                    "template '{}' native_lock fingerprint is not a sha1 hex digest",
                    meta.name
                )));
            }
            for placeholder in &meta.placeholders {
                let token = format!("{{{{{placeholder}}}}}");
                if !body.contains(&token) {
                    return Err(TweakError::Template(format!(
                        "template '{}' body does not contain placeholder {token}",
                        meta.name
                    )));
                }
            }
            templates.push(Template {
                name: meta.name,
                file: meta.file,
                uw_form: meta.uw_form,
                status,
                disabled_reason: meta.disabled_reason,
                kit_target: meta.kit_target,
                kit_span: meta.kit_span,
                kit_span_sha256: meta.kit_span_sha256,
                native_lock: meta.native_lock,
                placeholders: meta.placeholders,
                body,
            });
        }
        if templates.is_empty() {
            return Err(TweakError::Template("template index is empty".into()));
        }
        let mut seen = BTreeMap::new();
        for t in &templates {
            if seen.insert(t.name.clone(), ()).is_some() {
                return Err(TweakError::Template(format!("duplicate template '{}'", t.name)));
            }
        }
        Ok(Templates { templates })
    }

    pub fn all(&self) -> &[Template] {
        &self.templates
    }

    pub fn get(&self, name: &str) -> Option<&Template> {
        self.templates.iter().find(|t| t.name == name)
    }

    /// A synthetic `NativeLock` holding each template's pinned fingerprint (useful for
    /// tests and for checking a project that already has the right entries).
    pub fn pinned_lock(&self) -> NativeLock {
        let mut lock = NativeLock::new();
        let entries: Vec<(&str, &str, &str)> = self
            .templates
            .iter()
            .map(|t| {
                (
                    t.native_lock.table.as_str(),
                    t.native_lock.id.as_str(),
                    t.native_lock.fingerprint.as_str(),
                )
            })
            .collect();
        lock.grow(entries);
        lock
    }
}
