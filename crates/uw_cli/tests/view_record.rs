//! F10: `uw view` shows a menu or a dialog state as one whole record. The menu view carries the record's
//! flags, text and mesh, its enter block with the menus it jumps to, and every option under its
//! `menu.<name>.<option>` key with the menus its consequences jump to; an option the atlas does not
//! read as a list is shown as it is, never dropped. The dialog view heads the whole state with
//! `dialog.<state>[0..N]` and notes a consequence that jumps to a menu. The `village` menu below is
//! the golden (ROADMAP F10): the shape of Native's `menu_village` in `module_game_menus.py`.

use std::fs;
use std::path::Path;
use std::process::Command;

fn run_view(args: &[&str]) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_uw"))
        .arg("view")
        .args(args)
        .env("UW_NO_AUTO_SETUP", "1")
        .output()
        .expect("run uw view");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    (out.status.success(), text)
}

/// The position of `needle` in `haystack`; fails naming `what` when it is absent.
fn at(haystack: &str, needle: &str, what: &str) -> usize {
    haystack.find(needle).unwrap_or_else(|| panic!("{what} missing ({needle:?}) in:\n{haystack}"))
}

#[test]
fn view_record_menu_village_and_dialog_state_are_single_views() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("uw-view-record");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let atlas_path = dir.join("atlas.json");
    let atlas_json = r#"{
  "schema": 1,
  "kit_hash": "view-record",
  "ops": [
    {"name": "assign", "code": 4, "line": 1, "signature": "", "lhs": true, "can_fail": false, "global_lhs": true},
    {"name": "eq", "code": 31, "line": 2, "signature": "", "lhs": false, "can_fail": true, "global_lhs": false},
    {"name": "jump_to_menu", "code": 2060, "line": 3, "signature": "", "lhs": false, "can_fail": false, "global_lhs": false}
  ],
  "hooks": [],
  "ranges": [],
  "constants": [],
  "tables": {
    "menus": {
      "module": "module_game_menus", "var": "game_menus", "id_file": "ID_menus", "id_prefix": "menu_", "ref_tag": "mnu",
      "entries": [
        {"index": 0, "name": "village", "id": "menu_village", "dup": null, "line": 7340, "value": [
          "village", 2, "You enter the village of {s10}.", "none",
          {"list": [[4, "$current_town", "$g_encountered_party"], [2060, "mnu_village_loot_continue"], [2060, "$auto_enter_menu_in_center"]]},
          {"list": [
            ["talk_to_elder", {"list": [[31, "$current_town", 1]]}, "Talk to the village elder.", {"list": [[2060, "mnu_village_elder"]]}],
            ["leave", {"list": []}, "Leave.", {"list": []}]
          ]}
        ]},
        {"index": 1, "name": "village_elder", "id": "menu_village_elder", "dup": null, "line": 7400, "value": [
          "village_elder", 0, "The elder looks up.", "none", {"list": []},
          {"list": [["back", {"list": []}, "Leave him be.", {"list": []}], "oops"]}
        ]},
        {"index": 2, "name": "village_loot_continue", "id": "menu_village_loot_continue", "dup": null, "line": 7410, "value": [
          "village_loot_continue", 0, "Continue.", "none", {"list": []}, {"list": []}
        ]}
      ]
    },
    "dialogs": {
      "module": "module_dialogs", "var": "dialogs", "id_file": null, "id_prefix": null, "ref_tag": null,
      "entries": [
        {"index": 0, "name": null, "id": null, "dup": null, "line": 10, "value": {"list": [
          4095, "start", {"list": [[31, 1, 0]]}, "Warning: This line is never displayed.", "close_window", {"list": []}
        ]}},
        {"index": 1, "name": null, "id": null, "dup": null, "line": 20, "value": {"list": [
          4095, "start", {"list": []}, "Greetings, traveler.", "village_talk", {"list": [[2060, "mnu_village"]]}
        ]}},
        {"index": 2, "name": null, "id": null, "dup": null, "line": 30, "value": {"list": [
          4095, "village_talk", {"list": []}, "So be it.", "close_window", {"list": []}
        ]}}
      ]
    }
  }
}"#;
    fs::write(&atlas_path, atlas_json).unwrap();
    let atlas = atlas_path.to_str().unwrap();

    // 1. `uw view menu.village`: the whole record in one view — flags, text, mesh (F10 fields the
    // view used to drop), the enter block, its jumps in order, then every option with its jump.
    let (ok, out) = run_view(&["menu.village", "--atlas", atlas]);
    assert!(ok, "{out}");
    assert!(
        out.contains("menu.village\n  flags: 2\n  text: \"You enter the village of {s10}.\"\n  mesh: \"none\"\n"),
        "{out}"
    );
    let enter = at(&out, "  enter:\n", "enter block");
    let jumps = at(&out, "  jumps: menu.village_loot_continue, $auto_enter_menu_in_center\n", "enter jumps");
    let elder = at(
        &out,
        "  menu.village.talk_to_elder  \"Talk to the village elder.\" -> menu.village_elder\n",
        "talk_to_elder option with its jump",
    );
    let leave = at(&out, "  menu.village.leave  \"Leave.\"\n", "leave option without a jump");
    assert!(enter < jumps && jumps < elder && elder < leave, "record order broken:\n{out}");
    assert!(out.contains("    when:\n"), "the option condition block:\n{out}");
    assert!(out.contains("    body:\n"), "the option consequence block:\n{out}");

    // 2. An option the atlas does not read as a list stays visible as it is; it is not dropped.
    let (ok, out) = run_view(&["menu.village_elder", "--atlas", atlas]);
    assert!(ok, "{out}");
    assert!(out.contains("  menu.village_elder.back  \"Leave him be.\"\n"), "{out}");
    assert!(out.contains("  ? unreadable option \"oops\"\n"), "{out}");

    // 3. `uw view dialog.start`: the whole state under one header naming its range, every line
    // with its key, and the consequence's menu jump beside the next state.
    let (ok, out) = run_view(&["dialog.start", "--atlas", atlas]);
    assert!(ok, "{out}");
    assert!(out.starts_with("dialog.start (2 lines, dialog.start[0..2])\n"), "{out}");
    assert!(out.contains("dialog.start[0]"), "{out}");
    assert!(out.contains("dialog.start[1]"), "{out}");
    assert!(out.contains("-> village_talk"), "{out}");
    assert!(out.contains("  menu jumps: menu.village\n"), "{out}");

    // 4. A one-line state heads with the singular; one requested line carries no whole-state header.
    let (ok, out) = run_view(&["dialog.village_talk", "--atlas", atlas]);
    assert!(ok, "{out}");
    assert!(out.starts_with("dialog.village_talk (1 line, dialog.village_talk[0..1])\n"), "{out}");

    let (ok, out) = run_view(&["dialog.start[1]", "--atlas", atlas]);
    assert!(ok, "{out}");
    assert!(!out.contains("(2 lines"), "a single line is not the whole state:\n{out}");
    assert!(out.contains("  menu jumps: menu.village\n"), "{out}");

    let _ = fs::remove_dir_all(&dir);
}
