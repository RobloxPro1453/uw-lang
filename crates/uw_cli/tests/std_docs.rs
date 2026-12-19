//! The `std.*` reference pages under `docs/std/` are generated from the doc comments in
//! `crates/uw_core/std/*.uw` by `tools/gen_std_docs.py`.  These tests prove the committed
//! pages are current (`--check` exits 0) and that a stale fixture is caught: changing a doc
//! comment in a throw-away copy makes `--check` exit 1, report the page as stale and leave
//! the page untouched.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

fn repo_root() -> PathBuf {
    PathBuf::from(ROOT).canonicalize().expect("repo root")
}

fn python() -> &'static str {
    if cfg!(windows) { "python" } else { "python3" }
}

fn run_check(script: &Path, cwd: &Path) -> Output {
    Command::new(python())
        .arg(script)
        .arg("--check")
        .current_dir(cwd)
        .output()
        .unwrap_or_else(|err| panic!("could not run {}: {err}", python()))
}

fn text(output: &Output) -> (String, String) {
    (
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

fn copy_dir(source: &Path, target: &Path) {
    fs::create_dir_all(target).unwrap_or_else(|err| panic!("create {}: {err}", target.display()));
    let entries = fs::read_dir(source).unwrap_or_else(|err| panic!("read {}: {err}", source.display()));
    for entry in entries {
        let entry = entry.expect("directory entry");
        let from = entry.path();
        let to = target.join(entry.file_name());
        if from.is_dir() {
            copy_dir(&from, &to);
        } else {
            fs::copy(&from, &to).unwrap_or_else(|err| panic!("copy {} -> {}: {err}", from.display(), to.display()));
        }
    }
}

struct TempFixture(PathBuf);

impl Drop for TempFixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn generated_std_docs_are_current_with_the_std_doc_comments() {
    let root = repo_root();
    let output = run_check(&root.join("tools/gen_std_docs.py"), &root);
    let (stdout, stderr) = text(&output);
    assert!(
        output.status.success(),
        "Üreteci çalıştır: python tools/gen_std_docs.py (docs/std/*.md `crates/uw_core/std/*.uw` doc yorumlarıyla eşleşmiyor)\n{stdout}\n{stderr}"
    );
    assert!(!stderr.contains("Üreteci çalıştır"), "fresh check must not print stale advice:\n{stderr}");
    assert!(stdout.contains("güncel:"), "fresh check reports the checked pages:\n{stdout}");
    assert!(
        root.join("docs/std/README.md").is_file(),
        "docs/std/README.md is the generated index"
    );
}

#[test]
fn stale_std_docs_fixture_exits_one_without_writing() {
    let root = repo_root();
    let temp = TempFixture(std::env::temp_dir().join(format!("uw_std_docs_fixture_{}", std::process::id())));
    if temp.0.exists() {
        fs::remove_dir_all(&temp.0).expect("remove old fixture");
    }
    fs::create_dir_all(&temp.0).expect("create fixture root");
    copy_dir(&root.join("tools"), &temp.0.join("tools"));
    copy_dir(&root.join("crates/uw_core/std"), &temp.0.join("crates/uw_core/std"));
    copy_dir(&root.join("docs/std"), &temp.0.join("docs/std"));
    let script = temp.0.join("tools/gen_std_docs.py");

    // The untouched copy is fresh: the fixture itself is valid.
    let fresh = run_check(&script, &temp.0);
    let (fresh_out, fresh_err) = text(&fresh);
    assert!(
        fresh.status.success(),
        "fresh fixture check should pass\n{fresh_out}\n{fresh_err}"
    );

    // Change one source doc comment: the generated page for that module is now stale.
    let source = temp.0.join("crates/uw_core/std/math.uw");
    let original = fs::read_to_string(&source).expect("read fixture math.uw");
    let changed = original.replacen(
        "// The smaller of two numbers.",
        "// The smaller of two numbers (changed in a fixture).",
        1,
    );
    assert_ne!(changed, original, "fixture source carries the edited doc comment");
    fs::write(&source, changed).expect("write changed fixture math.uw");
    let page = temp.0.join("docs/std/math.md");
    let page_before = fs::read(&page).expect("read fixture math.md");

    let stale = run_check(&script, &temp.0);
    let (stdout, stderr) = text(&stale);
    assert_eq!(stale.status.code(), Some(1), "stale check exits 1\n{stdout}\n{stderr}");
    assert!(
        stderr.contains("bayat: docs/std/math.md"),
        "stale page is named on stderr:\n{stderr}"
    );
    assert!(
        stderr.contains("Üreteci çalıştır: python tools/gen_std_docs.py"),
        "stale check prints the regenerate hint:\n{stderr}"
    );
    let page_after = fs::read(&page).expect("read fixture math.md after check");
    assert_eq!(page_before, page_after, "--check must not write the stale page");
}
