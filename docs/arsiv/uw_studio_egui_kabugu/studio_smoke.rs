//! End-to-end smoke test for the built `uw-studio` binary in decompile mode,
//! headless (std only — no extra dev-dependencies).
//!
//! Contract read from the binary sources (read-only):
//! - `src/main.rs:29-56`: `--folder <path>`, `--screenshot <png>`,
//!   `--self-test <json>`; headless (inactive viewport) when screenshot or
//!   self-test is present.
//! - `src/view.rs:299-305`: `--folder` loads `<folder>/uw/` via
//!   `storage::load_folder` and switches to decompile mode.
//! - `src/view.rs:736-767`: self-test runs at frame >= 20, writes its JSON,
//!   then closes the viewport (process should exit 0); screenshot is
//!   requested at frame 120 and the window closes once the screenshot
//!   event arrives and the PNG is saved.
//! - `src/view/canvas.rs:724-787` (`run_self_test`, snapshot read for this
//!   test): the JSON is `{"version": 1, "steps": [...], "passed": bool}`.
//!   No decompile `loaded`/`blocks` fields existed in that snapshot, and in
//!   decompile mode some flow-canvas steps (load/hud) may legitimately be
//!   `passed: false` because the canvas is not drawn. So this test asserts
//!   loosely: exit success, a non-empty JSON object containing the current
//!   `"passed"` key — and *if* a future decompile field appears, that it
//!   also carries loaded/block information. It deliberately does not assert
//!   `passed == true`.
//! - `src/engine.rs:77-158` (`RawopsDoc::from_json`): `uw-rawops/1` shape —
//!   `tables.<t>.blocks[]` with `id`/`label`/`ops[]` (`code`/`name`/`args`),
//!   `ids.<t>: [..]`, `records.<t>: [{id, value}]`, `variables: [..]`.
//! - `src/storage.rs:132-148` (`record_header_id`): a record header is
//!   exactly two whitespace-separated tokens `<kind> <id>` ending in `{`,
//!   with `id` made of ASCII alphanumerics / `_`.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_root(test_name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!(
        "uw-studio-smoke-{test_name}-{}-{nanos}",
        std::process::id()
    ))
}

fn write_file(path: &Path, content: &str) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .unwrap_or_else(|e| panic!("cannot create {}: {e}", parent.display()));
    }
    std::fs::write(path, content)
        .unwrap_or_else(|e| panic!("cannot write {}: {e}", path.display()));
}

/// Builds `<root>/mod/uw/` — a minimal synthetic decompile output folder.
fn build_fixture(root: &Path) -> PathBuf {
    let mod_dir = root.join("mod");
    let uw = mod_dir.join("uw");

    let rawops = r##"{
  "format": "uw-rawops/1",
  "folder": "smoke-mod",
  "variables": ["g_x"],
  "quick_strings": [],
  "ids": {"scripts": ["script_a", "script_b"]},
  "tables": {
    "scripts": {
      "blocks": [
        {
          "id": "script_a",
          "label": "scripts/a",
          "ops": [
            {"code": 1, "name": "call_script", "args": ["script_b"]},
            {"code": 2133, "name": "assign", "args": ["$g_x", 3]}
          ]
        },
        {
          "id": "script_b",
          "label": "scripts/b",
          "ops": [
            {"code": 2, "name": "call_script", "args": ["script_a"]}
          ]
        }
      ]
    }
  },
  "records": {"troops": [{"id": "trp_x", "value": ["x"]}]}
}
"##;
    write_file(&uw.join("rawops.json"), rawops);

    // Section headers `// <table>/<label>` are what storage::split_op_text keys on.
    let scripts = "// scripts/a\ncall_script script_b\nassign $g_x 3\n\n// scripts/b\ncall_script script_a\n";
    write_file(&uw.join("scripts.uw"), scripts);

    // Header per storage::record_header_id: two tokens, kind + id, ending in '{'.
    let troops = "troop trp_x {\n  id trp_x\n  name x\n}\n";
    write_file(&uw.join("records").join("troops.uw"), troops);

    write_file(&uw.join("REPORT.txt"), "smoke report\n");
    mod_dir
}

fn run_studio(bin: &Path, folder: &Path, flag: &str, out: &Path) -> std::process::Output {
    // No timeout exists in std; we rely on the app's headless close behaviour
    // (self-test closes at frame >= 20, screenshot after the frame-120 shot).
    // Keeping this to the two runs below bounds any hang to this one test.
    match Command::new(bin)
        .arg("--folder")
        .arg(folder)
        .arg(flag)
        .arg(out)
        .output()
    {
        Ok(output) => output,
        Err(e) => panic!(
            "failed to spawn uw-studio binary {} ({flag} {}): {e}",
            bin.display(),
            out.display()
        ),
    }
}

fn assert_success(output: &std::process::Output, what: &str) {
    assert!(
        output.status.success(),
        "uw-studio {what} exited with {} (expected success)\nstdout:\n{}\nstderr:\n{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn studio_smoke_decompile_headless() {
    let bin = Path::new(env!("CARGO_BIN_EXE_uw-studio"));
    let root = temp_root("decompile");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root)
        .unwrap_or_else(|e| panic!("cannot create {}: {e}", root.display()));
    let mod_dir = build_fixture(&root);

    // 1) Self-test run.
    let result_json = root.join("result.json");
    let output = run_studio(bin, &mod_dir, "--self-test", &result_json);
    assert_success(&output, "--self-test");
    assert!(
        result_json.is_file(),
        "self-test JSON was not written to {}\nstdout:\n{}\nstderr:\n{}",
        result_json.display(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let size = std::fs::metadata(&result_json).map(|m| m.len()).unwrap_or(0);
    assert!(size > 0, "self-test JSON is empty: {}", result_json.display());
    let text = std::fs::read_to_string(&result_json)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", result_json.display()));
    let trimmed = text.trim();
    assert!(
        trimmed.starts_with('{') && trimmed.ends_with('}'),
        "self-test output is not a JSON object: {text}"
    );
    // Current run_self_test shape (view/canvas.rs): version/steps/passed.
    // `passed` may be false in decompile mode (flow-canvas steps), so only
    // the key's presence is asserted, not its value. If/when a decompile
    // check is added, require it to mention loaded/block counts too.
    assert!(
        text.contains("\"passed\""),
        "self-test JSON lacks the expected \"passed\" key: {text}"
    );
    if text.contains("\"decompile\"") {
        assert!(
            text.contains("loaded") || text.contains("block"),
            "decompile self-test field lacks loaded/block info: {text}"
        );
    }

    // 2) Screenshot run.
    let shot = root.join("shot.png");
    let output = run_studio(bin, &mod_dir, "--screenshot", &shot);
    assert_success(&output, "--screenshot");
    assert!(
        shot.is_file(),
        "screenshot was not written to {}\nstdout:\n{}\nstderr:\n{}",
        shot.display(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let png = std::fs::read(&shot)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", shot.display()));
    assert!(
        png.len() > 1000,
        "screenshot too small ({} bytes): {}",
        png.len(),
        shot.display()
    );
    assert_eq!(
        &png[..4],
        &[0x89, b'P', b'N', b'G'],
        "screenshot is not a PNG file: {}",
        shot.display()
    );

    let _ = std::fs::remove_dir_all(&root);
}
