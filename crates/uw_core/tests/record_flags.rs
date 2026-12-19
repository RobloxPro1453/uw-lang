//! Every `flags:` field of the 27 kit record schemas (DIL_V1 §12.1): a flag list written with
//! the kit's easy constant names (`troop.flag.hero`, `overlay.flag.read_only`, …) lowers to the
//! kit's record-text constant (`tf_hero`, `prsntf_read_only`, …). Covers the 22 top-level
//! `flags:` fields plus the 4 `flags:` parts packed inside `bits` fields.
//!
//! Before the fix the lowering passed the easy path through verbatim and the record layer's
//! `encode_flags` could not map it, so the build failed with E0218
//! (`troop_flags [troop.flag.hero]` is not a value …).

use std::collections::HashMap;
use std::path::PathBuf;

use serde_json::Value as Json;
use uw_atlas::schema::Schema;
use uw_atlas::Atlas;
use uw_core::lower::{lower, CoreData};
use uw_core::parse;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn kit_atlas() -> Atlas {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/atlas_kit.json");
    Atlas::from_path(path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

struct FlagConstant {
    easy: String,
    native: String,
    value: u128,
}

/// The easy-name → kit-constant map exactly as `lower::kit::kit_constant` builds it (last
/// occurrence wins), keeping only numeric single-bit flag/enum constants.
fn flag_constants() -> Vec<FlagConstant> {
    let path = repo_root().join("kit-meta").join("easy").join("constants.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let value: Json = serde_json::from_str(&text).expect("constants.json parses");
    let mut by_easy: HashMap<String, FlagConstant> = HashMap::new();
    for item in value.as_array().expect("constants array") {
        let Some(easy) = item.get("easy").and_then(Json::as_str) else { continue };
        let Some(native) = item.get("native").and_then(Json::as_str) else { continue };
        let value = item
            .get("value")
            .map(|v| v.to_string().parse::<u128>().unwrap_or(0))
            .unwrap_or(0);
        by_easy.insert(
            easy.to_owned(),
            FlagConstant { easy: easy.to_owned(), native: native.to_owned(), value },
        );
    }
    let mut out: Vec<FlagConstant> = by_easy.into_values().collect();
    out.sort_by(|a, b| a.easy.cmp(&b.easy));
    out
}

/// The `flags:` prefixes a type string names, including a flags tuple element nested inside a
/// list (`list:tuple:ref:troops,number_raw,flags:pmf_`).
fn flag_prefixes(ty: &str) -> Vec<&str> {
    let rest = ty.rsplit_once("flags:").unwrap_or_else(|| panic!("no flags: in {ty}")).1;
    if ty.starts_with("flags:") {
        rest.split(',').map(str::trim).filter(|p| !p.is_empty()).collect()
    } else {
        vec![rest.trim()]
    }
}

fn pick_flag<'a>(constants: &'a [FlagConstant], prefixes: &[&str], where_: &str) -> &'a FlagConstant {
    constants
        .iter()
        .find(|c| {
            c.value > 0
                && c.value.is_power_of_two()
                && prefixes.iter().any(|prefix| c.native.starts_with(prefix))
        })
        .unwrap_or_else(|| panic!("no single-bit kit constant for {where_} ({prefixes:?})"))
}

fn try_lower(src: &str, atlas: &Atlas) -> Result<uw_core::Lowered, Vec<uw_core::Error>> {
    let file = parse("main", "main.uw", src).map_err(|mut errors| {
        for error in &mut errors {
            error.file = "main".to_owned();
        }
        errors
    })?;
    let data = CoreData::builtin().expect("builtin core data");
    lower(&[file], atlas, &data)
}

#[test]
fn every_flags_field_of_the_27_tables_lowers_its_easy_constant_to_the_kit_constant() {
    let records_dir = repo_root().join("kit-meta").join("records");
    let mut paths: Vec<PathBuf> = std::fs::read_dir(&records_dir)
        .expect("kit-meta/records reads")
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| path.extension().is_some_and(|ext| ext == "toml"))
        .collect();
    paths.sort();
    let schemas: Vec<Schema> = paths
        .iter()
        .map(|path| Schema::from_path(path).unwrap_or_else(|e| panic!("{}: {e}", path.display())))
        .collect();
    assert_eq!(schemas.len(), 27, "the kit has 27 record tables");
    let by_table: HashMap<&str, &Schema> =
        schemas.iter().map(|schema| (schema.table.as_str(), schema)).collect();
    let atlas = kit_atlas();
    let constants = flag_constants();

    struct Case {
        where_: String,
        id: String,
        chosen: FlagConstant,
    }
    let mut source = String::new();
    let mut cases: Vec<Case> = Vec::new();
    let mut covered_tables: Vec<String> = Vec::new();
    for schema in &schemas {
        for field in &schema.fields {
            // A top-level `flags:` field, or a `flags:` part packed inside a `bits` field
            // (`animation_flags`, `party_flags`).
            let flags_part = field
                .parts
                .iter()
                .find(|part| part.ty.as_deref().is_some_and(|ty| ty.contains("flags:")));
            let direct_flags = field.ty.contains("flags:");
            let Some(flags_ty) = direct_flags.then_some(field.ty.as_str()).or(flags_part.and_then(|p| p.ty.as_deref())) else {
                continue;
            };
            if !covered_tables.contains(&schema.table) {
                covered_tables.push(schema.table.clone());
            }
            let where_ = if direct_flags {
                format!("{}.{}", schema.table, field.name)
            } else {
                format!("{}.{}.{}", schema.table, field.name, flags_part.expect("part").name)
            };
            let prefixes = flag_prefixes(flags_ty);
            let picked = pick_flag(&constants, &prefixes, &where_);
            let chosen = FlagConstant {
                easy: picked.easy.clone(),
                native: picked.native.clone(),
                value: picked.value,
            };
            let id = format!("uw_flags_probe_{}", cases.len());
            let expr = if direct_flags && field.ty.starts_with("flags:") {
                format!("[{}]", chosen.easy)
            } else if direct_flags {
                // `parties.stacks`: a tuple inside a record list is written as a named field set
                // (the kit's struct text); its fields are checked in tuple order.
                format!("[ {{ troop = troop.player, count = 1, flags = [{}] }} ]", chosen.easy)
            } else {
                // A packed `bits` field: write its parts by name, the flags part with the easy
                // constant; the other parts get a plain valid value.
                let mut pairs = Vec::new();
                for part in &field.parts {
                    let value = match part.ty.as_deref() {
                        Some(ty) if ty.starts_with("flags:") => format!("[{}]", chosen.easy),
                        Some(ty) if ty.starts_with("ref:") => {
                            let target = ty.trim_start_matches("ref:");
                            let target_schema = by_table
                                .get(target)
                                .unwrap_or_else(|| panic!("{where_}: no schema for ref:{target}"));
                            let entry = atlas
                                .tables
                                .get(target)
                                .and_then(|t| t.entries.first())
                                .unwrap_or_else(|| panic!("{where_}: fixture atlas has no {target} entry"));
                            let name = entry
                                .name
                                .as_deref()
                                .unwrap_or_else(|| panic!("{where_}: fixture atlas has no name for {target}"));
                            format!("{}.{name}", target_schema.kind)
                        }
                        _ => "0".to_owned(),
                    };
                    pairs.push(format!("{} = {value}", part.name));
                }
                format!("{{ {} }}", pairs.join(", "))
            };
            let target_field = if direct_flags { &field.name } else { &field.name };
            if schema.table == "dialogs" {
                // Dialog rows have no name to copy (`like`); write the from-scratch form with
                // every required field so the flags field still goes through the lowering.
                source.push_str(&format!(
                    "new dialog.{id} {{\n  {target_field} = {expr}\n  starting_dialog_state = \"uw_start\"\n  conditions_block = []\n  dialog_text = \"probe\"\n  ending_dialog_state = \"close_window\"\n  consequences_block = []\n}}\n"
                ));
            } else {
                let entry = atlas
                    .tables
                    .get(&schema.table)
                    .and_then(|t| t.entries.first())
                    .unwrap_or_else(|| panic!("fixture atlas has no {} entry", schema.table));
                let like = entry
                    .name
                    .as_deref()
                    .unwrap_or_else(|| panic!("fixture atlas has no entry name for {}", schema.table));
                source.push_str(&format!(
                    "new {}.{id} like {like} {{\n  {target_field} = {expr}\n}}\n",
                    schema.kind
                ));
            }
            cases.push(Case { where_, id, chosen });
        }
    }
    assert_eq!(cases.len(), 26, "the 22 flags fields + 4 flags bits-parts of the 27 tables");
    covered_tables.sort();
    assert!(covered_tables.len() >= 15, "flags fields span many tables, found {covered_tables:?}");

    let lowered = try_lower(&source, &atlas)
        .unwrap_or_else(|errors| panic!("flags lowering failed: {errors:?}"));
    let mut failures = Vec::new();
    for case in &cases {
        let Some(record) = lowered.new_records.iter().find(|r| r.id == case.id) else {
            failures.push(format!("{}: no lowered record {}", case.where_, case.id));
            continue;
        };
        let body = &record.body;
        if !body.contains(&case.chosen.native) {
            failures.push(format!(
                "{}: body `{}` does not carry `{}` (easy `{}`)",
                case.where_,
                body.trim(),
                case.chosen.native,
                case.chosen.easy
            ));
        }
        if case.chosen.easy != case.chosen.native && body.contains(&case.chosen.easy) {
            failures.push(format!(
                "{}: body `{}` still carries easy name `{}`",
                case.where_,
                body.trim(),
                case.chosen.easy
            ));
        }
    }
    assert_eq!(failures, Vec::<String>::new(), "flags lowering failures");

    // Spot-check the regression spelling from `examples/farewell`.
    let lowered = try_lower(
        "new troop.uw_flags_hero like player {\n  troop_flags = [troop.flag.hero]\n}\n",
        &atlas,
    )
    .unwrap_or_else(|e| panic!("farewell spelling lowers: {e:?}"));
    assert_eq!(
        lowered.new_records[0].body.trim(),
        "troop_flags [tf_hero]",
        "the farewell flag list reaches record text as the kit constant"
    );
}
