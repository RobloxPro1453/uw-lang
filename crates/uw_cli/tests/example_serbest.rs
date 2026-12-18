//! Free-layout example (`examples/serbest`): `.uw` files in any folders run through the real CLI -
//! `uw check` is clean, `uw fix imports` has nothing to suggest (every file is already reached,
//! including both same-named `stamina.uw` files, one bound through `as`), and `uw report` prints the
//! flow line of the example's waiting market flow.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The stripped kit atlas the crate's other CLI tests use (`uw check`/`uw report` need one).
const ATLAS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../uw_core/tests/fixtures/atlas_kit.json");

/// The example folder, canonicalized and without Windows' `\\?\` long-path prefix.
fn example() -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/serbest")
        .canonicalize()
        .expect("examples/serbest exists");
    match dir.to_str().and_then(|s| s.strip_prefix(r"\\?\")) {
        Some(plain) => PathBuf::from(plain),
        None => dir,
    }
}

/// Runs `uw` with the given arguments and no stdin, returning success, stdout and stderr.
fn uw(args: &[&str]) -> (bool, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_uw"))
        .args(args)
        .stdin(Stdio::null())
        .output()
        .expect("uw runs");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn serbest_example_passes_uw_check_without_errors() {
    let dir = example();
    let dir = dir.to_str().expect("example path is UTF-8");
    let (ok, stdout, stderr) = uw(&["check", dir, "--atlas", ATLAS]);
    assert!(ok, "uw check examples/serbest failed:\nstdout:\n{stdout}\nstderr:\n{stderr}");
    assert!(stdout.contains("ok: no errors"), "check summary:\nstdout:\n{stdout}\nstderr:\n{stderr}");
}

#[test]
fn uw_fix_imports_suggests_nothing_for_serbest() {
    let dir = example();
    let dir = dir.to_str().expect("example path is UTF-8");

    // `--json` is the machine list of suggested lines: empty means nothing is missing.
    let (ok, stdout, stderr) = uw(&["fix", "imports", dir, "--json"]);
    assert!(ok, "uw fix imports --json failed:\nstdout:\n{stdout}\nstderr:\n{stderr}");
    assert_eq!(stdout.trim(), "[]", "fix imports suggested lines:\n{stdout}");

    // The plain form says every project file is already reached and prints no `import` line.
    let (ok, stdout, stderr) = uw(&["fix", "imports", dir]);
    assert!(ok, "uw fix imports failed:\nstdout:\n{stdout}\nstderr:\n{stderr}");
    assert!(stdout.contains("already reaches"), "fix imports output:\n{stdout}");
    assert!(!stdout.contains("import "), "fix imports must suggest no import lines:\n{stdout}");
}

#[test]
fn uw_report_includes_the_serbest_flow_lines() {
    let dir = example();
    let dir = dir.to_str().expect("example path is UTF-8");
    let (ok, stdout, stderr) = uw(&["report", dir, "--atlas", ATLAS]);
    assert!(ok, "uw report failed:\nstdout:\n{stdout}\nstderr:\n{stderr}");
    assert!(stdout.contains("flows:\n"), "report has no flows section:\n{stdout}");

    let flows: Vec<&str> = stdout.lines().filter(|line| line.starts_with("  pazar.")).collect();
    let market = flows
        .iter()
        .find(|line| line.starts_with("  pazar.pazar_turu fid="))
        .unwrap_or_else(|| panic!("no line for pazar.pazar_turu in:\n{stdout}\nhandled flows: {flows:?}"));
    assert!(market.contains("clocks=mission"), "named flow clock: {market}");
    assert!(market.contains("copies=1"), "named flow copies: {market}");
    let listener = flows
        .iter()
        .find(|line| line.contains("on_pazar_nabzi") && line.contains("copies=2"))
        .unwrap_or_else(|| panic!("no `max 2` listener flow line in:\n{stdout}\nhandled flows: {flows:?}"));
    assert!(listener.contains("fid="), "listener flow line: {listener}");
}
