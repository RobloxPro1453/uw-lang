//! Contract tests for auto-discovered `crates/uw_core/std/*.uw` (ROADMAP K6 / K-K1).

mod common;

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use uw_core::lower::{lower, std_sources, CoreData};

#[test]
fn std_dir_matches_compiled_std_sources() {
    let std_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("std");
    let disk: BTreeSet<String> = fs::read_dir(&std_dir)
        .expect("read crates/uw_core/std")
        .filter_map(|e| {
            let p = e.ok()?.path();
            if p.extension()?.to_str()? == "uw" {
                Some(p.file_stem()?.to_str()?.to_owned())
            } else {
                None
            }
        })
        .collect();
    let embedded: BTreeSet<String> = std_sources().iter().map(|(k, _)| (*k).to_owned()).collect();
    assert_eq!(
        disk, embedded,
        "every std/*.uw file must be auto-discovered by build.rs without editing Rust"
    );
    assert!(embedded.contains("geo"), "std.geo must be discovered");
    assert!(embedded.contains("math"), "std.math must be discovered");
    assert!(embedded.contains("list"), "std.list must be discovered");
}

#[test]
fn every_std_module_parses_and_lowers_cleanly() {
    let data = CoreData::builtin().expect("builtin core data");
    let atlas = common::atlas();
    for (name, _) in std_sources() {
        let src = format!("import std.{name}\nfn _touch() {{ }}\n");
        let files = common::parse_files(&[("main", &src)]);
        lower(&files, &atlas, &data)
            .unwrap_or_else(|e| panic!("std.{name} failed to lower cleanly: {e:?}"));
    }
}
