//! T-098: the VS Code extension under `editors/vscode/` must be valid JSON, and its TextMate
//! grammar must colour every keyword of the closed core contract (`kit-meta/core/words.toml`
//! `[[word]]`, the list `crates/uw_core/tests/word_contract.rs` ties to the parser). Node-free:
//! the files are only read.

use std::path::PathBuf;

use serde_json::Value;

const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../editors/vscode");

/// `kit-meta/core/words.toml`, embedded at compile time (the same relative path
/// `crates/uw_core/tests/ebnf_words.rs` uses to reach it from a `tests/` directory).
const WORDS_TOML: &str = include_str!("../../../kit-meta/core/words.toml");

/// The `name` texts of one array of tables (`word`, `old_word`, ...) in `words.toml`, in file
/// order. `uw_cli` has no `toml` dependency and every such entry is a plain `name = "..."` line,
/// so a line scan is enough; an empty result fails the caller loudly instead of passing vacuously.
fn listed(table: &str) -> Vec<String> {
    let header = format!("[[{table}]]");
    let mut in_table = false;
    let mut out = Vec::new();
    for line in WORDS_TOML.lines() {
        let line = line.trim();
        if line.starts_with("[[") {
            in_table = line == header;
            continue;
        }
        if in_table {
            if let Some(value) = line.strip_prefix("name").map(str::trim_start).and_then(|l| l.strip_prefix('=')).map(str::trim_start) {
                if let Some(name) = value.strip_prefix('"').and_then(|v| v.strip_suffix('"')) {
                    out.push(name.to_owned());
                }
            }
        }
    }
    out
}

fn load(rel: &str) -> Value {
    let path = PathBuf::from(DIR).join(rel);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{} is not valid JSON: {e}", path.display()))
}

/// Every word of every regular expression (`match` / `begin` / `end`) in the grammar.
fn regex_words(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            for (key, v) in map {
                if matches!(key.as_str(), "match" | "begin" | "end") {
                    if let Value::String(re) = v {
                        out.extend(re.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).map(str::to_owned));
                    }
                }
                regex_words(v, out);
            }
        }
        Value::Array(items) => items.iter().for_each(|v| regex_words(v, out)),
        _ => {}
    }
}

/// Words the older language gave up that the text of a `uw new` project uses again:
/// `record Town; warehouse: integer; end;` (docs/DIL_PASCAL.md).
const CAME_BACK: &[&str] = &["record"];

/// The one test the spec asks for: the grammar parses and every keyword is in it. The expected
/// set is derived from `kit-meta/core/words.toml` (`[[word]]` names), never a hand list, so a
/// keyword added to the contract (W7-47: `break`/`continue`/`ms`/`extend`/`talk`/`reply`/
/// `migrate`/`menu` and friends) reddens this test until the grammar colours it, and the retired
/// sole-spellings (`[[old_word]]`) must not be coloured as keywords either.
#[test]
fn grammar_parses_and_colours_every_keyword() {
    let grammar = load("syntaxes/uw.tmLanguage.json");
    assert_eq!(grammar["scopeName"], "source.uw", "the grammar's scope name");
    let mut words = Vec::new();
    regex_words(&grammar, &mut words);
    let keywords = listed("word");
    assert!(!keywords.is_empty(), "kit-meta/core/words.toml holds no [[word]] names");
    let missing: Vec<&str> =
        keywords.iter().map(String::as_str).filter(|k| !words.iter().any(|w| w.as_str() == *k)).collect();
    assert!(
        missing.is_empty(),
        "syntaxes/uw.tmLanguage.json does not colour {missing:?} (kit-meta/core/words.toml [[word]])"
    );
    // Retired sole-spellings ([[old_word]]) are ordinary names: they must not be coloured *as
    // keywords* (the `#keywords` pattern). A mention elsewhere is a type/context name, not a
    // keyword claim (e.g. `flow`, a context word, may appear in `#kinds`), so scope to `#keywords`.
    let mut keyword_words = Vec::new();
    regex_words(&grammar["repository"]["keywords"], &mut keyword_words);
    assert!(!keyword_words.is_empty(), "syntaxes/uw.tmLanguage.json has no #keywords patterns");
    let retired = listed("old_word");
    assert!(!retired.is_empty(), "kit-meta/core/words.toml holds no [[old_word]] names");
    let coloured: Vec<&str> =
        retired.iter().map(String::as_str).filter(|k| !CAME_BACK.contains(k)).filter(|k| keyword_words.iter().any(|w| w.as_str() == *k)).collect();
    assert!(
        coloured.is_empty(),
        "syntaxes/uw.tmLanguage.json colours retired sole-spellings as keywords {coloured:?} (kit-meta/core/words.toml [[old_word]])"
    );
}

#[test]
fn manifest_declares_the_uw_language() {
    let manifest = load("package.json");
    assert_eq!(manifest["name"], "uw-lang");
    let language = &manifest["contributes"]["languages"][0];
    assert_eq!(language["id"], "uw");
    assert_eq!(language["extensions"][0], ".uw");
    let grammar = &manifest["contributes"]["grammars"][0];
    assert_eq!(grammar["language"], "uw");
    assert_eq!(grammar["scopeName"], load("syntaxes/uw.tmLanguage.json")["scopeName"]);
    for rel in [language["configuration"].as_str().expect("language configuration"), grammar["path"].as_str().expect("grammar")] {
        let path = PathBuf::from(DIR).join(rel);
        assert!(path.is_file(), "{} is missing", path.display());
        load(rel);
    }
}

/// T-101: the extension runs `uw check --json` on open and save, so the manifest must name its entry
/// point, activate for the `uw` language and default `uw.path` to `uw`.
#[test]
fn manifest_runs_the_check_extension_for_uw_files() {
    let manifest = load("package.json");
    assert_eq!(manifest["main"], "./extension.js");
    let events: Vec<&str> =
        manifest["activationEvents"].as_array().expect("activationEvents").iter().map(|e| e.as_str().expect("activation event")).collect();
    assert!(events.contains(&"onLanguage:uw"), "activationEvents has no onLanguage:uw: {events:?}");
    assert_eq!(manifest["contributes"]["configuration"]["properties"]["uw.path"]["default"], "uw");
    let entry = PathBuf::from(DIR).join(manifest["main"].as_str().expect("main"));
    assert!(entry.is_file(), "{} is missing", entry.display());
}

/// 0.3.0: the newer forms (override, on game.*, native, class, import as, inline fn, max, `->`) are
/// coloured, and the manifest ships its icon and snippets.
#[test]
fn grammar_covers_newer_forms_and_manifest_ships_icon() {
    let grammar = load("syntaxes/uw.tmLanguage.json");
    let mut words = Vec::new();
    regex_words(&grammar, &mut words);
    for w in ["override", "script", "menu", "dialog", "native", "class", "inline", "import", "as", "max", "game", "every", "when", "while"] {
        assert!(words.iter().any(|x| x == w), "grammar does not mention {w}");
    }
    assert!(grammar.to_string().contains("->"), "the `->` return arrow is not coloured");
    let manifest = load("package.json");
    let icon = manifest["icon"].as_str().expect("icon");
    assert!(PathBuf::from(DIR).join(icon).is_file(), "{icon} is missing");
    let snippets = std::fs::read_to_string(PathBuf::from(DIR).join("snippets/uw.json")).expect("snippets");
    for p in ["override script", "override menu", "on game", "class", "every"] {
        assert!(snippets.contains(&format!("\"prefix\": \"{p}")), "snippet {p} missing");
    }
}

#[test]
fn language_configuration_toggles_comments_and_matches_brackets() {
    let config = load("language-configuration.json");
    assert_eq!(config["comments"]["lineComment"], "//");
    let brackets: Vec<(String, String)> = config["brackets"]
        .as_array()
        .expect("brackets")
        .iter()
        .map(|b| (b[0].as_str().expect("bracket").to_owned(), b[1].as_str().expect("bracket").to_owned()))
        .collect();
    for (open, close) in [("{", "}"), ("(", ")")] {
        assert!(
            brackets.iter().any(|(o, c)| o.as_str() == open && c.as_str() == close),
            "the bracket pair {open}{close} is missing"
        );
    }
}
