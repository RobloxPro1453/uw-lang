//! End-to-end CLI tests for the free project layout (`.uw` files in any folder, imports from the
//! project root): `uw create`, `uw fix imports --write`, `uw check` from a deep subfolder,
//! `uw rename module` across free folders and the duplicate-import error's `as` suggestion.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The small kit atlas the crate's other CLI tests use (`uw check` needs one).
const ATLAS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../uw_core/tests/fixtures/atlas_kit.json");

/// A fresh scratch folder for one test (outside the repository, never reused).
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("uw-free-layout-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch folder");
    let dir = dir.canonicalize().expect("canonical scratch folder");
    // `uw check` prints plain paths, without Windows' `\\?\` long-path prefix.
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

/// Makes a scratch folder with a `uw create demo` project inside it.
fn create_demo(name: &str) -> (PathBuf, PathBuf) {
    let root = scratch(name);
    let (ok, text) = uw_in(&root, &["create", "demo"]);
    assert!(ok, "uw create demo failed: {text}");
    let project = root.join("demo");
    assert!(project.join("main.uw").is_file(), "main.uw created: {text}");
    (root, project)
}

#[test]
fn create_then_root_and_nested_files_pass_fix_imports_and_check() {
    let (root, project) = create_demo("fix-check");
    std::fs::create_dir_all(project.join("a/b/c")).expect("nested folders");
    std::fs::write(project.join("root_file.uw"), "var root_bonus = 1\n").expect("root file");
    std::fs::write(project.join("a/b/c/deep.uw"), "var deep_bonus = 2\n").expect("nested file");

    let (ok, text) = uw_in(&project, &["fix", "imports", "--write"]);
    assert!(ok, "uw fix imports --write failed: {text}");
    let main = std::fs::read_to_string(project.join("main.uw")).expect("main.uw");
    assert!(main.contains("import root_file"), "root file imported: {main}");
    assert!(main.contains("import a.b.c.deep"), "nested file imported: {main}");

    let (ok, text) = uw_in(&project, &["check", "--atlas", ATLAS]);
    assert!(ok, "uw check after fix imports failed: {text}");
    assert!(text.contains("ok: no errors"), "{text}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn check_from_a_deep_subfolder_finds_the_project_root() {
    let (root, project) = create_demo("subfolder");
    let deep = project.join("a/b/c");
    std::fs::create_dir_all(&deep).expect("nested folders");
    std::fs::write(deep.join("leaf.uw"), "var leaf_bonus = 3\n").expect("leaf file");
    let (ok, text) = uw_in(&project, &["fix", "imports", "--write"]);
    assert!(ok, "{text}");

    // No folder argument: the project root is found by walking up from a/b/c.
    let (ok, text) = uw_in(&deep, &["check", "--atlas", ATLAS]);
    assert!(ok, "uw check from a/b/c failed: {text}");
    assert!(text.contains("ok: no errors"), "{text}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn rename_module_moves_a_free_layout_file_and_keeps_its_module_name() {
    let (root, project) = create_demo("rename");
    std::fs::create_dir_all(project.join("a/b/c")).expect("old folders");
    std::fs::write(project.join("a/b/c/x.uw"), "var x_value = 1\nfn bump() {\n    x_value += 1\n}\n")
        .expect("x.uw");
    // A module table as a build writes it: the free-layout file's engine-name part is its path.
    std::fs::write(
        project.join("slots.lock"),
        "[modules]\n\"a/b/c/x.uw\" = \"a_b_c_x\"\n",
    )
    .expect("slots.lock");
    let (ok, text) = uw_in(&project, &["fix", "imports", "--write"]);
    assert!(ok, "{text}");
    let main_path = project.join("main.uw");
    let main = std::fs::read_to_string(&main_path).expect("main.uw");
    assert!(main.contains("import a.b.c.x"), "{main}");
    let (ok, text) = uw_in(&project, &["check", "--atlas", ATLAS]);
    assert!(ok, "before rename: {text}");

    let (ok, text) = uw_in(&project, &["rename", "module", "a/b/c/x.uw", "yeni/x.uw"]);
    assert!(ok, "uw rename module failed: {text}");
    assert!(project.join("yeni/x.uw").is_file(), "file moved to new path: {text}");
    assert!(!project.join("a/b/c/x.uw").exists(), "old file is gone: {text}");

    let lock = std::fs::read_to_string(project.join("slots.lock")).expect("slots.lock");
    assert!(lock.contains("\"yeni/x.uw\" = \"a_b_c_x\""), "new path keeps its module name:\n{lock}");
    assert!(!lock.contains("\"a/b/c/x.uw\""), "old path is gone from the lock:\n{lock}");

    // Point the import at the new place; then check passes with the moved file.
    let updated = main.replace("import a.b.c.x", "import yeni.x");
    std::fs::write(&main_path, updated).expect("main.uw updated");
    let (ok, text) = uw_in(&project, &["check", "--atlas", ATLAS]);
    assert!(ok, "after updating the import line: {text}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn two_same_named_files_imported_without_as_fail_with_an_as_suggestion() {
    let (root, project) = create_demo("same-name");
    std::fs::create_dir_all(project.join("a")).expect("a folder");
    std::fs::create_dir_all(project.join("b")).expect("b folder");
    std::fs::write(project.join("a/dup.uw"), "fn from_a() {\n}\n").expect("a/dup.uw");
    std::fs::write(project.join("b/dup.uw"), "fn from_b() {\n}\n").expect("b/dup.uw");
    std::fs::write(
        project.join("main.uw"),
        "import a.dup\nimport b.dup\n\non game.start {\n    display.message(\"dup loaded\")\n}\n",
    )
    .expect("main.uw");

    let (ok, text) = uw_in(&project, &["check", "--atlas", ATLAS]);
    assert!(!ok, "two same-named imports without `as` must fail:\n{text}");
    assert!(text.contains("already names another import"), "{text}");
    assert!(text.contains("as <another name>"), "the error must suggest `as`:\n{text}");
    let _ = std::fs::remove_dir_all(&root);
}
