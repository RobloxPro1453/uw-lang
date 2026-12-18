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
  uw install-editor [--source <editors/vscode folder>] [--out <file.vsix>] [--code <code.cmd>] [--no-install]
      pack the VS Code extension into a .vsix (the grammar's `kinds` list is regenerated
      from kit-meta in memory; editors/ is never rewritten; the bundled LSP client
      vendor/languageclient.js is included, no npm/node_modules needed) and install it
      into VS Code with `code --install-extension <file> --force`;
      --no-install: only pack the .vsix without installing it;
      --source: the extension folder (default: this repo's editors/vscode, or $UW_EDITOR_DIR);
      --out: where the .vsix goes (default: <source>/<name>-<version>.vsix);
      --code: the VS Code CLI to use (default: `code` on PATH)";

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

/// `uw install-editor [--source <dir>] [--out <file.vsix>] [--code <code.cmd>] [--no-install]`
pub fn cmd(args: &[String]) -> ExitCode {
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
            out.push((entry.name().to_owned(), bytes));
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
}
