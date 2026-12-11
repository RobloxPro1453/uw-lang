//! G1 (ROADMAP §G, SAL-B11): the core-form folder layout is derived from the kit's own tables.
//!
//! The 27 kit tables are read from `kit-meta/records/*.toml` (the folder the schemas live in),
//! never from a list written here, so a renamed or invented table fails loudly. The atlas-backed
//! assertions skip when no atlas is staged (same pattern as `real_atlas_export_and_verify`).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use uw_atlas::Atlas;
use uw_decomp::project::core_layout::{
    self, KIT_TABLE_COUNT, TableKind,
};
use uw_decomp::records::Schema;

const RECORDS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../kit-meta/records");
const ATLAS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/uw-staging/atlas.json");

/// Every kit table, by the stem of its schema file — the kit's own spelling.
fn kit_tables() -> BTreeSet<String> {
    std::fs::read_dir(RECORDS)
        .expect("kit-meta/records readable")
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("toml"))
        .filter_map(|path| path.file_stem().and_then(|stem| stem.to_str()).map(str::to_owned))
        .collect()
}

fn kit_schemas() -> Vec<Schema> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(RECORDS)
        .expect("kit-meta/records readable")
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("toml"))
        .collect();
    paths.sort();
    paths.iter().map(|path| Schema::from_path(path).expect("kit schema loads")).collect()
}

fn real_atlas() -> Option<Atlas> {
    if !Path::new(ATLAS).exists() {
        eprintln!("skipped: no atlas at {ATLAS}");
        return None;
    }
    Some(Atlas::from_path(ATLAS).expect("full atlas loads"))
}

#[test]
fn project_g1_every_kit_table_has_its_core_root() {
    let tables = kit_tables();
    assert_eq!(tables.len(), KIT_TABLE_COUNT, "kit-meta/records holds {KIT_TABLE_COUNT} tables: {tables:?}");

    let schemas = kit_schemas();
    let core = core_layout::core_tables(&schemas);
    assert_eq!(core.len(), KIT_TABLE_COUNT);
    let by_table: std::collections::BTreeMap<&str, &core_layout::CoreTable> =
        core.iter().map(|table| (table.table.as_str(), table)).collect();
    for table in &tables {
        let entry = by_table.get(table.as_str()).unwrap_or_else(|| panic!("no core root for kit table `{table}`"));
        let want = match entry.kind {
            TableKind::SingleFile => format!("native/{table}.uw"),
            _ => format!("native/{table}"),
        };
        assert_eq!(entry.root, want, "{table}");
        // The kind comes from the classification the legacy layout already ships, not from here.
        assert_eq!(entry.kind, core_layout::table_kind(table), "{table}");
    }
    // No invented table sneaks in from the schema side either.
    let schema_tables: BTreeSet<&str> = schemas.iter().map(|s| s.table.as_str()).collect();
    assert_eq!(schema_tables.len(), KIT_TABLE_COUNT);
    for table in &schema_tables {
        assert!(tables.contains(*table), "schema table `{table}` is not a kit table");
    }
}

#[test]
fn project_g1_spec_is_byte_identical_in_any_schema_order() {
    let schemas = kit_schemas();
    let spec = core_layout::spec_text(&schemas);
    assert_eq!(spec, core_layout::spec_text(&schemas));
    let mut reversed = schemas.clone();
    reversed.reverse();
    assert_eq!(spec, core_layout::spec_text(&reversed), "two dumps must not differ by a byte");

    let rows: Vec<&str> = spec.lines().skip(1).collect();
    assert_eq!(rows.len(), KIT_TABLE_COUNT);
    let mut sorted: Vec<&str> = rows.clone();
    sorted.sort_unstable();
    assert_eq!(rows, sorted, "spec rows are in table order");
    for row in &rows {
        let mut parts = row.split('\t');
        let table = parts.next().expect("table column");
        let _kind = parts.next().expect("kind column");
        let root = parts.next().expect("root column");
        assert!(parts.next().is_none(), "row has no fourth column: {row}");
        assert!(kit_tables().contains(table), "spec names a non-kit table: {row}");
        assert!(root.starts_with("native/"), "root stays under native/: {row}");
        assert!(!root.contains(' '), "a path is ids, not display names: {row}");
    }
}

#[test]
fn project_g1_real_atlas_paths_are_clean_unique_and_deterministic() {
    let Some(atlas) = real_atlas() else { return };
    let schemas = kit_schemas();

    let problems = core_layout::validate(&atlas, &schemas);
    assert_eq!(problems, Vec::<String>::new(), "core layout over the real kit: {problems:#?}");

    let first = core_layout::group_by_path(&atlas, &schemas);
    let second = core_layout::group_by_path(&atlas, &schemas);
    assert_eq!(first.keys().collect::<Vec<_>>(), second.keys().collect::<Vec<_>>());
    assert_eq!(
        first.iter().map(|(path, records)| (path.clone(), records.len())).collect::<Vec<_>>(),
        second.iter().map(|(path, records)| (path.clone(), records.len())).collect::<Vec<_>>(),
    );

    // Every dumped record sits under native/, in a .uw file, with no display-name spaces.
    let mut records = 0;
    for (path, grouped) in &first {
        assert!(path.starts_with("native/"), "{path}");
        assert!(path.ends_with(".uw"), "{path}");
        assert!(!path.contains('\\') && !path.contains(' '), "{path}");
        assert!(!path.split('/').any(|segment| segment == ".." || segment.is_empty()), "{path}");
        records += grouped.len();
    }
    assert_eq!(records, 12815, "the whole kit is dumped (cf. real_atlas_export_and_verify)");

    let counts = core_layout::file_count_by_table(&atlas, &schemas);
    eprintln!("core files by table: {counts:?}");
    assert_eq!(counts.len(), KIT_TABLE_COUNT);
    // Single-file tables occupy exactly one file each; per-record tables one per record.
    for (table, files) in &counts {
        if core_layout::table_kind(table) == TableKind::SingleFile {
            assert_eq!(*files, 1, "{table}");
        }
    }
}
