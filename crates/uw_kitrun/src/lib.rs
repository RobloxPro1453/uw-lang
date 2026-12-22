//! Staging copy of the Module System kit and the kit's own build steps.
//!
//! The kit folder is never written. [`stage`] makes a fresh copy in a staging folder (bytecode
//! caches left out, optionally without the kit's `ID_*.py`, optionally with an overlay copied on
//! top), points `export_dir` at `<staging>/out/`, and [`run_steps`] runs the `process_*` steps one
//! by one with Python 2.7 (`-B -E -s`) in the order `build_module.bat` lists them. The bat itself
//! is never called.
//!
//! This is the Rust port of `py/kitrun.py` (Faz 0 reference); `kit_hash` and the output hashes
//! must stay identical to it, because `kit-meta/native.baseline.json` was written by it.
//!
//! Safety: staging folders are deleted and rebuilt on every run, so [`stage`] only deletes a
//! folder that is empty or carries the [`STAGING_MARKER`] file it wrote itself, and refuses any
//! staging folder that is inside the kit or contains it.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Python 2.7 used by the kit on the build machine.
pub const DEFAULT_PYTHON27: &str = r"C:\Python27\python.exe";

/// Environment variable that overrides [`DEFAULT_PYTHON27`] (another machine's Python 2.7).
pub const PYTHON27_ENV: &str = "UW_PYTHON27";

/// Environment variable that makes the kit runner print per-phase timings to stderr on every
/// `stage`/`run_steps`/`build` call (`UW_TIMINGS=1`). Unset, blank, `0` or `false`: no output.
pub const TIMINGS_ENV: &str = "UW_TIMINGS";

/// Environment variable that turns the kit-run cache off (`UW_NO_CACHE=1`). The library-level
/// equivalent of a `--no-cache` switch: unset, blank, `0`, `false`, `no` or `off` keeps the cache.
pub const NO_CACHE_ENV: &str = "UW_NO_CACHE";

/// Environment variable that overrides the cache folder ([`default_cache_dir`]).
pub const CACHE_DIR_ENV: &str = "UW_KITRUN_CACHE";

/// Version of the cache entry layout and key derivation. Bump it whenever the stored state or the
/// key inputs change, so old entries are never mistaken for current ones.
const CACHE_FORMAT: u32 = 1;

/// How many kit-run entries are kept in the cache folder; older ones are pruned after a store.
const MAX_CACHE_ENTRIES: usize = 4;

static CACHE_TMP_SEQ: AtomicU64 = AtomicU64::new(0);

/// Whether `UW_TIMINGS` enables timing output, over an explicit environment value (keeps the
/// tests from mutating the process environment, which other tests share).
pub fn timings_enabled_from(value: Option<std::ffi::OsString>) -> bool {
    match value.map(|v| v.to_string_lossy().trim().to_owned()) {
        Some(v) => !v.is_empty() && v != "0" && !v.eq_ignore_ascii_case("false"),
        None => false,
    }
}

fn timings_enabled() -> bool {
    timings_enabled_from(std::env::var_os(TIMINGS_ENV))
}

fn timing_line(label: &str, seconds: f64) -> String {
    format!("[uw_kitrun timing] {label}: {seconds:.3} s")
}

fn emit_timing(label: &str, seconds: f64) {
    eprintln!("{}", timing_line(label, seconds));
}

/// The Python 2.7 to run the kit with: `$UW_PYTHON27` when set and non-blank, else
/// [`DEFAULT_PYTHON27`]. Read at call time, so tests and front-ends can point it elsewhere.
pub fn python27() -> PathBuf {
    python27_from(std::env::var_os(PYTHON27_ENV))
}

/// [`python27`] over an explicit environment value (keeps the tests from mutating the
/// process environment, which other tests share).
pub fn python27_from(value: Option<std::ffi::OsString>) -> PathBuf {
    match value.map(|v| v.to_string_lossy().trim().to_owned()) {
        Some(v) if !v.is_empty() => PathBuf::from(v),
        _ => PathBuf::from(DEFAULT_PYTHON27),
    }
}

/// File written into every staging folder; only folders carrying it are ever deleted.
pub const STAGING_MARKER: &str = ".uw-staging";

/// Words that mark a kit output line as a problem (case-insensitive). Kept broad on purpose: the
/// baseline records them all, and Native prints none.
const PROBLEM_WORDS: [&str; 7] = [
    "error",
    "warning",
    "exception",
    "traceback",
    "unable",
    "not found",
    "invalid",
];

/// What to put into a staging folder.
#[derive(Debug, Clone)]
pub struct StageOptions {
    /// The kit folder (read only).
    pub kit: PathBuf,
    /// The staging folder; deleted and rebuilt.
    pub staging: PathBuf,
    /// Leave the kit's `ID_*.py` files out (build staging: UW writes its own).
    pub no_ids: bool,
    /// Folder whose files are copied over the kit copy (wrappers, `native_module_*.py` …).
    pub overlay: Option<PathBuf>,
    /// The order of global variables and quick strings an earlier build gave out (see [`Kept`]).
    pub kept: Kept,
}

/// What an earlier build numbered and saved games depend on: the kit numbers global variables
/// (`variables.txt`) and quick strings (`quick_strings.txt`) by first use, and a saved game keeps
/// those numbers. A new `"@text"` or `$global` used early in the build would push every later one up
/// by one, so an old save shows the neighbouring text. Given the earlier lists, the build starts
/// from them and only appends: old numbers stay, new ones go at the end.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Kept {
    /// An earlier `out/variables.txt` (one name per line).
    pub variables: Option<String>,
    /// An earlier `out/quick_strings.txt` (count line, then `id text` lines).
    pub quick_strings: Option<String>,
}

/// Preserves every previously kept variable in its existing order, then appends any kit seed names
/// that were absent from `kept` so existing saved-game indices never shift.
pub fn merge_variables(kit_seed: &str, kept: &str) -> String {
    let mut seen = std::collections::HashSet::new();
    let mut out = String::new();
    for line in kept.lines().chain(kit_seed.lines()) {
        let name = line.trim();
        if !name.is_empty() && seen.insert(name.to_owned()) {
            out.push_str(name);
            out.push('\n');
        }
    }
    out
}

/// `quick_strings.txt` text for the kit's loader from kept lines (bad lines are dropped: the loader
/// keeps only `id text` pairs, so a count from them is the count it will see).
pub fn quick_strings_seed(kept: &str) -> String {
    let lines: Vec<&str> = kept
        .lines()
        .skip(1)
        .map(str::trim)
        .filter(|l| !l.is_empty() && l.split(' ').count() == 2)
        .collect();
    let mut out = format!("{}\n", lines.len());
    for l in lines {
        out.push_str(l);
        out.push('\n');
    }
    out
}

/// One `process_*` step's result.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StepResult {
    pub step: String,
    /// Process exit code; `-1` when the process was killed by a signal.
    pub exit: i32,
    pub seconds: f64,
    pub stdout: String,
    pub stderr: String,
    /// Output lines that contain a problem word.
    pub problems: Vec<String>,
}

/// An output file of the kit build.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutputFile {
    pub bytes: u64,
    pub sha256: String,
}

/// Everything a kit run produced; written as `<staging>/report.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Report {
    pub kit_hash: String,
    pub no_ids: bool,
    pub overlay: Option<String>,
    pub steps: Vec<StepResult>,
    pub failed_steps: Vec<String>,
    pub total_seconds: f64,
    pub outputs: BTreeMap<String, OutputFile>,
}

/// Errors of staging and running the kit.
#[derive(Debug)]
pub enum Error {
    Io { path: PathBuf, source: io::Error },
    /// The staging folder is inside the kit, or the kit is inside it.
    StagingOverlapsKit { kit: PathBuf, staging: PathBuf },
    /// The staging folder exists, is not empty and was not made by `stage`.
    NotAStagingFolder(PathBuf),
    /// `build_module.bat` lists no `process_*.py` step.
    NoSteps(PathBuf),
    Json(serde_json::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io { path, source } => write!(f, "{}: {source}", path.display()),
            Error::StagingOverlapsKit { kit, staging } => write!(
                f,
                "staging folder {} overlaps the kit folder {}; the kit is never written",
                staging.display(),
                kit.display()
            ),
            Error::NotAStagingFolder(p) => write!(
                f,
                "{} exists and is not a uw staging folder (no {STAGING_MARKER}); refusing to delete it",
                p.display()
            ),
            Error::NoSteps(p) => write!(f, "{} lists no process_*.py step", p.display()),
            Error::Json(e) => write!(f, "report JSON: {e}"),
        }
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;

fn io_err(path: &Path) -> impl FnOnce(io::Error) -> Error + '_ {
    move |source| Error::Io { path: path.to_path_buf(), source }
}

/// The kit's files, relative and `/`-separated, without `__pycache__` folders and `*.pyc` files.
/// Order: a folder's files (sorted), then its sub-folders (sorted), depth first — the same order
/// as `py/kitrun.py`, which `kit_hash` depends on.
pub fn kit_files(kit: &Path) -> Result<Vec<String>> {
    let mut out = Vec::new();
    walk(kit, "", &mut out)?;
    Ok(out)
}

fn walk(dir: &Path, rel: &str, out: &mut Vec<String>) -> Result<()> {
    let mut files = Vec::new();
    let mut dirs = Vec::new();
    for entry in fs::read_dir(dir).map_err(io_err(dir))? {
        let entry = entry.map_err(io_err(dir))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let kind = entry.file_type().map_err(io_err(&entry.path()))?;
        if kind.is_dir() {
            if name != "__pycache__" && name != ".git" {
                dirs.push(name);
            }
        } else if !name.ends_with(".pyc") {
            files.push(name);
        }
    }
    files.sort();
    dirs.sort();
    for f in files {
        out.push(format!("{rel}{f}"));
    }
    for d in dirs {
        walk(&dir.join(&d), &format!("{rel}{d}/"), out)?;
    }
    Ok(())
}

/// sha256 of a file, lowercase hex.
pub fn sha256_file(path: &Path) -> Result<String> {
    let mut file = fs::File::open(path).map_err(io_err(path))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = file.read(&mut buf).map_err(io_err(path))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex(&hasher.finalize()))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Hash of every kit file except `module_info.py` (it only holds the user's export path).
pub fn kit_hash(kit: &Path) -> Result<String> {
    let mut hasher = Sha256::new();
    for rel in kit_files(kit)? {
        if rel == "module_info.py" {
            continue;
        }
        let file_hash = sha256_file(&kit.join(&rel))?;
        hasher.update(rel.as_bytes());
        hasher.update(b"\0");
        hasher.update(file_hash.as_bytes());
        hasher.update(b"\n");
    }
    Ok(hex(&hasher.finalize()))
}

/// The `process_*.py` steps of `build_module.bat`, in order (`python.exe <step>` lines).
pub fn steps_from_bat(kit: &Path) -> Result<Vec<String>> {
    let path = kit.join("build_module.bat");
    let bytes = fs::read(&path).map_err(io_err(&path))?;
    let steps = parse_bat_steps(&latin1(&bytes));
    if steps.is_empty() {
        return Err(Error::NoSteps(path));
    }
    Ok(steps)
}

/// Finds every `python[.exe] <ws> process_<word>.py` (case-insensitive), skipping `rem`/`::` comments.
fn parse_bat_steps(text: &str) -> Vec<String> {
    let mut steps = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        let lower = trimmed.to_ascii_lowercase();
        if lower.starts_with("rem ") || lower == "rem" || lower.starts_with("::") {
            continue;
        }
        let bytes = trimmed.as_bytes();
        let mut from = 0;
        while let Some(found) = lower[from..].find("python") {
            let start = from + found;
            let mut i = start + "python".len();
            if lower[i..].starts_with(".exe") {
                i += ".exe".len();
            }
            from = i;
            let before_ok = start == 0
                || matches!(bytes[start - 1], b'\\' | b'/' | b' ' | b'\t' | b'"' | b'@');
            if !before_ok {
                continue;
            }
            if i < bytes.len() && bytes[i] == b'"' {
                i += 1;
            }
            let ws_start = i;
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i == ws_start || !lower[i..].starts_with("process_") {
                continue;
            }
            let name_start = i;
            i += "process_".len();
            let word_start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            if i > word_start && lower[i..].starts_with(".py") {
                steps.push(trimmed[name_start..i + 3].to_string());
                from = i + 3;
            }
        }
    }
    steps
}

fn latin1(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| b as char).collect()
}

/// Back to bytes for text that came from [`latin1`] (a char above U+00FF becomes `?`).
pub fn to_latin1(text: &str) -> Vec<u8> {
    text.chars().map(|c| if (c as u32) < 256 { c as u8 } else { b'?' }).collect()
}

/// Reads a kit text file the way [`build`] does (bytes as Latin-1), for keeping it as [`Kept`].
pub fn read_latin1(path: &Path) -> Option<String> {
    fs::read(path).ok().map(|b| latin1(&b))
}

/// Writes text that came from [`read_latin1`] back as the same bytes.
pub fn write_latin1(path: &Path, text: &str) -> io::Result<()> {
    fs::write(path, to_latin1(text))
}

fn absolute(p: &Path) -> Result<PathBuf> {
    std::path::absolute(p).map_err(io_err(p))
}

/// Normalised path text for overlap checks: `/`, no trailing `/`, lowercase on Windows.
fn path_key(p: &Path) -> String {
    let s = p.to_string_lossy().replace('\\', "/");
    let s = s.trim_end_matches('/').to_string();
    if cfg!(windows) { s.to_lowercase() } else { s }
}

fn inside(child: &str, parent: &str) -> bool {
    child == parent || child.starts_with(&format!("{parent}/"))
}

/// Deletes `staging` only when it is empty or carries [`STAGING_MARKER`].
fn clear_staging(staging: &Path) -> Result<()> {
    if !staging.exists() {
        return Ok(());
    }
    let marker = staging.join(STAGING_MARKER).is_file();
    let empty = fs::read_dir(staging).map_err(io_err(staging))?.next().is_none();
    if !marker && !empty {
        return Err(Error::NotAStagingFolder(staging.to_path_buf()));
    }
    fs::remove_dir_all(staging).map_err(io_err(staging))
}

fn copy_file(src: &Path, dst: &Path) -> Result<()> {
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent).map_err(io_err(parent))?;
    }
    fs::copy(src, dst).map_err(io_err(src))?;
    Ok(())
}

fn copy_tree(src: &Path, dst: &Path) -> Result<()> {
    for entry in fs::read_dir(src).map_err(io_err(src))? {
        let entry = entry.map_err(io_err(src))?;
        let path = entry.path();
        let target = dst.join(entry.file_name());
        if entry.file_type().map_err(io_err(&path))?.is_dir() {
            copy_tree(&path, &target)?;
        } else {
            copy_file(&path, &target)?;
        }
    }
    Ok(())
}

/// Builds a fresh staging copy and returns its `out/` folder (the kit's `export_dir`).
pub fn stage(opts: &StageOptions) -> Result<PathBuf> {
    let timings = timings_enabled();
    let t0 = Instant::now();
    let kit = absolute(&opts.kit)?;
    let staging = absolute(&opts.staging)?;
    let (k, s) = (path_key(&kit), path_key(&staging));
    if inside(&s, &k) || inside(&k, &s) {
        return Err(Error::StagingOverlapsKit { kit, staging });
    }
    clear_staging(&staging)?;
    let cleared = t0.elapsed();
    let t_copy = Instant::now();
    fs::create_dir_all(&staging).map_err(io_err(&staging))?;
    fs::write(staging.join(STAGING_MARKER), b"made by uw_kitrun; deleted on every build\n")
        .map_err(io_err(&staging))?;

    for rel in kit_files(&kit)? {
        let name = rel.rsplit('/').next().unwrap_or(&rel);
        if opts.no_ids && name.starts_with("ID_") && name.ends_with(".py") {
            continue;
        }
        copy_file(&kit.join(&rel), &staging.join(&rel))?;
    }
    let copied = t_copy.elapsed();
    let t_overlay = Instant::now();
    if let Some(overlay) = &opts.overlay {
        copy_tree(overlay, &staging)?;
    }
    let overlaid = t_overlay.elapsed();
    let t_finish = Instant::now();
    if let Some(kept) = &opts.kept.variables {
        let seed_path = staging.join("variables.txt");
        let seed = fs::read(&seed_path).map(|b| latin1(&b)).unwrap_or_default();
        fs::write(&seed_path, to_latin1(&merge_variables(&seed, kept))).map_err(io_err(&seed_path))?;
    }

    let out_dir = staging.join("out");
    fs::create_dir_all(&out_dir).map_err(io_err(&out_dir))?;
    let export = format!("{}/", out_dir.to_string_lossy().replace('\\', "/"));
    let info = staging.join("module_info.py");
    fs::write(&info, format!("# written by uw kitrun\nexport_dir = \"{export}\"\n"))
        .map_err(io_err(&info))?;
    let finished = t_finish.elapsed();
    if timings {
        emit_timing("stage.clear", cleared.as_secs_f64());
        emit_timing("stage.kit_copy", copied.as_secs_f64());
        if opts.overlay.is_some() {
            emit_timing("stage.overlay", overlaid.as_secs_f64());
        }
        emit_timing("stage.finish", finished.as_secs_f64());
        emit_timing("stage.total", t0.elapsed().as_secs_f64());
    }
    Ok(out_dir)
}

fn problem_lines(stdout: &str, stderr: &str) -> Vec<String> {
    format!("{stdout}\n{stderr}")
        .lines()
        .filter(|line| {
            let l = line.to_lowercase();
            PROBLEM_WORDS.iter().any(|w| l.contains(w))
        })
        .map(str::to_string)
        .collect()
}

/// Runs each step as `<python> -B -E -s <step>` in `staging`, with every `PYTHON*` environment
/// variable removed. A failing step does not stop the run; the report lists it.
pub fn run_steps(staging: &Path, steps: &[String], python: &Path) -> Result<Vec<StepResult>> {
    let mut results = Vec::with_capacity(steps.len());
    let timings = timings_enabled();
    for step in steps {
        let mut cmd = Command::new(python);
        cmd.args(["-B", "-E", "-s", step]).current_dir(staging);
        for (key, _) in std::env::vars_os() {
            if key.to_string_lossy().to_uppercase().starts_with("PYTHON") {
                cmd.env_remove(&key);
            }
        }
        let t0 = Instant::now();
        let out = cmd.output().map_err(io_err(python))?;
        let seconds = (t0.elapsed().as_secs_f64() * 1000.0).round() / 1000.0;
        if timings {
            emit_timing(&format!("step.{step}"), seconds);
        }
        let stdout = latin1(&out.stdout).replace("\r\n", "\n");
        let stderr = latin1(&out.stderr).replace("\r\n", "\n");
        results.push(StepResult {
            step: step.clone(),
            exit: out.status.code().unwrap_or(-1),
            seconds,
            problems: problem_lines(&stdout, &stderr),
            stdout,
            stderr,
        });
    }
    Ok(results)
}

/// Every file under `out_dir` with its size and sha256, keyed by `/`-separated relative path.
pub fn outputs(out_dir: &Path) -> Result<BTreeMap<String, OutputFile>> {
    let mut map = BTreeMap::new();
    for rel in all_files(out_dir, "")? {
        let path = out_dir.join(&rel);
        let bytes = fs::metadata(&path).map_err(io_err(&path))?.len();
        map.insert(rel, OutputFile { bytes, sha256: sha256_file(&path)? });
    }
    Ok(map)
}

fn all_files(dir: &Path, rel: &str) -> Result<Vec<String>> {
    let mut out = Vec::new();
    for entry in fs::read_dir(dir).map_err(io_err(dir))? {
        let entry = entry.map_err(io_err(dir))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if entry.file_type().map_err(io_err(&entry.path()))?.is_dir() {
            out.extend(all_files(&entry.path(), &format!("{rel}{name}/"))?);
        } else {
            out.push(format!("{rel}{name}"));
        }
    }
    Ok(out)
}

/// Cache policy for [`build_with_cache`]. [`build`] takes it from the environment
/// ([`CacheOptions::from_env`]): enabled unless `UW_NO_CACHE` asks for a full build, folder from
/// `UW_KITRUN_CACHE` or [`default_cache_dir`]. A caller that wants a `--no-cache` switch passes
/// `CacheOptions { enabled: false, .. }`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheOptions {
    pub enabled: bool,
    /// Cache folder; `None` uses [`default_cache_dir`].
    pub dir: Option<PathBuf>,
}

impl Default for CacheOptions {
    fn default() -> Self {
        Self { enabled: true, dir: None }
    }
}

impl CacheOptions {
    pub fn no_cache() -> Self {
        Self { enabled: false, dir: None }
    }

    pub fn from_env() -> Self {
        Self {
            enabled: !cache_disabled_from(std::env::var_os(NO_CACHE_ENV)),
            dir: std::env::var_os(CACHE_DIR_ENV)
                .filter(|v| !v.to_string_lossy().trim().is_empty())
                .map(PathBuf::from),
        }
    }
}

/// Whether `UW_NO_CACHE` asks for a full (uncached) build over an explicit environment value.
pub fn cache_disabled_from(value: Option<std::ffi::OsString>) -> bool {
    match value.map(|v| v.to_string_lossy().trim().to_owned()) {
        Some(v) => {
            !v.is_empty()
                && v != "0"
                && !v.eq_ignore_ascii_case("false")
                && !v.eq_ignore_ascii_case("no")
                && !v.eq_ignore_ascii_case("off")
        }
        None => false,
    }
}

/// Default kit-run cache folder: `$UW_KITRUN_CACHE`, else `$UW_HOME/cache/kitrun`, else
/// `%LOCALAPPDATA%/uw/cache/kitrun` on Windows (`$XDG_CACHE_HOME/uw/kitrun` or
/// `~/.cache/uw/kitrun` elsewhere), else the temp folder. Never inside the project tree.
pub fn default_cache_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os(CACHE_DIR_ENV)
        && !dir.to_string_lossy().trim().is_empty() {
            return PathBuf::from(dir);
        }
    if let Some(home) = std::env::var_os("UW_HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(home).join("cache").join("kitrun");
    }
    #[cfg(windows)]
    if let Some(local) = std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()) {
        return PathBuf::from(local).join("uw").join("cache").join("kitrun");
    }
    if let Some(xdg) = std::env::var_os("XDG_CACHE_HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(xdg).join("uw").join("kitrun");
    }
    if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).filter(|v| !v.is_empty()) {
        return PathBuf::from(home).join(".cache").join("uw").join("kitrun");
    }
    std::env::temp_dir().join("uw-kitrun-cache")
}

/// sha256 of bytes, lowercase hex.
pub fn sha256_bytes(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex(&hasher.finalize())
}

fn round_ms(elapsed: std::time::Duration) -> f64 {
    (elapsed.as_secs_f64() * 1000.0).round() / 1000.0
}

fn hash_field(hasher: &mut Sha256, name: &str, value: &str) {
    hasher.update(name.as_bytes());
    hasher.update(b"\0");
    // A uw_core test includes this file with a stand-in hasher that takes a slice.
    #[allow(clippy::needless_borrows_for_generic_args)]
    hasher.update(&(value.len() as u64).to_le_bytes());
    hasher.update(value.as_bytes());
    hasher.update(b"\n");
}

fn remove_python_env(cmd: &mut Command) {
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().to_uppercase().starts_with("PYTHON") {
            cmd.env_remove(&key);
        }
    }
}

/// The Python 2.7 executable's identity for the cache key: absolute path, file hash, and what it
/// reports for `sys.version`/`sys.platform`. `None` (no cache) when it cannot be run.
fn python_identity(python: &Path) -> Option<(String, String)> {
    let path = absolute(python).ok()?;
    let path_text = path.to_string_lossy().into_owned();
    let file_hash = sha256_file(&path).ok()?;
    let mut cmd = Command::new(&path);
    cmd.args([
        "-B",
        "-E",
        "-s",
        "-c",
        "import sys; print(sys.version.replace('\\n', ' ')); print(sys.platform)",
    ]);
    remove_python_env(&mut cmd);
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    let reported = latin1(&out.stdout).replace("\r\n", "\n").trim().to_owned();
    if reported.is_empty() {
        return None;
    }
    Some((path_text, format!("{file_hash}|{reported}")))
}

fn overlay_files(dir: &Path, rel: &str, out: &mut Vec<String>) -> Result<()> {
    let mut files = Vec::new();
    let mut dirs = Vec::new();
    for entry in fs::read_dir(dir).map_err(io_err(dir))? {
        let entry = entry.map_err(io_err(dir))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let kind = entry.file_type().map_err(io_err(&entry.path()))?;
        if kind.is_dir() {
            dirs.push(name);
        } else {
            files.push(name);
        }
    }
    files.sort();
    dirs.sort();
    for f in files {
        out.push(format!("{rel}{f}"));
    }
    for d in dirs {
        overlay_files(&dir.join(&d), &format!("{rel}{d}/"), out)?;
    }
    Ok(())
}

/// Hash of every file the overlay copies over the kit (relative path and content).
fn overlay_hash(overlay: &Path) -> Result<String> {
    let mut files = Vec::new();
    overlay_files(overlay, "", &mut files)?;
    let mut hasher = Sha256::new();
    for rel in files {
        let file_hash = sha256_file(&overlay.join(&rel))?;
        hasher.update(rel.as_bytes());
        hasher.update(b"\0");
        hasher.update(file_hash.as_bytes());
        hasher.update(b"\n");
    }
    Ok(hex(&hasher.finalize()))
}

fn is_control_env(key: &str) -> bool {
    let upper = key.to_ascii_uppercase();
    upper == TIMINGS_ENV
        || upper == NO_CACHE_ENV
        || upper == CACHE_DIR_ENV
        || matches!(upper.as_str(), "_" | "PWD" | "OLDPWD" | "SHLVL")
}

fn env_digest_from(pairs: impl IntoIterator<Item = (String, String)>) -> String {
    let mut list: Vec<(String, String)> = pairs.into_iter().filter(|(k, _)| !is_control_env(k)).collect();
    list.sort();
    let mut hasher = Sha256::new();
    for (k, v) in list {
        hasher.update(k.as_bytes());
        hasher.update(b"=");
        hasher.update(v.as_bytes());
        hasher.update(b"\0");
    }
    hex(&hasher.finalize())
}

fn current_env_digest() -> String {
    env_digest_from(
        std::env::vars_os()
            .map(|(k, v)| (k.to_string_lossy().into_owned(), v.to_string_lossy().into_owned())),
    )
}

/// The fingerprint of every input that decides what the kit steps write: staging/kit/overlay
/// paths, kit hash, step list, overlay content, flags, kept lists, Python identity/version, tool
/// version and the process environment. Any doubt (missing field) returns `None` -> full build.
fn compute_cache_key(
    opts: &StageOptions,
    python: &Path,
    kit_hash_value: &str,
    steps: &[String],
) -> Option<String> {
    let staging = absolute(&opts.staging).ok()?;
    let kit = absolute(&opts.kit).ok()?;
    let overlay = match &opts.overlay {
        Some(path) => {
            let abs = absolute(path).ok()?;
            let hash = overlay_hash(&abs).ok()?;
            Some((abs.to_string_lossy().into_owned(), hash))
        }
        None => None,
    };
    let (python_path, python_version) = python_identity(python)?;
    let env = current_env_digest();
    let kept_vars = opts
        .kept
        .variables
        .as_ref()
        .map(|t| format!("some:{}", sha256_bytes(t.as_bytes())));
    let kept_quick = opts
        .kept
        .quick_strings
        .as_ref()
        .map(|t| format!("some:{}", sha256_bytes(t.as_bytes())));

    let mut h = Sha256::new();
    hash_field(&mut h, "format", &CACHE_FORMAT.to_string());
    hash_field(&mut h, "tool_version", env!("CARGO_PKG_VERSION"));
    hash_field(&mut h, "staging", &staging.to_string_lossy());
    hash_field(&mut h, "kit_path", &kit.to_string_lossy());
    hash_field(&mut h, "kit_hash", kit_hash_value);
    hash_field(&mut h, "no_ids", if opts.no_ids { "1" } else { "0" });
    hash_field(&mut h, "steps", &steps.join("\0"));
    match &overlay {
        Some((path, hash)) => {
            hash_field(&mut h, "overlay_path", path);
            hash_field(&mut h, "overlay_hash", hash);
        }
        None => {
            hash_field(&mut h, "overlay_path", "-");
            hash_field(&mut h, "overlay_hash", "-");
        }
    }
    hash_field(&mut h, "kept_variables", kept_vars.as_deref().unwrap_or("-"));
    hash_field(&mut h, "kept_quick_strings", kept_quick.as_deref().unwrap_or("-"));
    hash_field(&mut h, "python_path", &python_path);
    hash_field(&mut h, "python_version", &python_version);
    hash_field(&mut h, "env", &env);
    Some(hex(&h.finalize()))
}

/// The cache folder to use, unless caching is off or the folder overlaps the kit or staging
/// folder (the kit is never written and staging must stay disposable).
fn cache_root_for(opts: &StageOptions, cache: &CacheOptions) -> Option<PathBuf> {
    if !cache.enabled {
        return None;
    }
    let root = absolute(&cache.dir.clone().unwrap_or_else(default_cache_dir)).ok()?;
    let kit = absolute(&opts.kit).ok()?;
    let staging = absolute(&opts.staging).ok()?;
    let (r, k, s) = (path_key(&root), path_key(&kit), path_key(&staging));
    if inside(&r, &k) || inside(&k, &r) || inside(&r, &s) || inside(&s, &r) {
        return None;
    }
    Some(root)
}

fn is_safe_rel_path(path: &str) -> bool {
    if path.is_empty()
        || path.starts_with('/')
        || path.contains('\\')
        || path.contains(':')
        || path.contains('\0')
    {
        return false;
    }
    path.split('/').all(|seg| !seg.is_empty() && seg != "." && seg != "..")
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CacheFile {
    path: String,
    bytes: u64,
    sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CacheManifest {
    format: u32,
    uw_version: String,
    key: String,
    report: Report,
    files: Vec<CacheFile>,
    /// Files present after `stage` but removed by the kit steps.
    deleted: Vec<String>,
}

struct ValidatedCache {
    manifest: CacheManifest,
    /// Every changed/added file with its verified bytes, in manifest order.
    files: Vec<(CacheFile, Vec<u8>)>,
}

fn snapshot_tree(dir: &Path) -> Result<BTreeMap<String, (u64, String)>> {
    let mut out = BTreeMap::new();
    for rel in all_files(dir, "")? {
        let path = dir.join(&rel);
        let bytes = fs::metadata(&path).map_err(io_err(&path))?.len();
        out.insert(rel, (bytes, sha256_file(&path)?));
    }
    Ok(out)
}

fn compute_delta(
    pre: &BTreeMap<String, (u64, String)>,
    post: &BTreeMap<String, (u64, String)>,
) -> (Vec<CacheFile>, Vec<String>) {
    let mut files = Vec::new();
    let mut deleted = Vec::new();
    for (rel, (bytes, sha256)) in post {
        let unchanged = pre
            .get(rel)
            .is_some_and(|(old_bytes, old_sha)| old_bytes == bytes && old_sha == sha256);
        if !unchanged {
            files.push(CacheFile { path: rel.clone(), bytes: *bytes, sha256: sha256.clone() });
        }
    }
    for rel in pre.keys() {
        if !post.contains_key(rel) {
            deleted.push(rel.clone());
        }
    }
    (files, deleted)
}

/// Loads and completely verifies a cache entry against the current inputs. Any missing,
/// unreadable, malformed or mismatching piece returns `None` (the caller runs a full build).
fn load_valid_entry(
    entry_dir: &Path,
    key: &str,
    opts: &StageOptions,
    kit_hash_value: &str,
    steps: &[String],
) -> Option<ValidatedCache> {
    let manifest_text = fs::read_to_string(entry_dir.join("manifest.json")).ok()?;
    let manifest: CacheManifest = serde_json::from_str(&manifest_text).ok()?;
    if manifest.format != CACHE_FORMAT
        || manifest.uw_version != env!("CARGO_PKG_VERSION")
        || manifest.key != key
    {
        return None;
    }
    let report = &manifest.report;
    if report.kit_hash != kit_hash_value || report.no_ids != opts.no_ids {
        return None;
    }
    let expected_overlay = opts.overlay.as_ref().map(|p| p.to_string_lossy().into_owned());
    if report.overlay != expected_overlay {
        return None;
    }
    if !report.failed_steps.is_empty() || report.steps.len() != steps.len() {
        return None;
    }
    for (got, want) in report.steps.iter().zip(steps) {
        if got.step != *want || got.exit != 0 {
            return None;
        }
    }

    let mut seen: BTreeSet<String> = BTreeSet::new();
    for f in &manifest.files {
        if !is_safe_rel_path(&f.path) || !seen.insert(f.path.clone()) {
            return None;
        }
    }
    for d in &manifest.deleted {
        if !is_safe_rel_path(d) || seen.contains(d) {
            return None;
        }
    }
    let mut out_files: BTreeMap<&str, &CacheFile> = BTreeMap::new();
    for f in &manifest.files {
        if let Some(rel) = f.path.strip_prefix("out/") {
            out_files.insert(rel, f);
        }
    }
    if out_files.len() != report.outputs.len() {
        return None;
    }
    for (name, of) in &report.outputs {
        if !is_safe_rel_path(name) {
            return None;
        }
        let f = out_files.get(name.as_str())?;
        if f.bytes != of.bytes || f.sha256 != of.sha256 {
            return None;
        }
    }

    let delta = entry_dir.join("delta");
    let mut files = Vec::with_capacity(manifest.files.len());
    for f in &manifest.files {
        let bytes = fs::read(delta.join(&f.path)).ok()?;
        if bytes.len() as u64 != f.bytes || sha256_bytes(&bytes) != f.sha256 {
            return None;
        }
        files.push((f.clone(), bytes));
    }
    Some(ValidatedCache { manifest, files })
}

/// Writes the verified entry files over the fresh staging copy (after removing files the kit
/// steps had deleted). Any write failure returns `false` so the caller can rebuild from scratch.
fn materialize_entry(staging: &Path, entry: &ValidatedCache) -> bool {
    for rel in &entry.manifest.deleted {
        let path = staging.join(rel);
        if path.exists() && fs::remove_file(&path).is_err() {
            return false;
        }
    }
    for (meta, bytes) in &entry.files {
        let dst = staging.join(&meta.path);
        if let Some(parent) = dst.parent()
            && fs::create_dir_all(parent).is_err() {
                return false;
            }
        if fs::write(&dst, bytes).is_err() {
            return false;
        }
    }
    true
}

fn write_report_json(staging: &Path, report: &Report) -> Result<()> {
    let path = staging.join("report.json");
    let json = serde_json::to_string_pretty(report).map_err(Error::Json)?;
    fs::write(&path, json).map_err(io_err(&path))
}

fn prune_cache(cache_root: &Path, keep_key: &str) {
    let Ok(read) = fs::read_dir(cache_root) else { return };
    let now = std::time::SystemTime::now();
    let mut entries: Vec<(std::time::SystemTime, String, PathBuf)> = Vec::new();
    for entry in read.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        if name.starts_with(".tmp-") || name.starts_with(".trash-") {
            // A crashed build's leftover temp folder: remove only when clearly stale.
            if let Ok(modified) = entry.metadata().and_then(|m| m.modified())
                && now.duration_since(modified).map(|d| d.as_secs() > 86_400).unwrap_or(false) {
                    let _ = fs::remove_dir_all(&path);
                }
            continue;
        }
        if name.len() == 64 && name.bytes().all(|b| b.is_ascii_hexdigit()) {
            let modified = entry
                .metadata()
                .and_then(|m| m.modified())
                .unwrap_or(std::time::UNIX_EPOCH);
            entries.push((modified, name, path));
        }
    }
    let total = entries.len();
    if total <= MAX_CACHE_ENTRIES {
        return;
    }
    entries.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    let mut remove = total - MAX_CACHE_ENTRIES;
    for (_, name, path) in entries {
        if remove == 0 {
            break;
        }
        if name == keep_key {
            continue;
        }
        let _ = fs::remove_dir_all(&path);
        remove -= 1;
    }
}

/// `fs::rename` with a few short retries: on Windows antivirus/indexers can briefly hold a
/// freshly written file open, which would otherwise turn an atomic publish into a silent miss.
fn rename_with_retry(from: &Path, to: &Path) -> io::Result<()> {
    let mut last = None;
    for attempt in 0..5 {
        match fs::rename(from, to) {
            Ok(()) => return Ok(()),
            Err(e) => {
                last = Some(e);
                if attempt < 4 {
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
            }
        }
    }
    Err(last.unwrap_or_else(|| io::Error::other("rename failed")))
}

/// Stores one verified entry atomically: everything is written into a private temp folder inside
/// the cache root, the manifest last, and the folder is renamed into place. Best-effort: errors
/// are returned to the caller, which ignores them (the full build already succeeded).
fn try_store_entry(
    cache_root: &Path,
    key: &str,
    manifest: &CacheManifest,
    staging: &Path,
    opts: &StageOptions,
    kit_hash_value: &str,
    steps: &[String],
) -> io::Result<()> {
    fs::create_dir_all(cache_root)?;
    let seq = CACHE_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = cache_root.join(format!(".tmp-{key}-{}-{seq}", std::process::id()));
    let result = (|| -> io::Result<()> {
        let delta = tmp.join("delta");
        fs::create_dir_all(&delta)?;
        for f in &manifest.files {
            let bytes = fs::read(staging.join(&f.path))?;
            if bytes.len() as u64 != f.bytes || sha256_bytes(&bytes) != f.sha256 {
                return Err(io::Error::new(io::ErrorKind::InvalidData, "staging changed during cache store"));
            }
            let dst = delta.join(&f.path);
            if let Some(parent) = dst.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(&dst, &bytes)?;
        }
        let json = serde_json::to_vec_pretty(manifest)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        let mut file = fs::File::create(tmp.join("manifest.json"))?;
        file.write_all(&json)?;
        file.sync_all()?;
        Ok(())
    })();
    if let Err(e) = result {
        let _ = fs::remove_dir_all(&tmp);
        return Err(e);
    }

    let final_dir = cache_root.join(key);
    if final_dir.exists() {
        if load_valid_entry(&final_dir, key, opts, kit_hash_value, steps).is_some() {
            let _ = fs::remove_dir_all(&tmp);
            return Ok(());
        }
        let trash = cache_root.join(format!(".trash-{key}-{}-{seq}", std::process::id()));
        if rename_with_retry(&final_dir, &trash).is_err() {
            // Could not move the bad entry aside; at least try to clear it for the new entry.
            let _ = fs::remove_dir_all(&final_dir);
            if rename_with_retry(&tmp, &final_dir).is_err() {
                let _ = fs::remove_dir_all(&tmp);
            }
            return Ok(());
        }
        let published = rename_with_retry(&tmp, &final_dir).is_ok();
        let _ = fs::remove_dir_all(&trash);
        if published {
            prune_cache(cache_root, key);
        } else {
            let _ = fs::remove_dir_all(&tmp);
        }
        return Ok(());
    }
    if rename_with_retry(&tmp, &final_dir).is_err() {
        // Another writer published the same key first; its entry is complete (atomic rename).
        let _ = fs::remove_dir_all(&tmp);
        return Ok(());
    }
    prune_cache(cache_root, key);
    Ok(())
}

/// Stage, run every step, collect outputs, write `<staging>/report.json`.
///
/// Uses [`build_with_cache`] with [`CacheOptions::from_env`]: unchanged inputs reuse the cached
/// staging delta and outputs instead of running the 29 Python steps again.
pub fn build(opts: &StageOptions, python: &Path) -> Result<Report> {
    build_with_cache(opts, python, &CacheOptions::from_env())
}

/// [`build`] with the cache always bypassed (the library equivalent of `--no-cache`).
pub fn build_uncached(opts: &StageOptions, python: &Path) -> Result<Report> {
    build_with_cache(opts, python, &CacheOptions::no_cache())
}

/// [`build`] with an explicit cache policy. A cache hit restores the exact staging tree the
/// previous full run left (kit, overlay, kept-list seeds, generated `ID_*.py`, `out/*`) after
/// checking every input in the key and every stored file hash; any doubt falls back to a full
/// build. Full builds store their delta atomically; failed builds are never cached.
pub fn build_with_cache(opts: &StageOptions, python: &Path, cache: &CacheOptions) -> Result<Report> {
    let t0 = Instant::now();
    let timings = timings_enabled();
    let t_bat = Instant::now();
    let steps = steps_from_bat(&opts.kit)?;
    if timings {
        emit_timing("build.steps_from_bat", t_bat.elapsed().as_secs_f64());
    }
    let t_hash = Instant::now();
    let kit_hash_value = kit_hash(&opts.kit)?;
    let hash_seconds = t_hash.elapsed();

    let cache_root = cache_root_for(opts, cache);
    let mut cache_key: Option<String> = None;
    if let Some(root) = &cache_root {
        let t_lookup = Instant::now();
        let key = compute_cache_key(opts, python, &kit_hash_value, &steps);
        if timings {
            emit_timing("cache.lookup", t_lookup.elapsed().as_secs_f64());
        }
        if let Some(key) = key {
            cache_key = Some(key.clone());
            if let Some(entry) = load_valid_entry(&root.join(&key), &key, opts, &kit_hash_value, &steps) {
                let t_stage = Instant::now();
                let out_dir = stage(opts)?;
                let stage_wall = t_stage.elapsed();
                let t_restore = Instant::now();
                let staging = absolute(&opts.staging)?;
                let restored = materialize_entry(&staging, &entry)
                    && outputs(&out_dir)
                        .map(|actual| actual == entry.manifest.report.outputs)
                        .unwrap_or(false);
                let restore_seconds = t_restore.elapsed();
                if restored {
                    let mut report = entry.manifest.report.clone();
                    for step in &mut report.steps {
                        step.seconds = 0.0;
                    }
                    report.kit_hash = kit_hash_value.clone();
                    report.no_ids = opts.no_ids;
                    report.overlay = opts.overlay.as_ref().map(|p| p.to_string_lossy().into_owned());
                    report.total_seconds = round_ms(t0.elapsed());
                    let total_seconds = report.total_seconds;
                    let t_write = Instant::now();
                    write_report_json(&staging, &report)?;
                    let write_seconds = t_write.elapsed();
                    if timings {
                        emit_timing("build.stage_wall", stage_wall.as_secs_f64());
                        emit_timing("cache.restore", restore_seconds.as_secs_f64());
                        emit_timing("build.kit_hash", hash_seconds.as_secs_f64());
                        emit_timing("build.report_write", write_seconds.as_secs_f64());
                        emit_timing("build.report.total_seconds", total_seconds);
                        emit_timing("build.wall", t0.elapsed().as_secs_f64());
                    }
                    return Ok(report);
                }
                // Restore failed mid-way: staging is still marker-owned; the full build re-stages it.
            }
        }
    }

    let t_stage = Instant::now();
    let out_dir = stage(opts)?;
    let stage_wall = t_stage.elapsed();
    let staging = absolute(&opts.staging)?;
    let pre_snapshot = if cache_key.is_some() { snapshot_tree(&staging).ok() } else { None };
    let mut results = Vec::with_capacity(steps.len());
    for step in &steps {
        results.extend(run_steps(&staging, std::slice::from_ref(step), python)?);
        // `process_init` deletes `out/quick_strings.txt`; every later step loads it and appends.
        if let (true, Some(kept)) = (step.eq_ignore_ascii_case("process_init.py"), &opts.kept.quick_strings) {
            let t_seed = Instant::now();
            let path = out_dir.join("quick_strings.txt");
            fs::write(&path, to_latin1(&quick_strings_seed(kept))).map_err(io_err(&path))?;
            if timings {
                emit_timing("build.quick_strings_seed", t_seed.elapsed().as_secs_f64());
            }
        }
    }
    let post_snapshot = if cache_key.is_some() && pre_snapshot.is_some() {
        snapshot_tree(&staging).ok()
    } else {
        None
    };
    // `Report.total_seconds` keeps its original meaning: everything from the top through
    // `kit_hash`; output hashing and writing `report.json` stay outside it.
    let total_seconds = round_ms(t0.elapsed());
    let no_ids = opts.no_ids;
    let overlay = opts.overlay.as_ref().map(|p| p.to_string_lossy().into_owned());
    let failed_steps = results.iter().filter(|r| r.exit != 0).map(|r| r.step.clone()).collect();
    let t_outputs = Instant::now();
    let out_map = outputs(&out_dir)?;
    let outputs_seconds = t_outputs.elapsed();
    let report = Report {
        kit_hash: kit_hash_value.clone(),
        no_ids,
        overlay,
        failed_steps,
        steps: results,
        total_seconds,
        outputs: out_map,
    };
    let t_write = Instant::now();
    write_report_json(&staging, &report)?;
    let write_seconds = t_write.elapsed();
    if timings {
        emit_timing("build.stage_wall", stage_wall.as_secs_f64());
        emit_timing("build.kit_hash", hash_seconds.as_secs_f64());
        emit_timing("build.outputs", outputs_seconds.as_secs_f64());
        emit_timing("build.report_write", write_seconds.as_secs_f64());
        emit_timing("build.report.total_seconds", total_seconds);
    }
    if let (Some(root), Some(key)) = (&cache_root, &cache_key)
        && report.failed_steps.is_empty()
            && let (Some(pre), Some(post)) = (&pre_snapshot, &post_snapshot) {
                let t_store = Instant::now();
                let (files, deleted) = compute_delta(pre, post);
                let manifest = CacheManifest {
                    format: CACHE_FORMAT,
                    uw_version: env!("CARGO_PKG_VERSION").to_owned(),
                    key: key.clone(),
                    report: report.clone(),
                    files,
                    deleted,
                };
                let _ = try_store_entry(root, key, &manifest, &staging, opts, &kit_hash_value, &steps);
                if timings {
                    emit_timing("cache.store", t_store.elapsed().as_secs_f64());
                }
            }
    if timings {
        emit_timing("build.wall", t0.elapsed().as_secs_f64());
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bat_steps_keep_order_and_case_and_skip_other_lines() {
        let bat = "@echo off\r\npython process_init.py\r\nC:\\Python27\\python.exe process_strings.py\r\n\
                   rem python process_skipped.py\r\nrem python.exe notes.py\r\n\
                   \"C:\\Python27\\PYTHON.EXE\"   Process_Items.py\r\npython.exe process_.py\r\n\
                   python.exeprocess_x.py\r\nc:\\python27\\python.exe process_postfx.py\r\n@del *.pyc\r\n";
        assert_eq!(
            parse_bat_steps(bat),
            ["process_init.py", "process_strings.py", "Process_Items.py", "process_postfx.py"]
        );
    }

    #[test]
    fn problem_lines_match_words_case_insensitively() {
        let p = problem_lines("Exporting...\nWARNING: x\n", "Traceback (most recent call last):\nok");
        assert_eq!(p, ["WARNING: x", "Traceback (most recent call last):"]);
        assert!(problem_lines("Exporting strings...\n", "").is_empty());
    }

    #[test]
    fn overlap_check_is_by_path_component() {
        assert!(inside("c:/kit/staging", "c:/kit"));
        assert!(inside("c:/kit", "c:/kit"));
        assert!(!inside("c:/kit2/staging", "c:/kit"));
    }

    #[test]
    fn kept_variables_preserve_their_order_and_append_new_kit_seed_names() {
        let merged = merge_variables("a\nb\n", "a\nb\nuw_z\nuw_y\n\nb\n");
        assert_eq!(merged, "a\nb\nuw_z\nuw_y\n");
        // When the kit seed gains a name that already appeared later in kept order, existing indices must stay fixed.
        assert_eq!(merge_variables("a\nb\nc\n", "a\nb\nuw_z\nc\n"), "a\nb\nuw_z\nc\n");
        // Brand-new names from the kit seed are appended at the end; an empty kept list preserves kit seed order.
        assert_eq!(merge_variables("a\nb\nd\n", "a\nb\nuw_z\n"), "a\nb\nuw_z\nd\n");
        assert_eq!(merge_variables("a\nb\n", ""), "a\nb\n");
    }

    #[test]
    fn python27_env_override_wins_and_blank_falls_back_to_the_default() {
        assert_eq!(python27_from(None), PathBuf::from(DEFAULT_PYTHON27));
        assert_eq!(python27_from(Some("".into())), PathBuf::from(DEFAULT_PYTHON27));
        assert_eq!(python27_from(Some("   ".into())), PathBuf::from(DEFAULT_PYTHON27));
        assert_eq!(
            python27_from(Some(r"  D:\py27\python.exe  ".into())),
            PathBuf::from(r"D:\py27\python.exe")
        );
    }

    #[test]
    fn kept_quick_strings_are_recounted_and_bad_lines_dropped() {
        let seed = quick_strings_seed("3\nqstr_X X\nbroken line here\nqstr_Time:_{reg1} Time:_{reg1}\n");
        assert_eq!(seed, "2\nqstr_X X\nqstr_Time:_{reg1} Time:_{reg1}\n");
    }

    #[test]
    fn timings_env_is_off_unless_set_to_a_nonzero_value() {
        assert!(!timings_enabled_from(None));
        assert!(!timings_enabled_from(Some("".into())));
        assert!(!timings_enabled_from(Some("   ".into())));
        assert!(!timings_enabled_from(Some("0".into())));
        assert!(!timings_enabled_from(Some("false".into())));
        assert!(!timings_enabled_from(Some(" FALSE ".into())));
        assert!(timings_enabled_from(Some("1".into())));
        assert!(timings_enabled_from(Some(" yes ".into())));
    }

    #[test]
    fn timing_line_formats_label_and_seconds() {
        assert_eq!(timing_line("step.process_init.py", 1.23456), "[uw_kitrun timing] step.process_init.py: 1.235 s");
    }

    #[test]
    fn no_cache_env_is_off_unless_set_to_a_truthy_value() {
        assert!(!cache_disabled_from(None));
        assert!(!cache_disabled_from(Some("".into())));
        assert!(!cache_disabled_from(Some("   ".into())));
        assert!(!cache_disabled_from(Some("0".into())));
        assert!(!cache_disabled_from(Some("false".into())));
        assert!(!cache_disabled_from(Some(" FALSE ".into())));
        assert!(!cache_disabled_from(Some("no".into())));
        assert!(!cache_disabled_from(Some("off".into())));
        assert!(cache_disabled_from(Some("1".into())));
        assert!(cache_disabled_from(Some(" yes ".into())));
        assert!(cache_disabled_from(Some("on".into())));
    }

    #[test]
    fn cache_environment_digest_ignores_control_vars_and_tracks_others() {
        let base = env_digest_from(
            [("A".to_owned(), "1".to_owned()), ("UW_TIMINGS".to_owned(), "1".to_owned())],
        );
        let reordered = env_digest_from(
            [("UW_TIMINGS".to_owned(), "0".to_owned()), ("A".to_owned(), "1".to_owned())],
        );
        assert_eq!(base, reordered);
        let other = env_digest_from(
            [
                ("A".to_owned(), "1".to_owned()),
                ("UW_NO_CACHE".to_owned(), "1".to_owned()),
                ("UW_KITRUN_CACHE".to_owned(), "x".to_owned()),
            ],
        );
        assert_eq!(base, other);
        let changed = env_digest_from(
            [("A".to_owned(), "2".to_owned()), ("UW_TIMINGS".to_owned(), "1".to_owned())],
        );
        assert_ne!(base, changed);
    }

    #[test]
    fn cache_paths_must_be_safe_relative_paths() {
        assert!(is_safe_rel_path("out/variables.txt"));
        assert!(is_safe_rel_path("ID_scripts.py"));
        assert!(!is_safe_rel_path(""));
        assert!(!is_safe_rel_path("/abs.txt"));
        assert!(!is_safe_rel_path("../escape.txt"));
        assert!(!is_safe_rel_path("out/../escape.txt"));
        assert!(!is_safe_rel_path("out\\escape.txt"));
        assert!(!is_safe_rel_path("C:/escape.txt"));
        assert!(!is_safe_rel_path("out//x.txt"));
        assert!(!is_safe_rel_path("./x.txt"));
    }
}
