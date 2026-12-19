//! Shared helpers for uw_tweak integration tests: deterministic temp projects and locks.
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use uw_core::native_lock::NativeLock;

static DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

pub const LOCK_TEXT: &str = "\
[scripts]
game_get_party_companion_limit = \"992ebb05012e36fc9390629a9b1ebbc2156b39df\"
game_get_troop_wage = \"47cf11dd8a71740aa2d8c6139178a2352bae9ea1\"
party_get_ideal_size = \"6a6a3458caf60291dbb5d95eae76dd03821d6e79\"
";

pub fn pinned_lock() -> NativeLock {
    NativeLock::parse(LOCK_TEXT).expect("test native.lock parses")
}

pub fn state(pairs: &[(&str, i64)]) -> BTreeMap<String, i64> {
    pairs.iter().map(|(id, value)| ((*id).to_owned(), *value)).collect()
}

/// Creates a fresh empty project folder under the OS temp directory.
pub fn temp_project(label: &str) -> PathBuf {
    let n = DIR_COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir()
        .join("uw_tweak_tests")
        .join(format!("{}_{}_{}", std::process::id(), n, label));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp project");
    dir
}

pub fn cleanup(dir: &Path) {
    let _ = fs::remove_dir_all(dir);
}

/// Walks up from the crate folder to the repository root.
pub fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .canonicalize()
        .expect("repo root")
}

pub fn norm(text: &str) -> String {
    text.replace("\r\n", "\n")
}
