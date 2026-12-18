//! SAL-D16: `uw install-editor` packs `editors/vscode` into a `.vsix` (what
//! `editors/vscode/pack.py` did) in one command. These tests run the real
//! binary with `--no-install` against the real extension sources: packing
//! twice must give byte-identical output, the entry set must be the runtime
//! files only, and the sources under `editors/` must stay untouched.

use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::process::Command;

const EDITORS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../editors/vscode");

fn pack(vsix: &Path) -> Vec<u8> {
    let out = Command::new(env!("CARGO_BIN_EXE_uw"))
        .args([
            "install-editor",
            "--no-install",
            "--source",
            EDITORS,
            "--out",
            vsix.to_str().unwrap(),
        ])
        .env("UW_NO_SELF_UPDATE", "1")
        .output()
        .expect("uw runs");
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        out.status.success(),
        "uw install-editor failed: {stdout} {stderr}"
    );
    assert!(
        stdout.contains("packed"),
        "should report the pack: {stdout}"
    );
    assert!(
        stdout.contains("--install-extension"),
        "should show the manual install line: {stdout}"
    );
    std::fs::read(vsix).unwrap()
}

fn zip_entries(vsix: &Path) -> Vec<(String, Vec<u8>)> {
    let file = std::fs::File::open(vsix).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    (0..archive.len())
        .map(|i| {
            let mut entry = archive.by_index(i).unwrap();
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).unwrap();
            (entry.name().to_owned(), bytes)
        })
        .collect()
}

fn zip_names(vsix: &Path) -> Vec<String> {
    zip_entries(vsix)
        .into_iter()
        .map(|(name, _)| name)
        .collect()
}

#[test]
fn install_editor_no_install_packs_the_real_extension_idempotently() {
    let out_dir = std::env::temp_dir().join(format!("uw-install-editor-it-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&out_dir);
    std::fs::create_dir_all(&out_dir).unwrap();
    let vsix = out_dir.join("uw-lang.vsix");
    let grammar = PathBuf::from(EDITORS).join("syntaxes/uw.tmLanguage.json");
    let grammar_before = std::fs::read(&grammar).unwrap();

    let first = pack(&vsix);
    let second = pack(&vsix);
    assert_eq!(
        first, second,
        "re-packing must be byte-identical (idempotent)"
    );

    let names = zip_names(&vsix);
    for expected in [
        "extension.vsixmanifest",
        "[Content_Types].xml",
        "extension/package.json",
        "extension/extension.js",
        "extension/language-configuration.json",
        "extension/syntaxes/uw.tmLanguage.json",
        "extension/snippets/uw.json",
        "extension/icons/uw.svg",
        "extension/icons/uw.png",
        "extension/README.md",
        "extension/vendor/languageclient.js",
    ] {
        assert!(
            names.iter().any(|n| n == expected),
            "{expected} missing from {names:?}"
        );
    }

    // The packed extension folder must carry the bundled LSP client, and
    // extension.js must be wired to load it when node_modules is absent.
    let entries = zip_entries(&vsix);
    let entry = |name: &str| {
        entries
            .iter()
            .find(|(n, _)| n == name)
            .unwrap_or_else(|| panic!("{name} missing from {names:?}"))
            .1
            .clone()
    };
    let client = String::from_utf8_lossy(&entry("extension/vendor/languageclient.js")).into_owned();
    assert!(
        client.contains("LanguageClient") && client.len() > 10_000,
        "packed languageclient bundle looks empty/stub ({} bytes)",
        client.len()
    );
    let extension = String::from_utf8(entry("extension/extension.js")).unwrap();
    assert!(
        extension.contains("vendor") && extension.contains("languageclient.js"),
        "extension.js must fall back to the vendored languageclient"
    );

    for banned in ["pack.py", "test/", "node_modules/"] {
        assert!(
            !names.iter().any(|n| n.contains(banned)),
            "{banned:?} must not be packed: {names:?}"
        );
    }
    assert!(
        !names.iter().any(|n| n.ends_with(".vsix")),
        "old .vsix packages must not be packed: {names:?}"
    );
    assert_eq!(
        std::fs::read(&grammar).unwrap(),
        grammar_before,
        "editors/ sources are never rewritten"
    );
    let _ = std::fs::remove_dir_all(&out_dir);
}

#[test]
fn install_editor_rejects_unknown_arguments() {
    let out = Command::new(env!("CARGO_BIN_EXE_uw"))
        .args(["install-editor", "--bogus"])
        .env("UW_NO_SELF_UPDATE", "1")
        .output()
        .expect("uw runs");
    assert!(!out.status.success(), "unknown flags must fail");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("unexpected argument"), "{stderr}");
}
