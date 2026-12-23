//! `uw install-editor`: the old two-step (`python editors/vscode/pack.py` then
//! `code --install-extension <vsix> --force`) as one command (SAL-D16 / L4).
//!
//! Packing mirrors `pack.py` exactly where it matters: the grammar's `kinds`
//! alternation is regenerated from the kit word sources (`kit-meta/easy/ops.json`
//! subjects, the bare engine-object nouns copied from `uw_core`'s `kit.rs`, the
//! `kind = "..."` of every `kit-meta/records/*.toml`, plus `list`, minus the
//! caution list `play`/`stop`/`call`/`value`), and the `.vsix` is a deflated zip
//! with `extension.vsixmanifest` + `[Content_Types].xml` + `extension/<file>`
//! entries. Two deliberate differences from the script: the regenerated grammar
//! is packed **in memory** (the file under `editors/` is never rewritten, so
//! installing cannot dirty the checkout), and zip entries are sorted with a
//! fixed timestamp, so packing twice yields byte-identical `.vsix` files
//! (idempotent; re-running replaces the file and re-runs the `--force` install).
//!
//! The extension's LSP client is the committed esbuild bundle
//! `vendor/languageclient.js` (vscode-languageclient in one file), which is
//! packed into the `.vsix` like any other source file. `node_modules/` is
//! skipped on purpose: nothing has to be installed with npm (or fetched from
//! the network) before, during or after `uw install-editor`, and the `.vsix`
//! always carries a working `uw lsp` client. Packing fails loudly if the
//! bundle is missing.
//!
//! Installing shells out to the VS Code CLI (`code --install-extension <vsix>
//! --force`). `--no-install` stops after packing, for machines without VS Code
//! and for tests. The extension sources are read from a checkout
//! (`editors/vscode`); a standalone `uw.exe` without a checkout needs
//! `--source <folder>` (or `UW_EDITOR_DIR`). No file is embedded in the `uw`
//! binary (`include_str!`/`include_bytes!`): the bundle ships inside the
//! `.vsix` from the checkout's `editors/vscode/vendor/languageclient.js`.

use std::collections::BTreeSet;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const USAGE: &str = "usage:
  uw install-editor [vscode] [--source <editors/vscode folder>] [--out <file.vsix>] [--code <code.cmd>] [--no-install]
  uw install-editor zed [--source <editors/zed folder>] [--data-dir <Zed user data folder>] [--print|--dry-run] [--replace]
      vscode (default): pack the VS Code extension into a .vsix (the grammar's `kinds` list is
      regenerated from kit-meta in memory; editors/ is never rewritten; the bundled LSP client
      vendor/languageclient.js is included, no npm/node_modules needed) and install it
      into VS Code with `code --install-extension <file> --force`;
      --no-install: only pack the .vsix without installing it;
      --source: the extension folder (default: this repo's editors/vscode, or $UW_EDITOR_DIR);
      --out: where the .vsix goes (default: <source>/<name>-<version>.vsix);
      --code: the VS Code CLI to use (default: `code` on PATH);
      zed: install editors/zed as a Zed dev extension (see `uw install-editor zed --help`)";

/// Bare engine-object nouns, copied from `BARE_OBJECTS` in
/// `crates/uw_core/src/lower/kit.rs` — the same copy `pack.py` keeps, for the
/// same reason: no parsing of Rust layout from here. Keep both in step.
const BARE_OBJECTS: &[&str] = &[
    "agent",
    "troop",
    "party",
    "party_template",
    "faction",
    "item",
    "quest",
    "scene",
    "menu",
    "skill",
    "sound",
    "mesh",
    "presentation",
    "player",
    "team",
    "overlay",
    "prop_instance",
    "scene_prop",
    "tableau",
    "anim",
    "mission_template",
    "track",
    "map_icon",
];

/// Core-language builtins that are no kit subject/record (`list[N] of KIND`),
/// preserved from the old hand-picked grammar list (as in `pack.py`).
const LANGUAGE_KINDS: &[&str] = &["list"];

/// `ops.json` subjects that are common verbs / a generic noun in ordinary UW
/// code; the kinds lookahead would paint user identifiers with them as types
/// (the W7-47 caution list in `pack.py`).
const EXCLUDED_KIND_SUBJECTS: &[&str] = &["play", "stop", "call", "value"];

/// Folders (and dot-folders) and files that never enter the `.vsix`. Unlike
/// `pack.py`, `node_modules/` is always skipped: the LSP client ships as the
/// single-file bundle at [`LANGUAGE_CLIENT_REL`], so packing never depends on
/// npm (or on a local `npm install`).
const SKIP_DIRS: &[&str] = &["test", "node_modules", ".vscode"];
const SKIP_FILES: &[&str] = &["pack.py"];

const CONTENT_TYPES: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension=".json" ContentType="application/json"/>
  <Default Extension=".md" ContentType="text/markdown"/>
  <Default Extension=".js" ContentType="application/javascript"/>
  <Default Extension=".vsixmanifest" ContentType="text/xml"/>
</Types>
"#;

const GRAMMAR_REL: &str = "syntaxes/uw.tmLanguage.json";

/// Self-contained esbuild bundle of `vscode-languageclient` (the `/node`
/// entry) that `extension.js` falls back to when `node_modules` is absent.
/// Packed into every `.vsix` so `uw install-editor` installs a working LSP
/// client without npm or the network.
const LANGUAGE_CLIENT_REL: &str = "vendor/languageclient.js";

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Options {
    pub(crate) source: Option<PathBuf>,
    pub(crate) out: Option<PathBuf>,
    pub(crate) code: Option<PathBuf>,
    pub(crate) no_install: bool,
}

/// What packing produced: the `.vsix` on disk and what went into it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Packed {
    pub(crate) vsix: PathBuf,
    pub(crate) name: String,
    pub(crate) version: String,
    pub(crate) entries: Vec<String>,
}

fn parse_args(args: &[String]) -> Result<Options, String> {
    let mut opts = Options {
        source: None,
        out: None,
        code: None,
        no_install: false,
    };
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--no-install" => opts.no_install = true,
            "--source" => match it.next() {
                Some(p) => opts.source = Some(PathBuf::from(p)),
                None => return Err("--source needs the editors/vscode folder".into()),
            },
            "--out" => match it.next() {
                Some(p) => opts.out = Some(PathBuf::from(p)),
                None => return Err("--out needs a .vsix file path".into()),
            },
            "--code" => match it.next() {
                Some(p) => opts.code = Some(PathBuf::from(p)),
                None => return Err("--code needs the path to the VS Code CLI (code.cmd)".into()),
            },
            other => return Err(format!("unexpected argument '{other}'\n{USAGE}")),
        }
    }
    Ok(opts)
}

/// The extension folder: `--source`, else `$UW_EDITOR_DIR`, else the first
/// ancestor of this folder (or of the dev checkout) holding
/// `editors/vscode/package.json`.
pub(crate) fn find_source(explicit: Option<&Path>) -> Option<PathBuf> {
    if let Some(dir) = explicit {
        return dir.is_dir().then(|| dir.to_path_buf());
    }
    if let Some(env) = std::env::var_os("UW_EDITOR_DIR").filter(|v| !v.is_empty()) {
        let dir = PathBuf::from(env);
        if dir.join("package.json").is_file() {
            return Some(dir);
        }
    }
    let is_source = |dir: &Path| dir.join("package.json").is_file();
    if let Ok(cwd) = std::env::current_dir() {
        if let Some(found) = cwd
            .ancestors()
            .map(|d| d.join("editors").join("vscode"))
            .find(|d| is_source(d))
        {
            return Some(crate::plain(found));
        }
    }
    if let Some(repo) = crate::setup::dev_repo_root() {
        let dir = repo.join("editors").join("vscode");
        if is_source(&dir) {
            return Some(dir);
        }
    }
    let built = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("editors")
        .join("vscode");
    is_source(&built).then(|| crate::plain(built.canonicalize().unwrap_or(built)))
}

/// The repo root holding `kit-meta` (for the grammar kinds): `source`'s own
/// `<repo>/editors/vscode` layout first, then the dev checkout, then this
/// crate's workspace (dev builds).
pub(crate) fn find_repo_root(source: &Path) -> Option<PathBuf> {
    let has_kit_meta = |dir: &Path| dir.join("kit-meta").join("easy").join("ops.json").is_file();
    if let (Some(editors), Some(repo)) = (source.parent(), source.parent().and_then(Path::parent)) {
        let _ = editors;
        if has_kit_meta(repo) {
            return Some(repo.to_path_buf());
        }
    }
    if let Some(repo) = crate::setup::dev_repo_root() {
        if has_kit_meta(&repo) {
            return Some(repo);
        }
    }
    let built = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let built = built.canonicalize().unwrap_or(built);
    has_kit_meta(&built).then_some(built)
}

/// The full `kinds` regex (unescaped text form, as it appears in the JSON
/// grammar file): every `ops.json` subject, the bare objects, every record
/// kind and `list`, minus the caution list — sorted, validated as plain
/// identifiers, exactly as `pack.py`'s `generated_kinds`.
pub(crate) fn generated_kinds(repo: &Path) -> Result<String, String> {
    let ops_path = repo.join("kit-meta").join("easy").join("ops.json");
    let ops_text = std::fs::read_to_string(&ops_path).map_err(|e| {
        format!(
            "{}: {e} (the grammar kinds come from there; run from a UW checkout or pass --source)",
            ops_path.display()
        )
    })?;
    let ops: serde_json::Value =
        serde_json::from_str(&ops_text).map_err(|e| format!("{}: {e}", ops_path.display()))?;
    let mut kinds: BTreeSet<String> = BTreeSet::new();
    if let Some(list) = ops["ops"].as_array() {
        for op in list {
            if let Some(subject) = op["subject"].as_str().filter(|s| !s.is_empty()) {
                kinds.insert(subject.to_owned());
            }
        }
    }
    kinds.extend(BARE_OBJECTS.iter().map(|s| (*s).to_owned()));
    kinds.extend(LANGUAGE_KINDS.iter().map(|s| (*s).to_owned()));

    let records_dir = repo.join("kit-meta").join("records");
    let mut record_files: Vec<PathBuf> = Vec::new();
    let entries =
        std::fs::read_dir(&records_dir).map_err(|e| format!("{}: {e}", records_dir.display()))?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().is_some_and(|x| x == "toml") {
            record_files.push(path);
        }
    }
    record_files.sort();
    for path in record_files {
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        if let Some(kind) = record_kind(&text) {
            kinds.insert(kind);
        }
    }

    for excluded in EXCLUDED_KIND_SUBJECTS {
        kinds.remove(*excluded);
    }
    let bad: Vec<&str> = kinds
        .iter()
        .map(String::as_str)
        .filter(|k| {
            !(k.starts_with(|c: char| c.is_ascii_lowercase() || c == '_')
                && k.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'))
        })
        .collect();
    if !bad.is_empty() {
        return Err(format!(
            "kind words that are not plain identifiers: {bad:?}"
        ));
    }
    let alt = kinds.into_iter().collect::<Vec<_>>().join("|");
    Ok(format!(r"\b(?:{alt})\b(?=\s*[.:\[]|\s*\)|\s*\{{|\s*$)"))
}

/// The first `kind = "..."` at the start of a line in a record schema file
/// (the `^kind\s*=\s*"..."` search of `pack.py`, multiline).
fn record_kind(text: &str) -> Option<String> {
    for line in text.lines() {
        let Some(rest) = line.trim_start().strip_prefix("kind") else {
            continue;
        };
        let Some(rest) = rest.trim_start().strip_prefix('=') else {
            continue;
        };
        let Some(rest) = rest.trim_start().strip_prefix('"') else {
            continue;
        };
        let Some(end) = rest.find('"') else { continue };
        return Some(rest[..end].to_owned());
    }
    None
}

/// Replaces only the `kinds` pattern's `match` string in the grammar text
/// (the targeted replacement of `pack.py`'s `regenerate_grammar`, without a
/// regex engine): finds the `"kinds"` block, its `"support.type.uw"` entry
/// and the string value of its `"match"`, and swaps that value for the JSON
/// encoding of `kinds_pattern`. Applying it twice is a no-op.
pub(crate) fn regenerate_kinds_in(grammar: &str, kinds_pattern: &str) -> Result<String, String> {
    let err = || "kinds match not found in uw.tmLanguage.json; grammar shape changed?".to_owned();
    let kinds_at = grammar.find("\"kinds\"").ok_or_else(err)?;
    let block = &grammar[kinds_at..];
    let name_at = block.find("\"support.type.uw\"").ok_or_else(err)?;
    let after_name = &block[name_at..];
    let match_at = after_name.find("\"match\"").ok_or_else(err)?;
    let after_key = &after_name[match_at + "\"match\"".len()..];
    let colon = after_key.find(':').ok_or_else(err)?;
    let value_open_rel = after_key[colon..].find('"').ok_or_else(err)?;
    let value_open = kinds_at + name_at + match_at + "\"match\"".len() + colon + value_open_rel;
    let value_close = grammar[value_open + 1..]
        .find('"')
        .map(|i| value_open + 1 + i)
        .ok_or_else(err)?;
    let encoded = serde_json::to_string(kinds_pattern).map_err(|e| e.to_string())?;
    let mut out = String::with_capacity(grammar.len());
    out.push_str(&grammar[..=value_open]);
    out.push_str(&encoded[1..encoded.len() - 1]);
    out.push_str(&grammar[value_close..]);
    Ok(out)
}

fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn xml_escape_attr(text: &str) -> String {
    xml_escape(text).replace('"', "&quot;")
}

/// The `extension.vsixmanifest`, byte-for-byte the template `pack.py` writes
/// for the same `package.json` values.
fn manifest_xml(pkg: &serde_json::Value) -> Result<String, String> {
    let field = |key: &str| {
        pkg[key]
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| format!("package.json: '{key}' is missing or empty"))
    };
    let name = field("name")?;
    let version = field("version")?;
    let publisher = field("publisher")?;
    let engine = pkg["engines"]["vscode"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "package.json: 'engines.vscode' is missing or empty".to_owned())?;
    let display = pkg["displayName"].as_str().unwrap_or(name);
    let description = pkg["description"].as_str().unwrap_or("");
    // `pack.py` escapes only & and < in the description; escaping > too is a
    // no-op for any text without it and stays valid XML either way.
    let description = description
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    Ok(format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<PackageManifest Version="2.0.0" xmlns="http://schemas.microsoft.com/developer/vsx-schema/2011">
  <Metadata>
    <Identity Language="en-US" Id="{name}" Version="{version}" Publisher="{publisher}"/>
    <DisplayName>{display}</DisplayName>
    <Description xml:space="preserve">{description}</Description>
    <Categories>Programming Languages</Categories>
    <Properties>
      <Property Id="Microsoft.VisualStudio.Code.Engine" Value="{engine}"/>
    </Properties>
  </Metadata>
  <Installation>
    <InstallationTarget Id="Microsoft.VisualStudio.Code"/>
  </Installation>
  <Dependencies/>
  <Assets>
    <Asset Type="Microsoft.VisualStudio.Code.Manifest" Path="extension/package.json" Addressable="true"/>
  </Assets>
</PackageManifest>
"#,
        name = xml_escape_attr(name),
        version = xml_escape_attr(version),
        publisher = xml_escape_attr(publisher),
        display = xml_escape(display),
        engine = xml_escape_attr(engine),
    ))
}

/// Every file that enters the `.vsix` under `extension/`, as
/// `(forward-slash rel path, absolute path)`, sorted by rel path: like
/// `pack.py` except `node_modules` is always skipped (the LSP client is the
/// vendored `vendor/languageclient.js` bundle), skipping `test`/dot-folders,
/// `pack.py` and old `.vsix` files, in one deterministic order instead of walk
/// order.
fn collect_files(source: &Path) -> Result<Vec<(String, PathBuf)>, String> {
    fn walk(dir: &Path, base: &Path, out: &mut Vec<(String, PathBuf)>) -> Result<(), String> {
        let mut entries: Vec<PathBuf> = Vec::new();
        let read = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        for entry in read.flatten() {
            entries.push(entry.path());
        }
        entries.sort();
        for path in entries {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            if path.is_dir() {
                if SKIP_DIRS.contains(&name.as_str()) || name.starts_with('.') {
                    continue;
                }
                walk(&path, base, out)?;
            } else if !SKIP_FILES.contains(&name.as_str()) && !name.ends_with(".vsix") {
                let rel = path
                    .strip_prefix(base)
                    .map_err(|e| format!("{}: {e}", path.display()))?
                    .to_string_lossy()
                    .replace('\\', "/");
                out.push((rel, path));
            }
        }
        Ok(())
    }
    let mut files = Vec::new();
    walk(source, source, &mut files)?;
    files.sort();
    Ok(files)
}

/// Packs `source` into `out` (default `<source>/<name>-<version>.vsix`):
/// writes to a sibling temp file first, then replaces the target, so a failed
/// pack never leaves a half-written `.vsix` and re-packing the same sources
/// replaces the old file byte-identically (idempotent).
pub(crate) fn pack_editor(
    source: &Path,
    repo: &Path,
    out: Option<&Path>,
) -> Result<Packed, String> {
    let pkg_path = source.join("package.json");
    let pkg_text =
        std::fs::read_to_string(&pkg_path).map_err(|e| format!("{}: {e}", pkg_path.display()))?;
    let pkg: serde_json::Value =
        serde_json::from_str(&pkg_text).map_err(|e| format!("{}: {e}", pkg_path.display()))?;
    let manifest = manifest_xml(&pkg)?;
    let name = pkg["name"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or("package.json: 'name' is missing")?
        .to_owned();
    let version = pkg["version"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or("package.json: 'version' is missing")?
        .to_owned();
    let out_path = out
        .map(Path::to_path_buf)
        .unwrap_or_else(|| source.join(format!("{name}-{version}.vsix")));

    let kinds = generated_kinds(repo)?;
    let grammar_path = source.join(GRAMMAR_REL);
    let grammar_text = std::fs::read_to_string(&grammar_path)
        .map_err(|e| format!("{}: {e}", grammar_path.display()))?;
    let grammar_packed = regenerate_kinds_in(&grammar_text, &kinds)?;
    let grammar_rel = GRAMMAR_REL.replace('\\', "/");

    let files = collect_files(source)?;
    if !files.iter().any(|(rel, _)| rel == "package.json") {
        return Err(format!(
            "{}: no package.json under {}",
            pkg_path.display(),
            source.display()
        ));
    }
    // An install without the bundled client would silently lose LSP (the
    // extension falls back to the one-shot CLI helpers), so refuse to pack.
    let Some((_, client_path)) = files.iter().find(|(rel, _)| rel == LANGUAGE_CLIENT_REL) else {
        return Err(format!(
            "{}: missing the bundled LSP client ({}); uw install-editor packs it so the \
             installed extension works without node_modules/npm (see editors/vscode/README.md)",
            source.display(),
            LANGUAGE_CLIENT_REL
        ));
    };
    let client_len = std::fs::metadata(client_path)
        .map_err(|e| format!("{}: {e}", client_path.display()))?
        .len();
    if client_len == 0 {
        return Err(format!(
            "{}: the bundled LSP client file is empty",
            client_path.display()
        ));
    }

    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
    }
    let tmp_path = {
        let mut t = out_path.clone().into_os_string();
        t.push(format!(".tmp-{}", std::process::id()));
        PathBuf::from(t)
    };
    let _ = std::fs::remove_file(&tmp_path);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .last_modified_time(zip::DateTime::default());
    let mut entries: Vec<String> = Vec::new();
    {
        let file =
            std::fs::File::create(&tmp_path).map_err(|e| format!("{}: {e}", tmp_path.display()))?;
        let mut zip = zip::ZipWriter::new(file);
        let mut add = |zip: &mut zip::ZipWriter<std::fs::File>,
                       entry: &str,
                       bytes: &[u8]|
         -> Result<(), String> {
            zip.start_file(entry, options)
                .map_err(|e| format!("zip entry {entry}: {e}"))?;
            zip.write_all(bytes)
                .map_err(|e| format!("zip entry {entry}: {e}"))?;
            entries.push(entry.to_owned());
            Ok(())
        };
        add(&mut zip, "extension.vsixmanifest", manifest.as_bytes())?;
        add(&mut zip, "[Content_Types].xml", CONTENT_TYPES.as_bytes())?;
        for (rel, path) in &files {
            let entry = format!("extension/{rel}");
            if rel == &grammar_rel {
                add(&mut zip, &entry, grammar_packed.as_bytes())?;
            } else {
                let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
                add(&mut zip, &entry, &bytes)?;
            }
        }
        zip.finish()
            .map_err(|e| format!("{}: {e}", tmp_path.display()))?;
    }
    if out_path.exists() {
        std::fs::remove_file(&out_path).map_err(|e| format!("{}: {e}", out_path.display()))?;
    }
    std::fs::rename(&tmp_path, &out_path)
        .map_err(|e| format!("{} -> {}: {e}", tmp_path.display(), out_path.display()))?;
    Ok(Packed {
        vsix: out_path,
        name,
        version,
        entries,
    })
}

/// The VS Code CLI in `dirs` (`code.cmd`/`code.exe`/`code` on Windows, `code`
/// elsewhere), if any. Kept separate from [`find_code`] so tests can search
/// a fake PATH.
fn find_code_in(dirs: &[PathBuf]) -> Option<PathBuf> {
    let names: &[&str] = if cfg!(windows) {
        &["code.cmd", "code.exe", "code"]
    } else {
        &["code"]
    };
    for dir in dirs {
        for name in names {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

/// The VS Code CLI: `--code` when given (which must exist), else `code` on
/// PATH, else the well-known per-user install on Windows.
pub(crate) fn find_code(explicit: Option<&Path>) -> Result<Option<PathBuf>, String> {
    if let Some(path) = explicit {
        return if path.is_file() {
            Ok(Some(path.to_path_buf()))
        } else {
            Err(format!("--code {} does not exist", path.display()))
        };
    }
    let path_var = std::env::var_os("PATH").unwrap_or_default();
    let dirs: Vec<PathBuf> = std::env::split_paths(&path_var).collect();
    if let Some(found) = find_code_in(&dirs) {
        return Ok(Some(found));
    }
    #[cfg(windows)]
    if let Some(local) = std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()) {
        let bin = PathBuf::from(local)
            .join("Programs")
            .join("Microsoft VS Code")
            .join("bin");
        if let Some(found) = find_code_in(&[bin]) {
            return Ok(Some(found));
        }
    }
    Ok(None)
}

/// Arguments for the install step (`code --install-extension <vsix> --force`;
/// `--force` makes re-running it replace the installed copy — idempotent).
pub(crate) fn install_args(vsix: &Path) -> Vec<String> {
    vec![
        "--install-extension".to_owned(),
        vsix.display().to_string(),
        "--force".to_owned(),
    ]
}

fn run_code_install(code: &Path, vsix: &Path) -> Result<(), String> {
    let status = Command::new(code)
        .args(install_args(vsix))
        .status()
        .map_err(|e| format!("failed to run {}: {e}", code.display()))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!(
            "{} --install-extension {} --force failed (exit {:?})",
            code.display(),
            vsix.display(),
            status.code()
        ))
    }
}

/// Pack, then (unless `no_install`) install through `run`. Packing first
/// means the `.vsix` exists even when VS Code cannot be found or refuses.
pub(crate) fn install_editor(
    opts: &Options,
    run: &dyn Fn(&Path, &Path) -> Result<(), String>,
) -> Result<Packed, String> {
    let source = find_source(opts.source.as_deref()).ok_or_else(|| {
        "no VS Code extension folder found (looked for editors/vscode from this folder and the UW checkout); \
         pass --source <editors/vscode folder> or set UW_EDITOR_DIR"
            .to_owned()
    })?;
    let repo = find_repo_root(&source).ok_or_else(|| {
        "no kit-meta found next to the extension folder (the grammar kinds are generated from kit-meta/easy/ops.json \
         and kit-meta/records); run from a UW checkout or pass --source inside one"
            .to_owned()
    })?;
    let packed = pack_editor(&source, &repo, opts.out.as_deref())?;
    if opts.no_install {
        return Ok(packed);
    }
    let code = find_code(opts.code.as_deref())?.ok_or_else(|| {
        format!(
            "packed {} but the VS Code CLI (`code`) was not found on PATH; install VS Code (or pass --code <code.cmd>), \
             then: code --install-extension {} --force",
            packed.vsix.display(),
            packed.vsix.display()
        )
    })?;
    run(&code, &packed.vsix)?;
    Ok(packed)
}

/// `uw install-editor [vscode] [--source <dir>] [--out <file.vsix>] [--code <code.cmd>] [--no-install]`
/// or `uw install-editor zed [--source <dir>] [--data-dir <dir>] [--print|--dry-run] [--replace]`.
pub fn cmd(args: &[String]) -> ExitCode {
    match args.first().map(String::as_str) {
        Some("zed") => return cmd_zed(&args[1..]),
        Some("vscode") => return cmd_vscode(&args[1..]),
        Some(other) if !other.starts_with('-') => {
            return crate::fail(&format!(
                "unknown editor '{other}' (supported editors: vscode, zed)\n{USAGE}"
            ));
        }
        _ => {}
    }
    cmd_vscode(args)
}

fn cmd_vscode(args: &[String]) -> ExitCode {
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    let opts = match parse_args(args) {
        Ok(opts) => opts,
        Err(message) => return crate::fail(&message),
    };
    match install_editor(&opts, &run_code_install) {
        Ok(packed) => {
            println!(
                "install-editor packed {} ({}-{}, {} entries)",
                packed.vsix.display(),
                packed.name,
                packed.version,
                packed.entries.len()
            );
            if opts.no_install {
                println!(
                    "install-editor next: code --install-extension {} --force",
                    packed.vsix.display()
                );
            } else {
                println!(
                    "install-editor installed into VS Code (code --install-extension --force)"
                );
            }
            ExitCode::SUCCESS
        }
        Err(message) => crate::fail(&message),
    }
}

// ---------------------------------------------------------------------------
// Zed dev extension (`uw install-editor zed`)
//
// Zed has no extension CLI (zed-industries/zed discussion #58417): its
// `zed: install dev extension` action compiles `<extension>/extension.wasm`
// and `<extension>/grammars/uw.wasm`, then links
// `<Zed data dir>/extensions/installed/<id>` to the extension folder (a
// symlink on Unix, a `cmd /C mklink /J` junction on Windows; see
// `crates/fs/src/fs.rs` RealFs::create_symlink in zed-industries/zed), and
// rebuilds `extensions/index.json` when the installed folder's mtime is newer.
// This installer performs the same link atomically, validates the manifest
// and grammar first (including the local `file://` grammar option of
// editors/zed/README.md section 3), backs up anything it is allowed to
// replace, and prints the remaining Zed-side steps. It never writes to the
// game or kit folders and never copies extension sources over a published
// extension folder.
// ---------------------------------------------------------------------------

const ZED_USAGE: &str = "usage:
  uw install-editor zed [--source <editors/zed folder>] [--data-dir <Zed user data folder>] [--print|--dry-run] [--replace]
      install this checkout's Zed extension (editors/zed) as a dev extension: links
      <data-dir>/extensions/installed/<id> to the extension folder (a directory symlink, or a
      junction on Windows) - the same link Zed's `zed: install dev extension` creates. Zed
      compiles the Rust LSP bridge and the tree-sitter grammar on first load; if it has not,
      open Extensions (Ctrl+Shift+X) and click Rebuild on UW (or run `zed: install dev
      extension` and pick the folder);
      --source: the extension folder (default: this repo's editors/zed);
      --data-dir: Zed's user data folder (default: Windows %LOCALAPPDATA%\\Zed; Linux
                  $XDG_DATA_HOME/zed or ~/.local/share/zed; macOS ~/Library/Application Support/Zed;
                  the same folder `zed --user-data-dir` takes);
      --print, --dry-run: validate everything, print the plan, write nothing;
      --replace: if a real uw-lang folder (not a link) is installed, move it to
                 installed/<id>.backup-<time> and link the dev extension instead;
      --local-grammar: take the grammar from this checkout's own git history instead of the
                 pinned https:// commit (works offline and before any push): copies the
                 extension to <data-dir>/uw-dev-extension with [grammars.uw] set to
                 file:///<this checkout> @ the last commit that touched the grammar, and
                 links that copy (rerun after committing a grammar change);
      grammar: [grammars.uw] must pin a full commit SHA; repository may be https://... or a
      local file:// git repository (see editors/zed/README.md sections 2-3; update the SHA with
      python tools/update_zed_rev.py)";

const ZED_GRAMMAR_NAME: &str = "uw";

/// Files that make `editors/zed` a complete UW Zed extension (manifest, Rust
/// language-server bridge, language config and generated queries).
const ZED_REQUIRED_FILES: &[&str] = &[
    "extension.toml",
    "Cargo.toml",
    "src/lib.rs",
    "languages/uw/config.toml",
    "languages/uw/highlights.scm",
    "languages/uw/brackets.scm",
    "languages/uw/indents.scm",
    "languages/uw/outline.scm",
];

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ZedOptions {
    pub(crate) source: Option<PathBuf>,
    pub(crate) data_dir: Option<PathBuf>,
    pub(crate) dry_run: bool,
    pub(crate) replace: bool,
    pub(crate) local_grammar: bool,
}

fn zed_option_value(
    flag: &str,
    inline: Option<&str>,
    it: &mut std::slice::Iter<'_, String>,
    what: &str,
) -> Result<String, String> {
    if let Some(v) = inline {
        if v.is_empty() {
            return Err(format!("{flag} needs {what}"));
        }
        return Ok(v.to_owned());
    }
    match it.next() {
        Some(v) if !v.is_empty() => Ok(v.clone()),
        _ => Err(format!("{flag} needs {what}")),
    }
}

fn parse_zed_args(args: &[String]) -> Result<ZedOptions, String> {
    let mut opts = ZedOptions {
        source: None,
        data_dir: None,
        dry_run: false,
        replace: false,
        local_grammar: false,
    };
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        let (flag, inline) = match arg.split_once('=') {
            Some((f, v)) if f.starts_with("--") => (f, Some(v)),
            _ => (arg.as_str(), None),
        };
        match flag {
            "--print" | "--dry-run" => {
                if inline.is_some() {
                    return Err(format!("{flag} takes no value\n{ZED_USAGE}"));
                }
                opts.dry_run = true;
            }
            "--replace" => {
                if inline.is_some() {
                    return Err(format!("{flag} takes no value\n{ZED_USAGE}"));
                }
                opts.replace = true;
            }
            "--local-grammar" => {
                if inline.is_some() {
                    return Err(format!("{flag} takes no value\n{ZED_USAGE}"));
                }
                opts.local_grammar = true;
            }
            "--source" => {
                let value =
                    zed_option_value(flag, inline, &mut it, "the editors/zed folder path")?;
                opts.source = Some(PathBuf::from(value));
            }
            "--data-dir" => {
                let value =
                    zed_option_value(flag, inline, &mut it, "the Zed user data folder path")?;
                opts.data_dir = Some(PathBuf::from(value));
            }
            other => return Err(format!("unexpected argument '{other}'\n{ZED_USAGE}")),
        }
    }
    Ok(opts)
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ZedGrammar {
    pub(crate) repository: String,
    pub(crate) rev: String,
    pub(crate) path: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ZedManifest {
    pub(crate) id: String,
    pub(crate) version: String,
    pub(crate) schema_version: Option<i64>,
    pub(crate) grammar: Option<ZedGrammar>,
}

/// A quoted TOML string value (single-line basic/literal string; the only
/// shape `extension.toml` uses for id, version and the grammar fields).
fn toml_string_value(raw: &str) -> Result<String, String> {
    let raw = raw.trim();
    let mut chars = raw.chars();
    let quote = chars.next().ok_or_else(|| "empty TOML value".to_owned())?;
    if quote != '"' && quote != '\'' {
        return Err(format!("expected a quoted string, found '{raw}'"));
    }
    let mut out = String::new();
    let mut escaped = false;
    let mut closed = false;
    for c in chars {
        if quote == '\'' {
            if c == '\'' {
                closed = true;
                break;
            }
            out.push(c);
        } else if escaped {
            match c {
                'n' => out.push('\n'),
                't' => out.push('\t'),
                'r' => out.push('\r'),
                other => out.push(other),
            }
            escaped = false;
        } else if c == '\\' {
            escaped = true;
        } else if c == '"' {
            closed = true;
            break;
        } else {
            out.push(c);
        }
    }
    if !closed {
        return Err(format!("unterminated string in TOML: {raw}"));
    }
    Ok(out)
}

/// Reads the fields of `extension.toml` this installer needs (line based, like
/// `tools/update_zed_rev.py`; `uw_cli` carries no TOML parser dependency).
fn parse_zed_manifest(text: &str) -> Result<ZedManifest, String> {
    let mut section = String::new();
    let mut id: Option<String> = None;
    let mut version: Option<String> = None;
    let mut schema_version: Option<i64> = None;
    let mut repository: Option<String> = None;
    let mut rev: Option<String> = None;
    let mut path: Option<String> = None;
    for (index, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            let end = line
                .find(']')
                .ok_or_else(|| format!("extension.toml line {}: bad section header", index + 1))?;
            let name = line[1..end].trim();
            section = name.trim_matches(|c| c == '[' || c == ']').to_owned();
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let value = value.trim();
        let parse_string = || {
            toml_string_value(value).map_err(|e| format!("extension.toml line {}: {e}", index + 1))
        };
        match (section.as_str(), key) {
            ("", "id") => id = Some(parse_string()?),
            ("", "version") => version = Some(parse_string()?),
            ("", "schema_version") => {
                let token = value.split('#').next().unwrap_or("").trim();
                schema_version = Some(token.parse::<i64>().map_err(|_| {
                    format!(
                        "extension.toml line {}: schema_version '{token}' is not an integer",
                        index + 1
                    )
                })?);
            }
            ("grammars.uw", "repository") => repository = Some(parse_string()?),
            ("grammars.uw", "rev") => rev = Some(parse_string()?),
            ("grammars.uw", "path") => path = Some(parse_string()?),
            _ => {}
        }
    }
    let id = id.ok_or_else(|| "extension.toml: top-level `id` is missing".to_owned())?;
    let version =
        version.ok_or_else(|| "extension.toml: top-level `version` is missing".to_owned())?;
    let grammar = match (repository, rev) {
        (Some(repository), Some(rev)) => Some(ZedGrammar {
            repository,
            rev,
            path,
        }),
        (None, None) => None,
        (Some(_), None) => {
            return Err(
                "extension.toml [grammars.uw] has `repository` but no `rev`; pin a full commit SHA \
                 (python tools/update_zed_rev.py, or `git rev-parse HEAD` in a file:// grammar repo; \
                 editors/zed/README.md sections 2-3)"
                    .to_owned(),
            )
        }
        (None, Some(_)) => {
            return Err(
                "extension.toml [grammars.uw] has `rev` but no `repository`; set https://... or a \
                 local file:///... git repository (editors/zed/README.md sections 2-3)"
                    .to_owned(),
            )
        }
    };
    Ok(ZedManifest {
        id,
        version,
        schema_version,
        grammar,
    })
}

fn is_full_commit_sha(text: &str) -> bool {
    (text.len() == 40 || text.len() == 64)
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn validate_zed_manifest(manifest: &ZedManifest) -> Result<(), String> {
    if manifest.id.is_empty() {
        return Err("extension.toml: `id` is empty".to_owned());
    }
    if manifest.id.starts_with('-')
        || !manifest
            .id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
    {
        return Err(format!(
            "extension.toml: id '{}' is not a plain kebab-case extension id (lowercase letters, digits, '-' or '_')",
            manifest.id
        ));
    }
    if manifest.version.trim().is_empty() {
        return Err("extension.toml: `version` is empty".to_owned());
    }
    if let Some(schema) = manifest.schema_version {
        if schema != 1 {
            return Err(format!(
                "extension.toml: schema_version {schema} is not supported by UW's installer (expected 1); \
                 this Zed extension is incompatible - update UW or Zed"
            ));
        }
    }
    let Some(grammar) = &manifest.grammar else {
        return Err(
            "extension.toml has no [grammars.uw] section; the UW Zed extension needs its tree-sitter \
             grammar (see editors/zed/README.md section 2)"
                .to_owned(),
        );
    };
    if grammar.repository.trim().is_empty() {
        return Err(
            "extension.toml [grammars.uw] repository is empty; set https://... or a local \
             file:///... git repository (see editors/zed/README.md sections 2-3)"
                .to_owned(),
        );
    }
    if grammar.rev.trim().is_empty() {
        return Err(
            "extension.toml [grammars.uw] rev is empty; pin a full commit SHA (python \
             tools/update_zed_rev.py, or `git rev-parse HEAD` in a file:// grammar repo; \
             editors/zed/README.md section 3)"
                .to_owned(),
        );
    }
    if !is_full_commit_sha(&grammar.rev) {
        return Err(format!(
            "extension.toml [grammars.uw] rev '{}' is not a full commit SHA (40 hexadecimal characters); \
             Zed fetches exactly that commit. Update it with `python tools/update_zed_rev.py`, or for a \
             file:// grammar repository run `git rev-parse HEAD` there and put that SHA in rev \
             (editors/zed/README.md section 3)",
            grammar.rev
        ));
    }
    if let Some(path) = &grammar.path {
        let normalized = path.replace('\\', "/");
        let trimmed = normalized.trim_matches('/');
        if trimmed.is_empty()
            || normalized.starts_with('/')
            || normalized.contains(':')
            || trimmed
                .split('/')
                .any(|part| part.is_empty() || part == "." || part == "..")
        {
            return Err(format!(
                "extension.toml [grammars.uw] path '{path}' must be a relative folder inside the \
                 grammar repository (for example editors/tree-sitter-uw)"
            ));
        }
    }
    Ok(())
}

fn zed_grammar_rel_path(grammar: &ZedGrammar) -> String {
    let raw = grammar.path.as_deref().unwrap_or("").replace('\\', "/");
    raw.trim_matches('/').to_owned()
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(high), Some(low)) = (hex_value(bytes[i + 1]), hex_value(bytes[i + 2])) {
                out.push(high * 16 + low);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Converts a `file://` grammar repository URL to a local path, following the
/// README form `file:///C:/folder` on Windows and `file:///home/me/folder` on
/// Unix. Percent escapes (`%20`) and `file://localhost/...` are accepted.
fn file_url_to_path_with(url: &str, windows: bool) -> Result<PathBuf, String> {
    let rest = url
        .strip_prefix("file://")
        .ok_or_else(|| format!("not a file:// URL: {url}"))?;
    let rest = match rest.strip_prefix("localhost/") {
        Some(after) => format!("/{after}"),
        None => rest.to_owned(),
    };
    let decoded = percent_decode(&rest);
    if windows {
        let bytes = decoded.as_bytes();
        let trimmed = if decoded.starts_with('/')
            && bytes.len() >= 3
            && bytes[1].is_ascii_alphabetic()
            && bytes[2] == b':'
        {
            &decoded[1..]
        } else {
            decoded.as_str()
        };
        if trimmed.len() >= 2 && trimmed.as_bytes()[1] == b':' && trimmed.as_bytes()[0].is_ascii_alphabetic() {
            return Ok(PathBuf::from(trimmed.replace('/', "\\")));
        }
        if let Some(unc) = trimmed.strip_prefix("//") {
            return Ok(PathBuf::from(format!(r"\\{}", unc.replace('/', "\\"))));
        }
        return Err(format!(
            "file:// URL '{url}' does not name a local drive path (expected file:///C:/folder; \
             see editors/zed/README.md section 3)"
        ));
    }
    if decoded.is_empty() {
        return Err(format!("file:// URL '{url}' has no path"));
    }
    Ok(PathBuf::from(decoded))
}

fn file_url_to_path(url: &str) -> Result<PathBuf, String> {
    file_url_to_path_with(url, cfg!(windows))
}

fn grammar_commit_files(rel_path: &str) -> (String, String) {
    let prefix = if rel_path.is_empty() {
        String::new()
    } else {
        format!("{rel_path}/")
    };
    (format!("{prefix}grammar.js"), format!("{prefix}src/parser.c"))
}

fn git_dir_output(repo: &Path, args: &[&str]) -> Result<std::process::Output, String> {
    Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .output()
        .map_err(|e| {
            format!(
                "failed to run git ({e}); Zed fetches the tree-sitter grammar with git - install git and retry"
            )
        })
}

/// Verifies a local `file://` grammar repository the same way
/// `tools/update_zed_rev.py --check` does: `rev` must be a commit in `repo`
/// holding `<path>/grammar.js` and `<path>/src/parser.c`.
fn verify_local_zed_grammar(repo: &Path, rev: &str, rel_path: &str) -> Result<(), String> {
    let hint = "see editors/zed/README.md section 3";
    if !repo.is_dir() {
        return Err(format!(
            "file:// grammar repository {} does not exist; prepare a local git repository holding \
             {} (grammar.js and src/parser.c), commit it, then pin its `git rev-parse HEAD` in \
             [grammars.uw] rev ({hint})",
            repo.display(),
            if rel_path.is_empty() {
                "the grammar folder".to_owned()
            } else {
                format!("{rel_path}/")
            }
        ));
    }
    let dot_git = repo.join(".git");
    if !dot_git.is_dir() && !dot_git.is_file() {
        return Err(format!(
            "file:// grammar repository {} is not a git repository (no .git); Zed fetches the grammar \
             with git: copy editors/tree-sitter-uw there, run `git init`, `git add .`, `git commit`, \
             then put `git rev-parse HEAD` in [grammars.uw] rev ({hint})",
            repo.display()
        ));
    }
    let resolve = git_dir_output(repo, &["rev-parse", "--verify", "--quiet", &format!("{rev}^{{commit}}")])?;
    if !resolve.status.success() {
        return Err(format!(
            "commit {rev} from [grammars.uw] rev was not found in the local file:// grammar repository {}; \
             commit the grammar there and pin its `git rev-parse HEAD` as rev ({hint})",
            repo.display()
        ));
    }
    let (grammar_js, parser_c) = grammar_commit_files(rel_path);
    let mut missing = Vec::new();
    for file in [&grammar_js, &parser_c] {
        let out = git_dir_output(repo, &["cat-file", "-e", &format!("{rev}:{file}")])?;
        if !out.status.success() {
            missing.push(file.as_str());
        }
    }
    if !missing.is_empty() {
        return Err(format!(
            "commit {rev} in the local file:// grammar repository {} does not contain {}; the commit \
             must hold grammar.js and src/parser.c under {} ({hint})",
            repo.display(),
            missing.join(" and "),
            if rel_path.is_empty() {
                "the repository root"
            } else {
                rel_path
            }
        ));
    }
    Ok(())
}

/// `<UW checkout>` when `source` sits at `<checkout>/editors/zed` in a UW
/// checkout (the tree-sitter grammar under `<checkout>/editors/tree-sitter-uw`
/// is then the local copy of the grammar the manifest points at).
fn zed_checkout_root(source: &Path) -> Option<PathBuf> {
    let repo = source.parent()?.parent()?;
    let looks_like_uw = repo
        .join("kit-meta")
        .join("easy")
        .join("ops.json")
        .is_file()
        || repo
            .join("editors")
            .join("tree-sitter-uw")
            .join("grammar.js")
            .is_file();
    looks_like_uw.then(|| repo.to_path_buf())
}

/// For an `https://` grammar: the local checkout's grammar folder must be
/// complete (`grammar.js`, `src/parser.c`); if the pinned `rev` is not in the
/// local git history, add a note (Zed fetches it remotely and the commit must
/// have been pushed).
fn verify_remote_zed_grammar(
    source: &Path,
    grammar: &ZedGrammar,
    rel_path: &str,
    warnings: &mut Vec<String>,
) -> Result<(), String> {
    let Some(repo) = zed_checkout_root(source) else {
        return Ok(());
    };
    let local_dir = if rel_path.is_empty() {
        repo.clone()
    } else {
        repo.join(rel_path)
    };
    let (grammar_js, parser_c) = grammar_commit_files(rel_path);
    let mut missing = Vec::new();
    if !local_dir.join("grammar.js").is_file() {
        missing.push(grammar_js.as_str());
    }
    if !local_dir.join("src").join("parser.c").is_file() {
        missing.push(parser_c.as_str());
    }
    if !missing.is_empty() {
        return Err(format!(
            "tree-sitter grammar files missing from this checkout: {} under {}; the grammar must be \
             committed and pushed, then its commit pinned in [grammars.uw] rev (python \
             tools/update_zed_rev.py). For a local file:// grammar see editors/zed/README.md section 3",
            missing.join(", "),
            local_dir.display()
        ));
    }
    if repo.join(".git").exists() {
        let commit_spec = format!("{}^{{commit}}", grammar.rev);
        let commit_known = git_dir_output(&repo, &["cat-file", "-e", &commit_spec])
            .map(|out| out.status.success())
            .unwrap_or(false);
        if commit_known {
            let mut absent = Vec::new();
            for file in [&grammar_js, &parser_c] {
                let spec = format!("{}:{file}", grammar.rev);
                match git_dir_output(&repo, &["cat-file", "-e", &spec]) {
                    Ok(out) if out.status.success() => {}
                    Ok(_) => absent.push(file.as_str()),
                    Err(_) => {}
                }
            }
            if !absent.is_empty() {
                return Err(format!(
                    "[grammars.uw] rev {} is a commit in this checkout that does not contain {}; \
                     Zed checks out exactly that commit and would fail to compile the grammar. \
                     Commit and push the tree-sitter grammar, then pin the new commit with \
                     `python tools/update_zed_rev.py` (verify: `python tools/update_zed_rev.py --check`). \
                     To use this checkout's own grammar instead (no push needed), rerun with \
                     --local-grammar",
                    grammar.rev,
                    absent.join(" and ")
                ));
            }
        } else {
            warnings.push(format!(
                "[grammars.uw] rev {} is not in this checkout's git history; Zed downloads the \
                 grammar from {}, so make sure that commit is pushed and contains {}",
                grammar.rev, grammar.repository, grammar_js
            ));
        }
    }
    Ok(())
}

/// `grammars/uw` left over from a clone of a different repository URL (or a
/// non-git leftover): Zed refuses to reuse it, so the installer moves it aside.
fn zed_grammar_cache_mismatch(source: &Path, grammar: &ZedGrammar) -> Option<PathBuf> {
    let cache = source.join("grammars").join(ZED_GRAMMAR_NAME);
    if std::fs::symlink_metadata(&cache).is_err() {
        return None;
    }
    let git_dir = cache.join(".git");
    if !git_dir.exists() {
        return Some(cache);
    }
    let out = Command::new("git")
        .arg("--git-dir")
        .arg(&git_dir)
        .args(["remote", "get-url", "origin"])
        .output()
        .ok()?;
    let origin = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    if out.status.success() && origin == grammar.repository {
        None
    } else {
        Some(cache)
    }
}

fn check_zed_extension_files(source: &Path) -> Result<(), String> {
    let missing: Vec<&str> = ZED_REQUIRED_FILES
        .iter()
        .copied()
        .filter(|rel| !source.join(rel).is_file())
        .collect();
    if missing.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "not a complete UW Zed extension folder: missing {} under {}; run from a UW checkout or \
             pass --source <editors/zed folder>",
            missing.join(", "),
            source.display()
        ))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ZedPlatform {
    Windows,
    MacOs,
    Linux,
}

fn current_zed_platform() -> ZedPlatform {
    if cfg!(windows) {
        ZedPlatform::Windows
    } else if cfg!(target_os = "macos") {
        ZedPlatform::MacOs
    } else {
        ZedPlatform::Linux
    }
}

/// Zed's user data folder per platform (https://zed.dev/docs/reference/cli
/// `--user-data-dir` and https://zed.dev/docs/extensions/installing-extensions):
/// Windows `%LOCALAPPDATA%\Zed`, Linux `$XDG_DATA_HOME/zed` or
/// `~/.local/share/zed`, macOS `~/Library/Application Support/Zed`.
fn zed_data_dir_from(
    platform: ZedPlatform,
    get: &dyn Fn(&str) -> Option<String>,
) -> Result<PathBuf, String> {
    let non_empty = |key: &str| get(key).filter(|v| !v.trim().is_empty());
    match platform {
        ZedPlatform::Windows => {
            if let Some(local) = non_empty("LOCALAPPDATA") {
                return Ok(PathBuf::from(local).join("Zed"));
            }
            if let Some(profile) = non_empty("USERPROFILE") {
                return Ok(PathBuf::from(profile)
                    .join("AppData")
                    .join("Local")
                    .join("Zed"));
            }
            Err(
                "cannot find Zed's data folder: LOCALAPPDATA and USERPROFILE are not set; pass \
                 --data-dir <Zed user data folder>"
                    .to_owned(),
            )
        }
        ZedPlatform::MacOs => {
            let home = non_empty("HOME").ok_or_else(|| {
                "cannot find Zed's data folder: HOME is not set; pass --data-dir <Zed user data folder>"
                    .to_owned()
            })?;
            Ok(PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("Zed"))
        }
        ZedPlatform::Linux => {
            if let Some(xdg) = non_empty("XDG_DATA_HOME") {
                return Ok(PathBuf::from(xdg).join("zed"));
            }
            let home = non_empty("HOME").ok_or_else(|| {
                "cannot find Zed's data folder: HOME and XDG_DATA_HOME are not set; pass --data-dir \
                 <Zed user data folder>"
                    .to_owned()
            })?;
            Ok(PathBuf::from(home)
                .join(".local")
                .join("share")
                .join("zed"))
        }
    }
}

/// Removes a Windows `\\?\` / `\??\` verbatim prefix canonicalize/read_link may add.
fn clean_link_path(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    let trimmed = text
        .strip_prefix(r"\\?\")
        .or_else(|| text.strip_prefix(r"\??\"))
        .unwrap_or(&text);
    PathBuf::from(trimmed)
}

fn clean_abs(path: &Path) -> PathBuf {
    match std::fs::canonicalize(path) {
        Ok(resolved) => crate::plain(resolved),
        Err(_) => crate::plain(std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf())),
    }
}

fn resolve_zed_data_dir(explicit: Option<&Path>) -> Result<PathBuf, String> {
    let dir = match explicit {
        Some(dir) => dir.to_path_buf(),
        None => {
            let env = |key: &str| std::env::var(key).ok();
            zed_data_dir_from(current_zed_platform(), &env)?
        }
    };
    Ok(clean_abs(&dir))
}

/// The game/kit folders are read-only for every UW command: refuse a data dir
/// or link path that points into `kit-meta` or a `Module_system ...` folder.
fn ensure_not_protected(path: &Path, what: &str) -> Result<(), String> {
    // Both separators on every system: a Windows path is one single component on Linux.
    for name in path.to_string_lossy().to_lowercase().split(['/', '\\']) {
        if name == "kit-meta" || name.starts_with("module_system") {
            return Err(format!(
                "{what} {} is inside the UW kit / kit-meta folder; refusing to write there (use a \
                 Zed user data folder, never the game or kit folder)",
                path.display()
            ));
        }
    }
    Ok(())
}

fn find_zed_source_in(cwd_ancestors: &[PathBuf], built: &Path) -> Option<PathBuf> {
    let is_source = |dir: &Path| {
        dir.join("extension.toml").is_file()
            && dir.join("languages").join("uw").join("config.toml").is_file()
    };
    if let Some(found) = cwd_ancestors
        .iter()
        .map(|dir| dir.join("editors").join("zed"))
        .find(|dir| is_source(dir))
    {
        return Some(clean_abs(&found));
    }
    is_source(built).then(|| clean_abs(built))
}

/// Finds `editors/zed` the same way [`find_source`] finds `editors/vscode`:
/// working-folder ancestors (and the dev checkout root), then this crate's
/// workspace.
pub(crate) fn find_zed_source(explicit: Option<&Path>) -> Option<PathBuf> {
    if let Some(dir) = explicit {
        return dir.is_dir().then(|| clean_abs(dir));
    }
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        candidates.extend(cwd.ancestors().map(Path::to_path_buf));
    }
    if let Some(repo) = crate::setup::dev_repo_root() {
        if !candidates.contains(&repo) {
            candidates.push(repo);
        }
    }
    let built = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("editors")
        .join("zed");
    find_zed_source_in(&candidates, &built)
}

fn find_zed_in(dirs: &[PathBuf]) -> Option<PathBuf> {
    let names: &[&str] = if cfg!(windows) {
        &["zed.exe", "zed"]
    } else {
        &["zed", "zeditor"]
    };
    for dir in dirs {
        for name in names {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

fn find_zed_cli() -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH").unwrap_or_default();
    let dirs: Vec<PathBuf> = std::env::split_paths(&path_var).collect();
    find_zed_in(&dirs)
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ZedLinkState {
    Missing,
    LinkToSame,
    LinkToOther(PathBuf),
    NotALink,
}

fn same_path(a: &Path, b: &Path) -> bool {
    let same_text = if cfg!(windows) {
        a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy())
    } else {
        a == b
    };
    // One folder can be spelled two ways: `C:\Users\RUNNER~1` is `C:\Users\runneradmin`.
    same_text || matches!((std::fs::canonicalize(a), std::fs::canonicalize(b)), (Ok(a), Ok(b)) if a == b)
}

fn inspect_zed_link(link: &Path, target: &Path) -> Result<ZedLinkState, String> {
    match std::fs::symlink_metadata(link) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(ZedLinkState::Missing),
        Err(e) => Err(format!("cannot inspect {}: {e}", link.display())),
        Ok(meta) => {
            if meta.file_type().is_symlink() {
                let raw = std::fs::read_link(link)
                    .map_err(|e| format!("cannot read the link {}: {e}", link.display()))?;
                let dest = clean_link_path(&raw);
                if same_path(&dest, target) {
                    Ok(ZedLinkState::LinkToSame)
                } else {
                    Ok(ZedLinkState::LinkToOther(dest))
                }
            } else {
                Ok(ZedLinkState::NotALink)
            }
        }
    }
}

/// Creates a directory link. On Windows this is a junction via
/// `cmd /C mklink /J` (exactly what Zed's `RealFs::create_symlink` does): it
/// needs no administrator or Developer Mode, and Rust's
/// `file_type().is_symlink()` (which Zed uses to mark the entry as a dev
/// extension) reports it as a symlink.
fn create_dir_link(link: &Path, target: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let out = Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(link)
            .arg(target)
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| {
                format!(
                    "failed to run `cmd /C mklink /J` for {} -> {}: {e}",
                    link.display(),
                    target.display()
                )
            })?;
        if out.status.success() {
            Ok(())
        } else {
            let detail = format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout).trim(),
                String::from_utf8_lossy(&out.stderr).trim()
            );
            Err(format!(
                "cannot create junction {} -> {}: {}",
                link.display(),
                target.display(),
                if detail.is_empty() {
                    format!("mklink exited with {:?}", out.status.code())
                } else {
                    detail
                }
            ))
        }
    }
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(target, link).map_err(|e| {
            format!(
                "cannot create symlink {} -> {}: {e}",
                link.display(),
                target.display()
            )
        })
    }
    #[cfg(not(any(windows, unix)))]
    {
        let _ = (link, target);
        Err(
            "Zed dev-extension links are not supported on this platform; run `zed: install dev \
             extension` and pick the editors/zed folder"
                .to_owned(),
        )
    }
}

/// Removes a link itself, never its target (Windows `RemoveDirectory` on a
/// junction/directory symlink; Unix `unlink` on a symlink).
fn remove_dir_link(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        std::fs::remove_dir(path).map_err(|e| format!("cannot remove link {}: {e}", path.display()))
    }
    #[cfg(unix)]
    {
        std::fs::remove_file(path)
            .map_err(|e| format!("cannot remove symlink {}: {e}", path.display()))
    }
    #[cfg(not(any(windows, unix)))]
    {
        let _ = path;
        Ok(())
    }
}

fn unique_temp_link(dir: &Path, id: &str, tag: &str) -> PathBuf {
    let pid = std::process::id();
    for n in 0..1000u32 {
        let candidate = dir.join(format!(".uw-{id}-{tag}-{pid}-{n}"));
        if std::fs::symlink_metadata(&candidate).is_err() {
            return candidate;
        }
    }
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    dir.join(format!(".uw-{id}-{tag}-{pid}-{nanos}"))
}

fn unique_backup_path(parent: &Path, name: &str) -> PathBuf {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    for n in 0..1000u32 {
        let suffix = if n == 0 {
            String::new()
        } else {
            format!("-{n}")
        };
        let candidate = parent.join(format!("{name}.backup-{stamp}{suffix}"));
        if std::fs::symlink_metadata(&candidate).is_err() {
            return candidate;
        }
    }
    parent.join(format!("{name}.backup-{stamp}-{}", std::process::id()))
}

fn swapped_zed_link(
    extensions_dir: &Path,
    link: &Path,
    source: &Path,
    id: &str,
    previous: &Path,
) -> Result<(), String> {
    let new_link = unique_temp_link(extensions_dir, id, "new");
    create_dir_link(&new_link, source)?;
    let old_link = unique_temp_link(extensions_dir, id, "old");
    if let Err(e) = std::fs::rename(link, &old_link) {
        let _ = remove_dir_link(&new_link);
        return Err(format!(
            "cannot move the old link {} aside: {e}; it still points to {} (nothing was changed)",
            link.display(),
            previous.display()
        ));
    }
    if let Err(e) = std::fs::rename(&new_link, link) {
        let _ = remove_dir_link(&new_link);
        return Err(match std::fs::rename(&old_link, link) {
            Ok(()) => format!(
                "cannot replace link {} -> {}: {e}; rolled back (old link kept)",
                link.display(),
                source.display()
            ),
            Err(restore) => format!(
                "cannot replace link {} -> {}: {e}; ROLLBACK FAILED: the old link is at {} ({restore})",
                link.display(),
                source.display(),
                old_link.display()
            ),
        });
    }
    // The old link itself is never needed again; its target is untouched.
    let _ = remove_dir_link(&old_link);
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ZedOutcome {
    Installed,
    Updated { previous: PathBuf },
    Unchanged,
    Replaced { backup: PathBuf },
    DryRunInstall,
    DryRunUpdate { previous: PathBuf },
    DryRunUnchanged,
    DryRunReplace { backup: PathBuf },
}

impl ZedOutcome {
    pub(crate) fn is_dry_run(&self) -> bool {
        matches!(
            self,
            ZedOutcome::DryRunInstall
                | ZedOutcome::DryRunUpdate { .. }
                | ZedOutcome::DryRunUnchanged
                | ZedOutcome::DryRunReplace { .. }
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ZedReport {
    pub(crate) id: String,
    pub(crate) version: String,
    pub(crate) source: PathBuf,
    pub(crate) extensions_dir: PathBuf,
    pub(crate) link: PathBuf,
    pub(crate) outcome: ZedOutcome,
    pub(crate) repository: String,
    pub(crate) rev: String,
    pub(crate) grammar_path: String,
    pub(crate) local_grammar: Option<PathBuf>,
    pub(crate) cache_backup: Option<(PathBuf, PathBuf)>,
    pub(crate) compile_needed: bool,
    pub(crate) zed_cli: Option<PathBuf>,
    pub(crate) warnings: Vec<String>,
}

fn zed_already_installed_error(link: &Path) -> String {
    format!(
        "{} already exists and is not a dev-extension link (probably the published UW extension \
         installed from Zed's registry); uninstall UW on Zed's Extensions page (Ctrl+Shift+X), or \
         rerun with --replace to move that folder to a backup beside it and link the dev extension",
        link.display()
    )
}

/// Folder (under the Zed data folder) that holds the `--local-grammar` copy of
/// the extension; Zed's grammar checkout and build output stay in it between runs.
const ZED_LOCAL_STAGE: &str = "uw-dev-extension";

/// Top-level entries of the extension folder that are Zed build output, never copied.
const ZED_BUILD_OUTPUT: &[&str] = &["grammars", "target", "extension.wasm"];

/// `file:///C:/folder` (Windows) or `file:///home/me/folder` URL for a local
/// folder, the form `file_url_to_path` reads back (space and `%` escaped).
fn path_to_file_url(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    let text = text.strip_prefix("//?/").unwrap_or(&text).to_owned();
    let escaped = text.replace('%', "%25").replace(' ', "%20");
    if escaped.starts_with('/') {
        format!("file://{escaped}")
    } else {
        format!("file:///{escaped}")
    }
}

/// `extension.toml` text with `[grammars.uw]` `repository` and `rev` replaced;
/// every other line is kept byte for byte.
fn patch_zed_grammar(text: &str, repository: &str, rev: &str) -> Result<String, String> {
    let mut out = String::with_capacity(text.len() + 64);
    let mut section = String::new();
    let (mut repo_done, mut rev_done) = (false, false);
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && !trimmed.starts_with("[[") {
            section = trimmed.trim_matches(|c| c == '[' || c == ']').trim().to_owned();
        }
        let key = trimmed.split('=').next().unwrap_or("").trim();
        let newline = if line.ends_with("\r\n") {
            "\r\n"
        } else if line.ends_with('\n') {
            "\n"
        } else {
            ""
        };
        if section == "grammars.uw" && trimmed.contains('=') && key == "repository" {
            out.push_str(&format!("repository = \"{repository}\"{newline}"));
            repo_done = true;
        } else if section == "grammars.uw" && trimmed.contains('=') && key == "rev" {
            out.push_str(&format!("rev = \"{rev}\"{newline}"));
            rev_done = true;
        } else {
            out.push_str(line);
        }
    }
    if !repo_done || !rev_done {
        return Err("extension.toml [grammars.uw] needs both `repository` and `rev` lines".to_owned());
    }
    Ok(out)
}

/// The last commit of `repo` that touched `rel_path` (the grammar folder), plus
/// a note when that folder has uncommitted changes Zed will not see.
fn last_grammar_commit(repo: &Path, rel_path: &str) -> Result<(String, Option<String>), String> {
    let spec = if rel_path.is_empty() { "." } else { rel_path };
    let out = git_dir_output(repo, &["log", "-1", "--format=%H", "--", spec])?;
    let rev = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    if !out.status.success() || !is_full_commit_sha(&rev) {
        return Err(format!(
            "no commit in {} touches {spec}; commit the tree-sitter grammar first",
            repo.display()
        ));
    }
    let status = git_dir_output(repo, &["status", "--porcelain", "--", spec])?;
    let dirty = String::from_utf8_lossy(&status.stdout).trim().to_owned();
    let note = (!dirty.is_empty()).then(|| {
        format!(
            "{spec} has uncommitted changes; Zed builds the committed grammar ({}), so commit them \
             and rerun to see them",
            short_sha(&rev)
        )
    });
    Ok((rev, note))
}

/// Copies `source` (the extension folder) into `stage`, skipping Zed's build
/// output, and writes `extension.toml` with the given text. Files already in
/// `stage` that `source` no longer has are left alone (they are harmless and
/// Zed's caches live there too).
fn stage_zed_extension(source: &Path, stage: &Path, manifest: &str) -> Result<(), String> {
    fn copy_dir(from: &Path, to: &Path, top: bool) -> Result<(), String> {
        std::fs::create_dir_all(to).map_err(|e| format!("cannot create {}: {e}", to.display()))?;
        let entries = std::fs::read_dir(from).map_err(|e| format!("{}: {e}", from.display()))?;
        for entry in entries {
            let entry = entry.map_err(|e| format!("{}: {e}", from.display()))?;
            let name = entry.file_name();
            let name_str = name.to_string_lossy();
            if top && (ZED_BUILD_OUTPUT.contains(&name_str.as_ref()) || name_str == "extension.toml") {
                continue;
            }
            let kind = entry.file_type().map_err(|e| format!("{}: {e}", entry.path().display()))?;
            let target = to.join(&name);
            if kind.is_dir() {
                copy_dir(&entry.path(), &target, false)?;
            } else if kind.is_file() {
                std::fs::copy(entry.path(), &target).map_err(|e| {
                    format!("cannot copy {} to {}: {e}", entry.path().display(), target.display())
                })?;
            }
        }
        Ok(())
    }
    copy_dir(source, stage, true)?;
    let manifest_path = stage.join("extension.toml");
    let tmp = stage.join("extension.toml.uw-tmp");
    std::fs::write(&tmp, manifest).map_err(|e| format!("cannot write {}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, &manifest_path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("cannot write {}: {e}", manifest_path.display())
    })
}

/// The `uw` the Zed bridge should fall back to: the first `uw` on PATH, else
/// this running executable.
fn installed_uw_path() -> Option<PathBuf> {
    let name = if cfg!(windows) { "uw.exe" } else { "uw" };
    std::env::var_os("PATH")
        .and_then(|path| {
            std::env::split_paths(&path)
                .map(|dir| dir.join(name))
                .find(|candidate| candidate.is_file())
        })
        .or_else(|| std::env::current_exe().ok())
        .map(|p| clean_abs(&p))
}

/// `--local-grammar`: stages the extension under the Zed data folder with its
/// grammar pointed at this checkout (`file://`, last grammar commit) and
/// returns the staged folder plus notes. Dry run: validates, writes nothing.
fn prepare_local_zed_grammar(
    source: &Path,
    data_dir: &Path,
    dry_run: bool,
) -> Result<(PathBuf, String, Vec<String>), String> {
    let repo = zed_checkout_root(source).ok_or_else(|| {
        format!(
            "--local-grammar needs the extension folder inside a UW checkout (<checkout>/editors/zed); {} is not",
            source.display()
        )
    })?;
    if !repo.join(".git").exists() {
        return Err(format!(
            "--local-grammar: {} is not a git checkout; Zed fetches the grammar with git",
            repo.display()
        ));
    }
    let manifest_path = source.join("extension.toml");
    let text = std::fs::read_to_string(&manifest_path)
        .map_err(|e| format!("{}: {e}", manifest_path.display()))?;
    let manifest = parse_zed_manifest(&text).map_err(|e| format!("{}: {e}", manifest_path.display()))?;
    let grammar = manifest
        .grammar
        .as_ref()
        .ok_or_else(|| "extension.toml has no [grammars.uw] section".to_owned())?;
    let rel_path = zed_grammar_rel_path(grammar);
    let (rev, note) = last_grammar_commit(&repo, &rel_path)?;
    verify_local_zed_grammar(&repo, &rev, &rel_path)?;
    let mut notes: Vec<String> = note.into_iter().collect();
    let patched = patch_zed_grammar(&text, &path_to_file_url(&repo), &rev)?;
    let stage = data_dir.join(ZED_LOCAL_STAGE);
    ensure_not_protected(&stage, "the --local-grammar extension copy")?;
    if dry_run {
        notes.push(format!(
            "dry run: {} would be copied to {} (nothing was written)",
            source.display(),
            stage.display()
        ));
    } else {
        stage_zed_extension(source, &stage, &patched)?;
    }
    // Zed's own PATH can miss `uw` (on Windows it is read from a PowerShell run that a
    // profile can break), so the copy carries the `uw` found now as the bridge's fallback.
    if let Some(uw) = installed_uw_path() {
        if !dry_run {
            let file = stage.join("uw-path.txt");
            std::fs::write(&file, uw.to_string_lossy().as_bytes())
                .map_err(|e| format!("cannot write {}: {e}", file.display()))?;
        }
        notes.push(format!("language server fallback: {}", uw.display()));
    }
    notes.push(format!(
        "--local-grammar: extension copied from {} to {} (grammar from this checkout, commit {})",
        source.display(),
        stage.display(),
        short_sha(&rev)
    ));
    Ok((stage, patched, notes))
}

/// Validates and installs (or with `dry_run`, plans) the Zed dev-extension
/// link `extensions/installed/<id> -> <source>` under the Zed data folder.
/// All filesystem changes are a link created at a temporary sibling and
/// renamed into place; an existing link is swapped with rollback and a real
/// folder is only moved to a timestamped backup with `replace` (and restored
/// if linking fails).
pub(crate) fn install_zed(opts: &ZedOptions) -> Result<ZedReport, String> {
    let source = match opts.source.as_deref() {
        Some(dir) if !dir.is_dir() => {
            return Err(format!(
                "Zed extension folder {} does not exist; pass --source <editors/zed folder> \
                 (the folder holding extension.toml)",
                dir.display()
            ))
        }
        Some(dir) => clean_abs(dir),
        None => find_zed_source(None).ok_or_else(|| {
            "no Zed extension folder found (looked for editors/zed from this folder and the UW \
             checkout); pass --source <editors/zed folder> or run from a UW checkout"
                .to_owned()
        })?,
    };
    check_zed_extension_files(&source)?;
    let manifest_path = source.join("extension.toml");
    let mut warnings = Vec::new();
    // --local-grammar: the link target becomes a staged copy whose manifest points the
    // grammar at this checkout; every check below then runs on that manifest.
    let (source, manifest_text) = if opts.local_grammar {
        let data_dir = resolve_zed_data_dir(opts.data_dir.as_deref())?;
        let (stage, patched, notes) = prepare_local_zed_grammar(&source, &data_dir, opts.dry_run)?;
        warnings.extend(notes);
        (stage, patched)
    } else {
        let text = std::fs::read_to_string(&manifest_path)
            .map_err(|e| format!("{}: {e}", manifest_path.display()))?;
        (source, text)
    };
    let manifest = parse_zed_manifest(&manifest_text)
        .map_err(|e| format!("{}: {e}", manifest_path.display()))?;
    validate_zed_manifest(&manifest)?;
    let grammar = manifest
        .grammar
        .as_ref()
        .ok_or_else(|| "extension.toml has no [grammars.uw] section".to_owned())?;
    let rel_path = zed_grammar_rel_path(grammar);

    let local_grammar: Option<PathBuf> = if grammar.repository.starts_with("file://") {
        let repo = clean_abs(&file_url_to_path(&grammar.repository)?);
        verify_local_zed_grammar(&repo, &grammar.rev, &rel_path)?;
        Some(repo)
    } else if grammar.repository.starts_with("https://") {
        verify_remote_zed_grammar(&source, grammar, &rel_path, &mut warnings)?;
        None
    } else {
        return Err(format!(
            "extension.toml [grammars.uw] repository '{}' is not supported: use https://... or a \
             local file:///... git repository (see editors/zed/README.md sections 2-3)",
            grammar.repository
        ));
    };

    let data_dir = resolve_zed_data_dir(opts.data_dir.as_deref())?;
    ensure_not_protected(&data_dir, "--data-dir")?;
    let extensions_dir = data_dir.join("extensions");
    let installed_dir = extensions_dir.join("installed");
    let link = installed_dir.join(&manifest.id);
    ensure_not_protected(&link, "the Zed extension link path")?;

    // A grammar cache cloned from another repository URL blocks Zed's own
    // checkout ("already exists, but is not a git clone of ..."); move it aside.
    let mut cache_backup = None;
    if let Some(cache) = zed_grammar_cache_mismatch(&source, grammar) {
        let parent = cache.parent().unwrap_or(&source);
        let backup = unique_backup_path(parent, ZED_GRAMMAR_NAME);
        if !opts.dry_run {
            std::fs::rename(&cache, &backup).map_err(|e| {
                format!(
                    "cannot move the stale grammar cache {} aside to {}: {e}; delete that folder by \
                     hand and rerun (editors/zed/README.md section 7)",
                    cache.display(),
                    backup.display()
                )
            })?;
        }
        cache_backup = Some((cache, backup));
    }

    let state = inspect_zed_link(&link, &source)?;
    let compile_needed = !source.join("extension.wasm").is_file();
    let zed_cli = find_zed_cli();
    let report = |outcome: ZedOutcome| ZedReport {
        id: manifest.id.clone(),
        version: manifest.version.clone(),
        source: source.clone(),
        extensions_dir: extensions_dir.clone(),
        link: link.clone(),
        outcome,
        repository: grammar.repository.clone(),
        rev: grammar.rev.clone(),
        grammar_path: rel_path.clone(),
        local_grammar: local_grammar.clone(),
        cache_backup: cache_backup.clone(),
        compile_needed,
        zed_cli: zed_cli.clone(),
        warnings: warnings.clone(),
    };

    if opts.dry_run {
        let outcome = match state {
            ZedLinkState::Missing => ZedOutcome::DryRunInstall,
            ZedLinkState::LinkToSame => ZedOutcome::DryRunUnchanged,
            ZedLinkState::LinkToOther(previous) => ZedOutcome::DryRunUpdate { previous },
            ZedLinkState::NotALink => {
                if !opts.replace {
                    return Err(zed_already_installed_error(&link));
                }
                ZedOutcome::DryRunReplace {
                    backup: unique_backup_path(&installed_dir, &manifest.id),
                }
            }
        };
        return Ok(report(outcome));
    }

    std::fs::create_dir_all(&installed_dir)
        .map_err(|e| format!("cannot create {}: {e}", installed_dir.display()))?;
    let outcome = match state {
        ZedLinkState::LinkToSame => ZedOutcome::Unchanged,
        ZedLinkState::Missing => {
            let new_link = unique_temp_link(&extensions_dir, &manifest.id, "new");
            create_dir_link(&new_link, &source)?;
            if let Err(e) = std::fs::rename(&new_link, &link) {
                let _ = remove_dir_link(&new_link);
                return Err(format!(
                    "cannot link {} -> {}: {e}",
                    link.display(),
                    source.display()
                ));
            }
            ZedOutcome::Installed
        }
        ZedLinkState::LinkToOther(previous) => {
            swapped_zed_link(&extensions_dir, &link, &source, &manifest.id, &previous)?;
            ZedOutcome::Updated { previous }
        }
        ZedLinkState::NotALink => {
            if !opts.replace {
                return Err(zed_already_installed_error(&link));
            }
            let new_link = unique_temp_link(&extensions_dir, &manifest.id, "new");
            create_dir_link(&new_link, &source)?;
            let backup = unique_backup_path(&installed_dir, &manifest.id);
            if let Err(e) = std::fs::rename(&link, &backup) {
                let _ = remove_dir_link(&new_link);
                return Err(format!(
                    "cannot move the existing {} to {}: {e}; nothing was changed",
                    link.display(),
                    backup.display()
                ));
            }
            if let Err(e) = std::fs::rename(&new_link, &link) {
                let _ = remove_dir_link(&new_link);
                return Err(match std::fs::rename(&backup, &link) {
                    Ok(()) => format!(
                        "cannot link {} -> {}: {e}; rolled back (existing folder restored)",
                        link.display(),
                        source.display()
                    ),
                    Err(restore) => format!(
                        "cannot link {} -> {}: {e}; ROLLBACK FAILED: move {} back to {} by hand \
                         ({restore})",
                        link.display(),
                        source.display(),
                        backup.display(),
                        link.display()
                    ),
                });
            }
            ZedOutcome::Replaced { backup }
        }
    };
    Ok(report(outcome))
}

fn short_sha(rev: &str) -> &str {
    &rev[..rev.len().min(12)]
}

fn print_zed_report(report: &ZedReport) {
    let dry = report.outcome.is_dry_run();
    match &report.outcome {
        ZedOutcome::Installed => println!(
            "install-editor zed: installed {} {} as a Zed dev extension",
            report.id, report.version
        ),
        ZedOutcome::Updated { .. } => println!(
            "install-editor zed: updated {} {} (dev-extension link retargeted)",
            report.id, report.version
        ),
        ZedOutcome::Unchanged => println!(
            "install-editor zed: {} {} is already installed as a Zed dev extension",
            report.id, report.version
        ),
        ZedOutcome::Replaced { backup } => println!(
            "install-editor zed: installed {} {} as a Zed dev extension (previous folder backed up to {})",
            report.id,
            report.version,
            backup.display()
        ),
        ZedOutcome::DryRunInstall => println!(
            "install-editor zed: dry run - would install {} {} as a Zed dev extension",
            report.id, report.version
        ),
        ZedOutcome::DryRunUpdate { previous } => println!(
            "install-editor zed: dry run - would retarget the dev-extension link (currently {}) to this checkout",
            previous.display()
        ),
        ZedOutcome::DryRunUnchanged => println!(
            "install-editor zed: dry run - {} {} is already linked to this checkout",
            report.id, report.version
        ),
        ZedOutcome::DryRunReplace { backup } => println!(
            "install-editor zed: dry run - would move the existing folder to {} and link the dev extension",
            backup.display()
        ),
    }
    println!(
        "install-editor zed: link {} -> {}",
        report.link.display(),
        report.source.display()
    );
    if report.grammar_path.is_empty() {
        println!(
            "install-editor zed: grammar {} @ {} (no path)",
            report.repository, report.rev
        );
    } else {
        println!(
            "install-editor zed: grammar {} @ {} (path {})",
            report.repository, report.rev, report.grammar_path
        );
    }
    if let Some(local) = &report.local_grammar {
        let (grammar_js, parser_c) = grammar_commit_files(&report.grammar_path);
        println!(
            "install-editor zed: local grammar verified: commit {} in {} contains {} and {}",
            short_sha(&report.rev),
            local.display(),
            grammar_js,
            parser_c
        );
    }
    if let Some((old, new)) = &report.cache_backup {
        println!(
            "install-editor zed: stale grammar cache {} {} to {} (Zed needs a fresh checkout for this repository)",
            old.display(),
            if dry { "would be moved" } else { "was moved" },
            new.display()
        );
    }
    for warning in &report.warnings {
        println!("install-editor zed: note: {warning}");
    }
    match &report.outcome {
        ZedOutcome::Updated { previous } => println!(
            "install-editor zed: previous link pointed to {} (link replaced, its target was not touched)",
            previous.display()
        ),
        ZedOutcome::Replaced { backup } => println!(
            "install-editor zed: to undo, remove the link and rename {} back to {}",
            backup.display(),
            report.link.display()
        ),
        _ => {}
    }
    if report.zed_cli.is_none() {
        println!(
            "install-editor zed: note: `zed` was not found on PATH; install Zed from https://zed.dev/download, then start it and open a .uw file"
        );
    }
    if dry {
        println!("install-editor zed: dry run: nothing was written; rerun without --print/--dry-run to install");
        return;
    }
    println!("install-editor zed: next:");
    println!("  1. Start Zed (if it is already open it reloads extensions automatically).");
    if report.compile_needed {
        println!(
            "  2. Zed has not compiled this extension yet (no extension.wasm): open Extensions (Ctrl+Shift+X) and click Rebuild on UW, or run `zed: install dev extension` and pick {}",
            report.source.display()
        );
    } else {
        println!(
            "  2. extension.wasm exists; if LSP features do not start, click Rebuild on UW in Extensions (Ctrl+Shift+X)"
        );
    }
    println!(
        "  3. Open a .uw file; `uw lsp` needs `uw` on PATH (restart Zed after changing PATH). Build output: `zed: open log`"
    );
}

fn cmd_zed(args: &[String]) -> ExitCode {
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!("{ZED_USAGE}");
        return ExitCode::SUCCESS;
    }
    let opts = match parse_zed_args(args) {
        Ok(opts) => opts,
        Err(message) => return crate::fail(&message),
    };
    match install_zed(&opts) {
        Ok(report) => {
            print_zed_report(&report);
            ExitCode::SUCCESS
        }
        Err(message) => crate::fail(&message),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::io::Read as _;

    fn test_dir(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("uw-install-editor-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    /// A minimal fake repo: `kit-meta` (2 ops subjects + 2 record kinds, one
    /// record without a kind) and `editors/vscode` with everything `pack.py`
    /// ships plus the files it must skip.
    fn fake_repo(tag: &str) -> PathBuf {
        let repo = test_dir(tag);
        let write = |rel: &str, text: &str| {
            let path = repo.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, text).unwrap();
        };
        write(
            "kit-meta/easy/ops.json",
            r#"{"ops":[{"subject":"troop"},{"subject":"play"},{"subject":"script"},{"subject":""},{"op":"x"}]}"#,
        );
        write("kit-meta/records/troops.toml", "kind = \"troop\"\n");
        write("kit-meta/records/menus.toml", "kind = \"menu\"\n");
        write("kit-meta/records/notes.toml", "title = \"no kind here\"\n");
        write(
            "editors/vscode/package.json",
            r#"{
  "name": "uw-lang",
  "displayName": "UW (Universal Warband)",
  "description": "Modding & <fun> language",
  "version": "0.3.0",
  "publisher": "uw-lang",
  "engines": { "vscode": "^1.75.0" }
}"#,
        );
        write("editors/vscode/extension.js", "// extension\n");
        write(
            "editors/vscode/syntaxes/uw.tmLanguage.json",
            r#"{
  "name": "UW",
  "repository": {
    "kinds": {
      "patterns": [
        {
          "name": "support.type.uw",
          "match": "\\b(?:stale)\\b"
        }
      ]
    }
  }
}"#,
        );
        write("editors/vscode/snippets/uw.json", "{}\n");
        write("editors/vscode/icons/uw.svg", "<svg/>\n");
        write("editors/vscode/README.md", "# UW\n");
        write(
            "editors/vscode/vendor/languageclient.js",
            "// bundled vscode-languageclient (LanguageClient)\n",
        );
        // Must be skipped by the packer, like pack.py skips them.
        write("editors/vscode/pack.py", "# packer\n");
        write("editors/vscode/uw-lang-0.2.0.vsix", "old package");
        write("editors/vscode/test/core.test.js", "// test\n");
        write("editors/vscode/.hidden/secret.txt", "hidden\n");
        write(
            "editors/vscode/node_modules/vscode-languageclient/node.js",
            "// ignored\n",
        );
        repo
    }

    fn zip_entries(vsix: &Path) -> Vec<(String, Vec<u8>)> {
        let file = std::fs::File::open(vsix).unwrap();
        let mut archive = zip::ZipArchive::new(file).unwrap();
        let mut out = Vec::new();
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i).unwrap();
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).unwrap();
            out.push((entry.name().unwrap().into_owned(), bytes));
        }
        out
    }

    #[test]
    fn pack_is_idempotent_byte_identical_and_skips_the_right_files() {
        let repo = fake_repo("idem");
        let source = repo.join("editors").join("vscode");
        let out = repo.join("out").join("uw-lang-0.3.0.vsix");
        let grammar_before = std::fs::read(source.join(GRAMMAR_REL)).unwrap();

        let first = pack_editor(&source, &repo, Some(&out)).unwrap();
        let bytes1 = std::fs::read(&out).unwrap();
        // Second run over the existing .vsix: same bytes, no leftovers.
        let second = pack_editor(&source, &repo, Some(&out)).unwrap();
        let bytes2 = std::fs::read(&out).unwrap();
        assert_eq!(first, second);
        assert_eq!(bytes1, bytes2, "packing twice must be byte-identical");

        let names: Vec<String> = zip_entries(&out).into_iter().map(|(n, _)| n).collect();
        assert_eq!(
            names,
            vec![
                "extension.vsixmanifest",
                "[Content_Types].xml",
                "extension/README.md",
                "extension/extension.js",
                "extension/icons/uw.svg",
                "extension/package.json",
                "extension/snippets/uw.json",
                "extension/syntaxes/uw.tmLanguage.json",
                "extension/vendor/languageclient.js",
            ],
            "pack.py's file set plus the bundled LSP client, sorted (node_modules skipped)"
        );
        // The source grammar is never rewritten (in-memory regeneration).
        assert_eq!(
            std::fs::read(source.join(GRAMMAR_REL)).unwrap(),
            grammar_before
        );
        let _ = std::fs::remove_dir_all(&repo);
    }

    #[test]
    fn packed_grammar_carries_the_regenerated_kinds_and_manifest_matches_package() {
        let repo = fake_repo("kinds");
        let source = repo.join("editors").join("vscode");
        let out = repo.join("uw-lang-0.3.0.vsix");
        pack_editor(&source, &repo, Some(&out)).unwrap();
        let entries = zip_entries(&out);
        let get = |name: &str| {
            String::from_utf8(entries.iter().find(|(n, _)| n == name).unwrap().1.clone()).unwrap()
        };

        let grammar = get("extension/syntaxes/uw.tmLanguage.json");
        // From ops.json + records + bare objects + `list`, minus the caution list.
        for kind in [
            "troop",
            "script",
            "menu",
            "list",
            "agent",
            "party_template",
            "map_icon",
        ] {
            assert!(
                grammar.contains(&format!("{kind}|")) || grammar.contains(&format!("|{kind}")),
                "{grammar}"
            );
        }
        assert!(
            !grammar.contains("stale"),
            "the stale kinds pattern must be replaced: {grammar}"
        );
        // `play` itself is on the caution list (bare `player` is a kind and stays).
        for standalone in ["(?:play|", "|play|", "|play)"] {
            assert!(
                !grammar.contains(standalone),
                "`play` must not be a kind: {grammar}"
            );
        }
        assert!(
            grammar.contains(r"\b(?:agent|"),
            "sorted alternation: {grammar}"
        );

        let manifest = get("extension.vsixmanifest");
        assert!(
            manifest.contains(r#"Id="uw-lang" Version="0.3.0" Publisher="uw-lang""#),
            "{manifest}"
        );
        assert!(
            manifest.contains("<DisplayName>UW (Universal Warband)</DisplayName>"),
            "{manifest}"
        );
        assert!(
            manifest.contains("Modding &amp; &lt;fun&gt; language"),
            "description escaped: {manifest}"
        );
        assert!(manifest.contains(r#"Value="^1.75.0""#), "{manifest}");
        let _ = std::fs::remove_dir_all(&repo);
    }

    #[test]
    fn generated_kinds_rejects_a_non_identifier_subject() {
        let repo = test_dir("badkind");
        let write = |rel: &str, text: &str| {
            let path = repo.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, text).unwrap();
        };
        write(
            "kit-meta/easy/ops.json",
            r#"{"ops":[{"subject":"Bad-Name"}]}"#,
        );
        write("kit-meta/records/troops.toml", "kind = \"troop\"\n");
        let err = generated_kinds(&repo).unwrap_err();
        assert!(err.contains("Bad-Name"), "{err}");
        let _ = std::fs::remove_dir_all(&repo);
    }

    #[test]
    fn regenerate_kinds_in_is_idempotent_and_reports_a_missing_block() {
        let grammar = r#"{"kinds":{"patterns":[{"name":"support.type.uw","match":"old"}]}}"#;
        let once = regenerate_kinds_in(grammar, r"\b(?:troop)\b").unwrap();
        let twice = regenerate_kinds_in(&once, r"\b(?:troop)\b").unwrap();
        assert_eq!(once, twice);
        assert!(once.contains(r#""match":"\\b(?:troop)\\b""#), "{once}");
        let err = regenerate_kinds_in(r#"{"name":"UW"}"#, r"x").unwrap_err();
        assert!(err.contains("kinds match not found"), "{err}");
    }

    #[test]
    fn install_runs_code_once_per_run_with_force_and_survives_reruns() {
        let repo = fake_repo("install");
        let source = repo.join("editors").join("vscode");
        let code = repo
            .join("bin")
            .join(if cfg!(windows) { "code.cmd" } else { "code" });
        std::fs::create_dir_all(code.parent().unwrap()).unwrap();
        std::fs::write(&code, "fake code cli").unwrap();
        let out = repo.join("pkg").join("uw-lang-0.3.0.vsix");
        let opts = Options {
            source: Some(source.clone()),
            out: Some(out.clone()),
            code: Some(code.clone()),
            no_install: false,
        };

        let calls: RefCell<Vec<(PathBuf, PathBuf)>> = RefCell::new(Vec::new());
        let runner = |c: &Path, v: &Path| {
            calls.borrow_mut().push((c.to_path_buf(), v.to_path_buf()));
            Ok(())
        };
        install_editor(&opts, &runner).unwrap();
        // Idempotent: the whole command again replaces the .vsix and re-installs.
        install_editor(&opts, &runner).unwrap();
        let calls = calls.borrow();
        assert_eq!(calls.len(), 2);
        assert!(calls.iter().all(|(c, v)| *c == code && *v == out));
        assert!(out.is_file());
        assert_eq!(
            install_args(&out),
            vec!["--install-extension", &out.display().to_string(), "--force"]
        );

        // --no-install packs without touching the runner.
        let opts = Options {
            no_install: true,
            ..opts.clone()
        };
        let calls2: RefCell<Vec<(PathBuf, PathBuf)>> = RefCell::new(Vec::new());
        install_editor(&opts, &|c: &Path, v: &Path| {
            calls2.borrow_mut().push((c.to_path_buf(), v.to_path_buf()));
            Ok(())
        })
        .unwrap();
        assert!(calls2.borrow().is_empty());
        let _ = std::fs::remove_dir_all(&repo);
    }

    #[test]
    fn install_failure_is_reported_after_packing() {
        let repo = fake_repo("installfail");
        let source = repo.join("editors").join("vscode");
        let code = repo.join("code.cmd");
        std::fs::write(&code, "fake").unwrap();
        let out = repo.join("uw-lang-0.3.0.vsix");
        let opts = Options {
            source: Some(source),
            out: Some(out.clone()),
            code: Some(code),
            no_install: false,
        };
        let err =
            install_editor(&opts, &|_: &Path, _: &Path| Err("exit 1".to_owned())).unwrap_err();
        assert!(err.contains("exit 1"), "{err}");
        assert!(out.is_file(), "the .vsix is packed before the install step");
        let _ = std::fs::remove_dir_all(&repo);
    }

    #[test]
    fn find_code_in_searches_path_dirs_in_order() {
        let base = test_dir("codepath");
        let a = base.join("a");
        let b = base.join("b");
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        let names: &[&str] = if cfg!(windows) {
            &["code.cmd", "code.exe", "code"]
        } else {
            &["code"]
        };
        std::fs::write(b.join(names[0]), "x").unwrap();
        assert_eq!(
            find_code_in(&[a.clone(), b.clone()]),
            Some(b.join(names[0]))
        );
        assert_eq!(find_code_in(&[a.clone()]), None);
        // An explicit --code that does not exist is an error, never a fallback.
        let err = find_code(Some(&base.join("nope.cmd"))).unwrap_err();
        assert!(err.contains("does not exist"), "{err}");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn pack_without_languageclient_bundle_fails_instead_of_shipping_a_clientless_vsix() {
        let repo = fake_repo("noclient");
        let source = repo.join("editors").join("vscode");
        std::fs::remove_file(source.join(LANGUAGE_CLIENT_REL)).unwrap();
        let out = repo.join("x.vsix");
        let err = pack_editor(&source, &repo, Some(&out)).unwrap_err();
        assert!(err.contains("missing the bundled LSP client"), "{err}");
        assert!(err.contains(LANGUAGE_CLIENT_REL), "{err}");
        assert!(!out.exists(), "no clientless .vsix may be written");
        let _ = std::fs::remove_dir_all(&repo);
    }

    #[test]
    fn pack_without_package_json_is_an_error_not_an_empty_vsix() {
        let repo = test_dir("nopkg");
        let source = repo.join("editors").join("vscode");
        std::fs::create_dir_all(&source).unwrap();
        std::fs::create_dir_all(repo.join("kit-meta").join("easy")).unwrap();
        std::fs::write(
            repo.join("kit-meta").join("easy").join("ops.json"),
            r#"{"ops":[]}"#,
        )
        .unwrap();
        std::fs::create_dir_all(repo.join("kit-meta").join("records")).unwrap();
        let err = pack_editor(&source, &repo, Some(&repo.join("x.vsix"))).unwrap_err();
        assert!(err.contains("package.json"), "{err}");
        assert!(!repo.join("x.vsix").exists());
        let _ = std::fs::remove_dir_all(&repo);
    }

    // ---- Zed dev-extension installer -------------------------------------

    fn fake_zed_extension(root: &Path, id: &str, version: &str) -> PathBuf {
        let ext = root.join("editors").join("zed");
        let write = |rel: &str, text: &str| {
            let path = ext.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, text).unwrap();
        };
        write(
            "extension.toml",
            &format!(
                r#"id = "{id}"
name = "UW"
version = "{version}"
schema_version = 1

[grammars.uw]
repository = "https://example.invalid/uw-lang"
rev = "0123456789abcdef0123456789abcdef01234567"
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
        ext
    }

    fn zed_opts(source: &Path, data_dir: &Path, dry_run: bool, replace: bool) -> ZedOptions {
        ZedOptions {
            source: Some(source.to_path_buf()),
            data_dir: Some(data_dir.to_path_buf()),
            dry_run,
            replace,
            local_grammar: false,
        }
    }

    #[test]
    fn local_grammar_helpers_patch_only_the_grammar_pin() {
        let text = "id = \"uw-lang\"\r\nrev = \"top\"\r\n\r\n[grammars.uw]\r\nrepository = \"https://x\"\r\nrev = \"old\"\r\npath = \"editors/tree-sitter-uw\"\r\n\r\n[language_servers.uw-lsp]\r\nname = \"UW LSP\"\r\n";
        let out = patch_zed_grammar(text, "file:///C:/repo", "abc").unwrap();
        assert!(out.contains("repository = \"file:///C:/repo\"\r\n"), "{out}");
        assert!(out.contains("\r\nrev = \"abc\"\r\n"), "{out}");
        assert!(out.starts_with("id = \"uw-lang\"\r\nrev = \"top\"\r\n"), "top-level rev untouched: {out}");
        assert!(out.ends_with("name = \"UW LSP\"\r\n"));
        assert!(patch_zed_grammar("[grammars.uw]\nrepository = \"x\"\n", "y", "z").is_err());

        let url = path_to_file_url(Path::new(r"C:\Users\me\+dev\my repo"));
        assert_eq!(url, "file:///C:/Users/me/+dev/my%20repo");
        assert_eq!(file_url_to_path_with(&url, true).unwrap(), PathBuf::from(r"C:\Users\me\+dev\my repo"));
        assert_eq!(path_to_file_url(Path::new("/home/me/uw")), "file:///home/me/uw");
    }

    fn remove_link_for_test(link: &Path) {
        if std::fs::symlink_metadata(link)
            .map(|m| m.file_type().is_symlink())
            .unwrap_or(false)
        {
            remove_dir_link(link).unwrap();
        }
    }

    #[test]
    fn zed_data_dir_follows_the_platform_layouts() {
        let env = |pairs: &'static [(&'static str, &'static str)]| {
            move |key: &str| {
                pairs
                    .iter()
                    .find(|(name, _)| *name == key)
                    .map(|(_, value)| (*value).to_owned())
            }
        };
        let win = zed_data_dir_from(
            ZedPlatform::Windows,
            &env(&[
                ("LOCALAPPDATA", r"C:\Users\u\AppData\Local"),
                ("USERPROFILE", r"C:\Users\u"),
            ]),
        )
        .unwrap();
        assert_eq!(win, PathBuf::from(r"C:\Users\u\AppData\Local").join("Zed"));
        let win_fallback = zed_data_dir_from(
            ZedPlatform::Windows,
            &env(&[("USERPROFILE", r"C:\Users\u")]),
        )
        .unwrap();
        assert_eq!(
            win_fallback,
            PathBuf::from(r"C:\Users\u")
                .join("AppData")
                .join("Local")
                .join("Zed")
        );
        let err = zed_data_dir_from(ZedPlatform::Windows, &env(&[])).unwrap_err();
        assert!(err.contains("--data-dir"), "{err}");

        let mac = zed_data_dir_from(ZedPlatform::MacOs, &env(&[("HOME", "/Users/u")])).unwrap();
        assert_eq!(
            mac,
            PathBuf::from("/Users/u")
                .join("Library")
                .join("Application Support")
                .join("Zed")
        );

        let linux = zed_data_dir_from(
            ZedPlatform::Linux,
            &env(&[("XDG_DATA_HOME", "/x/data"), ("HOME", "/home/u")]),
        )
        .unwrap();
        assert_eq!(linux, PathBuf::from("/x/data").join("zed"));
        let linux_home =
            zed_data_dir_from(ZedPlatform::Linux, &env(&[("HOME", "/home/u")])).unwrap();
        assert_eq!(
            linux_home,
            PathBuf::from("/home/u")
                .join(".local")
                .join("share")
                .join("zed")
        );
        let err = zed_data_dir_from(ZedPlatform::Linux, &env(&[])).unwrap_err();
        assert!(err.contains("--data-dir"), "{err}");
    }

    #[test]
    fn file_url_to_path_handles_windows_and_unix_forms() {
        assert_eq!(
            file_url_to_path_with("file:///C:/temp/uw-grammar-local", true).unwrap(),
            PathBuf::from(r"C:\temp\uw-grammar-local")
        );
        assert_eq!(
            file_url_to_path_with("file:///C:/temp/uw%20grammar", true).unwrap(),
            PathBuf::from(r"C:\temp\uw grammar")
        );
        assert_eq!(
            file_url_to_path_with("file:///home/me/uw-grammar", false).unwrap(),
            PathBuf::from("/home/me/uw-grammar")
        );
        assert_eq!(
            file_url_to_path_with("file://localhost/home/me/g", false).unwrap(),
            PathBuf::from("/home/me/g")
        );
        let err = file_url_to_path_with("file:///tmp/not-windows-drive", true).unwrap_err();
        assert!(err.contains("file:///C:/folder"), "{err}");
        let err = file_url_to_path_with("https://example.invalid/x", false).unwrap_err();
        assert!(err.contains("not a file:// URL"), "{err}");
    }

    #[test]
    fn zed_manifest_parses_the_real_extension_and_rejects_bad_ones() {
        let repo_manifest =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../editors/zed/extension.toml");
        let text = std::fs::read_to_string(&repo_manifest).unwrap();
        let manifest = parse_zed_manifest(&text).unwrap();
        validate_zed_manifest(&manifest).unwrap();
        assert_eq!(manifest.id, "uw-lang");
        let grammar = manifest.grammar.unwrap();
        assert_eq!(grammar.path.as_deref(), Some("editors/tree-sitter-uw"));
        assert!(is_full_commit_sha(&grammar.rev), "{}", grammar.rev);

        let good_grammar = "[grammars.uw]\nrepository = \"https://example.invalid/r\"\nrev = \"0123456789abcdef0123456789abcdef01234567\"\npath = \"editors/tree-sitter-uw\"\n";
        let with = |header: &str, grammar: &str| format!("{header}\n{grammar}");
        let good_header = "id = \"uw-lang\"\nversion = \"0.1.0\"\nschema_version = 1";
        validate_zed_manifest(&parse_zed_manifest(&with(good_header, good_grammar)).unwrap())
            .unwrap();

        // No [grammars.uw] section: the grammar is missing entirely.
        let err = validate_zed_manifest(&parse_zed_manifest(&with(good_header, "")).unwrap())
            .unwrap_err();
        assert!(err.contains("[grammars.uw]"), "{err}");
        assert!(err.contains("README.md"), "{err}");

        // repository without rev / rev without repository.
        let err = parse_zed_manifest(&with(
            good_header,
            "[grammars.uw]\nrepository = \"https://example.invalid/r\"\n",
        ))
        .unwrap_err();
        assert!(err.contains("no `rev`"), "{err}");
        let err = parse_zed_manifest(&with(
            good_header,
            "[grammars.uw]\nrev = \"0123456789abcdef0123456789abcdef01234567\"\n",
        ))
        .unwrap_err();
        assert!(err.contains("no `repository`"), "{err}");

        // Short rev (a branch name or abbreviated SHA): must be a full SHA.
        let short = good_grammar.replace(
            "0123456789abcdef0123456789abcdef01234567",
            "main",
        );
        let err =
            validate_zed_manifest(&parse_zed_manifest(&with(good_header, &short)).unwrap())
                .unwrap_err();
        assert!(err.contains("full commit SHA"), "{err}");
        assert!(err.contains("file://"), "{err}");
        assert!(err.contains("README.md"), "{err}");

        // path escaping the grammar repository.
        let escape = good_grammar.replace("editors/tree-sitter-uw", "../outside");
        let err =
            validate_zed_manifest(&parse_zed_manifest(&with(good_header, &escape)).unwrap())
                .unwrap_err();
        assert!(err.contains("relative folder"), "{err}");

        // Incompatible schema version and a non-kebab-case id.
        let bad_schema = with(
            &good_header.replace("schema_version = 1", "schema_version = 2"),
            good_grammar,
        );
        let err =
            validate_zed_manifest(&parse_zed_manifest(&bad_schema).unwrap()).unwrap_err();
        assert!(err.contains("incompatible"), "{err}");
        let bad_id = with(
            &good_header.replace("id = \"uw-lang\"", "id = \"../uw\""),
            good_grammar,
        );
        let err = validate_zed_manifest(&parse_zed_manifest(&bad_id).unwrap()).unwrap_err();
        assert!(err.contains("kebab-case"), "{err}");
    }

    #[test]
    fn zed_args_parse_and_report_bad_flags() {
        let args = |list: &[&str]| list.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        let opts = parse_zed_args(&args(&[
            "--print",
            "--source",
            "/x/zed",
            "--data-dir=/y/zed",
            "--replace",
        ]))
        .unwrap();
        assert_eq!(
            opts,
            ZedOptions {
                source: Some(PathBuf::from("/x/zed")),
                data_dir: Some(PathBuf::from("/y/zed")),
                dry_run: true,
                replace: true,
                local_grammar: false,
            }
        );
        assert!(parse_zed_args(&args(&["--dry-run"])).unwrap().dry_run);

        let err = parse_zed_args(&args(&["--bogus"])).unwrap_err();
        assert!(err.contains("unexpected argument '--bogus'"), "{err}");
        let err = parse_zed_args(&args(&["--no-install"])).unwrap_err();
        assert!(err.contains("unexpected argument '--no-install'"), "{err}");
        let err = parse_zed_args(&args(&["--source"])).unwrap_err();
        assert!(err.contains("--source needs"), "{err}");
        let err = parse_zed_args(&args(&["--data-dir="])).unwrap_err();
        assert!(err.contains("--data-dir needs"), "{err}");
        let err = parse_zed_args(&args(&["--print=1"])).unwrap_err();
        assert!(err.contains("takes no value"), "{err}");
    }

    #[test]
    fn zed_installer_refuses_kit_and_game_folders() {
        let kit_meta = PathBuf::from(r"C:\UW\kit-meta\cache");
        let err = ensure_not_protected(&kit_meta, "--data-dir").unwrap_err();
        assert!(err.contains("refusing to write"), "{err}");
        let kit = PathBuf::from("/repo/Module_system 1.171/Modules/zed");
        let err = ensure_not_protected(&kit, "--data-dir").unwrap_err();
        assert!(err.contains("refusing to write"), "{err}");
        let user = PathBuf::from(r"C:\Users\u\AppData\Local\Zed");
        ensure_not_protected(&user, "--data-dir").unwrap();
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

    #[test]
    fn file_grammar_requires_a_git_commit_with_both_grammar_files() {
        let base = test_dir("zed-grammar");
        std::fs::create_dir_all(&base).unwrap();
        let rel = "editors/tree-sitter-uw";
        let missing = base.join("missing");
        let err = verify_local_zed_grammar(&missing, &"0".repeat(40), rel).unwrap_err();
        assert!(err.contains("does not exist"), "{err}");
        assert!(err.contains("README.md"), "{err}");

        let bare = base.join("bare");
        std::fs::create_dir_all(&bare).unwrap();
        let err = verify_local_zed_grammar(&bare, &"0".repeat(40), rel).unwrap_err();
        assert!(err.contains("not a git repository"), "{err}");
        assert!(err.contains("git init"), "{err}");

        let repo = base.join("grammar");
        let gdir = repo.join(rel);
        std::fs::create_dir_all(gdir.join("src")).unwrap();
        std::fs::write(
            gdir.join("grammar.js"),
            "module.exports = grammar({ name: 'uw' });\n",
        )
        .unwrap();
        assert!(git_run(&repo, &["init", "-q"]).status.success());
        assert!(git_run(&repo, &["add", "."]).status.success());
        assert!(git_run(&repo, &["commit", "-q", "-m", "grammar.js only"])
            .status
            .success());
        let first = String::from_utf8(git_run(&repo, &["rev-parse", "HEAD"]).stdout)
            .unwrap()
            .trim()
            .to_owned();
        let err = verify_local_zed_grammar(&repo, &first, rel).unwrap_err();
        assert!(err.contains("does not contain"), "{err}");
        assert!(err.contains("src/parser.c"), "{err}");

        std::fs::write(gdir.join("src/parser.c"), "// parser\n").unwrap();
        assert!(git_run(&repo, &["add", "."]).status.success());
        assert!(git_run(&repo, &["commit", "-q", "-m", "add parser"])
            .status
            .success());
        let second = String::from_utf8(git_run(&repo, &["rev-parse", "HEAD"]).stdout)
            .unwrap()
            .trim()
            .to_owned();
        verify_local_zed_grammar(&repo, &second, rel).unwrap();

        let unknown = "f".repeat(40);
        let err = verify_local_zed_grammar(&repo, &unknown, rel).unwrap_err();
        assert!(err.contains("was not found"), "{err}");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn install_zed_links_atomically_retargets_and_backs_up_a_real_folder() {
        let base = test_dir("zed-install");
        let ext1 = fake_zed_extension(&base.join("checkout1"), "uw-lang", "0.1.0");
        let ext2 = fake_zed_extension(&base.join("checkout2"), "uw-lang", "0.1.0");
        let data = base.join("zed-data");
        let link = data.join("extensions").join("installed").join("uw-lang");

        // Dry run writes nothing (not even the extensions folder).
        let dry = install_zed(&zed_opts(&ext1, &data, true, false)).unwrap();
        assert_eq!(dry.outcome, ZedOutcome::DryRunInstall);
        assert!(!data.exists(), "dry run must not create the Zed data dir");

        // Real install: a directory link (symlink / Windows junction) to the source.
        let first = install_zed(&zed_opts(&ext1, &data, false, false)).unwrap();
        assert_eq!(first.outcome, ZedOutcome::Installed);
        assert_eq!(first.link, link);
        let meta = std::fs::symlink_metadata(&link).unwrap();
        assert!(meta.file_type().is_symlink(), "must be a link, not a copy");
        assert_eq!(
            clean_link_path(&std::fs::read_link(&link).unwrap()),
            clean_abs(&ext1)
        );
        assert!(ext1.join("extension.toml").is_file());

        // Idempotent: same source is left unchanged; dry run reports unchanged.
        let again = install_zed(&zed_opts(&ext1, &data, false, false)).unwrap();
        assert_eq!(again.outcome, ZedOutcome::Unchanged);
        let dry_again = install_zed(&zed_opts(&ext1, &data, true, false)).unwrap();
        assert_eq!(dry_again.outcome, ZedOutcome::DryRunUnchanged);

        // A different source retargets the link atomically and reports the old target.
        let moved = install_zed(&zed_opts(&ext2, &data, false, false)).unwrap();
        assert_eq!(
            moved.outcome,
            ZedOutcome::Updated {
                previous: clean_abs(&ext1)
            }
        );
        assert_eq!(
            clean_link_path(&std::fs::read_link(&link).unwrap()),
            clean_abs(&ext2)
        );
        assert!(ext1.join("extension.toml").is_file(), "old target untouched");
        remove_link_for_test(&link);

        // A real folder (for example the published extension) is never overwritten silently.
        let data2 = base.join("zed-data2");
        let real = data2.join("extensions").join("installed").join("uw-lang");
        std::fs::create_dir_all(&real).unwrap();
        std::fs::write(real.join("published.txt"), "registry copy").unwrap();
        let err = install_zed(&zed_opts(&ext1, &data2, false, false)).unwrap_err();
        assert!(err.contains("--replace"), "{err}");
        assert!(real.join("published.txt").is_file(), "nothing moved without --replace");

        // Dry run with --replace only plans the backup.
        let planned = install_zed(&zed_opts(&ext1, &data2, true, true)).unwrap();
        match planned.outcome {
            ZedOutcome::DryRunReplace { backup } => assert!(!backup.exists()),
            other => panic!("unexpected outcome {other:?}"),
        }
        assert!(real.join("published.txt").is_file());
        assert!(!std::fs::symlink_metadata(&real).unwrap().file_type().is_symlink());

        // --replace moves the real folder to a timestamped backup and links the dev extension.
        let replaced = install_zed(&zed_opts(&ext1, &data2, false, true)).unwrap();
        let backup = match replaced.outcome {
            ZedOutcome::Replaced { backup } => backup,
            other => panic!("unexpected outcome {other:?}"),
        };
        assert!(backup.join("published.txt").is_file(), "backup keeps the old folder");
        assert!(!backup.join("extension.toml").exists());
        assert!(std::fs::symlink_metadata(&real).unwrap().file_type().is_symlink());
        assert_eq!(
            clean_link_path(&std::fs::read_link(&real).unwrap()),
            clean_abs(&ext1)
        );
        remove_link_for_test(&real);
        let _ = std::fs::remove_dir_all(&base);
    }
}
