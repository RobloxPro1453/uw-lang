//! SAL-D14: the `uw build --json` diagnostic contract, locked against real runs.
//!
//! Every scenario below drives the real `uw` binary (`build --json --atlas <fixture>`,
//! isolated `UW_HOME`, no kit) and pins the diagnostic object's exact shape:
//!
//! ```text
//! {"event","file","line","column","end_line","end_column","severity","code","message","help"}
//! ```
//!
//! - exact key set (nothing missing, nothing extra), string/number types as observed;
//! - `event` duplicates `severity` on every diagnostic object;
//! - span fields are 1-based, end-exclusive (`end_column > column` on the same line);
//! - `code` vocabulary differs by producer and is pinned per scenario: legacy front end
//!   `E0001`/`E0101`, core checker canonical long `E0302`/`W0302`, core lowering/parser its
//!   canonical catalog code (`E0301`–`E0308`) and the literal `uw` for uncatalogued problems;
//! - the closing `done` line is exactly `{"event","status","summary"}` with
//!   `summary` exactly `{"errors","warnings"}`; a failure without any diagnostic object
//!   is a generic `{"event","message"}` line (and only that shape).
//!
//! L12/L13: the scale-guard refusal is now a coded `E0307` diagnostic object on stdout (the
//! refusal reason reaches `--json` consumers), so the warning scenario closes with
//! `summary.errors:1`; the checker-error scenario still counts a suppressed W3 in
//! `summary.warnings` without printing an object (documented in `build::emit_core_checker`).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/atlas_golden.json");

/// The exact key set of one diagnostic object (all three producers share it).
const DIAG_KEYS: &[&str] = &[
    "code", "column", "end_column", "end_line", "event", "file", "help", "line", "message", "severity",
];

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("uw-diag-contract-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch folder");
    std::fs::create_dir_all(dir.join("home")).expect("uw home");
    let dir = dir.canonicalize().expect("canonical scratch folder");
    match dir.to_str().and_then(|s| s.strip_prefix(r"\\?\")) {
        Some(plain) => PathBuf::from(plain),
        None => dir,
    }
}

fn parse_ndjson(stdout: &str) -> Vec<serde_json::Value> {
    stdout
        .lines()
        .map(|line| {
            serde_json::from_str(line)
                .unwrap_or_else(|e| panic!("stdout line is not JSON ({e}): {line}\nstdout:\n{stdout}"))
        })
        .collect()
}

/// Runs `uw build <dir> --json --atlas <fixture> <extra>` verbatim in the isolated home.
fn run_build(dir: &Path, extra: &[&str]) -> (Option<i32>, Vec<serde_json::Value>, String) {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_uw"));
    cmd.arg("build")
        .arg(dir)
        .args(["--json", "--atlas", FIXTURE])
        .args(extra)
        .current_dir(dir)
        .env("UW_HOME", dir.join("home"))
        .env("UW_NO_AUTO_SETUP", "1");
    let out = cmd.output().expect("uw runs");
    (
        out.status.code(),
        parse_ndjson(&String::from_utf8(out.stdout).expect("utf-8 stdout")),
        String::from_utf8(out.stderr).expect("utf-8 stderr"),
    )
}

fn keys(v: &serde_json::Value) -> BTreeSet<&str> {
    v.as_object().expect("object").keys().map(String::as_str).collect()
}

fn events(values: &[serde_json::Value]) -> Vec<&str> {
    values.iter().map(|v| v["event"].as_str().expect("event field")).collect()
}

/// The shared diagnostic shape every producer must keep (see the module docs).
fn assert_diag_contract(d: &serde_json::Value) {
    assert_eq!(keys(d), DIAG_KEYS.iter().copied().collect::<BTreeSet<_>>(), "diag keys: {d}");
    for field in ["event", "file", "severity", "code", "message", "help"] {
        assert!(d[field].is_string(), "{field} must be a string: {d}");
    }
    for field in ["line", "column", "end_line", "end_column"] {
        assert!(d[field].as_u64().is_some(), "{field} must be an unsigned number: {d}");
    }
    assert_eq!(d["event"], d["severity"], "event duplicates severity: {d}");
    assert!(
        matches!(d["severity"].as_str(), Some("error" | "warning")),
        "severity vocabulary: {d}"
    );
    assert!(!d["message"].as_str().expect("message").is_empty(), "message: {d}");
    let (line, column, end_line, end_column) = (
        d["line"].as_u64().expect("line"),
        d["column"].as_u64().expect("column"),
        d["end_line"].as_u64().expect("end_line"),
        d["end_column"].as_u64().expect("end_column"),
    );
    assert!(line >= 1 && column >= 1, "1-based span start: {d}");
    assert!(end_line > line || (end_line == line && end_column > column), "end-exclusive span: {d}");
}

/// The closing line: exactly `{"event":"done","status","summary":{"errors","warnings"}}`.
fn assert_done_contract(done: &serde_json::Value, status: &str, errors: u64, warnings: u64) {
    assert_eq!(
        keys(done),
        ["event", "status", "summary"].into_iter().collect::<BTreeSet<_>>(),
        "done keys: {done}"
    );
    assert_eq!(
        keys(&done["summary"]),
        ["errors", "warnings"].into_iter().collect::<BTreeSet<_>>(),
        "summary keys: {done}"
    );
    assert_eq!(done["event"], "done", "{done}");
    assert_eq!(done["status"], status, "{done}");
    assert_eq!(done["summary"]["errors"], errors, "{done}");
    assert_eq!(done["summary"]["warnings"], warnings, "{done}");
}

fn span(d: &serde_json::Value) -> (u64, u64, u64, u64) {
    (
        d["line"].as_u64().expect("line"),
        d["column"].as_u64().expect("column"),
        d["end_line"].as_u64().expect("end_line"),
        d["end_column"].as_u64().expect("end_column"),
    )
}

/// A generic (diagnostic-less) failure line: exactly `{"event":"error","message"}`.
fn assert_generic_error_contract(v: &serde_json::Value) {
    assert_eq!(
        keys(v),
        ["event", "message"].into_iter().collect::<BTreeSet<_>>(),
        "generic error keys: {v}"
    );
    assert_eq!(v["event"], "error", "{v}");
    assert!(!v["message"].as_str().expect("message").is_empty(), "{v}");
}

fn assert_start_contract(start: &serde_json::Value, dir: &Path) {
    assert_eq!(
        keys(start),
        ["event", "dir"].into_iter().collect::<BTreeSet<_>>(),
        "start keys: {start}"
    );
    assert_eq!(start["event"], "start", "{start}");
    assert_eq!(start["dir"], dir.display().to_string(), "{start}");
}

#[test]
fn legacy_unknown_name_diag_contract() {
    let dir = scratch("legacy-unknown");
    let input = dir.join("input.uw");
    std::fs::write(
        &input,
        "mod broken\n\noverride menu start_phase_2 {\n    on enter {\n        change_screan_map()\n    }\n}\n",
    )
    .expect("input.uw");

    let (code, values, err) = run_build(&dir, &[]);
    assert_eq!(code, Some(1), "build must fail:\n{values:?}\n{err}");
    assert_eq!(events(&values), ["start", "error", "done"], "{values:?}");
    assert_start_contract(&values[0], &dir);

    let d = &values[1];
    assert_diag_contract(d);
    assert_eq!(d["file"], input.display().to_string(), "{d}");
    assert_eq!(d["severity"], "error", "{d}");
    assert_eq!(d["code"], "E0001", "{d}");
    assert_eq!(span(d), (5, 9, 5, 26), "{d}");
    assert!(d["message"].as_str().unwrap_or("").contains("'change_screan_map'"), "{d}");
    assert!(d["help"].as_str().unwrap_or("").contains("change_screen_map"), "{d}");

    assert_done_contract(values.last().expect("done"), "error", 1, 0);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn legacy_parse_error_diag_contract() {
    let dir = scratch("legacy-parse");
    let input = dir.join("input.uw");
    std::fs::write(
        &input,
        "mod broken\n\noverride menu start_phase_2 {\n    on enter {\n        change_screen_map(\n    }\n}\n",
    )
    .expect("input.uw");

    let (code, values, err) = run_build(&dir, &[]);
    assert_eq!(code, Some(1), "build must fail:\n{values:?}\n{err}");
    assert_eq!(events(&values), ["start", "error", "done"], "{values:?}");

    let d = &values[1];
    assert_diag_contract(d);
    assert_eq!(d["file"], input.display().to_string(), "{d}");
    assert_eq!(d["severity"], "error", "{d}");
    assert_eq!(d["code"], "E0101", "{d}");
    assert_eq!(span(d), (5, 26, 5, 27), "{d}");
    assert!(d["message"].as_str().unwrap_or("").contains("change_screen_map"), "{d}");
    assert!(d["help"].as_str().unwrap_or("").contains("add the missing ')'"), "{d}");

    assert_done_contract(values.last().expect("done"), "error", 1, 0);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn core_lowering_diag_contract() {
    let dir = scratch("core-lowering");
    std::fs::write(dir.join("main.uw"), "fn f() {\n    set_relation(1, 2, 3)\n}\n").expect("main.uw");

    let (code, values, err) = run_build(&dir, &[]);
    assert_eq!(code, Some(1), "build must fail:\n{values:?}\n{err}");
    assert_eq!(events(&values), ["start", "error", "done"], "{values:?}");

    let d = &values[1];
    assert_diag_contract(d);
    assert_eq!(d["file"], dir.join("main.uw").display().to_string(), "{d}");
    assert_eq!(d["severity"], "error", "{d}");
    // The lowering producer's literal code: not an E/W catalog code.
    assert_eq!(d["code"], "uw", "{d}");
    assert_eq!(span(d), (2, 5, 2, 26), "{d}");
    assert!(d["message"].as_str().unwrap_or("").contains("set_relation"), "{d}");
    assert!(
        d["help"].as_str().unwrap_or("").contains("kit trap (tuzak-1 #2) about `set_relation`"),
        "{d}"
    );

    assert_done_contract(values.last().expect("done"), "error", 1, 0);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn core_checker_error_diag_contract() {
    let dir = scratch("core-checker-error");
    std::fs::write(dir.join("main.uw"), "const X = \"hi\" + 1\n").expect("main.uw");

    let (code, values, err) = run_build(&dir, &[]);
    assert_eq!(code, Some(1), "build must fail:\n{values:?}\n{err}");
    assert_eq!(events(&values), ["start", "error", "done"], "{values:?}");

    let d = &values[1];
    assert_diag_contract(d);
    assert_eq!(d["file"], dir.join("main.uw").display().to_string(), "{d}");
    assert_eq!(d["severity"], "error", "{d}");
    // The checker's stored short code (`E2`) reaches stdout in canonical long form.
    assert_eq!(d["code"], "E0302", "{d}");
    assert_eq!(span(d), (1, 11, 1, 19), "{d}");
    assert!(d["message"].as_str().unwrap_or("").contains("`+` needs numbers, found text and number"), "{d}");
    assert!(d["help"].as_str().unwrap_or("").contains("write a number on each side of `+`, e.g. `gold + 100`"), "{d}");

    // Observed quirk (documented in `build::emit_core_checker`): a suppressed W3 rides
    // in `summary.warnings` with no printed warning object.
    let done = values.last().expect("done");
    assert_eq!(done["status"], "error", "{done}");
    assert_eq!(done["summary"]["errors"], 1, "{done}");
    assert!(
        done["summary"]["warnings"].as_u64().is_some_and(|w| w >= 1),
        "suppressed W3 counted: {done}"
    );
    assert!(
        values.iter().all(|v| v["severity"] != "warning"),
        "no printed warning object: {values:?}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn core_checker_warning_diag_contract() {
    // A shown W2 warning, then the scale guard refuses the build before the kit runs:
    // the warning object is the only diagnostic line (no kit/python needed).
    let dir = scratch("core-checker-warning");
    std::fs::write(
        dir.join("main.uw"),
        "var hero: agent\nvar troop.loyalty = 1.5\nfn f() {\n    hero.speed_modifier = 1.5\n}\n",
    )
    .expect("main.uw");
    std::fs::write(
        dir.join("slots.lock"),
        "[schema]\nformat = 2\nsave_schema = 0\n\n[scale]\n\"troop.loyalty\" = \"raw\"\n",
    )
    .expect("slots.lock");

    let (code, values, err) = run_build(&dir, &[]);
    assert_eq!(code, Some(1), "build must fail:\n{values:?}\n{err}");
    assert_eq!(events(&values), ["start", "warning", "error", "done"], "{values:?}");
    assert_start_contract(&values[0], &dir);

    let d = &values[1];
    assert_diag_contract(d);
    assert_eq!(d["file"], dir.join("main.uw").display().to_string(), "{d}");
    assert_eq!(d["severity"], "warning", "{d}");
    assert_eq!(d["code"], "W0302", "{d}");
    assert_eq!(span(d), (4, 27, 4, 30), "{d}");
    assert!(d["message"].as_str().unwrap_or("").contains("speed_modifier"), "{d}");

    // The scale-guard refusal is a coded E0307 diagnostic object on stdout (path slots.lock,
    // no source span), so the failure reason is visible to `--json` consumers.
    let guard = &values[2];
    assert_diag_contract(guard);
    assert_eq!(guard["file"], dir.join("slots.lock").display().to_string(), "{guard}");
    assert_eq!(guard["severity"], "error", "{guard}");
    assert_eq!(guard["code"], "E0307", "{guard}");
    assert!(guard["message"].as_str().unwrap_or("").contains("save break: field 'troop.loyalty'"), "{guard}");
    assert!(guard["help"].as_str().unwrap_or("").contains("keep its scale as \"raw\""), "{guard}");
    assert_done_contract(values.last().expect("done"), "error", 1, 1);
    assert!(
        values.iter().filter(|v| v["event"] == "warning").count() == 1,
        "exactly the one warning object: {values:?}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn generic_failure_diag_contract() {
    let dir = scratch("generic-empty");

    let (code, values, err) = run_build(&dir, &[]);
    assert_eq!(code, Some(1), "build must fail:\n{values:?}\n{err}");
    assert_eq!(events(&values), ["start", "error", "done"], "{values:?}");
    assert_start_contract(&values[0], &dir);
    assert_generic_error_contract(&values[1]);
    assert!(values[1]["message"].as_str().unwrap_or("").contains("no .uw files"), "{}", values[1]);
    assert_done_contract(values.last().expect("done"), "error", 1, 0);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn early_arg_error_diag_contract() {
    // A usage error is caught before `start` is emitted: generic error + done only.
    let dir = scratch("early-arg");
    std::fs::write(dir.join("input.uw"), "mod clean\n").expect("input.uw");
    let out = Command::new(env!("CARGO_BIN_EXE_uw"))
        .arg("build")
        .arg(&dir)
        .args(["--json", "--atlas"])
        .current_dir(&dir)
        .env("UW_HOME", dir.join("home"))
        .env("UW_NO_AUTO_SETUP", "1")
        .output()
        .expect("uw runs");
    assert_eq!(out.status.code(), Some(1), "stderr:\n{}", String::from_utf8_lossy(&out.stderr));
    let values = parse_ndjson(&String::from_utf8(out.stdout).expect("utf-8 stdout"));
    assert_eq!(events(&values), ["error", "done"], "{values:?}");
    assert_generic_error_contract(&values[0]);
    assert!(values[0]["message"].as_str().unwrap_or("").contains("--atlas needs a path"), "{}", values[0]);
    assert_done_contract(values.last().expect("done"), "error", 1, 0);
    std::fs::remove_dir_all(&dir).ok();
}
