//! I5 (ROADMAP): the `raw` inventory of the 27 record schemas is pinned.
//!
//! Every field the kit explains is typed; what stays `raw` must be one of:
//!   * `id` — the record identity itself (written by the record name in UW
//!     syntax, never as a literal field value), or
//!   * an operation block / packed-or-variable tuple with no UW literal type
//!     yet (the K-item fields below) — those are carried verbatim.
//!
//! Measured inventory (2026-12-13, after the asset-name and spawn-record
//! typing rounds): 40 raw fields of 203. Typing another field means moving
//! it out of the pinned map here in the same change, with the kit evidence
//! in the schema `source` and the roundtrip still exact.

use std::collections::BTreeMap;

use uw_atlas::RecordSchema;

/// (table, field) pairs allowed to stay raw besides every table's `id`.
/// Each entry names the kit shape that has no UW literal type yet.
const NON_ID_RAW: &[(&str, &str)] = &[
    // Operation blocks: lists of MS operations (written via `on`/trigger
    // syntax in UW, never as literal field values).
    ("dialogs", "conditions_block"),
    ("dialogs", "consequences_block"),
    ("menus", "operations"),
    ("tableau_materials", "operations"),
    ("triggers", "conditions_block"),
    ("triggers", "consequences_block"),
    ("scripts", "operation_block"),
    ("simple_triggers", "operation_block"),
    ("items", "triggers"),
    ("mission_templates", "triggers"),
    ("presentations", "triggers"),
    ("scene_props", "triggers"),
    // Menu options carry condition/result operation blocks inside variable
    // 4- or 5-tuples (module_game_menus.py options).
    ("menus", "options"),
    // Packed/variable tuples: element counts vary in Native data, so the
    // fixed-shape `tuple:` type cannot describe them.
    ("party_templates", "stacks"), // (troop, min, max[, flags])
    ("animations", "animation_sequences"), // flat packed sequence
    ("skins", "face_key_constraints"), // 4- or 6-tuples, one skin only
    // Declared by the kit without an element type (all Native values empty).
    ("factions", "ranks"),
    // Schema headroom field with no atlas values at all (dialog tuples stop
    // at consequences; the schema reserves the slot).
    ("dialogs", "voice_over"),
];

fn records_dir() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../kit-meta/records")
}

#[test]
fn raw_inventory_is_pinned_and_every_raw_field_is_accounted_for() {
    let schemas = RecordSchema::load_dir(records_dir()).expect("record schemas load");
    assert_eq!(schemas.len(), 27, "one schema per Native table");

    let mut raw_by_table: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    let mut total = 0usize;
    for (table, schema) in &schemas {
        let raws: Vec<&str> =
            schema.fields.iter().filter(|f| f.ty == "raw").map(|f| f.name.as_str()).collect();
        total += raws.len();
        if !raws.is_empty() {
            raw_by_table.insert(table.as_str(), raws);
        }
    }
    assert_eq!(total, 40, "raw field total over the 27 schemas");

    // Every non-id raw field is on the accounted-for list above.
    for (table, raws) in &raw_by_table {
        for field in raws {
            assert!(
                *field == "id" || NON_ID_RAW.contains(&(*table, *field)),
                "{table}.{field} is raw but not accounted for: type it or list it here with its kit reason"
            );
        }
    }
    // And every accounted-for pair really is still raw (no stale entries).
    for (table, field) in NON_ID_RAW {
        let schema = &schemas[*table];
        let f = schema.field(field).unwrap_or_else(|| panic!("{table}.{field} exists"));
        assert_eq!(f.ty, "raw", "{table}.{field} should be typed now — drop it from NON_ID_RAW");
    }

    // Pin the per-table shape so a silent re-raw-ing (or an unlisted new
    // raw field) fails loudly instead of drifting.
    let expected: &[(&str, &[&str])] = &[
        ("animations", &["id", "animation_sequences"]),
        ("dialogs", &["conditions_block", "consequences_block", "voice_over"]),
        ("factions", &["id", "ranks"]),
        ("info_pages", &["id"]),
        ("items", &["id", "triggers"]),
        ("map_icons", &["id"]),
        ("menus", &["id", "operations", "options"]),
        ("meshes", &["id"]),
        ("mission_templates", &["id", "triggers"]),
        ("music", &["id"]),
        ("particle_systems", &["id"]),
        ("parties", &["id"]),
        ("party_templates", &["id", "stacks"]),
        ("postfx_params", &["id"]),
        ("presentations", &["id", "triggers"]),
        ("quests", &["id"]),
        ("scene_props", &["id", "triggers"]),
        ("scenes", &["id"]),
        ("scripts", &["id", "operation_block"]),
        ("simple_triggers", &["operation_block"]),
        ("skills", &["id"]),
        ("skins", &["id", "face_key_constraints"]),
        ("tableau_materials", &["id", "operations"]),
        ("triggers", &["conditions_block", "consequences_block"]),
        ("troops", &["id"]),
    ];
    let expected_tables: Vec<&str> = expected.iter().map(|(t, _)| *t).collect();
    let actual_tables: Vec<&str> = raw_by_table.keys().copied().collect();
    assert_eq!(actual_tables, expected_tables, "tables carrying raw fields");
    for (table, fields) in expected {
        let mut want: Vec<&str> = fields.to_vec();
        want.sort_unstable();
        let mut got = raw_by_table[*table].clone();
        got.sort_unstable();
        assert_eq!(got, want, "{table} raw fields");
    }
    // sounds and strings are fully typed.
    assert!(!raw_by_table.contains_key("sounds"), "sounds carries no raw fields");
    assert!(!raw_by_table.contains_key("strings"), "strings carries no raw fields");
}
