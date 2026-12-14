//! E11k: every one of the kit's 27 tables can be overridden in core UW (named records, duplicate `#n`
//! entries, dialog lines, menu enter blocks and options, triggers, simple triggers, mission template
//! triggers, presentation triggers, scripts), including conditional Native-or-new (`when c` and
//! `if c { ... } else { native() }`), `when false` on executable tables, and real Module System 1.171
//! Python 2.7 compilation (which also exercises `uw_runtime.line_ops` and `index_ops` at runtime).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").canonicalize().unwrap();
    match root.to_str().and_then(|s| s.strip_prefix(r"\\?\")) {
        Some(plain) => PathBuf::from(plain),
        None => root,
    }
}

fn find_up(rel: &str) -> Option<PathBuf> {
    repo().ancestors().map(|dir| dir.join(rel)).find(|path| path.exists())
}

fn from_env(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

#[test]
#[ignore = "heavy: all-27-tables override with a full kit build; run with -- --ignored"]
fn all_27_tables_override_and_build_with_real_kit() {
    let kit = from_env("UW_KIT_DIR").or_else(|| find_up("Module_system 1.171")).filter(|p| p.is_dir());
    let atlas = from_env("UW_ATLAS").or_else(|| find_up("target/uw-staging/atlas.json")).filter(|p| p.is_file());
    let python = from_env("UW_PYTHON").or_else(|| Some(PathBuf::from(r"C:\Python27\python.exe"))).filter(|p| p.is_file());
    let (Some(kit), Some(atlas), Some(python)) = (kit, atlas, python) else {
        eprintln!("override_tables: skipped (kit, atlas or Python 2.7 missing)");
        return;
    };

    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("override-all-27");
    let _ = fs::remove_dir_all(&root);
    let mod_dir = root.join("all_tables_mod");
    let home = root.join("home");
    fs::create_dir_all(&mod_dir).unwrap();

    // Covers all 27 tables in Mount & Blade: Warband 1.171:
    //  1. animations          (record)
    //  2. dialogs             (line text + conditional body -> exercises uw_runtime.line_ops!)
    //  3. factions            (record)
    //  4. info_pages          (record, ref_tag = None)
    //  5. items               (record with duplicate occurrence #2)
    //  6. map_icons           (record)
    //  7. menus               (menu enter + option conditional body)
    //  8. meshes              (record)
    //  9. mission_templates   (trigger conditional + when false)
    // 10. music               (record via `track.<id>`)
    // 11. particle_systems    (record)
    // 12. parties             (record)
    // 13. party_templates     (record)
    // 14. postfx_params       (record, ref_tag = None)
    // 15. presentations       (trigger conditional)
    // 16. quests              (record)
    // 17. scene_props         (record)
    // 18. scenes              (record)
    // 19. scripts             (conditional + when false)
    // 20. simple_triggers     (conditional + when false -> exercises uw_runtime.index_ops!)
    // 21. skills              (record)
    // 22. skins               (record, ref_tag = None & entry.name = None)
    // 23. sounds              (record, field_1 id)
    // 24. strings             (record, field_1 id + duplicate occurrence #2)
    // 25. tableau_materials   (record)
    // 26. triggers            (when false + conditional -> exercises uw_runtime.index_ops!)
    // 27. troops              (record)
    let main_uw = r#"var mode = 0

override animation.stand {
    animation_flags 0
}
override dialog.start[1] "Halt, traveler." {
    if mode == 1 {
        mode = 2
    } else {
        native()
    }
}
override dialog.start[2] when false
override faction.kingdom_1 {
    name "Kingdom of Swadia (UW)"
}
override info_page.morale {
    name "Morale (UW)"
}
override item.tutorial_sword#2 {
    name "Practice Blade (UW)"
}
override map_icon.player {
    scale 0.16
}
override menu.camp {
    mode = 1
    native()
}
override menu.camp.camp_action {
    if mode == 2 {
        mode = 3
    } else {
        native()
    }
}
override menu.camp.camp_wait_here when false
override mesh.pic_bandits {
    translation_x 0
}
override mission_template.town_default[0] {
    if mode == 1 {
        mode = 4
    } else {
        native()
    }
}
override mission_template.town_default[1] when false
override track.bogus {
    track_file "cant_find_this.ogg"
}
override particle_system.game_rain {
    number_particles_per_second 450
}
override party.main_party {
    name "Main Party"
}
override party_template.none {
    name "none"
}
override postfx_param.default {
    tonemap_operator_type 0
}
override presentation.game_credits[0] when mode == 9 {
    mode = 10
}
override quest.deliver_message {
    quest_name "Deliver Message to {s13}"
}
override scene_prop.invalid_object {
    mesh_name "question_mark"
}
override scene.random_scene {
    mesh_name "none"
}
override script.game_get_troop_wage(troop, party) -> number when mode == 7 {
    return 1
}
override simple_trigger[0] when mode == 5 {
    mode = 6
}
override simple_trigger[1] when false
override skill.trade {
    maximum_level 10
}
override skin.man {
    body_mesh "man_body"
}
override sound.click {
    field_3 ["drum_3.ogg"]
}
override string.npc2_kingsupport_2#2 {
    field_2 "UW test string"
}
override tableau_material.game_character_sheet {
    width 1024
}
override trigger[0] {
    if mode == 3 {
        mode = 4
    } else {
        native()
    }
}
override trigger[1] when false
override troop.swadian_recruit {
    level 5
}
"#;
    fs::write(mod_dir.join("main.uw"), main_uw).unwrap();

    let out = Command::new(env!("CARGO_BIN_EXE_uw"))
        .arg("build")
        .arg(&mod_dir)
        .args(["--no-install", "--kit"])
        .arg(&kit)
        .arg("--atlas")
        .arg(&atlas)
        .arg("--python")
        .arg(&python)
        .current_dir(repo())
        .env("UW_HOME", &home)
        .env("UW_NO_AUTO_SETUP", "1")
        .output()
        .expect("run uw build");
    let text = format!("{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert!(out.status.success(), "27-table build failed:\n{text}");

    // Also verify record `when false` is explicitly refused with the saved-game explanation.
    let bad_dir = root.join("bad_record_disable");
    fs::create_dir_all(&bad_dir).unwrap();
    fs::write(bad_dir.join("main.uw"), "override troop.swadian_recruit when false\n").unwrap();
    let bad = Command::new(env!("CARGO_BIN_EXE_uw"))
        .arg("check")
        .arg(&bad_dir)
        .arg("--atlas")
        .arg(&atlas)
        .current_dir(repo())
        .env("UW_HOME", &home)
        .env("UW_NO_AUTO_SETUP", "1")
        .output()
        .expect("run uw check");
    let bad_text = format!("{}\n{}", String::from_utf8_lossy(&bad.stdout), String::from_utf8_lossy(&bad.stderr));
    assert!(!bad.status.success(), "disabling a record must fail:\n{bad_text}");
    assert!(bad_text.contains("never turned off"), "expected saved-game explanation:\n{bad_text}");

    let _ = fs::remove_dir_all(&root);
}
