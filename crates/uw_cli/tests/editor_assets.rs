//! One vocabulary source for editors: `uw words --editor-json` is read from the compiler
//! (`kit-meta/core/words.toml` / the parser contract, the kit vocabulary and record schemas,
//! `kit-meta/easy/constants.json`, `uw_core::lower::std_sources`) and `tools/gen_editor_assets.py`
//! turns it into the VS Code grammar, the Zed queries and Studio's token file.  These tests
//! prove the source is the compiler's real vocabulary and that the committed generated files
//! still match it; drift fails with "Üreteci çalıştır".

use std::path::{Path, PathBuf};
use std::process::Command;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

fn uw() -> &'static str {
    env!("CARGO_BIN_EXE_uw")
}

fn repo_root() -> PathBuf {
    PathBuf::from(ROOT).canonicalize().expect("repo root")
}

fn editor_json() -> serde_json::Value {
    let out = Command::new(uw()).args(["words", "--editor-json"]).output().expect("uw runs");
    assert!(out.status.success(), "uw words --editor-json failed: {}", String::from_utf8_lossy(&out.stderr));
    serde_json::from_slice(&out.stdout).expect("uw words --editor-json prints one JSON document")
}

fn strings(value: &serde_json::Value, key: &str) -> Vec<String> {
    value[key]
        .as_array()
        .unwrap_or_else(|| panic!("`{key}` is an array"))
        .iter()
        .map(|item| item.as_str().unwrap_or_else(|| panic!("`{key}` holds strings")).to_owned())
        .collect()
}

fn has(list: &[String], word: &str) -> bool {
    list.iter().any(|item| item == word)
}

#[test]
fn editor_json_carries_the_compilers_real_vocabulary() {
    let json = editor_json();
    assert_eq!(json["schema"], 1, "{json}");
    let keywords = strings(&json, "keywords");
    for word in ["import", "const", "let", "var", "fn", "inline", "class", "on", "when", "while", "every", "wait", "start", "new", "override", "menu", "screen", "talk", "reply", "migrate"] {
        assert!(has(&keywords, word), "keyword `{word}` is missing from {keywords:?}");
    }
    // Retired spellings of words.toml ([[old_word]]) are ordinary names today, not keywords.
    for retired in ["record", "group", "pub", "wrap", "disable"] {
        assert!(!has(&keywords, retired), "retired word `{retired}` must not be a keyword");
    }
    let keyword_details = json["keyword_details"].as_array().expect("keyword_details array");
    let import = keyword_details.iter().find(|entry| entry["name"] == "import").expect("import detail");
    assert_eq!(import["role"], "module", "{import}");
    assert_eq!(import["status"], "core", "{import}");

    for ty in ["number", "bool", "text", "pos", "list", "flow"] {
        assert!(has(&strings(&json, "types"), ty), "type `{ty}` is missing");
    }
    let units = strings(&json, "units");
    for unit in ["per", "frame", "second", "seconds", "minute", "hour", "day", "week"] {
        assert!(has(&units, unit), "unit `{unit}` is missing from {units:?}");
    }
    assert_eq!(strings(&json, "literals"), ["true", "false"]);
    let mut operators = strings(&json, "operators");
    operators.sort();
    assert_eq!(operators, ["and", "not", "or"]);

    let kinds = strings(&json, "kinds");
    for kind in ["agent", "troop", "party", "party_template", "faction", "item", "quest", "scene", "menu", "skill", "mission_template", "presentation", "map_icon", "script"] {
        assert!(has(&kinds, kind), "object kind `{kind}` is missing from {kinds:?}");
    }
    for common_word in ["play", "stop", "call", "value"] {
        assert!(!has(&kinds, common_word), "`{common_word}` is a verb, not an object kind");
    }

    let constants = strings(&json, "constants");
    assert!(constants.len() > 2000, "the kit constants are all listed ({} found)", constants.len());
    for constant in ["ca.strength", "skill.athletics", "item.type.body_armor", "key.a"] {
        assert!(has(&constants, constant), "kit constant `{constant}` is missing");
    }
    let strength = json["constant_details"]
        .as_array()
        .and_then(|details| details.iter().find(|entry| entry["easy"] == "ca.strength"))
        .expect("ca.strength detail");
    assert_eq!(strength["native"], "ca_strength", "{strength}");
    assert_eq!(strength["family"], "ca", "{strength}");

    let std = strings(&json, "std");
    assert!(has(&std, "math.clamp"), "std `math.clamp` is missing from {std:?}");
    assert!(has(&std, "ui.panel"), "std `ui.panel` is missing");
    assert_eq!(strings(&json, "std_modules"), ["curve", "debug", "geo", "list", "math", "rand", "settings", "text", "time", "ui"]);
    let clamp = json["std_details"]
        .as_array()
        .and_then(|details| details.iter().find(|entry| entry["module"] == "math" && entry["name"] == "clamp"))
        .expect("math.clamp detail");
    assert_eq!(clamp["params"], serde_json::json!(["x: number", "lo: number", "hi: number"]), "{clamp}");
    assert!(!clamp["note"].as_str().unwrap_or("").is_empty(), "the std comment is carried: {clamp}");
}

#[test]
fn generated_editor_files_are_current_with_the_compiler_json() {
    let python = if cfg!(windows) { "python" } else { "python3" };
    let root = repo_root();
    let out = Command::new(python)
        .arg(root.join("tools/gen_editor_assets.py"))
        .arg("--check")
        .arg("--uw")
        .arg(uw())
        .current_dir(&root)
        .output()
        .unwrap_or_else(|err| panic!("could not run {python}: {err}"));
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        out.status.success(),
        "Üreteci çalıştır: python tools/gen_editor_assets.py (üretilmiş dosyalar `uw words --editor-json` ile eşleşmiyor)\n{stdout}\n{stderr}"
    );
    assert!(!stderr.contains("Üreteci çalıştır"), "fresh check should not print stale advice:\n{stderr}");
}

#[test]
fn studio_tokens_file_is_generated_from_the_same_json() {
    let json = editor_json();
    let path = Path::new(ROOT).join("studio/src/generated/uwTokens.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|err| panic!("{}: {err}", path.display()));
    let tokens: serde_json::Value = serde_json::from_str(&text).expect("Studio tokens are JSON");
    assert_eq!(tokens["schema"], 1);
    assert_eq!(tokens["source"], "uw words --editor-json");
    assert_eq!(tokens["generator"], "tools/gen_editor_assets.py");
    for key in ["keywords", "types", "units", "kinds", "literals", "operators", "constants", "std_modules", "std"] {
        let mut from_compiler = strings(&json, key);
        from_compiler.sort();
        from_compiler.dedup();
        let mut from_tokens = strings(&tokens, key);
        from_tokens.sort();
        from_tokens.dedup();
        assert_eq!(from_tokens, from_compiler, "Studio token list `{key}` drifted from uw words --editor-json");
    }
}

#[test]
fn zed_and_vscode_assets_exist_and_read_their_generated_lists() {
    let root = Path::new(ROOT);
    for rel in [
        "editors/vscode/syntaxes/uw.tmLanguage.json",
        "editors/zed/extension.toml",
        "editors/zed/languages/uw/config.toml",
        "editors/zed/languages/uw/highlights.scm",
        "editors/zed/languages/uw/brackets.scm",
        "editors/zed/languages/uw/indents.scm",
        "editors/zed/languages/uw/outline.scm",
        "editors/tree-sitter-uw/grammar.js",
        "editors/tree-sitter-uw/src/parser.c",
    ] {
        assert!(root.join(rel).is_file(), "{rel} is missing");
    }
    let highlights = std::fs::read_to_string(root.join("editors/zed/languages/uw/highlights.scm")).expect("highlights.scm");
    assert!(highlights.contains("\"override\"") && highlights.contains("\"fn\""), "keywords are generated into highlights.scm");
    assert!(highlights.contains("\"clamp\"") && highlights.contains("\"panel\""), "std call names are generated into highlights.scm");
    assert!(highlights.contains("(function_call name: (identifier) @function.builtin)"), "std calls are highlighted as builtins");
    let extension = std::fs::read_to_string(root.join("editors/zed/extension.toml")).expect("extension.toml");
    assert!(extension.contains("id = \"uw-lang\""), "extension id");
    assert!(extension.contains("[grammars.uw]") && extension.contains("path = \"editors/tree-sitter-uw\""), "grammar entry names the local tree-sitter folder");
    assert!(extension.contains("[language_servers.uw-lsp]") && extension.contains("languages = [\"UW\"]"), "language server entry");
}
