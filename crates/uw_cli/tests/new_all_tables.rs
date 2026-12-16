//! ROADMAP I6: All 27 Native tables support from-scratch `new <kind>.<id> { ... }`
//! declarations without `like` (including `ref_tag`-less tables: `info_pages`,
//! `postfx_params`, `skins`, `dialogs`, `triggers`, `simple_triggers`), verified
//! end-to-end through `uw_core::parse` -> `uw_core::lower` AND the real `uw check`
//! record-patching pipeline.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::process::Command;

use uw_atlas::Atlas;
use uw_decomp::records::Schema;

fn uw_bin() -> &'static str {
    env!("CARGO_BIN_EXE_uw")
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
}

fn load_atlas_and_schemas() -> Option<(PathBuf, Atlas, Vec<Schema>)> {
    let root = repo_root();
    let atlas_path = root.join("target").join("uw-staging").join("atlas.json");
    if !atlas_path.is_file() {
        return None;
    }
    let atlas = Atlas::from_path(&atlas_path)
        .unwrap_or_else(|e| panic!("atlas at {}: {e}", atlas_path.display()));
    let mut schemas = Vec::new();
    let dir = root.join("kit-meta").join("records");
    for entry in std::fs::read_dir(&dir).expect("read kit-meta/records") {
        let path = entry.expect("entry").path();
        if path.extension().and_then(|e| e.to_str()) == Some("toml") {
            let text = std::fs::read_to_string(&path).expect("read schema");
            schemas.push(
                Schema::from_toml(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display())),
            );
        }
    }
    schemas.sort_by(|a, b| a.table.cmp(&b.table));
    Some((atlas_path, atlas, schemas))
}

#[test]
fn all_27_tables_lower_and_pass_uw_check_without_like() {
    let Some((atlas_path, atlas, schemas)) = load_atlas_and_schemas() else {
        eprintln!("skipping new_all_tables: target/uw-staging/atlas.json not present in clean-room CI");
        return;
    };
    assert_eq!(schemas.len(), 27, "expected all 27 Warband table schemas");

    // One genuine from-scratch `new <kind>.<id> { ... }` declaration per table (no `like`).
    let cases: &[(&str, &str)] = &[
        (
            "animations",
            "new animation.uw_probe_anim {\n  animation_flags = {}\n  animation_sequences = \"[]\"\n}",
        ),
        (
            "dialogs",
            "new dialog.uw_probe_dlg {\n  dialogue_partner = [plyr]\n  starting_dialog_state = \"start\"\n  conditions_block = \"[]\"\n  dialog_text = \"Selam!\"\n  ending_dialog_state = \"close_window\"\n  consequences_block = \"[]\"\n}",
        ),
        (
            "factions",
            "new faction.uw_probe_fac {\n  name = \"Probe Kingdom\"\n  faction_flags = {}\n  coherence = 0.5\n  ranks = \"[]\"\n}",
        ),
        (
            "info_pages",
            "new info_page.uw_probe_page {\n  name = \"Probe Lore\"\n  field_3 = \"World history.\"\n}",
        ),
        (
            "items",
            "new item.uw_probe_item {\n  name = \"Probe Blade\"\n  item_flags = [itp_type_one_handed_wpn]\n  item_capabilities = []\n  value = 250\n  item_stats = { weight = 2 }\n}",
        ),
        (
            "map_icons",
            "new map_icon.uw_probe_icon {\n  mesh_name = \"player\"\n  scale = 0.3\n  sound = sound.footstep_grass\n}",
        ),
        (
            "menus",
            "new menu.uw_probe_menu {\n  flags = {}\n  text = \"Probe menu\"\n  mesh_name = \"none\"\n  operations = \"[]\"\n  options = \"[]\"\n}",
        ),
        (
            "meshes",
            "new mesh.uw_probe_mesh {\n  resource_name = \"white_plane\"\n  translation_x = 0\n  translation_y = 0\n  translation_z = 0\n  rotation_x = 0\n  rotation_y = 0\n  rotation_z = 0\n  scale_x = 1\n  scale_y = 1\n  scale_z = 1\n}",
        ),
        (
            "mission_templates",
            "new mission_template.uw_probe_mt {\n  mission_type = 0\n  description = \"Probe arena\"\n  triggers = \"[]\"\n}",
        ),
        (
            "music",
            "new track.uw_probe_track {\n  track_file = \"probe.ogg\"\n  track_flags = [mtf_sit_travel]\n  continue_track_flags = []\n}",
        ),
        (
            "particle_systems",
            "new particle_system.uw_probe_psys {\n  mesh_name = \"prt_mesh_smoke_1\"\n  number_particles_per_second = 5\n  particle_life = 1.0\n  damping = 0.5\n  gravity_strength = 0.0\n  turbulance_size = 1.0\n  turbulance_strength = 1.0\n  alpha_key_1 = (0.0, 1.0)\n  alpha_key_2 = (1.0, 0.0)\n  red_key_1 = (0.0, 1.0)\n  red_key_2 = (1.0, 1.0)\n  green_key_1 = (0.0, 1.0)\n  green_key_2 = (1.0, 1.0)\n  blue_key_1 = (0.0, 1.0)\n  blue_key_2 = (1.0, 1.0)\n  scale_key_1 = (0.0, 1.0)\n  scale_key_2 = (1.0, 2.0)\n  emit_box_size = (0.1, 0.1, 0.1)\n  emit_velocity = (0.0, 0.0, 1.0)\n  emit_direction_randomness = 0.5\n}",
        ),
        (
            "parties",
            "new party.uw_probe_party {\n  name = \"Probe Hold\"\n  party_flags = { icon = map_icon.town }\n  faction = faction.commoners\n  personality = { courage = 8 }\n  initial_coordinates = (10.5, -4.25)\n}",
        ),
        (
            "party_templates",
            "new party_template.uw_probe_pt {\n  name = \"Probe Patrol\"\n  party_flags = {}\n  faction = faction.commoners\n  personality = { courage = 8 }\n  stacks = \"[]\"\n}",
        ),
        (
            "postfx_params",
            "new postfx_param.uw_probe_pfx {\n  tonemap_operator_type = 2\n}",
        ),
        (
            "presentations",
            "new presentation.uw_probe_prsnt {\n  background_mesh = mesh.load_window\n  triggers = \"[]\"\n}",
        ),
        (
            "quests",
            "new quest.uw_probe_qst {\n  quest_name = \"Probe Quest\"\n  description = \"Deliver cargo.\"\n}",
        ),
        (
            "scene_props",
            "new scene_prop.uw_probe_spr {\n  scene_prop_flags = []\n  mesh_name = \"wood_heap_a\"\n  physics_object_name = \"bo_wood_heap_a\"\n  triggers = \"[]\"\n}",
        ),
        (
            "scenes",
            "new scene.uw_probe_scn {\n  mesh_name = \"none\"\n  body_name = \"none\"\n  min_position = (-100, -100)\n  max_position = (100, 100)\n  water_level = -100\n  terrain_code = \"0x0000000030000500000d234800003dc900004966000048e3\"\n}",
        ),
        (
            "scripts",
            "new script.uw_probe_script {\n  operation_block = \"[]\"\n}",
        ),
        (
            "simple_triggers",
            "new simple_trigger.uw_probe_st {\n  check_interval = 24\n  operation_block = \"[]\"\n}",
        ),
        (
            "skills",
            "new skill.uw_probe_skl {\n  name = \"Probe Craft\"\n  maximum_level = 10\n  description = \"Improves crafting.\"\n}",
        ),
        (
            "skins",
            "new skin.uw_probe_skin {\n  body_mesh = \"man_body\"\n  calf_mesh = \"man_calf_l\"\n  hand_mesh = \"m_handL\"\n  head_mesh = \"male_head\"\n  skeleton_name = \"skel_human\"\n  scale = 1.0\n  blood_particles_1 = particle_system.game_blood\n  blood_particles_2 = particle_system.game_blood_2\n}",
        ),
        (
            "sounds",
            "new sound.uw_probe_snd {\n  field_1 = \"probe.ogg\"\n  field_2 = [sf_2d]\n}",
        ),
        (
            "strings",
            "new string.uw_probe_str {\n  field_1 = \"uw_probe_str\"\n  field_2 = \"Hello from scratch\"\n}",
        ),
        (
            "tableau_materials",
            "new tableau_material.uw_probe_tab {\n  tableau_flags = 0\n  sample_material_name = \"sample_shield_round_1\"\n  width = 512\n  height = 512\n  mesh_min_x = 0\n  mesh_min_y = 0\n  mesh_max_x = 0\n  mesh_max_y = 0\n  operations = \"[]\"\n}",
        ),
        (
            "triggers",
            "new trigger.uw_probe_trig {\n  check_interval = 1.0\n  delay_interval = 0.0\n  rearm_interval = 0.0\n  conditions_block = \"[]\"\n  consequences_block = \"[]\"\n}",
        ),
        (
            "troops",
            "new troop.uw_probe_trp {\n  name = \"Probe Guard\"\n  plural_name = \"Probe Guards\"\n  reserved = 0\n  faction = faction.commoners\n  attributes = { strength = 10, level = 5 }\n  weapon_proficiencies = {}\n  skills = {}\n  face_code = 0\n}",
        ),
    ];

    let covered: BTreeSet<&str> = cases.iter().map(|(t, _)| *t).collect();
    let expected: BTreeSet<&str> = schemas.iter().map(|s| s.table.as_str()).collect();
    assert_eq!(covered, expected, "test must cover all 27 schema tables exactly");

    let mut source = String::from("on game.start {\n  display.message(\"27 tables\")\n}\n\n");
    for (_, decl) in cases {
        source.push_str(decl);
        source.push_str("\n\n");
    }

    // 1. Core parse & lower verifies all 27 tables lower with like = "none".
    let file = uw_core::parse("main", "main.uw", &source)
        .unwrap_or_else(|errs| panic!("parse failed: {errs:#?}"));
    let data = uw_core::lower::CoreData::builtin().expect("builtin core data");
    let lowered = uw_core::lower::lower(&[file], &atlas, &data)
        .unwrap_or_else(|errs| panic!("lower failed: {errs:#?}"));

    assert_eq!(
        lowered.new_records.len(),
        27,
        "expected 27 lowered new records, got {}",
        lowered.new_records.len()
    );
    let lowered_tables: BTreeSet<&str> = lowered.new_records.iter().map(|r| r.table.as_str()).collect();
    assert_eq!(lowered_tables, expected, "every table must lower into Lowered.new_records");
    for rec in &lowered.new_records {
        assert_eq!(
            rec.like, "none",
            "table {} record {} should have like = \"none\"",
            rec.table, rec.id
        );
    }

    // 2. End-to-end `uw check` verifies full record schema validation & patch assembly for all 27 tables.
    let dir = std::env::temp_dir().join(format!("uw-new-all-tables-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("features")).unwrap();
    std::fs::write(dir.join("uw.toml"), "base = \"native\"\n").unwrap();
    std::fs::write(dir.join("main.uw"), &source).unwrap();

    let out = Command::new(uw_bin())
        .args(["check", &dir.to_string_lossy()])
        .env("UW_ATLAS", &atlas_path)
        .current_dir(repo_root())
        .output()
        .expect("run uw check on 27-table project");
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        out.status.success(),
        "27-table `uw check` failed!\nstdout:\n{stdout}\nstderr:\n{stderr}"
    );
}
