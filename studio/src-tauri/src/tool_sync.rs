//! Safe external tool back-sync bridge (Faz 3):
//! - Record-level `.txt` diffing (troops, items, factions, parties, party_templates)
//!   between staging baseline and tool-edited output using `uw_decomp`
//! - Conflict detection when a target `.uw` file was modified concurrently
//! - Approved + backed-up + atomic `.uw` application with optional `uw check`
//!   verification and automatic rollback on failure
//! - OpenBRF `Resource/*.brf` -> `module.ini` (`load_mod_resource`) sync &
//!   missing `.dds` texture audit via `uw_studio::brf::parse_brf_materials_fast`
//! - `map.txt` (Thorgrim/Cartographer) & `SceneObj/*.sco` (Edit Mode) backed-up sync

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::State;

use crate::commands::{ensure_file_import_inner, run_check_inner};
use crate::platform::{ensure_write_allowed, sha256_hex_of_file, write_file_atomically};
use crate::project_scan::project_uw_paths;
use crate::tool_bridge::ToolSessionRegistry;

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ToolRecordDiff {
    pub(crate) table: String,
    pub(crate) record_id: String,
    /// `"modified"` | `"added"` | `"deleted"`
    pub(crate) kind: String,
    pub(crate) summary: String,
    pub(crate) before_preview: String,
    pub(crate) after_preview: String,
    pub(crate) proposed_uw: String,
    pub(crate) target_file: String,
    pub(crate) conflict: bool,
    pub(crate) conflict_reason: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ToolAssetDiff {
    /// `"map"` | `"scene"` | `"brf"`
    pub(crate) kind: String,
    pub(crate) rel_path: String,
    pub(crate) source_path: String,
    pub(crate) target_path: String,
    pub(crate) summary: String,
    pub(crate) size_bytes: u64,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BrfAssetReport {
    pub(crate) brf_files: Vec<String>,
    pub(crate) missing_module_ini_entries: Vec<String>,
    pub(crate) missing_textures: Vec<String>,
    pub(crate) module_ini_exists: bool,
    pub(crate) applied_entries: Vec<String>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ToolSyncDiffReport {
    pub(crate) session_id: Option<String>,
    pub(crate) tool_id: String,
    pub(crate) workspace: String,
    pub(crate) staging_dir: String,
    pub(crate) records: Vec<ToolRecordDiff>,
    pub(crate) assets: Vec<ToolAssetDiff>,
    pub(crate) brf_report: Option<BrfAssetReport>,
    pub(crate) warnings: Vec<String>,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ApprovedRecordSync {
    pub(crate) table: String,
    pub(crate) record_id: String,
    pub(crate) target_file: String,
    pub(crate) proposed_uw: String,
    /// `"tool"` (apply) | `"keep_project"` (skip)
    pub(crate) resolution: String,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ApprovedAssetSync {
    pub(crate) source_path: String,
    pub(crate) target_path: String,
    pub(crate) rel_path: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ToolSyncApplyResult {
    pub(crate) backup_dir: String,
    pub(crate) written_files: Vec<String>,
    pub(crate) applied_records: usize,
    pub(crate) applied_assets: usize,
    pub(crate) added_brf_entries: Vec<String>,
    pub(crate) verified_with_check: bool,
    pub(crate) note: String,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BackupManifest {
    created_at_ms: u64,
    files: Vec<BackedUpFile>,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct BackedUpFile {
    target_path: String,
    backup_name: String,
    existed: bool,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn file_mtime_ms(path: &Path) -> Option<u64> {
    std::fs::metadata(path)
        .ok()?
        .modified()
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()
        .map(|d| d.as_millis() as u64)
}

fn parse_table_txt(table: &str, text: &str) -> Result<Vec<(String, Value)>, String> {
    match table {
        "troops" => uw_decomp::txt::records_b::parse_troops(text),
        "items" => uw_decomp::txt::records_b::parse_items(text),
        "factions" => uw_decomp::txt::records_a::parse_factions(text),
        "parties" => uw_decomp::txt::records_b::parse_parties(text),
        "party_templates" => uw_decomp::txt::records_b::parse_party_templates(text),
        other => Err(format!("desteklenmeyen tablo: {other}")),
    }
}

fn table_kind_word(table: &str) -> &'static str {
    match table {
        "troops" => "troop",
        "items" => "item",
        "factions" => "faction",
        "parties" => "party",
        "party_templates" => "party_template",
        _ => "record",
    }
}

fn strip_prefix_id(table: &str, raw_id: &str) -> String {
    let prefix = match table {
        "troops" => "trp_",
        "items" => "itm_",
        "factions" => "fac_",
        "parties" => "p_",
        "party_templates" => "pt_",
        _ => "",
    };
    raw_id.strip_prefix(prefix).unwrap_or(raw_id).to_string()
}

fn compact_json_preview(v: &Value) -> String {
    let s = serde_json::to_string_pretty(v).unwrap_or_else(|_| v.to_string());
    if s.len() > 600 {
        format!("{}…", &s[..600])
    } else {
        s
    }
}

fn describe_json_diff(before: Option<&Value>, after: Option<&Value>) -> String {
    match (before, after) {
        (None, Some(_)) => "Yeni kayıt eklendi".into(),
        (Some(_), None) => "Kayıt silindi".into(),
        (Some(b), Some(a)) => {
            let b_arr = b
                .as_object()
                .and_then(|m| m.get("list"))
                .and_then(Value::as_array)
                .or_else(|| b.as_array());
            let a_arr = a
                .as_object()
                .and_then(|m| m.get("list"))
                .and_then(Value::as_array)
                .or_else(|| a.as_array());
            if let (Some(ba), Some(aa)) = (b_arr, a_arr) {
                let mut diffs = Vec::new();
                for idx in 0..ba.len().max(aa.len()) {
                    if ba.get(idx) != aa.get(idx) {
                        diffs.push(format!("#{idx}"));
                        if diffs.len() >= 5 {
                            break;
                        }
                    }
                }
                if diffs.is_empty() {
                    "Kayıt güncellendi".into()
                } else {
                    format!("Değişen alanlar: {}", diffs.join(", "))
                }
            } else {
                "Kayıt güncellendi".into()
            }
        }
        (None, None) => "Değişiklik yok".into(),
    }
}

/// Produce a clean `.uw` patch block comment + override/new scaffold for a record
/// changed in an external `.txt` editor.
pub(crate) fn format_proposed_uw_block(
    table: &str,
    record_id: &str,
    kind: &str,
    after: Option<&Value>,
) -> String {
    let kw = table_kind_word(table);
    let clean_id = strip_prefix_id(table, record_id);
    let begin = format!("// uw-tool-sync:begin {table}:{record_id}");
    let end = format!("// uw-tool-sync:end {table}:{record_id}");
    let mut lines = vec![begin];
    match (kind, after) {
        ("deleted", _) => {
            lines.push(format!("// Araçta silindi: {kw} {clean_id}"));
        }
        (_, Some(val)) => {
            let arr = val
                .as_object()
                .and_then(|m| m.get("list"))
                .and_then(Value::as_array)
                .or_else(|| val.as_array());
            let display_name = arr
                .and_then(|a| a.get(1))
                .and_then(Value::as_str)
                .unwrap_or(&clean_id);
            let plural_name = arr.and_then(|a| a.get(2)).and_then(Value::as_str);
            lines.push(format!(
                "// Harici araç değişikliği ({table} · {record_id})"
            ));
            let header = if kind == "added" {
                format!("new {kw} {clean_id} {{")
            } else {
                format!("override {kw} {clean_id} {{")
            };
            lines.push(header);
            lines.push(format!(
                "  name: \"{}\"",
                display_name.replace('\\', "\\\\").replace('"', "\\\"")
            ));
            if let Some(plural) = plural_name {
                if table == "troops" || table == "items" {
                    lines.push(format!(
                        "  plural: \"{}\"",
                        plural.replace('\\', "\\\\").replace('"', "\\\"")
                    ));
                }
            }
            lines.push("}".into());
        }
        _ => {
            lines.push(format!("// {kw} {clean_id}"));
        }
    }
    lines.push(end);
    lines.join("\n")
}

/// Locate an existing `.uw` file declaring `(table, record_id)`, or default to
/// `tool_edits/<table>.uw`.
fn find_target_uw_file(workspace: &Path, table: &str, record_id: &str) -> String {
    let kw = table_kind_word(table);
    let clean_id = strip_prefix_id(table, record_id);
    let needles = [
        format!("{kw} {clean_id}"),
        format!("{kw}.{clean_id}"),
        format!("{kw} {record_id}"),
        format!("uw-tool-sync:begin {table}:{record_id}"),
    ];
    for rel in project_uw_paths(workspace) {
        let abs = workspace.join(&rel);
        if let Ok(text) = std::fs::read_to_string(&abs) {
            if needles.iter().any(|n| text.contains(n)) {
                return rel;
            }
        }
    }
    format!("tool_edits/{table}.uw")
}

/// Upsert a `// uw-tool-sync:begin <table:id> ... // uw-tool-sync:end <table:id>`
/// section inside `existing` text cleanly without disturbing unrelated code.
pub(crate) fn upsert_tool_sync_block(
    existing: &str,
    table: &str,
    record_id: &str,
    block: &str,
) -> String {
    let begin_marker = format!("// uw-tool-sync:begin {table}:{record_id}");
    let end_marker = format!("// uw-tool-sync:end {table}:{record_id}");
    if let (Some(start), Some(end_pos)) = (existing.find(&begin_marker), existing.find(&end_marker)) {
        if end_pos >= start {
            let after_end = end_pos + end_marker.len();
            let mut out = String::with_capacity(existing.len() + block.len());
            out.push_str(&existing[..start]);
            out.push_str(block);
            out.push_str(&existing[after_end..]);
            return out;
        }
    }
    let mut out = existing.to_string();
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    if !out.is_empty() {
        out.push('\n');
    }
    out.push_str(block);
    out.push('\n');
    out
}

/// Scan `<workspace>/Resource/*.brf`, compare against `module.ini` `load_mod_resource`
/// entries, and inspect BRF material texture slots against `<workspace>/Textures/*.dds`.
pub(crate) fn sync_brf_assets_inner(workspace: &Path, apply: bool) -> Result<BrfAssetReport, String> {
    if !workspace.is_dir() {
        return Err(format!("Mod klasörü bulunamadı: {}", workspace.display()));
    }
    let res_dir = workspace.join("Resource");
    let mut brf_stems: Vec<String> = Vec::new();
    let mut brf_files: Vec<String> = Vec::new();
    let mut referenced_textures: BTreeSet<String> = BTreeSet::new();

    if res_dir.is_dir() {
        let mut entries: Vec<PathBuf> = std::fs::read_dir(&res_dir)
            .map_err(|e| format!("Resource/ okunamadı: {e}"))?
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.is_file()
                    && p.extension()
                        .is_some_and(|e| e.to_string_lossy().eq_ignore_ascii_case("brf"))
            })
            .collect();
        entries.sort();
        for p in entries {
            if let Some(name) = p.file_name().map(|n| n.to_string_lossy().into_owned()) {
                brf_files.push(name);
            }
            if let Some(stem) = p.file_stem().map(|s| s.to_string_lossy().into_owned()) {
                brf_stems.push(stem);
            }
            if let Ok(meta) = std::fs::metadata(&p) {
                if meta.len() <= 64 * 1024 * 1024 {
                    if let Ok(bytes) = std::fs::read(&p) {
                        if let Ok(mats) = uw_studio::brf::parse_brf_materials_fast(&bytes) {
                            for mat in mats.values() {
                                for tex in [
                                    &mat.diffuse_a,
                                    &mat.diffuse_b,
                                    &mat.bump,
                                    &mat.environ,
                                    &mat.specular,
                                ] {
                                    let t = tex.trim();
                                    if !t.is_empty() && !t.eq_ignore_ascii_case("none") {
                                        referenced_textures.insert(t.to_ascii_lowercase());
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    let mut available_textures: BTreeSet<String> = BTreeSet::new();
    let tex_dir = workspace.join("Textures");
    if tex_dir.is_dir() {
        if let Ok(rd) = std::fs::read_dir(&tex_dir) {
            for e in rd.flatten() {
                let p = e.path();
                if p.is_file() {
                    if let Some(stem) = p.file_stem().map(|s| s.to_string_lossy().to_ascii_lowercase())
                    {
                        available_textures.insert(stem);
                    }
                }
            }
        }
    }
    let missing_textures: Vec<String> = referenced_textures
        .into_iter()
        .filter(|t| !available_textures.contains(t))
        .collect();

    let module_ini = workspace.join("module.ini");
    let module_ini_exists = module_ini.is_file();
    let ini_text = if module_ini_exists {
        std::fs::read_to_string(&module_ini).unwrap_or_default()
    } else {
        String::new()
    };

    let mut declared: BTreeSet<String> = BTreeSet::new();
    for line in ini_text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('#') || trimmed.starts_with(';') {
            continue;
        }
        if let Some((lhs, rhs)) = trimmed.split_once('=') {
            if lhs.trim().eq_ignore_ascii_case("load_mod_resource") {
                let val = rhs.split('#').next().unwrap_or(rhs).trim();
                if !val.is_empty() {
                    declared.insert(val.to_ascii_lowercase());
                }
            }
        }
    }

    let missing_entries: Vec<String> = brf_stems
        .into_iter()
        .filter(|stem| !declared.contains(&stem.to_ascii_lowercase()))
        .collect();

    let mut applied_entries = Vec::new();
    if apply && !missing_entries.is_empty() {
        ensure_write_allowed(&module_ini.to_string_lossy())?;
        let line_ending = if ini_text.contains("\r\n") { "\r\n" } else { "\n" };
        let mut updated = ini_text;
        if !updated.is_empty() && !updated.ends_with('\n') {
            updated.push_str(line_ending);
        }
        for stem in &missing_entries {
            updated.push_str(&format!("load_mod_resource = {stem}{line_ending}"));
            applied_entries.push(stem.clone());
        }
        write_file_atomically(&module_ini, updated.as_bytes())?;
    }

    Ok(BrfAssetReport {
        brf_files,
        missing_module_ini_entries: if apply { Vec::new() } else { missing_entries },
        missing_textures,
        module_ini_exists,
        applied_entries,
    })
}

pub(crate) fn diff_tool_changes_inner(
    workspace: &Path,
    tool_id: &str,
    staging_dir: &Path,
    baseline_dir: &Path,
    session_id: Option<String>,
    session_started_at_ms: Option<u64>,
) -> Result<ToolSyncDiffReport, String> {
    if !workspace.is_dir() {
        return Err(format!("Mod klasörü bulunamadı: {}", workspace.display()));
    }
    let mut records = Vec::new();
    let mut assets = Vec::new();
    let mut warnings = Vec::new();

    const TABLES: &[(&str, &str)] = &[
        ("troops", "troops.txt"),
        ("items", "item_kinds1.txt"),
        ("factions", "factions.txt"),
        ("parties", "parties.txt"),
        ("party_templates", "party_templates.txt"),
    ];

    if staging_dir.is_dir() && baseline_dir.is_dir() {
        for (table, file_name) in TABLES {
            let base_file = baseline_dir.join(file_name);
            let work_file = staging_dir.join(file_name);
            if !work_file.is_file() || !base_file.is_file() {
                continue;
            }
            if sha256_hex_of_file(&base_file).ok() == sha256_hex_of_file(&work_file).ok() {
                continue;
            }
            let base_txt = match std::fs::read_to_string(&base_file) {
                Ok(t) => t,
                Err(e) => {
                    warnings.push(format!("{file_name} başlangıç kopyası okunamadı: {e}"));
                    continue;
                }
            };
            let work_txt = match std::fs::read_to_string(&work_file) {
                Ok(t) => t,
                Err(e) => {
                    warnings.push(format!("{file_name} çalışma kopyası okunamadı: {e}"));
                    continue;
                }
            };
            let before_recs = match parse_table_txt(table, &base_txt) {
                Ok(r) => r,
                Err(e) => {
                    warnings.push(format!("{file_name} başlangıç ayrıştırması başarısız: {e}"));
                    continue;
                }
            };
            let after_recs = match parse_table_txt(table, &work_txt) {
                Ok(r) => r,
                Err(e) => {
                    warnings.push(format!("{file_name} değişiklik ayrıştırması başarısız: {e}"));
                    continue;
                }
            };

            let before_map: BTreeMap<String, Value> = before_recs.into_iter().collect();
            let after_map: BTreeMap<String, Value> = after_recs.into_iter().collect();
            let all_ids: BTreeSet<&String> = before_map.keys().chain(after_map.keys()).collect();

            for id in all_ids {
                let b = before_map.get(id);
                let a = after_map.get(id);
                if b == a {
                    continue;
                }
                let kind = match (b, a) {
                    (None, Some(_)) => "added",
                    (Some(_), None) => "deleted",
                    (Some(_), Some(_)) => "modified",
                    (None, None) => continue,
                };
                let target_file = find_target_uw_file(workspace, table, id);
                let target_abs = workspace.join(&target_file);
                let (conflict, conflict_reason) = match (session_started_at_ms, file_mtime_ms(&target_abs)) {
                    (Some(started), Some(mtime)) if mtime > started => (
                        true,
                        Some(format!(
                            "{target_file} araç açıkken düzenlendi — araçtakini alabilir veya projedekini koruyabilirsin."
                        )),
                    ),
                    _ => (false, None),
                };
                records.push(ToolRecordDiff {
                    table: (*table).to_string(),
                    record_id: id.clone(),
                    kind: kind.to_string(),
                    summary: describe_json_diff(b, a),
                    before_preview: b.map(compact_json_preview).unwrap_or_else(|| "(yok)".into()),
                    after_preview: a.map(compact_json_preview).unwrap_or_else(|| "(silindi)".into()),
                    proposed_uw: format_proposed_uw_block(table, id, kind, a),
                    target_file,
                    conflict,
                    conflict_reason,
                });
            }
        }

        // Check map.txt changes (Thorgrim / Cartographer)
        let base_map = baseline_dir.join("map.txt");
        let work_map = staging_dir.join("map.txt");
        if work_map.is_file()
            && sha256_hex_of_file(&base_map).ok() != sha256_hex_of_file(&work_map).ok()
        {
            let size_bytes = std::fs::metadata(&work_map).map(|m| m.len()).unwrap_or(0);
            assets.push(ToolAssetDiff {
                kind: "map".into(),
                rel_path: "map.txt".into(),
                source_path: work_map.display().to_string(),
                target_path: workspace.join("map.txt").display().to_string(),
                summary: format!("Dünya haritası değişti ({size_bytes} bayt)"),
                size_bytes,
            });
        }
    }

    // Check Edit Mode SceneObj/*.sco changes
    if tool_id == "edit_mode" && staging_dir.is_dir() {
        let project_scene_dir = workspace.join("SceneObj");
        if let Ok(rd) = std::fs::read_dir(staging_dir) {
            for e in rd.flatten() {
                let src = e.path();
                if src.is_file()
                    && src
                        .extension()
                        .is_some_and(|x| x.to_string_lossy().eq_ignore_ascii_case("sco"))
                {
                    let name = src.file_name().unwrap_or_default().to_string_lossy().into_owned();
                    let dst = project_scene_dir.join(&name);
                    let src_canon = src.canonicalize().ok();
                    let dst_canon = dst.canonicalize().ok();
                    if src_canon.is_some() && src_canon == dst_canon {
                        continue;
                    }
                    if !dst.is_file() || sha256_hex_of_file(&src).ok() != sha256_hex_of_file(&dst).ok() {
                        let size_bytes = std::fs::metadata(&src).map(|m| m.len()).unwrap_or(0);
                        assets.push(ToolAssetDiff {
                            kind: "scene".into(),
                            rel_path: format!("SceneObj/{name}"),
                            source_path: src.display().to_string(),
                            target_path: dst.display().to_string(),
                            summary: format!("Sahne dosyası güncellendi ({size_bytes} bayt)"),
                            size_bytes,
                        });
                    }
                }
            }
        }
    }

    let brf_report = if tool_id == "openbrf" || workspace.join("Resource").is_dir() {
        sync_brf_assets_inner(workspace, false).ok()
    } else {
        None
    };

    Ok(ToolSyncDiffReport {
        session_id,
        tool_id: tool_id.to_string(),
        workspace: workspace.display().to_string(),
        staging_dir: staging_dir.display().to_string(),
        records,
        assets,
        brf_report,
        warnings,
    })
}

fn rollback_backups(backup_dir: &Path, backed: &[BackedUpFile]) {
    for item in backed {
        let target = Path::new(&item.target_path);
        if item.existed {
            let bak = backup_dir.join(&item.backup_name);
            if let Ok(bytes) = std::fs::read(&bak) {
                let _ = write_file_atomically(target, &bytes);
            }
        } else {
            let _ = std::fs::remove_file(target);
        }
    }
}

pub(crate) fn apply_tool_changes_inner(
    workspace: &Path,
    records: &[ApprovedRecordSync],
    assets: &[ApprovedAssetSync],
    apply_module_ini_brfs: bool,
    verify_with_check: bool,
) -> Result<ToolSyncApplyResult, String> {
    if !workspace.is_dir() {
        return Err(format!("Mod klasörü bulunamadı: {}", workspace.display()));
    }
    let backup_dir = workspace
        .join(".uw-studio")
        .join("backups")
        .join("tool-sync")
        .join(now_ms().to_string());
    ensure_write_allowed(&backup_dir.to_string_lossy())?;
    std::fs::create_dir_all(&backup_dir)
        .map_err(|e| format!("yedek klasörü oluşturulamadı: {e}"))?;

    let approved_records: Vec<&ApprovedRecordSync> = records
        .iter()
        .filter(|r| r.resolution == "tool")
        .collect();

    // Collect every file we are about to touch and back it up BEFORE writing a single byte.
    let mut targets_to_backup: BTreeSet<PathBuf> = BTreeSet::new();
    for r in &approved_records {
        targets_to_backup.insert(workspace.join(&r.target_file));
    }
    for a in assets {
        targets_to_backup.insert(PathBuf::from(&a.target_path));
    }
    if apply_module_ini_brfs {
        targets_to_backup.insert(workspace.join("module.ini"));
    }
    if !approved_records.is_empty() && workspace.join("main.uw").is_file() {
        targets_to_backup.insert(workspace.join("main.uw"));
    }

    let mut backed: Vec<BackedUpFile> = Vec::new();
    for (idx, target) in targets_to_backup.iter().enumerate() {
        ensure_write_allowed(&target.to_string_lossy())?;
        let backup_name = format!(
            "{idx:03}_{}",
            target
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "file".into())
        );
        let existed = target.is_file();
        if existed {
            let bytes = std::fs::read(target)
                .map_err(|e| format!("yedeklenemedi ({}): {e}", target.display()))?;
            write_file_atomically(&backup_dir.join(&backup_name), &bytes)?;
        }
        backed.push(BackedUpFile {
            target_path: target.display().to_string(),
            backup_name,
            existed,
        });
    }
    let manifest = BackupManifest {
        created_at_ms: now_ms(),
        files: backed.clone(),
    };
    let manifest_json = serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?;
    write_file_atomically(&backup_dir.join("manifest.json"), manifest_json.as_bytes())?;

    // Baseline check error count before modifying .uw files so rollback only triggers on NEW errors.
    let before_check_errors = if verify_with_check && !approved_records.is_empty() {
        run_check_inner(workspace.display().to_string())
            .ok()
            .map(|diags| {
                diags
                    .iter()
                    .filter(|d| d.severity.eq_ignore_ascii_case("error"))
                    .count()
            })
    } else {
        None
    };

    let mut written_files: BTreeSet<String> = BTreeSet::new();
    let mut newly_created_uw: Vec<PathBuf> = Vec::new();

    // 1) Apply approved record edits per target file
    let mut by_file: BTreeMap<String, Vec<&ApprovedRecordSync>> = BTreeMap::new();
    for r in &approved_records {
        by_file.entry(r.target_file.clone()).or_default().push(r);
    }
    for (rel_file, recs) in by_file {
        let abs = workspace.join(&rel_file);
        if let Some(parent) = abs.parent() {
            if let Err(e) = std::fs::create_dir_all(parent) {
                rollback_backups(&backup_dir, &backed);
                return Err(format!("klasör oluşturulamadı ({}): {e}", parent.display()));
            }
        }
        let was_new = !abs.is_file();
        let mut text = if was_new {
            String::new()
        } else {
            match std::fs::read_to_string(&abs) {
                Ok(t) => t,
                Err(e) => {
                    rollback_backups(&backup_dir, &backed);
                    return Err(format!("dosya okunamadı ({}): {e}", abs.display()));
                }
            }
        };
        for r in recs {
            text = upsert_tool_sync_block(&text, &r.table, &r.record_id, &r.proposed_uw);
        }
        if let Err(e) = write_file_atomically(&abs, text.as_bytes()) {
            rollback_backups(&backup_dir, &backed);
            return Err(format!("dosya yazılamadı ({}): {e}", abs.display()));
        }
        written_files.insert(rel_file);
        if was_new {
            newly_created_uw.push(abs);
        }
    }

    // Ensure new tool_edits/*.uw files are imported from main.uw when present
    let ws_str = workspace.display().to_string();
    for new_uw in &newly_created_uw {
        let _ = ensure_file_import_inner(&ws_str, &new_uw.display().to_string());
    }

    // 2) Apply approved asset copies (map.txt, SceneObj/*.sco)
    for asset in assets {
        let src = Path::new(&asset.source_path);
        let dst = Path::new(&asset.target_path);
        if let Some(parent) = dst.parent() {
            if let Err(e) = std::fs::create_dir_all(parent) {
                rollback_backups(&backup_dir, &backed);
                return Err(format!("hedef klasör oluşturulamadı: {e}"));
            }
        }
        let bytes = match std::fs::read(src) {
            Ok(b) => b,
            Err(e) => {
                rollback_backups(&backup_dir, &backed);
                return Err(format!("kaynak dosya okunamadı ({}): {e}", src.display()));
            }
        };
        if let Err(e) = write_file_atomically(dst, &bytes) {
            rollback_backups(&backup_dir, &backed);
            return Err(format!("varlık yazılamadı ({}): {e}", dst.display()));
        }
        written_files.insert(asset.rel_path.clone());
    }

    // 3) Apply missing BRF load_mod_resource entries into module.ini
    let added_brf_entries = if apply_module_ini_brfs {
        match sync_brf_assets_inner(workspace, true) {
            Ok(rep) => {
                if !rep.applied_entries.is_empty() {
                    written_files.insert("module.ini".into());
                }
                rep.applied_entries
            }
            Err(e) => {
                rollback_backups(&backup_dir, &backed);
                return Err(e);
            }
        }
    } else {
        Vec::new()
    };

    // 4) Optional `uw check` verification with automatic rollback on newly introduced errors
    let mut verified_with_check = false;
    if let Some(prev_err_count) = before_check_errors {
        if let Ok(after_diags) = run_check_inner(workspace.display().to_string()) {
            verified_with_check = true;
            let after_err_count = after_diags
                .iter()
                .filter(|d| d.severity.eq_ignore_ascii_case("error"))
                .count();
            if after_err_count > prev_err_count {
                rollback_backups(&backup_dir, &backed);
                let first_msg = after_diags
                    .iter()
                    .find(|d| d.severity.eq_ignore_ascii_case("error"))
                    .map(|d| format!("{}:{}: {}", d.file, d.line, d.message))
                    .unwrap_or_else(|| "sözdizimi/denetim hatası".into());
                return Err(format!(
                    "Yazım sonrası `uw check` yeni hata buldu ({after_err_count} > {prev_err_count}); tüm dosyalar yedekten otomatik geri yüklendi. İlk hata: {first_msg}"
                ));
            }
        }
    }

    let note = format!(
        "{} kayıt, {} varlık ve {} BRF girişi yedeklenerek projeye uygulandı.",
        approved_records.len(),
        assets.len(),
        added_brf_entries.len()
    );
    Ok(ToolSyncApplyResult {
        backup_dir: backup_dir.display().to_string(),
        written_files: written_files.into_iter().collect(),
        applied_records: approved_records.len(),
        applied_assets: assets.len(),
        added_brf_entries,
        verified_with_check,
        note,
    })
}

#[tauri::command]
pub(crate) async fn diff_tool_changes(
    session_id: String,
    state: State<'_, Arc<ToolSessionRegistry>>,
) -> Result<ToolSyncDiffReport, String> {
    let session = state
        .get(&session_id)?
        .ok_or_else(|| format!("Araç oturumu bulunamadı: {session_id}"))?;
    tauri::async_runtime::spawn_blocking(move || {
        diff_tool_changes_inner(
            Path::new(&session.workspace),
            &session.tool_id,
            Path::new(&session.staging_dir),
            Path::new(&session.baseline_dir),
            Some(session.session_id),
            Some(session.started_at_ms),
        )
    })
    .await
    .map_err(|e| format!("tool diff task panicked: {e}"))?
}

#[tauri::command]
pub(crate) async fn apply_tool_changes(
    workspace: String,
    records: Vec<ApprovedRecordSync>,
    assets: Vec<ApprovedAssetSync>,
    apply_module_ini_brfs: bool,
) -> Result<ToolSyncApplyResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        apply_tool_changes_inner(
            Path::new(&workspace),
            &records,
            &assets,
            apply_module_ini_brfs,
            true,
        )
    })
    .await
    .map_err(|e| format!("tool apply task panicked: {e}"))?
}

#[tauri::command]
pub(crate) async fn sync_brf_assets(
    workspace: String,
    apply: bool,
) -> Result<BrfAssetReport, String> {
    tauri::async_runtime::spawn_blocking(move || sync_brf_assets_inner(Path::new(&workspace), apply))
        .await
        .map_err(|e| format!("brf sync task panicked: {e}"))?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "uw_tool_sync_{}_{}",
            tag,
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn sample_factions_txt(kingdom_name: &str) -> String {
        format!(
            "factionsfile version 1\n1\nfac_kingdom_1 {kingdom_name} 0 11184810\n 0.900000\n0 \n"
        )
    }

    #[test]
    fn diff_and_apply_faction_roundtrip_with_backup_and_conflict() {
        let dir = temp_dir("roundtrip");
        let ws = dir.join("mod");
        let base = dir.join("baseline");
        let stage = dir.join("staging");
        std::fs::create_dir_all(&ws).unwrap();
        std::fs::create_dir_all(&base).unwrap();
        std::fs::create_dir_all(&stage).unwrap();

        std::fs::write(ws.join("main.uw"), "// main\n").unwrap();
        std::fs::write(base.join("factions.txt"), sample_factions_txt("Kingdom_of_Swadia")).unwrap();
        std::fs::write(stage.join("factions.txt"), sample_factions_txt("Swadian_Empire")).unwrap();

        let report = diff_tool_changes_inner(&ws, "morgh", &stage, &base, Some("s1".into()), Some(u64::MAX))
            .expect("diff");
        assert_eq!(report.records.len(), 1);
        assert_eq!(report.records[0].table, "factions");
        assert_eq!(report.records[0].record_id, "fac_kingdom_1");
        assert_eq!(report.records[0].kind, "modified");
        assert!(!report.records[0].conflict);
        assert!(report.records[0].proposed_uw.contains("Swadian Empire"));

        let approved = vec![ApprovedRecordSync {
            table: report.records[0].table.clone(),
            record_id: report.records[0].record_id.clone(),
            target_file: report.records[0].target_file.clone(),
            proposed_uw: report.records[0].proposed_uw.clone(),
            resolution: "tool".into(),
        }];
        let applied = apply_tool_changes_inner(&ws, &approved, &[], false, false).expect("apply");
        assert_eq!(applied.applied_records, 1);
        assert!(Path::new(&applied.backup_dir).join("manifest.json").is_file());

        let written = std::fs::read_to_string(ws.join("tool_edits").join("factions.uw")).unwrap();
        assert!(written.contains("override faction kingdom_1"));
        assert!(written.contains("Swadian Empire"));

        // Now simulate a concurrent edit after session start=0 -> conflict must trigger!
        let conflict_report =
            diff_tool_changes_inner(&ws, "morgh", &stage, &base, Some("s2".into()), Some(1))
                .expect("diff conflict");
        assert_eq!(conflict_report.records.len(), 1);
        assert!(conflict_report.records[0].conflict);
        assert!(conflict_report.records[0].conflict_reason.is_some());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn brf_asset_sync_detects_missing_load_mod_resource_and_is_idempotent() {
        let dir = temp_dir("brf_sync");
        std::fs::create_dir_all(dir.join("Resource")).unwrap();
        std::fs::write(dir.join("Resource").join("custom_weapons.brf"), b"not-a-real-brf").unwrap();
        std::fs::write(dir.join("Resource").join("existing_pack.brf"), b"not-a-real-brf").unwrap();
        std::fs::write(
            dir.join("module.ini"),
            "module_name = Demo\nload_mod_resource = existing_pack\n",
        )
        .unwrap();

        let preview = sync_brf_assets_inner(&dir, false).expect("preview");
        assert_eq!(preview.brf_files.len(), 2);
        assert_eq!(preview.missing_module_ini_entries, vec!["custom_weapons"]);

        let applied = sync_brf_assets_inner(&dir, true).expect("apply");
        assert_eq!(applied.applied_entries, vec!["custom_weapons"]);
        let ini = std::fs::read_to_string(dir.join("module.ini")).unwrap();
        assert!(ini.contains("load_mod_resource = custom_weapons"));

        // Second run must find 0 missing entries
        let second = sync_brf_assets_inner(&dir, false).expect("second");
        assert!(second.missing_module_ini_entries.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn map_and_sco_asset_sync_copies_with_backup() {
        let dir = temp_dir("asset_sync");
        let ws = dir.join("mod");
        let stage = dir.join("stage");
        std::fs::create_dir_all(ws.join("SceneObj")).unwrap();
        std::fs::create_dir_all(&stage).unwrap();

        std::fs::write(ws.join("map.txt"), "OLD_MAP").unwrap();
        std::fs::write(stage.join("map.txt"), "NEW_MAP_DATA").unwrap();
        std::fs::write(stage.join("scn_town_1.sco"), b"SCO_BYTES").unwrap();

        let assets = vec![
            ApprovedAssetSync {
                source_path: stage.join("map.txt").display().to_string(),
                target_path: ws.join("map.txt").display().to_string(),
                rel_path: "map.txt".into(),
            },
            ApprovedAssetSync {
                source_path: stage.join("scn_town_1.sco").display().to_string(),
                target_path: ws.join("SceneObj").join("scn_town_1.sco").display().to_string(),
                rel_path: "SceneObj/scn_town_1.sco".into(),
            },
        ];

        let res = apply_tool_changes_inner(&ws, &[], &assets, false, false).expect("apply assets");
        assert_eq!(res.applied_assets, 2);
        assert_eq!(std::fs::read_to_string(ws.join("map.txt")).unwrap(), "NEW_MAP_DATA");
        assert_eq!(
            std::fs::read(ws.join("SceneObj").join("scn_town_1.sco")).unwrap(),
            b"SCO_BYTES"
        );
        // Backup directory must preserve the old map.txt
        let bak_dir = PathBuf::from(&res.backup_dir);
        let manifest: BackupManifest =
            serde_json::from_str(&std::fs::read_to_string(bak_dir.join("manifest.json")).unwrap())
                .unwrap();
        let old_map_entry = manifest
            .files
            .iter()
            .find(|f| f.target_path.ends_with("map.txt"))
            .expect("map backup entry");
        assert!(old_map_entry.existed);
        assert_eq!(
            std::fs::read_to_string(bak_dir.join(&old_map_entry.backup_name)).unwrap(),
            "OLD_MAP"
        );

        // Verify rollback helper restores original map.txt and deletes newly created .sco
        rollback_backups(&bak_dir, &manifest.files);
        assert_eq!(std::fs::read_to_string(ws.join("map.txt")).unwrap(), "OLD_MAP");
        assert!(!ws.join("SceneObj").join("scn_town_1.sco").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn upsert_replaces_existing_block_in_place() {
        let initial = "// top\n\n// uw-tool-sync:begin troops:trp_a\noverride troop a {\n  name: \"Old\"\n}\n// uw-tool-sync:end troops:trp_a\n\n// bottom\n";
        let updated = upsert_tool_sync_block(
            initial,
            "troops",
            "trp_a",
            "// uw-tool-sync:begin troops:trp_a\noverride troop a {\n  name: \"New\"\n}\n// uw-tool-sync:end troops:trp_a",
        );
        assert!(updated.contains("// top"));
        assert!(updated.contains("// bottom"));
        assert!(updated.contains("name: \"New\""));
        assert!(!updated.contains("name: \"Old\""));
    }
}
