//! ROADMAP I10: `uw new <dir> --preset native|empty` project preset skeletons.

use std::path::PathBuf;
use std::process::Command;

fn uw_bin() -> &'static str {
    env!("CARGO_BIN_EXE_uw")
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "uw-presets-test-{}-{tag}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir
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

#[test]
fn preset_native_and_empty_write_valid_checkable_projects() {
    let native_dir = scratch("native");
    let out = Command::new(uw_bin())
        .args(["new", &native_dir.to_string_lossy(), "--preset", "native"])
        .current_dir(repo_root())
        .output()
        .expect("run uw new --preset native");
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let toml = std::fs::read_to_string(native_dir.join("uw.toml")).expect("uw.toml");
    assert!(toml.contains("base = \"native\""), "{toml}");
    assert!(native_dir.join("main.uw").is_file());
    assert!(native_dir.join("features").is_dir());

    let check_native = Command::new(uw_bin())
        .args(["check", &native_dir.to_string_lossy()])
        .env("UW_ATLAS", atlas_fixture())
        .current_dir(repo_root())
        .output()
        .expect("check native preset");
    assert!(
        check_native.status.success(),
        "native preset failed uw check:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&check_native.stdout),
        String::from_utf8_lossy(&check_native.stderr)
    );

    let empty_dir = scratch("empty");
    let out = Command::new(uw_bin())
        .args(["new", &empty_dir.to_string_lossy(), "--preset", "empty"])
        .current_dir(repo_root())
        .output()
        .expect("run uw new --preset empty");
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let toml = std::fs::read_to_string(empty_dir.join("uw.toml")).expect("uw.toml");
    assert!(toml.contains("base = \"empty\""), "{toml}");
    assert!(empty_dir.join("main.uw").is_file());
    assert!(empty_dir.join("features").is_dir());

    let check_empty = Command::new(uw_bin())
        .args(["check", &empty_dir.to_string_lossy()])
        .env("UW_ATLAS", atlas_fixture())
        .current_dir(repo_root())
        .output()
        .expect("check empty preset");
    assert!(
        check_empty.status.success(),
        "empty preset failed uw check:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&check_empty.stdout),
        String::from_utf8_lossy(&check_empty.stderr)
    );
    let check_stderr = String::from_utf8_lossy(&check_empty.stderr);
    assert!(
        check_stderr.contains("empty base"),
        "expected empty-base hook warnings on stderr, got:\nstdout: {}\nstderr: {check_stderr}",
        String::from_utf8_lossy(&check_empty.stdout)
    );

    let _ = std::fs::remove_dir_all(&native_dir);
    let _ = std::fs::remove_dir_all(&empty_dir);
}

#[test]
fn preset_refuses_unknown_value_conflicts_and_nonempty_folder() {
    let dir = scratch("errors");
    let bad = Command::new(uw_bin())
        .args(["new", &dir.to_string_lossy(), "--preset", "mars"])
        .current_dir(repo_root())
        .output()
        .expect("run unknown preset");
    assert!(!bad.status.success());
    let err = String::from_utf8_lossy(&bad.stderr);
    assert!(err.contains("native") && err.contains("empty"), "{err}");

    let conflict = Command::new(uw_bin())
        .args(["new", &dir.to_string_lossy(), "--preset", "empty", "--empty"])
        .current_dir(repo_root())
        .output()
        .expect("run conflicting flags");
    assert!(!conflict.status.success());

    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("existing.txt"), "keep").unwrap();
    let nonempty = Command::new(uw_bin())
        .args(["new", &dir.to_string_lossy(), "--preset", "native"])
        .current_dir(repo_root())
        .output()
        .expect("run on non-empty dir");
    assert!(!nonempty.status.success());
    let _ = std::fs::remove_dir_all(&dir);
}
