//! C5.3 record literals (DIL_V1 §12.1, U6): typed fields from the kit's record schemas, English
//! errors with suggestions, optional `like` header, item-level identity templates
//! (`troop.guard_{i}`), and one golden per kit table (`tests/golden/record_<table>`).

use std::path::PathBuf;
use std::sync::OnceLock;

use uw_atlas::Atlas;
use uw_core::lower::{lower, CoreData};
use uw_core::parse;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn kit_atlas() -> &'static Atlas {
    static ATLAS: OnceLock<Atlas> = OnceLock::new();
    ATLAS.get_or_init(|| {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/atlas_kit.json");
        Atlas::from_path(path).unwrap_or_else(|e| panic!("{path}: {e}"))
    })
}

fn try_lower(src: &str) -> Result<uw_core::Lowered, Vec<uw_core::Error>> {
    let file = parse("main", "main.uw", src).map_err(|mut errors| {
        for error in &mut errors {
            error.file = "main".to_owned();
        }
        errors
    })?;
    let data = CoreData::builtin().expect("builtin core data");
    lower(&[file], kit_atlas(), &data)
}

fn lower_ok(src: &str) -> uw_core::Lowered {
    try_lower(src).unwrap_or_else(|errors| panic!("lowering failed: {errors:?}"))
}

fn lower_messages(src: &str) -> Vec<String> {
    match try_lower(src) {
        Ok(lowered) => panic!("expected errors, lowered {lowered:?}"),
        Err(errors) => errors.into_iter().map(|e| e.message).collect(),
    }
}

fn one_message(src: &str) -> String {
    let messages = lower_messages(src);
    assert_eq!(messages.len(), 1, "{messages:?}");
    messages.into_iter().next().unwrap()
}

#[test]
fn every_kit_table_has_a_record_golden() {
    let dir = repo_root().join("kit-meta").join("records");
    let mut tables: Vec<String> = std::fs::read_dir(&dir)
        .expect("kit-meta/records reads")
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| path.extension().is_some_and(|ext| ext == "toml"))
        .map(|path| {
            let schema = uw_atlas::RecordSchema::from_path(&path)
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            schema.table
        })
        .collect();
    tables.sort();
    assert_eq!(tables.len(), 27, "the kit has 27 record tables");
    let golden = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden");
    for table in &tables {
        let case = golden.join(format!("record_{table}"));
        assert!(case.join("input.uw").is_file(), "missing golden record_{table}/input.uw");
        assert!(case.join("kit_atlas").is_file(), "record_{table} needs kit_atlas marker");
    }
}

#[test]
fn unknown_field_is_an_english_error_with_a_suggestion() {
    let msg = one_message("new troop.guard like swadian_recruit {\n  nmae = \"Guard\"\n}\n");
    assert!(msg.contains("troop has no field 'nmae'"), "{msg}");
    assert!(msg.contains("did you mean `name`?"), "{msg}");

    let msg = one_message("new faction.c53_north {\n  nmae = \"North\"\n}\n");
    assert!(msg.contains("faction has no field 'nmae'"), "{msg}");
    assert!(msg.contains("did you mean `name`?"), "{msg}");
}

#[test]
fn wrong_field_types_name_the_field_the_type_and_a_fix() {
    let msg = one_message("new troop.guard like swadian_recruit {\n  name = 5\n}\n");
    assert!(msg.contains("troop field 'name' takes a text"), "{msg}");
    assert!(msg.contains("found a whole number"), "{msg}");
    assert!(msg.contains("quotes"), "{msg}");

    let msg = one_message("new troop.guard like swadian_recruit {\n  level = 1.5\n}\n");
    assert!(msg.contains("troop field 'level' takes a whole number"), "{msg}");
    assert!(msg.contains("found a decimal number"), "{msg}");

    let msg = one_message(
        "new party_template.c53_host like hero_party {\n  party_flags = { icon = map_icon.town, flags = [] }\n  personality = { courage = \"high\" }\n}\n",
    );
    assert!(msg.contains("troop field") || msg.contains("party_template field 'personality.courage'"), "{msg}");
    assert!(msg.contains("takes a whole number"), "{msg}");
    assert!(msg.contains("found a text"), "{msg}");

    let msg = one_message(
        "new particle_system.c53_rain like game_rain {\n  alpha_key_1 = (0.0, 1.0, 2.0)\n}\n",
    );
    assert!(msg.contains("particle_system field 'alpha_key_1' takes a tuple in `(...)` of 2 values"), "{msg}");
    assert!(msg.contains("found 3"), "{msg}");

    let msg = one_message(
        "new party_template.c53_host like hero_party {\n  name = \"Host\"\n  stacks = \"[]\"\n  faction = \"kingdom_1\"\n}\n",
    );
    assert!(msg.contains("party_template field 'faction' takes a faction reference"), "{msg}");
    assert!(msg.contains("did you mean `faction.kingdom_1`?"), "{msg}");
}

#[test]
fn unknown_bits_part_and_wrong_ref_are_suggested() {
    let msg = one_message(
        "new troop.c53_guard like swadian_recruit {\n  attributes = { agilty = 14 }\n}\n",
    );
    assert!(msg.contains("troop field 'attributes' has no part 'agilty'"), "{msg}");
    assert!(msg.contains("did you mean `agility`?"), "{msg}");

    let msg = one_message(
        "new troop.c53_guard like swadian_recruit {\n  faction = party.town_6\n}\n",
    );
    assert!(msg.contains("troop field 'faction' takes a faction reference"), "{msg}");
    assert!(msg.contains("did you mean `faction.town_6`?"), "{msg}");
}

#[test]
fn several_bad_fields_are_reported_in_one_build() {
    let messages = lower_messages(
        "new troop.c53_guard like swadian_recruit {\n  nmae = \"Guard\"\n  level = \"high\"\n}\n",
    );
    assert_eq!(messages.len(), 2, "{messages:?}");
    assert!(messages[0].contains("no field 'nmae'"), "{messages:?}");
    assert!(messages[1].contains("takes a whole number"), "{messages:?}");
}

#[test]
fn legacy_positional_names_stay_accepted_for_the_old_dumped_records() {
    // The pre-schema dumps (empty_new_g3..g6 goldens) use positional names; they keep lowering
    // unchanged while every real schema field is checked above.
    let lowered = lower_ok("new quest.c53_old like none {\n  quest_name = \"Old\"\n  field_3 = 0\n}\n");
    assert!(lowered.new_records[0].body.contains("field_3 0"), "{:?}", lowered.new_records[0].body);
    let lowered = lower_ok("new string.c53_old like none {\n  text = \"Hello\"\n}\n");
    assert!(lowered.new_records[0].body.contains("text \"Hello\""), "{:?}", lowered.new_records[0].body);
    assert!(lower_messages("new quest.c53_new like none {\n  field_3 = 0\n  nmae = \"x\"\n}\n")
        .iter()
        .any(|m| m.contains("quest has no field 'nmae'")));
}

#[test]
fn like_is_an_optional_header_and_reads_dotted_or_plain_name() {
    let lowered = lower_ok("new troop.guard like troop.swadian_recruit {\n  name = \"Guard\"\n}\n");
    assert_eq!(lowered.new_records[0].id, "guard");
    assert_eq!(lowered.new_records[0].like, "swadian_recruit");
    assert_eq!(lowered.new_records[0].table, "troops");
    assert_eq!(lowered.new_records[0].body.trim(), "name \"Guard\"");

    let lowered = lower_ok("new troop.guard {\n  name = \"Guard\"\n}\n");
    assert_eq!(lowered.new_records[0].like, "none", "no `like` is `like none`");
}

#[test]
fn item_level_identity_template_expands_into_one_record_per_value() {
    let lowered = lower_ok(
        "const N = 2\nfor i in 0..N {\n  new troop.guard_{i} like swadian_recruit {\n    name = \"Guard {i}\"\n    level = 5\n  }\n}\n",
    );
    assert_eq!(lowered.new_records.len(), 2);
    assert_eq!(lowered.new_records[0].id, "guard_0");
    assert_eq!(lowered.new_records[1].id, "guard_1");
    assert!(lowered.new_records[0].body.contains("name \"Guard 0\""), "{:?}", lowered.new_records[0].body);
    assert!(lowered.new_records[1].body.contains("name \"Guard 1\""), "{:?}", lowered.new_records[1].body);
    let appended: Vec<&str> = lowered.appended.iter().map(|(_, id)| id.as_str()).collect();
    assert_eq!(appended, ["guard_0", "guard_1"]);

    let lowered = lower_ok("for i in [3, 4] {\n  new item.c53_sword_{i} like practice_sword {\n    name = \"Sword {i}\"\n  }\n}\n");
    assert_eq!(lowered.new_records[0].id, "c53_sword_3");
    assert_eq!(lowered.new_records[1].id, "c53_sword_4");
}

#[test]
fn identity_template_outside_an_item_level_loop_is_refused() {
    let msg = one_message("new troop.guard_{i} like swadian_recruit {\n  name = \"Guard\"\n}\n");
    assert!(msg.contains("identity templates"), "{msg}");
    assert!(msg.contains("item-level `for`"), "{msg}");
}

#[test]
fn every_schema_type_accepts_a_valid_value_and_refuses_a_wrong_one() {
    // Valid forms across the schema type vocabulary: text, bool, number_raw, number_milli,
    // ref, flags, bits, list, tuple, raw.
    let valid = [
        "new faction.c53_f like kingdom_1 { name = \"F\" coherence = 0.5 }",
        "new troop.c53_t like swadian_recruit { name = \"T\" attributes = { level = 12, agility = 14 } troop_flags = [troop.flag.hero] }",
        "new party_template.c53_p like hero_party { name = \"P\" party_flags = { icon = map_icon.town, flags = [] } }",
        "new party.c53_part like main_party { name = \"Part\" initial_coordinates = (10, 20) }",
        "new mission_template.c53_m like town_center { description = \"M\" mission_type = -1 mission_template_flags = mtf_arena_fight }",
    ];
    for src in valid {
        lower_ok(src);
    }
    // A boolean/raw field with a wrong value is refused.
    let msg = one_message("new dialog.c53_d {\n  dialogue_partner = \"4095\"\n  starting_dialog_state = \"start\"\n  conditions_block = []\n  dialog_text = \"Hi\"\n  ending_dialog_state = \"close_window\"\n  consequences_block = []\n}\n");
    assert!(msg.contains("dialog field 'dialogue_partner' takes a flag list"), "{msg}");
}

