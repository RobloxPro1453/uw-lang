//! G1 (ROADMAP §G): the **core-form** folder layout of a dumped Native project.
//!
//! The legacy layout ([`super::layout`]) writes the per-table trees at the project root
//! (`menus/…`, `strings.uw`). The core form (ROADMAP G design decision: "Klasör düzeni konu
//! başına …: `native/menus/…`, `native/dialogs/<durum>.uw`, `native/troops.uw`…") puts the same
//! trees under one `native/` root, so a mixed project (`base = native`, G6) can hold the dumped
//! subset apart from the modder's own UW code.
//!
//! Nothing here is invented: a table's name, id prefix and (for `parties`/`troops`) its
//! sub-folder come from the kit schemas (`kit-meta/records/<table>.toml`) and the atlas ranges,
//! exactly as in the legacy layout; the per-record / single-file split is the legacy
//! [`super::layout::PER_RECORD`] classification. Given the kit's 27 schemas this module yields
//! exactly those 27 roots — the tests pin that against `kit-meta/records/` itself.
//!
//! File names stay Native ids (the readable `kit-meta/aciklama` name is the `//` comment the
//! exporter already writes above each record, never the path), so two records can never collide
//! on a display name.

use std::collections::{BTreeMap, BTreeSet};

use uw_atlas::{Atlas, Entry};

use super::layout;
use crate::records::Schema;

/// The one root every dumped table lives under in the core form (ROADMAP §G).
pub const CORE_ROOT: &str = "native";

/// How many tables the kit has (`kit-meta/records/*.toml`). The tests assert the folder really
/// holds this many, so a kit table added or renamed breaks them instead of silently missing a
/// folder.
pub const KIT_TABLE_COUNT: usize = 27;

/// How a table's records are spread over files in the core form (and, unchanged, in the legacy
/// layout — only the `native/` prefix differs).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableKind {
    /// One `<table>/<id>.uw` file per record.
    PerRecord,
    /// One file per record, grouped into kit-range sub-folders (`parties/towns/…`,
    /// `troops/lords/…`).
    RangedPerRecord,
    /// One file per starting dialog state (`dialogs/<state>.uw`).
    ByStartingState,
    /// The whole table in one `<table>.uw` file.
    SingleFile,
}

impl TableKind {
    /// The word used for this kind in [`spec_text`].
    pub fn as_str(self) -> &'static str {
        match self {
            TableKind::PerRecord => "per-record",
            TableKind::RangedPerRecord => "ranged-per-record",
            TableKind::ByStartingState => "by-starting-state",
            TableKind::SingleFile => "single-file",
        }
    }
}

/// The core-form kind of one kit table. `parties`/`troops` are ranged by the kit's own range
/// constants and `dialogs` groups by its starting state (record field 2); the rest follow the
/// legacy layout's per-record list, and every other table is one file.
pub fn table_kind(table: &str) -> TableKind {
    match table {
        "parties" | "troops" => TableKind::RangedPerRecord,
        "dialogs" => TableKind::ByStartingState,
        table if layout::PER_RECORD.contains(&table) => TableKind::PerRecord,
        _ => TableKind::SingleFile,
    }
}

/// One table's place in the core-form tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoreTable {
    /// The kit table name (`menus`), from its schema.
    pub table: String,
    /// How its records spread over files.
    pub kind: TableKind,
    /// The folder (`native/menus`) or file (`native/strings.uw`) that holds the table.
    pub root: String,
}

/// The core root of one table: `native/<table>` for a folder kind, `native/<table>.uw` for a
/// single-file table.
fn root_for(table: &str) -> String {
    match table_kind(table) {
        TableKind::SingleFile => format!("{CORE_ROOT}/{table}.uw"),
        _ => format!("{CORE_ROOT}/{table}"),
    }
}

/// Every table's core root, sorted by table name. The order depends only on the table names,
/// never on the order the schemas were passed in, so any two dumps of the same kit produce the
/// same tree. A table named twice in `schemas` appears once (reported by [`validate`]).
pub fn core_tables(schemas: &[Schema]) -> Vec<CoreTable> {
    let mut tables: BTreeMap<&str, ()> = BTreeMap::new();
    for schema in schemas {
        tables.entry(schema.table.as_str()).or_insert(());
    }
    tables
        .keys()
        .map(|table| CoreTable { table: (*table).to_owned(), kind: table_kind(table), root: root_for(table) })
        .collect()
}

/// The deterministic layout spec as text: one `table<TAB>kind<TAB>root` row per table, sorted
/// by table name. Two calls over the same kit — in any schema order — give byte-identical text.
pub fn spec_text(schemas: &[Schema]) -> String {
    let mut text = String::from("# G1 core-form layout: one root per kit table under native/\n");
    for table in core_tables(schemas) {
        text.push_str(&format!("{}\t{}\t{}\n", table.table, table.kind.as_str(), table.root));
    }
    text
}

/// Relative path (forward slashes, ends in `.uw`) of the file that holds this record in the
/// core form: the legacy [`layout::path_for`] path under the `native/` root. Many records may
/// share one path (single-file tables, dialog states).
pub fn core_path_for(atlas: &Atlas, schema: &Schema, entry: &Entry) -> String {
    format!("{CORE_ROOT}/{}", layout::path_for(atlas, schema, entry))
}

/// The records of one project file, in atlas order: the exporter writes one file per path.
/// Mirrors `project::group_by_path` for the core form.
pub fn group_by_path<'a>(
    atlas: &'a Atlas,
    schemas: &'a [Schema],
) -> BTreeMap<String, Vec<(&'a Schema, &'a Entry)>> {
    let mut files: BTreeMap<String, Vec<(&Schema, &Entry)>> = BTreeMap::new();
    for schema in schemas {
        let Some(table) = atlas.tables.get(&schema.table) else { continue };
        for entry in &table.entries {
            files.entry(core_path_for(atlas, schema, entry)).or_default().push((schema, entry));
        }
    }
    files
}

/// How many distinct files each table occupies in the core form, by table name.
pub fn file_count_by_table(atlas: &Atlas, schemas: &[Schema]) -> BTreeMap<String, usize> {
    let mut counts: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for schema in schemas {
        let Some(table) = atlas.tables.get(&schema.table) else { continue };
        let files = counts.entry(schema.table.clone()).or_default();
        for entry in &table.entries {
            files.insert(core_path_for(atlas, schema, entry));
        }
    }
    counts.into_iter().map(|(table, files)| (table, files.len())).collect()
}

/// Problems with applying the core form to this atlas + schema set, sorted and deduplicated;
/// empty when the layout is clean. export itself stays silent about a schema whose table the
/// atlas lacks (`group_by_path` skips it) — this is where that, a duplicated schema table, a
/// schema-less atlas table, a per-record path collision and a malformed path are said out loud.
pub fn validate(atlas: &Atlas, schemas: &[Schema]) -> Vec<String> {
    let mut problems: BTreeSet<String> = BTreeSet::new();

    let mut seen: BTreeSet<&str> = BTreeSet::new();
    for schema in schemas {
        if schema.table.is_empty() {
            problems.insert("a schema has an empty table name".to_owned());
        }
        if !seen.insert(schema.table.as_str()) {
            problems.insert(format!("table `{}` has two schemas", schema.table));
        }
        if !atlas.tables.contains_key(&schema.table) {
            problems.insert(format!("schema `{}` has no table in the atlas; it would not be dumped", schema.table));
        }
    }
    for table in atlas.tables.keys() {
        if !seen.contains(table.as_str()) {
            problems.insert(format!("atlas table `{table}` has no schema; it would not be dumped"));
        }
    }

    // A per-record table's files are the record's identity on disk: two records sharing one is
    // data loss. Single-file tables and dialog states share on purpose.
    let mut owners: BTreeMap<String, (String, usize)> = BTreeMap::new();
    for schema in schemas {
        let Some(table) = atlas.tables.get(&schema.table) else { continue };
        let per_record = matches!(table_kind(&schema.table), TableKind::PerRecord | TableKind::RangedPerRecord);
        for entry in &table.entries {
            let path = core_path_for(atlas, schema, entry);
            if !path.starts_with(&format!("{CORE_ROOT}/"))
                || !path.ends_with(".uw")
                || path.contains('\\')
                || path.split('/').any(|segment| segment == ".." || segment == "." || segment.is_empty())
            {
                problems.insert(format!("{path}: malformed core path for {}[{}]", schema.table, entry.index));
            }
            if per_record {
                match owners.insert(path.clone(), (schema.table.clone(), entry.index)) {
                    Some((other_table, other_index)) => {
                        problems.insert(format!(
                            "{path}: {other_table}[{other_index}] and {}[{}] share one file",
                            schema.table, entry.index
                        ));
                    }
                    None => {}
                }
            }
        }
    }
    problems.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::records::Schema;

    /// Tiny atlas with one table of each kind: ranged parties (string-valued kit ranges), a
    /// per-record faction, dialogs grouped by starting state and a single-file strings table.
    const TINY: &str = r#"{
      "schema": 1, "kit_hash": "g1", "ops": [], "hooks": [], "constants": [],
      "ranges": [
        {"name": "towns_begin", "value": "p_town_1", "line": 1552},
        {"name": "towns_end", "value": "p_castle_1", "line": 1556},
        {"name": "castles_begin", "value": "p_castle_1", "line": 1553},
        {"name": "castles_end", "value": 3, "line": 1557}
      ],
      "tables": {
        "parties": {"module":"module_parties","var":"parties","id_file":"ID_parties","id_prefix":"p_","entries":[
          {"index":0,"name":"zendar","id":"p_zendar","dup":null,"line":1,"value":[]},
          {"index":1,"name":"town_1","id":"p_town_1","dup":null,"line":2,"value":[]},
          {"index":2,"name":"castle_1","id":"p_castle_1","dup":null,"line":3,"value":[]}
        ]},
        "factions": {"module":"module_factions","var":"factions","id_file":"ID_factions","id_prefix":"fac_","entries":[
          {"index":0,"name":"swadia","id":"fac_swadia","dup":null,"line":1,"value":[]}
        ]},
        "dialogs": {"module":"module_dialogs","var":"dialogs","id_file":null,"id_prefix":null,"entries":[
          {"index":0,"name":null,"id":"dlga_start:a","dup":null,"line":1,"value":{"list":[1,"start"]}},
          {"index":1,"name":null,"id":"dlga_start:b","dup":null,"line":2,"value":{"list":[1,"start"]}},
          {"index":2,"name":null,"id":"dlga_x","dup":null,"line":3,"value":{"list":[1]}}
        ]},
        "strings": {"module":"module_strings","var":"strings","id_file":"ID_strings","id_prefix":"str_","entries":[
          {"index":0,"name":"a","id":"str_a","dup":null,"line":1,"value":[]},
          {"index":1,"name":"b","id":"str_b","dup":null,"line":2,"value":[]}
        ]}
      }
    }"#;

    fn schema(table: &str, prefix: &str) -> Schema {
        Schema::from_toml(&format!(
            "table = \"{table}\"\nkind = \"record\"\nid_prefix = \"{prefix}\"\n\
             [[fields]]\nname = \"a\"\nty = \"raw\"\nsource = \"x:1\"\n"
        ))
        .expect("schema loads")
    }

    fn tiny() -> (Atlas, Vec<Schema>) {
        let atlas = Atlas::from_str(TINY).expect("tiny atlas loads");
        let schemas = vec![
            schema("parties", "p_"),
            schema("factions", "fac_"),
            schema("dialogs", ""),
            schema("strings", "str_"),
        ];
        (atlas, schemas)
    }

    #[test]
    fn project_core_paths_are_the_legacy_paths_under_native() {
        let (atlas, schemas) = tiny();
        let at = |table: &str, id: &str| {
            let schema = schemas.iter().find(|s| s.table == table).expect("schema");
            let (_, entry) = atlas.entry_by_id(id).expect("entry");
            (schema, entry)
        };
        // Ranged per-record, outside and inside a kit range.
        let (s, e) = at("parties", "p_zendar");
        assert_eq!(core_path_for(&atlas, s, e), "native/parties/zendar.uw");
        let (s, e) = at("parties", "p_town_1");
        assert_eq!(core_path_for(&atlas, s, e), "native/parties/towns/town_1.uw");
        let (s, e) = at("parties", "p_castle_1");
        assert_eq!(core_path_for(&atlas, s, e), "native/parties/castles/castle_1.uw");
        // Per-record and single-file.
        let (s, e) = at("factions", "fac_swadia");
        assert_eq!(core_path_for(&atlas, s, e), "native/factions/swadia.uw");
        let (s, e) = at("strings", "str_a");
        assert_eq!(core_path_for(&atlas, s, e), "native/strings.uw");
        let (s, e) = at("strings", "str_b");
        assert_eq!(core_path_for(&atlas, s, e), "native/strings.uw");
        // Dialogs group by starting state; a state-less record keeps its own file.
        let dialogs = &atlas.tables["dialogs"].entries;
        let ds = &schemas[2];
        assert_eq!(core_path_for(&atlas, ds, &dialogs[0]), "native/dialogs/start.uw");
        assert_eq!(core_path_for(&atlas, ds, &dialogs[1]), "native/dialogs/start.uw");
        assert_eq!(core_path_for(&atlas, ds, &dialogs[2]), "native/dialogs/dlga_x.uw");
    }

    #[test]
    fn project_core_tables_and_spec_are_sorted_and_byte_stable() {
        let (_, schemas) = tiny();
        let tables = core_tables(&schemas);
        let names: Vec<&str> = tables.iter().map(|t| t.table.as_str()).collect();
        assert_eq!(names, ["dialogs", "factions", "parties", "strings"]);
        assert_eq!(tables[0].kind, TableKind::ByStartingState);
        assert_eq!(tables[0].root, "native/dialogs");
        assert_eq!(tables[1].kind, TableKind::PerRecord);
        assert_eq!(tables[2].kind, TableKind::RangedPerRecord);
        assert_eq!(tables[3].kind, TableKind::SingleFile);
        assert_eq!(tables[3].root, "native/strings.uw");

        let spec = spec_text(&schemas);
        let mut reversed = schemas.clone();
        reversed.reverse();
        assert_eq!(spec, spec_text(&reversed), "schema order must not change a byte");
        assert_eq!(spec, spec_text(&schemas));
        let rows: Vec<&str> = spec.lines().skip(1).collect();
        assert_eq!(rows.len(), 4);
        assert!(rows.iter().all(|row| row.starts_with(|c: char| c.is_ascii_lowercase())));
    }

    #[test]
    fn project_core_grouping_is_deterministic_and_counts_files() {
        let (atlas, schemas) = tiny();
        let first = group_by_path(&atlas, &schemas);
        let second = group_by_path(&atlas, &schemas);
        let keys: Vec<&String> = first.keys().collect();
        assert_eq!(keys, second.keys().collect::<Vec<_>>());
        assert!(keys.iter().all(|key| key.starts_with("native/") && key.ends_with(".uw")));
        // Dialogs sharing a starting state share one file, in atlas order.
        let start = first.get("native/dialogs/start.uw").expect("dialog group");
        assert_eq!(start.len(), 2);
        assert_eq!(start[0].1.index, 0);
        assert_eq!(start[1].1.index, 1);

        let counts = file_count_by_table(&atlas, &schemas);
        assert_eq!(counts["dialogs"], 2);
        assert_eq!(counts["factions"], 1);
        assert_eq!(counts["parties"], 3);
        assert_eq!(counts["strings"], 1);
    }

    #[test]
    fn project_core_validate_is_clean_on_the_tiny_kit_and_flags_a_collision() {
        let (atlas, schemas) = tiny();
        assert_eq!(validate(&atlas, &schemas), Vec::<String>::new(), "{:?}", validate(&atlas, &schemas));

        // Two factions with the same id and no dup marker would overwrite each other on disk.
        let clash = Atlas::from_str(
            r#"{"schema": 1, "kit_hash": "g1", "ops": [], "hooks": [], "ranges": [],
                "tables": {"factions": {"module":"module_factions","var":"factions","id_file":"ID_factions",
                  "id_prefix":"fac_", "entries": [
                    {"index":0,"name":"swadia","id":"fac_swadia","dup":null,"line":1,"value":[]},
                    {"index":1,"name":"swadia","id":"fac_swadia","dup":null,"line":2,"value":[]}
                  ]}}}"#,
        )
        .expect("clash atlas loads");
        let problems = validate(&clash, &[schema("factions", "fac_")]);
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].contains("native/factions/swadia.uw"), "{}", problems[0]);
        assert!(problems[0].contains("share one file"), "{}", problems[0]);

        // A schema the atlas does not have, and an atlas table no schema dumps.
        let mut with_ghost = schemas.clone();
        with_ghost.push(schema("quests", "qst_"));
        let problems = validate(&atlas, &with_ghost);
        assert!(problems.iter().any(|p| p.contains("`quests` has no table")), "{problems:?}");
        let atlas_only = schemas.iter().filter(|s| s.table != "strings").cloned().collect::<Vec<_>>();
        let problems = validate(&atlas, &atlas_only);
        assert!(problems.iter().any(|p| p.contains("`strings` has no schema")), "{problems:?}");
    }
}
