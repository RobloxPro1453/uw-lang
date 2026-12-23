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
            (entry.name().unwrap().into_owned(), bytes)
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

// ---- Zed dev-extension installer (`uw install-editor zed`) ----------------

fn real_zed_editor_dir() -> PathBuf {
    Path::new(EDITORS).parent().unwrap().join("zed")
}

fn clean_path(path: &Path) -> PathBuf {
    let resolved =
        std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let text = resolved.to_string_lossy().into_owned();
    PathBuf::from(text.strip_prefix(r"\\?\").unwrap_or(&text).to_string())
}

/// A command whose HOME/USERPROFILE/LOCALAPPDATA/XDG_DATA_HOME all point into
/// `root`, so the real Zed installation on this machine is never touched.
fn zed_cmd(root: &Path) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_uw"));
    cmd.env("UW_NO_SELF_UPDATE", "1");
    for key in ["HOME", "USERPROFILE", "LOCALAPPDATA", "XDG_DATA_HOME"] {
        cmd.env_remove(key);
    }
    cmd.env("HOME", root.join("home"));
    cmd.env("USERPROFILE", root.join("home"));
    cmd.env("LOCALAPPDATA", root.join("local"));
    cmd
}

fn expected_extensions_dir(root: &Path) -> PathBuf {
    if cfg!(windows) {
        root.join("local").join("Zed").join("extensions")
    } else if cfg!(target_os = "macos") {
        root.join("home")
            .join("Library")
            .join("Application Support")
            .join("Zed")
            .join("extensions")
    } else {
        root.join("home")
            .join(".local")
            .join("share")
            .join("zed")
            .join("extensions")
    }
}

fn remove_test_link(link: &Path) {
    let is_link = std::fs::symlink_metadata(link)
        .map(|m| m.file_type().is_symlink())
        .unwrap_or(false);
    if is_link {
        #[cfg(windows)]
        let _ = std::fs::remove_dir(link);
        #[cfg(not(windows))]
        let _ = std::fs::remove_file(link);
    }
}

fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name();
        let name_text = name.to_string_lossy();
        if matches!(
            name_text.as_ref(),
            "target" | "grammars" | "extension.wasm" | "Cargo.lock"
        ) {
            continue;
        }
        let src = entry.path();
        let dst = to.join(&name);
        if src.is_dir() {
            copy_tree(&src, &dst);
        } else {
            std::fs::copy(&src, &dst).unwrap();
        }
    }
}

fn git_run(cwd: &Path, args: &[&str]) -> std::process::Output {
    Command::new("git")
        .arg("-C")
        .arg(cwd)
        .args([
            "-c",
            "user.name=UW Test",
            "-c",
            "user.email=uw-test@example.invalid",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .output()
        .expect("git runs")
}

/// A local git grammar repository containing `grammar.js` and, optionally,
/// `src/parser.c`; returns its HEAD commit SHA.
fn local_grammar_repo(root: &Path, with_parser: bool) -> String {
    let gdir = root.join("editors").join("tree-sitter-uw");
    std::fs::create_dir_all(gdir.join("src")).unwrap();
    std::fs::write(
        gdir.join("grammar.js"),
        "module.exports = grammar({ name: 'uw' });\n",
    )
    .unwrap();
    if with_parser {
        std::fs::write(gdir.join("src").join("parser.c"), "// parser\n").unwrap();
    }
    assert!(git_run(root, &["init", "-q"]).status.success());
    assert!(git_run(root, &["add", "."]).status.success());
    assert!(git_run(root, &["commit", "-q", "-m", "local uw grammar"])
        .status
        .success());
    String::from_utf8(git_run(root, &["rev-parse", "HEAD"]).stdout)
        .unwrap()
        .trim()
        .to_owned()
}

fn file_url(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    if cfg!(windows) {
        format!("file:///{text}")
    } else {
        format!("file://{text}")
    }
}

fn write_zed_ext(ext: &Path, repository: &str, rev: &str) {
    let write = |rel: &str, text: &str| {
        let path = ext.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
    };
    write(
        "extension.toml",
        &format!(
            r#"id = "uw-lang"
name = "UW"
version = "0.1.0"
schema_version = 1

[grammars.uw]
repository = "{repository}"
rev = "{rev}"
path = "editors/tree-sitter-uw"
"#
        ),
    );
    write("Cargo.toml", "[package]\nname = \"uw-lang\"\n");
    write("src/lib.rs", "// stub\n");
    write("languages/uw/config.toml", "name = \"UW\"\n");
    for query in ["highlights.scm", "brackets.scm", "indents.scm", "outline.scm"] {
        write(&format!("languages/uw/{query}"), "(Identifier) @variable\n");
    }
}

/// A throwaway checkout with `editors/zed` (the default `--source` is found
/// from the working folder's ancestors, so the test runs the binary there).
fn fake_checkout(root: &Path) -> PathBuf {
    let checkout = root.join("checkout");
    write_zed_ext(
        &checkout.join("editors").join("zed"),
        "https://example.invalid/uw-lang",
        "0123456789abcdef0123456789abcdef01234567",
    );
    checkout
}

#[test]
fn install_editor_zed_print_writes_nothing_with_temp_home() {
    let root = std::env::temp_dir().join(format!("uw-zed-it-dry-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let checkout = fake_checkout(&root);
    for arg in ["--print", "--dry-run"] {
        let out = zed_cmd(&root)
            .current_dir(&checkout)
            .args(["install-editor", "zed", arg])
            .output()
            .expect("uw runs");
        let stdout = String::from_utf8_lossy(&out.stdout);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "dry run failed: {stdout} {stderr}");
        assert!(stdout.contains("dry run"), "{stdout}");
        assert!(stdout.contains("would install"), "{stdout}");
        assert!(stdout.contains("uw-lang"), "{stdout}");
    }
    let dir = expected_extensions_dir(&root);
    assert!(
        !dir.exists(),
        "dry run must not create {}",
        dir.display()
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn install_editor_zed_installs_into_temp_home_idempotently() {
    // A space in the folder names exercises the Windows `mklink /J` quoting.
    let root = std::env::temp_dir().join(format!("uw-zed it install-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let checkout = fake_checkout(&root);

    let first = zed_cmd(&root)
        .current_dir(&checkout)
        .args(["install-editor", "zed"])
        .output()
        .expect("uw runs");
    let stdout = String::from_utf8_lossy(&first.stdout);
    let stderr = String::from_utf8_lossy(&first.stderr);
    assert!(first.status.success(), "zed install failed: {stdout} {stderr}");
    assert!(stdout.contains("installed uw-lang"), "{stdout}");
    assert!(stdout.contains("next:"), "{stdout}");

    let link = expected_extensions_dir(&root)
        .join("installed")
        .join("uw-lang");
    let meta = std::fs::symlink_metadata(&link).unwrap();
    assert!(
        meta.file_type().is_symlink(),
        "installed entry must be a link (symlink or Windows junction), not a copy"
    );
    let expected = clean_path(&checkout.join("editors").join("zed"));
    assert_eq!(clean_path(&std::fs::read_link(&link).unwrap()), expected);
    assert!(link.join("extension.toml").is_file());
    assert!(link.join("src").join("lib.rs").is_file());

    // Running it again is a no-op that reports the existing link.
    let second = zed_cmd(&root)
        .current_dir(&checkout)
        .args(["install-editor", "zed"])
        .output()
        .expect("uw runs");
    let stdout2 = String::from_utf8_lossy(&second.stdout);
    let stderr2 = String::from_utf8_lossy(&second.stderr);
    assert!(second.status.success(), "second run failed: {stdout2} {stderr2}");
    assert!(stdout2.contains("already installed"), "{stdout2}");
    assert_eq!(clean_path(&std::fs::read_link(&link).unwrap()), expected);

    remove_test_link(&link);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn install_editor_zed_local_grammar_stages_a_copy_pointing_at_the_checkout() {
    let root = std::env::temp_dir().join(format!("uw-zed-it-localg-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    // A git checkout holding both editors/zed (pinned to an unreachable https rev) and
    // the grammar; --local-grammar must ignore the https pin and use this history.
    let checkout = fake_checkout(&root);
    let rev = local_grammar_repo(&checkout, true);
    let data = root.join("zed-data");

    let dry = zed_cmd(&root)
        .current_dir(&checkout)
        .args(["install-editor", "zed", "--local-grammar", "--dry-run", "--data-dir"])
        .arg(&data)
        .output()
        .expect("uw runs");
    let stdout = String::from_utf8_lossy(&dry.stdout);
    let stderr = String::from_utf8_lossy(&dry.stderr);
    assert!(dry.status.success(), "dry run failed: {stdout} {stderr}");
    assert!(stdout.contains("would install"), "{stdout}");
    assert!(!data.exists(), "dry run must not write {}", data.display());

    let out = zed_cmd(&root)
        .current_dir(&checkout)
        .args(["install-editor", "zed", "--local-grammar", "--data-dir"])
        .arg(&data)
        .output()
        .expect("uw runs");
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "local install failed: {stdout} {stderr}");
    assert!(stdout.contains("local grammar verified"), "{stdout}");

    let stage = data.join("uw-dev-extension");
    let manifest = std::fs::read_to_string(stage.join("extension.toml")).unwrap();
    assert!(manifest.contains(&format!("rev = \"{rev}\"")), "{manifest}");
    assert!(manifest.contains("repository = \"file://"), "{manifest}");
    assert!(!manifest.contains("example.invalid"), "{manifest}");
    assert!(stage.join("src").join("lib.rs").is_file());
    let uw_path = std::fs::read_to_string(stage.join("uw-path.txt")).unwrap();
    assert!(Path::new(uw_path.trim()).is_file(), "uw-path.txt must name a real uw: {uw_path}");
    assert!(stage.join("languages").join("uw").join("highlights.scm").is_file());
    // The checkout's own manifest is untouched.
    let original =
        std::fs::read_to_string(checkout.join("editors").join("zed").join("extension.toml")).unwrap();
    assert!(original.contains("https://example.invalid/uw-lang"), "{original}");

    let link = data.join("extensions").join("installed").join("uw-lang");
    assert_eq!(clean_path(&std::fs::read_link(&link).unwrap()), clean_path(&stage));

    // Rerun keeps the link and Zed's caches in the copy.
    std::fs::create_dir_all(stage.join("grammars")).unwrap();
    std::fs::write(stage.join("grammars").join("keep.txt"), "cache").unwrap();
    let again = zed_cmd(&root)
        .current_dir(&checkout)
        .args(["install-editor", "zed", "--local-grammar", "--data-dir"])
        .arg(&data)
        .output()
        .expect("uw runs");
    let stdout = String::from_utf8_lossy(&again.stdout);
    assert!(again.status.success(), "{stdout}");
    assert!(stdout.contains("already installed"), "{stdout}");
    assert!(stage.join("grammars").join("keep.txt").is_file(), "Zed's cache must survive a rerun");

    remove_test_link(&link);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn install_editor_zed_file_grammar_replace_and_backup_rollback_surface() {
    let root = std::env::temp_dir().join(format!("uw-zed-it-file-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let grammar_rev = local_grammar_repo(&root.join("grammar"), true);
    let grammar_url = file_url(&root.join("grammar"));

    // A copy of the real editors/zed with the grammar pointed at the local repo.
    let ext = root.join("ext");
    copy_tree(&real_zed_editor_dir(), &ext);
    let manifest = std::fs::read_to_string(ext.join("extension.toml")).unwrap();
    let rewritten = manifest
        .replace(
            "repository = \"https://github.com/RobloxPro1453/uw-lang\"",
            &format!("repository = \"{grammar_url}\""),
        );
    // Replace only the [grammars.uw] rev (the top-level has no rev key).
    let rewritten = rewritten
        .lines()
        .map(|line| {
            if line.trim_start().starts_with("rev = ") {
                format!("rev = \"{grammar_rev}\"")
            } else {
                line.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    std::fs::write(ext.join("extension.toml"), rewritten).unwrap();

    let data = root.join("zed-data");
    let installed = data.join("extensions").join("installed");
    let link = installed.join("uw-lang");
    std::fs::create_dir_all(&link).unwrap();
    std::fs::write(link.join("published.txt"), "registry copy").unwrap();

    // Without --replace: refused, existing folder untouched.
    let refused = zed_cmd(&root)
        .args(["install-editor", "zed", "--source"])
        .arg(&ext)
        .arg("--data-dir")
        .arg(&data)
        .output()
        .expect("uw runs");
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert!(!refused.status.success(), "must refuse without --replace: {stderr}");
    assert!(stderr.contains("--replace"), "{stderr}");
    assert!(link.join("published.txt").is_file());

    // Dry run with --replace: plans the backup, changes nothing.
    let planned = zed_cmd(&root)
        .args(["install-editor", "zed", "--print", "--replace", "--source"])
        .arg(&ext)
        .arg("--data-dir")
        .arg(&data)
        .output()
        .expect("uw runs");
    let stdout = String::from_utf8_lossy(&planned.stdout);
    let stderr = String::from_utf8_lossy(&planned.stderr);
    assert!(planned.status.success(), "dry run failed: {stdout} {stderr}");
    assert!(stdout.contains("dry run"), "{stdout}");
    assert!(stdout.contains("would move the existing folder"), "{stdout}");
    assert!(stdout.contains("local grammar verified"), "{stdout}");
    assert!(link.join("published.txt").is_file());

    // Real run with --replace: backup beside the link, link points at the copy.
    let replaced = zed_cmd(&root)
        .args(["install-editor", "zed", "--replace", "--source"])
        .arg(&ext)
        .arg("--data-dir")
        .arg(&data)
        .output()
        .expect("uw runs");
    let stdout = String::from_utf8_lossy(&replaced.stdout);
    let stderr = String::from_utf8_lossy(&replaced.stderr);
    assert!(replaced.status.success(), "replace failed: {stdout} {stderr}");
    assert!(stdout.contains("backed up to"), "{stdout}");
    assert!(stdout.contains("local grammar verified"), "{stdout}");
    assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
    assert_eq!(clean_path(&std::fs::read_link(&link).unwrap()), clean_path(&ext));
    let backups: Vec<PathBuf> = std::fs::read_dir(&installed)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| {
            p.file_name()
                .map(|n| n.to_string_lossy().starts_with("uw-lang.backup-"))
                .unwrap_or(false)
        })
        .collect();
    assert_eq!(backups.len(), 1, "{backups:?}");
    assert!(backups[0].join("published.txt").is_file());
    assert!(!backups[0].join("extension.toml").exists());

    // Rerunning now reports the link as already installed.
    let again = zed_cmd(&root)
        .args(["install-editor", "zed", "--source"])
        .arg(&ext)
        .arg("--data-dir")
        .arg(&data)
        .output()
        .expect("uw runs");
    let stdout = String::from_utf8_lossy(&again.stdout);
    assert!(again.status.success(), "{stdout}");
    assert!(stdout.contains("already installed"), "{stdout}");

    remove_test_link(&link);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn install_editor_zed_reports_bad_grammar_arguments_and_protected_folders() {
    let root = std::env::temp_dir().join(format!("uw-zed-it-bad-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let data = root.join("zed-data");

    // Local grammar commit missing src/parser.c.
    let grammar_rev = local_grammar_repo(&root.join("bad-grammar"), false);
    let ext = root.join("ext");
    write_zed_ext(&ext, &file_url(&root.join("bad-grammar")), &grammar_rev);
    let out = zed_cmd(&root)
        .args(["install-editor", "zed", "--source"])
        .arg(&ext)
        .arg("--data-dir")
        .arg(&data)
        .output()
        .expect("uw runs");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "incomplete grammar must fail");
    assert!(stderr.contains("does not contain"), "{stderr}");
    assert!(stderr.contains("src/parser.c"), "{stderr}");
    assert!(stderr.contains("README.md"), "{stderr}");
    assert!(!data.join("extensions").exists(), "nothing may be linked on error");

    // Non-SHA rev is rejected with the file:// hint.
    let ext_bad_rev = root.join("ext-bad-rev");
    write_zed_ext(
        &ext_bad_rev,
        &file_url(&root.join("bad-grammar")),
        "HEAD",
    );
    let out = zed_cmd(&root)
        .args(["install-editor", "zed", "--source"])
        .arg(&ext_bad_rev)
        .arg("--data-dir")
        .arg(&data)
        .output()
        .expect("uw runs");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success());
    assert!(stderr.contains("full commit SHA"), "{stderr}");
    assert!(stderr.contains("file://"), "{stderr}");

    // Argument errors.
    let out = zed_cmd(&root)
        .args(["install-editor", "zed", "--bogus"])
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("unexpected argument '--bogus'"));

    let out = zed_cmd(&root)
        .args(["install-editor", "zed", "--source"])
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("--source needs"));

    let out = zed_cmd(&root)
        .args(["install-editor", "zed", "--source"])
        .arg(root.join("nope"))
        .arg("--data-dir")
        .arg(&data)
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("does not exist"));

    let empty = root.join("empty-ext");
    std::fs::create_dir_all(&empty).unwrap();
    let out = zed_cmd(&root)
        .args(["install-editor", "zed", "--source"])
        .arg(&empty)
        .arg("--data-dir")
        .arg(&data)
        .output()
        .unwrap();
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("not a complete UW Zed extension folder"), "{stderr}");

    let out = zed_cmd(&root)
        .args(["install-editor", "frobnicate"])
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("unknown editor 'frobnicate'"));

    // Never write into the kit folder, even if --data-dir points there.
    let good = root.join("ext-good");
    write_zed_ext(
        &good,
        "https://example.invalid/uw-lang",
        "0123456789abcdef0123456789abcdef01234567",
    );
    let out = zed_cmd(&root)
        .args(["install-editor", "zed", "--print", "--source"])
        .arg(&good)
        .arg("--data-dir")
        .arg(root.join("kit-meta").join("zed"))
        .output()
        .unwrap();
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("refusing to write"), "{stderr}");

    // An https grammar rev that exists locally but lacks the grammar files fails loudly.
    let stale = root.join("stale-checkout");
    let stale_editor = stale.join("editors").join("zed");
    let stale_grammar = stale.join("editors").join("tree-sitter-uw");
    std::fs::create_dir_all(stale_grammar.join("src")).unwrap();
    std::fs::write(stale_grammar.join("grammar.js"), "// grammar\n").unwrap();
    std::fs::write(stale_grammar.join("src").join("parser.c"), "// parser\n").unwrap();
    std::fs::write(stale.join("README.md"), "stale checkout\n").unwrap();
    assert!(git_run(&stale, &["init", "-q"]).status.success());
    assert!(git_run(&stale, &["add", "README.md"]).status.success());
    assert!(git_run(&stale, &["commit", "-q", "-m", "without grammar"])
        .status
        .success());
    let stale_rev = String::from_utf8(git_run(&stale, &["rev-parse", "HEAD"]).stdout)
        .unwrap()
        .trim()
        .to_owned();
    write_zed_ext(&stale_editor, "https://example.invalid/uw-lang", &stale_rev);
    let out = zed_cmd(&root)
        .args(["install-editor", "zed", "--print", "--source"])
        .arg(&stale_editor)
        .arg("--data-dir")
        .arg(&data)
        .output()
        .unwrap();
    assert!(!out.status.success(), "stale grammar rev must fail");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("does not contain"), "{stderr}");
    assert!(stderr.contains("update_zed_rev.py"), "{stderr}");
    assert!(
        stderr.contains("editors/tree-sitter-uw/grammar.js"),
        "{stderr}"
    );

    let _ = std::fs::remove_dir_all(&root);
}
