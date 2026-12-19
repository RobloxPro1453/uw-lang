//! Errors returned by the tweak catalog, templates, generator and safe writer.

use std::fmt;

/// Every failure in `uw_tweak` names what went wrong in plain English.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TweakError {
    Catalog(String),
    Template(String),
    UnknownSetting(String),
    ReadOnly { id: String, safety: String },
    OutOfRange { id: String, value: i64, min: i64, max: i64, step: i64 },
    MissingTemplate { id: String },
    TemplateDisabled { template: String, reason: String },
    Conflict { target: String, settings: Vec<String> },
    TargetMismatch { id: String, setting_target: String, template_target: String },
    StaleTemplate { template: String, reasons: Vec<String> },
    ExternalOverride { file: String, line: usize, target: String },
    ConcurrentModification { path: String },
    Readback(String),
    Backup(String),
    Io(String),
    AtomicWriteFailed { path: String, reason: String },
}

impl fmt::Display for TweakError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TweakError::Catalog(m) => write!(f, "catalog: {m}"),
            TweakError::Template(m) => write!(f, "template: {m}"),
            TweakError::UnknownSetting(id) => write!(f, "unknown setting '{id}'"),
            TweakError::ReadOnly { id, safety } => {
                write!(f, "setting '{id}' is read-only (safety {safety})")
            }
            TweakError::OutOfRange { id, value, min, max, step } => write!(
                f,
                "setting '{id}' value {value} is outside the allowed range {min}..={max} (step {step})"
            ),
            TweakError::MissingTemplate { id } => {
                write!(f, "setting '{id}' has no verified UW template yet")
            }
            TweakError::TemplateDisabled { template, reason } => {
                write!(f, "template '{template}' is disabled: {reason}")
            }
            TweakError::Conflict { target, settings } => write!(
                f,
                "conflicting settings for {target}: {} (one override body must own the target)",
                settings.join(", ")
            ),
            TweakError::TargetMismatch { id, setting_target, template_target } => write!(
                f,
                "setting '{id}' targets {setting_target} but its template targets {template_target}"
            ),
            TweakError::StaleTemplate { template, reasons } => write!(
                f,
                "template '{template}' is stale: {}",
                reasons.join("; ")
            ),
            TweakError::ExternalOverride { file, line, target } => write!(
                f,
                "conflict: {file}:{line} already overrides {target}"
            ),
            TweakError::ConcurrentModification { path } => write!(
                f,
                "{path} changed on disk since it was read; reload before writing"
            ),
            TweakError::Readback(m) => write!(f, "readback: {m}"),
            TweakError::Backup(m) => write!(f, "backup: {m}"),
            TweakError::Io(m) => write!(f, "io: {m}"),
            TweakError::AtomicWriteFailed { path, reason } => {
                write!(f, "atomic write of {path} failed: {reason}")
            }
        }
    }
}

impl std::error::Error for TweakError {}
