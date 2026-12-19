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
    TableFieldOut, TableInfoOut, TableProjectRecordsOut, TableRecordOut, TableSchemaFieldOut,
    TableSchemaPartOut,
};
use crate::table_schemas::{load_embedded_schemas, table_for_kind};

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

    let schema_infos: Vec<TableInfoOut> = schemas
        .iter()
        .map(|s| TableInfoOut {
            table: s.table.clone(),
            kind: s.kind.clone(),
            fields: s
                .fields
                .iter()
                .map(|f| TableSchemaFieldOut {
                    name: f.name.clone(),
                    ty: f.ty.clone(),
                    optional: f.optional,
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
                })
                .collect(),
        })
        .collect();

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
    })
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

    // Re-parse the candidate, then run the record layer's own validation.
    let reparsed = uw_core::parse(&stem, file, &candidate).map_err(|errors| match errors.first() {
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
                body_text.push_str(&record_value_text(&candidate, expr));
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
}
