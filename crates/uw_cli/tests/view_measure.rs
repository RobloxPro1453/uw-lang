//! F2 (`uw view` block-based measurement): verifies that `uw view` measures readability over
//! whole rendered blocks (`Viewer::block_measure`), so control-flow (`try_begin`/`else_try`/
//! `try_end`), conditions (`eq`/`ge`), and loops count honestly alongside single-line operations,
//! while truly unwritten operations stay counted under `most often left`.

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
fn view_measure_counts_blocks_and_control_flow_ops() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("uw-view-measure");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let atlas_path = dir.join("atlas.json");

    // Two scripts:
    //   1) fully readable `try_begin / eq / jump_to_scene / else_try / change_screen_map / try_end` (6 ops)
    //   2) 2 ops: `assign :x 1` (written) + `unmapped_custom_op` (left)
    // Total: 8 ops, 7 written (87.5%), 1/2 full blocks (50.0%).
    let atlas_json = r#"{
  "schema": 1,
  "kit_hash": "view-measure",
  "ops": [
    {"name": "neg", "code": 2147483648, "line": null, "signature": "", "lhs": false, "can_fail": false, "global_lhs": false},
    {"name": "this_or_next", "code": 1073741824, "line": null, "signature": "", "lhs": false, "can_fail": false, "global_lhs": false},
    {"name": "try_begin", "code": 4, "line": null, "signature": "", "lhs": false, "can_fail": false, "global_lhs": false},
    {"name": "else_try", "code": 5, "line": null, "signature": "", "lhs": false, "can_fail": false, "global_lhs": false},
    {"name": "try_end", "code": 3, "line": null, "signature": "", "lhs": false, "can_fail": false, "global_lhs": false},
    {"name": "eq", "code": 31, "line": null, "signature": "", "lhs": false, "can_fail": true, "global_lhs": false},
    {"name": "assign", "code": 2133, "line": null, "signature": "", "lhs": true, "can_fail": false, "global_lhs": true},
    {"name": "jump_to_scene", "code": 2060, "line": null, "signature": "", "lhs": false, "can_fail": false, "global_lhs": false},
    {"name": "change_screen_map", "code": 2052, "line": null, "signature": "", "lhs": false, "can_fail": false, "global_lhs": false},
    {"name": "unmapped_custom_op", "code": 99999, "line": null, "signature": "", "lhs": false, "can_fail": false, "global_lhs": false}
  ],
  "hooks": [],
  "globals": [],
  "globals_from_export": false,
  "slots": [],
  "flags": [],
  "ranges": [],
  "constants": [],
  "tables": {
    "scenes": {
      "module": "module_scenes", "var": "scenes", "id_file": null, "id_prefix": null, "ref_tag": "scn",
      "entries": [{"index": 0, "name": "town_6_center", "id": "scn_town_6_center", "dup": null, "line": null, "value": null}]
    },
    "scripts": {
      "module": "module_scripts", "var": "scripts", "id_file": "ID_scripts", "id_prefix": "script_", "ref_tag": "script",
      "entries": [
        {"index": 0, "name": "full_if", "id": "script_full_if", "dup": null, "line": 10, "value": [
          "full_if", {"list": [
            [4],
            [31, ":x", 1],
            [2060, "scn_town_6_center", 0],
            [5],
            [2052],
            [3]
          ]}
        ]},
        {"index": 1, "name": "partial", "id": "script_partial", "dup": null, "line": 20, "value": [
          "partial", {"list": [
            [2133, ":x", 1],
            [99999, 1, 2]
          ]}
        ]}
      ]
    }
  }
}"#;
    fs::write(&atlas_path, atlas_json).unwrap();
    let (ok, out) = run_view(&["--atlas", atlas_path.to_str().unwrap()]);
    assert!(ok, "{out}");
    assert!(out.contains("F2 block-based"), "{out}");
    assert!(out.contains("7/8"), "expected 7/8 written ops:\n{out}");
    assert!(out.contains("blocks    1/2"), "expected 1/2 full blocks:\n{out}");
    assert!(out.contains("1  unmapped_custom_op"), "expected unmapped_custom_op in left:\n{out}");
    assert!(!out.contains("  try_begin"), "try_begin must not be counted as left:\n{out}");
    assert!(!out.contains("  eq"), "eq must not be counted as left:\n{out}");

    let _ = fs::remove_dir_all(&dir);
}
