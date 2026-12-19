//! End-to-end CLI tests for `uw.toml`'s `entry` key: a project whose entry is `giris.uw`
//! (no `main.uw`) checks, fixes imports into `giris.uw`, is found from a deep subfolder, and
//! refuses invalid entry values with an explicit error.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The small kit atlas the crate's other CLI tests use (`uw check` needs one).
const ATLAS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../uw_core/tests/fixtures/atlas_kit.json");

/// A fresh scratch folder for one test (outside the repository, never reused).
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("uw-entry-basic-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch folder");
    let dir = dir.canonicalize().expect("canonical scratch folder");
    match dir.to_str().and_then(|s| s.strip_prefix(r"\\?\")) {
        Some(plain) => PathBuf::from(plain),
        None => dir,
    }
}

/// Runs `uw` with this folder as the working folder and no stdin (so a prompt reads "no").
fn uw_in(dir: &Path, args: &[&str]) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_uw"))
        .current_dir(dir)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .expect("uw runs");
    let text = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    (out.status.success(), text)
}

#[test]
fn configured_entry_checks_fixes_imports_and_is_found_from_a_subfolder() {
    let project = scratch("basic");
    std::fs::write(project.join("uw.toml"), "entry = \"giris.uw\"\n").expect("uw.toml");
    std::fs::write(project.join("giris.uw"), "var baslangic = 1\n").expect("giris.uw");
    std::fs::create_dir_all(project.join("features")).expect("features folder");
    std::fs::write(project.join("features/ek.uw"), "var ek = 2\n").expect("features/ek.uw");
    assert!(!project.join("main.uw").exists(), "the project has no main.uw");

    // Legacy no-import project: every project file is built from the configured entry.
    let (ok, text) = uw_in(&project, &["check", "--atlas", ATLAS]);
    assert!(ok, "uw check with entry = giris.uw failed: {text}");
    assert!(text.contains("ok: no errors"), "check summary missing: {text}");
    assert!(text.contains("giris.uw"), "check names the entry it started from: {text}");

    // `uw fix imports --write` writes the missing import into giris.uw, never creating main.uw.
    let (ok, text) = uw_in(&project, &["fix", "imports", "--write"]);
    assert!(ok, "uw fix imports --write failed: {text}");
    let entry = std::fs::read_to_string(project.join("giris.uw")).expect("giris.uw");
    assert!(entry.contains("import ek"), "import added to giris.uw: {entry}");
    assert!(!project.join("main.uw").exists(), "main.uw must not be created");

    // Running `uw check` inside a subfolder walks up to the project root through uw.toml's entry.
    let deep = project.join("features");
    let (ok, text) = uw_in(&deep, &["check", "--atlas", ATLAS]);
    assert!(ok, "uw check from a subfolder failed: {text}");
    assert!(text.contains("ok: no errors"), "check summary missing from subfolder: {text}");
    assert!(text.contains("giris.uw"), "subfolder check names the configured entry: {text}");

    let _ = std::fs::remove_dir_all(&project);
}

#[test]
fn report_and_llm_name_and_follow_the_configured_entry() {
    let project = scratch("report");
    std::fs::write(project.join("uw.toml"), "entry = \"giris.uw\"\n").expect("uw.toml");
    std::fs::write(project.join("giris.uw"), "import ek\nvar baslangic = 1\n").expect("giris.uw");
    std::fs::create_dir_all(project.join("features")).expect("features folder");
    std::fs::write(project.join("features/ek.uw"), "var ek = 2\n").expect("features/ek.uw");
    std::fs::write(project.join("features/unused.uw"), "var kullanilmayan = 3\n")
        .expect("features/unused.uw");

    let (ok, text) = uw_in(&project, &["report", "--no-check"]);
    assert!(ok, "uw report failed: {text}");
    assert!(
        text.contains("entry: giris.uw\n"),
        "report names the configured entry: {text}"
    );
    assert!(
        text.contains("İçe aktarma ağacı:\ngiris.uw\n  features/ek.uw\n"),
        "import tree starts at the configured entry: {text}"
    );
    assert!(
        text.contains("  features/unused.uw\n"),
        "unimported file is listed: {text}"
    );
    assert!(
        !text.contains("main.uw"),
        "the report must not invent main.uw: {text}"
    );

    let (ok, text) = uw_in(&project, &["report", "--no-check", "--json"]);
    assert!(ok, "uw report --json failed: {text}");
    let doc: serde_json::Value = serde_json::from_str(&text).expect("report json");
    assert_eq!(doc["entry"], "giris.uw");
    assert_eq!(doc["import_tree"][0], "giris.uw");

    let (ok, text) = uw_in(&project, &["llm", "--no-check"]);
    assert!(ok, "uw llm failed: {text}");
    assert!(
        text.contains("- Entry file: `giris.uw`"),
        "llm names the configured entry: {text}"
    );

    let _ = std::fs::remove_dir_all(&project);
}

#[test]
fn invalid_entry_values_fail_with_an_explicit_error() {
    for (name, value, needle) in [
        ("missing", "yok.uw", "yok.uw"),
        ("dotdot", "../x.uw", ".."),
        ("absolute", "C:/x.uw", "x.uw"),
        ("not-uw", "main.txt", ".uw"),
    ] {
        let project = scratch(name);
        std::fs::write(project.join("uw.toml"), format!("entry = \"{value}\"\n")).expect("uw.toml");
        let (ok, text) = uw_in(&project, &["check", "--atlas", ATLAS]);
        assert!(!ok, "invalid entry {value:?} must fail:\n{text}");
        assert!(
            text.contains("entry") && text.contains(needle),
            "invalid entry {value:?} must name the problem: {text}"
        );
        let _ = std::fs::remove_dir_all(&project);
    }
}
