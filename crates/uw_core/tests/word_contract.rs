//! A0.11 closed keyword contract (`kit-meta/core/words.toml`):
//! every keyword matched in `crates/uw_core/src/parse.rs` must be listed in `words.toml`,
//! and every listed word must actually be matched in `parse.rs`.

use std::collections::BTreeSet;
use std::fs;

use serde::Deserialize;

const WORDS_TOML: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../kit-meta/core/words.toml");
const PARSE_RS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/src/parse.rs");

#[derive(Deserialize)]
struct WordFile {
    word: Vec<WordEntry>,
}

#[derive(Deserialize)]
struct WordEntry {
    name: String,
    role: String,
    status: String,
}

/// Extracts string literals used as keyword checks in `parse.rs`:
/// - `self.at_word("...")`
/// - `word == "..."`
/// - match arms `"..."` / `"..." | "..."` inside `match word.as_str()` blocks.
fn parser_keywords(source: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    // Skip `#[cfg(test)]` if any exists at the bottom of parse.rs.
    let code = source.split("#[cfg(test)]").next().unwrap_or(source);
    let mut in_word_match = false;
    let mut match_depth: i32 = 0;
    // Arm patterns can span lines (`"menu"\n| "new"\n| ... =>` after rustfmt
    // rewraps a long arm list); accumulate pattern lines until the `=>`.
    let mut pattern_buf = String::new();

    for raw_line in code.lines() {
        let line = raw_line.split("//").next().unwrap_or(raw_line);

        // 1. `at_word("...")` and `word == "..."`
        for needle in ["at_word(\"", "word == \""] {
            let mut rest = line;
            while let Some(idx) = rest.find(needle) {
                rest = &rest[idx + needle.len()..];
                if let Some(end) = rest.find('"') {
                    found.insert(rest[..end].to_owned());
                    rest = &rest[end + 1..];
                }
            }
        }

        // 2. `match word.as_str() { "kw" ... => ... }`
        if line.contains("match word.as_str()") {
            in_word_match = true;
            match_depth = 0;
        }
        if in_word_match {
            if match_depth == 1 {
                let trimmed = line.trim();
                if trimmed.starts_with('"') || trimmed.starts_with('|') || !pattern_buf.is_empty() {
                    pattern_buf.push_str(line);
                    pattern_buf.push(' ');
                }
                if line.contains("=>") && !pattern_buf.is_empty() {
                    let head = pattern_buf.split("=>").next().unwrap_or("");
                    let pattern = head.split(" if ").next().unwrap_or(head);
                    let mut rest = pattern;
                    while let Some(idx) = rest.find('"') {
                        rest = &rest[idx + 1..];
                        if let Some(end) = rest.find('"') {
                            found.insert(rest[..end].to_owned());
                            rest = &rest[end + 1..];
                        }
                    }
                    pattern_buf.clear();
                }
            }
            for ch in line.chars() {
                if ch == '{' {
                    match_depth += 1;
                } else if ch == '}' {
                    match_depth -= 1;
                    if match_depth <= 0 {
                        in_word_match = false;
                        break;
                    }
                }
            }
        }
    }
    found
}

#[test]
fn parse_rs_matches_closed_word_contract_exactly() {
    let text = fs::read_to_string(WORDS_TOML).expect("read words.toml");
    let parsed: WordFile = toml::from_str(&text).expect("parse words.toml");
    let mut declared = BTreeSet::new();
    for entry in &parsed.word {
        assert!(!entry.role.trim().is_empty(), "{}: empty role", entry.name);
        assert!(
            matches!(entry.status.as_str(), "core" | "legacy_short"),
            "{}: invalid status {}",
            entry.name,
            entry.status
        );
        assert!(declared.insert(entry.name.clone()), "duplicate word in words.toml: {}", entry.name);
    }

    let source = fs::read_to_string(PARSE_RS).expect("read parse.rs");
    let actual = parser_keywords(&source);

    let extra_in_parser: Vec<_> = actual.difference(&declared).collect();
    let missing_in_parser: Vec<_> = declared.difference(&actual).collect();
    assert!(
        extra_in_parser.is_empty() && missing_in_parser.is_empty(),
        "parse.rs keyword set drifted from kit-meta/core/words.toml:\n  in parse.rs only: {extra_in_parser:?}\n  in words.toml only: {missing_in_parser:?}"
    );

    // Constitutional guard: gameplay mechanics are user `.uw` code, never parser keywords.
    for forbidden in ["cooldown", "sprint", "stealth", "stamina", "teleport", "mana"] {
        assert!(!declared.contains(forbidden), "forbidden mechanic keyword `{forbidden}` in words.toml");
    }
}
