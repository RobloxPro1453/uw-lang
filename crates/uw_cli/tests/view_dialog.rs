//! E9: `uw view` shows Native dialog lines with their K8 `dialog.<state>[n]` keys (0-based in kit order,
//! preparation lines included), lists dialog states, shows menu option keys (`menu.<name>.<option>`), and
//! preserves operation-coverage measure mode when run with no target.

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

#[test]
fn view_dialog_prints_k8_keys_and_validates_state_and_index() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("uw-view-dialog");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let atlas_path = dir.join("atlas.json");
    let atlas_json = r#"{
  "schema": 1,
  "kit_hash": "view-dialog",
  "ops": [
    {"name": "eq", "code": 31, "line": 1, "signature": "", "lhs": false, "can_fail": true, "global_lhs": false},
    {"name": "display_message", "code": 1106, "line": 2, "signature": "", "lhs": false, "can_fail": false, "global_lhs": false},
    {"name": "jump_to_menu", "code": 2060, "line": 3, "signature": "", "lhs": false, "can_fail": false, "global_lhs": false}
  ],
  "hooks": [],
  "ranges": [],
  "constants": [],
  "tables": {
    "dialogs": {
      "module": "module_dialogs", "var": "dialogs", "id_file": null, "id_prefix": null, "ref_tag": null,
      "entries": [
        {"index": 0, "name": null, "id": null, "dup": null, "line": 10, "value": {"list": [
          4095, "start", {"list": [[31, 1, 0]]}, "Warning: This line is never displayed.", "close_window", {"list": []}
        ]}},
        {"index": 1, "name": null, "id": null, "dup": null, "line": 20, "value": {"list": [
          4095, "start", {"list": []}, "Greetings, traveler.", "lord_talk", {"list": [[1106, "@Welcome"]]}
        ]}},
        {"index": 2, "name": null, "id": null, "dup": null, "line": 30, "value": {"list": [
          65535, "lord_talk", {"list": []}, "Farewell.", "close_window", {"list": []}
        ]}}
      ]
    },
    "menus": {
      "module": "module_game_menus", "var": "game_menus", "id_file": "ID_menus", "id_prefix": "menu_", "ref_tag": "mnu",
      "entries": [
        {"index": 0, "name": "camp", "id": "menu_camp", "dup": null, "line": 1, "value": [
          "camp", 0, "You make camp.", "none", {"list": []},
          {"list": [["camp_action", {"list": []}, "Take an action.", {"list": [[2060, "mnu_camp"]]}]]}
        ]}
      ]
    }
  }
}"#;
    fs::write(&atlas_path, atlas_json).unwrap();
    let atlas = atlas_path.to_str().unwrap();

    // 1. `uw view dialogs` lists states with line counts and ranges.
    let (ok, out) = run_view(&["dialogs", "--atlas", atlas]);
    assert!(ok, "{out}");
    assert!(out.contains("dialog.start[0..2]"), "{out}");
    assert!(out.contains("dialog.lord_talk[0..1]"), "{out}");

    // 2. `uw view dialog.start` prints every line with its 0-based `dialog.start[n]` key (prep line = [0]).
    let (ok, out) = run_view(&["dialog.start", "--atlas", atlas]);
    assert!(ok, "{out}");
    assert!(out.contains("dialog.start[0]"), "{out}");
    assert!(out.contains("Warning: This line is never displayed."), "{out}");
    assert!(out.contains("dialog.start[1]"), "{out}");
    assert!(out.contains("Greetings, traveler."), "{out}");
    assert!(out.contains("-> lord_talk"), "{out}");

    // 3. `uw view dialog.start[1]` prints only line 1.
    let (ok, out) = run_view(&["dialog.start[1]", "--atlas", atlas]);
    assert!(ok, "{out}");
    assert!(out.contains("dialog.start[1]"), "{out}");
    assert!(out.contains("Greetings, traveler."), "{out}");
    assert!(!out.contains("dialog.start[0]"), "{out}");

    // 4. Out-of-range index and unknown state give actionable errors.
    let (ok, out) = run_view(&["dialog.start[5]", "--atlas", atlas]);
    assert!(!ok, "{out}");
    assert!(out.contains("dialog.start[0] .. dialog.start[1]"), "{out}");

    let (ok, out) = run_view(&["dialog.no_such_state", "--atlas", atlas]);
    assert!(!ok, "{out}");
    assert!(out.contains("uw view dialogs"), "{out}");

    // 5. `uw view menu.camp` shows menu option keys (`menu.camp.camp_action`).
    let (ok, out) = run_view(&["menu.camp", "--atlas", atlas]);
    assert!(ok, "{out}");
    assert!(out.contains("menu.camp.camp_action"), "{out}");

    // 5b. A `#` part that is not a whole number from 1 is the user's mistake, never the first record.
    for bad in ["menu.camp#x", "menu.camp#0", "menu.camp#"] {
        let (ok, out) = run_view(&[bad, "--atlas", atlas]);
        assert!(!ok, "{bad} must fail, got: {out}");
        assert!(out.contains("a whole number from 1"), "{bad}: {out}");
        assert!(!out.contains("menu.camp.camp_action"), "{bad} must not print the first record: {out}");
    }

    // 6. `uw view --atlas <atlas>` (no positional target) still prints the operation coverage measure.
    let (ok, out) = run_view(&["--atlas", atlas]);
    assert!(ok, "{out}");
    assert!(out.contains("Native operations the core language writes"), "{out}");

    let _ = fs::remove_dir_all(&dir);
}
