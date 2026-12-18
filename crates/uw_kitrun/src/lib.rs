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

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::Command;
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
            if name != "__pycache__" {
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

/// Stage, run every step, collect outputs, write `<staging>/report.json`.
pub fn build(opts: &StageOptions, python: &Path) -> Result<Report> {
    let t0 = Instant::now();
    let timings = timings_enabled();
    let t_bat = Instant::now();
    let steps = steps_from_bat(&opts.kit)?;
    if timings {
        emit_timing("build.steps_from_bat", t_bat.elapsed().as_secs_f64());
    }
    let t_stage = Instant::now();
    let out_dir = stage(opts)?;
    let stage_wall = t_stage.elapsed();
    let staging = absolute(&opts.staging)?;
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
    let t_hash = Instant::now();
    let kit_hash_value = kit_hash(&opts.kit)?;
    let hash_seconds = t_hash.elapsed();
    // `Report.total_seconds` keeps its original meaning: everything from the top through
    // `kit_hash`; output hashing and writing `report.json` stay outside it.
    let total_seconds = (t0.elapsed().as_secs_f64() * 1000.0).round() / 1000.0;
    let no_ids = opts.no_ids;
    let overlay = opts.overlay.as_ref().map(|p| p.to_string_lossy().into_owned());
    let failed_steps = results.iter().filter(|r| r.exit != 0).map(|r| r.step.clone()).collect();
    let t_outputs = Instant::now();
    let out_map = outputs(&out_dir)?;
    let outputs_seconds = t_outputs.elapsed();
    let report = Report {
        kit_hash: kit_hash_value,
        no_ids,
        overlay,
        failed_steps,
        steps: results,
        total_seconds,
        outputs: out_map,
    };
    let t_write = Instant::now();
    let path = staging.join("report.json");
    let json = serde_json::to_string_pretty(&report).map_err(Error::Json)?;
    fs::write(&path, json).map_err(io_err(&path))?;
    let write_seconds = t_write.elapsed();
    if timings {
        emit_timing("build.stage_wall", stage_wall.as_secs_f64());
        emit_timing("build.kit_hash", hash_seconds.as_secs_f64());
        emit_timing("build.outputs", outputs_seconds.as_secs_f64());
        emit_timing("build.report_write", write_seconds.as_secs_f64());
        emit_timing("build.report.total_seconds", total_seconds);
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
}
