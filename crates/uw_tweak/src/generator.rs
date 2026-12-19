//! Grid state -> `ayarlar/denge.uw` source generation and `// ayar: id=value` readback.
//!
//! Unchanged values (equal to the kit default) produce no override and no assignment
//! comment. Unknown, read-only, out-of-range and template-less values are rejected; a
//! target may have only one owning template (conflicts fail closed).

use std::collections::{BTreeMap, BTreeSet};

use crate::catalog::{Catalog, Setting};
use crate::error::TweakError;
use crate::template::{TemplateStatus, Templates};

pub const GENERATED_FILE_HEADER: &str =
    "// ayarlar/denge.uw — Oyun Ayarları ızgarasından üretildi (elle de düzenlenebilir).";
pub const READBACK_PREFIX: &str = "// ayar: ";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Generated {
    /// Complete UTF-8 `.uw` source for `ayarlar/denge.uw` (LF line endings).
    pub source: String,
    /// Non-default settings emitted, sorted by id.
    pub changed: BTreeMap<String, i64>,
    /// Template bodies present in `source`, sorted by template name.
    pub templates: Vec<TemplateUse>,
    /// True when no setting differs from its kit default (skeleton file only).
    pub skeleton: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateUse {
    pub name: String,
    pub kit_target: String,
    pub kit_span: String,
    /// Placeholder ids whose value differs from the kit default.
    pub changed_settings: Vec<String>,
    /// Every placeholder value the rendered body used (including defaults).
    pub values: BTreeMap<String, i64>,
}

/// The full default state of every editable (`safety == "G"`) setting.
pub fn default_state(catalog: &Catalog) -> BTreeMap<String, i64> {
    catalog
        .editable()
        .filter_map(|s| s.default.map(|d| (s.id.clone(), d)))
        .collect()
}

/// Generates `ayarlar/denge.uw` from a desired-value grid state.
///
/// `state` may contain any subset of setting ids; values equal to the kit default are
/// ignored (no generation), values of `R`/`D` records are read-only errors.
pub fn generate(
    catalog: &Catalog,
    templates: &Templates,
    state: &BTreeMap<String, i64>,
) -> Result<Generated, TweakError> {
    let mut changed: BTreeMap<String, i64> = BTreeMap::new();
    for (id, &value) in state {
        let setting = catalog
            .get(id)
            .ok_or_else(|| TweakError::UnknownSetting(id.clone()))?;
        if setting.safety != "G" {
            return Err(TweakError::ReadOnly {
                id: id.clone(),
                safety: setting.safety.clone(),
            });
        }
        setting.validate_value(value)?;
        let Some(default) = setting.default else {
            return Err(TweakError::Catalog(format!(
                "safe setting '{id}' has no kit default"
            )));
        };
        if value == default {
            continue; // unchanged: no command and no output
        }
        changed.insert(id.clone(), value);
    }

    if changed.is_empty() {
        let source = format!(
            "{GENERATED_FILE_HEADER}\n// Geri okuma: her değişen ayar için `// ayar: <id>=<değer>` yorumu.\n// Değişen ayar yok.\n"
        );
        return Ok(Generated {
            source,
            changed,
            templates: Vec::new(),
            skeleton: true,
        });
    }

    // Resolve each changed setting to its template, refusing missing/disabled/mismatched
    // templates before anything is rendered.
    let mut groups: BTreeMap<String, Vec<&Setting>> = BTreeMap::new();
    let mut targets: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut target_members: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for id in changed.keys() {
        let setting = catalog.get(id).expect("checked above");
        let Some(template_name) = &setting.uw_template else {
            return Err(TweakError::MissingTemplate { id: id.clone() });
        };
        let Some(template) = templates.get(template_name) else {
            return Err(TweakError::Template(format!(
                "setting '{id}' names unknown template '{template_name}'"
            )));
        };
        if template.status != TemplateStatus::Enabled {
            return Err(TweakError::TemplateDisabled {
                template: template.name.clone(),
                reason: template
                    .disabled_reason
                    .clone()
                    .unwrap_or_else(|| "disabled template".into()),
            });
        }
        let Some(setting_target) = &setting.kit_target else {
            return Err(TweakError::TargetMismatch {
                id: id.clone(),
                setting_target: "<none>".into(),
                template_target: template.kit_target.clone(),
            });
        };
        if setting_target != &template.kit_target {
            return Err(TweakError::TargetMismatch {
                id: id.clone(),
                setting_target: setting_target.clone(),
                template_target: template.kit_target.clone(),
            });
        }
        if !template.placeholders.contains(id) {
            return Err(TweakError::Template(format!(
                "template '{}' has no placeholder for setting '{id}'",
                template.name
            )));
        }
        targets
            .entry(setting_target.clone())
            .or_default()
            .insert(template.name.clone());
        target_members
            .entry(setting_target.clone())
            .or_default()
            .push(id.clone());
        groups.entry(template.name.clone()).or_default().push(setting);
    }
    for (target, owners) in &targets {
        if owners.len() > 1 {
            let mut settings = target_members.get(target).cloned().unwrap_or_default();
            settings.sort();
            settings.dedup();
            return Err(TweakError::Conflict {
                target: target.clone(),
                settings,
            });
        }
    }

    let mut template_uses = Vec::new();
    let mut bodies = Vec::new();
    for (template_name, _members) in &groups {
        let template = templates.get(template_name).expect("checked above");
        let mut values: BTreeMap<String, i64> = BTreeMap::new();
        let mut changed_settings = Vec::new();
        for placeholder in &template.placeholders {
            let setting = catalog.get(placeholder).ok_or_else(|| {
                TweakError::Catalog(format!(
                    "template '{}' placeholder '{placeholder}' is not in the catalog",
                    template.name
                ))
            })?;
            if setting.safety != "G" {
                return Err(TweakError::ReadOnly {
                    id: placeholder.clone(),
                    safety: setting.safety.clone(),
                });
            }
            if setting.uw_template.as_deref() != Some(template.name.as_str()) {
                return Err(TweakError::Template(format!(
                    "template '{}' placeholder '{}' belongs to template {:?}",
                    template.name, placeholder, setting.uw_template
                )));
            }
            let value = match state.get(placeholder) {
                Some(&v) => v,
                None => setting.default.ok_or_else(|| {
                    TweakError::Catalog(format!("safe setting '{placeholder}' has no default"))
                })?,
            };
            setting.validate_value(value)?;
            if Some(value) != setting.default {
                changed_settings.push(placeholder.clone());
            }
            values.insert(placeholder.clone(), value);
        }
        let rendered = template.render(&values)?;
        bodies.push(format!(
            "// şablon: {} · kit: {} · native.lock: {}={}\n{}",
            template.name,
            template.kit_span,
            template.native_lock.id,
            template.native_lock.fingerprint,
            rendered
        ));
        template_uses.push(TemplateUse {
            name: template.name.clone(),
            kit_target: template.kit_target.clone(),
            kit_span: template.kit_span.clone(),
            changed_settings,
            values,
        });
    }

    let mut source = String::new();
    source.push_str(GENERATED_FILE_HEADER);
    source.push('\n');
    source.push_str("// Geri okuma: her değişen ayar için `// ayar: <id>=<değer>` yorumu.\n");
    let names: Vec<&str> = template_uses.iter().map(|t| t.name.as_str()).collect();
    source.push_str(&format!("// şablonlar: {}\n", names.join(", ")));
    for (id, value) in &changed {
        source.push_str(&format!("{READBACK_PREFIX}{id}={value}\n"));
    }
    for body in &bodies {
        source.push('\n');
        source.push_str(body);
    }
    if !source.ends_with('\n') {
        source.push('\n');
    }
    Ok(Generated {
        source,
        changed,
        templates: template_uses,
        skeleton: false,
    })
}

/// Reads `// ayar: id=value` assignment comments back into a map of non-default edits.
///
/// Unknown ids, malformed assignment lines, read-only ids, out-of-range values and
/// conflicting duplicate assignments are errors; other comments are ignored.
pub fn read_assignments(source: &str, catalog: &Catalog) -> Result<BTreeMap<String, i64>, TweakError> {
    let mut out: BTreeMap<String, i64> = BTreeMap::new();
    for (index, raw) in source.lines().enumerate() {
        let line = raw.trim();
        let Some(comment) = line.strip_prefix("//") else {
            continue;
        };
        let comment = comment.trim();
        let Some(rest) = comment.strip_prefix("ayar:") else {
            continue;
        };
        let rest = rest.trim();
        let Some((id, value)) = rest.split_once('=') else {
            return Err(TweakError::Readback(format!(
                "line {}: expected `// ayar: <id>=<value>`, found `{}`",
                index + 1,
                raw.trim()
            )));
        };
        let id = id.trim();
        let value_text = value.trim();
        if id.is_empty()
            || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            || value_text.is_empty()
        {
            return Err(TweakError::Readback(format!(
                "line {}: malformed assignment `{}`",
                index + 1,
                raw.trim()
            )));
        }
        let value = value_text.parse::<i64>().map_err(|_| {
            TweakError::Readback(format!(
                "line {}: value `{value_text}` for `{id}` is not a whole number",
                index + 1
            ))
        })?;
        let setting = catalog
            .get(id)
            .ok_or_else(|| TweakError::UnknownSetting(id.to_owned()))?;
        setting.validate_value(value)?;
        if let Some(previous) = out.get(id) {
            if *previous != value {
                return Err(TweakError::Readback(format!(
                    "line {}: conflicting duplicate value for `{id}` ({previous} vs {value})",
                    index + 1
                )));
            }
        }
        out.insert(id.to_owned(), value);
    }
    Ok(out)
}
