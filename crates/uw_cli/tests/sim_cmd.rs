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

fn seeded_scenario(name: &str, text: &str) -> (bool, Vec<serde_json::Value>, String) {
    let dir = scratch(name);
    let file = dir.join("scenario.json");
    std::fs::write(&file, text).expect("scenario.json");
    sim(&file)
}

#[test]
fn seeded_scenario_reads_hero_quest_agent_relation_and_faction() {
    // W9-15: the "seed" object seeds host truth before any op runs, with
    // ids resolved seed-first in the fixed field order — hero_troops
    // (trp_knight_x = 1000, the plain 42 consuming nothing), quest_active
    // (qst_cause_x = 1001), agent_positions by sorted key ("7" numeric,
    // agent_bob_x = 1002), troop_factions (fac_kingdom_1 = 1003),
    // relations (fac_a_x = 1004, fac_b_x = 1005). The ops then read that
    // truth back through the store/condition ops by the same names.
    let (ok, values, err) = seeded_scenario(
        "seeded",
        r#"{
          "seed": {
            "hero_troops": ["trp_knight_x", 42],
            "quest_active": ["qst_cause_x"],
            "quest_succeeded": [77],
            "agent_positions": {
              "7": {"x_um": 2000000, "y_um": 3000000, "z_um": 100000, "rot_z_deg": 90},
              "agent_bob_x": {"x_um": -1000000, "y_um": 0, "z_um": 0, "rot_z_deg": 45}
            },
            "troop_factions": {"trp_knight_x": "fac_kingdom_1", "5": 9},
            "relations": [[1, 2, 30], ["fac_a_x", "fac_b_x", -5]]
          },
          "run": [
            ["try_begin"],
            ["troop_is_hero", "trp_knight_x"],
            ["assign", "$g_hero", 1],
            ["try_end"],
            ["try_begin"],
            ["check_quest_active", "qst_cause_x"],
            ["assign", "$g_quest_active", 1],
            ["try_end"],
            ["try_begin"],
            ["check_quest_succeeded", 77],
            ["assign", "$g_quest_succeeded", 1],
            ["try_end"],
            ["agent_get_position", "pos37", 7],
            ["position_get_x", "$g_ax", "pos37"],
            ["position_get_y", "$g_ay", "pos37"],
            ["position_get_rotation_around_z", "$g_arot", "pos37"],
            ["agent_get_position", "pos38", "agent_bob_x"],
            ["position_get_x", "$g_bx", "pos38"],
            ["store_relation", "reg0", 1, 2],
            ["assign", "$g_rel", "reg0"],
            ["store_relation", "reg1", "fac_a_x", "fac_b_x"],
            ["assign", "$g_rel2", "reg1"],
            ["store_troop_faction", "reg2", "trp_knight_x"],
            ["assign", "$g_fac", "reg2"]
          ]
        }"#,
    );

    assert!(ok, "sim must succeed:\n{values:?}\n{err}");
    assert_eq!(events(&values), ["start", "state", "done"], "{values:?}");
    let state = &values[1];
    assert_eq!(state["globals"]["$g_hero"], 1, "seeded troop reads as hero: {state}");
    assert_eq!(state["globals"]["$g_quest_active"], 1, "seeded quest reads active: {state}");
    assert_eq!(state["globals"]["$g_quest_succeeded"], 1, "seeded quest reads succeeded: {state}");
    // Fixed point is 1 in a fresh Vm, so micrometers read back /1_000_000.
    assert_eq!(state["globals"]["$g_ax"], 2, "agent 7 seeded x: {state}");
    assert_eq!(state["globals"]["$g_ay"], 3, "agent 7 seeded y: {state}");
    assert_eq!(state["globals"]["$g_arot"], 90, "agent 7 seeded rotation: {state}");
    assert_eq!(state["globals"]["$g_bx"], -1, "named agent resolves to its seeded position: {state}");
    assert_eq!(state["globals"]["$g_rel"], 30, "seeded ordered relation reads back: {state}");
    assert_eq!(state["globals"]["$g_rel2"], -5, "named relation pair reads back: {state}");
    assert_eq!(state["globals"]["$g_fac"], 1003, "seed-first resolution gave fac_kingdom_1 id 1003: {state}");
    assert_eq!(
        state["troop_factions"],
        serde_json::json!({"1000": 1003, "5": 9}),
        "seeded troop factions under the seed-resolved ids: {state}"
    );
    assert_eq!(
        state["relations"],
        serde_json::json!([
            {"faction_1": 1, "faction_2": 2, "value": 30},
            {"faction_1": 1004, "faction_2": 1005, "value": -5}
        ]),
        "seeded relations under the seed-resolved ids: {state}"
    );
}

#[test]
fn seed_unknown_key_is_error_and_no_op_runs() {
    let (ok, values, err) = seeded_scenario(
        "seed-unknown-key",
        r#"{"seed": {"heros": [1]}, "run": [["assign", "$g_x", 1]]}"#,
    );
    assert!(!ok, "sim must fail:\n{values:?}\n{err}");
    assert_eq!(events(&values), ["start", "error", "done"], "no state line, no partial run: {values:?}");
    let message = values[1]["message"].as_str().unwrap();
    assert!(message.contains("heros"), "names the offending key: {message}");
    assert!(
        message.contains("hero_troops") && message.contains("relations"),
        "lists the valid keys: {message}"
    );
    assert_eq!(values[2]["status"], "error");
}

#[test]
fn seed_wrong_type_is_error_and_no_op_runs() {
    let (ok, values, err) = seeded_scenario(
        "seed-wrong-type",
        r#"{"seed": {"hero_troops": "trp_knight_x"}, "run": [["assign", "$g_x", 1]]}"#,
    );
    assert!(!ok, "sim must fail:\n{values:?}\n{err}");
    assert_eq!(events(&values), ["start", "error", "done"], "no state line, no partial run: {values:?}");
    let message = values[1]["message"].as_str().unwrap();
    assert!(message.contains("seed.hero_troops is not an array"), "{message}");
    assert_eq!(values[2]["status"], "error");
}

#[test]
fn second_seed_object_is_error_and_no_op_runs() {
    let (ok, values, err) = seeded_scenario(
        "seed-duplicate",
        r#"{"seed": {"hero_troops": [1]}, "seed": {"hero_troops": [2]}, "run": [["assign", "$g_x", 1]]}"#,
    );
    assert!(!ok, "sim must fail:\n{values:?}\n{err}");
    assert_eq!(events(&values), ["start", "error", "done"], "no state line, no partial run: {values:?}");
    let message = values[1]["message"].as_str().unwrap();
    assert!(message.contains("duplicate \"seed\""), "{message}");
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

#[test]
fn list_flag_prints_the_classified_supported_ops() {
    let out = Command::new(env!("CARGO_BIN_EXE_uw"))
        .arg("sim")
        .arg("--list")
        .env("UW_NO_AUTO_SETUP", "1")
        .output()
        .expect("uw runs");
    assert!(out.status.success(), "uw sim --list must succeed");
    let stdout = String::from_utf8(out.stdout).expect("utf-8 stdout");
    let values: Vec<serde_json::Value> = stdout
        .lines()
        .map(|line| serde_json::from_str(line).unwrap_or_else(|e| panic!("stdout line is not JSON ({e}): {line}")))
        .collect();
    assert_eq!(values.len(), 1, "exactly one list line, no start/state events: {stdout}");
    let list = &values[0];
    assert_eq!(list["event"], "list");
    assert_eq!(list["supported_ops"], uw_sim::supported_ops().len());
    assert_eq!(list["classified_ops"], 1061, "35 classes classify 1061 names");
    assert_eq!(list["sim_only_ops"], serde_json::json!(["str_store_result_string"]));
    let classes = list["classes"].as_array().expect("classes array");
    assert_eq!(classes.len(), 35);
    let mut names: Vec<&str> = Vec::new();
    for class in classes {
        let ops = class["ops"].as_array().expect("ops array");
        assert_eq!(class["count"], ops.len(), "{class} count matches its ops");
        names.extend(ops.iter().map(|o| o.as_str().expect("op name")));
    }
    assert_eq!(names.len(), 1061);
    for probe in ["assign", "try_for_range", "troop_get_slot", "display_message", "agent_is_alive"] {
        assert!(names.contains(&probe), "{probe} is listed: {list}");
    }
    // The boundary is honest in both directions: the only kit names outside the
    // classified list are the two prefix flags (not callable operations, refused
    // by the simulator), and one sim-only op covers the inverse text answer.
    assert!(!names.contains(&"neg") && !names.contains(&"this_or_next"), "prefix flags are not listed");
    assert_eq!(names.len() + list["sim_only_ops"].as_array().unwrap().len(), list["supported_ops"].as_u64().unwrap() as usize);
}
