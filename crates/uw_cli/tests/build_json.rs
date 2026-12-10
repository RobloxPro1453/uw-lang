//! `uw build --json`: NDJSON events on stdout (the `uw check --json` discipline): a `start` line,
//! one diagnostic object per error, stage events (`checked`, `generated`, ...), a generic `error`
//! line for failures without a diagnostic, and a closing `done` line whose `summary` counts the
//! errors and warnings. Every stdout line must parse as JSON; human progress must never appear
//! there. No kit is needed: the fixture atlas plus a missing Python 2.7 stop the otherwise-clean
//! build after the `generated` event, deterministically, on any machine.

use std::path::{Path, PathBuf};
use std::process::Command;

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/atlas_golden.json");

/// A scratch folder under the system temp dir; the test that makes it removes it again.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("uw-build-json-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch folder");
    let dir = dir.canonicalize().expect("canonical scratch folder");
    // `uw build` prints plain paths, without Windows' `\\?\` long-path prefix.
    match dir.to_str().and_then(|s| s.strip_prefix(r"\\?\")) {
        Some(plain) => PathBuf::from(plain),
        None => dir,
    }
}

/// Runs `uw build <dir> --json --atlas <fixture> <extra>` in an isolated UW home (no kit download,
/// no machine state), and parses every stdout line as JSON: a single non-JSON line fails here.
fn build_json(dir: &Path, extra: &[&str]) -> (bool, Vec<serde_json::Value>, String) {
    let home = dir.join("home");
    std::fs::create_dir_all(&home).expect("uw home");
    let out = Command::new(env!("CARGO_BIN_EXE_uw"))
        .arg("build")
        .arg(dir)
        .args(["--json", "--atlas", FIXTURE])
        .args(extra)
        .current_dir(dir)
        .env("UW_HOME", &home)
        .env("UW_NO_AUTO_SETUP", "1")
        .output()
        .expect("uw runs");
    let stdout = String::from_utf8(out.stdout).expect("utf-8 stdout");
    let values = stdout
        .lines()
        .map(|line| serde_json::from_str(line).unwrap_or_else(|e| panic!("stdout line is not JSON ({e}): {line}\nstdout:\n{stdout}")))
        .collect();
    (
        out.status.success(),
        values,
        String::from_utf8(out.stderr).expect("utf-8 stderr"),
    )
}

fn events(values: &[serde_json::Value]) -> Vec<&str> {
    values.iter().map(|v| v["event"].as_str().expect("event field")).collect()
}

#[test]
fn broken_legacy_mod_is_ndjson_ending_in_done_error() {
    let dir = scratch("broken-legacy");
    let input = dir.join("input.uw");
    std::fs::write(
        &input,
        "mod broken\n\noverride menu start_phase_2 {\n    on enter {\n        change_screan_map()\n    }\n}\n",
    )
    .expect("input.uw");

    let (ok, values, err) = build_json(&dir, &[]);
    assert!(!ok, "build must fail on an unknown name:\n{values:?}\n{err}");
    assert_eq!(events(&values), ["start", "error", "done"], "{values:?}");

    let error = &values[1];
    assert_eq!(error["file"], input.display().to_string(), "{error}");
    assert_eq!(error["line"], 5);
    assert_eq!(error["column"], 9);
    assert_eq!(error["end_line"], 5);
    assert_eq!(error["end_column"], 26);
    assert_eq!(error["severity"], "error");
    assert_eq!(error["code"], "E0001");
    assert!(
        error["message"].as_str().unwrap_or("").contains("'change_screan_map' is not a Native operation"),
        "{error}"
    );
    assert!(error["help"].as_str().unwrap_or("").contains("change_screen_map"), "{error}");

    let done = values.last().expect("done line");
    assert_eq!(done["status"], "error");
    assert_eq!(done["summary"]["errors"], 1);
    assert_eq!(done["summary"]["warnings"], 0);

    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn broken_core_project_is_ndjson_ending_in_done_error() {
    let dir = scratch("broken-core");
    std::fs::write(dir.join("main.uw"), "fn f() {\n    set_relation(1, 2, 3)\n}\n").expect("main.uw");

    let (ok, values, err) = build_json(&dir, &[]);
    assert!(!ok, "build must fail:\n{values:?}\n{err}");
    assert_eq!(events(&values), ["start", "error", "done"], "{values:?}");

    let error = &values[1];
    assert_eq!(error["file"], dir.join("main.uw").display().to_string(), "{error}");
    assert_eq!(error["line"], 2);
    assert_eq!(error["severity"], "error");
    assert!(error["message"].as_str().unwrap_or("").contains("set_relation"), "{error}");
    assert!(
        error["help"].as_str().unwrap_or("").contains("kit trap (tuzak-1 #2) about `set_relation`"),
        "{error}"
    );

    let done = values.last().expect("done line");
    assert_eq!(done["status"], "error");
    assert_eq!(done["summary"]["errors"], 1);

    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_folder_without_uw_files_is_a_json_error_and_done() {
    let dir = scratch("empty");

    let (ok, values, err) = build_json(&dir, &[]);
    assert!(!ok, "build must fail without .uw files:\n{values:?}\n{err}");
    assert_eq!(events(&values), ["start", "error", "done"], "{values:?}");
    assert!(
        values[1]["message"].as_str().unwrap_or("").contains("no .uw files"),
        "{}",
        values[1]
    );
    let done = values.last().expect("done line");
    assert_eq!(done["status"], "error");
    assert_eq!(done["summary"]["errors"], 1);

    std::fs::remove_dir_all(&dir).ok();
}

/// A clean mod passes the check and generation stages; the missing Python 2.7 (passed explicitly,
/// so no machine state can leak in) then stops the build: the stage events before it must already
/// be proper NDJSON, and the failure must close with `error` + `done`.
#[test]
fn a_clean_mod_emits_stage_events_before_the_kit_stop() {
    let dir = scratch("clean");
    std::fs::write(dir.join("input.uw"), "mod clean\n").expect("input.uw");
    let no_kit = dir.join("no-kit");
    let no_python = dir.join("no-python.exe");

    let (ok, values, err) = build_json(
        &dir,
        &["--kit", no_kit.to_str().expect("kit path"), "--python", no_python.to_str().expect("python path")],
    );
    assert!(!ok, "without Python 2.7 the build must stop:\n{values:?}\n{err}");
    assert_eq!(events(&values), ["start", "checked", "generated", "error", "done"], "{values:?}");
    assert_eq!(values[1]["changes"], 0, "{}", values[1]);
    assert!(values[1]["files"].as_u64().expect("files count") >= 1, "{}", values[1]);
    assert!(values[2]["files"].as_u64().expect("generated count") >= 1, "{}", values[2]);
    assert!(
        values[3]["message"].as_str().unwrap_or("").contains("Python 2.7 not found"),
        "{}",
        values[3]
    );
    let done = values.last().expect("done line");
    assert_eq!(done["status"], "error");
    assert_eq!(done["summary"]["errors"], 1);

    std::fs::remove_dir_all(&dir).ok();
}
