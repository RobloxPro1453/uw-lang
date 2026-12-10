//! `uw sim <scenario.json>`: the headless Vm gate. NDJSON out (start, message,
//! state, done); the state line keeps `globals`/`trigger_result`/`steps` and
//! additively carries the Vm fields (W7-15 K5: `log_messages`, `visitors`,
//! `camera`, presentation, `current_menu`, `relations`, `troop_factions`,
//! `troop_items`); a sim error is one `error` line plus
//! `done{status:"error"}` and exit 1. No kit, no atlas, no game.

use std::path::PathBuf;
use std::process::Command;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("uw-sim-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch folder");
    dir.canonicalize().expect("canonical scratch folder")
}

fn sim(file: &std::path::Path) -> (bool, Vec<serde_json::Value>, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_uw"))
        .arg("sim")
        .arg(file)
        .env("UW_NO_AUTO_SETUP", "1")
        .output()
        .expect("uw runs");
    let stdout = String::from_utf8(out.stdout).expect("utf-8 stdout");
    let values = stdout
        .lines()
        .map(|line| {
            serde_json::from_str(line)
                .unwrap_or_else(|e| panic!("stdout line is not JSON ({e}): {line}\nstdout:\n{stdout}"))
        })
        .collect();
    (out.status.success(), values, String::from_utf8(out.stderr).expect("utf-8 stderr"))
}

fn events(values: &[serde_json::Value]) -> Vec<&str> {
    values.iter().map(|v| v["event"].as_str().expect("event field")).collect()
}

#[test]
fn scenario_chain_computes_and_reports_state() {
    // The S0 chain shape: 7 + 5 = 12, x3 = 36, /2 = 18 -> $g_x and the message.
    let dir = scratch("chain");
    let file = dir.join("scenario.json");
    std::fs::write(
        &file,
        r#"{
          "globals": {"$g_x": 1},
          "scripts": {"demo": [
            ["assign", ":x", 7],
            ["store_add", ":x", ":x", 5],
            ["store_mul", ":x", ":x", 3],
            ["store_div", ":x", ":x", 2],
            ["assign", "reg0", ":x"],
            ["display_message", "@Sonuc {reg0}"],
            ["assign", "$g_x", ":x"]
          ]},
          "calls": [{"script": "demo"}]
        }"#,
    )
    .expect("scenario.json");

    let (ok, values, err) = sim(&file);
    assert!(ok, "sim must succeed:\n{values:?}\n{err}");
    assert_eq!(events(&values), ["start", "message", "state", "done"], "{values:?}");
    assert!(values[1]["text"].as_str().unwrap().contains("18"), "message shows the result: {values:?}");
    assert_eq!(values[2]["globals"]["$g_x"], 18, "state carries final globals: {values:?}");
    assert_eq!(values[3]["status"], "ok");
}

#[test]
fn state_line_adds_vm_fields_and_keeps_old_keys() {
    // A c8/farewell-shaped run (alliance log + relation, troop gear, the
    // village visitor seating, camera aim, vn.say box, queued deny menu)
    // built only from ops a JSON scenario can write.
    let dir = scratch("vm-fields");
    let file = dir.join("scenario.json");
    std::fs::write(
        &file,
        r#"{
          "globals": {"$g_x": 1},
          "run": [
            ["assign", "$g_x", 18],
            ["display_message", "@hello"],
            ["display_log_message", "@alliance formed", 255],
            ["set_relation", 1, 2, 40],
            ["troop_set_faction", 10, 1],
            ["troop_add_item", 10, 20, 5],
            ["troop_add_item", 10, 21],
            ["modify_visitors_at_site", 7],
            ["set_visitor", 11, 42],
            ["jump_to_scene", 7, 0],
            ["init_position", "pos37"],
            ["position_move_x", "pos37", 10],
            ["mission_cam_set_mode", 1, 0, 0],
            ["mission_cam_animate_to_position", "pos37", 3000, 0],
            ["start_presentation", 9],
            ["presentation_set_duration", 250],
            ["jump_to_menu", 3]
          ]
        }"#,
    )
    .expect("scenario.json");

    let (ok, values, err) = sim(&file);
    assert!(ok, "sim must succeed:\n{values:?}\n{err}");
    assert_eq!(events(&values), ["start", "message", "state", "done"], "{values:?}");
    let state = &values[2];
    // Old keys unchanged.
    assert_eq!(state["globals"]["$g_x"], 18, "state carries final globals: {state}");
    assert_eq!(state["trigger_result"], 0, "{state}");
    assert!(state["steps"].as_u64().unwrap() > 0, "{state}");
    // New keys (W7-15 K5).
    assert_eq!(state["log_messages"], serde_json::json!([{"text": "alliance formed", "color": 255}]), "{state}");
    assert_eq!(state["visitors"]["11"]["troop"], 42, "{state}");
    assert_eq!(state["camera"]["mode"], 1, "{state}");
    assert_eq!(state["camera"]["target_register"], 37, "{state}");
    assert_eq!(state["camera"]["target_position"]["x_um"], 100_000, "{state}");
    assert_eq!(state["camera"]["animate_duration"], 3000, "{state}");
    assert_eq!(state["current_presentation"], 9, "{state}");
    assert_eq!(state["presentation_duration"], 250, "{state}");
    assert_eq!(state["current_menu"], 3, "{state}");
    assert_eq!(
        state["relations"],
        serde_json::json!([{"faction_1": 1, "faction_2": 2, "value": 40}]),
        "{state}"
    );
    assert_eq!(state["troop_factions"], serde_json::json!({"10": 1}), "{state}");
    assert_eq!(state["troop_items"], serde_json::json!({"10": [[20, 5], [21, 0]]}), "{state}");
}

#[test]
fn unsupported_op_is_error_and_done() {
    let dir = scratch("unsupported");
    let file = dir.join("scenario.json");
    std::fs::write(&file, r#"{"run": [["dance_a_jig", ":x"]]}"#).expect("scenario.json");

    let (ok, values, err) = sim(&file);
    assert!(!ok, "sim must fail:\n{values:?}\n{err}");
    assert_eq!(events(&values), ["start", "error", "done"], "{values:?}");
    assert!(values[1]["message"].as_str().unwrap().contains("dance_a_jig"), "{values:?}");
    assert_eq!(values[2]["status"], "error");
}

#[test]
fn broken_json_is_error_and_done() {
    let dir = scratch("broken");
    let file = dir.join("scenario.json");
    std::fs::write(&file, "{not json").expect("scenario.json");

    let (ok, values, err) = sim(&file);
    assert!(!ok, "sim must fail:\n{values:?}\n{err}");
    assert_eq!(events(&values), ["start", "error", "done"], "{values:?}");
    assert_eq!(values[2]["status"], "error");
}
