//! Auto-discovers `std/*.uw` standard library modules at compile time (ROADMAP K-K1 / K6).
//!
//! Adding a new `.uw` file under `crates/uw_core/std/` automatically exposes it via
//! `uw_core::lower::std_sources()` and `import std.<stem>` without touching any Rust list.

use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let std_dir = manifest_dir.join("std");
    println!("cargo:rerun-if-changed={}", std_dir.display());

    let mut entries: Vec<(String, PathBuf)> = Vec::new();
    for entry in fs::read_dir(&std_dir).expect("read crates/uw_core/std") {
        let entry = entry.expect("dir entry in std/");
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("uw") {
            continue;
        }
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .expect("UTF-8 stem in std/")
            .to_owned();
        println!("cargo:rerun-if-changed={}", path.display());
        entries.push((stem, path));
    }
    // Deterministic order across filesystems and OSes. Existing built-in modules keep their
    // historical lowering order so temp-local numbering (`:_uwN`) stays byte-identical across
    // upgrades; any newly added `std/*.uw` file is auto-discovered alphabetically after them.
    const LEGACY_ORDER: &[&str] = &["math", "ui", "list", "text", "time"];
    entries.sort_by(|a, b| {
        let rank = |s: &str| LEGACY_ORDER.iter().position(|k| *k == s).unwrap_or(LEGACY_ORDER.len());
        rank(&a.0).cmp(&rank(&b.0)).then_with(|| a.0.cmp(&b.0))
    });

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let mut code = String::from("const STD: &[(&str, &str)] = &[\n");
    for (stem, path) in &entries {
        let canon = path.to_string_lossy().replace('\\', "/");
        code.push_str(&format!("    ({stem:?}, include_str!({canon:?})),\n"));
    }
    code.push_str("];\n");
    fs::write(out_dir.join("std_modules.rs"), code).expect("write std_modules.rs");
}
