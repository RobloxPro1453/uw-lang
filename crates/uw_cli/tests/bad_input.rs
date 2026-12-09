//! Bad user input must be a clean error (exit 1, a message naming the problem), never a
//! silent fallback, a panic, or a half-made output folder.

use std::path::PathBuf;
use std::process::Command;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("uw-bad-input-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch folder");
    dir
}

fn run(args: &[&str], cwd: &std::path::Path) -> (bool, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_uw"))
        .args(args)
        .current_dir(cwd)
        .output()
        .expect("uw runs");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

/// A flag that needs a value but gets none is an error naming the flag. It used to be
/// silently dropped (`atlas = it.next().map(...)`), so `uw graph x --atlas` quietly used
/// whatever atlas was found lying around — and `uw roundtrip --atlas` ran the whole
/// (minutes-long) measure against the repo atlas.
#[test]
fn a_flag_without_a_value_is_an_error() {
    let dir = scratch("flags");
    for (args, needle) in [
        (&["graph", "praven", "--atlas"][..], "--atlas needs a path"),
        (&["graph", "praven", "--tr"][..], "--tr needs a path"),
        (&["view", "--atlas"][..], "--atlas needs a path"),
        (&["roundtrip", "--atlas"][..], "--atlas needs a path"),
        (&["roundtrip", "--out"][..], "--out needs a folder"),
    ] {
        let (ok, out, err) = run(args, &dir);
        assert!(!ok, "`uw {}` must fail:\n{out}\n{err}", args.join(" "));
        assert!(
            err.contains(needle),
            "`uw {}` must name the missing value ({needle}):\n{out}\n{err}",
            args.join(" ")
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// `uw decompile` with a missing atlas must not create the output folder: inputs are
/// validated before anything is written.
#[test]
fn decompile_with_a_missing_atlas_creates_no_output_folder() {
    let dir = scratch("decompile");
    let moduledir = dir.join("mymod");
    std::fs::create_dir_all(&moduledir).expect("mod folder");
    let out_dir = dir.join("out");
    let (ok, out, err) = run(
        &[
            "decompile",
            moduledir.to_str().expect("utf-8 path"),
            "--out",
            out_dir.to_str().expect("utf-8 path"),
            "--atlas",
            dir.join("no-such-atlas.json").to_str().expect("utf-8 path"),
        ],
        &dir,
    );
    assert!(
        !ok,
        "decompile with a missing atlas must fail:\n{out}\n{err}"
    );
    assert!(
        !out_dir.exists(),
        "a failed decompile must not create its output folder"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// `uw check --json` on a setup failure (here: the atlas file does not exist) prints one
/// JSON error object and the summary on stdout — every stdout line is JSON, as an editor
/// reading NDJSON expects — instead of plain stderr text plus a bare summary.
#[test]
fn check_json_setup_failure_is_json() {
    let dir = scratch("check-json");
    std::fs::write(dir.join("main.uw"), "fn f() {}\n").expect("main.uw");
    let missing = dir.join("no-such-atlas.json");
    let (ok, out, err) = run(
        &[
            "check",
            dir.to_str().expect("utf-8 path"),
            "--json",
            "--atlas",
            missing.to_str().expect("utf-8 path"),
        ],
        &dir,
    );
    assert!(!ok, "check with a missing atlas must fail:\n{out}\n{err}");
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(
        lines.len(),
        2,
        "one JSON error and the summary, nothing else:\n{out}\nstderr:\n{err}"
    );
    let error: serde_json::Value = serde_json::from_str(lines[0]).expect("first line is JSON");
    assert_eq!(error["severity"], "error");
    assert!(
        error["message"]
            .as_str()
            .unwrap_or("")
            .contains("no-such-atlas.json"),
        "{error}"
    );
    let summary: serde_json::Value = serde_json::from_str(lines[1]).expect("last line is JSON");
    assert_eq!(summary["summary"]["errors"], 1);
    assert_eq!(summary["summary"]["warnings"], 0);
    let _ = std::fs::remove_dir_all(&dir);
}
