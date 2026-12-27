//! Data safety of `uw rename module` and of `uw rename`'s write phase (ROADMAP Wave 1B item 7): an
//! existing file is never replaced, a failed run leaves the old files exactly as they were, and two
//! runs of one project never write at the same time. Data loss is the worst error (AGENTS.md rule 1),
//! so each test drives the real `uw` binary and then compares the bytes on disk.
//!
//! The lock is an operating-system file lock on `.uw-rename.lock`: the system drops it when its owner
//! ends, even by a crash, so a lock file left behind on disk is never evidence of a live owner, and
//! this code never deletes one (see `rename.rs` `ProjectLock`).

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

/// The small kit atlas the crate's other tests use (`uw check` and `uw rename` need one).
const ATLAS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../uw_core/tests/fixtures/atlas_kit.json");

/// A fresh scratch folder for one test (outside the repository, never reused).
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("uw-rename-safety-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch folder");
    dir
}

/// Runs `uw` with no stdin. Returns success and both streams.
fn uw(args: &[&str]) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_uw"))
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

/// A core project (`main.uw` + `features/`) already built once, so `slots.lock` holds `[modules]` and
/// `features/x.uw` is the file `uw rename module` moves. `x.uw` uses a list, so `slots.lock` also keeps
/// `uwlist_x_â€¦`, the name the `_` boundary test needs. The rename lock file is made up front too, so a
/// test that compares the whole tree byte for byte also covers it (an attempt must not touch it).
fn built_project(name: &str) -> PathBuf {
    let dir = scratch(name);
    std::fs::create_dir_all(dir.join("features")).expect("features");
    std::fs::write(dir.join("main.uw"), "import x\nconst n = 3\n").expect("main");
    std::fs::write(
        dir.join("features").join("x.uw"),
        "var items: list[4]\nfn tick() {\n    items[0] = 1\n}\n",
    )
    .expect("x");
    // A lock with `[modules]`, as a finished build writes it: x.uw built under its file name `x`.
    std::fs::write(
        dir.join("slots.lock"),
        "[modules]\n\"features/x.uw\" = \"x\"\n\n[troop]\nuwlist_x_items = 90\n",
    )
    .expect("lock");
    // The rename lock as an earlier run left it: present, empty, and never deleted (see `rename.rs`).
    std::fs::write(dir.join(".uw-rename.lock"), "").expect("rename lock");
    dir
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// Every file under `dir` with its bytes, so a test can prove nothing changed at all. The rename lock
/// file is left out: Windows locks are mandatory, so it cannot even be read while a holder exists, and
/// its presence is checked on its own where that matters.
fn tree(dir: &Path) -> Vec<(String, Vec<u8>)> {
    fn walk(dir: &Path, root: &Path, out: &mut Vec<(String, Vec<u8>)>) {
        let mut entries: Vec<PathBuf> = std::fs::read_dir(dir).expect("readable").flatten().map(|e| e.path()).collect();
        entries.sort();
        for path in entries {
            let shown = path.strip_prefix(root).unwrap_or(&path).to_string_lossy().replace('\\', "/");
            if path.is_dir() {
                walk(&path, root, out);
            } else if shown != ".uw-rename.lock" {
                out.push((shown, std::fs::read(&path).expect("bytes")));
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out
}

#[test]
fn rename_module_never_replaces_a_file_already_at_the_new_name() {
    let dir = built_project("no-overwrite");
    let old = dir.join("features").join("x.uw");
    let new = dir.join("features").join("y.uw");
    // Someone else's file is already at the destination when the rename runs.
    std::fs::write(&new, "somebody else's work\n").expect("other file");
    let before = tree(&dir);
    let (ok, text) = uw(&["rename", "module", "features/x.uw", "features/y.uw", dir.to_str().unwrap()]);
    assert!(!ok, "the rename must refuse: {text}");
    assert!(text.contains("both"), "{text}");
    assert_eq!(read(&new), "somebody else's work\n", "the file at the new name is untouched");
    assert!(old.is_file(), "the old file stays where it was");
    assert_eq!(tree(&dir), before, "not one byte of the project changes");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_failed_rename_leaves_the_old_files_and_the_lock_exactly_as_they_were() {
    let dir = built_project("failed-lock");
    let lock = dir.join("slots.lock");
    let lock_text = read(&lock);
    let old = dir.join("features").join("x.uw");
    let old_bytes = std::fs::read(&old).expect("x");
    // The temporary lock name is taken, so the build's own one-step write cannot start: the run must
    // stop before the file moves and put everything back.
    std::fs::write(dir.join("slots.lock.new"), "made by somebody else\n").expect("temp lock");
    let before = tree(&dir);
    let (ok, text) = uw(&["rename", "module", "features/x.uw", "features/b/x.uw", dir.to_str().unwrap()]);
    assert!(!ok, "the rename must fail: {text}");
    assert!(text.contains("nothing was changed"), "{text}");
    assert!(old.is_file() && !dir.join("features").join("b").join("x.uw").exists(), "nothing moved");
    assert_eq!(std::fs::read(&old).ok().as_deref(), Some(old_bytes.as_slice()));
    assert_eq!(read(&lock), lock_text, "slots.lock is byte-identical");
    assert_eq!(tree(&dir), before, "the project is byte-identical, temporary files included");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
#[cfg(windows)]
fn rename_module_failure_after_the_move_puts_the_file_back() {
    // The move succeeds, then the lock's own write fails (`slots.lock` is read-only, which Windows
    // will not replace; on POSIX `rename(2)` over a read-only file succeeds whenever the parent
    // directory is writable). The moved file must go back to its old name and the lock must stay
    // as it was.
    let dir = built_project("rollback");
    let lock = dir.join("slots.lock");
    let lock_text = read(&lock);
    let mut permissions = std::fs::metadata(&lock).expect("lock").permissions();
    permissions.set_readonly(true);
    std::fs::set_permissions(&lock, permissions).expect("read-only lock");
    let (ok, text) = uw(&["rename", "module", "features/x.uw", "features/b/x.uw", dir.to_str().unwrap()]);
    // put the marker back so the folder can be removed
    let mut permissions = std::fs::metadata(&lock).expect("lock").permissions();
    permissions.set_readonly(false);
    std::fs::set_permissions(&lock, permissions).expect("writable lock");
    assert!(!ok, "the rename must fail at the lock write: {text}");
    assert!(text.contains("was put back"), "{text}");
    assert!(dir.join("features").join("x.uw").is_file(), "the file is back at its old name");
    assert!(!dir.join("features").join("b").join("x.uw").exists(), "no copy is left behind");
    assert_eq!(read(&lock), lock_text, "slots.lock is unchanged");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A live owner of the project's rename lock: this test process itself opens `.uw-rename.lock` and takes
/// the operating system's file lock on it, exactly as `uw rename module` does while it runs. A child `uw`
/// is a separate process, so it sees the lock as another live run's.
struct HeldLock {
    /// Held only until this value is dropped.
    file: std::fs::File,
}

impl HeldLock {
    fn take(dir: &Path) -> HeldLock {
        let path = dir.join(".uw-rename.lock");
        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .open(&path)
            .expect("lock file");
        // Held for the whole test: no other run may take it, and Windows refuses plain reads too.
        #[allow(clippy::incompatible_msrv)]
        file.try_lock().expect("nobody else holds it");
        HeldLock { file }
    }
}

/// Closing the file is not enough: a child another test starts at this moment has a copy of the handle until it runs its
/// program, and the lock would live as long as that.
impl Drop for HeldLock {
    fn drop(&mut self) {
        #[allow(clippy::incompatible_msrv)]
        let _ = self.file.unlock();
    }
}

#[test]
fn a_second_rename_cannot_run_while_the_lock_is_held() {
    let dir = built_project("two-processes");
    let holder = HeldLock::take(&dir);
    // Another process holds the lock; a run must be refused and write nothing. (The tree cannot be
    // compared while the lock is held: Windows locks are mandatory, so even reading the lock file is
    // refused. That the files never moved is checked after the holder lets go.)
    let (ok, text) = uw(&["rename", "module", "features/x.uw", "features/y.uw", dir.to_str().unwrap()]);
    assert!(!ok, "the second run must not go on: {text}");
    assert!(text.contains("another `uw` run is running"), "{text}");
    // The lock is released by the owner ending, never by deleting the file.
    drop(holder);
    assert!(dir.join("features").join("x.uw").is_file(), "the refused run did not move the file");
    assert!(!dir.join("features").join("y.uw").exists());
    let (ok, text) = uw(&["rename", "module", "features/x.uw", "features/y.uw", dir.to_str().unwrap()]);
    assert!(ok, "the next run goes on once the owner let go: {text}");
    assert!(dir.join("features").join("y.uw").is_file());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_process_that_dies_without_unlocking_frees_the_lock() {
    // The worst case for a lock: its owner crashes and never runs its cleanup. The system must drop the
    // lock, so a crash never leaves the project locked forever (and nothing has to delete any file).
    let dir = built_project("crashed-owner");
    // This same test binary, run again as a child, parks while holding the project lock.
    let mut child = Command::new(std::env::current_exe().expect("test binary path"))
        .args(["--exact", "--ignored", "holder_parks_with_the_lock", "--nocapture"])
        .env("UW_LOCK_HOLD_DIR", &dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the holder starts");
    // Wait until it says it holds the lock.
    use std::io::BufRead;
    let mut reader = std::io::BufReader::new(child.stdout.take().expect("piped"));
    let mut said = false;
    let mut line = String::new();
    while reader.read_line(&mut line).is_ok_and(|n| n > 0) {
        if line.contains("HOLDING") {
            said = true;
            break;
        }
        line.clear();
    }
    assert!(said, "the holder never took the lock");
    let (ok, text) = uw(&["rename", "module", "features/x.uw", "features/y.uw", dir.to_str().unwrap()]);
    assert!(!ok && text.contains("another `uw` run is running"), "refused while it is held: {text}");
    child.kill().expect("the holder is killed");
    let _ = child.wait();
    let (ok, text) = uw(&["rename", "module", "features/x.uw", "features/y.uw", dir.to_str().unwrap()]);
    assert!(ok, "a killed owner's lock is gone at once: {text}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The child half of [`a_process_that_dies_without_unlocking_frees_the_lock`]: holds the project lock,
/// says so, and parks until it is killed. Ignored by a normal run (it only works with the env var the
/// parent sets), so a plain `cargo test` never waits for it.
#[test]
#[ignore = "child half of a_process_that_dies_without_unlocking_frees_the_lock"]
fn holder_parks_with_the_lock() {
    let Some(dir) = std::env::var_os("UW_LOCK_HOLD_DIR").map(PathBuf::from) else {
        return;
    };
    let holder = HeldLock::take(&dir);
    println!("HOLDING");
    std::io::stdout().flush().expect("flush");
    std::thread::sleep(Duration::from_secs(120));
    drop(holder);
}

#[test]
fn a_lock_file_left_by_a_finished_run_never_blocks_the_next_one() {
    let dir = built_project("stale-file");
    // A lock file with no live owner (and one whose text says nothing useful) is not evidence of a run:
    // the lock is the system's, not the file's. It must not be deleted by anyone; it is just reused.
    std::fs::write(dir.join(".uw-rename.lock"), "pid 999999, written yesterday\n").expect("stale lock");
    let (ok, text) = uw(&["rename", "module", "features/x.uw", "features/y.uw", dir.to_str().unwrap()]);
    assert!(ok, "a lock file nobody holds is no obstacle: {text}");
    assert!(dir.join("features").join("y.uw").is_file());
    assert_eq!(read(&dir.join(".uw-rename.lock")), "pid 999999, written yesterday\n", "the file is never deleted or rewritten");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn rename_module_refuses_a_file_outside_the_project() {
    // The safety net for every write: a path outside the project folder is refused, never written. A
    // `..` in the file name is caught by the name check before any path is built.
    let dir = built_project("outside");
    let before = tree(&dir);
    for bad in ["features/../x.uw", "../x.uw", "features//x.uw"] {
        let (ok, text) = uw(&["rename", "module", "features/x.uw", bad, dir.to_str().unwrap()]);
        assert!(!ok, "{bad} must be refused: {text}");
        assert_eq!(tree(&dir), before, "{bad} changed nothing");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_with_an_underscore_name_keeps_its_own_kept_names() {
    // `features/a_b.uw` and `features/a.uw` side by side, with a lock from before `[modules]`:
    // `uwlist_a_b_items` belongs to `a_b`'s list `items`, never to `a`'s list `b_items`.
    let dir = scratch("underscore");
    std::fs::create_dir_all(dir.join("features")).expect("features");
    std::fs::write(dir.join("main.uw"), "import a\nimport a_b\n").expect("main");
    let list = "var items: list[4]\n";
    std::fs::write(dir.join("features").join("a.uw"), format!("{list}fn fa() {{\n    items[0] = 1\n}}\n"))
        .expect("a");
    std::fs::write(dir.join("features").join("a_b.uw"), format!("{list}fn fb() {{\n    items[0] = 2\n}}\n"))
        .expect("a_b");
    std::fs::write(
        dir.join("slots.lock"),
        "[troop]\nuwlist_a_items = 90\nuwlist_a_b_items = 94\n\n[list_end_troop]\nuwlist_a_items = 94\nuwlist_a_b_items = 98\n",
    )
    .expect("lock");
    // Both files exist and each list keeps its own slots: nothing is missing, so nothing is asked.
    let (ok, text) = uw(&["check", dir.to_str().unwrap(), "--atlas", ATLAS]);
    assert!(ok, "each list is its own file's: {text}");
    assert!(!text.contains("uw rename module"), "no false rename hint: {text}");
    // The rename settles every file under its own part: `a_b` keeps `a_b`, never `a`.
    let (ok, text) = uw(&["rename", "module", "features/a.uw", "features/c/a.uw", dir.to_str().unwrap()]);
    assert!(ok, "{text}");
    let lock = read(&dir.join("slots.lock"));
    assert!(lock.contains("\"features/c/a.uw\" = \"a\""), "{lock}");
    assert!(lock.contains("\"features/a_b.uw\" = \"a_b\""), "a_b keeps its own part, not `a`'s: {lock}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_missing_underscore_file_is_not_hidden_by_a_shorter_name() {
    // The bug the `_` boundary was about: `features/a_b.uw` built before, then renamed by hand to
    // `features/a.uw`. `uwlist_a_b_items` fits `a` too (a list named `b_items`), so the old rule read
    // the lock as complete and the hand rename (saved names lost) went unsaid. Now `a_b` is a part the
    // last build answers for, so it is reported instead.
    let root = scratch("underscore-missing");
    let dir = root.join("mod");
    std::fs::create_dir_all(dir.join("features")).expect("features");
    std::fs::write(dir.join("main.uw"), "import a\n").expect("main");
    std::fs::write(dir.join("features").join("a.uw"), "var items: list[4]\nfn fa() {\n    items[0] = 1\n}\n")
        .expect("a");
    std::fs::write(dir.join("slots.lock"), "[troop]\nuwlist_a_b_items = 90\n").expect("lock");
    // The last build was made from `features/a_b.uw` (its source map): that file is gone.
    let home = root.join("uw-home");
    std::fs::create_dir_all(home.join("build").join("mod")).expect("source map folder");
    std::fs::write(
        home.join("build").join("mod").join("sourcemap.json"),
        r#"{ "scripts": [ {"file": "features/a_b.uw"}, {"file": "main.uw"} ] }"#,
    )
    .expect("source map");
    let out = Command::new(env!("CARGO_BIN_EXE_uw"))
        .args(["check", dir.to_str().unwrap(), "--atlas", ATLAS])
        .env("UW_HOME", &home)
        .stdin(Stdio::null())
        .output()
        .expect("uw check runs");
    let text = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(!out.status.success(), "the hand rename must stop the build: {text}");
    assert!(text.contains("features/a_b.uw") && text.contains("uw rename module features/a_b.uw features/a.uw"), "{text}");
    let _ = std::fs::remove_dir_all(&root);
}
