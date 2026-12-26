//! SAL-B17 (G6) mixed mode: `base = "native"` in `uw.toml` plus a dumped subset.
//!
//! Semantics (ROADMAP G6; integrator wire): a project folder may hold only the records the
//! modder dumped/edited (e.g. one menu). On load, every locked record that is not present
//! in the folder comes from the atlas (Native) verbatim, at its locked position — the
//! record-level `native()`: indices never move, so a Native `.sav` still lines up. A dumped
//! record wins over the atlas value at the same lock occurrence, edited or not. Records the
//! lock does not name are new and append after the locked block, exactly as in
//! [`super::load`]. Duplicates, parse errors, a missing/unreadable `uw.lock` and a
//! `kit_hash` mismatch stay loud errors in both modes; nothing is silently filled, clamped
//! or dropped.
//!
//! `base` values: `"native"` = mixed (this module's filling loader), `"native-export"` (or a
//! missing `uw.toml`/`base`, for pre-G6 folders) = the full export, delegated unchanged to
//! [`super::load::load_with_owners_names_and_lords`]. Any other value is an error, never a
//! guess. Mixed filling applies per locked occurrence: with duplicate ids the n-th lock
//! entry fills from the n-th atlas occurrence of that id.
//!
//! Owners/names/lords lines come only from dumped records (a party that was not dumped has
//! no `owner`/`lord` line; the Native `game_start` in the filled scripts already carries
//! the original values, so the result is the same).
//!
//! Integrator wire (one call site): in `uw_cli::build_project::load_records_with_owners_names_and_lords`
//! replace the `load::load_with_owners_names_and_lords(...)` call with
//! `sal_b17_mixed::load_mixed(...)` and take `.records/.owners/.names/.lords` (ignore or print
//! `.report`). Writing a mixed folder (`uw new --from native` subset writer) is a separate
//! step: set `base = "native"` instead of `"native-export"` and write only the subset files;
//! `uw.lock` is still the full lock. SAL-B11 also edits `project/mod.rs` — both lanes add one
//! `pub mod …;` line there; keep both.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use serde::Deserialize;
use serde_json::Value as Json;
use uw_atlas::Atlas;

use crate::records::Schema;

use super::load::{at_line, collect_uw_files, faction_id, order_records, troop_id, MissingLocked, Parsed};

/// `uw.toml` base value that selects mixed mode (G6).
pub const BASE_NATIVE: &str = "native";
/// `uw.toml` base value of a full `uw new --from native` export (P3a).
pub const BASE_NATIVE_EXPORT: &str = "native-export";

/// What a project folder's `uw.toml` says it is based on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BaseMode {
    /// `base = "native"`: dumped subset, the rest from Native (G6 mixed mode).
    Native,
    /// `base = "native-export"`, or no `uw.toml`/`base`: the full export; every locked
    /// record must be present (the pre-G6 behaviour, unchanged).
    NativeExport,
}

/// The `base` of the project in `dir`. A missing `uw.toml` or `base` key is
/// [`BaseMode::NativeExport`] (backwards compatible); a broken file, a non-string `base`
/// or an unknown value is an error naming `uw.toml`.
pub fn base_mode(dir: &Path) -> Result<BaseMode, String> {
    let path = dir.join("uw.toml");
    if !path.is_file() {
        return Ok(BaseMode::NativeExport);
    }
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let value: toml::Value = toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    let Some(base) = value.get("base") else {
        return Ok(BaseMode::NativeExport);
    };
    match base.as_str() {
        Some(BASE_NATIVE) => Ok(BaseMode::Native),
        Some(BASE_NATIVE_EXPORT) => Ok(BaseMode::NativeExport),
        Some(other) => Err(format!(
            "{}: base = \"{other}\" tanınmıyor; \"native\" (karışık kip) ya da \"native-export\" yaz",
            path.display()
        )),
        None => Err(format!("{}: base bir metin olmalı (\"native\" ya da \"native-export\")", path.display())),
    }
}

/// One table's mixed-load tally.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TableReport {
    /// Locked records read from the folder (dumped subset).
    pub dumped: usize,
    /// Locked records filled from the atlas because the folder did not dump them.
    pub from_native: usize,
    /// Records the lock does not name, appended after the locked block.
    pub new_records: usize,
}

/// What one mixed load did, per table and in total; `changed` is the record-level diff
/// against Native (the G6 check: with one menu dumped and edited, only that menu differs).
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MixedReport {
    /// True when `base = "native"` selected the filling loader.
    pub mixed: bool,
    pub tables: BTreeMap<String, TableReport>,
    /// Records whose value differs from the atlas entry at the same index, plus appended
    /// new records (`id: None`). Filled identical records never appear here.
    pub changed: Vec<ChangedRecord>,
    /// new scene -> the scene whose layout (`scn_<name>.sco`) it has
    pub copies: BTreeMap<String, String>,
    /// Where every record is written.
    pub places: Vec<super::load::Place>,
    /// where the modder's own fields are kept, for `fields.lock`
    pub fields: Vec<crate::fields::Kept>,
    /// the mod's own variables (`var`): the name, the slot of the player that keeps it, and whether it holds one of the game's things (kept as its number + 1)
    pub vars: Vec<(String, i64, bool)>,
    /// what is likely wrong with the modder's own code, each with its file and line
    pub warnings: Vec<String>,
}

impl MixedReport {
    pub fn dumped(&self) -> usize {
        self.tables.values().map(|t| t.dumped).sum()
    }
    pub fn from_native(&self) -> usize {
        self.tables.values().map(|t| t.from_native).sum()
    }
    pub fn new_records(&self) -> usize {
        self.tables.values().map(|t| t.new_records).sum()
    }
}

/// One record that differs from (or is not in) Native, by table position.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ChangedRecord {
    pub table: String,
    /// The atlas id at that index; `None` for an appended new record (it has no atlas entry).
    pub id: Option<String>,
    /// Index inside the table — the position a `.sav` would notice.
    pub index: usize,
}

/// The record-level diff of loaded `records` against the atlas: same index, compared by
/// value. Pure; used for the mixed report and by the full-export delegate path.
pub fn changed_records(
    atlas: &Atlas,
    schemas: &[Schema],
    records: &BTreeMap<String, Vec<Json>>,
) -> Vec<ChangedRecord> {
    let mut changed = Vec::new();
    for schema in schemas {
        let Some(values) = records.get(&schema.table) else { continue };
        let entries: &[uw_atlas::Entry] = atlas
            .tables
            .get(&schema.table)
            .map(|table| table.entries.as_slice())
            .unwrap_or(&[]);
        for (index, value) in values.iter().enumerate() {
            match entries.get(index) {
                Some(entry) if entry.value == *value => {}
                Some(entry) => changed.push(ChangedRecord {
                    table: schema.table.clone(),
                    id: Some(super::record_id(schema, entry)),
                    index,
                }),
                None => changed.push(ChangedRecord { table: schema.table.clone(), id: None, index }),
            }
        }
    }
    changed
}

/// The result of [`load_mixed`]: the same payload as
/// [`super::load::load_with_owners_names_and_lords`] plus the mixed report.
#[derive(Debug, Clone, PartialEq)]
pub struct MixedLoad {
    pub records: BTreeMap<String, Vec<Json>>,
    pub owners: BTreeMap<String, String>,
    pub names: Vec<super::LanguageName>,
    pub lords: Vec<super::LordLine>,
    pub report: MixedReport,
    /// Native records the project took out (second text only).
    pub removed: Vec<super::removed::Removed>,
}

/// Loads a project folder in either mode. Mixed mode fills undumped locked records from
/// the atlas (see the module docs); full mode delegates to [`super::load`] unchanged.
/// Errors are one line each, with `file:` and the record id, as in `load`.
#[allow(clippy::type_complexity)] // public loader signature mirrors `load::load`
pub fn load_mixed(
    atlas: &Atlas,
    schemas: &[Schema],
    dir: &Path,
    parse: &mut dyn FnMut(&Schema, &str) -> Result<(String, Json), String>,
) -> Result<MixedLoad, Vec<String>> {
    load_mixed_warning(atlas, schemas, dir, parse, &mut Vec::new)
}

/// [`load_mixed`], asking `warned` after each record what is likely wrong with it.
pub fn load_mixed_warning(
    atlas: &Atlas,
    schemas: &[Schema],
    dir: &Path,
    parse: &mut dyn FnMut(&Schema, &str) -> Result<(String, Json), String>,
    warned: &mut dyn FnMut() -> Vec<String>,
) -> Result<MixedLoad, Vec<String>> {
    match base_mode(dir).map_err(|e| vec![e])? {
        BaseMode::NativeExport => {
            let super::load::Loaded { records, owners, names, lords, removed, copies, places, warnings } =
                super::load::load_warning(atlas, schemas, dir, parse, warned)?;
            uw_atlas::pace::mark("the tables are in order");
            let mut report = MixedReport { mixed: false, changed: changed_records(atlas, schemas, &records), copies, places, warnings, ..Default::default() };
            for schema in schemas {
                let count = records.get(&schema.table).map_or(0, Vec::len);
                report.tables.insert(schema.table.clone(), TableReport { dumped: count, ..Default::default() });
            }
            Ok(MixedLoad { records, owners, names, lords, report, removed })
        }
        BaseMode::Native => load_native_filled(atlas, schemas, dir, parse),
    }
}

/// `uw.lock` as written by [`super::load::write_lock`]: kit hash plus per-table ids in
/// atlas order. Mirrors the private struct in `load.rs` (integrator: hoist one shared type).
#[derive(Debug, Default, Deserialize)]
struct Lock {
    #[serde(default)]
    kit_hash: Option<String>,
    #[serde(default)]
    tables: BTreeMap<String, Vec<String>>,
}

/// The mixed loader: the `load.rs` parse loop, except a locked id with no dumped record
/// fills from the atlas occurrence the lock names instead of erroring.
#[allow(clippy::type_complexity)] // private loader signature mirrors `load::load`
fn load_native_filled(
    atlas: &Atlas,
    schemas: &[Schema],
    dir: &Path,
    parse: &mut dyn FnMut(&Schema, &str) -> Result<(String, Json), String>,
) -> Result<MixedLoad, Vec<String>> {
    let lock_path = dir.join(super::load::LOCK_FILE);
    let text = std::fs::read_to_string(&lock_path).map_err(|e| vec![format!("{}: {e}", lock_path.display())])?;
    let lock: Lock = toml::from_str(&text).map_err(|e| vec![format!("{}: {e}", lock_path.display())])?;
    if lock.kit_hash != atlas.kit_hash {
        let found = lock.kit_hash.as_deref().unwrap_or("<yok>");
        let expected = atlas.kit_hash.as_deref().unwrap_or("<yok>");
        return Err(vec![format!(
            "{}: kit_hash {found}, atlas {expected}: kilit başka bir kite ait; sessiz yeniden sıralama yok",
            lock_path.display()
        )]);
    }

    let mut errors = Vec::new();
    let by_kind: HashMap<&str, &Schema> = schemas.iter().map(|schema| (schema.kind.as_str(), schema)).collect();
    let mut files = Vec::new();
    collect_uw_files(dir, &mut files, &mut errors);
    files.sort();
    let mut parsed: Vec<Parsed> = Vec::new();
    let mut owners: BTreeMap<String, String> = BTreeMap::new();
    let mut names: Vec<super::LanguageName> = Vec::new();
    let mut lords: Vec<super::LordLine> = Vec::new();
    let mut seq = 0usize;
    for file in &files {
        let text = match std::fs::read_to_string(file) {
            Ok(text) => text,
            Err(e) => {
                errors.push(format!("{}: {e}", file.display()));
                continue;
            }
        };
        for (start, mut record) in super::split_records(&text) {
            let kind = record.split_whitespace().next().unwrap_or("");
            if kind == "const" && super::is_second_text(dir) {
                continue;
            }
            let Some(schema) = by_kind.get(kind) else {
                errors.push(format!("{}: line {start}: `{kind}` kayıt türü tanınmıyor", file.display()));
                continue;
            };
            let owner = if schema.table == "parties" { super::take_owner(&mut record) } else { None };
            let lord = if schema.table == "parties" { super::take_lord(&mut record) } else { None };
            let record_names = super::take_names(&mut record, schema);
            match parse(schema, &record) {
                Ok((id, value)) => {
                    if let Some((owner, offset)) = owner {
                        let party = format!("{}{id}", schema.id_prefix);
                        match faction_id(atlas, &owner) {
                            Some(faction) => {
                                owners.insert(party, faction);
                            }
                            None => errors.push(format!(
                                "{}: line {}: sahip `{owner}` tanınmıyor; oyun adı ya da kitle \
                                 kimliği yaz (ör. swadia, fac_kingdom_1)",
                                file.display(),
                                start + offset
                            )),
                        }
                    }
                    if let Some((lord, offset)) = lord {
                        let party = format!("{}{id}", schema.id_prefix);
                        let line = start + offset;
                        if lord == "auto" {
                            lords.push(super::LordLine { party, troop: None, file: file.display().to_string(), line });
                        } else {
                            match troop_id(atlas, &lord) {
                                Some(troop) => {
                                    lords.push(super::LordLine { party, troop: Some(troop), file: file.display().to_string(), line })
                                }
                                None => errors.push(format!(
                                    "{}: line {line}: lord `{lord}` tanınmıyor; oyun adı ya da kitle \
                                     kimliği yaz (ör. king_harlaus, trp_kingdom_1_lord)",
                                    file.display()
                                )),
                            }
                        }
                    }
                    let full_id = format!("{}{id}", schema.id_prefix);
                    for (language, text) in record_names {
                        names.push(super::LanguageName {
                            table: schema.table.clone(),
                            id: full_id.clone(),
                            language,
                            text,
                        });
                    }
                    parsed.push(Parsed { table: schema.table.clone(), id, value, file: file.clone(), text: record, start, lines: Vec::new(), seq, place: None });
                    seq += 1;
                }
                Err(e) => errors.push(format!("{}: {}", file.display(), at_line(start, &e))),
            }
        }
    }

    let mut by_table: BTreeMap<String, Vec<Parsed>> = BTreeMap::new();
    for record in parsed {
        by_table.entry(record.table.clone()).or_default().push(record);
    }

    let mut result: BTreeMap<String, Vec<Json>> = BTreeMap::new();
    let mut report = MixedReport { mixed: true, ..Default::default() };
    for schema in schemas {
        let table_records = by_table.remove(&schema.table).unwrap_or_default();
        let lock_ids = lock.tables.get(&schema.table).cloned().unwrap_or_default();
        // Atlas values per id occurrence: duplicate ids need the occurrence to fill/pick.
        let mut expected: HashMap<String, Vec<&Json>> = HashMap::new();
        if let Some(table) = atlas.tables.get(&schema.table) {
            for entry in &table.entries {
                expected.entry(super::record_id(schema, entry)).or_default().push(&entry.value);
            }
        }
        // The shared ordering core (load.rs): a locked id with no dumped record fills from
        // the atlas occurrence in place (FillNative, G6) instead of erroring.
        let ordered = order_records(schema, table_records, &lock_ids, &expected, MissingLocked::FillNative, &mut errors);
        let tally = TableReport {
            dumped: ordered.dumped,
            from_native: ordered.filled,
            new_records: ordered.appended_new,
        };
        report.tables.insert(schema.table.clone(), tally);
        result.insert(schema.table.clone(), ordered.values);
    }

    if !errors.is_empty() {
        return Err(errors);
    }
    report.changed = changed_records(atlas, schemas, &result);
    Ok(MixedLoad { records: result, owners, names, lords, report, removed: Vec::new() })
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use serde_json::json;

    use super::*;
    use crate::project::export;
    use crate::records::{parse, print};

    const TINY_ATLAS: &str = r#"{
      "schema": 1, "kit_hash": "salb17", "ops": [], "hooks": [], "ranges": [],
      "tables": {
        "factions": {"module":"module_factions","var":"factions","id_file":"ID_factions","id_prefix":"fac_",
          "entries": [
            {"index":0,"name":"no_faction","id":"fac_no_faction","dup":null,"line":1,
              "value":["no_faction","No Faction",0]},
            {"index":1,"name":"forest_bandits","id":"fac_forest_bandits","dup":null,"line":2,
              "value":["forest_bandits","Forest Bandits",1]}
          ]}
      }
    }"#;

    const TINY_SCHEMA: &str = r#"table = "factions"
kind = "faction"
id_prefix = "fac_"

[[fields]]
name = "id"
ty = "raw"
source = "module_factions.py:5"

[[fields]]
name = "name"
ty = "raw"
source = "module_factions.py:7"

[[fields]]
name = "flags"
ty = "raw"
source = "module_factions.py:8"
"#;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("uw-salb17-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn tiny() -> (Atlas, Schema) {
        (Atlas::from_str(TINY_ATLAS).expect("tiny atlas"), Schema::from_toml(TINY_SCHEMA).expect("tiny schema"))
    }

    /// Exports the tiny atlas (base = "native-export") and returns the project folder.
    fn exported(root: &Path) -> (PathBuf, Atlas, Schema) {
        let (atlas, schema) = tiny();
        let out = root.join("hikayem");
        export(&atlas, std::slice::from_ref(&schema), &out, &mut |s, entry| print(s, entry)).expect("export");
        (out, atlas, schema)
    }

    /// Turns the export into a mixed project: only what stays on disk is "dumped".
    fn set_mixed(out: &Path) {
        let toml_path = out.join("uw.toml");
        let text = std::fs::read_to_string(&toml_path).expect("uw.toml");
        std::fs::write(&toml_path, text.replace("\"native-export\"", "\"native\"")).expect("rewrite base");
    }

    fn load(out: &Path, atlas: &Atlas, schema: &Schema) -> Result<MixedLoad, Vec<String>> {
        load_mixed(atlas, std::slice::from_ref(schema), out, &mut |s, text| parse(s, text))
    }

    #[test]
    fn an_undumped_record_comes_from_native_at_its_locked_place_and_the_dumped_edit_wins() {
        let root = scratch("subset-edit");
        let (out, atlas, schema) = exported(&root);
        set_mixed(&out);
        // Dumped subset = the edited first record only; the second is not dumped at all.
        std::fs::remove_file(out.join("factions/forest_bandits.uw")).expect("undump");
        let edited = json!(["no_faction", "No Faction", 42]);
        let entry = uw_atlas::Entry {
            index: 0,
            name: Some("no_faction".into()),
            id: Some("fac_no_faction".into()),
            dup: None,
            names: Default::default(),
            line: None,
            value: edited.clone(),
        };
        std::fs::write(out.join("factions/no_faction.uw"), print(&schema, &entry)).expect("rewrite dumped");

        let loaded = load(&out, &atlas, &schema).expect("mixed load");
        let entries = &atlas.tables["factions"].entries;
        assert_eq!(loaded.records["factions"], vec![edited, entries[1].value.clone()]);
        assert!(loaded.report.mixed);
        assert_eq!(loaded.report.dumped(), 1);
        assert_eq!(loaded.report.from_native(), 1);
        assert_eq!(loaded.report.new_records(), 0);
        // G6 criterion at record level: only the dumped-and-edited record differs from Native.
        assert_eq!(
            loaded.report.changed,
            vec![ChangedRecord { table: "factions".into(), id: Some("no_faction".into()), index: 0 }]
        );
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn an_empty_dumped_subset_is_the_whole_native_world_in_lock_order() {
        let root = scratch("empty-subset");
        let (out, atlas, schema) = exported(&root);
        set_mixed(&out);
        std::fs::remove_file(out.join("factions/no_faction.uw")).unwrap();
        std::fs::remove_file(out.join("factions/forest_bandits.uw")).unwrap();

        let loaded = load(&out, &atlas, &schema).expect("empty subset still loads");
        let entries = &atlas.tables["factions"].entries;
        assert_eq!(loaded.records["factions"], vec![entries[0].value.clone(), entries[1].value.clone()]);
        assert_eq!(loaded.report.from_native(), 2);
        assert_eq!(loaded.report.dumped(), 0);
        assert!(loaded.report.changed.is_empty(), "{:?}", loaded.report.changed);
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn a_dumped_but_unedited_record_is_not_a_change() {
        let root = scratch("dumped-same");
        let (out, atlas, schema) = exported(&root);
        set_mixed(&out);
        std::fs::remove_file(out.join("factions/forest_bandits.uw")).unwrap();

        let loaded = load(&out, &atlas, &schema).expect("mixed load");
        assert_eq!(loaded.report.dumped(), 1);
        assert_eq!(loaded.report.from_native(), 1);
        assert!(loaded.report.changed.is_empty(), "{:?}", loaded.report.changed);
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn a_missing_record_of_a_full_export_is_taken_out_but_keeps_its_place() {
        let root = scratch("full-missing");
        let (out, atlas, schema) = exported(&root); // base stays "native-export"
        std::fs::remove_file(out.join("factions/forest_bandits.uw")).unwrap();

        let loaded = load(&out, &atlas, &schema).expect("a record may go");
        assert_eq!(loaded.records["factions"].len(), 2);
        let notes: Vec<String> = loaded.removed.iter().map(super::super::removed::Removed::note).collect();
        assert_eq!(notes, ["removed: faction forest_bandits"]);

        // the first text never could
        let toml = std::fs::read_to_string(out.join("uw.toml")).unwrap();
        let first: String = toml.lines().filter(|line| !line.starts_with("native_text")).map(|line| format!("{line}\n")).collect();
        std::fs::write(out.join("uw.toml"), first).unwrap();
        let errors = load(&out, &atlas, &schema).expect_err("missing is an error in full mode");
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].contains("kayıt silinmiş"), "{}", errors[0]);
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn a_new_record_appends_after_the_filled_block_and_is_reported_as_new() {
        let root = scratch("new-record");
        let (out, atlas, schema) = exported(&root);
        set_mixed(&out);
        std::fs::remove_file(out.join("factions/forest_bandits.uw")).unwrap();
        let value = json!(["yeni_faction", "Yeni Faction", 9]);
        let entry = uw_atlas::Entry {
            index: 2,
            name: Some("yeni_faction".into()),
            id: Some("fac_yeni_faction".into()),
            dup: None,
            names: Default::default(),
            line: None,
            value: value.clone(),
        };
        std::fs::write(out.join("factions/yeni_faction.uw"), print(&schema, &entry)).expect("new record");

        let loaded = load(&out, &atlas, &schema).expect("mixed load with a new record");
        let entries = &atlas.tables["factions"].entries;
        assert_eq!(
            loaded.records["factions"],
            vec![entries[0].value.clone(), entries[1].value.clone(), value]
        );
        assert_eq!(loaded.report.new_records(), 1);
        assert_eq!(
            loaded.report.changed,
            vec![ChangedRecord { table: "factions".into(), id: None, index: 2 }]
        );
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn a_duplicated_dumped_record_is_an_error_even_in_mixed_mode() {
        let root = scratch("duplicate");
        let (out, atlas, schema) = exported(&root);
        set_mixed(&out);
        std::fs::copy(out.join("factions/no_faction.uw"), out.join("factions/kopya.uw")).unwrap();

        let errors = load(&out, &atlas, &schema).expect_err("duplicate is an error");
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].contains("two records are called this"), "{}", errors[0]);
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn a_wrong_kit_hash_is_an_error_in_mixed_mode_too() {
        let root = scratch("bad-hash");
        let (out, atlas, schema) = exported(&root);
        set_mixed(&out);
        let lock_path = out.join("uw.lock");
        let lock = std::fs::read_to_string(&lock_path).unwrap();
        std::fs::write(&lock_path, lock.replace("\"salb17\"", "\"t999\"")).unwrap();

        let errors = load(&out, &atlas, &schema).expect_err("wrong kit is an error");
        assert!(errors[0].contains("kit_hash t999"), "{errors:?}");
        assert!(errors[0].contains("sessiz yeniden sıralama yok"), "{errors:?}");
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn base_mode_reads_native_native_export_missing_and_unknown_loudly() {
        let root = scratch("base-mode");
        std::fs::create_dir_all(&root).unwrap();
        assert_eq!(base_mode(&root).expect("no uw.toml"), BaseMode::NativeExport);
        std::fs::write(root.join("uw.toml"), "kit_hash = \"x\"\n").unwrap();
        assert_eq!(base_mode(&root).expect("no base key"), BaseMode::NativeExport);
        std::fs::write(root.join("uw.toml"), "base = \"native\"\n").unwrap();
        assert_eq!(base_mode(&root).expect("native"), BaseMode::Native);
        std::fs::write(root.join("uw.toml"), "base = \"native-export\"\n").unwrap();
        assert_eq!(base_mode(&root).expect("native-export"), BaseMode::NativeExport);
        std::fs::write(root.join("uw.toml"), "base = \"emptyish\"\n").unwrap();
        let err = base_mode(&root).expect_err("unknown base is loud");
        assert!(err.contains("base = \"emptyish\""), "{err}");
        std::fs::write(root.join("uw.toml"), "base = [\n").unwrap();
        assert!(base_mode(&root).is_err(), "broken toml is an error, not a guess");
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn changed_records_is_index_aligned_and_marks_appended_records_new() {
        let (atlas, schema) = tiny();
        let entries = &atlas.tables["factions"].entries;
        let same: BTreeMap<String, Vec<Json>> =
            BTreeMap::from([("factions".into(), vec![entries[0].value.clone(), entries[1].value.clone()])]);
        assert!(changed_records(&atlas, std::slice::from_ref(&schema), &same).is_empty());

        let edited: BTreeMap<String, Vec<Json>> = BTreeMap::from([(
            "factions".into(),
            vec![entries[0].value.clone(), json!(["forest_bandits", "Forest Bandits", 7]), json!(["x", "X", 0])],
        )]);
        assert_eq!(
            changed_records(&atlas, &[schema], &edited),
            vec![
                ChangedRecord { table: "factions".into(), id: Some("forest_bandits".into()), index: 1 },
                ChangedRecord { table: "factions".into(), id: None, index: 2 },
            ]
        );
    }
}
