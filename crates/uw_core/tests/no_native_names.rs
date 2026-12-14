//! A0.9 constitutional guard ("Rust'ta Native adı = 0", ROADMAP A0.9):
//! non-test Rust compiler sources in `crates/uw_core/src/` and `crates/uw_cli/src/core_build.rs`
//! must not hardcode Native Warband record IDs or multiplayer template prefixes (all engine
//! names come from `kit-meta/` or the atlas).

use std::fs;
use std::path::{Path, PathBuf};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

/// Representative Native-specific record IDs & prefixes that must live only in `kit-meta/` or tests.
const FORBIDDEN_NATIVE_LITERALS: &[&str] = &[
    "\"trp_player\"",
    "\"p_main_party\"",
    "\"p_town_6\"",
    "\"multiplayer_\"",
    "\"mnu_start_game_0\"",
    "\"mnu_start_phase_2\"",
    "\"fac_kingdom_1\"",
    "\"scn_town_6_center\"",
    "\"itm_tutorial_spear\"",
];

fn collect_rs(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_rs(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn non_test_compiler_rust_contains_zero_hardcoded_native_ids() {
    let root = Path::new(ROOT);
    let mut files = Vec::new();
    collect_rs(&root.join("crates/uw_core/src"), &mut files);
    files.push(root.join("crates/uw_cli/src/core_build.rs"));
    files.sort();

    let mut violations = Vec::new();
    for path in files {
        let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        // Ignore unit test modules at the bottom of source files.
        let prod_code = text.split("#[cfg(test)]").next().unwrap_or(&text);
        for (idx, raw_line) in prod_code.lines().enumerate() {
            let code_only = raw_line.split("//").next().unwrap_or(raw_line);
            for &needle in FORBIDDEN_NATIVE_LITERALS {
                if code_only.contains(needle) {
                    violations.push(format!("{}:{}: hardcoded Native literal {needle}", path.display(), idx + 1));
                }
            }
        }
    }
    assert!(
        violations.is_empty(),
        "Hardcoded Native identifiers found in compiler Rust code (move them to kit-meta/):\n{}",
        violations.join("\n")
    );
}
