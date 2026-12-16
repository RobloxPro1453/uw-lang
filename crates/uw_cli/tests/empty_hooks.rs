//! ROADMAP I4: Empty-base (`base = "empty"`) end-to-end hook, `native()` refusal,
//! and `base.lock` immutability checks through the real `uw check` CLI.

use std::path::PathBuf;
use std::process::Command;

fn uw_bin() -> &'static str {
    env!("CARGO_BIN_EXE_uw")
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
}

fn atlas_fixture() -> PathBuf {
    let root = repo_root();
    let staging = root.join("target").join("uw-staging").join("atlas.json");
    if staging.is_file() {
        return staging;
    }
    root.join("crates")
        .join("uw_core")
        .join("tests")
        .join("fixtures")
        .join("atlas_kit.json")
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "uw-empty-hooks-test-{}-{tag}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("features")).unwrap();
    dir
}

#[test]
fn empty_base_reports_unwritten_channeled_hooks_and_accepts_hook_overrides() {
    let dir = scratch("hooks_ok");
    std::fs::write(dir.join("uw.toml"), "base = \"empty\"\n").unwrap();
    std::fs::write(
        dir.join("main.uw"),
        "on game.start {\n    display.message(\"world boot\")\n}\n\n\
         override script.game_get_troop_wage(t: troop, p: party) -> number {\n    return 5\n}\n",
    )
    .unwrap();

    let out = Command::new(uw_bin())
        .args(["check", &dir.to_string_lossy()])
        .env("UW_ATLAS", atlas_fixture())
        .current_dir(repo_root())
        .output()
        .expect("run uw check on empty base");
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "stdout:\n{stdout}\nstderr:\n{stderr}");
    assert!(
        stderr.contains("empty base"),
        "expected empty-base channeled hook W2 warnings on stderr, got:\nstdout:\n{stdout}\nstderr:\n{stderr}"
    );
    let combined = format!("{stdout}\n{stderr}");
    // Writing game_get_troop_wage should remove it from the unwritten channeled-hook warning list.
    assert!(
        !combined.contains("game_get_troop_wage"),
        "written hook must not appear in unwritten warnings:\n{combined}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn empty_base_refuses_native_call_with_clear_error() {
    let dir = scratch("native_refused");
    std::fs::write(dir.join("uw.toml"), "base = \"empty\"\n").unwrap();
    std::fs::write(
        dir.join("main.uw"),
        "override script.game_start {\n    native()\n    display.message(\"after\")\n}\n",
    )
    .unwrap();

    let out = Command::new(uw_bin())
        .args(["check", &dir.to_string_lossy()])
        .env("UW_ATLAS", atlas_fixture())
        .current_dir(repo_root())
        .output()
        .expect("run uw check with native() on empty base");
    assert!(
        !out.status.success(),
        "expected native() on empty base to fail, stdout:\n{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let combined = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        combined.to_lowercase().contains("native") && combined.to_lowercase().contains("empty"),
        "error should explain why native() is forbidden on empty base:\n{combined}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn base_lock_refuses_switching_between_empty_and_native() {
    let dir = scratch("base_lock");
    std::fs::write(dir.join("uw.toml"), "base = \"native\"\n").unwrap();
    std::fs::write(dir.join("base.lock"), "base = \"empty\"\n").unwrap();
    std::fs::write(
        dir.join("main.uw"),
        "on game.start {\n    display.message(\"hi\")\n}\n",
    )
    .unwrap();

    let out = Command::new(uw_bin())
        .args(["check", &dir.to_string_lossy()])
        .env("UW_ATLAS", atlas_fixture())
        .current_dir(repo_root())
        .output()
        .expect("run uw check with mismatched base.lock");
    assert!(
        !out.status.success(),
        "expected base.lock mismatch to fail, stdout:\n{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let combined = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        combined.contains("base.lock"),
        "expected base.lock error message, got:\n{combined}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
