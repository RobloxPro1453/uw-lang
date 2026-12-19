//! The embedded `tweak-catalog/ayarlar-1171.json` (schema 1): 491 TweakMB-Reborn-derived
//! records re-bound to the 1.171 Module System kit. Fail-closed: only `safety == "G"` with
//! kit evidence and a verified/default range can be edited; `R` and `D` stay read-only.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::TweakError;

/// The committed catalog JSON is embedded so every consumer (CLI, Studio, tests) reads
/// the same bytes.
pub const CATALOG_JSON: &str = include_str!("../../../tweak-catalog/ayarlar-1171.json");

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct Catalog {
    pub schema: u32,
    pub target: Target,
    pub catalog_origin: CatalogOrigin,
    pub settings: Vec<Setting>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct Target {
    pub game: String,
    pub kit: String,
    pub source: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct CatalogOrigin {
    pub name: String,
    pub license: String,
    pub copyright: String,
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct Setting {
    pub id: String,
    pub title_tr: String,
    #[serde(default)]
    pub desc_tr: String,
    pub category: String,
    pub section: String,
    #[serde(default)]
    pub kit_target: Option<String>,
    #[serde(default)]
    pub kit_sites: Vec<String>,
    #[serde(default)]
    pub default: Option<i64>,
    #[serde(default)]
    pub catalog_default: String,
    #[serde(default)]
    pub catalog_note: Option<String>,
    pub kind: String,
    #[serde(default)]
    pub range: Option<Range>,
    pub safety: String,
    #[serde(default)]
    pub safety_reason: Option<String>,
    pub uw_form: String,
    #[serde(default)]
    pub uw_template: Option<String>,
    #[serde(default)]
    pub effect_tr: String,
    #[serde(default)]
    pub test_tr: String,
    #[serde(default)]
    pub conflicts: Vec<String>,
    pub verified: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tweakmb: Option<TweakMbSource>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct Range {
    pub min: i64,
    pub max: i64,
    #[serde(default = "default_step")]
    pub step: i64,
}

fn default_step() -> i64 {
    1
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct TweakMbSource {
    pub module_file: String,
    pub line_id: String,
    #[serde(default)]
    pub available: bool,
    #[serde(default)]
    pub is_special: bool,
}

impl Setting {
    /// True when this record is writable by the first release: kit-verified `G` with a
    /// concrete kit line, a default and a range. Everything else fails closed.
    pub fn is_editable(&self) -> bool {
        self.safety == "G" && self.verified != "unverified" && self.default.is_some()
    }

    /// True when the record was verified against a kit line (or a deliberate catalog
    /// mismatch resolved in favour of the kit).
    pub fn is_kit_verified(&self) -> bool {
        matches!(self.verified.as_str(), "kit_line" | "catalog_mismatch")
            && !self.kit_sites.is_empty()
    }

    /// Validates `value` against this record's range (and flag/percent sanity already
    /// encoded in the catalog range).
    pub fn validate_value(&self, value: i64) -> Result<(), TweakError> {
        if self.safety != "G" {
            return Err(TweakError::ReadOnly {
                id: self.id.clone(),
                safety: self.safety.clone(),
            });
        }
        let Some(range) = &self.range else {
            return Err(TweakError::OutOfRange {
                id: self.id.clone(),
                value,
                min: 0,
                max: 0,
                step: 1,
            });
        };
        let step = if range.step <= 0 { 1 } else { range.step };
        let in_range = value >= range.min && value <= range.max;
        let on_step = step == 1 || (value - range.min).rem_euclid(step) == 0;
        if !in_range || !on_step {
            return Err(TweakError::OutOfRange {
                id: self.id.clone(),
                value,
                min: range.min,
                max: range.max,
                step,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SafetyCounts {
    pub g: usize,
    pub r: usize,
    pub d: usize,
    pub unverified: usize,
    pub kit_line: usize,
    pub catalog_mismatch: usize,
}

impl Catalog {
    /// Parses the embedded catalog.
    pub fn builtin() -> Result<Catalog, TweakError> {
        Self::parse(CATALOG_JSON)
    }

    /// Parses catalog JSON text.
    pub fn parse(text: &str) -> Result<Catalog, TweakError> {
        let catalog: Catalog =
            serde_json::from_str(text).map_err(|e| TweakError::Catalog(format!("json: {e}")))?;
        catalog.validate()?;
        Ok(catalog)
    }

    /// Structural checks shared by tests and runtime construction.
    pub fn validate(&self) -> Result<(), TweakError> {
        if self.schema != 1 {
            return Err(TweakError::Catalog(format!(
                "unsupported schema {} (expected 1)",
                self.schema
            )));
        }
        if self.settings.is_empty() {
            return Err(TweakError::Catalog("settings is empty".into()));
        }
        let mut seen = BTreeMap::new();
        for s in &self.settings {
            if seen.insert(s.id.clone(), ()).is_some() {
                return Err(TweakError::Catalog(format!("duplicate setting id '{}'", s.id)));
            }
            if s.id.trim().is_empty() || s.title_tr.trim().is_empty() || s.category.trim().is_empty() {
                return Err(TweakError::Catalog(format!(
                    "setting '{}' is missing id/title_tr/category",
                    s.id
                )));
            }
            match s.safety.as_str() {
                "G" => {
                    if s.verified == "unverified" || s.kit_sites.is_empty() {
                        return Err(TweakError::Catalog(format!(
                            "safe setting '{}' has no kit evidence or is marked unverified",
                            s.id
                        )));
                    }
                    let range = s.range.as_ref().ok_or_else(|| {
                        TweakError::Catalog(format!("safe setting '{}' has no range", s.id))
                    })?;
                    if range.min > range.max || range.step <= 0 {
                        return Err(TweakError::Catalog(format!(
                            "safe setting '{}' has an invalid range",
                            s.id
                        )));
                    }
                    let default = s.default.ok_or_else(|| {
                        TweakError::Catalog(format!("safe setting '{}' has no kit default", s.id))
                    })?;
                    s.validate_value(default).map_err(|e| {
                        TweakError::Catalog(format!("default of '{}' is invalid: {e}", s.id))
                    })?;
                }
                "R" | "D" => {}
                other => {
                    return Err(TweakError::Catalog(format!(
                        "setting '{}' has unknown safety '{other}'",
                        s.id
                    )))
                }
            }
            for site in &s.kit_sites {
                let valid = site
                    .rsplit_once(':')
                    .is_some_and(|(file, line)| !file.is_empty() && line.parse::<u32>().is_ok());
                if !valid {
                    return Err(TweakError::Catalog(format!(
                        "setting '{}' has malformed kit_sites entry '{site}' (want file:line)",
                        s.id
                    )));
                }
            }
        }
        for s in &self.settings {
            for c in &s.conflicts {
                if !seen.contains_key(c) {
                    return Err(TweakError::Catalog(format!(
                        "setting '{}' lists unknown conflict '{c}'",
                        s.id
                    )));
                }
            }
        }
        Ok(())
    }

    pub fn get(&self, id: &str) -> Option<&Setting> {
        self.settings.iter().find(|s| s.id == id)
    }

    /// Counts by safety class and verification state.
    pub fn counts(&self) -> SafetyCounts {
        let mut c = SafetyCounts::default();
        for s in &self.settings {
            match s.safety.as_str() {
                "G" => c.g += 1,
                "R" => c.r += 1,
                "D" => c.d += 1,
                _ => {}
            }
            match s.verified.as_str() {
                "unverified" => c.unverified += 1,
                "kit_line" => c.kit_line += 1,
                "catalog_mismatch" => c.catalog_mismatch += 1,
                _ => {}
            }
        }
        c
    }

    /// Records that are `safety == "G"` (the first release's editable set).
    pub fn editable(&self) -> impl Iterator<Item = &Setting> {
        self.settings.iter().filter(|s| s.safety == "G")
    }

    /// Every record with a template, keyed by template name.
    pub fn template_members(&self) -> BTreeMap<&str, Vec<&Setting>> {
        let mut out: BTreeMap<&str, Vec<&Setting>> = BTreeMap::new();
        for s in &self.settings {
            if let Some(name) = &s.uw_template {
                out.entry(name.as_str()).or_default().push(s);
            }
        }
        out
    }
}
