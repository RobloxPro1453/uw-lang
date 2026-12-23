//! SAL-E04 (M4): the record-effect report and the `--save-break-ok` flag.
//!
//! A finished build prints exactly three report lines (`record effect: silent|warning|
//! BREAKS OLD SAVES`, per-lock counts, consequence) — or, under `--json`, one `save_effect`
//! event plus the same lines on stderr. A breaking effect (here: a quick-strings lock the
//! build itself would have to reorder/shrink) is an error by default and blocks the install;
//! `--save-break-ok` accepts it. The older, stricter core guards stay stricter: a locked
//! scale change (`BREAKS OLD SAVES` from the scale lock) errors with or without the flag and
//! leaves `slots.lock` byte-for-byte (the flag does not reach that guard yet).
//!
//! The flag-parsing and scale-guard tests need no kit. The end-to-end report tests need the
//! real kit, atlas and Python 2.7 (found like `build_json.rs`); without them they say so
//! and pass, so a machine with the tools always exercises the path.

use std::path::{Path, PathBuf};
use std::process::Command;

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/atlas_golden.json");
const KIT_ATLAS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../uw_core/tests/fixtures/atlas_kit.json");

/// A scratch folder under the system temp dir; the test that makes it removes it again.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("uw-save-break-e04-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch folder");
    let dir = dir.canonicalize().expect("canonical scratch folder");
    match dir.to_str().and_then(|s| s.strip_prefix(r"\\?\")) {
        Some(plain) => PathBuf::from(plain),
        None => dir,
    }
}

/// Runs `uw build <args...>` in an isolated UW home and returns (exit code, stdout, stderr).
fn run_build(dir: &Path, args: &[&str]) -> (Option<i32>, String, String) {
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

fn parse_ndjson(stdout: &str) -> Vec<serde_json::Value> {
    stdout
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|line| serde_json::from_str(line).unwrap_or_else(|e| panic!("stdout line is not JSON ({e}): {line}")))
        .collect()
}

fn events(values: &[serde_json::Value]) -> Vec<&str> {
    values.iter().map(|v| v["event"].as_str().expect("event field")).collect()
}

fn repo() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").canonicalize().expect("the repository root");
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

/// (kit, atlas, Python 2.7) for the end-to-end builds, when this machine has them.
fn real_tools() -> Option<(PathBuf, PathBuf, PathBuf)> {
    let kit = from_env("UW_KIT_DIR").or_else(|| find_up("Module_system 1.171")).filter(|p| p.is_dir());
    let atlas = from_env("UW_ATLAS").or_else(|| find_up("target/uw-staging/atlas.json")).filter(|p| p.is_file());
    let python = from_env("UW_PYTHON").or_else(|| Some(PathBuf::from(r"C:\Python27\python.exe"))).filter(|p| p.is_file());
    match (kit, atlas, python) {
        (Some(k), Some(a), Some(p)) => Some((k, a, p)),
        _ => None,
    }
}

/// `--save-break-ok` is a real flag (not swallowed as the folder, not "unexpected argument"),
/// and a build that stops before the kit never reaches the record-effect gate: no
/// `save_effect` event, and the failure is the missing Python, nothing about saves.
#[test]
fn save_break_ok_flag_is_accepted_before_the_folder() {
    let dir = scratch("flag-accepted");
    std::fs::write(dir.join("input.uw"), "mod sal_e04_clean\n").expect("input.uw");
    let text = |p: &Path| p.display().to_string();
    let (code, stdout, stderr) = run_build(
        &dir,
        &[
            "--save-break-ok",
            &text(&dir),
            "--json",
            "--atlas",
            FIXTURE,
            "--kit",
            &text(&dir.join("no-kit")),
            "--python",
            &text(&dir.join("no-python.exe")),
        ],
    );
    assert_eq!(code, Some(1), "without Python 2.7 the build must stop:\n{stdout}\n{stderr}");
    let values = parse_ndjson(&stdout);
    assert_eq!(events(&values), ["start", "checked", "generated", "error", "done"], "{values:?}");
    let message = values.iter().filter_map(|v| v["message"].as_str()).collect::<Vec<_>>().join("\n");
    assert!(message.contains("Python 2.7 not found"), "{message}");
    assert!(!message.contains("unexpected argument"), "{message}");
    assert!(!events(&values).contains(&"save_effect"), "{values:?}");
    std::fs::remove_dir_all(&dir).ok();
}

/// The core scale guard: a locked scale change is `BREAKS OLD SAVES` by default — and stays an
/// error with `--save-break-ok` for now (the flag gates the install, it does not rewrite a
/// locked scale; see the lane report). Either way `slots.lock` is byte-for-byte untouched.
#[test]
fn scale_break_errors_by_default_and_with_the_flag_lock_untouched() {
    let dir = scratch("scale-guard");
    let proj = dir.join("proj");
    let atlas_dir = proj.join("target").join("uw-staging");
    std::fs::create_dir_all(&atlas_dir).expect("atlas folder");
    std::fs::copy(KIT_ATLAS, atlas_dir.join("atlas.json")).expect("fixture atlas");
    std::fs::write(proj.join("main.uw"), "var troop.loyalty = 1.5\n").expect("main.uw");
    let lock = "[schema]\nformat = 2\nsave_schema = 0\n\n[scale]\n\"troop.loyalty\" = \"raw\"\n";
    std::fs::write(proj.join("slots.lock"), lock).expect("slots.lock");
    let text = |p: &Path| p.display().to_string();

    // Human mode on purpose: under `--json` a printed diagnostic would swallow the generic
    // error line that carries the guard's message.
    let proj_text = text(&proj);
    let no_kit = text(&dir.join("no-kit"));
    let no_python = text(&dir.join("no-python.exe"));
    for extra in [&[][..], &["--save-break-ok"][..]] {
        let mut args = vec![proj_text.as_str(), "--atlas", KIT_ATLAS, "--kit", no_kit.as_str(), "--python", no_python.as_str()];
        args.extend(extra.iter().copied());
        let (code, stdout, stderr) = run_build(&dir, &args);
        assert_eq!(code, Some(1), "a scale break must error (extra {extra:?}):\n{stdout}\n{stderr}");
        let shown = format!("{stdout}\n{stderr}");
        assert!(shown.contains("error[E0307]") && shown.contains("save break") && shown.contains("troop.loyalty"), "extra {extra:?}: {shown}");
        assert_eq!(std::fs::read_to_string(proj.join("slots.lock")).unwrap(), lock, "extra {extra:?}: lock untouched");
        assert!(!proj.join("flows.lock").exists(), "extra {extra:?}: no flows.lock written");
    }
    std::fs::remove_dir_all(&dir).ok();
}

/// A tiny legacy mod in `proj`, ready for a real kit build (`--no-install` keeps the
/// machine's Modules folder out of the test).
fn legacy_mod(proj: &Path) {
    std::fs::create_dir_all(proj).expect("proj folder");
    std::fs::write(proj.join("input.uw"), "mod sal_e04_clean\n").expect("input.uw");
}

fn real_build_args<'a>(proj: &'a Path, tools: &'a (PathBuf, PathBuf, PathBuf), extra: &[&'a str]) -> Vec<&'a str> {
    let mut args = vec![
        proj.to_str().expect("proj path"),
        "--no-install",
        "--kit",
        tools.0.to_str().expect("kit path"),
        "--atlas",
        tools.1.to_str().expect("atlas path"),
        "--python",
        tools.2.to_str().expect("python path"),
    ];
    args.extend(extra.iter().copied());
    args
}

/// A clean real build ends with the silent 3-line report; under `--json` the same verdict
/// rides as a `save_effect` event with an empty breaking list.
#[test]
fn clean_real_build_reports_silent_record_effect() {
    let Some(tools) = real_tools() else {
        eprintln!("save_break_sal_e04 clean-build skipped: kit, atlas or Python 2.7 missing");
        return;
    };
    let dir = scratch("clean-real");
    let proj = dir.join("proj");
    legacy_mod(&proj);

    let (code, stdout, stderr) = run_build(&dir, &real_build_args(&proj, &tools, &[]));
    assert_eq!(code, Some(0), "the clean mod must build:\n{stdout}\n{stderr}");
    let lines: Vec<&str> = stdout.lines().collect();
    let at = lines.iter().position(|l| l.starts_with("record effect:")).expect("the report line");
    assert_eq!(lines[at], "record effect: silent", "{stdout}");
    assert!(lines[at + 1].starts_with("  "), "{stdout}");
    assert_eq!(lines[at + 2], "  old saves stay valid", "{stdout}");

    let (code, stdout, stderr) = run_build(&dir, &real_build_args(&proj, &tools, &["--json"]));
    assert_eq!(code, Some(0), "the clean mod must build:\n{stdout}\n{stderr}");
    let values = parse_ndjson(&stdout);
    let effect = values.iter().find(|v| v["event"] == "save_effect").expect("save_effect event");
    assert_eq!(effect["effect"], "silent", "{effect}");
    assert_eq!(effect["breaking"].as_array().expect("breaking list").len(), 0, "{effect}");
    assert_eq!(effect["save_break_ok"], false, "{effect}");
    assert_eq!(values.last().expect("done line")["status"], "ok", "{values:?}");
    std::fs::remove_dir_all(&dir).ok();
}

/// A quick-strings lock the build cannot keep verbatim (a line that is not an `id text`
/// pair, so the kit seed drops it and the saved indices would shift) is `BREAKS OLD SAVES`:
/// the build errors by default and installs nothing; with `--save-break-ok` it proceeds
/// and the report says the break was accepted.
#[test]
fn tampered_quick_strings_breaks_by_default_and_the_flag_accepts() {
    let Some(tools) = real_tools() else {
        eprintln!("save_break_sal_e04 tamper-build skipped: kit, atlas or Python 2.7 missing");
        return;
    };
    let dir = scratch("tamper-real");
    let proj = dir.join("proj");
    legacy_mod(&proj);
    let (code, stdout, stderr) = run_build(&dir, &real_build_args(&proj, &tools, &[]));
    assert_eq!(code, Some(0), "setup build:\n{stdout}\n{stderr}");

    let tamper = |proj: &Path| {
        let lock = proj.join("quick_strings.lock");
        let mut text = std::fs::read_to_string(&lock).expect("quick_strings.lock from the setup build");
        text.push_str("boguslinewithoutpair\n");
        std::fs::write(&lock, text).expect("tampered lock");
    };

    tamper(&proj);
    let (code, stdout, stderr) = run_build(&dir, &real_build_args(&proj, &tools, &[]));
    assert_eq!(code, Some(1), "a breaking record effect must error by default:\n{stdout}\n{stderr}");
    assert!(stdout.contains("record effect: BREAKS OLD SAVES"), "{stdout}");
    assert!(stdout.contains("install blocked"), "{stdout}");
    assert!(stderr.contains("breaks old saves") && stderr.contains("--save-break-ok"), "{stderr}");
    assert!(!stdout.contains("done      output"), "{stdout}");

    // The failed build already rewrote the lock clean (the kit ran); tamper again so the
    // flagged build faces the same break and accepts it explicitly.
    tamper(&proj);
    let (code, stdout, stderr) = run_build(&dir, &real_build_args(&proj, &tools, &["--save-break-ok"]));
    assert_eq!(code, Some(0), "with --save-break-ok the build must proceed:\n{stdout}\n{stderr}");
    assert!(stdout.contains("record effect: BREAKS OLD SAVES"), "{stdout}");
    assert!(stdout.contains("accepted (--save-break-ok)"), "{stdout}");
    std::fs::remove_dir_all(&dir).ok();
}
