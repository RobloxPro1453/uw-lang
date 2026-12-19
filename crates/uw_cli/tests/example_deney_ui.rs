//! UI experiment example (`examples/deney_ui`): the owner's single-session menu of UI experiments
//! (two read-only presentations, listbox, scrollable 40 rows, text/number entries, combo, slider,
//! overlay animation, hover/click, mesh/image button, text extremes, fullscreen return, Esc, extras),
//! the OLCUM measurement pages (one per overlay kind, position read back with overlay_get_position)
//! and the 11A/11B and 14A/14B return / background alternatives.
//! Everything is ordinary UW code; `uw check` must be clean so the example stays buildable.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The stripped kit atlas the crate's other CLI tests use (`uw check` needs one).
const ATLAS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../uw_core/tests/fixtures/atlas_kit.json");

/// The example folder, canonicalized and without Windows' `\\?\` long-path prefix.
fn example() -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/deney_ui")
        .canonicalize()
        .expect("examples/deney_ui exists");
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
fn deney_ui_example_passes_uw_check_without_errors() {
    let dir = example();
    let dir = dir.to_str().expect("example path is UTF-8");
    let (ok, stdout, stderr) = uw(&["check", dir, "--atlas", ATLAS]);
    assert!(ok, "uw check examples/deney_ui failed:\nstdout:\n{stdout}\nstderr:\n{stderr}");
    assert!(stdout.contains("ok: no errors"), "check summary:\nstdout:\n{stdout}\nstderr:\n{stderr}");
}
