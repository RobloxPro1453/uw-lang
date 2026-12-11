//! Project `[deps]` resolution (package sharing, N-K4/N5): `uw.toml` may pin
//! git dependencies, and a pinned `rev` is MANDATORY.
//!
//! Format (the inline-table form is the one ROADMAP N-K4 shows; the sub-table
//! form is the same declaration spelled the other TOML way):
//!
//! ```toml
//! [deps]
//! merchant_lib = { git = "https://example.invalid/merchant_lib.git", rev = "abc1234…" }
//!
//! [deps.pilot_lib]
//! git = "https://example.invalid/pilot_lib.git"
//! rev = "v1.2.0"
//! ```
//!
//! Semantics:
//! - `rev` is required and must be non-empty. A dependency without `rev` is a
//!   hard error — both when the manifest is parsed ([`parse_deps`]) and when a
//!   dependency is resolved ([`resolve_deps`] re-validates, so a `Dep` built in
//!   code cannot smuggle an unpinned resolution past the manifest check).
//!   Unpinned, a build would silently depend on whatever a remote branch
//!   happens to point at today, which is exactly what pinning exists to prevent.
//! - `git` is required too. Unknown keys (a `branch = "main"` typo, say) are a
//!   hard error, never silently ignored, so a misspelled pin cannot do nothing.
//! - Values starting with `-` are rejected: every value reaches `git` as its
//!   own argv entry (no shell), and a leading dash would be read as a flag.
//! - Resolution clones into `<dest_root>/<name>` and checks out `rev`, then
//!   records the resolved commit SHA ([`ResolvedDep::sha`], [`lock_lines`]) —
//!   the pin a lock file can carry. An existing clone is re-checked-out but
//!   NOT fetched: resolution is offline-friendly and deterministic, the
//!   recorded SHA is the ground truth (a moved branch shows up as a different
//!   SHA, never silently), and deleting the vendor folder re-clones fresh.
//! - A destination that exists, is non-empty and is not a git clone is
//!   refused outright: resolution never overwrites a user's folder.
//! - No `[deps]` section (or no `uw.toml` at all) resolves to nothing.
//!
//! Parsing is a small strict parser for this table only, std-only, because
//! `uw_cli` carries no `toml` dependency today (see the integrator note).
//! Lines outside `[deps]` / `[deps.<name>]` are ignored here — other readers
//! (e.g. `uw_decomp`'s language rules) own those sections — but anything
//! malformed inside a deps section is an error with its line number.
//!
//! Integrator wiring: add `mod deps;` to `main.rs` (this lane must not touch
//! it). Optionally dispatch `Some("deps") => deps::cmd(&args[1..])` for a
//! `uw deps [folder] [--dest <dir>]` command that clones every pinned
//! dependency under `<folder>/.uw-deps` (or `--dest`) and prints one
//! `<name> <rev> <sha>` line per dependency. If a `toml` dependency is added
//! to `uw_cli` later, [`parse_deps`] is the single seam to swap.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;

/// One `[deps]` entry: a package `name` pinned to `rev` of the `git` repo.
///
/// Build through [`parse_deps`] or call [`Dep::validate`] before use;
/// [`resolve_deps`] validates again regardless.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(dead_code)] // wired into a command by the integrator
pub struct Dep {
    /// Package name (the `[deps]` key); also the clone folder name.
    pub name: String,
    /// Git URL or local path, passed to `git clone` as a single argument.
    pub git: String,
    /// Pinned revision: commit SHA, tag or branch. Mandatory (see module doc).
    pub rev: String,
}

impl Dep {
    /// Validate one dependency: name shape, non-empty `git`, and — the point
    /// of this module — a non-empty `rev` that cannot be read as a git flag.
    #[allow(dead_code)] // wired into a command by the integrator
    pub fn validate(&self) -> Result<(), String> {
        validate_dep(&self.name, &self.git, &self.rev)
    }
}

/// One dependency after resolution: cloned at `rev`, at `path`, with the
/// commit it actually resolved to recorded in `sha`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(dead_code)] // wired into a command by the integrator
pub struct ResolvedDep {
    /// Package name (the `[deps]` key).
    pub name: String,
    /// The `git` source as written in `uw.toml`.
    pub git: String,
    /// The pinned revision as written in `uw.toml`.
    pub rev: String,
    /// The commit `HEAD` resolved to after checkout (the lock-file pin).
    pub sha: String,
    /// The clone folder: `<dest_root>/<name>`.
    pub path: PathBuf,
}

/// Read `<dir>/uw.toml` and parse its `[deps]` table. A missing file is an
/// empty dependency list (like the language rules), never an error.
#[allow(dead_code)] // wired into a command by the integrator
pub fn load_deps(dir: &Path) -> Result<Vec<Dep>, String> {
    let path = dir.join("uw.toml");
    if !path.is_file() {
        return Ok(Vec::new());
    }
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    parse_deps(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Parse the `[deps]` pins out of `uw.toml` text (see the module doc for the
/// grammar). Without a `[deps]` section the result is empty. Dependencies
/// come back sorted by name, so repeated parses are byte-identical.
#[allow(dead_code)] // wired into a command by the integrator
pub fn parse_deps(text: &str) -> Result<Vec<Dep>, String> {
    let mut deps: BTreeMap<String, Dep> = BTreeMap::new();
    let mut in_deps = false;
    let mut pending: Option<Pending> = None;

    for (index, raw_line) in text.lines().enumerate() {
        let line_no = index + 1;
        let line = strip_comment(raw_line).trim().to_owned();
        if line.is_empty() {
            continue;
        }
        if let Some(header) = line.strip_prefix('[') {
            // A section header ends this section (and any sub-table) here.
            let inner = header
                .strip_suffix(']')
                .ok_or_else(|| format!("line {line_no}: malformed section header `{line}`"))?
                .trim();
            if let Some(done) = pending.take() {
                let dep = done.finish()?;
                insert_dep(&mut deps, dep)?;
            }
            if inner == "deps" {
                in_deps = true;
            } else if let Some(name) = inner.strip_prefix("deps.") {
                let name = parse_key(name).ok_or_else(|| {
                    format!("line {line_no}: malformed dependency name in `[{inner}]`")
                })?;
                pending = Some(Pending::new(name, line_no));
                in_deps = false;
            } else {
                in_deps = false;
            }
            continue;
        }
        if let Some(pending) = pending.as_mut() {
            let (key, value) = split_assignment(&line).ok_or_else(|| {
                format!("line {line_no}: expected `key = \"value\"` inside `[deps]`")
            })?;
            pending.set(&key, &value, line_no)?;
            continue;
        }
        if !in_deps {
            continue;
        }
        let (key, value) = split_assignment(&line).ok_or_else(|| {
            format!("line {line_no}: expected `name = {{ git = \"…\", rev = \"…\" }}` in `[deps]`")
        })?;
        let name = parse_key(&key)
            .ok_or_else(|| format!("line {line_no}: malformed dependency name `{key}`"))?;
        let dep = parse_inline_dep(&name, &value)
            .map_err(|e| format!("line {line_no}: [deps] {name}: {e}"))?;
        insert_dep(&mut deps, dep)?;
    }
    if let Some(done) = pending.take() {
        let dep = done.finish()?;
        insert_dep(&mut deps, dep)?;
    }
    Ok(deps.into_values().collect())
}

/// Resolve every dependency under `dest_root`: clone `<dest_root>/<name>`
/// when missing, check out the pinned `rev`, and record the resolved SHA.
/// Every dependency is re-validated first — an empty `rev` is a hard error
/// even for a `Dep` constructed in code, and nothing is cloned for it.
#[allow(dead_code)] // wired into a command by the integrator
pub fn resolve_deps(deps: &[Dep], dest_root: &Path) -> Result<Vec<ResolvedDep>, String> {
    for dep in deps {
        dep.validate()
            .map_err(|e| format!("[deps] {}: {e}", dep.name))?;
    }
    std::fs::create_dir_all(dest_root).map_err(|e| format!("{}: {e}", dest_root.display()))?;
    let mut resolved = Vec::with_capacity(deps.len());
    for dep in deps {
        let dest = dest_root.join(&dep.name);
        ensure_clone(dep, &dest)?;
        run_git(&[
            OsStr::new("-C"),
            dest.as_os_str(),
            OsStr::new("checkout"),
            OsStr::new("--quiet"),
            OsStr::new(&dep.rev),
        ])
        .map_err(|e| {
            format!(
                "[deps] {}: checking out rev `{}` failed: {e}",
                dep.name, dep.rev
            )
        })?;
        let sha = run_git(&[
            OsStr::new("-C"),
            dest.as_os_str(),
            OsStr::new("rev-parse"),
            OsStr::new("HEAD"),
        ])
        .map_err(|e| format!("[deps] {}: {e}", dep.name))?
        .trim()
        .to_owned();
        if !sha.is_empty()
            && sha.bytes().all(|b| b.is_ascii_hexdigit())
            && is_full_sha(&dep.rev)
            && !sha.eq_ignore_ascii_case(&dep.rev)
        {
            return Err(format!(
                "[deps] {}: rev `{}` resolved to {sha}, refusing the mismatch",
                dep.name, dep.rev
            ));
        }
        resolved.push(ResolvedDep {
            name: dep.name.clone(),
            git: dep.git.clone(),
            rev: dep.rev.clone(),
            sha,
            path: dest,
        });
    }
    Ok(resolved)
}

/// One lock-file pin line per resolved dependency: `<name> <sha>`.
#[allow(dead_code)] // wired into a command by the integrator
pub fn lock_lines(resolved: &[ResolvedDep]) -> String {
    let mut out = String::new();
    for dep in resolved {
        out.push_str(&format!("{} {}\n", dep.name, dep.sha));
    }
    out
}

/// `uw deps [folder] [--dest <dir>]`: clone/check out every `[deps]` pin of
/// `<folder>` (default: this folder) under `<folder>/.uw-deps` (or `--dest`)
/// and print `<name> <rev> <sha>` per dependency. Exit 1 on any error.
#[allow(dead_code)] // wired into a command by the integrator
pub fn cmd(args: &[String]) -> std::process::ExitCode {
    let mut folder: Option<PathBuf> = None;
    let mut dest: Option<PathBuf> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--dest" => {
                let Some(value) = args.get(i + 1) else {
                    eprintln!("error: --dest needs a folder");
                    return std::process::ExitCode::FAILURE;
                };
                dest = Some(PathBuf::from(value));
                i += 2;
            }
            other if other.starts_with('-') => {
                eprintln!(
                    "error: unknown argument `{other}` (usage: uw deps [folder] [--dest <dir>])"
                );
                return std::process::ExitCode::FAILURE;
            }
            other => {
                if folder.is_some() {
                    eprintln!(
                        "error: unexpected argument `{other}` (usage: uw deps [folder] [--dest <dir>])"
                    );
                    return std::process::ExitCode::FAILURE;
                }
                folder = Some(PathBuf::from(other));
                i += 1;
            }
        }
    }
    let folder = folder.unwrap_or_else(|| PathBuf::from("."));
    let dest_root = dest.unwrap_or_else(|| folder.join(".uw-deps"));
    match load_deps(&folder).and_then(|deps| resolve_deps(&deps, &dest_root)) {
        Ok(resolved) => {
            for dep in &resolved {
                println!("{} {} {}", dep.name, dep.rev, dep.sha);
            }
            std::process::ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("error: {message}");
            std::process::ExitCode::FAILURE
        }
    }
}

/// A `[deps.<name>]` sub-table being collected, line by line.
struct Pending {
    name: String,
    line_no: usize,
    git: Option<String>,
    rev: Option<String>,
}

impl Pending {
    fn new(name: String, line_no: usize) -> Self {
        Pending {
            name,
            line_no,
            git: None,
            rev: None,
        }
    }

    fn set(&mut self, key: &str, value: &str, line_no: usize) -> Result<(), String> {
        let slot = match key {
            "git" => &mut self.git,
            "rev" => &mut self.rev,
            other => {
                return Err(format!(
                    "line {line_no}: [deps.{}] unknown key `{other}` (expected `git` or `rev`)",
                    self.name
                ));
            }
        };
        if slot.is_some() {
            return Err(format!(
                "line {line_no}: [deps.{}] duplicate key `{key}`",
                self.name
            ));
        }
        *slot = Some(
            parse_string(value)
                .map_err(|e| format!("line {line_no}: [deps.{}] {key} {e}", self.name))?,
        );
        Ok(())
    }

    fn finish(self) -> Result<Dep, String> {
        let where_ = format!("[deps.{}] (line {})", self.name, self.line_no);
        let git = self
            .git
            .ok_or_else(|| format!("{where_}: git is required, e.g. git = \"…\""))?;
        let rev = self.rev.ok_or_else(|| {
            format!(
                "{where_}: rev is required (a pinned rev is mandatory, for reproducible resolution)"
            )
        })?;
        let dep = Dep {
            name: self.name,
            git,
            rev,
        };
        dep.validate().map_err(|e| format!("{where_}: {e}"))?;
        Ok(dep)
    }
}

fn insert_dep(deps: &mut BTreeMap<String, Dep>, dep: Dep) -> Result<(), String> {
    if deps.insert(dep.name.clone(), dep.clone()).is_some() {
        return Err(format!("[deps] {}: duplicate dependency", dep.name));
    }
    Ok(())
}

fn validate_dep(name: &str, git: &str, rev: &str) -> Result<(), String> {
    if name.is_empty()
        || name.starts_with('-')
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return Err(format!(
            "invalid dependency name `{name}` (expected letters, digits, `_` or `-`, not starting with `-`)"
        ));
    }
    if git.trim().is_empty() {
        return Err("git is required, e.g. git = \"…\"".to_owned());
    }
    if git.starts_with('-') || git.bytes().any(|b| b < 0x20 || b == 0x7f) {
        return Err(format!(
            "invalid git source `{git}` (empty, or starting with `-`)"
        ));
    }
    if rev.trim().is_empty() {
        return Err(
            "rev is required (a pinned rev is mandatory, for reproducible resolution)".to_owned(),
        );
    }
    if rev.starts_with('-')
        || rev
            .bytes()
            .any(|b| b.is_ascii_whitespace() || b < 0x20 || b == 0x7f)
    {
        return Err(format!(
            "invalid rev `{rev}` (no leading `-`, no whitespace)"
        ));
    }
    Ok(())
}

/// Parse the `{ git = "…", rev = "…" }` inline table of one `[deps]` line.
fn parse_inline_dep(name: &str, value: &str) -> Result<Dep, String> {
    let value = value.trim();
    let inner = value
        .strip_prefix('{')
        .and_then(|rest| rest.strip_suffix('}'))
        .ok_or_else(|| "expected an inline table `{ git = \"…\", rev = \"…\" }`".to_owned())?;
    let mut git: Option<String> = None;
    let mut rev: Option<String> = None;
    for part in split_top_level(inner) {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let (key, item) = split_assignment(part)
            .ok_or_else(|| format!("expected `key = \"value\"`, got `{part}`"))?;
        let slot = match key.as_str() {
            "git" => &mut git,
            "rev" => &mut rev,
            other => return Err(format!("unknown key `{other}` (expected `git` or `rev`)")),
        };
        if slot.is_some() {
            return Err(format!("duplicate key `{key}`"));
        }
        *slot = Some(parse_string(&item)?);
    }
    let git = git.ok_or_else(|| "git is required, e.g. { git = \"…\", rev = \"…\" }".to_owned())?;
    let rev = rev.ok_or_else(|| {
        "rev is required (a pinned rev is mandatory, for reproducible resolution)".to_owned()
    })?;
    let dep = Dep {
        name: name.to_owned(),
        git,
        rev,
    };
    dep.validate()?;
    Ok(dep)
}

/// Split `key = value` at the first `=` outside any quoted string.
fn split_assignment(line: &str) -> Option<(String, String)> {
    let bytes = line.as_bytes();
    let mut quote: Option<u8> = None;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        match quote {
            Some(b'"') if b == b'\\' => i += 1,
            Some(q) if b == q => quote = None,
            None if b == b'"' || b == b'\'' => quote = Some(b),
            None if b == b'=' => {
                return Some((line[..i].trim().to_owned(), line[i + 1..].trim().to_owned()));
            }
            _ => {}
        }
        i += 1;
    }
    None
}

/// Split an inline table body on commas that sit outside quoted strings.
fn split_top_level(inner: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut quote: Option<u8> = None;
    let mut escaped = false;
    for ch in inner.chars() {
        match quote {
            Some(b'"') => {
                current.push(ch);
                if escaped {
                    escaped = false;
                } else if ch == '\\' {
                    escaped = true;
                } else if ch == '"' {
                    quote = None;
                }
            }
            Some(q) if ch as u32 == u32::from(q) => {
                current.push(ch);
                quote = None;
            }
            Some(_) => current.push(ch),
            None if ch == '"' || ch == '\'' => {
                current.push(ch);
                quote = Some(ch as u8);
            }
            None if ch == ',' => parts.push(std::mem::take(&mut current)),
            None => current.push(ch),
        }
    }
    parts.push(current);
    parts
}

/// Cut a `#` comment that sits outside any quoted string.
fn strip_comment(line: &str) -> &str {
    let bytes = line.as_bytes();
    let mut quote: Option<u8> = None;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        match quote {
            Some(b'"') if b == b'\\' => i += 1,
            Some(q) if b == q => quote = None,
            None if b == b'"' || b == b'\'' => quote = Some(b),
            None if b == b'#' => return line[..i].trim_end(),
            _ => {}
        }
        i += 1;
    }
    line
}

/// A bare TOML key (letters, digits, `_`, `-`) or a quoted one, unquoted.
fn parse_key(text: &str) -> Option<String> {
    let text = text.trim();
    if !text.is_empty()
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return Some(text.to_owned());
    }
    parse_string(text).ok()
}

/// One TOML string value, basic (`"…"` with escapes) or literal (`'…'`),
/// and nothing after it but whitespace.
fn parse_string(text: &str) -> Result<String, String> {
    let text = text.trim();
    if let Some(rest) = text.strip_prefix('"') {
        let mut out = String::new();
        let mut chars = rest.chars();
        loop {
            match chars.next() {
                None => return Err("unterminated string".to_owned()),
                Some('"') => break,
                Some('\\') => match chars.next() {
                    Some('"') => out.push('"'),
                    Some('\\') => out.push('\\'),
                    Some('n') => out.push('\n'),
                    Some('r') => out.push('\r'),
                    Some('t') => out.push('\t'),
                    Some('b') => out.push('\u{8}'),
                    Some('f') => out.push('\u{c}'),
                    Some(kind @ ('u' | 'U')) => {
                        let digits = if kind == 'u' { 4 } else { 8 };
                        let hex: String = chars.by_ref().take(digits).collect();
                        let code = u32::from_str_radix(&hex, 16)
                            .ok()
                            .and_then(char::from_u32)
                            .ok_or_else(|| format!("invalid escape `\\{kind}{hex}`"))?;
                        out.push(code);
                    }
                    Some(other) => return Err(format!("invalid escape `\\{other}`")),
                    None => return Err("unterminated string".to_owned()),
                },
                Some(ch) => out.push(ch),
            }
        }
        if chars.as_str().trim().is_empty() {
            Ok(out)
        } else {
            Err(format!(
                "unexpected text after string: `{}`",
                chars.as_str().trim()
            ))
        }
    } else if let Some(rest) = text.strip_prefix('\'') {
        let end = rest
            .find('\'')
            .ok_or_else(|| "unterminated string".to_owned())?;
        if !rest[end + 1..].trim().is_empty() {
            return Err(format!(
                "unexpected text after string: `{}`",
                rest[end + 1..].trim()
            ));
        }
        Ok(rest[..end].to_owned())
    } else {
        Err(format!("must be a quoted string, got `{text}`"))
    }
}

fn is_full_sha(text: &str) -> bool {
    (text.len() == 40 || text.len() == 64) && text.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Clone `dep.git` into `dest` when it is not a clone yet; refuse a non-empty
/// non-clone folder instead of overwriting anything in it.
fn ensure_clone(dep: &Dep, dest: &Path) -> Result<(), String> {
    if dest.join(".git").exists() {
        return Ok(());
    }
    if dest.exists() {
        let is_empty_dir = dest.is_dir()
            && std::fs::read_dir(dest)
                .map(|mut entries| entries.next().is_none())
                .unwrap_or(false);
        if !is_empty_dir {
            return Err(format!(
                "[deps] {}: {} exists and is not a git clone, refusing to overwrite it",
                dep.name,
                dest.display()
            ));
        }
    }
    run_git(&[
        OsStr::new("clone"),
        OsStr::new("--quiet"),
        OsStr::new(&dep.git),
        dest.as_os_str(),
    ])
    .map_err(|e| format!("[deps] {}: cloning `{}` failed: {e}", dep.name, dep.git))?;
    Ok(())
}

/// Run one `git` command (argv only, never a shell); Ok(stdout) on success.
fn run_git(args: &[&OsStr]) -> Result<String, String> {
    let output = Command::new("git")
        .args(args)
        .output()
        .map_err(|e| format!("running git failed: {e}"))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let args_text: Vec<String> = args
            .iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        Err(format!("git {}: {}", args_text.join(" "), stderr.trim()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(tag: &str) -> Self {
            let n = COUNTER.fetch_add(1, Ordering::SeqCst);
            let path = std::env::temp_dir()
                .join(format!("uw-deps-sal-e13-{tag}-{}-{n}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).unwrap();
            TempDir(path)
        }
        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn git(dir: &Path, args: &[&str]) -> String {
        let output = Command::new("git")
            .args(args)
            .current_dir(dir)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8_lossy(&output.stdout).trim().to_owned()
    }

    /// A local git fixture with two commits (`file.txt` = "v1", then "v2");
    /// returns the two commit SHAs in order.
    fn fixture_repo(dir: &Path) -> (String, String) {
        git(dir, &["init", "--quiet"]);
        std::fs::write(dir.join("file.txt"), "v1\n").unwrap();
        git(dir, &["add", "."]);
        git(
            dir,
            &[
                "-c",
                "user.email=t@example.invalid",
                "-c",
                "user.name=t",
                "commit",
                "--quiet",
                "-m",
                "v1",
            ],
        );
        let sha1 = git(dir, &["rev-parse", "HEAD"]);
        std::fs::write(dir.join("file.txt"), "v2\n").unwrap();
        git(dir, &["add", "."]);
        git(
            dir,
            &[
                "-c",
                "user.email=t@example.invalid",
                "-c",
                "user.name=t",
                "commit",
                "--quiet",
                "-m",
                "v2",
            ],
        );
        let sha2 = git(dir, &["rev-parse", "HEAD"]);
        (sha1, sha2)
    }

    /// `file.txt` of a resolved clone, with the checkout's line endings
    /// (git may check out CRLF on Windows) normalized away.
    fn lib_file(clone_dir: &Path) -> String {
        std::fs::read_to_string(clone_dir.join("file.txt"))
            .unwrap()
            .replace("\r\n", "\n")
    }

    #[test]
    fn deps_parse_inline_table_any_key_order() {
        let deps = parse_deps(
            "[deps]\nmerchant_lib = { rev = \"abc123\", git = \"https://example.invalid/m.git\" } # pinned\n",
        )
        .unwrap();
        assert_eq!(
            deps,
            vec![Dep {
                name: "merchant_lib".to_owned(),
                git: "https://example.invalid/m.git".to_owned(),
                rev: "abc123".to_owned(),
            }]
        );
    }

    #[test]
    fn deps_parse_subtable_form() {
        let deps = parse_deps(
            "[deps.pilot_lib]\ngit = \"https://example.invalid/p.git\"\nrev = \"v1.2.0\"\n\n[languages.tr]\nstrip_suffix = \" Şehri\"\n",
        )
        .unwrap();
        assert_eq!(deps.len(), 1);
        assert_eq!(deps[0].name, "pilot_lib");
        assert_eq!(deps[0].rev, "v1.2.0");
    }

    #[test]
    fn deps_missing_rev_is_a_hard_error() {
        // The SAL-E13 contract: no rev, no resolution — checked three ways.
        let inline = parse_deps("[deps]\nfree_lib = { git = \"https://example.invalid/f.git\" }\n")
            .unwrap_err();
        assert!(inline.contains("free_lib"), "error names the dep: {inline}");
        assert!(
            inline.contains("rev is required"),
            "error names the missing rev: {inline}"
        );

        let empty = parse_deps(
            "[deps]\nfree_lib = { git = \"https://example.invalid/f.git\", rev = \"\" }\n",
        )
        .unwrap_err();
        assert!(
            empty.contains("rev is required"),
            "empty rev counts as missing: {empty}"
        );

        let subtable =
            parse_deps("[deps.free_lib]\ngit = \"https://example.invalid/f.git\"\n").unwrap_err();
        assert!(
            subtable.contains("free_lib") && subtable.contains("rev is required"),
            "{subtable}"
        );
    }

    #[test]
    fn deps_missing_rev_programmatic_is_a_hard_error() {
        // Even a Dep built in code (never parsed) cannot resolve unpinned.
        let tmp = TempDir::new("progrev");
        let dest_root = tmp.path().join("vendor");
        let deps = vec![Dep {
            name: "free_lib".to_owned(),
            git: "https://example.invalid/f.git".to_owned(),
            rev: String::new(),
        }];
        let err = resolve_deps(&deps, &dest_root).unwrap_err();
        assert!(err.contains("rev is required"), "{err}");
        assert!(!dest_root.join("free_lib").exists(), "nothing was cloned");
    }

    #[test]
    fn deps_missing_git_and_unknown_key_are_hard_errors() {
        let no_git = parse_deps("[deps]\nx_lib = { rev = \"abc\" }\n").unwrap_err();
        assert!(no_git.contains("git is required"), "{no_git}");

        let branch =
            parse_deps("[deps]\nx_lib = { git = \"g\", rev = \"abc\", branch = \"main\" }\n")
                .unwrap_err();
        assert!(branch.contains("unknown key `branch`"), "{branch}");

        let dash_rev =
            parse_deps("[deps]\nx_lib = { git = \"g\", rev = \"--upload-pack=touch pwned\" }\n")
                .unwrap_err();
        assert!(dash_rev.contains("invalid rev"), "{dash_rev}");
    }

    #[test]
    fn deps_no_section_and_no_file_are_empty() {
        assert_eq!(
            parse_deps("base = \"native\"\n[languages.tr]\nstrip_suffix = \" Şehri\"\n").unwrap(),
            vec![]
        );
        let tmp = TempDir::new("nofile");
        assert_eq!(load_deps(tmp.path()).unwrap(), vec![]);
    }

    #[test]
    fn deps_duplicate_name_is_a_hard_error() {
        let err = parse_deps(
            "[deps]\nsame = { git = \"g1\", rev = \"r1\" }\nsame = { git = \"g2\", rev = \"r2\" }\n",
        )
        .unwrap_err();
        // TOML itself rejects a repeated key; our parser must too, never last-wins.
        assert!(err.contains("duplicate"), "{err}");
    }

    #[test]
    fn deps_resolve_local_fixture_pins_the_rev() {
        let fixture = TempDir::new("fixture");
        let (sha1, sha2) = fixture_repo(fixture.path());
        // Tag the first commit, not HEAD.
        git(fixture.path(), &["tag", "v-one", &sha1]);

        let tmp = TempDir::new("pin");
        let source = fixture.path().to_string_lossy().into_owned();

        // Rev = the first SHA: the clone must carry v1, not today's HEAD.
        let deps = vec![Dep {
            name: "pinned_lib".to_owned(),
            git: source.clone(),
            rev: sha1.clone(),
        }];
        let resolved = resolve_deps(&deps, tmp.path()).unwrap();
        assert_eq!(resolved[0].sha, sha1);
        assert_eq!(lib_file(&tmp.path().join("pinned_lib")), "v1\n");
        assert_eq!(lock_lines(&resolved), format!("pinned_lib {sha1}\n"));

        // Re-resolving the same clone to the second rev flips the checkout.
        let deps2 = vec![Dep {
            name: "pinned_lib".to_owned(),
            git: source.clone(),
            rev: sha2.clone(),
        }];
        let resolved2 = resolve_deps(&deps2, tmp.path()).unwrap();
        assert_eq!(resolved2[0].sha, sha2);
        assert_eq!(lib_file(&tmp.path().join("pinned_lib")), "v2\n");

        // A tag rev resolves to the commit it points at.
        let deps3 = vec![Dep {
            name: "tagged_lib".to_owned(),
            git: source,
            rev: "v-one".to_owned(),
        }];
        let resolved3 = resolve_deps(&deps3, tmp.path()).unwrap();
        assert_eq!(resolved3[0].sha, sha1);
    }

    #[test]
    fn deps_resolve_refuses_a_non_clone_folder() {
        let fixture = TempDir::new("fixture2");
        let (sha1, _) = fixture_repo(fixture.path());
        let tmp = TempDir::new("refuse");
        std::fs::create_dir_all(tmp.path().join("user_lib")).unwrap();
        std::fs::write(tmp.path().join("user_lib/keep.txt"), "mine\n").unwrap();
        let deps = vec![Dep {
            name: "user_lib".to_owned(),
            git: fixture.path().to_string_lossy().into_owned(),
            rev: sha1,
        }];
        let err = resolve_deps(&deps, tmp.path()).unwrap_err();
        assert!(err.contains("refusing to overwrite"), "{err}");
        assert_eq!(
            std::fs::read_to_string(tmp.path().join("user_lib/keep.txt")).unwrap(),
            "mine\n",
            "the user's folder is untouched"
        );
    }
}
