//! Typed project-record reading for the Table Editor (backend side).
//!
//! Walks a core UW project (`main.uw` + every project `.uw` file at the root
//! or under any folders, the same file set and skip rules the compiler uses),
//! parses each file with
//! `uw_core::parse`, and reports every `new … like …` / record `override …`
//! declaration with schema-typed fields. Effective values are decoded the
//! compiler's own way: print the atlas base record
//! (`uw_decomp::records::print_with_blocks`), substitute the written fields
//! (whole-field lines, or packed `bits` parts via `uw_patch::record::set_part`),
//! then read the result back with `uw_record_patch::read_record_value`.
//! Validation reruns the record layer (`patch_new_record` /
//! `patch_record_entry`) so an editor row carries the same verdict the build
//! would give. Without a reachable atlas the decode is skipped honestly:
//! written fields only, plus a warning — inherited values are never invented.
//!
//! Kit-layout rendering of written expressions mirrors
//! `uw_core::lower::declare::record_value_text` (same algorithm, replicated
//! here because the original is private): numbers via `record_milli`, text
//! quoted/escaped, paths dotted, tuples bracketed as written, records as
//! `{field value, …}` struct text. Fields whose written value the record
//! layer cannot encode surface through the per-record `error` instead of
//! being silently dropped.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value as Json};
use uw_atlas::schema::Schema;
use uw_atlas::{Atlas, Entry};
use uw_core::ast::{BinOp, Expr, Item, TextPart};
use uw_decomp::records::print_with_blocks;
use uw_patch::record::{parse_record_fields, printed_field, set_part};
use uw_record_patch::{patch_new_record, patch_record_entry, read_record_value};

use crate::dto::{
    TableApplyOut, TableBackupEntryOut, TableBackupsOut, TableChangeIn, TableFieldOut,
    TableFlagConstantOut, TableInfoOut, TableProjectRecordsOut, TableRecordOut, TableSavedFileOut,
    TableSchemaEnumOut, TableSchemaFieldOut, TableSchemaPartOut,
};
use crate::table_schemas::{load_embedded_record_schemas, load_embedded_schemas, table_for_kind};

/// FNV-1a 64-bit content hash (hex) used as the optimistic-concurrency token
/// the workshop sends back with save operations.
pub(crate) fn content_hash(text: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x1000_0000_01b3);
    }
    format!("{hash:016x}")
}

/// Sentinel expected-hash token meaning "this file must not exist".
pub(crate) const ABSENT_HASH: &str = "absent";

/// Resolves a `flags` enum group mask (integer or kit constant name) from
/// its JSON form.
fn enum_mask_value(mask: &Json, atlas: Option<&Atlas>) -> Option<u64> {
    if let Some(v) = mask.as_u64() {
        return Some(v);
    }
    if let Some(name) = mask.as_str() {
        return atlas
            .and_then(|a| a.constant(name))
            .and_then(|c| c.value.as_u64());
    }
    None
}

/// Kit constants selectable for one `flags:` `enums` group: integer values
/// inside `mask`, deduplicated by value. Numeric masks use the prefix as the
/// namespace; named masks (e.g. `itp_attachment_mask`) share the constant
/// namespace before the first underscore, so related named values such as
/// `itp_force_attach_*` stay selectable alongside the group's own constant.
fn collect_enum_options(
    atlas: Option<&Atlas>,
    mask: Option<u64>,
    mask_text: &str,
    prefix: &str,
) -> Vec<TableFlagConstantOut> {
    let (Some(atlas), Some(mask)) = (atlas, mask) else {
        return Vec::new();
    };
    let namespace = if mask_text.parse::<u64>().is_ok() {
        prefix.to_owned()
    } else if let Some(cut) = mask_text.find('_') {
        mask_text[..=cut].to_owned()
    } else {
        mask_text.to_owned()
    };
    let mut seen: BTreeMap<u64, ()> = BTreeMap::new();
    let mut out = Vec::new();
    for constant in &atlas.constants {
        let Some(value) = constant.value.as_u64() else {
            continue;
        };
        if value == 0 || (value & !mask) != 0 {
            continue;
        }
        if constant.name == mask_text || constant.name.ends_with("_mask") {
            continue;
        }
        if !constant.name.starts_with(&namespace) {
            continue;
        }
        if seen.insert(value, ()).is_some() {
            continue;
        }
        let Ok(signed) = i64::try_from(value) else {
            continue;
        };
        let single = value.is_power_of_two();
        out.push(TableFlagConstantOut {
            name: constant.name.clone(),
            value: Some(signed),
            bit: single.then(|| value.trailing_zeros()),
        });
    }
    out
}

/// Kit constants named by a `flags:` field's prefixes, deduplicated by value
/// exactly the way the record printer resolves single-bit names.
fn collect_flag_constants(atlas: Option<&Atlas>, prefixes: &[String]) -> Vec<TableFlagConstantOut> {
    let Some(atlas) = atlas else {
        return Vec::new();
    };
    let mut by_value: BTreeMap<u64, (String, i64, bool)> = BTreeMap::new();
    for constant in &atlas.constants {
        let matches = prefixes.iter().any(|prefix| {
            constant.name == *prefix
                || (prefix.ends_with('_') && constant.name.starts_with(prefix.as_str()))
        });
        if !matches {
            continue;
        }
        let Some(value) = constant.value.as_u64() else {
            // Non-integer constants cannot name a flag bit.
            continue;
        };
        let single = value == 0 || value.is_power_of_two();
        if !single {
            continue;
        }
        by_value
            .entry(value)
            .or_insert_with(|| (constant.name.clone(), value as i64, value != 0));
    }
    by_value
        .into_iter()
        .map(|(value, (name, signed, nonzero))| TableFlagConstantOut {
            name,
            value: Some(signed),
            bit: if nonzero {
                Some(value.trailing_zeros())
            } else {
                None
            },
        })
        .collect()
}

/// Collects `flags:<prefix>[,<prefix>…]` names from any schema type string,
/// including `flags:` nested inside `list:tuple:` (for example
/// `list:tuple:ref:troops,number_raw,flags:pmf_`) and `bits` parts.
fn collect_flag_prefixes_from_ty(ty: &str, out: &mut Vec<String>) {
    let mut rest = ty;
    while let Some(pos) = rest.find("flags:") {
        let after = &rest[pos + 6..];
        let end = after.find([')', ']']).unwrap_or(after.len());
        for prefix in after[..end].split(',') {
            let prefix = prefix.trim();
            if !prefix.is_empty()
                && prefix.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                && !out.iter().any(|known| known == prefix)
            {
                out.push(prefix.to_owned());
            }
        }
        if end >= after.len() {
            break;
        }
        rest = &after[end + 1..];
    }
}

/// Builds the schema descriptors (layout + defaults + flag constants) from
/// the embedded reader/original schemas and the atlas.
fn build_schema_infos(
    schemas: &[Schema],
    record_schemas: &[uw_atlas::RecordSchema],
    atlas: Option<&Atlas>,
) -> Vec<TableInfoOut> {
    schemas
        .iter()
        .map(|s| {
            let record_schema = record_schemas.iter().find(|r| r.table == s.table);
            TableInfoOut {
                table: s.table.clone(),
                kind: s.kind.clone(),
                id_prefix: s.id_prefix.clone(),
                list: s.list,
                fields: s
                    .fields
                    .iter()
                    .map(|f| {
                        let record_field = record_schema
                            .and_then(|r| r.fields.iter().find(|rf| rf.name == f.name));
                        let required = record_field.is_some_and(|rf| rf.is_required());
                        let default = record_field
                            .and_then(|rf| rf.default.clone())
                            .unwrap_or(Json::Null);
                        let mut flag_prefixes: Vec<String> = Vec::new();
                        collect_flag_prefixes_from_ty(&f.ty, &mut flag_prefixes);
                        for part in &f.parts {
                            if let Some(part_ty) = &part.ty {
                                collect_flag_prefixes_from_ty(part_ty, &mut flag_prefixes);
                            }
                        }
                        let flag_constants = collect_flag_constants(atlas, &flag_prefixes);
                        let enums = f
                            .enums
                            .iter()
                            .map(|group| {
                                let mask_json = serde_json::to_value(&group.mask)
                                    .unwrap_or(Json::Null);
                                let mask_text = mask_json
                                    .as_str()
                                    .map(str::to_owned)
                                    .unwrap_or_else(|| mask_json.to_string());
                                let mask_value = enum_mask_value(&mask_json, atlas);
                                TableSchemaEnumOut {
                                    mask: mask_value,
                                    options: collect_enum_options(
                                        atlas,
                                        mask_value,
                                        &mask_text,
                                        &group.prefix,
                                    ),
                                    mask_text,
                                    prefix: group.prefix.clone(),
                                }
                            })
                            .collect();
                        TableSchemaFieldOut {
                            name: f.name.clone(),
                            ty: f.ty.clone(),
                            optional: f.optional,
                            required,
                            source: f.source.clone(),
                            default,
                            none: f
                                .none
                                .as_ref()
                                .and_then(|v| serde_json::to_value(v).ok())
                                .unwrap_or(Json::Null),
                            zero: f.zero.clone(),
                            enums,
                            flag_constants,
                            parts: f
                                .parts
                                .iter()
                                .map(|p| TableSchemaPartOut {
                                    name: p.name.clone(),
                                    ty: p.ty.clone(),
                                    shift: p.shift,
                                    width: p.width,
                                })
                                .collect(),
                        }
                    })
                    .collect(),
            }
        })
        .collect()
}

const MAX_FILES: usize = 200;
const MAX_BYTES: usize = 8 * 1024 * 1024;
const MAX_RECORDS: usize = 4000;

/// True when `root` is a core UW project: an entry file (`uw.toml`'s `entry`,
/// else `main.uw`) that is not an old-syntax mod file (mirrors `uw_cli`'s
/// `is_core_project`).
fn is_core_project_folder(root: &Path) -> bool {
    match std::fs::read_to_string(root.join(uw_core::project::entry_file(root))) {
        Ok(text) => !text.lines().any(|line| line.trim_start().starts_with("mod ")),
        Err(_) => false,
    }
}

/// Locates an atlas for typed decode, mirroring `uw`'s own search
/// (`UW_ATLAS` → ancestors' `target/uw-staging/atlas.json` → UW_HOME /
/// `%LOCALAPPDATA%\uw\atlas.json`). `None` means degrade to written-only.
pub(crate) fn find_atlas(root: &Path) -> Option<PathBuf> {
    if let Ok(path) = std::env::var("UW_ATLAS") {
        if !path.is_empty() && Path::new(&path).is_file() {
            return Some(PathBuf::from(path));
        }
    }
    let staging = format!("target{}uw-staging{}atlas.json", std::path::MAIN_SEPARATOR, std::path::MAIN_SEPARATOR);
    for base in [root.to_path_buf(), crate::workspace_tools::staging_atlas_cwd()] {
        for ancestor in base.ancestors() {
            let candidate = ancestor.join(&staging);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    if let Ok(home) = std::env::var("UW_HOME") {
        if !home.is_empty() {
            let candidate = Path::new(&home).join("atlas.json");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        if !local.is_empty() {
            let candidate = Path::new(&local).join("uw").join("atlas.json");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

/// The project's files as (feature stem, shown path, text): the entry file first,
/// then every other `.uw` file of the project (at the root or under any
/// folders) sorted by shown path — the walk and skip rules `uw_cli`'s
/// `read_project` performs (without its stem-clash errors: an editor lists
/// what is on disk, clashes and all).
pub(crate) fn read_project_files(
    root: &Path,
    warnings: &mut Vec<String>,
    truncated: &mut bool,
) -> Vec<(String, String, String)> {
    let mut files: Vec<(String, String, String)> = Vec::new();
    let found = crate::project_scan::project_uw_files(root);
    // The entry file (`uw.toml`'s `entry`, else `main.uw`) comes first; the scan
    // below leaves it out.
    let entry = uw_core::project::entry_file(root);
    let main_path = root.join(&entry);
    let mut candidates: Vec<(String, String, PathBuf)> = Vec::new();
    if main_path.is_file() {
        candidates.push(("main".to_owned(), entry.replace('\\', "/"), main_path));
    }
    for (shown, path) in found {
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_owned();
        candidates.push((stem, shown, path));
    }
    let mut bytes = 0usize;
    for (stem, shown, path) in candidates {
        if files.len() >= MAX_FILES {
            *truncated = true;
            break;
        }
        // Bütçe okumanın kendisini sınırlar (büyüyen dosya EOF'a okunmaz).
        match crate::commands::read_bytes_capped(&path, MAX_BYTES - bytes) {
            Some(raw) => match String::from_utf8(raw) {
                Ok(text) => {
                    bytes += text.len();
                    files.push((stem, shown, text));
                }
                Err(e) => warnings.push(format!("{}: {e}", path.display())),
            },
            None => {
                *truncated = true;
                warnings.push(format!(
                    "{shown}: tarama üst sınırı (8 MB) doldu; kalan dosyalar atlandı."
                ));
                break;
            }
        }
    }
    files
}

/// One written field of a declaration: name, kit-layout text, and a literal
/// JSON decomposition of the written expression (best effort).
struct WrittenField {
    name: String,
    text: String,
    value: Json,
}

/// The atlas base entry a `like` ref / override target names: `name` or
/// `name#n` (1-based occurrence), matching by entry name or id.
fn find_base_entry<'a>(atlas: &'a Atlas, table: &str, reference: &str) -> Option<&'a Entry> {
    let (name, nth) = match reference.split_once('#') {
        Some((name, n)) => (name, n.parse::<usize>().ok().filter(|n| *n >= 1).unwrap_or(1)),
        None => (reference, 1),
    };
    let table = atlas.tables.get(table)?;
    let mut seen = 0usize;
    for entry in &table.entries {
        let matches = entry.name.as_deref() == Some(name) || entry.id.as_deref() == Some(name);
        if matches {
            seen += 1;
            if seen == nth {
                return Some(entry);
            }
        }
    }
    None
}

/// DTO records for a decompile-output folder (`rawops.json` + `records/*.uw`
/// via `uw_studio::storage::load_folder`): positional doc values zipped over
/// the schema fields, kit texts from the record chunks when present. Every
/// field reads as written (the chunk is the full record); mode is
/// "decompile" so the panel can lock editing. `atlas_found` reports true:
/// values arrive typed, no atlas decode is needed.
fn decompile_records_out(
    root: &Path,
    loaded: &uw_studio::storage::LoadedMod,
    schemas: &[Schema],
    schema_infos: Vec<TableInfoOut>,
    only_table: Option<&str>,
) -> TableProjectRecordsOut {
    // Kayıt dosyası yolu kök göreli: kök mod klasörü ise `uw/records/…`,
    // kök `uw/` klasörünün kendisiyse `records/…`.
    let rel_prefix = loaded
        .uw_dir
        .strip_prefix(root)
        .map(|rel| {
            rel.components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/")
        })
        .unwrap_or_default();
    let mut tables: BTreeMap<String, Vec<TableRecordOut>> = BTreeMap::new();
    let mut truncated = false;
    for (table, records) in &loaded.doc.records {
        if let Some(only) = only_table {
            if only != table {
                continue;
            }
        }
        // Per-table cap: a global cap starved alphabetically-late tables
        // (parties/troops behind dialogs), which read back as "0 parti".
        let mut count = 0usize;
        let schema = schemas.iter().find(|s| s.table == *table);
        for record in records {
            if count >= MAX_RECORDS {
                truncated = true;
                break;
            }
            count += 1;
            let chunk_texts: BTreeMap<String, String> = loaded
                .record_texts
                .get(&record.id)
                .map(|chunk| {
                    chunk
                        .lines()
                        .filter_map(|line| {
                            printed_field(line)
                                .map(|name| (name.to_owned(), printed_value_text(line, name).to_owned()))
                        })
                        .collect()
                })
                .unwrap_or_default();
            let values = positional_values(&record.value);
            let mut fields: Vec<TableFieldOut> = Vec::new();
            if let Some(schema) = schema {
                for (i, schema_field) in schema.fields.iter().enumerate() {
                    fields.push(TableFieldOut {
                        name: schema_field.name.clone(),
                        ty: schema_field.ty.clone(),
                        written: true,
                        value: values.get(i).cloned().unwrap_or(Json::Null),
                        text: chunk_texts
                            .get(&schema_field.name)
                            .cloned()
                            .unwrap_or_default(),
                    });
                }
                for (i, value) in values.iter().enumerate().skip(schema.fields.len()) {
                    fields.push(TableFieldOut {
                        name: format!("field_{}", i + 1),
                        ty: "raw".to_owned(),
                        written: true,
                        value: value.clone(),
                        text: String::new(),
                    });
                }
            } else {
                for (i, value) in values.iter().enumerate() {
                    fields.push(TableFieldOut {
                        name: format!("field_{}", i + 1),
                        ty: "raw".to_owned(),
                        written: true,
                        value: value.clone(),
                        text: String::new(),
                    });
                }
            }
            let bare_id = match schema {
                Some(schema) if !schema.id_prefix.is_empty() => record
                    .id
                    .strip_prefix(&schema.id_prefix)
                    .unwrap_or(&record.id)
                    .to_owned(),
                _ => record.id.clone(),
            };
            tables.entry(table.clone()).or_default().push(TableRecordOut {
                kind: schema.map(|s| s.kind.clone()).unwrap_or_else(|| table.clone()),
                id: bare_id,
                mode: "decompile".to_owned(),
                like: None,
                file: if rel_prefix.is_empty() {
                    format!("records/{table}.uw")
                } else {
                    format!("{rel_prefix}/records/{table}.uw")
                },
                line: 0,
                error: None,
                fields,
            });
        }
    }
    TableProjectRecordsOut {
        tables,
        schemas: schema_infos,
        warnings: Vec::new(),
        atlas_found: true,
        truncated,
        core_project: false,
        file_hashes: BTreeMap::new(),
    }
}

/// Positional record values of a decoded record JSON, unwrapping the
/// `{"list": [...]}` list-table wrapper (`read_record_value` output shape).
fn positional_values(value: &Json) -> Vec<Json> {
    match value {
        Json::Object(map) => match map.get("list") {
            Some(Json::Array(items)) => items.clone(),
            _ => vec![value.clone()],
        },
        Json::Array(items) => items.clone(),
        other => vec![other.clone()],
    }
}

/// The printed value part of a `  <field> <value>` line (after the name).
fn printed_value_text<'a>(line: &'a str, field: &str) -> &'a str {
    line.trim_start()
        .strip_prefix(field)
        .map(str::trim_start)
        .unwrap_or("")
}

/// Effective typed values for one record: decode the substituted printed
/// base (when there is one) and validate through the record layer. Returns
/// the per-schema-field effective values, an optional error note, and the
/// final substituted printed lines (the panel's inherited texts).
#[allow(clippy::too_many_arguments)]
fn decode_and_validate(
    atlas: &Atlas,
    schemas: &[Schema],
    schema: &Schema,
    kind: &str,
    mode: &str,
    record_id: &str,
    like: Option<&str>,
    written: &[WrittenField],
    origin: &str,
) -> (BTreeMap<String, Json>, Option<String>, Option<Vec<String>>) {
    let mut error: Option<String> = None;
    let mut effective: BTreeMap<String, Json> = BTreeMap::new();

    let base_reference: Option<String> = match mode {
        "override" => Some(record_id.to_owned()),
        _ => like.map(str::to_owned),
    };

    let mut final_lines: Option<Vec<String>> = None;
    if let Some(reference) = &base_reference {
        match find_base_entry(atlas, &schema.table, reference) {
            Some(base) => {
                let printed = print_with_blocks(atlas, schema, base, &[], &mut |_| String::new());
                let mut lines: Vec<String> = printed.lines().map(str::to_owned).collect();
                // Substitute written fields: whole-field line first, then a
                // packed `bits` part, mirroring `apply_record_fields`.
                for field in written {
                    apply_written_line(&mut lines, schema, &field.name, &field.text);
                }
                match read_record_value(atlas, kind, schema, &format!("{}\n", lines.join("\n"))) {
                    Ok(value) => {
                        for (field, decoded) in schema.fields.iter().zip(positional_values(&value)) {
                            effective.insert(field.name.clone(), decoded);
                        }
                    }
                    Err(message) => {
                        error = Some(format!("tipli okuma başarısız: {message}"));
                    }
                }
                final_lines = Some(lines);
            }
            None => {
                error = Some(format!("taban kayıt bulunamadı: {reference}"));
            }
        }
    }

    // Validation through the record layer (its own base printing) — the same
    // verdict `uw build` would produce for this declaration.
    // The record layer takes the id from the header, never a field line
    // (`apply_record_fields` refuses an `id` field with E0208) — the printed
    // base carries one, so validation bodies drop it.
    let body = match &final_lines {
        Some(lines) if lines.len() >= 2 => lines[1..lines.len() - 1]
            .iter()
            .filter(|l| printed_field(l) != Some("id"))
            .cloned()
            .collect::<Vec<_>>()
            .join("\n"),
        _ => written
            .iter()
            .map(|f| format!("  {} {}", f.name, f.text))
            .collect::<Vec<_>>()
            .join("\n"),
    };
    let verdict = if mode == "override" {
        patch_record_entry(atlas, schemas, &schema.table, record_id, kind, &body, origin)
            .err()
    } else {
        patch_new_record(
            atlas,
            schemas,
            &schema.table,
            like.unwrap_or("none"),
            kind,
            record_id,
            &body,
            origin,
        )
        .err()
    };
    if let Some(message) = verdict {
        if error.is_none() {
            error = Some(message);
        }
    }

    (effective, error, final_lines)
}

/// Substitutes one written field into printed record lines: whole-field
/// replacement, else a packed part via `set_part`, else a new line before
/// the closing brace (validation will name the unknown field).
fn apply_written_line(lines: &mut Vec<String>, schema: &Schema, name: &str, text: &str) {
    if schema.fields.iter().any(|f| f.name == name) {
        if let Some(line) = lines.iter_mut().find(|l| printed_field(l) == Some(name)) {
            *line = format!("  {name} {text}");
            return;
        }
    }
    for pack in schema.fields.iter().filter(|f| f.ty == "bits") {
        if pack.parts.iter().any(|p| p.name == name) {
            if let Some(idx) = lines.iter().position(|l| printed_field(l) == Some(pack.name.as_str())) {
                if let Some(updated) = set_part(&lines[idx].clone(), name, text) {
                    lines[idx] = updated;
                    return;
                }
            }
        }
    }
    let insert_at = lines.len().saturating_sub(1).max(1);
    lines.insert(insert_at, format!("  {name} {text}"));
}

/// Builds the DTO field list for one record: every schema field in order
/// (written flag + effective/written value + kit text), then written fields
/// the schema does not know.
fn build_fields(
    schema: Option<&Schema>,
    written: &[WrittenField],
    effective: &BTreeMap<String, Json>,
    final_texts: &BTreeMap<String, String>,
) -> Vec<TableFieldOut> {
    let written_map: BTreeMap<&str, &WrittenField> =
        written.iter().map(|f| (f.name.as_str(), f)).collect();
    let mut out: Vec<TableFieldOut> = Vec::new();
    if let Some(schema) = schema {
        for field in &schema.fields {
            let whole = written_map.get(field.name.as_str());
            let part_written = field.ty == "bits"
                && field.parts.iter().any(|p| written_map.contains_key(p.name.as_str()));
            let is_written = whole.is_some() || part_written;
            // Bits written only through parts (no whole struct, no atlas
            // base to print): synthesize the struct text from the written
            // parts in schema order so the panel still shows what was set.
            let synthesized = if whole.is_none() && part_written {
                let pairs: Vec<String> = field
                    .parts
                    .iter()
                    .filter_map(|p| written_map.get(p.name.as_str()))
                    .map(|w| format!("{} {}", w.name, w.text))
                    .collect();
                Some(format!("{{{}}}", pairs.join(", ")))
            } else {
                None
            };
            let value = if let Some(decoded) = effective.get(&field.name) {
                decoded.clone()
            } else if let Some(w) = whole {
                w.value.clone()
            } else if let Some(text) = final_texts.get(&field.name) {
                Json::String(text.clone())
            } else if let Some(text) = &synthesized {
                Json::String(text.clone())
            } else {
                Json::Null
            };
            let text = if let Some(w) = whole {
                w.text.clone()
            } else if let Some(text) = final_texts.get(&field.name) {
                text.clone()
            } else {
                synthesized.unwrap_or_default()
            };
            out.push(TableFieldOut {
                name: field.name.clone(),
                ty: field.ty.clone(),
                written: is_written,
                value,
                text,
            });
        }
        for w in written {
            if !schema.fields.iter().any(|f| f.name == w.name)
                && !schema
                    .fields
                    .iter()
                    .flat_map(|f| f.parts.iter())
                    .any(|p| p.name == w.name)
            {
                out.push(TableFieldOut {
                    name: w.name.clone(),
                    ty: "raw".to_owned(),
                    written: true,
                    value: w.value.clone(),
                    text: w.text.clone(),
                });
            }
        }
    } else {
        for w in written {
            out.push(TableFieldOut {
                name: w.name.clone(),
                ty: "raw".to_owned(),
                written: true,
                value: w.value.clone(),
                text: w.text.clone(),
            });
        }
    }
    out
}

/// Native-base parties from the atlas for the Map Editor base layer.
/// Atlas party values are positional kit tuples — field order per the
/// layout comment in the kit's `module_parties.py` (2: name, 10: initial
/// coordinates), NOT the UW-facing schema order, so positions come from
/// there. Kind is read off the bare id prefix (`town_`/`castle_`/`village_`),
/// which is how the kit names them. Entries whose coordinate slot is not
/// a 2-number tuple are skipped (counted), never guessed.
pub(crate) fn native_parties_inner(root: &Path) -> Result<crate::dto::NativePartiesOut, String> {
    use crate::dto::{NativePartiesOut, NativePartyOut};
    if !root.is_dir() {
        return Err(format!("{} bir klasör değil", root.display()));
    }
    let atlas_path = find_atlas(root).ok_or_else(|| {
        "Atlas bulunamadı — Native taban partileri için atlas gerekli \
         (`uw setup` çalıştırın ya da UW_ATLAS işaretleyin)."
            .to_owned()
    })?;
    let atlas = Atlas::from_path(&atlas_path)
        .map_err(|e| format!("Atlas okunamadı ({}): {e}", atlas_path.display()))?;
    let table = atlas
        .tables
        .get("parties")
        .ok_or_else(|| "Atlas içinde parties tablosu yok".to_owned())?;
    let mut parties = Vec::with_capacity(table.entries.len());
    let mut skipped = 0usize;
    for entry in &table.entries {
        let v = &entry.value;
        let coords = v.get(9).and_then(|c| c.as_array()).and_then(|arr| {
            if arr.len() == 2 {
                Some((arr[0].as_f64()?, arr[1].as_f64()?))
            } else {
                None
            }
        });
        let Some((x, y)) = coords else {
            skipped += 1;
            continue;
        };
        let Some(bare) = entry.name.clone() else {
            skipped += 1;
            continue;
        };
        let name = v
            .get(1)
            .and_then(|n| n.as_str())
            .map(|s| s.to_owned())
            .unwrap_or_else(|| bare.clone());
        let kind = ["town", "castle", "village"]
            .iter()
            .find(|p| bare.starts_with(&format!("{p}_")))
            .map(|p| (*p).to_owned())
            .unwrap_or_else(|| "party".to_owned());
        // `pf_disabled = 256` (`header_parties.py:14`, bit 8 of field 3 `party_flags`),
        // plus `{!}` internal engine display prefix used by placeholders (`temp_party`,
        // `camp_bandits`, `routed_enemies`, `spawn_points_end`, `reserved_*`, etc.).
        let flags_raw = v.get(2).and_then(|f| f.as_u64()).unwrap_or(0);
        let system = name.starts_with("{!}") || (flags_raw & 256) != 0;
        parties.push(NativePartyOut {
            id: bare,
            name,
            kind,
            x,
            y,
            system,
        });
    }
    Ok(NativePartiesOut { parties, skipped })
}

/// Reads all record declarations of the project at `root` (optionally only
/// one table) with schema-typed fields. See the module docs for the decode
/// strategy and the atlas-less degrade mode.
pub(crate) fn table_project_records_inner(
    root: &Path,
    only_table: Option<&str>,
) -> Result<TableProjectRecordsOut, String> {
    if !root.is_dir() {
        return Err(format!("{} bir klasör değil", root.display()));
    }
    let schemas = load_embedded_schemas()?;
    let mut warnings: Vec<String> = Vec::new();
    let mut truncated = false;

    let atlas_path = find_atlas(root);
    let atlas: Option<Atlas> = match &atlas_path {
        Some(path) => match Atlas::from_path(path) {
            Ok(atlas) => Some(atlas),
            Err(e) => {
                warnings.push(format!(
                    "Atlas okunamadı ({}): {e} — kalıtım değerleri gösterilemiyor.",
                    path.display()
                ));
                None
            }
        },
        None => {
            warnings.push(
                "Atlas bulunamadı — kalıtım (like tabanı) değerleri gösterilemiyor; \
                 `uw setup` çalıştırın ya da UW_ATLAS ortam değişkenini işaretleyin."
                    .to_owned(),
            );
            None
        }
    };

    let record_schemas = load_embedded_record_schemas()?;
    let schema_infos: Vec<TableInfoOut> =
        build_schema_infos(&schemas, &record_schemas, atlas.as_ref());

    // Decompile-output folders (no core main.uw): records live in
    // `rawops.json` + `records/*.uw`. List them read-only through the same
    // DTO (mode "decompile") so the Table Editor / Character Studio work
    // there too; saving stays refused (see the save path guard).
    let core_project = is_core_project_folder(root);
    if !core_project {
        // Old-syntax ("shape-B") projects: `mod <name>` main.uw, records in
        // the project's `.uw` files. The core parser still reads most record forms
        // there, so they list below through the normal path; say so plainly
        // instead of letting the folder read as empty/broken. (Full old-
        // grammar support is compiler-lane work; this is the editor's
        // honest subset.)
        let old_syntax = std::fs::read_to_string(root.join("main.uw"))
            .map(|text| text.lines().any(|l| l.trim_start().starts_with("mod ")))
            .unwrap_or(false);
        if old_syntax {
            warnings.push(
                "Bu klasör eski sözdizimi (shape-B) proje görünüyor (main.uw `mod` satırı). \
                 Çekirdek ayrıştırıcının okuduğu kayıtlar listeleniyor; okuyamadığı \
                 eski biçimler atlanır (uyarıları yukarıda). Tam eski-sözdizimi \
                 desteği bu panelin kapsamında değil."
                    .to_owned(),
            );
        }
    }
    if !core_project {
        if let Ok(loaded) = uw_studio::storage::load_folder(root) {
            if !loaded.doc.records.is_empty() {
                let mut out =
                    decompile_records_out(root, &loaded, &schemas, schema_infos, only_table);
                out.warnings = warnings;
                out.warnings.push(
                    "Decompile çıktısı okunuyor (salt görüntüleme) — düzenleme için \
                     main.uw olan bir UW projesi açın."
                        .to_owned(),
                );
                return Ok(out);
            }
        }
    }

    let files = read_project_files(root, &mut warnings, &mut truncated);
    let mut file_hashes: BTreeMap<String, String> = BTreeMap::new();
    for (_stem, shown, text) in &files {
        file_hashes.insert(shown.clone(), content_hash(text));
    }
    let mut tables: BTreeMap<String, Vec<TableRecordOut>> = BTreeMap::new();
    let mut per_table_count: BTreeMap<String, usize> = BTreeMap::new();

    for (stem, shown, text) in &files {
        let parsed = match uw_core::parse(stem, shown, text) {
            Ok(file) => file,
            Err(errors) => {
                if let Some(first) = errors.first() {
                    warnings.push(format!("{shown}:{}: {}", first.line, first.message));
                }
                continue;
            }
        };
        for item in &parsed.items {
            let (mode, kind, record_id, like, written, line) = match item {
                Item::NewRecord {
                    kind,
                    id,
                    like,
                    body,
                    span,
                    ..
                } => {
                    let written = body
                        .iter()
                        .map(|(name, expr)| WrittenField {
                            name: name.text.clone(),
                            text: record_value_text(text, expr),
                            value: literal_value(text, expr),
                        })
                        .collect::<Vec<_>>();
                    let like = if like.text == "none" {
                        None
                    } else {
                        Some(like.text.clone())
                    };
                    ("new", kind.text.clone(), id.text.clone(), like, written, span.line)
                }
                Item::Override {
                    target,
                    index,
                    record: Some(body_text),
                    span,
                    ..
                } => {
                    if index.is_some() || target.parts.len() < 2 {
                        continue;
                    }
                    let written = match parse_record_fields(body_text) {
                        Ok(fields) => fields
                            .into_iter()
                            .map(|(name, value_text, _, _)| {
                                let trimmed = value_text.trim().to_owned();
                                WrittenField {
                                    name,
                                    value: Json::String(trimmed.clone()),
                                    text: trimmed,
                                }
                            })
                            .collect::<Vec<_>>(),
                        Err(message) => {
                            warnings.push(format!(
                                "{shown}:{}: override gövdesi ayrıştırılamadı: {message}",
                                span.line
                            ));
                            Vec::new()
                        }
                    };
                    (
                        "override",
                        target.parts[0].text.clone(),
                        target.parts[1].text.clone(),
                        None,
                        written,
                        span.line,
                    )
                }
                _ => continue,
            };

            let schema = table_for_kind(&schemas, &kind);
            let table_name = schema.map(|s| s.table.clone()).unwrap_or_else(|| kind.clone());
            if let Some(only) = only_table {
                if only != table_name {
                    continue;
                }
            }
            let table_count = per_table_count.entry(table_name.clone()).or_insert(0);
            if *table_count >= MAX_RECORDS {
                truncated = true;
                continue;
            }
            *table_count += 1;

            let origin = format!("{shown}:{line}");
            let (effective, error, final_texts) = match (&atlas, schema) {
                (Some(atlas), Some(schema)) => {
                    let (effective, error, final_lines) = decode_and_validate(
                        atlas,
                        &schemas,
                        schema,
                        &kind,
                        mode,
                        &record_id,
                        like.as_deref(),
                        &written,
                        &origin,
                    );
                    let mut final_texts = BTreeMap::new();
                    if let Some(lines) = &final_lines {
                        for line in lines {
                            if let Some(name) = printed_field(line) {
                                final_texts
                                    .insert(name.to_owned(), printed_value_text(line, name).to_owned());
                            }
                        }
                    }
                    (effective, error, final_texts)
                }
                _ => (BTreeMap::new(), None, BTreeMap::new()),
            };

            let fields = build_fields(schema, &written, &effective, &final_texts);
            tables.entry(table_name).or_default().push(TableRecordOut {
                kind,
                id: record_id,
                mode: mode.to_owned(),
                like,
                file: shown.clone(),
                line: u64::from(line),
                error,
                fields,
            });
        }
    }
    if truncated {
        warnings.push(format!(
            "Kayıt taraması üst sınıra ulaştı (tablo başına {MAX_RECORDS} kayıt / {MAX_FILES} dosya / 8 MB)."
        ));
    }

    Ok(TableProjectRecordsOut {
        tables,
        schemas: schema_infos,
        atlas_found: atlas.is_some(),
        warnings,
        truncated,
        core_project,
        file_hashes,
    })
}

/// Decodes one atlas base entry into schema-typed fields (same printed-base +
/// typed-read strategy as project record decoding, with no written fields).
fn decode_base_fields(
    atlas: &Atlas,
    schema: &Schema,
    entry: &Entry,
) -> (Vec<TableFieldOut>, Option<String>) {
    let printed = print_with_blocks(atlas, schema, entry, &[], &mut |_| String::new());
    let lines: Vec<String> = printed.lines().map(str::to_owned).collect();
    let mut final_texts: BTreeMap<String, String> = BTreeMap::new();
    for line in &lines {
        if let Some(name) = printed_field(line) {
            final_texts.insert(name.to_owned(), printed_value_text(line, name).to_owned());
        }
    }
    let mut effective: BTreeMap<String, Json> = BTreeMap::new();
    let mut error: Option<String> = None;
    match read_record_value(
        atlas,
        &schema.kind,
        schema,
        &format!("{}\n", lines.join("\n")),
    ) {
        Ok(value) => {
            for (field, decoded) in schema.fields.iter().zip(positional_values(&value)) {
                effective.insert(field.name.clone(), decoded);
            }
        }
        Err(message) => error = Some(format!("tipli okuma başarısız: {message}")),
    }
    (build_fields(Some(schema), &[], &effective, &final_texts), error)
}

/// Reads one Native atlas record as schema-typed fields (for `+ Yeni` like
/// bases, override drafts and inherited displays of written fields).
pub(crate) fn table_base_record_inner(
    root: &Path,
    table: &str,
    reference: &str,
) -> Result<TableRecordOut, String> {
    if !root.is_dir() {
        return Err(format!("{} bir klasör değil", root.display()));
    }
    let atlas_path = find_atlas(root).ok_or_else(|| {
        "Atlas bulunamadı - taban kayıt için atlas gerekli (uw setup çalıştırın ya da UW_ATLAS ayarlayın)."
            .to_owned()
    })?;
    let atlas = Atlas::from_path(&atlas_path)
        .map_err(|e| format!("atlas okunamadı ({}): {e}", atlas_path.display()))?;
    let schemas = load_embedded_schemas()?;
    let schema = schemas
        .iter()
        .find(|s| s.table == table)
        .ok_or_else(|| format!("`{table}` bilinen bir kayıt tablosu değil"))?;
    let entry = find_base_entry(&atlas, &schema.table, reference)
        .ok_or_else(|| {
            format!(
                "atlas'ta `{}` tablosunda `{reference}` kaydı yok",
                schema.table
            )
        })?;
    let (fields, error) = decode_base_fields(&atlas, schema, entry);
    let id = entry
        .name
        .clone()
        .or_else(|| entry.id.clone())
        .unwrap_or_else(|| reference.to_owned());
    Ok(TableRecordOut {
        kind: schema.kind.clone(),
        id,
        mode: "native".to_owned(),
        like: None,
        file: "atlas".to_owned(),
        line: 0,
        error,
        fields,
    })
}

/// Decodes every entry of one atlas table (used by the item palette and
/// filter chips, where Native items need their decoded type/stats too).
pub(crate) fn table_atlas_records_inner(
    root: &Path,
    table: &str,
) -> Result<Vec<TableRecordOut>, String> {
    if !root.is_dir() {
        return Err(format!("{} bir klasör değil", root.display()));
    }
    let atlas_path = find_atlas(root).ok_or_else(|| {
        "Atlas bulunamadı - Native kayıt listesi için atlas gerekli.".to_owned()
    })?;
    let atlas = Atlas::from_path(&atlas_path)
        .map_err(|e| format!("atlas okunamadı ({}): {e}", atlas_path.display()))?;
    let schemas = load_embedded_schemas()?;
    let schema = schemas
        .iter()
        .find(|s| s.table == table)
        .ok_or_else(|| format!("`{table}` bilinen bir kayıt tablosu değil"))?;
    let Some(atlas_table) = atlas.tables.get(&schema.table) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::with_capacity(atlas_table.entries.len());
    for entry in &atlas_table.entries {
        let (fields, error) = decode_base_fields(&atlas, schema, entry);
        let id = entry
            .name
            .clone()
            .or_else(|| entry.id.clone())
            .unwrap_or_else(|| entry.index.to_string());
        out.push(TableRecordOut {
            kind: schema.kind.clone(),
            id,
            mode: "native".to_owned(),
            like: None,
            file: "atlas".to_owned(),
            line: entry.index as u64,
            error,
            fields,
        });
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Writing edited fields back (Table Editor save path).
//
// The candidate file is produced by splicing only the edited value byte
// ranges (parser spans), never by regenerating the declaration — comments,
// handlers, and the file's own spelling survive. The candidate is then
// re-parsed and validated through the record layer (`patch_new_record` /
// `patch_record_entry`, exactly what the compiler runs); any refusal —
// unknown declaration, ambiguous field, unparseable candidate, validation
// error, missing atlas — leaves the file untouched.
// ---------------------------------------------------------------------------

use crate::dto::TableSaveFieldIn;

/// A byte-range replacement in the source file.
struct Splice {
    start: usize,
    end: usize,
    seq: usize,
    text: String,
}

fn apply_splices(source: &str, mut splices: Vec<Splice>) -> Result<String, String> {
    splices.sort_by(|a, b| b.start.cmp(&a.start).then(b.seq.cmp(&a.seq)));
    for pair in splices.windows(2) {
        if pair[0].start < pair[1].end {
            return Err("düzenlemeler çakışıyor; hiçbir değişiklik yazılmadı".to_owned());
        }
    }
    let mut out = source.to_owned();
    for splice in &splices {
        if splice.start > splice.end || splice.end > out.len() {
            return Err("düzenleme aralığı dosya dışına taşıyor; hiçbir değişiklik yazılmadı".to_owned());
        }
        out.replace_range(splice.start..splice.end, &splice.text);
    }
    Ok(out)
}

/// All declarations in `file` matching (mode, kind, id).
fn find_declarations<'a>(file: &'a uw_core::ast::File, mode: &str, kind: &str, id: &str) -> Vec<&'a Item> {
    file.items
        .iter()
        .filter(|item| match item {
            Item::NewRecord { kind: k, id: i, .. } => {
                mode == "new" && k.text == kind && i.text == id
            }
            Item::Override {
                target,
                index,
                record: Some(_),
                ..
            } => {
                mode == "override"
                    && index.is_none()
                    && target.parts.len() >= 2
                    && target.parts[0].text == kind
                    && target.parts[1].text == id
            }
            _ => false,
        })
        .collect()
}

/// Whether a field write uses `=` in the source between the name and value.
fn writes_with_equals(source: &str, name_end: usize, value_start: usize) -> bool {
    source
        .get(name_end..value_start)
        .map(|between| between.contains('='))
        .unwrap_or(false)
}

fn byte_before(source: &str, pos: usize) -> Option<u8> {
    source.as_bytes()[..pos.min(source.len())]
        .iter()
        .rev()
        .find(|b| !b.is_ascii_whitespace())
        .copied()
}

/// Edits one packed part inside a `{part value, …}` struct text (same
/// semantics as `uw_patch::record::set_part`); `None` when the text is not
/// a plain struct of `name value` pairs.
fn edit_part_in_struct_text(struct_text: &str, part: &str, text: &str) -> Option<String> {
    let inner = struct_text.trim().strip_prefix('{')?.strip_suffix('}')?;
    let mut pairs: Vec<(String, String)> = Vec::new();
    for item in inner.split(',').map(str::trim).filter(|item| !item.is_empty()) {
        let (part_name, part_value) = item.split_once(' ')?;
        pairs.push((part_name.to_owned(), part_value.trim().to_owned()));
    }
    match pairs.iter_mut().find(|(n, _)| n == part) {
        Some((_, value)) => *value = text.to_owned(),
        None => pairs.push((part.to_owned(), text.to_owned())),
    }
    let pairs: Vec<String> = pairs.iter().map(|(n, v)| format!("{n} {v}")).collect();
    Some(format!("{{{}}}", pairs.join(", ")))
}

/// Saves edited field values of one declaration. Returns the saved file's
/// absolute path. See the section docs above for the refusal rules.
/// Re-parses a candidate file and runs the record layer's own validation
/// (`patch_new_record` / `patch_record_entry`) on the edited declaration.
#[allow(clippy::too_many_arguments)]
fn validate_candidate_declaration(
    atlas: &Atlas,
    schemas: &[Schema],
    schema: &Schema,
    file: &str,
    stem: &str,
    candidate: &str,
    mode: &str,
    kind: &str,
    record_id: &str,
) -> Result<(), String> {
    // Re-parse the candidate, then run the record layer's own validation.
    let reparsed = uw_core::parse(&stem, file, candidate).map_err(|errors| match errors.first() {
        Some(first) => format!("aday metin ayrıştırılamadı: {first}", first = first.message),
        None => "aday metin ayrıştırılamadı".to_owned(),
    })?;
    let candidate_decls = find_declarations(&reparsed, mode, kind, record_id);
    let candidate_decl = match candidate_decls.as_slice() {
        [only] => *only,
        _ => return Err("aday metinde bildirim tek bulunamadı; yazma iptal".to_owned()),
    };
    let origin = format!("{file}:{}", decl_span_line(candidate_decl));
    let verdict = match candidate_decl {
        Item::NewRecord {
            kind: decl_kind,
            id: decl_id,
            like,
            body,
            ..
        } => {
            let mut body_text = String::new();
            for (name, expr) in body {
                body_text.push_str("\n  ");
                body_text.push_str(&name.text);
                body_text.push(' ');
                body_text.push_str(&record_value_text(candidate, expr));
            }
            if !body.is_empty() {
                body_text.push('\n');
            }
            patch_new_record(
                &atlas,
                &schemas,
                &schema.table,
                &like.text,
                &decl_kind.text,
                &decl_id.text,
                &body_text,
                &origin,
            )
            .err()
        }
        Item::Override {
            record: Some(candidate_body),
            ..
        } => {
            let fields = parse_record_fields(candidate_body)?;
            let body_text = fields
                .iter()
                .map(|(name, value, _, _)| format!("  {name} {value}"))
                .collect::<Vec<_>>()
                .join("\n");
            patch_record_entry(
                &atlas,
                &schemas,
                &schema.table,
                record_id,
                kind,
                &body_text,
                &origin,
            )
            .err()
        }
        _ => Some("aday bildirim tanınmadı".to_owned()),
    };
    if let Some(message) = verdict {
        return Err(format!("kayıt katmanı reddetti: {message}"));
    }

    // TOCTOU guard: if the file changed since the splices were computed,
    // writing `candidate` would silently drop those changes. Re-read and
    // compare against the exact source the spans came from.
    Ok(())
}

/// Computes the edited candidate text of one declaration (splices only the
/// edited value byte ranges, keeps comments and spelling) and validates it.
#[allow(clippy::too_many_arguments)]
fn edit_candidate(
    source: &str,
    file: &str,
    stem: &str,
    schema: &Schema,
    atlas: &Atlas,
    schemas: &[Schema],
    mode: &str,
    kind: &str,
    record_id: &str,
    edits: &[TableSaveFieldIn],
) -> Result<String, String> {
    let parsed = uw_core::parse(&stem, file, &source)
        .map_err(|errors| match errors.first() {
            Some(first) => format!("{file}:{}: {}", first.line, first.message),
            None => format!("{file}: ayrıştırılamadı"),
        })?;
    let declarations = find_declarations(&parsed, mode, kind, record_id);
    let decl = match declarations.as_slice() {
        [only] => *only,
        [] => return Err(format!("{file} içinde {mode} {kind} {record_id} bildirimi yok")),
        _ => {
            return Err(format!(
                "{file} içinde {mode} {kind} {record_id} birden çok kez bildirilmiş; hangisi belirsiz"
            ))
        }
    };

    let mut splices: Vec<Splice> = Vec::new();
    let mut seq = 0usize;
    let mut push_splice = |start: usize, end: usize, text: String, splices: &mut Vec<Splice>| {
        splices.push(Splice {
            start,
            end,
            seq,
            text,
        });
        seq += 1;
    };

    match decl {
        Item::NewRecord { body, span, .. } => {
            let decl_eq = body
                .first()
                .map(|(name, expr)| writes_with_equals(&source, name.span.end, expr.span().start))
                .unwrap_or(false);
            let sep = if decl_eq { " = " } else { " " };
            // Absent-pack edits group into ONE inserted struct field;
            // per-edit inserts would declare the same field twice.
            let mut absent_groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
            for (i, edit) in edits.iter().enumerate() {
                if body.iter().any(|(name, _)| name.text == edit.name) {
                    continue;
                }
                if let Some(pack) = schema.fields.iter().find(|f| {
                    f.ty == "bits" && f.parts.iter().any(|p| p.name == edit.name)
                }) {
                    if !body.iter().any(|(name, _)| name.text == pack.name) {
                        absent_groups.entry(pack.name.clone()).or_default().push(i);
                    }
                }
            }
            for (edit_index, edit) in edits.iter().enumerate() {
                let whole: Vec<&(uw_core::ast::Ident, Expr)> =
                    body.iter().filter(|(name, _)| name.text == edit.name).collect();
                if whole.len() > 1 {
                    return Err(format!("`{}` alanı birden çok kez yazılmış", edit.name));
                }
                if let Some((_, expr)) = whole.first() {
                    let span = expr.span();
                    push_splice(span.start, span.end, edit.text.clone(), &mut splices);
                    continue;
                }
                // Packed `bits` part: inside the whole struct when written,
                // else a new whole-field line carrying just this part.
                let pack = schema
                    .fields
                    .iter()
                    .find(|f| f.ty == "bits" && f.parts.iter().any(|p| p.name == edit.name));
                if let Some(pack) = pack {
                    let pack_body: Vec<&(uw_core::ast::Ident, Expr)> =
                        body.iter().filter(|(name, _)| name.text == pack.name).collect();
                    match pack_body.as_slice() {
                        [(_, Expr::Record { fields, span: record_span })] => {
                            let inner: Vec<&(uw_core::ast::Ident, Expr)> = fields
                                .iter()
                                .filter(|(name, _)| name.text == edit.name)
                                .collect();
                            if inner.len() > 1 {
                                return Err(format!("`{}` parçası birden çok kez yazılmış", edit.name));
                            }
                            if let Some((_, inner_expr)) = inner.first() {
                                let ispan = inner_expr.span();
                                push_splice(ispan.start, ispan.end, edit.text.clone(), &mut splices);
                            } else {
                                let inner_eq = fields
                                    .first()
                                    .map(|(n, e)| writes_with_equals(&source, n.span.end, e.span().start))
                                    .unwrap_or(false);
                                let isep = if inner_eq { " = " } else { " " };
                                let close = record_span.end - 1;
                                if source.as_bytes().get(close) != Some(&b'}') {
                                    return Err("struct kapanışı bulunamadı; yazma iptal".to_owned());
                                }
                                let prefix = match byte_before(&source, close) {
                                    Some(b'{') => format!("{}{}{}", edit.name, isep, edit.text),
                                    Some(b',') | Some(b';') => {
                                        format!("\n{}{}{}", edit.name, isep, edit.text)
                                    }
                                    _ => format!(", {}{}{}", edit.name, isep, edit.text),
                                };
                                push_splice(close, close, prefix, &mut splices);
                            }
                        }
                        [_] => {
                            return Err(format!(
                                "`{}` alanı bütün olarak yazılmamış; parça `{}` düzenlenemez",
                                pack.name, edit.name
                            ))
                        }
                        _ => {
                            // Grouped: only synthesize a whole struct when EVERY part of the pack
                            // is supplied in one save (partial structs are refused with E0218).
                            // A partial edit (e.g. only `icon` of `party_flags`) is written as a
                            // standalone top-level part field so inherited bits stay intact.
                            let group = &absent_groups[&pack.name];
                            if group.len() == pack.parts.len() {
                                if group.first() != Some(&edit_index) {
                                    continue;
                                }
                                let inner_sep = if decl_eq { " = " } else { " " };
                                let pairs: Vec<String> = group
                                    .iter()
                                    .map(|&gi| {
                                        let e = &edits[gi];
                                        format!("{}{}{}", e.name, inner_sep, e.text)
                                    })
                                    .collect();
                                let whole_text = format!("{{{}}}", pairs.join(", "));
                                let close = decl_close(&source, span.end)?;
                                push_splice(
                                    close,
                                    close,
                                    format!("\n  {}{}{}", pack.name, sep, whole_text),
                                    &mut splices,
                                );
                            } else {
                                let close = decl_close(&source, span.end)?;
                                push_splice(
                                    close,
                                    close,
                                    format!("\n  {}{}{}", edit.name, sep, edit.text),
                                    &mut splices,
                                );
                            }
                        }
                    }
                    continue;
                }
                let close = decl_close(&source, span.end)?;
                push_splice(
                    close,
                    close,
                    format!("\n  {}{}{}", edit.name, sep, edit.text),
                    &mut splices,
                );
            }
        }
        Item::Override {
            target: _,
            record: Some(body_text),
            span,
            ..
        } => {
            let body_offset = source[span.start..span.end]
                .find(body_text.as_str())
                .map(|at| span.start + at)
                .ok_or_else(|| "override gövdesi kaynakta bulunamadı; yazma iptal".to_owned())?;
            let fields = parse_record_fields(body_text)?;
            let non_ws_end = body_offset + body_text.trim_end().len();
            // Same-pack part edits combine into ONE whole-struct splice
            // (per-part splices would overlap the same field span).
            let mut pack_groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
            let mut handled: std::collections::HashSet<usize> = std::collections::HashSet::new();
            for (i, edit) in edits.iter().enumerate() {
                if fields.iter().any(|(name, _, _, _)| name == &edit.name) {
                    continue;
                }
                if let Some(pack) = schema.fields.iter().find(|f| {
                    f.ty == "bits" && f.parts.iter().any(|p| p.name == edit.name)
                }) {
                    pack_groups.entry(pack.name.clone()).or_default().push(i);
                    handled.insert(i);
                }
            }
            for (pack_name, group) in &pack_groups {
                match fields.iter().find(|(name, _, _, _)| name == pack_name) {
                    Some((name, value_text, _, field_span)) => {
                        let mut new_struct = value_text.clone();
                        for &gi in group {
                            let edit = &edits[gi];
                            new_struct =
                                edit_part_in_struct_text(&new_struct, &edit.name, &edit.text)
                                    .ok_or_else(|| {
                                        format!(
                                            "`{pack_name}` struct biçiminde değil; parça `{}` düzenlenemez",
                                            edit.name
                                        )
                                    })?;
                        }
                        let after_name = field_span.start + name.len();
                        let value_start = skip_ws(body_text, after_name, field_span.end);
                        push_splice(
                            body_offset + value_start,
                            body_offset + field_span.end,
                            new_struct,
                            &mut splices,
                        );
                    }
                    None => {
                        let pack = schema.fields.iter().find(|f| f.name == *pack_name);
                        let full_pack = pack.is_some_and(|p| group.len() == p.parts.len());
                        if full_pack {
                            let pairs: Vec<String> = group
                                .iter()
                                .map(|&gi| {
                                    let e = &edits[gi];
                                    format!("{} {}", e.name, e.text)
                                })
                                .collect();
                            push_splice(
                                non_ws_end,
                                non_ws_end,
                                format!("\n  {} {{{}}}", pack_name, pairs.join(", ")),
                                &mut splices,
                            );
                        } else {
                            for &gi in group {
                                let e = &edits[gi];
                                push_splice(
                                    non_ws_end,
                                    non_ws_end,
                                    format!("\n  {} {}", e.name, e.text),
                                    &mut splices,
                                );
                            }
                        }
                    }
                }
            }
            for (edit_index, edit) in edits.iter().enumerate() {
                if handled.contains(&edit_index) {
                    continue;
                }
                let whole: Vec<&(String, String, uw_diag::Span, uw_diag::Span)> =
                    fields.iter().filter(|(name, _, _, _)| name == &edit.name).collect();
                if whole.len() > 1 {
                    return Err(format!("`{}` alanı birden çok kez yazılmış", edit.name));
                }
                if let Some((name, _, _, field_span)) = whole.first() {
                    let after_name = field_span.start + name.len();
                    let value_start = skip_ws(body_text, after_name, field_span.end);
                    push_splice(
                        body_offset + value_start,
                        body_offset + field_span.end,
                        edit.text.clone(),
                        &mut splices,
                    );
                    continue;
                }
                let pack = schema
                    .fields
                    .iter()
                    .find(|f| f.ty == "bits" && f.parts.iter().any(|p| p.name == edit.name));
                if let Some(pack) = pack {
                    let pack_entry = fields.iter().find(|(name, _, _, _)| name == &pack.name);
                    match pack_entry {
                        Some((name, value_text, _, field_span)) => {
                            let Some(new_struct) =
                                edit_part_in_struct_text(value_text, &edit.name, &edit.text)
                            else {
                                return Err(format!(
                                    "`{}` struct biçiminde değil; parça `{}` düzenlenemez",
                                    pack.name, edit.name
                                ));
                            };
                            let after_name = field_span.start + name.len();
                            let value_start = skip_ws(body_text, after_name, field_span.end);
                            push_splice(
                                body_offset + value_start,
                                body_offset + field_span.end,
                                new_struct,
                                &mut splices,
                            );
                        }
                        None => {
                            let whole_text =
                                format!("{{{} {}}}", edit.name, edit.text);
                            push_splice(
                                non_ws_end,
                                non_ws_end,
                                format!("\n  {} {}", pack.name, whole_text),
                                &mut splices,
                            );
                        }
                    }
                    continue;
                }
                push_splice(
                    non_ws_end,
                    non_ws_end,
                    format!("\n  {} {}", edit.name, edit.text),
                    &mut splices,
                );
            }
        }
        _ => return Err("bildirim bulunamadı".to_owned()),
    }

    let candidate = apply_splices(&source, splices)?;

    validate_candidate_declaration(atlas, schemas, schema, file, stem, &candidate, mode, kind, record_id)?;
    Ok(candidate)
}

pub(crate) fn table_save_record_fields_inner(
    root: &Path,
    file: &str,
    mode: &str,
    kind: &str,
    record_id: &str,
    edits: &[TableSaveFieldIn],
) -> Result<String, String> {
    if !matches!(mode, "new" | "override") {
        return Err(format!("bilinmeyen mod `{mode}` (new ya da override olmalı)"));
    }
    if edits.is_empty() {
        return Err("kaydedilecek alan yok".to_owned());
    }
    for edit in edits {
        if edit.name.is_empty() {
            return Err("boş alan adı kaydedilemez".to_owned());
        }
    }
    let Some(atlas_path) = find_atlas(root) else {
        return Err(
            "Atlas bulunamadı — doğrulama yapılmadan yazma yapılmaz \
             (uw setup çalıştırın ya da UW_ATLAS ayarlayın)."
                .to_owned(),
        );
    };
    let atlas = Atlas::from_path(&atlas_path)
        .map_err(|e| format!("atlas okunamadı ({}): {e}", atlas_path.display()))?;
    let schemas = load_embedded_schemas()?;
    let Some(schema) = table_for_kind(&schemas, kind) else {
        return Err(format!("`{kind}` kitin bir kayıt türü değil"));
    };
    let schema = schema.clone();

    let path = root.join(file);
    let canonical_root = root
        .canonicalize()
        .map_err(|e| format!("{}: {e}", root.display()))?;
    let canonical_path = path
        .canonicalize()
        .map_err(|e| format!("{}: {e}", path.display()))?;
    if !canonical_path.starts_with(&canonical_root) {
        return Err(format!("dosya proje dışında: {file}"));
    }
    crate::platform::ensure_write_allowed(&path.display().to_string())?;
    if file.replace('\\', "/").starts_with("records/") {
        return Err(
            "derleme çıktısı (records/) düzenlenemez — kaydı main.uw olan bir \
             UW projesinde düzenleyin"
                .to_owned(),
        );
    }

    let source = std::fs::read_to_string(&path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_owned();
    let candidate = edit_candidate(
        &source, file, &stem, &schema, &atlas, &schemas, mode, kind, record_id, edits,
    )?;

    let current = std::fs::read_to_string(&path)
        .map_err(|e| format!("dosya yeniden okunamadı ({}): {e}", path.display()))?;
    if current != source {
        return Err(
            "dosya kayıtlarken değişti (diskteki içerik okunanla aynı değil) — yazma iptal; \
             yeniden deneyin"
                .to_owned(),
        );
    }
    crate::commands::write_text_atomically(&path, &candidate)?;
    Ok(path.display().to_string())
}

/// The closing-brace byte offset of a `new … { … }` declaration, given the
/// declaration span's end (just past `}`).
fn decl_close(source: &str, span_end: usize) -> Result<usize, String> {
    let close = span_end - 1;
    if source.as_bytes().get(close) == Some(&b'}') {
        Ok(close)
    } else {
        Err("bildirim kapanışı bulunamadı; yazma iptal".to_owned())
    }
}

fn decl_span_line(item: &Item) -> u32 {
    match item {
        Item::NewRecord { span, .. } => span.line,
        Item::Override { span, .. } => span.line,
        _ => 0,
    }
}

/// First non-whitespace byte offset in `text[from..to]`.
fn skip_ws(text: &str, from: usize, to: usize) -> usize {
    let bytes = text.as_bytes();
    let mut i = from.min(to);
    while i < to && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    i
}

// ---------------------------------------------------------------------------
// Kit-layout rendering of written expressions (mirrors
// `uw_core::lower::declare::record_value_text`; see module docs).
// ---------------------------------------------------------------------------

fn record_milli(milli: i64) -> String {
    if milli % 1000 == 0 {
        return (milli / 1000).to_string();
    }
    let sign = if milli < 0 { "-" } else { "" };
    let abs = milli.unsigned_abs();
    let frac = format!("{:03}", abs % 1000);
    format!("{sign}{}.{}", abs / 1000, frac.trim_end_matches('0'))
}

fn record_value_text(source: &str, expr: &Expr) -> String {
    match expr {
        Expr::Number { milli, .. } => record_milli(*milli),
        Expr::Percent { value, .. } => format!("{value}%"),
        Expr::Rate { milli, unit, .. } => {
            let unit = match unit {
                uw_core::ast::RateUnit::Second => "second",
                uw_core::ast::RateUnit::Minute => "minute",
                uw_core::ast::RateUnit::Hour => "hour",
            };
            format!("{} per {unit}", record_milli(*milli))
        }
        Expr::Duration { milli, unit, .. } => format!("{} {}", record_milli(*milli), unit.word()),
        Expr::Color { rgb, .. } => format!("#{rgb:06X}"),
        Expr::Bool { value, .. } => {
            if *value {
                "true".to_owned()
            } else {
                "false".to_owned()
            }
        }
        Expr::Text { parts, .. } => {
            let mut out = String::from("\"");
            for part in parts {
                match part {
                    TextPart::Literal(text) => {
                        for c in text.chars() {
                            match c {
                                '"' => out.push_str("\\\""),
                                '\\' => out.push_str("\\\\"),
                                '\n' => out.push_str("\\n"),
                                '\t' => out.push_str("\\t"),
                                '\r' => out.push_str("\\r"),
                                other => out.push(other),
                            }
                        }
                    }
                    TextPart::Expr(inner) => {
                        out.push('{');
                        out.push_str(&record_value_text(source, inner));
                        out.push('}');
                    }
                }
            }
            out.push('"');
            out
        }
        Expr::Path(path) => record_path(path),
        Expr::Record { fields, .. } => {
            let pairs: Vec<String> = fields
                .iter()
                .map(|(name, value)| format!("{} {}", name.text, record_value_text(source, value)))
                .collect();
            format!("{{{}}}", pairs.join(", "))
        }
        Expr::Tuple { items, span } => {
            let (open, close) = if source.as_bytes().get(span.start) == Some(&b'[') {
                ("[", "]")
            } else {
                ("(", ")")
            };
            let items: Vec<String> = items
                .iter()
                .map(|item| record_value_text(source, item))
                .collect();
            format!("{open}{}{close}", items.join(", "))
        }
        Expr::Index { list, index, .. } => format!(
            "{}[{}]",
            record_path(list),
            record_value_text(source, index)
        ),
        Expr::Call(call) => {
            let written = source
                .get(call.span.start..call.span.end)
                .unwrap_or_default();
            if call.callee.parts.len() == 1
                && call.callee.parts[0].text == "rest"
                && !written.contains('(')
            {
                if let [arg] = call.args.as_slice() {
                    return format!("rest {}", record_value_text(source, arg));
                }
            }
            let mut args = Vec::new();
            for (arg, name) in call.args.iter().zip(&call.names) {
                match name {
                    Some(name) => args.push(format!(
                        "{} = {}",
                        name.text,
                        record_value_text(source, arg)
                    )),
                    None => args.push(record_value_text(source, arg)),
                }
            }
            format!("{}({})", record_path(&call.callee), args.join(", "))
        }
        Expr::Unary { neg, expr, .. } => {
            if *neg {
                format!("-{}", record_value_text(source, expr))
            } else {
                format!("not {}", record_value_text(source, expr))
            }
        }
        Expr::Binary {
            op, left, right, ..
        } => format!(
            "{} {} {}",
            record_operand(source, left),
            record_op(*op),
            record_operand(source, right)
        ),
        Expr::Aggregate { span, .. }
        | Expr::Start { span, .. }
        | Expr::Wait { span, .. }
        | Expr::After { span, .. } => source
            .get(span.start..span.end)
            .unwrap_or_default()
            .to_owned(),
    }
}

fn record_operand(source: &str, expr: &Expr) -> String {
    let text = record_value_text(source, expr);
    if matches!(expr, Expr::Binary { .. }) {
        format!("({text})")
    } else {
        text
    }
}

fn record_path(path: &uw_core::ast::Path) -> String {
    path.parts
        .iter()
        .map(|p| p.text.as_str())
        .collect::<Vec<_>>()
        .join(".")
}

fn record_op(op: BinOp) -> &'static str {
    match op {
        BinOp::Or => "or",
        BinOp::And => "and",
        BinOp::Eq => "==",
        BinOp::Ne => "!=",
        BinOp::Lt => "<",
        BinOp::Le => "<=",
        BinOp::Gt => ">",
        BinOp::Ge => ">=",
        BinOp::Add => "+",
        BinOp::Sub => "-",
        BinOp::Mul => "*",
        BinOp::Div => "/",
        BinOp::Rem => "%",
        BinOp::BitAnd => "&",
        BinOp::BitOr => "|",
        BinOp::BitXor => "^",
        BinOp::Shl => "<<",
        BinOp::Shr => ">>",
    }
}

/// Best-effort literal decomposition of a written expression for display:
/// plain literals become typed JSON; anything computed keeps its kit-layout
/// text as a string (the panel then shows exactly what was written).
fn literal_value(source: &str, expr: &Expr) -> Json {
    match expr {
        Expr::Number { milli, .. } => {
            if milli % 1000 == 0 {
                Json::Number((*milli / 1000).into())
            } else {
                serde_json::Number::from_f64(*milli as f64 / 1000.0)
                    .map(Json::Number)
                    .unwrap_or_else(|| Json::String(record_value_text(source, expr)))
            }
        }
        Expr::Percent { value, .. } => Json::Number((*value).into()),
        Expr::Bool { value, .. } => Json::Bool(*value),
        Expr::Text { parts, .. } => {
            let mut text = String::new();
            for part in parts {
                match part {
                    TextPart::Literal(lit) => text.push_str(lit),
                    TextPart::Expr(_) => return Json::String(record_value_text(source, expr)),
                }
            }
            Json::String(text)
        }
        Expr::Path(_) => Json::String(record_value_text(source, expr)),
        Expr::Tuple { items, .. } => {
            Json::Array(items.iter().map(|item| literal_value(source, item)).collect())
        }
        Expr::Record { fields, .. } => {
            let mut map = Map::new();
            for (name, value) in fields {
                map.insert(name.text.clone(), literal_value(source, value));
            }
            Json::Object(map)
        }
        Expr::Unary { neg: true, expr, .. } => match literal_value(source, expr) {
            Json::Number(n) => match n.as_i64() {
                Some(v) => Json::Number((-v).into()),
                // Fractional written values (e.g. -1.5) must not collapse to 0.
                None => match n.as_f64() {
                    Some(f) => serde_json::Number::from_f64(-f)
                        .map(Json::Number)
                        .unwrap_or(Json::Number(0.into())),
                    None => Json::Number(0.into()),
                },
            },
            other => other,
        },
        _ => Json::String(record_value_text(source, expr)),
    }
}

// ---------------------------------------------------------------------------
// Record Workshop save engine (S06): clear-field, create-record, multi-file
// all-or-nothing apply, validated restore (undo/redo) and backups.
// ---------------------------------------------------------------------------

const BACKUP_TOOL: &str = "kayit";
const BACKUP_KEEP: usize = 20;

#[derive(Serialize, serde::Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase")]
struct BackupManifest {
    #[serde(default)]
    version: u32,
    #[serde(default)]
    tool: String,
    #[serde(default)]
    entries: Vec<TableBackupEntryOut>,
}

use serde::Serialize;

fn backup_dir(root: &Path) -> PathBuf {
    root.join(".uw-studio").join("backups").join(BACKUP_TOOL)
}

fn manifest_path(root: &Path) -> PathBuf {
    backup_dir(root).join("manifest.json")
}

fn load_manifest(root: &Path) -> BackupManifest {
    let mut manifest = std::fs::read_to_string(manifest_path(root))
        .ok()
        .and_then(|text| serde_json::from_str::<BackupManifest>(&text).ok())
        .unwrap_or_default();
    manifest.version = 1;
    manifest.tool = BACKUP_TOOL.to_owned();
    manifest
}

fn save_manifest(root: &Path, manifest: &BackupManifest) -> Result<(), String> {
    let dir = backup_dir(root);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let text = serde_json::to_string_pretty(manifest).map_err(|e| e.to_string())?;
    crate::commands::write_text_atomically(&manifest_path(root), &text)
}

fn now_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn sanitize_backup_name(file: &str) -> String {
    let mut out: String = file
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    if out.len() > 72 {
        out.truncate(72);
    }
    if out.is_empty() {
        out.push_str("file");
    }
    out
}

/// Writes a copy of the previous file content under
/// `.uw-studio/backups/kayit/` and records it in the manifest; prunes the
/// file's backup history to the last [`BACKUP_KEEP`] entries.
fn record_backup(
    root: &Path,
    manifest: &mut BackupManifest,
    file: &str,
    content: &str,
    reason: &str,
    seq: usize,
) -> Result<TableBackupEntryOut, String> {
    let dir = backup_dir(root);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let at = now_millis();
    let name = format!(
        "{at}-{}-{seq}-{}.bak",
        std::process::id(),
        sanitize_backup_name(file)
    );
    let path = dir.join(&name);
    crate::commands::write_text_atomically(&path, content)?;
    let rel = format!(".uw-studio/backups/{BACKUP_TOOL}/{name}");
    let entry = TableBackupEntryOut {
        file: file.to_owned(),
        backup: rel,
        at,
        bytes: content.len(),
        reason: reason.to_owned(),
    };
    manifest.entries.push(entry.clone());
    // Keep only the last BACKUP_KEEP entries for this file.
    loop {
        let count = manifest
            .entries
            .iter()
            .filter(|e| e.file == file)
            .count();
        if count <= BACKUP_KEEP {
            break;
        }
        let Some(pos) = manifest.entries.iter().position(|e| e.file == file) else {
            break;
        };
        let old = manifest.entries.remove(pos);
        let old_path = root.join(old.backup.replace('/', std::path::MAIN_SEPARATOR_STR));
        let _ = std::fs::remove_file(old_path);
    }
    Ok(entry)
}

/// Validates user-controlled project-relative target paths: `.uw` files
/// inside the project, never hidden folders, `records/`, `target/` or
/// `node_modules/`, never absolute or with `..`.
fn normalize_project_uw(file: &str) -> Result<String, String> {
    let norm = file.trim().replace('\\', "/");
    if norm.is_empty() {
        return Err("hedef dosya yolu boş".to_owned());
    }
    if norm.starts_with('/') || norm.contains(':') || Path::new(&norm).is_absolute() {
        return Err(format!("hedef dosya proje içinde göreli olmalı: {file}"));
    }
    for seg in norm.split('/') {
        if seg.is_empty() || seg == "." || seg == ".." {
            return Err(format!("geçersiz hedef dosya yolu: {file}"));
        }
        let lower = seg.to_ascii_lowercase();
        if lower == "records" || lower == "target" || lower == "node_modules" {
            return Err(format!(
                "korumalı klasöre yazılmaz ({seg}): {file} - kaydı main.uw olan bir UW projesinde düzenleyin"
            ));
        }
        if seg.starts_with('.') {
            return Err(format!("gizli klasöre/dosyaya yazılmaz: {file}"));
        }
    }
    if !norm.to_ascii_lowercase().ends_with(".uw") {
        return Err(format!("kayıt hedefi bir .uw dosyası olmalı: {file}"));
    }
    Ok(norm)
}

fn project_target_path(root: &Path, norm_file: &str) -> Result<PathBuf, String> {
    let path = root.join(norm_file.replace('/', std::path::MAIN_SEPARATOR_STR));
    crate::platform::ensure_write_allowed(&path.display().to_string())?;
    let canonical_root = root
        .canonicalize()
        .map_err(|e| format!("{}: {e}", root.display()))?;
    let check_in = |candidate: &Path| -> Result<(), String> {
        if !candidate.starts_with(&canonical_root) {
            return Err(format!("dosya proje dışında: {norm_file}"));
        }
        Ok(())
    };
    if path.exists() {
        let canon = path
            .canonicalize()
            .map_err(|e| format!("{}: {e}", path.display()))?;
        check_in(&canon)?;
    } else {
        // Canonicalize the deepest existing ancestor so a junction/symlink
        // cannot redirect a new file outside the project or into the kit.
        let mut cur = path.parent();
        while let Some(parent) = cur {
            if parent.exists() {
                let canon = parent
                    .canonicalize()
                    .map_err(|e| format!("{}: {e}", parent.display()))?;
                check_in(&canon)?;
                break;
            }
            cur = parent.parent();
        }
    }
    Ok(path)
}

fn read_optional_text(path: &Path) -> Result<Option<String>, String> {
    match std::fs::read(path) {
        Ok(bytes) => String::from_utf8(bytes)
            .map(Some)
            .map_err(|e| format!("{}: geçersiz UTF-8: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

fn check_expected_hash(
    expected: Option<&str>,
    current: Option<&str>,
    file: &str,
) -> Result<(), String> {
    let Some(expected) = expected else {
        return Ok(());
    };
    let actual = current
        .map(content_hash)
        .unwrap_or_else(|| ABSENT_HASH.to_owned());
    if expected != actual {
        return Err(format!(
            "{file}: dosya diskte değişti (okunan özet {expected}, şimdiki {actual}) - yazma iptal; F5 ile yenileyin"
        ));
    }
    Ok(())
}

/// Byte range to remove a field from its declaration: the whole line when
/// the field is the only content of that line, else just the field and a
/// trailing separator.
fn field_removal_range(source: &str, field_start: usize, field_end: usize) -> (usize, usize) {
    let line_start = source[..field_start]
        .rfind('\n')
        .map(|i| i + 1)
        .unwrap_or(0);
    let line_end = source[field_end..]
        .find('\n')
        .map(|i| field_end + i + 1)
        .unwrap_or(source.len());
    let before = &source[line_start..field_start];
    let after = &source[field_end..line_end];
    let after_trim = after.trim();
    if before.trim().is_empty()
        && (after_trim.is_empty()
            || after_trim == ","
            || after_trim == ";"
            || after_trim.starts_with("//"))
    {
        return (line_start, line_end);
    }
    let bytes = source.as_bytes();
    let mut end = field_end;
    while end < bytes.len() && (bytes[end] == b' ' || bytes[end] == b'\t') {
        end += 1;
    }
    if end < bytes.len() && (bytes[end] == b',' || bytes[end] == b';') {
        end += 1;
    }
    (field_start, end)
}

/// Computes a candidate with `field` removed from the declaration body and
/// validates it through the record layer.
#[allow(clippy::too_many_arguments)]
fn clear_candidate(
    source: &str,
    file: &str,
    stem: &str,
    schema: &Schema,
    atlas: &Atlas,
    schemas: &[Schema],
    mode: &str,
    kind: &str,
    record_id: &str,
    field: &str,
) -> Result<String, String> {
    let parsed = uw_core::parse(stem, file, source)
        .map_err(|errors| match errors.first() {
            Some(first) => format!("{file}:{}: {}", first.line, first.message),
            None => format!("{file}: ayrıştırılamadı"),
        })?;
    let declarations = find_declarations(&parsed, mode, kind, record_id);
    let decl = match declarations.as_slice() {
        [only] => *only,
        [] => return Err(format!("{file} içinde {mode} {kind} {record_id} bildirimi yok")),
        _ => {
            return Err(format!(
                "{file} içinde {mode} {kind} {record_id} birden çok kez bildirilmiş; hangisi belirsiz"
            ))
        }
    };
    let mut splices: Vec<Splice> = Vec::new();
    // For a packed `bits` field cleared by name, accept either the whole
    // struct line or standalone part lines written by an earlier partial edit.
    let pack_parts: Vec<String> = schema
        .fields
        .iter()
        .find(|f| f.name == field && f.ty == "bits")
        .map(|f| f.parts.iter().map(|p| p.name.clone()).collect())
        .unwrap_or_default();
    let mut seq = 0usize;
    match decl {
        Item::NewRecord { body, .. } => {
            let mut matches: Vec<&(uw_core::ast::Ident, Expr)> =
                body.iter().filter(|(name, _)| name.text == field).collect();
            if matches.is_empty() {
                matches = body
                    .iter()
                    .filter(|(name, _)| pack_parts.iter().any(|p| p == &name.text))
                    .collect();
            }
            if matches.is_empty() {
                return Err(format!(
                    "`{field}` alanı {mode} {kind} {record_id} bildiriminde yazılı değil"
                ));
            }
            for (name, expr) in matches {
                let (start, end) = field_removal_range(source, name.span.start, expr.span().end);
                splices.push(Splice {
                    start,
                    end,
                    seq,
                    text: String::new(),
                });
                seq += 1;
            }
        }
        Item::Override {
            record: Some(body_text),
            span,
            ..
        } => {
            let body_offset = source[span.start..span.end]
                .find(body_text.as_str())
                .map(|at| span.start + at)
                .ok_or_else(|| "override gövdesi kaynakta bulunamadı; yazma iptal".to_owned())?;
            let fields = parse_record_fields(body_text)?;
            let mut matches: Vec<&(String, String, uw_diag::Span, uw_diag::Span)> =
                fields.iter().filter(|(name, _, _, _)| name == field).collect();
            if matches.is_empty() {
                matches = fields
                    .iter()
                    .filter(|(name, _, _, _)| pack_parts.iter().any(|p| p == name))
                    .collect();
            }
            if matches.is_empty() {
                return Err(format!(
                    "`{field}` alanı {mode} {kind} {record_id} bildiriminde yazılı değil"
                ));
            }
            for (_name, _value, _name_span, field_span) in matches {
                let (start, end) =
                    field_removal_range(body_text, field_span.start, field_span.end);
                splices.push(Splice {
                    start: body_offset + start,
                    end: body_offset + end,
                    seq,
                    text: String::new(),
                });
                seq += 1;
            }
        }
        _ => return Err("bildirim gövdesi bulunamadı".to_owned()),
    }
    let candidate = apply_splices(source, splices)?;
    validate_candidate_declaration(atlas, schemas, schema, file, stem, &candidate, mode, kind, record_id)?;
    Ok(candidate)
}

/// Byte range of a whole declaration to remove from its source file: the
/// declaration's lines plus one adjacent blank line so repeated add/remove
/// cycles keep the file tidy. The file itself is never deleted here.
fn declaration_removal_range(source: &str, span_start: usize, span_end: usize) -> (usize, usize) {
    let start_at = span_start.min(source.len());
    let end_at = span_end.min(source.len());
    let line_start = source[..start_at]
        .rfind('\n')
        .map(|i| i + 1)
        .unwrap_or(0);
    // Only swallow the start of the line when nothing else lives on it.
    let mut start = if source[line_start..start_at].trim().is_empty() {
        line_start
    } else {
        start_at
    };
    let mut end = end_at;
    let line_end = source[end..]
        .find('\n')
        .map(|i| end + i + 1)
        .unwrap_or(source.len());
    if source[end..line_end].trim().is_empty() {
        end = line_end;
    }
    // Collapse one surrounding blank line: prefer the following line, else
    // the preceding one at EOF.
    if end < source.len() {
        let next_end = source[end..]
            .find('\n')
            .map(|i| end + i + 1)
            .unwrap_or(source.len());
        if source[end..next_end].trim().is_empty() {
            end = next_end;
        }
    } else if start > 0 {
        let prev_end = start;
        let prev_start = source[..prev_end.saturating_sub(1)]
            .rfind('\n')
            .map(|i| i + 1)
            .unwrap_or(0);
        if source[prev_start..prev_end].trim().is_empty() {
            start = prev_start;
        }
    }
    (start, end)
}

/// Removes one `new` declaration (delete) or one `override` declaration
/// (revert to Native) from the source text. The candidate is re-parsed and
/// every remaining declaration is re-validated through the record layer;
/// removing a Native record is impossible because only written project
/// declarations are ever matched. The file stays in place even if empty.
#[allow(clippy::too_many_arguments)]
fn remove_record_candidate(
    source: &str,
    file: &str,
    stem: &str,
    schema: &Schema,
    atlas: &Atlas,
    schemas: &[Schema],
    mode: &str,
    kind: &str,
    record_id: &str,
) -> Result<String, String> {
    if mode != "new" && mode != "override" {
        return Err(format!(
            "bilinmeyen mod `{mode}` (new ya da override olmalı)"
        ));
    }
    if schema.kind != kind {
        return Err(format!(
            "`{kind}` bu tablonun kayıt türü değil (`{}` beklenir)",
            schema.kind
        ));
    }
    let parsed = uw_core::parse(stem, file, source).map_err(|errors| match errors.first() {
        Some(first) => format!("{file}:{}: {}", first.line, first.message),
        None => format!("{file}: ayrıştırılamadı"),
    })?;
    let declarations = find_declarations(&parsed, mode, kind, record_id);
    let decl = match declarations.as_slice() {
        [only] => *only,
        [] => {
            if mode == "new" {
                return Err(format!(
                    "{file} içinde new {kind} {record_id} bildirimi yok; Native kayıtlar silinmez"
                ));
            }
            return Err(format!(
                "{file} içinde override {kind} {record_id} bildirimi yok; geri alınacak Native ezme bulunamadı"
            ));
        }
        _ => {
            return Err(format!(
                "{file} içinde {mode} {kind} {record_id} birden çok kez bildirilmiş; hangisi belirsiz"
            ))
        }
    };
    let span = match decl {
        Item::NewRecord { span, .. } => *span,
        Item::Override { span, .. } => *span,
        _ => return Err("bildirim gövdesi bulunamadı".to_owned()),
    };
    let (start, end) = declaration_removal_range(source, span.start, span.end);
    if start > end || end > source.len() {
        return Err("kaldırma aralığı dosya dışına taşıyor; yazma iptal".to_owned());
    }
    let mut candidate = String::with_capacity(source.len() - (end - start));
    candidate.push_str(&source[..start]);
    candidate.push_str(&source[end..]);
    // The whole remaining file must still parse and pass the record layer
    // (undo/redo restore path shares this validation).
    validate_restored_content(atlas, schemas, file, &candidate)?;
    let reparsed = uw_core::parse(stem, file, &candidate)
        .map_err(|errors| match errors.first() {
            Some(first) => format!("aday metin ayrıştırılamadı: {}", first.message),
            None => "aday metin ayrıştırılamadı".to_owned(),
        })?;
    if !find_declarations(&reparsed, mode, kind, record_id).is_empty() {
        return Err("kayıt kaynaktan kaldırılamadı; yazma iptal".to_owned());
    }
    Ok(candidate)
}

/// The project-relative file part of a `file:line` declaration origin.
fn declaration_origin_file(origin: &str) -> &str {
    origin.rsplit_once(':').map(|(file, _)| file).unwrap_or(origin)
}

/// Builds a new declaration (`new <kind> <id> like <base> { … }` or
/// `override <kind>.<id> { … }`) appended to `source` (or as a new file),
/// validates it through the record layer and returns the candidate text.
#[allow(clippy::too_many_arguments)]
fn create_candidate(
    source: Option<&str>,
    file: &str,
    stem: &str,
    schema: &Schema,
    atlas: &Atlas,
    schemas: &[Schema],
    kind: &str,
    id: &str,
    mode: &str,
    like: Option<&str>,
    fields: &[TableSaveFieldIn],
) -> Result<String, String> {
    if schema.kind != kind {
        return Err(format!("`{kind}` bu tablonun kayıt türü değil (`{}` beklenir)", schema.kind));
    }
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err(format!(
            "geçersiz kayıt kimliği `{id}`: yalnız harf, rakam ve alt çizgi kullanın"
        ));
    }
    if !matches!(mode, "new" | "override") {
        return Err(format!("bilinmeyen mod `{mode}` (new ya da override olmalı)"));
    }
    let mut body_lines: Vec<String> = Vec::new();
    let mut seen: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for field in fields {
        if field.name.is_empty() {
            return Err("boş alan adı yazılamaz".to_owned());
        }
        if field.name == "id" {
            return Err("`id` alanı gövdeye yazılmaz; kimlik bildirim başlığındadır".to_owned());
        }
        if !seen.insert(field.name.clone()) {
            return Err(format!("`{}` alanı birden çok kez verilmiş", field.name));
        }
        body_lines.push(format!("  {} {}", field.name, field.text.trim()));
    }
    let style = if source.is_some_and(|s| s.contains("\r\n")) {
        "\r\n"
    } else {
        "\n"
    };
    let body_text = body_lines.join("\n");
    let origin = format!("{file}:1");
    let decl = if mode == "new" {
        let like_ref = like.map(str::trim).filter(|s| !s.is_empty()).unwrap_or("none");
        patch_new_record(atlas, schemas, &schema.table, like_ref, kind, id, &body_text, &origin)
            .map_err(|message| format!("kayıt katmanı reddetti: {message}"))?;
        let mut text = format!("new {kind} {id} like {like_ref} {{");
        for line in &body_lines {
            text.push('\n');
            text.push_str(line);
        }
        text.push_str("\n}\n");
        text
    } else {
        patch_record_entry(atlas, schemas, &schema.table, id, kind, &body_text, &origin)
            .map_err(|message| format!("kayıt katmanı reddetti: {message}"))?;
        let mut text = format!("override {kind}.{id} {{");
        for line in &body_lines {
            text.push('\n');
            text.push_str(line);
        }
        text.push_str("\n}\n");
        text
    };
    let decl = if style == "\r\n" {
        decl.replace('\n', "\r\n")
    } else {
        decl
    };
    let candidate = match source {
        None => decl,
        Some(existing) => {
            if existing.is_empty() {
                decl
            } else {
                let mut out = existing.to_owned();
                if out.ends_with("\r\n\r\n") || out.ends_with("\n\n") {
                    out.push_str(&decl);
                } else if out.ends_with('\n') {
                    out.push_str(style);
                    out.push_str(&decl);
                } else {
                    out.push_str(style);
                    out.push_str(style);
                    out.push_str(&decl);
                }
                out
            }
        }
    };
    // The whole candidate must parse and the new declaration must be unique.
    let parsed = uw_core::parse(stem, file, &candidate)
        .map_err(|errors| match errors.first() {
            Some(first) => format!("aday metin ayrıştırılamadı: {}", first.message),
            None => "aday metin ayrıştırılamadı".to_owned(),
        })?;
    let count = find_declarations(&parsed, mode, kind, id).len();
    if count != 1 {
        return Err("aday metinde yeni bildirim tek bulunamadı; yazma iptal".to_owned());
    }
    Ok(candidate)
}

/// Validates a restored file's full contents (parser + record layer for every
/// `new`/`override` declaration) before an undo/redo write is allowed.
fn validate_restored_content(
    atlas: &Atlas,
    schemas: &[Schema],
    file: &str,
    content: &str,
) -> Result<(), String> {
    let path = Path::new(file);
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("main");
    let parsed = uw_core::parse(stem, file, content)
        .map_err(|errors| match errors.first() {
            Some(first) => format!("geri yüklenecek içerik ayrıştırılamadı: {}", first.message),
            None => "geri yüklenecek içerik ayrıştırılamadı".to_owned(),
        })?;
    for item in &parsed.items {
        match item {
            Item::NewRecord {
                kind,
                id,
                like,
                body,
                span,
                ..
            } => {
                let Some(schema) = table_for_kind(schemas, &kind.text) else {
                    return Err(format!("bilinmeyen kayıt türü `{}`", kind.text));
                };
                let mut body_text = String::new();
                for (name, expr) in body {
                    body_text.push_str("\n  ");
                    body_text.push_str(&name.text);
                    body_text.push(' ');
                    body_text.push_str(&record_value_text(content, expr));
                }
                if !body.is_empty() {
                    body_text.push('\n');
                }
                let origin = format!("{file}:{}", span.line);
                patch_new_record(
                    atlas,
                    schemas,
                    &schema.table,
                    &like.text,
                    &kind.text,
                    &id.text,
                    &body_text,
                    &origin,
                )
                .map_err(|message| format!("geri yüklenecek kayıt katmanı reddetti: {message}"))?;
            }
            Item::Override {
                target,
                index,
                record: Some(body_text),
                span,
                ..
            } => {
                if index.is_some() || target.parts.len() < 2 {
                    continue;
                }
                let kind = &target.parts[0].text;
                let Some(schema) = table_for_kind(schemas, kind) else {
                    return Err(format!("bilinmeyen kayıt türü `{kind}`"));
                };
                let fields = parse_record_fields(body_text)?;
                let body = fields
                    .iter()
                    .map(|(name, value, _, _)| format!("  {name} {value}"))
                    .collect::<Vec<_>>()
                    .join("\n");
                let origin = format!("{file}:{}", span.line);
                patch_record_entry(
                    atlas,
                    schemas,
                    &schema.table,
                    &target.parts[1].text,
                    kind,
                    &body,
                    &origin,
                )
                .map_err(|message| format!("geri yüklenecek kayıt katmanı reddetti: {message}"))?;
            }
            _ => {}
        }
    }
    Ok(())
}

/// Applies a batch of record-workshop changes all-or-nothing: every file's
/// final candidate is parsed and validated through the record layer first;
/// each changed existing file is backed up under `.uw-studio/backups/kayit/`;
/// then files are written atomically. If a later write fails, earlier files
/// are restored to their original content atomically.
pub(crate) fn table_apply_changes_inner(
    root: &Path,
    ops: &[TableChangeIn],
    reason: &str,
) -> Result<TableApplyOut, String> {
    if !root.is_dir() {
        return Err(format!("{} bir klasör değil", root.display()));
    }
    if ops.is_empty() {
        return Err("uygulanacak değişiklik yok".to_owned());
    }
    let Some(atlas_path) = find_atlas(root) else {
        return Err(
            "Atlas bulunamadı - doğrulama yapılmadan yazma yapılmaz \
             (uw setup çalıştırın ya da UW_ATLAS ayarlayın)."
                .to_owned(),
        );
    };
    let atlas = Atlas::from_path(&atlas_path)
        .map_err(|e| format!("atlas okunamadı ({}): {e}", atlas_path.display()))?;
    let schemas = load_embedded_schemas()?;

    // Existing project declarations for cross-file duplicate/conflict checks.
    let mut warnings: Vec<String> = Vec::new();
    let mut truncated = false;
    let project_files = read_project_files(root, &mut warnings, &mut truncated);
    let mut project_decls: Vec<(String, String, String, String)> = Vec::new();
    for (stem, shown, text) in &project_files {
        if let Ok(parsed) = uw_core::parse(stem, shown, text) {
            for item in &parsed.items {
                match item {
                    Item::NewRecord { kind, id, span, .. } => {
                        project_decls.push((
                            "new".to_owned(),
                            kind.text.clone(),
                            id.text.clone(),
                            format!("{shown}:{}", span.line),
                        ));
                    }
                    Item::Override {
                        target,
                        index,
                        record: Some(_),
                        span,
                        ..
                    } if index.is_none() && target.parts.len() >= 2 => {
                        project_decls.push((
                            "override".to_owned(),
                            target.parts[0].text.clone(),
                            target.parts[1].text.clone(),
                            format!("{shown}:{}", span.line),
                        ));
                    }
                    _ => {}
                }
            }
        }
    }

    let mut targets: BTreeMap<String, PathBuf> = BTreeMap::new();
    let mut originals: BTreeMap<String, Option<String>> = BTreeMap::new();
    let mut working: BTreeMap<String, Option<String>> = BTreeMap::new();
    let mut checked_expected: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut order: Vec<String> = Vec::new();
    let mut created_keys: Vec<(String, String)> = Vec::new();

    for (op_index, op) in ops.iter().enumerate() {
        let file = normalize_project_uw(&op.file)
            .map_err(|e| format!("işlem #{}: {e}", op_index + 1))?;
        let path = project_target_path(root, &file)?;
        if !targets.contains_key(&file) {
            let current = read_optional_text(&path)?;
            targets.insert(file.clone(), path.clone());
            originals.insert(file.clone(), current.clone());
            working.insert(file.clone(), current);
            order.push(file.clone());
        }
        if let Some(expected) = op.expected_hash.as_deref() {
            if checked_expected.insert(file.clone()) {
                let original = originals.get(&file).and_then(|v| v.as_deref());
                check_expected_hash(Some(expected), original, &file)?;
            }
        }
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("main")
            .to_owned();
        match op.op.as_str() {
            "edit" => {
                let mode = op.mode.as_deref().unwrap_or("");
                let kind = op.kind.as_deref().unwrap_or("");
                let id = op.id.as_deref().unwrap_or("");
                if !matches!(mode, "new" | "override") {
                    return Err(format!("bilinmeyen mod `{mode}` (new ya da override olmalı)"));
                }
                if op.fields.is_empty() {
                    return Err(format!("{file}: kaydedilecek alan yok"));
                }
                for edit in &op.fields {
                    if edit.name.is_empty() {
                        return Err("boş alan adı kaydedilemez".to_owned());
                    }
                }
                let Some(schema) = table_for_kind(&schemas, kind) else {
                    return Err(format!("`{kind}` kitin bir kayıt türü değil"));
                };
                let current = working
                    .get(&file)
                    .and_then(|v| v.as_deref())
                    .ok_or_else(|| format!("{file}: düzenlenecek dosya yok"))?
                    .to_owned();
                let candidate = edit_candidate(
                    &current, &file, &stem, schema, &atlas, &schemas, mode, kind, id, &op.fields,
                )?;
                working.insert(file.clone(), Some(candidate));
            }
            "clear" => {
                let mode = op.mode.as_deref().unwrap_or("");
                let kind = op.kind.as_deref().unwrap_or("");
                let id = op.id.as_deref().unwrap_or("");
                let field = op.field.as_deref().unwrap_or("");
                if field.is_empty() {
                    return Err(format!("{file}: geri alınacak alan adı boş"));
                }
                if !matches!(mode, "new" | "override") {
                    return Err(format!("bilinmeyen mod `{mode}` (new ya da override olmalı)"));
                }
                let Some(schema) = table_for_kind(&schemas, kind) else {
                    return Err(format!("`{kind}` kitin bir kayıt türü değil"));
                };
                let current = working
                    .get(&file)
                    .and_then(|v| v.as_deref())
                    .ok_or_else(|| format!("{file}: düzenlenecek dosya yok"))?
                    .to_owned();
                let candidate = clear_candidate(
                    &current, &file, &stem, schema, &atlas, &schemas, mode, kind, id, field,
                )?;
                working.insert(file.clone(), Some(candidate));
            }
            "create" => {
                let mode = op.mode.as_deref().unwrap_or("");
                let kind = op.kind.as_deref().unwrap_or("");
                let id = op.id.as_deref().unwrap_or("");
                if !matches!(mode, "new" | "override") {
                    return Err(format!("bilinmeyen mod `{mode}` (new ya da override olmalı)"));
                }
                let Some(schema) = table_for_kind(&schemas, kind) else {
                    return Err(format!("`{kind}` kitin bir kayıt türü değil"));
                };
                // Cross-file duplicate checks against the project's records.
                if let Some((existing_mode, _, existing_kind, at)) = project_decls
                    .iter()
                    .find(|(_, k, i, _)| k == kind && i == id)
                {
                    let _ = existing_kind;
                    return Err(format!(
                        "`{kind}.{id}` zaten projede tanımlı ({existing_mode}, {at}) - çift tanım reddedildi"
                    ));
                }
                if created_keys.iter().any(|(k, i)| k == kind && i == id) {
                    return Err(format!("`{kind}.{id}` aynı işlemde birden çok kez oluşturuluyor"));
                }
                let atlas_has = atlas
                    .tables
                    .get(&schema.table)
                    .map(|table| {
                        table.entries.iter().any(|entry| {
                            entry.name.as_deref() == Some(id)
                                || entry.id.as_deref() == Some(id)
                                || entry.id.as_deref() == Some(&format!("{}{id}", schema.id_prefix))
                        })
                    })
                    .unwrap_or(false);
                if mode == "new" && atlas_has {
                    return Err(format!(
                        "`{kind}.{id}` atlas'ta (Native) zaten var - yeni kayıt için başka kimlik seçin ya da `override` kullanın"
                    ));
                }
                let like = op.like.as_deref().map(str::trim).filter(|s| !s.is_empty());
                let current = working.get(&file).cloned().flatten();
                let candidate = create_candidate(
                    current.as_deref(),
                    &file,
                    &stem,
                    schema,
                    &atlas,
                    &schemas,
                    kind,
                    id,
                    mode,
                    like,
                    &op.fields,
                )?;
                working.insert(file.clone(), Some(candidate));
                created_keys.push((kind.to_owned(), id.to_owned()));
            }
            "delete" | "revert_override" => {
                // S09: `delete` removes a project `new` declaration only
                // (Native records are never deleted); `revert_override`
                // removes one project `override` declaration so the Native
                // record shows through again. Both go through the same
                // validation, TOCTOU, backup and atomic-write pipeline.
                let default_mode = if op.op == "delete" { "new" } else { "override" };
                let mode = op.mode.as_deref().unwrap_or(default_mode);
                let kind = op.kind.as_deref().unwrap_or("");
                let id = op.id.as_deref().unwrap_or("");
                if op.op == "delete" {
                    if mode != "new" {
                        return Err(
                            "Native/override kaydı silinmez; yalnız proje new kaydı silinir (override için geri al kullanın)"
                                .to_owned(),
                        );
                    }
                } else if mode != "override" {
                    return Err(
                        "override geri alma yalnız override kaydı için kullanılabilir".to_owned(),
                    );
                }
                if id.is_empty() {
                    return Err(format!("{file}: kayıt kimliği boş"));
                }
                let Some(schema) = table_for_kind(&schemas, kind) else {
                    return Err(format!("`{kind}` kitin bir kayıt türü değil"));
                };
                let current = working
                    .get(&file)
                    .and_then(|v| v.as_deref())
                    .ok_or_else(|| format!("{file}: kayıt bildirimi olan dosya yok"))?
                    .to_owned();
                // Another file declaring the same kind.id would make the
                // removal ambiguous or expose a conflicting definition.
                if let Some((other_mode, _, _, at)) = project_decls.iter().find(|(_, k, i, at)| {
                    k == kind && i == id && declaration_origin_file(at) != file.as_str()
                }) {
                    return Err(format!(
                        "`{kind}.{id}` başka bir dosyada da tanımlı ({other_mode}, {at}) - kaldırma reddedildi"
                    ));
                }
                let candidate = remove_record_candidate(
                    &current, &file, &stem, schema, &atlas, &schemas, mode, kind, id,
                )?;
                working.insert(file.clone(), Some(candidate));
            }
            "restore" => {
                // Restore replaces or deletes a whole file: without the hash the
                // undo step saw, a stale history could wipe edits made since.
                if op.expected_hash.is_none() {
                    return Err(format!(
                        "{file}: geri yükleme dosya özeti olmadan yapılamaz - yazma iptal"
                    ));
                }
                if let Some(content) = &op.content {
                    validate_restored_content(&atlas, &schemas, &file, content)?;
                    working.insert(file.clone(), Some(content.clone()));
                } else {
                    working.insert(file.clone(), None);
                }
            }
            other => return Err(format!("bilinmeyen işlem `{other}`")),
        }
    }

    // Determine changed files (working vs original).
    let mut changed: Vec<String> = Vec::new();
    for file in &order {
        if working.get(file) != originals.get(file) {
            changed.push(file.clone());
        }
    }

    let old_manifest = load_manifest(root);
    let mut manifest = old_manifest.clone();
    let mut new_backups: Vec<TableBackupEntryOut> = Vec::new();
    if !changed.is_empty() {
        for (seq, file) in changed.iter().enumerate() {
            if let Some(Some(original)) = originals.get(file) {
                let entry = record_backup(root, &mut manifest, file, original, reason, seq)?;
                new_backups.push(entry);
            }
        }
    }

    // Write phase: atomic writes; on failure roll back earlier files.
    let mut done: Vec<(String, Option<String>)> = Vec::new();
    let mut write_result: Result<(), String> = Ok(());
    for file in &changed {
        let path = targets
            .get(file)
            .ok_or_else(|| format!("{file}: hedef yol bulunamadı"))?;
        let final_content = working.get(file).cloned().flatten();
        let step = match final_content {
            Some(content) => {
                if originals.get(file).cloned().flatten().is_none() {
                    if let Some(parent) = path.parent() {
                        std::fs::create_dir_all(parent)
                            .map_err(|e| format!("{}: {e}", parent.display()))?;
                    }
                }
                crate::commands::write_text_atomically(path, &content)
            }
            None => match std::fs::remove_file(path) {
                Ok(()) => Ok(()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(e) => Err(format!("{}: {e}", path.display())),
            },
        };
        if let Err(error) = step {
            write_result = Err(format!("{file}: {error}"));
            break;
        }
        done.push((file.clone(), originals.get(file).cloned().flatten()));
    }
    if let Err(error) = write_result {
        let mut rollback_errors: Vec<String> = Vec::new();
        for (file, original) in done.iter().rev() {
            let Some(path) = targets.get(file) else {
                continue;
            };
            let result = match original {
                Some(content) => crate::commands::write_text_atomically(path, content),
                None => match std::fs::remove_file(path) {
                    Ok(()) => Ok(()),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                    Err(e) => Err(format!("{}: {e}", path.display())),
                },
            };
            if let Err(e) = result {
                rollback_errors.push(format!("{file}: {e}"));
            }
        }
        // Remove backup files created for the failed batch (manifest untouched).
        for entry in &new_backups {
            let bp = root.join(entry.backup.replace('/', std::path::MAIN_SEPARATOR_STR));
            let _ = std::fs::remove_file(bp);
        }
        if rollback_errors.is_empty() {
            return Err(format!(
                "kaydetme başarısız ({error}); önceki dosyalar geri yazıldı, disk değişmedi"
            ));
        }
        return Err(format!(
            "kaydetme başarısız ({error}); geri yazma sorunları: {}",
            rollback_errors.join("; ")
        ));
    }

    if !new_backups.is_empty() {
        if let Err(e) = save_manifest(root, &manifest) {
            warnings.push(format!("yedek manifest yazılamadı: {e}"));
        }
    }

    let mut files_out: Vec<TableSavedFileOut> = Vec::new();
    for file in &order {
        let original = originals.get(file).cloned().flatten();
        let after = working.get(file).cloned().flatten();
        let backup = new_backups
            .iter()
            .find(|entry| &entry.file == file)
            .map(|entry| entry.backup.clone());
        files_out.push(TableSavedFileOut {
            file: file.clone(),
            changed: working.get(file) != originals.get(file),
            after_hash: after.as_deref().map(content_hash),
            before_exists: original.is_some(),
            before_content: original,
            backup,
        });
    }
    Ok(TableApplyOut {
        files: files_out,
        warnings,
    })
}

/// Lists the Record Workshop backup manifest (`manifest.json` absent = empty).
pub(crate) fn table_backups_inner(root: &Path) -> Result<TableBackupsOut, String> {
    if !root.is_dir() {
        return Err(format!("{} bir klasör değil", root.display()));
    }
    let manifest = load_manifest(root);
    Ok(TableBackupsOut {
        tool: BACKUP_TOOL.to_owned(),
        keep_per_file: BACKUP_KEEP,
        entries: manifest.entries,
    })
}

/// Writes real Table Editor answers for `examples/company` to `studio/.mock-fixtures/` so the
/// browser-only development mode (`npm run dev:mock`) shows true data. Run by hand:
/// `cargo test --manifest-path studio/src-tauri/Cargo.toml --lib dump_mock_fixtures -- --ignored`.
#[cfg(test)]
mod mock_fixtures {
    #[test]
    #[ignore = "writes development fixtures; run by hand"]
    fn dump_mock_fixtures() {
        let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let root = repo.join("examples/company");
        let out = repo.join("studio/.mock-fixtures");
        std::fs::create_dir_all(&out).unwrap();
        let project = super::table_project_records_inner(&root, None).expect("project records");
        std::fs::write(out.join("table_project_records.json"), serde_json::to_vec(&project).unwrap()).unwrap();
        for table in ["troops", "items", "party_templates", "parties", "factions", "skills", "scene_props", "quests"] {
            match super::table_atlas_records_inner(&root, table) {
                Ok(records) => std::fs::write(
                    out.join(format!("table_atlas_records.{table}.json")),
                    serde_json::to_vec(&records).unwrap(),
                )
                .unwrap(),
                Err(e) => eprintln!("{table}: {e}"),
            }
        }
        fn put<T: serde::Serialize>(out: &std::path::Path, name: &str, value: Result<T, String>) {
            match value {
                Ok(v) => std::fs::write(out.join(format!("{name}.json")), serde_json::to_vec(&v).unwrap()).unwrap(),
                Err(e) => eprintln!("{name}: {e}"),
            }
        }
        let r = root.to_string_lossy().into_owned();
        put(&out, "story_project_index", crate::story::story_project_index_inner(&r));
        put(&out, "story_native_dialogs", crate::story::story_native_dialogs_inner(Some(&root), None));
        put(&out, "story_native_menus", crate::story::story_native_menus_inner(Some(&root)));
        put(&out, "native_parties", super::native_parties_inner(&root));
        put(&out, "map_zones_load", crate::map_zones::load_map_zones_with_meta_inner(&root));
        put(&out, "map_doc_open", crate::map_doc::open_session_inner(&root));
        put(&out, "tweak_load", crate::tweak::tweak_load_at(&r, None));
        put(&out, "screen_project_screens", crate::screen::screen_project_inner(&r));
        put(&out, "screen_backups", crate::screen::screen_backups_inner(&r, None));
        if let Some(map) = crate::map_terrain::find_map_txt(Some(&root)) {
            put(&out, "read_map_terrain", crate::map_terrain::render_map_txt(&map, true));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_project(tag: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "uw-table-records-test-{}-{tag}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("features")).unwrap();
        std::fs::write(
            root.join("main.uw"),
            "fn main() {}\n",
        )
        .unwrap();
        std::fs::write(
            root.join("features").join("demo.uw"),
            "new troop guard_one like swadian_recruit {\n  name \"Guard One\"\n  level 9\n}\n\n\
             override troop.swadian_crossbowman {\n  name \"Elite Guard\"\n}\n\n\
             new item test_sword like practice_sword {\n  name = \"Test Sword\"\n}\n\n\
             new troop knight_one like swadian_knight {\n  attributes = { strength = 11, agility = 7, intelligence = 9, charisma = 9, level = 5 }\n}\n",
        )
        .unwrap();
        root
    }

    #[test]
    fn reads_new_and_override_records_with_schema_fields() {
        let root = temp_project("read");
        let out = table_project_records_inner(&root, None).expect("project records read");

        let troops = out.tables.get("troops").unwrap_or_else(|| {
            panic!(
                "troops table present (tables: {:?}, warnings: {:?}, atlas_found: {})",
                out.tables.keys().collect::<Vec<_>>(),
                out.warnings,
                out.atlas_found
            )
        });
        assert_eq!(troops.len(), 3);

        let guard = troops.iter().find(|r| r.id == "guard_one").expect("guard_one");
        assert_eq!(guard.kind, "troop");
        assert_eq!(guard.mode, "new");
        assert_eq!(guard.like.as_deref(), Some("swadian_recruit"));
        assert_eq!(guard.file, "features/demo.uw");
        let name = guard.fields.iter().find(|f| f.name == "name").expect("name field");
        assert!(name.written);
        assert_eq!(name.text, "\"Guard One\"");
        assert_eq!(name.value, Json::String("Guard One".to_owned()));
        let attributes = guard
            .fields
            .iter()
            .find(|f| f.name == "attributes")
            .expect("attributes field");
        assert!(attributes.written, "a written part marks its bits field written");
        assert!(
            attributes.text.contains("level 9"),
            "bits text carries the written part: {}",
            attributes.text
        );

        let over = troops
            .iter()
            .find(|r| r.id == "swadian_crossbowman")
            .expect("override record");
        assert_eq!(over.mode, "override");
        let over_name = over.fields.iter().find(|f| f.name == "name").expect("name field");
        assert!(over_name.written);
        assert_eq!(over_name.text, "\"Elite Guard\"");

        let items = out.tables.get("items").expect("items table present");
        let sword = items.iter().find(|r| r.id == "test_sword").expect("test_sword");
        let sword_name = sword.fields.iter().find(|f| f.name == "name").expect("name field");
        assert!(sword_name.written);
        assert_eq!(sword_name.text, "\"Test Sword\"");

        // Schema descriptors ride along for the panel's table picker.
        let troops_schema = out.schemas.iter().find(|s| s.table == "troops").expect("troops schema");
        assert_eq!(troops_schema.fields[0].name, "id");

        if out.atlas_found {
            // Inherited decode: swadian_recruit's packed attributes arrive
            // typed (a number), and validation found nothing to refuse.
            assert!(attributes.value.is_number(), "decoded attributes: {}", attributes.value);
            assert!(guard.error.is_none(), "guard validation: {:?}", guard.error);
        } else {
            assert!(
                out.warnings.iter().any(|w| w.contains("Atlas")),
                "degrade warning present: {:?}",
                out.warnings
            );
        }

        let _ = std::fs::remove_dir_all(&root);
    }

    fn save_fields(
        root: &Path,
        mode: &str,
        kind: &str,
        id: &str,
        fields: &[(&str, &str)],
    ) -> Result<String, String> {
        let fields: Vec<TableSaveFieldIn> = fields
            .iter()
            .map(|(name, text)| TableSaveFieldIn {
                name: (*name).to_owned(),
                text: (*text).to_owned(),
            })
            .collect();
        table_save_record_fields_inner(root, "features/demo.uw", mode, kind, id, &fields)
    }

    fn demo_text(root: &Path) -> String {
        std::fs::read_to_string(root.join("features").join("demo.uw")).unwrap()
    }

    /// Saves validate through the atlas (`patch_*` needs it), so save tests
    /// skip honestly on atlas-less machines instead of failing red.
    fn atlas_or_skip(root: &Path) -> bool {
        if find_atlas(root).is_none() {
            eprintln!("skipped: no atlas reachable from {root:?}");
            false
        } else {
            true
        }
    }

    #[test]
    fn save_splices_values_and_refusals_write_nothing() {
        // Legacy spelling value splice (`name "..."`), read back typed.
        let root = temp_project("save");
        if !atlas_or_skip(&root) {
            return;
        }
        save_fields(&root, "new", "troop", "guard_one", &[("name", "\"Guard Two\"")])
            .expect("name save");
        let text = demo_text(&root);
        assert!(text.contains("\"Guard Two\""), "{text}");
        assert!(!text.contains("\"Guard One\""), "{text}");
        let read = table_project_records_inner(&root, None).expect("read back");
        let guard = read.tables["troops"]
            .iter()
            .find(|r| r.id == "guard_one")
            .expect("guard_one after save");
        let name = guard.fields.iter().find(|f| f.name == "name").expect("name field");
        assert_eq!(name.value, Json::String("Guard Two".to_owned()));
        let _ = std::fs::remove_dir_all(&root);

        // Packed part written as its own legacy line.
        let root = temp_project("save");
        save_fields(&root, "new", "troop", "guard_one", &[("level", "12")]).expect("level save");
        assert!(demo_text(&root).contains("level 12"), "{}", demo_text(&root));
        let _ = std::fs::remove_dir_all(&root);

        // `=` spelling value splice.
        let root = temp_project("save");
        save_fields(&root, "new", "item", "test_sword", &[("name", "\"Test Sword 2\"")])
            .expect("item name save");
        assert!(demo_text(&root).contains("name = \"Test Sword 2\""), "{}", demo_text(&root));
        let _ = std::fs::remove_dir_all(&root);

        // Struct part splice inside `attributes = { … }`.
        let root = temp_project("save");
        save_fields(&root, "new", "troop", "knight_one", &[("strength", "13")])
            .expect("struct part save");
        let text = demo_text(&root);
        assert!(text.contains("strength = 13"), "{text}");
        assert!(!text.contains("strength = 11"), "{text}");
        let _ = std::fs::remove_dir_all(&root);

        // Struct part insert (new part inside the braces).
        let root = temp_project("save");
        save_fields(&root, "new", "troop", "knight_one", &[("charisma", "9")])
            .expect("struct part insert");
        assert!(demo_text(&root).contains("charisma = 9"), "{}", demo_text(&root));
        let _ = std::fs::remove_dir_all(&root);

        // Whole bits field splice with a struct text.
        let root = temp_project("save");
        save_fields(
            &root,
            "new",
            "troop",
            "knight_one",
            &[("attributes", "{strength = 15, agility = 7, intelligence = 9, charisma = 9, level = 5}")],
        )
        .expect("whole bits save");
        assert!(demo_text(&root).contains("strength = 15"), "{}", demo_text(&root));
        let _ = std::fs::remove_dir_all(&root);

        // Inserting a not-yet-written field into a legacy declaration.
        let root = temp_project("save");
        save_fields(&root, "new", "troop", "guard_one", &[("plural_name", "\"Guard Ones\"")])
            .expect("insert save");
        assert!(demo_text(&root).contains("plural_name"), "{}", demo_text(&root));
        let _ = std::fs::remove_dir_all(&root);

        // Override body value splice.
        let root = temp_project("save");
        save_fields(
            &root,
            "override",
            "troop",
            "swadian_crossbowman",
            &[("name", "\"Elite Guard 2\"")],
        )
        .expect("override save");
        assert!(demo_text(&root).contains("\"Elite Guard 2\""), "{}", demo_text(&root));
        let _ = std::fs::remove_dir_all(&root);

        // Refusals write nothing: unknown declaration, invalid value.
        let root = temp_project("save");
        let before = demo_text(&root);
        assert!(save_fields(&root, "new", "troop", "no_such_troop", &[("name", "\"X\"")]).is_err());
        assert_eq!(demo_text(&root), before);
        assert!(save_fields(&root, "new", "troop", "guard_one", &[("no_such_field", "5")]).is_err());
        assert_eq!(demo_text(&root), before);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Shape-B (old-syntax `mod` main.uw): feature records the core parser
    /// reads still list, and the scope warning names the folder honestly.
    #[test]
    fn old_syntax_folder_lists_feature_records_with_scope_warning() {
        let root = std::env::temp_dir().join(format!(
            "uw-table-records-test-{}-shapeb",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("features")).unwrap();
        std::fs::write(root.join("main.uw"), "mod test_mod\n").unwrap();
        std::fs::write(
            root.join("features").join("demo.uw"),
            "new troop guard_one like swadian_recruit {\n  name \"Guard One\"\n  level 9\n}\n\n\
             override troop.swadian_crossbowman {\n  name \"Elite Guard\"\n}\n",
        )
        .unwrap();
        let out = table_project_records_inner(&root, Some("troops")).expect("shape-B read");
        assert!(!out.core_project);
        assert!(
            out.warnings.iter().any(|w| w.contains("shape-B")),
            "{:?}",
            out.warnings
        );
        let troops = out
            .tables
            .get("troops")
            .expect("feature records listed despite old-syntax main");
        let listed: Vec<String> = troops.iter().map(|r| format!("{}:{}", r.mode, r.id)).collect();
        assert!(listed.iter().any(|s| s == "new:guard_one"), "{listed:?}");
        assert!(
            listed.iter().any(|s| s == "override:swadian_crossbowman"),
            "{listed:?}"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A project whose `uw.toml` names another entry file (no `main.uw`) is a
    /// core project: its entry's records list first, like `main.uw`'s do.
    #[test]
    fn reads_records_of_a_uw_toml_entry_project() {
        let root = std::env::temp_dir().join(format!(
            "uw-table-records-test-{}-entry",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("lib")).unwrap();
        std::fs::write(root.join("uw.toml"), "entry = \"giris.uw\"\n").unwrap();
        std::fs::write(
            root.join("giris.uw"),
            "new troop entry_guard like swadian_recruit {\n  name \"Entry Guard\"\n}\n",
        )
        .unwrap();
        std::fs::write(
            root.join("lib").join("more.uw"),
            "new troop lib_guard like swadian_recruit {\n  name \"Lib Guard\"\n}\n",
        )
        .unwrap();
        assert!(is_core_project_folder(&root));
        let out = table_project_records_inner(&root, Some("troops")).expect("project records read");
        let troops = out.tables.get("troops").expect("troops table");
        let entry_rec = troops.iter().find(|r| r.id == "entry_guard").expect("entry record");
        assert_eq!(entry_rec.file, "giris.uw");
        let lib_rec = troops.iter().find(|r| r.id == "lib_guard").expect("lib record");
        assert_eq!(lib_rec.file, "lib/more.uw");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Folder layout is free: records at the root and under `a/b/` list and
    /// save; hidden folders (and the compiler's other skipped folders) stay
    /// invisible.
    #[test]
    fn reads_and_saves_records_in_any_project_folder() {
        let root = std::env::temp_dir().join(format!(
            "uw-table-records-test-{}-anywhere",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        for dir in ["a/b", ".hidden", "target", "std", "nested"] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
        }
        std::fs::write(root.join("main.uw"), "fn main() {}\n").unwrap();
        std::fs::write(
            root.join("root_records.uw"),
            "new troop root_guard like swadian_recruit {\n  name \"Root Guard\"\n}\n",
        )
        .unwrap();
        std::fs::write(
            root.join("a").join("b").join("deep.uw"),
            "new troop deep_guard like swadian_recruit {\n  name \"Deep Guard\"\n}\n",
        )
        .unwrap();
        std::fs::write(
            root.join(".hidden").join("secret.uw"),
            "new troop hidden_guard like swadian_recruit {\n  name \"Hidden Guard\"\n}\n",
        )
        .unwrap();
        std::fs::write(
            root.join("target").join("gen.uw"),
            "new troop target_guard like swadian_recruit {\n  name \"Target Guard\"\n}\n",
        )
        .unwrap();
        std::fs::write(
            root.join("std").join("own.uw"),
            "new troop std_guard like swadian_recruit {\n  name \"Std Guard\"\n}\n",
        )
        .unwrap();
        std::fs::write(root.join("nested").join("main.uw"), "fn main() {}\n").unwrap();
        std::fs::write(
            root.join("nested").join("inner.uw"),
            "new troop nested_guard like swadian_recruit {\n  name \"Nested Guard\"\n}\n",
        )
        .unwrap();

        let out = table_project_records_inner(&root, Some("troops")).expect("project records read");
        let troops = out.tables.get("troops").expect("troops table");
        let ids: Vec<&str> = troops.iter().map(|r| r.id.as_str()).collect();
        assert!(ids.contains(&"root_guard"), "{ids:?}");
        assert!(ids.contains(&"deep_guard"), "{ids:?}");
        assert!(!ids.contains(&"hidden_guard"), "{ids:?}");
        assert!(!ids.contains(&"target_guard"), "{ids:?}");
        assert!(!ids.contains(&"std_guard"), "{ids:?}");
        assert!(!ids.contains(&"nested_guard"), "{ids:?}");
        let root_rec = troops.iter().find(|r| r.id == "root_guard").unwrap();
        assert_eq!(root_rec.file, "root_records.uw");
        let deep_rec = troops.iter().find(|r| r.id == "deep_guard").unwrap();
        assert_eq!(deep_rec.file, "a/b/deep.uw");

        if atlas_or_skip(&root) {
            let root_edit = vec![TableSaveFieldIn {
                name: "name".to_owned(),
                text: "\"Root Guard 2\"".to_owned(),
            }];
            table_save_record_fields_inner(
                &root,
                "root_records.uw",
                "new",
                "troop",
                "root_guard",
                &root_edit,
            )
            .expect("root record save");
            let root_text = std::fs::read_to_string(root.join("root_records.uw")).unwrap();
            assert!(root_text.contains("\"Root Guard 2\""), "{root_text}");

            let deep_edit = vec![TableSaveFieldIn {
                name: "name".to_owned(),
                text: "\"Deep Guard 2\"".to_owned(),
            }];
            table_save_record_fields_inner(
                &root,
                "a/b/deep.uw",
                "new",
                "troop",
                "deep_guard",
                &deep_edit,
            )
            .expect("nested record save");
            let deep_text = std::fs::read_to_string(root.join("a").join("b").join("deep.uw"))
                .unwrap();
            assert!(deep_text.contains("\"Deep Guard 2\""), "{deep_text}");

            let reread =
                table_project_records_inner(&root, Some("troops")).expect("read back");
            for (id, expected) in [("root_guard", "Root Guard 2"), ("deep_guard", "Deep Guard 2")] {
                let rec = reread.tables["troops"]
                    .iter()
                    .find(|r| r.id == id)
                    .expect(id);
                let name = rec.fields.iter().find(|f| f.name == "name").expect("name field");
                assert_eq!(name.value, Json::String(expected.to_owned()));
            }
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Atlas Native parties carry world coordinates in kit-tuple slot 10
    /// (module_parties.py layout): Praven sits at (-96, 26.4).
    #[test]
    fn native_parties_read_atlas_coordinates() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        if find_atlas(&root).is_none() {
            return; // machine-local atlas; CI skips like the decompile smoke
        }
        let out = native_parties_inner(&root).expect("native parties");
        assert!(out.parties.len() > 200, "got {}", out.parties.len());
        let praven = out
            .parties
            .iter()
            .find(|p| p.id == "town_6")
            .expect("town_6 in atlas base");
        assert_eq!(praven.name, "Praven");
        assert_eq!(praven.kind, "town");
        assert!(!praven.system, "Praven is a visible settlement, not a system dummy");
        assert!((praven.x - -96.0).abs() < 0.001, "x={}", praven.x);
        assert!((praven.y - 26.4).abs() < 0.001, "y={}", praven.y);
        assert!(
            out.parties.iter().any(|p| p.system && p.name.starts_with("{!}")),
            "internal {{!}} engine placeholders must be flagged system=true"
        );
    }

    /// Real-data smoke: the decompile output the owner actually opens
    /// (Light & Darkness `uw/` folder) lists troops read-only. Skipped
    /// when the corpus folder is absent (CI): the path is machine-local.
    #[test]
    fn decompile_folder_lists_troops_read_only_when_present() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../warband-opensource-mods/Light&Darkness - Heroes of Calradia1.040 TR");
        if !root.is_dir() {
            return;
        }
        let out =
            table_project_records_inner(&root, Some("troops")).expect("decompile read");
        assert!(!out.core_project);
        let troops = out.tables.get("troops").expect("troops listed from decompile output");
        assert!(!troops.is_empty(), "L&D decompile has troops");
        assert!(troops.iter().all(|r| r.mode == "decompile"));
        let first = &troops[0];
        assert!(first.fields.iter().any(|f| f.name == "name"));
        assert!(first.fields.iter().any(|f| f.name == "attributes"));
    }

    /// Map Editor save path: a party's `initial_coordinates` tuple splice.
    #[test]
    fn save_updates_party_coordinates() {
        let root = std::env::temp_dir().join(format!(
            "uw-table-records-test-{}-party",
            std::process::id()
        ));
        if !atlas_or_skip(&root) {
            return;
        }
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("features")).unwrap();
        std::fs::write(root.join("main.uw"), "fn main() {}\n").unwrap();
        std::fs::write(
            root.join("features").join("party.uw"),
            "new party caravan_party like main_party {\n  initial_coordinates = (-95, 25)\n}\n",
        )
        .unwrap();

        let fields = vec![TableSaveFieldIn {
            name: "initial_coordinates".to_owned(),
            text: "(-90.5, 26.25)".to_owned(),
        }];
        table_save_record_fields_inner(
            &root,
            "features/party.uw",
            "new",
            "party",
            "caravan_party",
            &fields,
        )
        .expect("coordinate save");

        let text = std::fs::read_to_string(root.join("features").join("party.uw")).unwrap();
        assert!(text.contains("(-90.5, 26.25)"), "{text}");

        let read = table_project_records_inner(&root, Some("parties")).expect("read back");
        let party = read.tables["parties"]
            .iter()
            .find(|r| r.id == "caravan_party")
            .expect("caravan_party");
        let coords = party
            .fields
            .iter()
            .find(|f| f.name == "initial_coordinates")
            .expect("coordinates field");
        assert!(coords.written);
        assert_eq!(coords.text, "(-90.5, 26.25)");
        // Map Editor contract: `read_record_value` returns world units directly (NOT thousandths),
        // so the frontend must never divide `initial_coordinates` by 1000.
        if let Some(arr) = coords.value.as_array() {
            assert_eq!(arr.len(), 2);
            assert!((arr[0].as_f64().unwrap() - (-90.5)).abs() < 1e-6, "world X: {arr:?}");
            assert!((arr[1].as_f64().unwrap() - 26.25).abs() < 1e-6, "world Y: {arr:?}");
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Two part edits of one packed field in a single save combine into one
    /// splice (override whole-structure replacement; absent-pack insert).
    #[test]
    fn save_groups_packed_part_edits() {
        let root = std::env::temp_dir().join(format!(
            "uw-table-records-test-{}-grouped",
            std::process::id()
        ));
        if !atlas_or_skip(&root) {
            return;
        }
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("features")).unwrap();
        std::fs::write(root.join("main.uw"), "fn main() {}\n").unwrap();
        std::fs::write(
            root.join("features").join("demo.uw"),
            "new troop guard_one like swadian_recruit {\n  name \"Guard One\"\n}\n\n\
             override troop.swadian_knight {\n  attributes {strength 10, agility 7, intelligence 9, charisma 9, level 5}\n}\n",
        )
        .unwrap();

        // Override: two parts of the same packed field in one save.
        save_fields(
            &root,
            "override",
            "troop",
            "swadian_knight",
            &[("strength", "13"), ("agility", "8")],
        )
        .expect("grouped override part edits");
        let text = std::fs::read_to_string(root.join("features").join("demo.uw")).unwrap();
        assert!(text.contains("strength 13"), "{text}");
        assert!(text.contains("agility 8"), "{text}");
        assert_eq!(text.matches("attributes").count(), 1, "{text}");

        // New record, pack absent: all five parts in one save insert ONE
        // complete attributes field (a partial struct is refused upstream).
        save_fields(
            &root,
            "new",
            "troop",
            "guard_one",
            &[
                ("strength", "11"),
                ("agility", "9"),
                ("intelligence", "12"),
                ("charisma", "10"),
                ("level", "20"),
            ],
        )
        .expect("grouped absent-pack insert");
        let text = std::fs::read_to_string(root.join("features").join("demo.uw")).unwrap();
        assert_eq!(text.matches("attributes").count(), 2, "{text}");
        assert!(text.contains("strength"), "{text}");
        assert!(text.contains("agility"), "{text}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn record_milli_matches_compiler_layout() {
        // Same thousandths spelling the compiler's record layer writes.
        assert_eq!(record_milli(9000), "9");
        assert_eq!(record_milli(1250), "1.25");
        assert_eq!(record_milli(-500), "-0.5");
        assert_eq!(record_milli(0), "0");
    }

    #[test]
    fn save_single_party_icon_part_keeps_inherited_flags() {
        let root = std::env::temp_dir().join(format!(
            "uw-table-records-test-{}-party-icon",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        if !atlas_or_skip(&root) {
            return;
        }
        std::fs::create_dir_all(root.join("features")).unwrap();
        std::fs::write(root.join("main.uw"), "import demo\n").unwrap();
        std::fs::write(
            root.join("features/demo.uw"),
            "new party.test_hub like town_1 {\n  name = \"Test Hub\"\n  initial_coordinates = (-50, 20)\n}\n",
        )
        .unwrap();

        save_fields(&root, "new", "party", "test_hub", &[("icon", "map_icon.town_desert")])
            .expect("single icon part save must not synthesize partial party_flags struct");
        let text = std::fs::read_to_string(root.join("features/demo.uw")).unwrap();
        assert!(text.contains("icon = map_icon.town_desert"), "{text}");
        assert!(!text.contains("party_flags"), "must not overwrite whole party_flags: {text}");
        let _ = std::fs::remove_dir_all(&root);
    }

    fn change(op: &str, file: &str, expected: Option<&str>) -> TableChangeIn {
        TableChangeIn {
            op: op.to_owned(),
            file: file.to_owned(),
            expected_hash: expected.map(str::to_owned),
            mode: None,
            kind: None,
            id: None,
            like: None,
            fields: Vec::new(),
            field: None,
            content: None,
        }
    }

    fn field(name: &str, text: &str) -> TableSaveFieldIn {
        TableSaveFieldIn {
            name: name.to_owned(),
            text: text.to_owned(),
        }
    }

    #[test]
    fn workshop_schema_dto_carries_flags_defaults_and_hashes() {
        let root = temp_project("schema-dto");
        let out = table_project_records_inner(&root, Some("troops")).expect("records");
        let troops = out.schemas.iter().find(|s| s.table == "troops").expect("troops schema");
        assert_eq!(troops.kind, "troop");
        assert_eq!(troops.id_prefix, "trp_");
        assert!(troops.list);
        let flags = troops.fields.iter().find(|f| f.name == "troop_flags").unwrap();
        assert_eq!(flags.zero.as_deref(), Some("tf_male"));
        assert_eq!(flags.default, Json::from(0));
        assert!(!flags.required);
        let attributes = troops.fields.iter().find(|f| f.name == "attributes").unwrap();
        assert_eq!(attributes.parts.len(), 5);
        assert!(attributes.required, "attributes has no schema default");
        let name = troops.fields.iter().find(|f| f.name == "name").unwrap();
        assert!(name.required);
        assert!(!out.file_hashes.is_empty(), "file hashes are returned for TOCTOU");
        assert!(out.file_hashes.contains_key("features/demo.uw"));
        if out.atlas_found {
            assert!(
                flags
                    .flag_constants
                    .iter()
                    .any(|c| c.name == "tf_female" && c.bit == Some(0)),
                "tf_female is bit 0: {:?}",
                flags.flag_constants
            );
            assert!(
                flags
                    .flag_constants
                    .iter()
                    .any(|c| c.name == "tf_guarantee_armor" && c.bit.is_some()),
                "guarantee constants are expanded from the atlas"
            );
            // The base-record command returns schema-typed fields for + Yeni.
            let base = table_base_record_inner(&root, "troops", "swadian_recruit").expect("base");
            assert_eq!(base.mode, "native");
            assert!(base.error.is_none(), "{:?}", base.error);
            let base_name = base.fields.iter().find(|f| f.name == "name").unwrap();
            assert!(base_name.value.is_string() || !base_name.text.is_empty());
            assert!(base.fields.iter().any(|f| f.name == "attributes"));
            let all = table_atlas_records_inner(&root, "factions").expect("atlas records");
            assert!(all.len() > 10, "factions decoded: {}", all.len());
            // Item schema (S07): 10 fields, 15 packed stats, selectable enum groups.
            let items = out.schemas.iter().find(|s| s.table == "items").expect("items schema");
            assert_eq!(items.kind, "item");
            assert_eq!(items.id_prefix, "itm_");
            assert!(items.list);
            assert_eq!(items.fields.len(), 10);
            let stats = items.fields.iter().find(|f| f.name == "item_stats").unwrap();
            assert_eq!(stats.parts.len(), 15);
            let flags = items.fields.iter().find(|f| f.name == "item_flags").unwrap();
            assert_eq!(flags.enums.len(), 2);
            assert_eq!(flags.enums[0].prefix, "itp_type_");
            assert_eq!(flags.enums[0].options.len(), 20, "20 kit item types: {:?}", flags.enums[0].options);
            assert!(flags.enums[0].options.iter().any(|o| o.name == "itp_type_one_handed_wpn" && o.value == Some(2)));
            assert!(flags.enums[1].options.iter().any(|o| o.name == "itp_force_attach_left_hand" && o.value == Some(256)));
            assert!(flags.enums[1].options.iter().any(|o| o.name == "itp_attach_armature" && o.value == Some(3840)));
            let caps = items.fields.iter().find(|f| f.name == "item_capabilities").unwrap();
            assert_eq!(caps.enums.len(), 3);
            assert!(caps.enums[0].options.iter().any(|o| o.name == "itcf_throw_knife"));
            assert!(caps.enums[1].options.iter().any(|o| o.name == "itcf_carry_kite_shield"));
            assert!(caps.enums[2].options.iter().any(|o| o.name == "itcf_reload_pistol"));
            let meshes = items.fields.iter().find(|f| f.name == "meshes").unwrap();
            assert_eq!(meshes.default, Json::from(Vec::<Json>::new()));
            let modifiers = items.fields.iter().find(|f| f.name == "modifier_bits").unwrap();
            assert_eq!(modifiers.default, Json::from(0));
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn workshop_item_apply_edits_roundtrips_and_restores() {
        let root = temp_project("item-apply");
        if !atlas_or_skip(&root) {
            return;
        }
        let demo = "features/demo.uw";
        let original = demo_text(&root);
        let hash0 = content_hash(&original);

        let stats = "{head_armor 0, body_armor 0, leg_armor 0, weight 6, difficulty 0, \
                     hit_points 0, swing_damage 28, swing_damage_type 0, thrust_damage 0, \
                     thrust_damage_type 1, weapon_length 100, speed_rating 99, shoot_speed 0, \
                     max_ammo 0, abundance 0}";
        // Edit typed fields of an existing like-copy (same mesh tuple count as its base).
        let mut edit = change("edit", demo, Some(&hash0));
        edit.mode = Some("new".to_owned());
        edit.kind = Some("item".to_owned());
        edit.id = Some("test_sword".to_owned());
        edit.fields = vec![
            field("name", "\"Iron Sword\""),
            field("meshes", "[(\"iron_sword_01\", 1)]"),
            field("item_flags", "[itp_type_one_handed_wpn, itp_primary, itp_merchandise]"),
            field("item_capabilities", "[itcf_thrust_onehanded, itcf_force_64_bits]"),
            field("value", "350"),
            field("item_stats", stats),
            field("modifier_bits", "[imodbit_rusty, imodbit_chipped]"),
        ];
        let applied = table_apply_changes_inner(&root, &[edit], "test-item-edit").expect("item edit");
        let changed = &applied.files[0];
        assert!(changed.changed);
        let after = demo_text(&root);
        assert!(after.contains("\"Iron Sword\""), "{after}");
        assert!(after.contains("iron_sword_01"), "{after}");
        let read = table_project_records_inner(&root, Some("items")).expect("read items");
        let rec = read.tables["items"].iter().find(|r| r.id == "test_sword").expect("test_sword");
        assert!(rec.error.is_none(), "{:?}", rec.error);
        let field_text = |name: &str| {
            rec.fields.iter().find(|f| f.name == name).map(|f| f.text.clone()).unwrap_or_default()
        };
        assert_eq!(field_text("name"), "\"Iron Sword\"");
        assert!(field_text("meshes").contains("iron_sword_01"));
        assert!(field_text("item_flags").contains("itp_merchandise"));
        assert!(field_text("item_stats").contains("weight 6"));
        assert!(field_text("modifier_bits").contains("imodbit_rusty"));

        // Undo the item edit through restore: exact original bytes return.
        let mut restore = change("restore", demo, changed.after_hash.as_deref());
        restore.content = Some(original.clone());
        table_apply_changes_inner(&root, &[restore], "test-item-undo").expect("item undo");
        assert_eq!(demo_text(&root), original);

        // From-scratch item (`like none`): multi-mesh list + sold_in + every typed field.
        let mut create = change("create", demo, Some(&hash0));
        create.mode = Some("new".to_owned());
        create.kind = Some("item".to_owned());
        create.id = Some("scratch_blade".to_owned());
        create.like = None;
        create.fields = vec![
            field("name", "\"Scratch Blade\""),
            field("meshes", "[(\"scratch_01\", 0), (\"scratch_02\", 1)]"),
            field("item_flags", "[itp_type_one_handed_wpn, itp_primary, itp_merchandise]"),
            field("item_capabilities", "[itcf_thrust_onehanded]"),
            field("value", "50"),
            field("item_stats", stats),
            field("modifier_bits", "[]"),
            field("sold_in", "[fac_kingdom_1]"),
        ];
        let applied = table_apply_changes_inner(&root, &[create], "test-item-create").expect("item create");
        let created = &applied.files[0];
        assert!(created.changed);
        let read = table_project_records_inner(&root, Some("items")).expect("read scratch");
        let scratch = read.tables["items"].iter().find(|r| r.id == "scratch_blade").expect("scratch_blade");
        assert!(scratch.error.is_none(), "{:?}", scratch.error);
        let scratch_text = |name: &str| {
            scratch.fields.iter().find(|f| f.name == name).map(|f| f.text.clone()).unwrap_or_default()
        };
        assert!(scratch_text("meshes").contains("scratch_01") && scratch_text("meshes").contains("scratch_02"));
        assert!(scratch_text("item_flags").contains("itp_merchandise"));
        assert!(scratch_text("sold_in").contains("fac_kingdom_1"));
        assert!(demo_text(&root).contains("new item scratch_blade like none"));
        let mut restore2 = change("restore", demo, created.after_hash.as_deref());
        restore2.content = Some(original.clone());
        table_apply_changes_inner(&root, &[restore2], "test-item-create-undo").expect("item create undo");
        assert_eq!(demo_text(&root), original);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn workshop_apply_creates_edits_clears_backups_restores_and_prunes() {
        let root = temp_project("workshop-apply");
        if !atlas_or_skip(&root) {
            return;
        }
        let demo = "features/demo.uw";
        let original = demo_text(&root);
        let hash0 = content_hash(&original);

        // 1) Create a new troop appended to the file (addressed by its id later).
        let mut create = change("create", demo, Some(&hash0));
        create.mode = Some("new".to_owned());
        create.kind = Some("troop".to_owned());
        create.id = Some("road_warden_test".to_owned());
        create.like = Some("swadian_recruit".to_owned());
        create.fields = vec![field("name", "\"Road Warden\""), field("plural_name", "\"Road Wardens\"")];
        let applied = table_apply_changes_inner(&root, &[create], "test-create").expect("create");
        assert_eq!(applied.files.len(), 1);
        let created = &applied.files[0];
        assert!(created.changed);
        assert!(created.before_exists);
        assert_eq!(created.before_content.as_deref(), Some(original.as_str()));
        assert!(created.backup.is_some(), "backup recorded");
        assert!(root.join(created.backup.as_deref().unwrap()).is_file());
        let after_create = demo_text(&root);
        assert!(after_create.contains("new troop road_warden_test like swadian_recruit {"));
        assert!(after_create.contains("\"Road Wardens\""));
        let hash1 = content_hash(&after_create);
        assert_eq!(created.after_hash.as_deref(), Some(hash1.as_str()));
        let read = table_project_records_inner(&root, Some("troops")).expect("read");
        let rec = read.tables["troops"]
            .iter()
            .find(|r| r.id == "road_warden_test")
            .expect("new record listed");
        assert_eq!(rec.mode, "new");
        assert_eq!(rec.like.as_deref(), Some("swadian_recruit"));
        assert!(rec.error.is_none(), "{:?}", rec.error);

        // 2) Edit two fields of the new record.
        let mut edit = change("edit", demo, Some(&hash1));
        edit.mode = Some("new".to_owned());
        edit.kind = Some("troop".to_owned());
        edit.id = Some("road_warden_test".to_owned());
        edit.fields = vec![field("name", "\"Road Warden 2\""), field("level", "7")];
        let applied = table_apply_changes_inner(&root, &[edit], "test-edit").expect("edit");
        let after_edit = demo_text(&root);
        assert!(after_edit.contains("\"Road Warden 2\""), "{after_edit}");
        assert!(after_edit.contains("level 7"), "{after_edit}");
        let hash2 = content_hash(&after_edit);
        assert_eq!(applied.files[0].after_hash.as_deref(), Some(hash2.as_str()));

        // 3) Clear a written field (returns to like base / Native value).
        let mut clear = change("clear", demo, Some(&hash2));
        clear.mode = Some("new".to_owned());
        clear.kind = Some("troop".to_owned());
        clear.id = Some("road_warden_test".to_owned());
        clear.field = Some("plural_name".to_owned());
        let applied = table_apply_changes_inner(&root, &[clear], "test-clear").expect("clear");
        let after_clear = demo_text(&root);
        assert!(!after_clear.contains("plural_name"), "{after_clear}");
        let read = table_project_records_inner(&root, Some("troops")).expect("read after clear");
        let rec = read.tables["troops"]
            .iter()
            .find(|r| r.id == "road_warden_test")
            .unwrap();
        let plural = rec.fields.iter().find(|f| f.name == "plural_name").unwrap();
        assert!(!plural.written, "cleared field inherits again");
        let hash3 = content_hash(&after_clear);

        // 4) Restore (undo): write the previous exact content back.
        let mut restore = change("restore", demo, Some(&hash3));
        restore.content = Some(after_edit.clone());
        let restored = table_apply_changes_inner(&root, &[restore], "test-undo").expect("restore");
        assert_eq!(demo_text(&root), after_edit);
        assert_eq!(
            restored.files[0].after_hash.as_deref(),
            Some(content_hash(&after_edit).as_str())
        );
        // Redo via restore to the cleared content.
        let mut redo = change("restore", demo, Some(&content_hash(&after_edit)));
        redo.content = Some(after_clear.clone());
        table_apply_changes_inner(&root, &[redo], "test-redo").expect("redo restore");
        assert_eq!(demo_text(&root), after_clear);

        // 5) TOCTOU: stale expected hash refuses and leaves the file untouched.
        let mut stale = change("edit", demo, Some(&hash0));
        stale.mode = Some("new".to_owned());
        stale.kind = Some("troop".to_owned());
        stale.id = Some("road_warden_test".to_owned());
        stale.fields = vec![field("name", "\"Stale\"")];
        assert!(table_apply_changes_inner(&root, &[stale], "test-stale").is_err());
        assert_eq!(demo_text(&root), after_clear);

        // 6) All-or-nothing: one valid edit + one invalid edit -> nothing written.
        let other_path = root.join("features").join("other.uw");
        let other_original = "new troop other_guard like swadian_recruit {\n  name \"Other\"\n}\n";
        std::fs::write(&other_path, other_original).unwrap();
        let mut good = change("edit", demo, Some(&content_hash(&after_clear)));
        good.mode = Some("new".to_owned());
        good.kind = Some("troop".to_owned());
        good.id = Some("road_warden_test".to_owned());
        good.fields = vec![field("name", "\"Would Be Lost\"")];
        let mut bad = change("edit", "features/other.uw", Some(&content_hash(other_original)));
        bad.mode = Some("new".to_owned());
        bad.kind = Some("troop".to_owned());
        bad.id = Some("other_guard".to_owned());
        bad.fields = vec![field("no_such_field", "5")];
        assert!(table_apply_changes_inner(&root, &[good, bad], "test-atomic").is_err());
        assert_eq!(demo_text(&root), after_clear, "valid file must not change");
        assert_eq!(std::fs::read_to_string(&other_path).unwrap(), other_original);

        // 7) Duplicate id across files and atlas collision are refused.
        let mut dup = change("create", "features/other.uw", Some(&content_hash(other_original)));
        dup.mode = Some("new".to_owned());
        dup.kind = Some("troop".to_owned());
        dup.id = Some("road_warden_test".to_owned());
        dup.like = Some("swadian_recruit".to_owned());
        dup.fields = vec![field("name", "\"Duplicate\"")];
        assert!(table_apply_changes_inner(&root, &[dup], "test-dup").is_err());
        let mut atlas_dup = change("create", "features/other.uw", Some(&content_hash(other_original)));
        atlas_dup.mode = Some("new".to_owned());
        atlas_dup.kind = Some("troop".to_owned());
        atlas_dup.id = Some("swadian_recruit".to_owned());
        atlas_dup.like = Some("swadian_knight".to_owned());
        atlas_dup.fields = vec![field("name", "\"Shadow\"")];
        assert!(table_apply_changes_inner(&root, &[atlas_dup], "test-atlas-dup").is_err());
        assert_eq!(std::fs::read_to_string(&other_path).unwrap(), other_original);

        // 8) New file via create, then restore delete and restore absent->content.
        let mut new_file = change("create", "features/fresh.uw", Some(ABSENT_HASH));
        new_file.mode = Some("new".to_owned());
        new_file.kind = Some("troop".to_owned());
        new_file.id = Some("fresh_guard".to_owned());
        new_file.like = Some("swadian_recruit".to_owned());
        new_file.fields = vec![field("name", "\"Fresh Guard\"")];
        let applied = table_apply_changes_inner(&root, &[new_file], "test-newfile").expect("new file");
        assert!(!applied.files[0].before_exists);
        assert!(applied.files[0].after_hash.is_some());
        let fresh_path = root.join("features").join("fresh.uw");
        let fresh_text = std::fs::read_to_string(&fresh_path).unwrap();
        assert!(fresh_text.contains("new troop fresh_guard like swadian_recruit {"));
        let fresh_hash = content_hash(&fresh_text);
        let mut delete = change("restore", "features/fresh.uw", Some(&fresh_hash));
        delete.content = None;
        let applied = table_apply_changes_inner(&root, &[delete], "test-delete").expect("delete");
        assert!(!fresh_path.exists());
        assert!(applied.files[0].after_hash.is_none());
        let mut recreate = change("restore", "features/fresh.uw", Some(ABSENT_HASH));
        recreate.content = Some(fresh_text.clone());
        table_apply_changes_inner(&root, &[recreate], "test-recreate").expect("recreate");
        assert_eq!(std::fs::read_to_string(&fresh_path).unwrap(), fresh_text);

        // 9) Backup rotation keeps the last 20 per file and the manifest lists them.
        let mut current = demo_text(&root);
        for n in 0..22 {
            let h = content_hash(&current);
            let mut e = change("edit", demo, Some(&h));
            e.mode = Some("new".to_owned());
            e.kind = Some("troop".to_owned());
            e.id = Some("road_warden_test".to_owned());
            e.fields = vec![field("name", &format!("\"Rotated {n}\""))];
            let out = table_apply_changes_inner(&root, &[e], "test-rotate").expect("rotate edit");
            current = demo_text(&root);
            assert!(out.files[0].changed);
        }
        let manifest = table_backups_inner(&root).expect("backups");
        assert_eq!(manifest.tool, BACKUP_TOOL);
        assert_eq!(manifest.keep_per_file, 20);
        let demo_backups = manifest.entries.iter().filter(|e| e.file == demo).count();
        assert_eq!(demo_backups, 20, "only the last 20 backups per file stay");
        for entry in &manifest.entries {
            assert!(
                root.join(entry.backup.replace('/', std::path::MAIN_SEPARATOR_STR)).is_file(),
                "manifest backup exists: {}",
                entry.backup
            );
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn workshop_apply_creates_empty_like_and_override_drafts() {
        let root = temp_project("workshop-empty");
        if !atlas_or_skip(&root) {
            return;
        }
        let demo = "features/demo.uw";
        let hash0 = content_hash(&demo_text(&root));
        // Empty body new … like native base is a valid copy (all fields inherited).
        let mut empty_new = change("create", demo, Some(&hash0));
        empty_new.mode = Some("new".to_owned());
        empty_new.kind = Some("troop".to_owned());
        empty_new.id = Some("empty_guard".to_owned());
        empty_new.like = Some("swadian_recruit".to_owned());
        let out = table_apply_changes_inner(&root, &[empty_new], "test-empty-new").expect("empty new");
        assert!(out.files[0].changed);
        let read = table_project_records_inner(&root, Some("troops")).expect("read");
        let rec = read.tables["troops"].iter().find(|r| r.id == "empty_guard").expect("listed");
        assert!(rec.error.is_none(), "{:?}", rec.error);
        assert_eq!(rec.like.as_deref(), Some("swadian_recruit"));
        // Override draft with one written field.
        let mut create_override = change("create", demo, Some(&out.files[0].after_hash.as_deref().unwrap()));
        create_override.mode = Some("override".to_owned());
        create_override.kind = Some("troop".to_owned());
        create_override.id = Some("swadian_knight".to_owned());
        create_override.fields = vec![field("name", "\"My Knight\"")];
        let out2 = table_apply_changes_inner(&root, &[create_override], "test-override").expect("override");
        assert!(out2.files[0].changed);
        let text = demo_text(&root);
        assert!(text.contains("override troop.swadian_knight {"), "{text}");
        let reread = table_project_records_inner(&root, Some("troops")).expect("read 2");
        let over = reread.tables["troops"].iter().find(|r| r.id == "swadian_knight").unwrap();
        assert_eq!(over.mode, "override");
        assert!(over.error.is_none(), "{:?}", over.error);
        // Creating a second override of the same Native troop is refused.
        let mut dup_override = change("create", demo, Some(&out2.files[0].after_hash.as_deref().unwrap()));
        dup_override.mode = Some("override".to_owned());
        dup_override.kind = Some("troop".to_owned());
        dup_override.id = Some("swadian_knight".to_owned());
        dup_override.fields = vec![field("name", "\"Second\"")];
        assert!(table_apply_changes_inner(&root, &[dup_override], "test-dup-override").is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn workshop_apply_rejects_unsafe_targets() {
        let root = temp_project("unsafe");
        for bad in ["../x.uw", "records/x.uw", ".hidden/x.uw", "target/x.uw", "x.txt", "C:/x.uw"] {
            let op = change("restore", bad, Some(ABSENT_HASH));
            assert!(
                table_apply_changes_inner(&root, &[op], "test").is_err(),
                "unsafe target accepted: {bad}"
            );
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    /// S08: every one of the 27 embedded schemas reaches the DTO with its
    /// fields, defaults and kit constants (including flags nested in
    /// `list:tuple:` and in `bits` parts), and the six special tables decode
    /// their Native bases the way the typed forms expect.
    #[test]
    fn workshop_s08_schema_dto_covers_27_tables_nested_flags_and_special_bases() {
        let root = temp_project("s08-schema");
        let out = table_project_records_inner(&root, None).expect("records");
        assert_eq!(out.schemas.len(), 27, "all 27 record schemas in the DTO");
        let expected = [
            ("animations", "animation", "anim_", 4),
            ("dialogs", "dialog", "", 7),
            ("factions", "faction", "fac_", 7),
            ("info_pages", "info_page", "ip_", 3),
            ("items", "item", "itm_", 10),
            ("map_icons", "map_icon", "icon_", 8),
            ("menus", "menu", "menu_", 6),
            ("meshes", "mesh", "mesh_", 12),
            ("mission_templates", "mission_template", "mst_", 6),
            ("music", "track", "track_", 4),
            ("particle_systems", "particle_system", "psys_", 24),
            ("parties", "party", "p_", 12),
            ("party_templates", "party_template", "pt_", 7),
            ("postfx_params", "postfx_param", "pfx_", 6),
            ("presentations", "presentation", "prsnt_", 4),
            ("quests", "quest", "qst_", 4),
            ("scene_props", "scene_prop", "spr_", 5),
            ("scenes", "scene", "scn_", 11),
            ("scripts", "script", "script_", 2),
            ("simple_triggers", "simple_trigger", "", 2),
            ("skills", "skill", "skl_", 5),
            ("skins", "skin", "", 18),
            ("sounds", "sound", "snd_", 3),
            ("strings", "string", "str_", 2),
            ("tableau_materials", "tableau_material", "tableau_", 10),
            ("triggers", "trigger", "", 5),
            ("troops", "troop", "trp_", 16),
        ];
        for (table, kind, prefix, fields) in expected {
            let schema = out
                .schemas
                .iter()
                .find(|s| s.table == table)
                .unwrap_or_else(|| panic!("schema {table} present"));
            assert_eq!(schema.kind, kind, "{table} kind");
            assert_eq!(schema.id_prefix, prefix, "{table} id_prefix");
            assert_eq!(schema.fields.len(), fields, "{table} field count");
        }
        if out.atlas_found {
            // Nested tuple flags: parties.stacks carries the pmf_ constants.
            let parties = out.schemas.iter().find(|s| s.table == "parties").unwrap();
            let stacks = parties.fields.iter().find(|f| f.name == "stacks").unwrap();
            assert!(stacks.ty.starts_with("list:tuple:"), "{}", stacks.ty);
            assert!(
                stacks.flag_constants.iter().any(|c| c.name == "pmf_is_prisoner" && c.bit == Some(0)),
                "parties.stacks pmf constants: {:?}",
                stacks.flag_constants
            );
            // Bits-part flags: animations.animation_flags flags part.
            let animations = out.schemas.iter().find(|s| s.table == "animations").unwrap();
            let anim_flags = animations.fields.iter().find(|f| f.name == "animation_flags").unwrap();
            assert_eq!(anim_flags.parts.len(), 2);
            assert!(
                anim_flags.flag_constants.iter().any(|c| c.name.starts_with("acf_")),
                "animation_flags acf constants: {:?}",
                anim_flags.flag_constants
            );
            // Masked zero constants: skills base attributes include the zero name.
            let skills = out.schemas.iter().find(|s| s.table == "skills").unwrap();
            let skill_flags = skills.fields.iter().find(|f| f.name == "skill_flags").unwrap();
            assert_eq!(skill_flags.zero.as_deref(), Some("sf_base_att_str"));
            assert_eq!(skill_flags.enums.len(), 1);
            assert_eq!(skill_flags.enums[0].mask, Some(3));
            assert!(
                skill_flags.flag_constants.iter().any(|c| c.name == "sf_base_att_str"),
                "skill_flags constants: {:?}",
                skill_flags.flag_constants
            );
            assert!(
                skill_flags.enums[0].options.iter().any(|o| o.name == "sf_base_att_agi"),
                "skill base attribute options: {:?}",
                skill_flags.enums[0].options
            );

            // Native bases decode for every special table.
            let factions = table_base_record_inner(&root, "factions", "kingdom_1").expect("faction base");
            assert!(factions.error.is_none(), "{:?}", factions.error);
            let coherence = factions.fields.iter().find(|f| f.name == "coherence").unwrap();
            let coherence_num = coherence.value.as_f64().expect("coherence decoded number");
            assert!((coherence_num - 0.9).abs() < 1e-9, "coherence value {coherence_num}");
            assert_eq!(coherence.text, "0.9", "record text keeps decimals, not thousandths");
            let flags = factions.fields.iter().find(|f| f.name == "faction_flags").unwrap();
            assert!(flags.text.contains("always_hide_label"), "{}", flags.text);
            let relations = factions.fields.iter().find(|f| f.name == "relations").unwrap();
            assert!(relations.text.contains("outlaws"), "{}", relations.text);

            let party = table_base_record_inner(&root, "parties", "main_party").expect("party base");
            assert!(party.error.is_none(), "{:?}", party.error);
            let coords = party.fields.iter().find(|f| f.name == "initial_coordinates").unwrap();
            assert!(coords.text.starts_with('('), "{}", coords.text);
            let stacks = party.fields.iter().find(|f| f.name == "stacks").unwrap();
            assert!(stacks.text.contains("trp_"), "{}", stacks.text);

            let template = table_base_record_inner(&root, "party_templates", "village_defenders")
                .expect("party template base");
            assert!(template.error.is_none(), "{:?}", template.error);
            let tstacks = template.fields.iter().find(|f| f.name == "stacks").unwrap();
            assert!(tstacks.text.contains('('), "raw stacks text: {}", tstacks.text);

            let skill = table_base_record_inner(&root, "skills", "trade").expect("skill base");
            assert!(skill.error.is_none(), "{:?}", skill.error);
            let sflags = skill.fields.iter().find(|f| f.name == "skill_flags").unwrap();
            assert!(sflags.text.contains("sf_base_att_"), "{}", sflags.text);

            let prop = table_base_record_inner(&root, "scene_props", "table_tavern").expect("prop base");
            assert!(prop.error.is_none(), "{:?}", prop.error);
            let prop_flags = prop.fields.iter().find(|f| f.name == "scene_prop_flags").unwrap();
            assert!(prop_flags.text.starts_with('['), "{}", prop_flags.text);

            let quest = table_base_record_inner(&root, "quests", "deliver_message").expect("quest base");
            assert!(quest.error.is_none(), "{:?}", quest.error);
            let qname = quest.fields.iter().find(|f| f.name == "quest_name").unwrap();
            assert!(!qname.text.is_empty());
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    /// S08: the six new special forms' schemas round-trip from scratch
    /// (`like none`), edit list fields, and undo via restore with exact bytes.
    #[test]
    fn workshop_s08_special_tables_create_edit_and_restore() {
        let root = temp_project("s08-special");
        if !atlas_or_skip(&root) {
            return;
        }
        let demo = "features/demo.uw";
        let original = demo_text(&root);
        let cases: Vec<(&str, &str, &str, Vec<TableSaveFieldIn>, Vec<TableSaveFieldIn>)> = vec![
            (
                "faction",
                "factions",
                "s08_fac",
                vec![
                    field("name", "\"S08 Faction\""),
                    field("faction_flags", "{always_hide_label 1, max_player_rating 10}"),
                    field("coherence", "0.5"),
                    field("relations", "[(\"kingdom_2\", -0.25), (\"kingdom_3\", 0.5)]"),
                    field("ranks", "[]"),
                ],
                vec![
                    field("name", "\"S08 Faction 2\""),
                    field("relations", "[(\"kingdom_2\", -0.25), (\"kingdom_3\", 0.5), (\"kingdom_4\", 0.1)]"),
                ],
            ),
            (
                "skill",
                "skills",
                "s08_skl",
                vec![
                    field("name", "\"S08 Skill\""),
                    field("skill_flags", "[sf_base_att_agi, sf_effects_party]"),
                    field("maximum_level", "12"),
                    field("description", "\"S08 description\""),
                ],
                vec![field("maximum_level", "15"), field("description", "\"S08 description 2\"")],
            ),
            (
                "quest",
                "quests",
                "s08_qst",
                vec![
                    field("quest_name", "\"S08 Quest\""),
                    field("quest_flags", "[qf_show_progression, qf_random_quest]"),
                    field("description", "\"Do the thing.\""),
                ],
                vec![field("quest_flags", "[qf_random_quest]"), field("description", "\"Do it.\"")],
            ),
            (
                "scene_prop",
                "scene_props",
                "s08_spr",
                vec![
                    field("scene_prop_flags", "[sokf_type_container, sokf_add_fire]"),
                    field("mesh_name", "\"table_tavern\""),
                    field("physics_object_name", "\"bo_table_tavern\""),
                    field("triggers", "[]"),
                ],
                vec![field("physics_object_name", "\"bo_table_tavern_2\"")],
            ),
            (
                "party_template",
                "party_templates",
                "s08_pt",
                vec![
                    field("name", "\"S08 Host\""),
                    field("party_flags", "{icon map_icon.town, flags [], carry_goods 0, carry_gold 0}"),
                    field("faction", "fac_kingdom_1"),
                    field("personality", "{courage 8, aggressiveness 4, banditness 0}"),
                    field("stacks", "[(25, 10, 20), (35, 4, 8, 1)]"),
                ],
                vec![field("stacks", "[(25, 10, 20), (35, 4, 8, 1), (36, 1, 2)]")],
            ),
            (
                "party",
                "parties",
                "s08_p",
                vec![
                    field("name", "\"S08 Party\""),
                    field("party_flags", "{icon map_icon.town, flags [], carry_goods 0, carry_gold 0}"),
                    field("menu", "none"),
                    field("party_template", "none"),
                    field("faction", "fac_kingdom_1"),
                    field("personality", "{courage 8, aggressiveness 4, banditness 0}"),
                    field("ai_behavior", "[ai_bhvr_hold]"),
                    field("ai_target", "none"),
                    field("initial_coordinates", "(17, 52.5)"),
                    field("stacks", "[(trp_player, 1, pf_label_small)]"),
                ],
                vec![
                    field("direction", "45"),
                    field("stacks", "[(trp_player, 1, pf_label_small), (trp_swadian_recruit, 2, pmf_is_prisoner)]"),
                ],
            ),
        ];
        let mut current = original.clone();
        let mut created_ids: Vec<(String, String)> = Vec::new();
        for (kind, table, id, fields, edit_fields) in &cases {
            let hash = content_hash(&current);
            let mut create = change("create", demo, Some(&hash));
            create.mode = Some("new".to_owned());
            create.kind = Some((*kind).to_owned());
            create.id = Some((*id).to_owned());
            create.like = None;
            create.fields = fields.clone();
            let applied = table_apply_changes_inner(&root, &[create], "s08-create")
                .unwrap_or_else(|e| panic!("create {kind} {id}: {e}"));
            current = demo_text(&root);
            assert_eq!(applied.files[0].after_hash.as_deref(), Some(content_hash(&current).as_str()));
            let read = table_project_records_inner(&root, Some(table)).expect("read created");
            let rec = read.tables[*table]
                .iter()
                .find(|r| r.id == *id)
                .unwrap_or_else(|| panic!("created {kind}.{id} listed"));
            assert!(rec.error.is_none(), "{kind}.{id} validation: {:?}", rec.error);
            created_ids.push(((*kind).to_owned(), (*id).to_owned()));

            // Edit the created record (including list-length changes on like none).
            let hash = content_hash(&current);
            let mut edit = change("edit", demo, Some(&hash));
            edit.mode = Some("new".to_owned());
            edit.kind = Some((*kind).to_owned());
            edit.id = Some((*id).to_owned());
            edit.fields = edit_fields.clone();
            table_apply_changes_inner(&root, &[edit], "s08-edit")
                .unwrap_or_else(|e| panic!("edit {kind} {id}: {e}"));
            current = demo_text(&root);
            let read = table_project_records_inner(&root, Some(table)).expect("read edited");
            let rec = read.tables[*table]
                .iter()
                .find(|r| r.id == *id)
                .unwrap_or_else(|| panic!("edited {kind}.{id} listed"));
            assert!(rec.error.is_none(), "{kind}.{id} after edit: {:?}", rec.error);
            let first_name = edit_fields[0].name.as_str();
            let written = rec.fields.iter().find(|f| f.name == first_name).unwrap();
            assert!(written.written, "{kind}.{id} edited field {first_name} written");
        }
        // Specific decoded checks on the last states.
        let read_parties = table_project_records_inner(&root, Some("parties")).expect("read parties");
        let party = read_parties.tables["parties"].iter().find(|r| r.id == "s08_p").unwrap();
        let dir = party.fields.iter().find(|f| f.name == "direction").unwrap();
        assert_eq!(dir.value.as_f64(), Some(45.0));
        let pstacks = party.fields.iter().find(|f| f.name == "stacks").unwrap();
        assert!(pstacks.text.contains("pmf_is_prisoner"), "{}", pstacks.text);
        let read_fac = table_project_records_inner(&root, Some("factions")).expect("read factions");
        let fac = read_fac.tables["factions"].iter().find(|r| r.id == "s08_fac").unwrap();
        let rel = fac.fields.iter().find(|f| f.name == "relations").unwrap();
        assert_eq!(rel.value.as_array().map(|a| a.len()), Some(3), "{}", rel.value);
        let read_pt = table_project_records_inner(&root, Some("party_templates")).expect("read templates");
        let pt = read_pt.tables["party_templates"].iter().find(|r| r.id == "s08_pt").unwrap();
        let pt_stacks = pt.fields.iter().find(|f| f.name == "stacks").unwrap();
        assert_eq!(pt_stacks.text.matches("(").count(), 3, "{}", pt_stacks.text);

        // Undo everything in one restore batch: exact original bytes return.
        let ops: Vec<TableChangeIn> = vec![{
            let mut restore = change("restore", demo, Some(&content_hash(&current)));
            restore.content = Some(original.clone());
            restore
        }];
        table_apply_changes_inner(&root, &ops, "s08-undo-all").expect("restore original");
        assert_eq!(demo_text(&root), original);
        let _ = created_ids;
        let _ = std::fs::remove_dir_all(&root);
    }

    /// S08: the remaining typed tables accept an empty `like <Native base>`
    /// copy, read back without a record-layer error and undo via restore.
    #[test]
    fn workshop_s08_remaining_tables_empty_like_roundtrip() {
        let root = temp_project("s08-other");
        if !atlas_or_skip(&root) {
            return;
        }
        let demo = "features/demo.uw";
        let original = demo_text(&root);
        let cases = [
            ("info_page", "info_pages", "s08_ip", "morale"),
            ("map_icon", "map_icons", "s08_icon", "player"),
            ("menu", "menus", "s08_menu", "start_game_0"),
            ("mesh", "meshes", "s08_mesh", "pic_bandits"),
            ("mission_template", "mission_templates", "s08_mst", "town_default"),
            ("track", "music", "s08_track", "bogus"),
            ("particle_system", "particle_systems", "s08_psys", "game_rain"),
            ("postfx_param", "postfx_params", "s08_pfx", "default"),
            ("presentation", "presentations", "s08_prsnt", "game_credits"),
            ("scene", "scenes", "s08_scn", "random_scene"),
            ("script", "scripts", "s08_script", "game_start"),
            ("sound", "sounds", "s08_snd", "click"),
            ("tableau_material", "tableau_materials", "s08_tableau", "game_character_sheet"),
        ];
        let mut current = original.clone();
        for (kind, table, id, base) in cases {
            let hash = content_hash(&current);
            let mut create = change("create", demo, Some(&hash));
            create.mode = Some("new".to_owned());
            create.kind = Some(kind.to_owned());
            create.id = Some(id.to_owned());
            create.like = Some(base.to_owned());
            create.fields = Vec::new();
            table_apply_changes_inner(&root, &[create], "s08-empty-like")
                .unwrap_or_else(|e| panic!("empty like {kind} {id} like {base}: {e}"));
            current = demo_text(&root);
            let read = table_project_records_inner(&root, Some(table)).expect("read created");
            let rec = read.tables[table]
                .iter()
                .find(|r| r.id == id)
                .unwrap_or_else(|| panic!("created {kind}.{id} listed"));
            assert!(rec.error.is_none(), "{kind}.{id}: {:?}", rec.error);
            assert_eq!(rec.like.as_deref(), Some(base));
        }
        let mut restore = change("restore", demo, Some(&content_hash(&current)));
        restore.content = Some(original.clone());
        table_apply_changes_inner(&root, &[restore], "s08-other-undo").expect("restore original");
        assert_eq!(demo_text(&root), original);
        let _ = std::fs::remove_dir_all(&root);
    }

    fn remove_change(op: &str, file: &str, hash: &str, mode: &str, kind: &str, id: &str) -> TableChangeIn {
        let mut op = change(op, file, Some(hash));
        op.mode = Some(mode.to_owned());
        op.kind = Some(kind.to_owned());
        op.id = Some(id.to_owned());
        op
    }

    /// S09: deleting a project `new` record removes only its declaration,
    /// records a backup, undo restores the exact file and redo removes it
    /// again; reverting an `override` declaration returns to Native. A file
    /// whose only declaration is deleted stays on disk (empty).
    #[test]
    fn workshop_s09_delete_new_and_revert_override_backup_restore() {
        let root = temp_project("s09-delete");
        if !atlas_or_skip(&root) {
            return;
        }
        let demo = "features/demo.uw";
        let original = demo_text(&root);
        let hash0 = content_hash(&original);

        // Delete a project `new` record.
        let del = remove_change("delete", demo, &hash0, "new", "troop", "guard_one");
        let out = table_apply_changes_inner(&root, &[del], "Kaydı sil").expect("delete new record");
        assert!(out.files[0].changed);
        assert!(out.files[0].before_exists);
        assert_eq!(out.files[0].before_content.as_deref(), Some(original.as_str()));
        assert!(out.files[0].backup.is_some(), "delete records a backup");
        assert!(root.join(out.files[0].backup.as_deref().unwrap()).is_file());
        let after_delete = demo_text(&root);
        assert!(!after_delete.contains("new troop guard_one"), "{after_delete}");
        assert!(after_delete.contains("override troop.swadian_crossbowman"), "{after_delete}");
        assert!(after_delete.contains("new item test_sword"), "{after_delete}");
        assert!(after_delete.contains("new troop knight_one"), "{after_delete}");
        let hash1 = content_hash(&after_delete);
        assert_eq!(out.files[0].after_hash.as_deref(), Some(hash1.as_str()));
        let read = table_project_records_inner(&root, Some("troops")).expect("read after delete");
        assert!(read.tables["troops"].iter().all(|r| r.id != "guard_one"));
        assert_eq!(read.tables["troops"].iter().filter(|r| r.mode == "new").count(), 1);
        assert!(read.tables["troops"].iter().any(|r| r.id == "swadian_crossbowman"));
        for rec in &read.tables["troops"] {
            assert!(rec.error.is_none(), "remaining record valid: {:?}", rec.error);
        }

        // Undo via restore writes the exact previous content back.
        let mut undo = change("restore", demo, Some(&hash1));
        undo.content = Some(original.clone());
        table_apply_changes_inner(&root, &[undo], "Kaydı geri al").expect("undo delete");
        assert_eq!(demo_text(&root), original);

        // Redo re-applies the delete op against the restored content.
        let redo = remove_change("delete", demo, &hash0, "new", "troop", "guard_one");
        table_apply_changes_inner(&root, &[redo], "Yinele").expect("redo delete");
        assert_eq!(demo_text(&root), after_delete);

        // Restore again, then revert an override to its Native definition.
        let mut undo2 = change("restore", demo, Some(&hash1));
        undo2.content = Some(original.clone());
        table_apply_changes_inner(&root, &[undo2], "Kaydı geri al").expect("undo delete 2");
        let rev = remove_change(
            "revert_override",
            demo,
            &hash0,
            "override",
            "troop",
            "swadian_crossbowman",
        );
        let out = table_apply_changes_inner(&root, &[rev], "Override'ı geri al")
            .expect("revert override");
        assert!(out.files[0].changed);
        assert!(out.files[0].backup.is_some(), "revert records a backup");
        assert!(root.join(out.files[0].backup.as_deref().unwrap()).is_file());
        let after_revert = demo_text(&root);
        assert!(!after_revert.contains("override troop.swadian_crossbowman"), "{after_revert}");
        assert!(after_revert.contains("new troop guard_one"), "{after_revert}");
        let read = table_project_records_inner(&root, Some("troops")).expect("read after revert");
        assert!(read.tables["troops"].iter().all(|r| r.id != "swadian_crossbowman"));
        assert!(read.tables["troops"].iter().all(|r| r.error.is_none()));
        let hash2 = content_hash(&after_revert);
        let mut undo3 = change("restore", demo, Some(&hash2));
        undo3.content = Some(original.clone());
        table_apply_changes_inner(&root, &[undo3], "Override geri almayı geri al")
            .expect("undo revert");
        assert_eq!(demo_text(&root), original, "override declaration restored");
        let reread = table_project_records_inner(&root, Some("troops")).expect("read restored");
        let over = reread.tables["troops"]
            .iter()
            .find(|r| r.id == "swadian_crossbowman")
            .expect("override back");
        assert_eq!(over.mode, "override");

        // File whose only declaration is deleted stays present (empty); undo restores.
        let only_path = root.join("features").join("only.uw");
        let only_original = "new troop lone_guard like swadian_recruit {\n  name \"Lone\"\n}\n";
        std::fs::write(&only_path, only_original).unwrap();
        let only_del = remove_change(
            "delete",
            "features/only.uw",
            &content_hash(only_original),
            "new",
            "troop",
            "lone_guard",
        );
        let out = table_apply_changes_inner(&root, &[only_del], "Kaydı sil").expect("delete lone");
        assert!(only_path.exists(), "source file itself is never deleted");
        assert_eq!(std::fs::read_to_string(&only_path).unwrap(), "");
        let mut only_undo = change("restore", "features/only.uw", out.files[0].after_hash.as_deref());
        only_undo.content = Some(only_original.to_owned());
        table_apply_changes_inner(&root, &[only_undo], "Kaydı geri al").expect("undo lone");
        assert_eq!(std::fs::read_to_string(&only_path).unwrap(), only_original);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// S09 guards: Native records are never deleted, override revert needs an
    /// override declaration, stale hashes refuse, duplicate declarations across
    /// files refuse, and a failing op in a batch leaves every file untouched.
    #[test]
    fn workshop_s09_delete_guards_toctou_and_atomic() {
        let root = temp_project("s09-guards");
        if !atlas_or_skip(&root) {
            return;
        }
        let demo = "features/demo.uw";
        let original = demo_text(&root);
        let hash0 = content_hash(&original);

        // Deleting an override (or Native) through `delete` is refused.
        let bad_override = remove_change("delete", demo, &hash0, "override", "troop", "swadian_crossbowman");
        let err = table_apply_changes_inner(&root, &[bad_override], "test").err().expect("override delete refused");
        assert!(err.contains("silinmez"), "{err}");
        // Native-only id is not a project new declaration.
        let native = remove_change("delete", demo, &hash0, "new", "troop", "swadian_knight");
        assert!(table_apply_changes_inner(&root, &[native], "test").is_err());
        // Revert requires mode override and an actual override declaration.
        let wrong_mode = remove_change("revert_override", demo, &hash0, "new", "troop", "guard_one");
        assert!(table_apply_changes_inner(&root, &[wrong_mode], "test").is_err());
        let not_override = remove_change("revert_override", demo, &hash0, "override", "troop", "guard_one");
        assert!(table_apply_changes_inner(&root, &[not_override], "test").is_err());
        let missing = remove_change("delete", demo, &hash0, "new", "troop", "no_such_troop");
        assert!(table_apply_changes_inner(&root, &[missing], "test").is_err());
        let unknown_kind = remove_change("delete", demo, &hash0, "new", "bogus", "guard_one");
        assert!(table_apply_changes_inner(&root, &[unknown_kind], "test").is_err());
        assert_eq!(demo_text(&root), original, "refusals write nothing");

        // TOCTOU: a stale content hash refuses.
        let stale = remove_change("delete", demo, &content_hash("stale"), "new", "troop", "guard_one");
        let err = table_apply_changes_inner(&root, &[stale], "test").err().expect("stale hash");
        assert!(err.contains("değiş"), "{err}");
        assert_eq!(demo_text(&root), original);

        // Batch atomicity: valid delete + invalid revert -> nothing written,
        // and no backup entries are added for the failed batch.
        let backups_before = table_backups_inner(&root).expect("backups").entries.len();
        let good = remove_change("delete", demo, &hash0, "new", "troop", "guard_one");
        let bad = remove_change("revert_override", demo, &hash0, "override", "troop", "knight_one");
        assert!(table_apply_changes_inner(&root, &[good, bad], "test-atomic").is_err());
        assert_eq!(demo_text(&root), original, "valid delete rolled back with batch");
        assert_eq!(
            table_backups_inner(&root).expect("backups after").entries.len(),
            backups_before,
            "failed batch leaves no backup manifest entries"
        );

        // A second declaration of the same kind.id in another file refuses removal.
        let dup_path = root.join("features").join("dup.uw");
        std::fs::write(
            &dup_path,
            "new troop guard_one like swadian_recruit {\n  name \"Dup\"\n}\n",
        )
        .unwrap();
        let ambiguous = remove_change("delete", demo, &hash0, "new", "troop", "guard_one");
        let err = table_apply_changes_inner(&root, &[ambiguous], "test-dup").err().expect("duplicate refuses");
        assert!(err.contains("başka bir dosyada"), "{err}");
        assert_eq!(demo_text(&root), original);
        let _ = std::fs::remove_dir_all(&root);
    }
}
