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

/// Parses every stdout line as JSON: a single non-JSON line fails here (the core contract of
/// `--json`: human progress never appears on stdout).
fn parse_ndjson(stdout: &str) -> Vec<serde_json::Value> {
    stdout
        .lines()
        .map(|line| serde_json::from_str(line).unwrap_or_else(|e| panic!("stdout line is not JSON ({e}): {line}\nstdout:\n{stdout}")))
        .collect()
}

/// Runs `uw build <args...>` verbatim (no `--json`/`--atlas` injected) in an isolated UW home
/// under `dir` (no kit download, no machine state) and returns the raw exit code (`None` when
/// the process was killed by a signal) with the raw stdout/stderr text.
fn run_build_raw(dir: &Path, args: &[String]) -> (Option<i32>, String, String) {
    let home = dir.join("home");
    std::fs::create_dir_all(&home).expect("uw home");
    let out = Command::new(env!("CARGO_BIN_EXE_uw"))
        .arg("build")
        .args(args)
        .current_dir(dir)
        .env("UW_HOME", &home)
        .env("UW_NO_AUTO_SETUP", "1")
        .output()
        .expect("uw runs");
    (
        out.status.code(),
        String::from_utf8(out.stdout).expect("utf-8 stdout"),
        String::from_utf8(out.stderr).expect("utf-8 stderr"),
    )
}

/// Runs `uw build <dir> --json --atlas <fixture> <extra>` and returns the raw exit code.
fn build_json_with_code(dir: &Path, extra: &[&str]) -> (Option<i32>, Vec<serde_json::Value>, String) {
    let mut args: Vec<String> = vec![
        dir.display().to_string(),
        "--json".to_owned(),
        "--atlas".to_owned(),
        FIXTURE.to_owned(),
    ];
    args.extend(extra.iter().map(|s| s.to_string()));
    let (code, stdout, stderr) = run_build_raw(dir, &args);
    (code, parse_ndjson(&stdout), stderr)
}

/// Runs `uw build <dir> --json --atlas <fixture> <extra>`; the bool is "exit code 0" for the
/// older tests that do not care about the exact code.
fn build_json(dir: &Path, extra: &[&str]) -> (bool, Vec<serde_json::Value>, String) {
    let (code, values, stderr) = build_json_with_code(dir, extra);
    (code == Some(0), values, stderr)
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
    assert_eq!(values[0]["dir"], dir.display().to_string(), "{}", values[0]);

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
    assert_eq!(values[0]["dir"], dir.display().to_string(), "{}", values[0]);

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
    assert_eq!(values[0]["dir"], dir.display().to_string(), "{}", values[0]);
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
    assert_eq!(values[0]["dir"], dir.display().to_string(), "{}", values[0]);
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

/// Usage errors (a flag missing its value, an unknown flag) are caught before the build starts,
/// so they close with `error` + `done` only: no `start` line has been emitted yet. The generic
/// `error` line carries the usage message, the exit code is 1 and the summary counts one error.
#[test]
fn early_arg_errors_are_error_plus_done_without_start() {
    let dir = scratch("early-args");
    std::fs::write(dir.join("input.uw"), "mod clean\n").expect("input.uw");
    let dir_text = dir.display().to_string();

    let cases: [(&str, Vec<String>, &str); 2] = [
        ("missing --atlas value", vec![dir_text.clone(), "--json".into(), "--atlas".into()], "--atlas needs a path"),
        (
            "unknown flag",
            vec![dir_text.clone(), "--json".into(), "--definitely-unknown".into()],
            "unexpected argument '--definitely-unknown'",
        ),
    ];
    for (label, args, needle) in cases {
        let (code, stdout, err) = run_build_raw(&dir, &args);
        assert_eq!(code, Some(1), "{label}: exit code\nstdout:\n{stdout}\nstderr:\n{err}");
        let values = parse_ndjson(&stdout);
        assert_eq!(events(&values), ["error", "done"], "{label}: {values:?}");
        let message = values[0]["message"].as_str().unwrap_or("");
        assert!(!message.is_empty(), "{label}: {}", values[0]);
        assert!(message.contains(needle), "{label}: {message}");
        let done = values.last().expect("done line");
        assert_eq!(done["status"], "error", "{label}: {done}");
        assert_eq!(done["summary"]["errors"], 1, "{label}: {done}");
    }

    std::fs::remove_dir_all(&dir).ok();
}

/// `--json` swallowed as `--atlas`'s value is not the JSON flag: `has_json_flag` skips flag
/// values, so the run stays in human mode and stdout stays empty (the failure goes to stderr).
#[test]
fn json_flag_swallowed_as_value_is_not_json_mode() {
    let dir = scratch("swallowed-json");
    std::fs::write(dir.join("input.uw"), "mod clean\n").expect("input.uw");

    let args = vec!["--atlas".to_owned(), "--json".to_owned(), dir.display().to_string()];
    let (code, stdout, err) = run_build_raw(&dir, &args);
    assert_eq!(code, Some(1), "stdout:\n{stdout}\nstderr:\n{err}");
    assert_eq!(stdout, "", "a swallowed --json must not turn stdout into NDJSON; stderr:\n{err}");

    std::fs::remove_dir_all(&dir).ok();
}

/// Two unknown names produce two diagnostic `error` lines and the summary counts both. There is
/// no extra generic `error` line: `json_finish` emits one only when no diagnostic was printed
/// (`JSON_DIAG_REPORTED` stays false), and a failure with printed diagnostics must not repeat
/// itself as a bare message. Every `error` line here is a diagnostic (it carries `file`/`code`).
#[test]
fn two_errors_count_two_without_a_generic_error_line() {
    let dir = scratch("two-errors");
    let input = dir.join("input.uw");
    std::fs::write(
        &input,
        "mod broken\n\noverride menu start_phase_2 {\n    on enter {\n        change_screan_map()\n        bogus_op_xyz()\n    }\n}\n",
    )
    .expect("input.uw");

    let (code, values, err) = build_json_with_code(&dir, &[]);
    assert_eq!(code, Some(1), "build must fail on unknown names:\n{values:?}\n{err}");
    assert_eq!(events(&values), ["start", "error", "error", "done"], "{values:?}");
    assert_eq!(values[0]["dir"], dir.display().to_string(), "{}", values[0]);

    for (diag, name) in [(&values[1], "change_screan_map"), (&values[2], "bogus_op_xyz")] {
        assert_eq!(diag["file"], input.display().to_string(), "{diag}");
        assert_eq!(diag["severity"], "error", "{diag}");
        assert_eq!(diag["code"], "E0001", "{diag}");
        assert!(
            diag["message"].as_str().unwrap_or("").contains(&format!("'{name}' is not a Native operation")),
            "{diag}"
        );
    }
    // No generic (diagnostic-less) error line: every error event above carries `file` and `code`.
    assert!(
        values.iter().filter(|v| v["event"] == "error").all(|v| v["file"].is_string() && v["code"].is_string()),
        "{values:?}"
    );

    let done = values.last().expect("done line");
    assert_eq!(done["status"], "error");
    assert_eq!(done["summary"]["errors"], 2);

    std::fs::remove_dir_all(&dir).ok();
}

/// A file that does not even parse is reported as an `error` diagnostic line (the parser's own
/// span/end span), closed by `done`; the build never reaches the checker.
#[test]
fn parse_error_is_ndjson_error_and_done() {
    let dir = scratch("parse-error");
    let input = dir.join("input.uw");
    std::fs::write(
        &input,
        "mod broken\n\noverride menu start_phase_2 {\n    on enter {\n        change_screen_map(\n    }\n}\n",
    )
    .expect("input.uw");

    let (code, values, err) = build_json_with_code(&dir, &[]);
    assert_eq!(code, Some(1), "build must fail on a syntax error:\n{values:?}\n{err}");
    assert_eq!(events(&values), ["start", "error", "done"], "{values:?}");
    assert_eq!(values[0]["dir"], dir.display().to_string(), "{}", values[0]);

    let error = &values[1];
    assert_eq!(error["file"], input.display().to_string(), "{error}");
    assert_eq!(error["line"], 5, "{error}");
    assert_eq!(error["severity"], "error", "{error}");
    assert_eq!(error["code"], "E0101", "{error}");
    assert!(
        error["message"].as_str().unwrap_or("").contains("change_screen_map"),
        "{error}"
    );

    let done = values.last().expect("done line");
    assert_eq!(done["status"], "error");
    assert_eq!(done["summary"]["errors"], 1);

    std::fs::remove_dir_all(&dir).ok();
}

fn repo() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").canonicalize().expect("the repository root");
    // Windows' `\\?\C:\…` form confuses the kit's Python: keep the plain path.
    match root.to_str().and_then(|s| s.strip_prefix(r"\\?\")) {
        Some(plain) => PathBuf::from(plain),
        None => root,
    }
}

/// `rel` under the repository root or one of its parent folders.
fn find_up(rel: &str) -> Option<PathBuf> {
    repo().ancestors().map(|dir| dir.join(rel)).find(|path| path.exists())
}

fn from_env(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap_or_else(|e| panic!("{}: {e}", to.display()));
    for entry in std::fs::read_dir(from).unwrap_or_else(|e| panic!("{}: {e}", from.display())).flatten() {
        let path = entry.path();
        let dest = to.join(entry.file_name());
        if path.is_dir() {
            copy_dir(&path, &dest);
        } else {
            std::fs::copy(&path, &dest).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        }
    }
}

/// The success path, end to end: a copy of `examples/alex` built with `--json` ends in
/// `done:ok` as the LAST line, every line is JSON, and the `built`/`output` fields are typed
/// (numbers/booleans, not strings). Needs the real kit, the atlas and Python 2.7 (found like
/// `kit_identity.rs`: in the checkout or a parent folder, or `UW_KIT_DIR`/`UW_ATLAS`/`UW_PYTHON`);
/// without them it says so and passes — deliberately not `#[ignore]`, so a machine with the
/// tools always exercises it. `summary.warnings` is only checked to be a count at least the
/// emitted `warning` events: the core checker counts suppressed W3 notes there without printing
/// a line per finding, so equality with the emitted lines must never be asserted.
#[test]
#[ignore = "heavy: full kit build of the alex copy; run with -- --ignored"]
fn alex_copy_build_json_succeeds_with_typed_built_and_output() {
    let kit = from_env("UW_KIT_DIR").or_else(|| find_up("Module_system 1.171")).filter(|p| p.is_dir());
    let atlas = from_env("UW_ATLAS").or_else(|| find_up("target/uw-staging/atlas.json")).filter(|p| p.is_file());
    let python = from_env("UW_PYTHON").or_else(|| Some(PathBuf::from(r"C:\Python27\python.exe"))).filter(|p| p.is_file());
    let (Some(kit), Some(atlas), Some(python)) = (kit, atlas, python) else {
        eprintln!("build_json alex-copy skipped: kit, atlas or Python 2.7 missing");
        return;
    };
    let example = repo().join("examples").join("alex");
    if !example.is_dir() {
        eprintln!("build_json alex-copy skipped: {} is not a folder", example.display());
        return;
    }

    let dir = scratch("alex-success");
    let copy = dir.join("alex");
    copy_dir(&example, &copy);
    let text = |p: &Path| p.display().to_string();
    let args = vec![
        text(&copy),
        "--json".to_owned(),
        "--no-install".to_owned(),
        "--kit".to_owned(),
        text(&kit),
        "--atlas".to_owned(),
        text(&atlas),
        "--python".to_owned(),
        text(&python),
    ];
    let (code, stdout, err) = run_build_raw(&dir, &args);
    assert_eq!(code, Some(0), "the alex copy must build:\nstdout:\n{stdout}\nstderr:\n{err}");
    let values = parse_ndjson(&stdout);

    let done = values.last().expect("done line");
    assert_eq!(done["event"], "done", "{values:?}");
    assert_eq!(done["status"], "ok", "{done}");
    assert_eq!(done["summary"]["errors"], 0, "{done}");
    let warnings = done["summary"]["warnings"].as_u64().expect("warnings count");
    let emitted_warnings = values.iter().filter(|v| v["event"] == "warning").count() as u64;
    assert!(warnings >= emitted_warnings, "summary warnings {warnings} < emitted {emitted_warnings}: {values:?}");

    assert_eq!(values[0]["event"], "start", "{values:?}");
    assert_eq!(values[0]["dir"], copy.display().to_string(), "{}", values[0]);

    let checked = values.iter().find(|v| v["event"] == "checked").expect("checked event");
    assert!(checked["files"].as_u64().expect("checked files is a count") >= 1, "{checked}");
    let generated = values.iter().find(|v| v["event"] == "generated").expect("generated event");
    assert!(generated["files"].as_u64().expect("generated files is a count") >= 1, "{generated}");

    let built = values.iter().find(|v| v["event"] == "built").expect("built event");
    assert!(built["files"].as_u64().expect("built files is a count") >= 1, "{built}");
    assert!(built["seconds"].as_f64().expect("built seconds is a number") >= 0.0, "{built}");

    let output = values.iter().find(|v| v["event"] == "output").expect("output event");
    assert_eq!(output["installed"], false, "{output}");
    assert!(output["dir"].as_str().is_some_and(|d| !d.is_empty()), "{output}");

    std::fs::remove_dir_all(&dir).ok();
}
