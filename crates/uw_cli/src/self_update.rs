//! The `uw` on PATH keeps itself current with the checkout it was built from.
//!
//! An installed `uw` (`cargo install --path crates/uw_cli`) silently went stale whenever the compiler changed: the
//! game then got a build from the old compiler and new language features "did nothing". So on every start an
//! installed `uw` compares the newest file that goes into it (Rust sources, manifests, `kit-meta/`) with its own
//! build; when the source is newer it reinstalls itself with cargo and runs the same command with the new binary.
//!
//! - Only a copy outside `target/` checks (cargo's own builds are always current).
//! - Windows cannot overwrite a running exe but can rename it: the running one becomes `uw.old.exe`, removed on the
//!   next start.
//! - A stamp next to the exe records the newest source time it was built from, so a source change that does not
//!   rebuild anything (a comment in a data file cargo does not track) cannot cause an update on every start.
//! - `UW_NO_SELF_UPDATE=1` turns it off; a failed build keeps the old `uw` working and says so.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The workspace this binary was built from (the checkout `cargo install --path` pointed at).
const WORKSPACE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

/// Returns `Some(exit code)` when the command already ran with a freshly installed `uw`; `None` to go on here.
pub fn ensure_current(args: &[String]) -> Option<ExitCode> {
    if std::env::var_os("UW_NO_SELF_UPDATE").is_some() {
        return None;
    }
    let exe = std::env::current_exe().ok()?;
    let _ = std::fs::remove_file(old_path(&exe));
    if exe.components().any(|part| part.as_os_str() == "target") {
        return None;
    }
    if exe.parent().is_some_and(|dir| dir.join("python27").is_dir()) {
        return None; // standalone release package: never try to run cargo install
    }
    let root = PathBuf::from(WORKSPACE);
    if !root.join("Cargo.toml").is_file() || !root.join("crates").join("uw_cli").is_dir() {
        return None; // installed from elsewhere, or the checkout moved: nothing to compare with
    }
    let newest = newest_source(&root)?;
    if newest <= built_from(&exe) {
        return None;
    }
    if newest <= failed_from(&exe) {
        eprintln!(
            "uw: skipping self-update (the last build for this source failed; edit the source to retry, \
             or set UW_NO_SELF_UPDATE=1 to silence this message)."
        );
        return None;
    }
    eprintln!("uw: the compiler source is newer than this uw; updating itself (cargo install, may take a minute)...");
    // Build into a staging folder first, so the uw on PATH is never missing: only a finished new binary replaces
    // it, and if the swap fails the old one is put back.
    let staging = root.join("target").join("uw-self-update");
    let status = Command::new("cargo")
        .arg("install")
        .arg("--path")
        .arg(root.join("crates").join("uw_cli"))
        .arg("--root")
        .arg(&staging)
        .args(["--locked", "--quiet", "--force"])
        .status();
    let fresh = staging.join("bin").join(exe.file_name().unwrap_or_default());
    let built = matches!(&status, Ok(code) if code.success()) && fresh.is_file();
    if !built || !swap_in(&exe, &fresh) {
        write_failed_stamp(&exe, newest);
        eprintln!(
            "uw: the update failed (see the messages above); running this older uw instead. \
             Future starts will skip rebuilding until the source changes again (or set UW_NO_SELF_UPDATE=1)."
        );
        return None;
    }
    let _ = std::fs::remove_file(failed_stamp_path(&exe));
    write_stamp(&exe, newest);
    eprintln!("uw: updated; running the new uw");
    let status = Command::new(&exe).args(args).env("UW_NO_SELF_UPDATE", "1").status();
    Some(match status {
        Ok(code) => ExitCode::from(code.code().unwrap_or(1).clamp(0, 255) as u8),
        Err(err) => {
            eprintln!("uw: could not start the new uw: {err}");
            ExitCode::FAILURE
        }
    })
}

/// Puts `fresh` where `exe` is: the running exe moves aside (Windows allows renaming a running exe, not
/// overwriting it), the new one is copied in, and on any failure the old one goes back. True when the new one is
/// in place.
fn swap_in(exe: &Path, fresh: &Path) -> bool {
    let old = old_path(exe);
    let _ = std::fs::remove_file(&old);
    if std::fs::rename(exe, &old).is_err() {
        return false;
    }
    if std::fs::copy(fresh, exe).is_ok() && exe.is_file() {
        return true;
    }
    let _ = std::fs::remove_file(exe);
    let _ = std::fs::rename(&old, exe);
    false
}

fn old_path(exe: &Path) -> PathBuf {
    exe.with_file_name("uw.old.exe")
}

fn stamp_path(exe: &Path) -> PathBuf {
    exe.with_file_name("uw.source-stamp")
}

fn failed_stamp_path(exe: &Path) -> PathBuf {
    exe.with_file_name("uw.failed-stamp")
}

fn read_stamp(path: &Path) -> SystemTime {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| text.trim().parse::<u64>().ok())
        .map(|millis| UNIX_EPOCH + Duration::from_millis(millis))
        .unwrap_or(UNIX_EPOCH)
}

/// The source time this exe stands for: its own build time, or the stamp written by the last update if later.
fn built_from(exe: &Path) -> SystemTime {
    let built = std::fs::metadata(exe).and_then(|meta| meta.modified()).unwrap_or(UNIX_EPOCH);
    built.max(read_stamp(&stamp_path(exe)))
}

/// The newest source time for which a self-update attempt already failed.
fn failed_from(exe: &Path) -> SystemTime {
    read_stamp(&failed_stamp_path(exe))
}

fn write_stamp_file(path: &Path, newest: SystemTime) {
    if let Ok(since) = newest.duration_since(UNIX_EPOCH) {
        let _ = std::fs::write(path, since.as_millis().to_string());
    }
}

fn write_stamp(exe: &Path, newest: SystemTime) {
    write_stamp_file(&stamp_path(exe), newest);
}

fn write_failed_stamp(exe: &Path, newest: SystemTime) {
    write_stamp_file(&failed_stamp_path(exe), newest);
}

/// The newest modification time among the files that go into `uw`: `Cargo.toml`/`Cargo.lock`, every `.rs`, `.uw` (the
/// standard library) and `Cargo.toml` under `crates/`, and everything under `kit-meta/` (compiled in with `include_str!`).
pub fn newest_source(root: &Path) -> Option<SystemTime> {
    let mut newest = None;
    for file in ["Cargo.toml", "Cargo.lock"] {
        bump(&mut newest, &root.join(file));
    }
    walk(&root.join("crates"), &mut newest, &|path| {
        path.extension().is_some_and(|ext| ext == "rs" || ext == "uw") || path.file_name().is_some_and(|name| name == "Cargo.toml")
    });
    walk(&root.join("kit-meta"), &mut newest, &|_| true);
    newest
}

fn walk(dir: &Path, newest: &mut Option<SystemTime>, keep: &dyn Fn(&Path) -> bool) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path.file_name().is_some_and(|name| name == "target" || name == "tests") {
                continue; // build output; tests do not go into the binary
            }
            walk(&path, newest, keep);
        } else if keep(&path) {
            bump(newest, &path);
        }
    }
}

fn bump(newest: &mut Option<SystemTime>, path: &Path) {
    if let Ok(time) = std::fs::metadata(path).and_then(|meta| meta.modified()) {
        if newest.is_none_or(|current| time > current) {
            *newest = Some(time);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newest_source_sees_rust_and_kit_meta_but_not_docs_or_tests() {
        let root = std::env::temp_dir().join(format!("uw_self_update_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for dir in ["crates/a/src", "crates/a/tests", "kit-meta/easy"] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
        }
        let old = UNIX_EPOCH + Duration::from_secs(1_000_000);
        let new = UNIX_EPOCH + Duration::from_secs(2_000_000);
        let newer = UNIX_EPOCH + Duration::from_secs(3_000_000);
        let set = |path: &str, time: SystemTime| {
            let path = root.join(path);
            std::fs::write(&path, "x").unwrap();
            std::fs::File::options().write(true).open(&path).unwrap().set_modified(time).unwrap();
        };
        set("Cargo.toml", old);
        set("crates/a/src/lib.rs", new);
        set("crates/a/README.md", newer); // not part of the binary
        set("crates/a/tests/t.rs", newer); // tests are not part of the binary
        assert_eq!(newest_source(&root), Some(new));
        set("kit-meta/easy/ops.json", newer); // compiled in with include_str!
        assert_eq!(newest_source(&root), Some(newer));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn failed_stamp_skips_same_source_until_source_changes() {
        let dir = std::env::temp_dir().join(format!("uw_self_update_fail_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("uw.exe");
        std::fs::write(&exe, "bin").unwrap();
        let broken = UNIX_EPOCH + Duration::from_secs(2_000_000);
        let fixed = UNIX_EPOCH + Duration::from_secs(3_000_000);
        assert!(broken > failed_from(&exe));
        write_failed_stamp(&exe, broken);
        assert!(broken <= failed_from(&exe), "same source timestamp is skipped");
        assert!(fixed > failed_from(&exe), "a newer source edit triggers a retry");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
