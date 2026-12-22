//! G2.3: Every `uw` example under the Persistent lists (`3.1b`) and Classes (`3.1c`) headings in
//! `docs/guide-classic.md` and `docs/kilavuz/UW_KILAVUZU.md` must parse and lower cleanly against the kit atlas.

use uw_atlas::Atlas;
use uw_core::lower::{lower, CoreData};

fn extract_section_uw_blocks(markdown: &str, heading_prefix: &str) -> Vec<String> {
    let mut in_section = false;
    let mut in_fence = false;
    let mut current = String::new();
    let mut blocks = Vec::new();
    for line in markdown.lines() {
        if line.starts_with("### ") {
            if line.starts_with(heading_prefix) {
                in_section = true;
            } else if in_section {
                break;
            }
            continue;
        }
        if !in_section {
            continue;
        }
        if !in_fence && line.trim() == "```uw" {
            in_fence = true;
            current.clear();
        } else if in_fence && line.trim() == "```" {
            in_fence = false;
            blocks.push(std::mem::take(&mut current));
        } else if in_fence {
            current.push_str(line);
            current.push('\n');
        }
    }
    blocks
}

#[test]
fn class_and_persistent_list_guide_examples_compile() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let atlas = Atlas::from_path(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/atlas_kit.json"))
        .expect("atlas_kit fixture");
    let data = CoreData::builtin().expect("builtin CoreData");

    let cases = [
        ("docs/guide-classic.md", "### 3.1b "),
        ("docs/guide-classic.md", "### 3.1c "),
        ("docs/kilavuz/UW_KILAVUZU.md", "### 3.1b."),
        ("docs/kilavuz/UW_KILAVUZU.md", "### 3.1c."),
    ];
    for (rel, heading) in cases {
        let md = std::fs::read_to_string(root.join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"));
        let blocks = extract_section_uw_blocks(&md, heading);
        assert!(!blocks.is_empty(), "{rel} heading `{heading}` must have at least one ```uw example");
        for (i, src) in blocks.iter().enumerate() {
            let file = uw_core::parse("guide", "features/guide.uw", src)
                .unwrap_or_else(|e| panic!("{rel} ({heading} block {i}) parse failed:\n{e:?}\n---\n{src}"));
            lower(&[file], &atlas, &data)
                .unwrap_or_else(|e| panic!("{rel} ({heading} block {i}) lower failed:\n{e:?}\n---\n{src}"));
        }
    }
}

/// Every `uw` example of the README compiles as it stands: it is the first code a visitor copies.
#[test]
fn readme_examples_compile() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let atlas = Atlas::from_path(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/atlas_kit.json")).expect("atlas_kit fixture");
    let data = CoreData::builtin().expect("builtin CoreData");
    let readme = std::fs::read_to_string(root.join("README.md")).expect("README.md").replace("\r\n", "\n");
    let blocks: Vec<&str> = readme.split("```uw\n").skip(1).filter_map(|rest| rest.split("\n```").next()).collect();
    assert!(blocks.len() >= 3, "the README shows the language: {} examples", blocks.len());
    for src in blocks {
        let file = uw_core::parse("readme", "features/readme.uw", src).unwrap_or_else(|e| panic!("parse: {e:?}\n---\n{src}"));
        lower(&[file], &atlas, &data).unwrap_or_else(|e| panic!("lower: {e:?}\n---\n{src}"));
    }
}
