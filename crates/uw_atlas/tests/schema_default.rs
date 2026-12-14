//! C5.2 `schema_default`: every `kit-meta/records/*.toml` parses through the `uw_atlas`
//! schema API, and a field carries a `default` exactly where the schema file itself
//! states the kit's empty value (`zero` marker, `none = 0`, a plain `flags:` bitset, or
//! a `list:` field). Fields with no derivable default read back as `None`.

use uw_atlas::{FieldSchema, RecordSchema};

fn records_dir() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../kit-meta/records")
}

/// The derivation rules of the `default` column, restated over the raw TOML: what the
/// file states is what the API must expose.
fn expected_default(raw: &toml::Value) -> Option<serde_json::Value> {
    let field = raw.as_table()?;
    if field.contains_key("zero") {
        return Some(serde_json::json!(0));
    }
    if field.get("none") == Some(&toml::Value::Integer(0)) {
        return Some(serde_json::json!(0));
    }
    let ty = field.get("ty")?.as_str()?;
    let no_enums = field.get("enums").is_none_or(|e| e.as_array().is_some_and(Vec::is_empty));
    let no_parts = field.get("parts").is_none_or(|e| e.as_array().is_some_and(Vec::is_empty));
    if ty.starts_with("flags:") && no_enums && no_parts {
        return Some(serde_json::json!(0));
    }
    if ty.starts_with("list:") {
        return Some(serde_json::json!([]));
    }
    None
}

#[test]
fn every_records_toml_parses_and_defaults_match_the_file() {
    let dir = records_dir();
    let mut paths: Vec<std::path::PathBuf> = std::fs::read_dir(&dir)
        .expect("kit-meta/records readable")
        .map(|entry| entry.expect("dir entry").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "toml"))
        .collect();
    paths.sort();
    assert_eq!(paths.len(), 27, "one schema per Native table");

    let mut with_default = 0usize;
    let mut total = 0usize;
    for path in &paths {
        let text = std::fs::read_to_string(path).expect("schema readable");
        let raw: toml::Value = toml::from_str(&text).expect("raw TOML parses");
        let schema = RecordSchema::from_path(path)
            .unwrap_or_else(|err| panic!("{} parses through uw_atlas: {err}", path.display()));
        let raw_fields = raw.get("fields").and_then(toml::Value::as_array).expect("fields array");
        assert_eq!(schema.fields.len(), raw_fields.len(), "{}: field count", path.display());
        for (field, raw_field) in schema.fields.iter().zip(raw_fields) {
            total += 1;
            let raw_name = raw_field.get("name").and_then(toml::Value::as_str).expect("field name");
            assert_eq!(field.name, raw_name, "{}: field order", path.display());
            let expected = expected_default(raw_field);
            assert_eq!(
                field.default, expected,
                "{}:{}: API default follows the file's markers",
                schema.table, field.name
            );
            // The TOML carries the key exactly where a default is derivable.
            assert_eq!(
                raw_field.get("default").is_some(),
                expected.is_some(),
                "{}:{}: toml `default` key matches the rules",
                schema.table,
                field.name
            );
            if field.default.is_some() {
                with_default += 1;
            }
        }
    }
    assert_eq!(total, 203, "field total over the 27 schemas");
    assert_eq!(with_default, 40, "fields with a derivable empty value");
}

#[test]
fn spot_checks_from_the_kit_markers() {
    let schemas = RecordSchema::load_dir(records_dir()).expect("record schemas load");
    assert_eq!(schemas.len(), 27);
    let zero = Some(serde_json::json!(0));

    // `zero` markers: the empty flag set is the 0 constant.
    assert_eq!(schemas["troops"].field("troop_flags").expect("troop_flags").default, zero); // tf_male = 0
    assert_eq!(schemas["skills"].field("skill_flags").expect("skill_flags").default, zero); // sf_base_att_str = 0
    assert_eq!(schemas["parties"].field("ai_behavior").expect("ai_behavior").default, zero); // ai_bhvr_hold = 0
    // `none = 0` markers: 0 is "nothing" (no_menu / no_scene).
    assert_eq!(schemas["parties"].field("menu").expect("menu").default, zero);
    assert_eq!(schemas["parties"].field("ai_target").expect("ai_target").default, zero);
    assert_eq!(schemas["party_templates"].field("menu").expect("menu").default, zero);
    // Named-0 `none`: the kit states this default itself ("Use pt_none as the default
    // value", module_parties.py:15; pt_none = 0, ID_party_templates.py:1). Fresh atlas
    // scan: 240/240 parties carry 0 here; parties.txt (baseline-identical) agrees 240/240.
    assert_eq!(
        schemas["parties"].field("party_template").expect("party_template").default, zero,
        "pt_none is the kit-stated default"
    );
    assert!(
        !schemas["parties"].field("party_template").expect("party_template").is_required(),
        "a stated default fills the field"
    );
    assert_eq!(schemas["troops"].field("scene").expect("scene").default, zero);
    assert_eq!(schemas["troops"].field("upgrade_1").expect("upgrade_1").default, zero);
    // Plain flags bitsets and lists: empty set / empty list.
    assert_eq!(schemas["meshes"].field("mesh_flags").expect("mesh_flags").default, zero);
    assert_eq!(schemas["quests"].field("quest_flags").expect("quest_flags").default, zero);
    assert_eq!(
        schemas["troops"].field("inventory").expect("inventory").default,
        Some(serde_json::json!([]))
    );
    assert_eq!(
        schemas["items"].field("sold_in").expect("sold_in").default,
        Some(serde_json::json!([]))
    );
    // I5 asset-name typing (2026-12-13): string-valued mesh/resource/file fields
    // are `text` (atlas holds the name itself, never a table index, so `ref:`
    // would mis-decode); list-valued ones are `list:` with the [] default.
    assert_eq!(schemas["sounds"].field("field_3").expect("field_3").default, Some(serde_json::json!([])));
    assert_eq!(
        schemas["skins"].field("hair_meshes").expect("hair_meshes").default,
        Some(serde_json::json!([]))
    );
    assert_eq!(
        schemas["items"].field("meshes").expect("meshes").default,
        Some(serde_json::json!([]))
    );
    let resource: &FieldSchema = schemas["meshes"].field("resource_name").expect("resource_name");
    assert_eq!(resource.default, None);
    assert!(resource.is_required(), "a resource name is never derivable");

    // No derivation in the file -> no default, handled as absent (None).
    let name: &FieldSchema = schemas["troops"].field("name").expect("name");
    assert_eq!(name.default, None);
    assert!(name.is_required());
    // A flags field carrying id/type enum groups states no empty value.
    assert_eq!(schemas["dialogs"].field("dialogue_partner").expect("dialogue_partner").default, None);
    assert_eq!(schemas["scene_props"].field("scene_prop_flags").expect("scene_prop_flags").default, None);
    assert_eq!(schemas["items"].field("item_flags").expect("item_flags").default, None);
    // `no_faction = -1` (header_parties.py:50) is defined but never used as a record
    // value anywhere in the kit, and neither sentinel occurs in the data: fresh atlas
    // scan counts 0 occurrences of -1 and of fac_no_faction (0) across parties (240),
    // party_templates (63) and troops (1072) faction fields; parties.txt agrees.
    // Two candidate sentinels and no kit statement -> no invented default.
    for (table, field) in [("parties", "faction"), ("party_templates", "faction"), ("troops", "faction")] {
        assert_eq!(
            schemas[table].field(field).expect(field).default, None,
            "{table}.{field}: no_faction is not a stated record default"
        );
    }
    // Table files whose fields are all raw state no defaults at all.
    for table in ["scripts", "strings", "triggers", "info_pages", "tableau_materials"] {
        assert!(
            schemas[table].fields.iter().all(|f| f.default.is_none()),
            "{table}: no derivable defaults"
        );
    }
}

#[test]
fn absent_default_is_none_and_required_follows_optional() {
    let text = r#"
table = "widgets"
kind = "widget"
id_prefix = "w_"

[[fields]]
name = "id"
ty = "raw"
source = "module_widgets.py:1"

[[fields]]
name = "flags"
ty = "flags:wf_"
default = 0
source = "module_widgets.py:2"

[[fields]]
name = "note"
ty = "raw"
optional = true
source = "module_widgets.py:3"
"#;
    let schema = RecordSchema::from_toml_str(text).expect("synthetic schema parses");
    let id = schema.field("id").expect("id");
    assert_eq!(id.default, None);
    assert!(id.is_required(), "no default and not optional: required");
    let flags = schema.field("flags").expect("flags");
    assert_eq!(flags.default, Some(serde_json::json!(0)));
    assert!(!flags.is_required(), "a stated default fills the field");
    let note = schema.field("note").expect("note");
    assert_eq!(note.default, None);
    assert!(!note.is_required(), "optional without a default: absent stays absent");
}

#[test]
fn duplicate_field_names_are_rejected() {
    let text = r#"
table = "widgets"
kind = "widget"
id_prefix = "w_"

[[fields]]
name = "id"
ty = "raw"
source = "module_widgets.py:1"

[[fields]]
name = "id"
ty = "raw"
source = "module_widgets.py:2"
"#;
    let err = RecordSchema::from_toml_str(text).expect_err("duplicate field must be rejected");
    assert!(err.to_string().contains("twice"), "error names the problem: {err}");
}

#[test]
fn duplicate_table_in_one_dir_is_rejected_naming_both_files() {
    let dir = std::env::temp_dir().join(format!("uw-schema-dup-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let body = r#"
table = "widgets"
kind = "widget"
id_prefix = "w_"

[[fields]]
name = "id"
ty = "raw"
source = "module_widgets.py:1"
"#;
    std::fs::write(dir.join("widgets.toml"), body).expect("first schema");
    std::fs::write(dir.join("widgets_copy.toml"), body).expect("second schema");
    let err = RecordSchema::load_dir(&dir).expect_err("two files, one table: refused, not last-one-wins");
    let msg = err.to_string();
    assert!(msg.contains("widgets"), "names the table: {msg}");
    assert!(msg.contains("widgets.toml") && msg.contains("widgets_copy.toml"), "names both files: {msg}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn unsupported_ty_and_bad_none_are_rejected_bits_is_accepted() {
    // A `ty` the record reader refuses must not pass this path either.
    let bad_ty = r#"
table = "widgets"
kind = "widget"
id_prefix = "w_"

[[fields]]
name = "id"
ty = "bogus_type"
source = "module_widgets.py:1"
"#;
    let err = RecordSchema::from_toml_str(bad_ty).expect_err("unknown ty refused");
    assert!(err.to_string().contains("bogus_type"), "{err}");

    // Nested inside list: the same syntax check recurses.
    let bad_nested = bad_ty.replace("bogus_type", "list:bogus_type");
    assert!(RecordSchema::from_toml_str(&bad_nested).is_err(), "list:<bad> refused");

    // `bits` is accepted here: FieldSchema carries no parts (the Schema reader
    // enforces parts); every real kit-meta schema with bits must keep loading.
    let bits = bad_ty.replace("bogus_type", "bits");
    assert!(RecordSchema::from_toml_str(&bits).is_ok(), "bits accepted on this path");

    // `none` must be a non-negative integer, like the Schema reader demands.
    let bad_none = r#"
table = "widgets"
kind = "widget"
id_prefix = "w_"

[[fields]]
name = "menu"
ty = "ref:menus"
none = -1
source = "module_widgets.py:1"
"#;
    let err = RecordSchema::from_toml_str(bad_none).expect_err("negative none refused");
    assert!(err.to_string().contains("none"), "{err}");
    let good_none = bad_none.replace("none = -1", "none = 0");
    assert!(RecordSchema::from_toml_str(&good_none).is_ok(), "none = 0 accepted");
}

#[test]
fn unknown_table_and_missing_file_are_absent_not_panics() {
    let schemas = RecordSchema::load_dir(records_dir()).expect("record schemas load");
    assert!(schemas.get("no_such_table").is_none());
    assert!(schemas["troops"].field("no_such_field").is_none());
    let missing = records_dir().join("no_such_schema.toml");
    assert!(RecordSchema::from_path(&missing).is_err());
}
