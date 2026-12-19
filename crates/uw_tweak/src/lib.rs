//! Oyun Ayarları (tweak) backend for S29a: catalog, UW templates, generator and safe writer.
//!
//! The catalog (`tweak-catalog/ayarlar-1171.json`) is derived from the MIT-licensed
//! TweakMB-Reborn 1.174 catalog but is re-verified against the 1.171 Module System kit:
//! only records with `safety == "G"` and a kit line are writable; `R` and `D` records are
//! read-only. Generated `.uw` files use supported overrides only (`override script.game_*
//! -> number` hook bodies) — the plain-script `reg0` pattern is not emitted before the E6
//! game experiment.

pub mod catalog;
pub mod error;
pub mod generator;
pub mod template;
pub mod writer;

pub use catalog::{Catalog, SafetyCounts, Setting};
pub use error::TweakError;
pub use generator::{generate, read_assignments, Generated, TemplateUse};
pub use template::{StaleReason, Template, TemplateStatus, Templates};
pub use writer::{atomic_write, ApplyResult, BackupEntry, BackupManager, ExternalConflict, Writer};
