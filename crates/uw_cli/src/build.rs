//! `uw build <mod folder>`: read the .uw files, check them against the atlas, write the wrappers,
//! run the kit in a staging copy and install the result as `<Warband>/Modules/<mod>`.
//!
//! Safety (data loss is the worst error, AGENTS rule 1): the kit folder is never written; a
//! `Modules/<mod>` folder is replaced only when it carries the `.uw-mod` marker this command
//! writes; Native and every other module are only read.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use uw_diag::{Diagnostic, SourceFile};

/// Marker file in an installed mod folder; without it `uw build` never deletes the folder.
pub const MOD_MARKER: &str = ".uw-mod";
const OVERLAY_MARKER: &str = ".uw-overlay";

pub struct Options {
    pub dir: PathBuf,
    pub atlas: Option<PathBuf>,
    pub kit: Option<PathBuf>,
    pub python: Option<PathBuf>,
    pub modules: Option<PathBuf>,
    pub install: bool,
    /// Every menu prints its id in game (`uw: menu-x`, `_` shows as a space in game).
    pub debug: bool,
    /// Re-number locked slots that collide with Native kit ranges (A0.5; breaks old saves for moved fields).
    pub relock_native: bool,
    /// `--relock <table>.<id>` / `--relock all`: accept the kit's new fingerprint of a Native entry in
    /// `native.lock` (E8, core projects).
    pub relock: Vec<String>,
    /// `--save-break-ok` (SAL-E04, M4): accept a `KAYIT KIRAR` record effect (see
    /// [`sal_e04_record_effect`]) instead of refusing to install. Default `false`: a breaking
    /// record effect is an error.
    pub save_break_ok: bool,
    /// `--json`: NDJSON events on stdout (`start`, `checked`, `generated`, `building`, `built`,
    /// `installed`/`output`, `error`, and a closing `done`); human progress stays off stdout.
    pub json: bool,
    /// `--verbose` / `-v`: print detailed clock tick counts, assumed-number notes, and full override tables.
    pub verbose: bool,
    /// `--experiment <file.py|->` (ROADMAP A6.0): a raw `uw_runtime` patch appended to the fresh
    /// overlay after UW's own wrappers are emitted and before the kit runs (see
    /// [`crate::patchload::append_experiment_to_staging`]). `-` reads the patch from stdin.
    /// `None` (the production default) leaves the build byte-for-byte unchanged.
    pub experiment: Option<PathBuf>,
}

/// `--json` diagnostic counts for the closing `done` line (a CLI run is one build, one thread).
static JSON_ERRORS: AtomicUsize = AtomicUsize::new(0);
static JSON_WARNINGS: AtomicUsize = AtomicUsize::new(0);
static JSON_DIAG_REPORTED: AtomicBool = AtomicBool::new(false);

/// Resets the `--json` counters; called once when a build starts.
pub(crate) fn json_begin() {
    JSON_ERRORS.store(0, Ordering::Relaxed);
    JSON_WARNINGS.store(0, Ordering::Relaxed);
    JSON_DIAG_REPORTED.store(false, Ordering::Relaxed);
}

/// One NDJSON line on stdout.
pub(crate) fn json_event(value: serde_json::Value) {
    println!("{value}");
}

/// One diagnostic object (the `uw check --json` fields plus `event`), counted for the closing line.
pub(crate) fn json_diag(value: serde_json::Value) {
    JSON_DIAG_REPORTED.store(true, Ordering::Relaxed);
    if value.get("severity").and_then(|s| s.as_str()) == Some("warning") {
        JSON_WARNINGS.fetch_add(1, Ordering::Relaxed);
    } else {
        JSON_ERRORS.fetch_add(1, Ordering::Relaxed);
    }
    json_event(value);
}

/// Closes a `--json` build: a generic `error` line when no diagnostic was printed, then the final
/// `done` line (check's summary shape under `summary`). Returns the process exit code.
pub(crate) fn json_finish(ok: bool, message: Option<&str>) -> ExitCode {
    let mut errors = JSON_ERRORS.load(Ordering::Relaxed);
    if !ok && !JSON_DIAG_REPORTED.load(Ordering::Relaxed) {
        if let Some(message) = message {
            json_event(serde_json::json!({"event": "error", "message": message}));
        }
        errors = errors.max(1);
    }
    let warnings = JSON_WARNINGS.load(Ordering::Relaxed);
    json_event(serde_json::json!({
        "event": "done",
        "status": if ok { "ok" } else { "error" },
        "summary": {"errors": errors, "warnings": warnings},
    }));
    if ok { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

/// One source error, with the file and the diagnostic span `uw check --json` needs.
pub struct Problem {
    pub path: PathBuf,
    pub file: SourceFile,
    pub diag: Diagnostic,
}

/// Why parse+check stopped: a setup message, or source errors (parse errors are kept apart because
/// `uw build` ends them with its own "fix the errors" line).
pub enum CheckFailure {
    Message(String),
    Parse(Vec<Problem>),
    Errors(Vec<Problem>),
}

/// The parse+check result for a mod folder; no kit, no emit.
pub struct Checked {
    pub sources: Vec<uw_check::Source>,
    pub model: crate::model::Model,
    pub checked: uw_check::Checked,
}

/// The folder's plain absolute path and its `.uw` files (sorted; `names.uw` is game names, not a
/// source file).
pub fn folder(dir: &Path) -> Result<(PathBuf, Vec<PathBuf>), String> {
    let dir = dir.canonicalize().map_err(|e| format!("{}: {e}", dir.display()))?;
    // Windows canonical paths start with \\?\ ; plain paths read better and work the same here.
    let dir = match dir.to_str().and_then(|s| s.strip_prefix(r"\\?\")) {
        Some(plain) => PathBuf::from(plain),
        None => dir,
    };
    let mut paths: Vec<PathBuf> = Vec::new();
    for entry in fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let entry = entry.map_err(|e| format!("{}: {e}", dir.display()))?;
        let path = entry.path();
        if path.extension().is_some_and(|x| x == "uw")
            && path.file_name().and_then(|n| n.to_str()) != Some(uw_decomp::names::FILE)
        {
            paths.push(path);
        }
    }
    paths.sort();
    if paths.is_empty() {
        return Err(format!("no .uw files in {}", dir.display()));
    }
    Ok((dir, paths))
}

/// Whether `dir`'s top level holds any source `.uw` file (the `names.uw` side file excluded):
/// the legacy checker gate's re-read fallback uses it to tell a synthetic `Checked` (nothing
/// on disk to gate) from a folder that genuinely cannot be read.
fn legacy_uw_files_present(dir: &Path) -> bool {
    fs::read_dir(dir).map_or(false, |entries| {
        entries.filter_map(|e| e.ok()).any(|e| {
            let path = e.path();
            path.extension().is_some_and(|x| x == "uw")
                && path.file_name().and_then(|n| n.to_str()) != Some(uw_decomp::names::FILE)
        })
    })
}

/// Steps 1-2 of `uw build` (parse, check), callable without the kit.
pub fn check_sources(dir: &Path, paths: &[PathBuf], atlas: Option<PathBuf>) -> Result<Checked, CheckFailure> {
    // 1. Parse: UW's own words (`lib/*.uw`) first, so every mod sees them (T-079), then the mod's
    // files. When running standalone without a `lib/` folder on disk, fall back to embedded `lib/core.uw`.
    let on_disk_lib = lib_files(dir).map_err(CheckFailure::Message)?;
    let mut entries: Vec<(PathBuf, bool)> = on_disk_lib.iter().cloned().map(|path| (path, true)).collect();
    entries.extend(paths.iter().cloned().map(|path| (path, false)));
    let mut sources = parse_sources_collect(&entries)?;
    if on_disk_lib.is_empty() {
        let builtin = SourceFile::new("core.uw".to_owned(), crate::embedded_meta::BUILTIN_LIB_CORE.to_owned());
        if let Ok(tree) = uw_syntax::parse(&builtin.text) {
            sources.insert(0, uw_check::Source { file: builtin, tree });
            // Error mapping below indexes `entries` with a `sources` index, so the builtin needs its
            // entry too; without it a check error in a mod file panics when no `lib/` is on disk.
            entries.insert(0, (PathBuf::from("core.uw"), true));
        }
    }

    // 2. Check against the atlas, with game names (P5b): the mod's own `names.uw`, otherwise the
    // names `uw new` derives from the kit's display names.
    let mut model = crate::load(atlas.or_else(|| find_up(dir, crate::ATLAS_REL))).map_err(CheckFailure::Message)?;
    install_game_names(&mut model.atlas, dir).map_err(CheckFailure::Message)?;
    // The record schemas (`kit-meta/records`): disk override when present, else embedded schemas.
    let schemas = match crate::roundtrip::find_schemas_from(dir) {
        Some(schemas) => crate::roundtrip::load_schemas(&schemas).map_err(CheckFailure::Message)?,
        None => crate::embedded_meta::load_builtin_schemas().map_err(CheckFailure::Message)?,
    };
    let fallback = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "uw_mod".into());
    match uw_check::check_with_schemas(&model.atlas, &sources, &fallback, &schemas) {
        Ok(checked) => Ok(Checked { sources, model, checked }),
        Err(errors) => Err(CheckFailure::Errors(
            errors
                .into_iter()
                .map(|e| {
                    let source = &sources[e.file];
                    Problem { path: entries[e.file].0.clone(), file: source.file.clone(), diag: e.diag }
                })
                .collect(),
        )),
    }
}

/// Runs the build, printing progress. `Err` is the message for the user.
pub fn run(opts: Options) -> Result<(), String> {
    // One build per project at a time: two `uw build` runs would interleave the save-lock
    // writes and each would read the other's half-written state as "before".
    let _project_lock = crate::rename::ProjectLock::hold(&opts.dir)?;
    if !opts.relock.is_empty() {
        return Err("--relock is for a core project (a folder with main.uw): this mod folder keeps no native.lock".into());
    }
    let (dir, paths) = folder(&opts.dir)?;
    let atlas = crate::setup::ensure_atlas(&dir, opts.atlas.clone(), opts.kit.clone(), opts.python.clone(), false)?;
    let Checked { sources, model, checked } = match check_sources(&dir, &paths, Some(atlas)) {
        Ok(checked) => checked,
        Err(CheckFailure::Message(message)) => return Err(message),
        Err(CheckFailure::Parse(problems)) => {
            if opts.json {
                json_problems(&problems);
            } else {
                crate::anlam::eprint_noted(problems.iter().map(|p| p.diag.render(&p.file)));
            }
            return Err("fix the errors above and run `uw build` again".into());
        }
        Err(CheckFailure::Errors(problems)) => {
            if opts.json {
                json_problems(&problems);
            } else {
                crate::anlam::eprint_noted(problems.iter().map(|p| p.diag.render(&p.file)));
            }
            return Err(format!(
                "{} {} found; nothing was built",
                problems.len(),
                if problems.len() == 1 { "error" } else { "errors" }
            ));
        }
    };
    if !checked.name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') || checked.name.is_empty() {
        return Err(format!("mod name '{}' may only use letters, digits and _", checked.name));
    }
    if opts.json {
        json_event(serde_json::json!({"event": "checked", "files": sources.len(), "changes": checked.patches.len()}));
    } else {
        println!("checked   {} file(s), {} change(s) to Native", sources.len(), checked.patches.len());
    }
    let report = impact_report(&model, &checked);
    if !report.is_empty() {
        if opts.json {
            eprint!("{report}");
        } else {
            print!("{report}");
        }
    }
    // The shared tail gates the legacy checker over `sources` itself (threaded below) — no
    // second read of the folder can silently skip that gate.
    let sal_e04_before = sal_e04_snapshot(&dir);
    build_checked_with_snapshot(&dir, &checked, opts, &mut |_, _, _| Ok(()), &sal_e04_before, Some(&sources))
}

/// Legacy problems as `--json` diagnostic objects (the `uw check --json` fields, plus `event`).
fn json_problems(problems: &[Problem]) {
    let mut notes = crate::anlam::TrapNotes::default();
    for p in problems {
        let (line, column) = p.file.line_col(p.diag.span.start);
        let (end_line, end_column) = p.file.line_col(p.diag.span.end);
        let help = crate::check::help_with_notes(&mut notes, &p.diag.message, p.diag.help.clone().unwrap_or_default());
        json_diag(serde_json::json!({
            "event": "error",
            "file": p.path.display().to_string(),
            "line": line,
            "column": column,
            "end_line": end_line,
            "end_column": end_column,
            "severity": "error",
            "code": p.diag.code.to_string(),
            "message": p.diag.message,
            "help": help,
        }));
    }
}

/// One finding of the core type/scale checker in the legacy shape: defined in `core_build`
/// (the gate moved there in W9-16 K1); re-exported here for the legacy emission helper below.
/// Core projects emit [`crate::core_build::Problem`]s now (SAL-A03) — this type remains only
/// for `crate::legacy_conv`'s findings until that path migrates (K-item).
pub(crate) use crate::core_build::CoreDiag;

/// The one human-mode line confessing the suppressed `W3` count (`424 assumed-number notes
/// suppressed (declare types to silence)`), or `None` when there is nothing to confess. Printed
/// exactly once to stderr by the checker emitters; never per finding, and never in `--json` mode
/// (where the count rides the closing `done` summary instead — see `emit_checker_problems`).
/// `pub(crate)` since SAL-A03: `uw check` confesses through this same line instead of its own copy.
pub(crate) fn w3_suppressed_line(suppressed: usize) -> Option<String> {
    match suppressed {
        0 => None,
        1 => Some("1 assumed-number note suppressed (declare types to silence)".to_owned()),
        n => Some(format!("{n} assumed-number notes suppressed (declare types to silence)")),
    }
}

/// One checker finding as a `--json` diagnostic object (the `uw check --json` fields, plus `event`).
pub(crate) fn core_diag_json(dir: &Path, d: &CoreDiag, notes: &mut crate::anlam::TrapNotes) -> serde_json::Value {
    let help = crate::check::help_with_notes(notes, &d.message, d.help.clone());
    serde_json::json!({
        "event": d.severity.word(),
        "file": dir.join(&d.shown).display().to_string(),
        "line": d.line,
        "column": d.column,
        "end_line": d.end_line,
        "end_column": d.end_column,
        "severity": d.severity.word(),
        "code": uw_core::error::canonical_code(d.code),
        "message": d.message,
        "help": help,
    })
}

/// One core-project checker finding ([`crate::core_build::Problem`] from the single checker
/// loop) as a `--json` diagnostic object (the `uw check --json` fields, plus `event`): code and
/// severity ride on the problem, columns come from its span.
pub(crate) fn checker_problem_json(
    dir: &Path,
    p: &crate::core_build::Problem,
    notes: &mut crate::anlam::TrapNotes,
) -> serde_json::Value {
    let help = crate::check::help_with_notes(notes, &p.message, p.help.clone().unwrap_or_default());
    let (line, column, end_line, end_column) = p.columns();
    serde_json::json!({
        "event": p.severity.word(),
        "file": p.path.as_ref().map_or_else(|| dir.join("main.uw").display().to_string(), |path| dir.join(path).display().to_string()),
        "line": line,
        "column": column,
        "end_line": end_line,
        "end_column": end_column,
        "severity": p.severity.word(),
        "code": p.code,
        "message": p.message,
        "help": help,
    })
}

/// Prints the checker findings the gated lowering computed ([`crate::core_build::checker_problems`]
/// over the kept files), in the build's existing formats (human frames on stderr, NDJSON
/// diagnostics on stdout under `--json`), and returns the error count. The core-project twin of
/// [`emit_core_checker`] (which now serves only the legacy converted checker): same formats,
/// same W3 suppression/confession, findings as problems. See that fn's docs for the gate story.
///
/// W3 suppression, honestly: the provisional assumed-number note is never printed per finding —
/// not as a human frame and not as a `--json` diagnostic object. Human mode prints exactly one
/// stderr summary line when the count is positive ([`w3_suppressed_line`]); `--json` prints no
/// W3 object but counts every suppressed note in the closing `done` summary under
/// `summary.warnings` (see [`json_finish`]).
pub(crate) fn emit_checker_problems(dir: &Path, problems: &[crate::core_build::Problem], json: bool) -> usize {
    let (errors, _, suppressed) = crate::core_build::problem_split(problems);
    if json {
        let mut notes = crate::anlam::TrapNotes::default();
        for p in problems {
            if p.code == uw_core::error::W0303_ASSUMED_NUMBER {
                // Counted in the closing `done` summary, not printed per finding (see the split).
                JSON_WARNINGS.fetch_add(1, Ordering::Relaxed);
                continue;
            }
            json_diag(checker_problem_json(dir, p, &mut notes));
        }
    } else {
        let rendered: Vec<String> = problems
            .iter()
            .filter(|p| p.code != uw_core::error::W0303_ASSUMED_NUMBER)
            .map(crate::core_build::Problem::render)
            .collect();
        if !rendered.is_empty() {
            crate::anlam::eprint_noted(rendered);
        }
        // The suppressed W3s are confessed in one stderr line, never per finding (see the docs).
        if let Some(line) = w3_suppressed_line(suppressed) {
            eprintln!("{line}");
        }
    }
    errors
}

/// Prints LEGACY checker findings ([`CoreDiag`]s from `crate::legacy_conv`), in the build's
/// existing formats (human frames on stderr, NDJSON diagnostics on stdout under `--json`), and
/// returns the error count. Core projects print through [`emit_checker_problems`] instead
/// (SAL-A03); this emitter remains for the legacy arm at the head of [`build_checked_with`]
/// (W9-3) until `legacy_conv` yields problems too (K-item). Formats and W3 handling are the
/// same on both paths.
///
/// W3 suppression, honestly: the provisional assumed-number note is never printed per finding —
/// not as a human frame and not as a `--json` diagnostic object. Human mode prints exactly one
/// stderr summary line when the count is positive ([`w3_suppressed_line`]); `--json` prints no
/// W3 object but counts every suppressed note in the closing `done` summary under
/// `summary.warnings` (see [`json_finish`]).
pub(crate) fn emit_core_checker(dir: &Path, diags: &[CoreDiag], json: bool) -> usize {
    let (errors, _, suppressed) = crate::core_build::core_diag_split(diags);
    if json {
        let mut notes = crate::anlam::TrapNotes::default();
        for d in diags {
            if d.code == uw_core::error::W_ASSUMED_NUMBER {
                // Counted in the closing `done` summary, not printed per finding (see the split).
                JSON_WARNINGS.fetch_add(1, Ordering::Relaxed);
                continue;
            }
            json_diag(core_diag_json(dir, d, &mut notes));
        }
    } else {
        let rendered: Vec<String> = diags
            .iter()
            .filter(|d| d.code != uw_core::error::W_ASSUMED_NUMBER)
            .map(|d| d.rendered.clone())
            .collect();
        if !rendered.is_empty() {
            crate::anlam::eprint_noted(rendered);
        }
        // The suppressed W3s are confessed in one stderr line, never per finding (see the docs).
        if let Some(line) = w3_suppressed_line(suppressed) {
            eprintln!("{line}");
        }
    }
    errors
}

/// Steps 3-5 of `uw build` for checked patches, whatever made them (a `.uw` mod folder, or a core
/// language project, `crate::core_build`): emit the overlay, run the kit in staging, install.
#[cfg(test)]
pub fn build_checked(dir: &Path, checked: &uw_check::Checked, opts: Options) -> Result<(), String> {
    build_checked_with(dir, checked, opts, &mut |_, _, _| Ok(()))
}

/// [`build_checked`] with a check run after the kit built the mod and before it is installed:
/// `before_install(work folder, staging folder, Python 2.7)`; an `Err` stops the build with nothing installed.
#[cfg(test)]
pub fn build_checked_with(
    dir: &Path,
    checked: &uw_check::Checked,
    opts: Options,
    before_install: &mut dyn FnMut(&Path, &Path, &Path) -> Result<(), String>,
) -> Result<(), String> {
    // SAL-E04 (M4): snapshot the save locks now; the gate itself runs after the kit build,
    // before install. Callers who write locks before this tail (the core path) must use
    // [`build_checked_with_snapshot`] with a snapshot taken before their first write.
    let sal_e04_before = sal_e04_snapshot(dir);
    build_checked_with_snapshot(dir, checked, opts, before_install, &sal_e04_before, None)
}

/// [`build_checked_with`] with the SAL-E04 snapshot taken by the caller. `legacy_sources`
/// threads the exact sources the caller checked (the legacy checker gate runs over them);
/// `None` falls back to re-reading the folder (direct callers and tests).
pub fn build_checked_with_snapshot(
    dir: &Path,
    checked: &uw_check::Checked,
    opts: Options,
    before_install: &mut dyn FnMut(&Path, &Path, &Path) -> Result<(), String>,
    sal_e04_before: &[(String, String)],
    legacy_sources: Option<&[uw_check::Source]>,
) -> Result<(), String> {
    let dir = dir.to_path_buf();
    // No core checker/scale gate here any more (W9-16 K1): for a core project it runs inside
    // `core_build::lower_project_gated`, before `core_build::run` writes either lock, and its
    // findings are printed there at the old gate's point (`emit_checker_problems`).
    // Legacy arm (W8-40 phase 0, W9-3): a legacy folder reaches this shared tail with no
    // checker findings, so its sources are re-read here (threading `Checked`'s sources in is
    // a later cleanup) and the converted checker runs over them through the shared emitter
    // (errors fail below; W3s are suppressed there, counted in the `done` summary).
    if !crate::core_build::is_core_project(&dir) {
        // The gate runs over the very sources this build checked. `build::run` threads them in
        // (`legacy_sources`), so no second read can fail or drift; the re-read fallback serves
        // direct callers (tests build a synthetic `Checked` with no folder behind it), and
        // there a read failure is reported unless the folder simply holds no sources at all.
        let gate_diags = match legacy_sources {
            Some(sources) => {
                let (diags, _skipped) = crate::legacy_conv::check_sources_for_check(sources);
                Some(diags)
            }
            None => match folder(&dir) {
                Ok((legacy_dir, paths)) => {
                    let legacy_checked = match check_sources(&legacy_dir, &paths, None) {
                        Ok(checked) => checked,
                        Err(CheckFailure::Message(message)) => return Err(message),
                        Err(CheckFailure::Parse(problems)) | Err(CheckFailure::Errors(problems)) => {
                            return Err(format!(
                                "{} problem(s) re-checking the legacy project; nothing was built",
                                problems.len()
                            ));
                        }
                    };
                    let (diags, _skipped) = crate::legacy_conv::check_sources_for_check(&legacy_checked.sources);
                    Some(diags)
                }
                Err(message) => {
                    if legacy_uw_files_present(&dir) {
                        return Err(message);
                    }
                    None
                }
            },
        };
        if let Some(diags) = gate_diags {
            let errors = emit_core_checker(&dir, &diags, opts.json);
            if errors > 0 {
                return Err(format!(
                    "{} {} found; nothing was built",
                    errors,
                    if errors == 1 { "error" } else { "errors" }
                ));
            }
        }
    }
    // 3. Emit the overlay.
    let kit = crate::setup::ensure_kit(&dir, opts.kit, false)?;
    let work = crate::setup::build_work_dir(&dir, &checked.name);
    let overlay = work.join("overlay");
    reset_dir(&overlay, OVERLAY_MARKER)?;
    let emit_timer = crate::debug_counters::PhaseTimer::start(crate::debug_counters::Phase::Emit, 0);
    let emitted = uw_emit::emit(checked, opts.debug);
    drop(emit_timer);
    crate::debug_counters::global_add_units(crate::debug_counters::Phase::Emit, emitted.files.len() as u64);
    if opts.debug && !opts.json {
        println!("debug     every menu will print its id in game (uw: menu-...)");
    }
    for file in &emitted.files {
        write(&overlay.join(&file.name), &file.text)?;
    }
    for module in &emitted.native_modules {
        let from = kit.join(format!("{module}.py"));
        fs::copy(&from, overlay.join(format!("native_{module}.py"))).map_err(|e| format!("{}: {e}", from.display()))?;
    }
    if opts.json {
        json_event(serde_json::json!({"event": "generated", "dir": overlay.display().to_string(), "files": emitted.files.len()}));
    } else if opts.verbose {
        println!("[2/4] Kod üretimi   {} dosya -> {}", emitted.files.len(), overlay.display());
    } else {
        println!("[2/4] Kod üretimi   {} dosya hazırlandı", emitted.files.len());
    }

    // 3b. A6.0 `--experiment <dosya.py|->`: append the raw `uw_runtime` patch to the fresh overlay
    // (in place, per the patchload contract: the overlay is this build's disposable staging copy,
    // the kit and the project are never written) after UW's wrappers exist and before the kit
    // runs. This is before the Python lookup too, so an unknown op is refused before kitrun (and
    // a bogus Python still shows the applied patch in the overlay). No flag, no work at all.
    if let Some(experiment) = opts.experiment.clone() {
        let (source, label) = if experiment == Path::new("-") {
            use std::io::Read as _;
            let mut text = String::new();
            std::io::stdin().read_to_string(&mut text).map_err(|e| format!("stdin: {e}"))?;
            (text, "-".to_owned())
        } else {
            let text = fs::read_to_string(&experiment)
                .map_err(|e| format!("{}: {e}", experiment.display()))?;
            (text, experiment.display().to_string())
        };
        let atlas = crate::atlas_path(opts.atlas.clone())
            .ok()
            .and_then(|path| uw_atlas::Atlas::from_path(&path).ok());
        let applied = crate::patchload::append_experiment_to_staging(
            &overlay,
            &source,
            &label,
            atlas.as_ref(),
            Some(&kit),
        )?;
        if opts.json {
            json_event(serde_json::json!({
                "event": "experiment",
                "file": label,
                "report": applied.report,
                "ops": applied.ops,
                "files": applied.files.iter().map(|f| f.display().to_string()).collect::<Vec<_>>(),
            }));
        } else {
            println!("{}", applied.report);
        }
    }

    // 4. Run the kit.
    let python = crate::setup::find_python27(opts.python).ok_or_else(|| {
        format!(
            "Python 2.7 not found (checked bundled python27/ and {}); pass --python <python.exe>",
            uw_kitrun::DEFAULT_PYTHON27
        )
    })?;
    if opts.json {
        json_event(serde_json::json!({"event": "building"}));
    } else {
        println!("[3/4] Kit derleme   Module System 1.171 çalışıyor (yaklaşık 20–30 sn)…");
    }
    let python_used = python.clone();
    let stage = uw_kitrun::StageOptions {
        kit,
        staging: work.join("staging"),
        no_ids: false,
        overlay: Some(overlay),
        kept: kept_order(&dir),
    };
    let report = uw_kitrun::build(&stage, &python).map_err(|e| e.to_string())?;
    crate::debug_counters::global_record_kit_report(&report);
    if !report.failed_steps.is_empty() {
        for step in report.steps.iter().filter(|s| s.exit != 0) {
            eprintln!("kit step {} failed:", step.step);
            let tail: Vec<&str> = step.stderr.lines().rev().take(12).collect();
            for line in tail.into_iter().rev() {
                eprintln!("    {line}");
            }
        }
        return Err("the kit rejected the generated files (see above); this is a uw bug if `uw build` printed no error before".into());
    }
    let problems: Vec<&String> = report.steps.iter().flat_map(|s| &s.problems).collect();
    for line in &problems {
        eprintln!("{}", crate::anlam::with_trap_notes(format!("kit warning: {line}")));
    }
    let out = work.join("staging").join("out");
    if opts.json {
        json_event(serde_json::json!({"event": "built", "files": report.outputs.len(), "seconds": report.total_seconds}));
    } else {
        println!("      ✓ {} dosya {:.0} sn içinde derlendi", report.outputs.len(), report.total_seconds);
    }
    save_kept_order(&dir, &out, opts.json)?;
    before_install(&work, &work.join("staging"), &python_used)?;
    // SAL-E04 (M4): the 3-line record-effect report; a `KAYIT KIRAR` effect stops the build
    // here (nothing installed) unless `--save-break-ok` was given.
    sal_e04_report_and_gate(&dir, sal_e04_before, opts.save_break_ok, opts.json)?;

    // 5. Install.
    if !opts.install {
        if opts.json {
            json_event(serde_json::json!({"event": "output", "dir": out.display().to_string(), "installed": false}));
        } else {
            println!("[4/4] Çıktı         {} (--no-install)", out.display());
        }
        return Ok(());
    }
    let modules = opts.modules.or_else(find_modules).ok_or(
        "Warband's Modules folder not found; pass --modules <folder> or --no-install",
    )?;
    let dest = crate::debug_counters::global_measure(crate::debug_counters::Phase::Install, 0, || {
        install(&out, &modules, &checked.name)
    })?;
    if opts.json {
        json_event(serde_json::json!({"event": "installed", "dest": dest.display().to_string()}));
    } else {
        println!("[4/4] Kurulum       {}", dest.display());
        println!("✓ Hazır — Warband başlatıcısında '{}' modunu seçebilirsin.", checked.name);
    }
    Ok(())
}

/// Next to `slots.lock`: the kit's global variable and quick string lists of the last build. Saved
/// games keep these numbers, so the next build starts from them and only appends (`uw_kitrun::Kept`).
pub const KEPT_FILES: [(&str, &str); 2] = [("variables.lock", "variables.txt"), ("quick_strings.lock", "quick_strings.txt")];

/// The kept lists of the project in `dir` (none on its first build).
pub fn kept_order(dir: &Path) -> uw_kitrun::Kept {
    let [(vars, _), (qstr, _)] = KEPT_FILES;
    uw_kitrun::Kept {
        variables: uw_kitrun::read_latin1(&dir.join(vars)),
        quick_strings: uw_kitrun::read_latin1(&dir.join(qstr)),
    }
}

/// Copies the kit's new lists from `out` into the project when they changed.
pub fn save_kept_order(dir: &Path, out: &Path, json: bool) -> Result<(), String> {
    for (lock, kit_file) in KEPT_FILES {
        let Some(text) = uw_kitrun::read_latin1(&out.join(kit_file)) else { continue };
        let path = dir.join(lock);
        if uw_kitrun::read_latin1(&path).as_deref() != Some(text.as_str()) {
            atomic_write_bytes(&path, &uw_kitrun::to_latin1(&text))?;
            if json {
                json_event(serde_json::json!({"event": "wrote", "file": lock}));
            } else {
                println!("wrote     {lock} (commit it: saved games depend on this order)");
            }
        }
    }
    Ok(())
}

// --- SAL-E04 (M4): record-effect report + `--save-break-ok` ---
//
// Every finished build ends with a 3-line record-effect report (ROADMAP M4, DIL_V1 §15):
// `silent` when the save locks only grew, `warning` when a flow's shape/gen changed (saved
// copies of the old gen cancel on load, the D6 semantics), and `KAYIT KIRAR` when a locked
// number would change (a slots.lock value or scale/base, a lost flows.lock fid, or a reordered
// variables/quick-strings list — the numbers saved games carry). A breaking effect errors by
// default and blocks the install; `--save-break-ok` accepts it explicitly.
//
// The snapshot is taken before any lock of this build is written — at the head of
// `build_checked_with` on the legacy path, and at the entry of `core_build::run` on the core
// path (threaded into the shared tail through `build_checked_with_snapshot`, because the core
// path writes `slots.lock`/`flows.lock` before the tail starts) — and compared after the kit
// ran and the kept lists were saved, before install. A refusal restores every save lock to
// the snapshot (see [`sal_e04_report_and_gate`]), so a breaking change cannot slip past on
// the second run. `native.lock` is not compared (its fingerprint guard has `--relock`).

/// The save locks the record-effect report compares (see the module note above).
const SAL_E04_LOCKS: [&str; 6] = ["slots.lock", "flows.lock", "variables.lock", "quick_strings.lock", ORDER_LOCK, uw_decomp::fields::LOCK];

/// Which number each faction, troop, item … had: a saved game knows them by it.
pub const ORDER_LOCK: &str = "order.lock";

/// The tables a saved game has numbers of.
const SAVED_TABLES: [&str; 6] = ["factions", "troops", "items", "parties", "party_templates", "quests"];

/// The text of [`ORDER_LOCK`]; `names` gives the names of a table's records in order.
pub fn order_lock(names: &dyn Fn(&str) -> Vec<String>) -> String {
    let mut out = String::from("# Written by `uw build`: the number of every record. Saved games depend on it.\n");
    for table in SAVED_TABLES {
        out.push_str(&format!("\n[{table}]\n"));
        let mut seen: std::collections::HashMap<String, usize> = Default::default();
        for (at, name) in names(table).into_iter().enumerate() {
            let turn = seen.entry(name.clone()).or_default();
            *turn += 1;
            let turn = if *turn > 1 { format!("#{turn}") } else { String::new() };
            out.push_str(&format!("\"{name}{turn}\" = {at}\n"));
        }
    }
    out
}

/// What one build did to the save locks: breaking details, warning details, how many entries
/// were added, and a per-lock summary line for the report.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct SalE04Effect {
    pub breaking: Vec<String>,
    pub warnings: Vec<String>,
    pub added: usize,
    /// `(lock, breaking, warnings, added)` per lock that changed, in [`SAL_E04_LOCKS`] order.
    pub locks: Vec<(String, usize, usize, usize)>,
}

impl SalE04Effect {
    /// `silent`, `warning`, or `breaking` (the JSON `save_effect` event's `effect` word).
    pub fn sal_e04_verdict(&self) -> &'static str {
        if !self.breaking.is_empty() {
            "breaking"
        } else if !self.warnings.is_empty() {
            "warning"
        } else {
            "silent"
        }
    }
}

/// The lock family's texts in `dir` (only the files that exist), in a fixed order.
pub fn sal_e04_snapshot(dir: &Path) -> Vec<(String, String)> {
    SAL_E04_LOCKS
        .iter()
        .filter_map(|name| uw_kitrun::read_latin1(&dir.join(name)).map(|text| ((*name).to_owned(), text)))
        .collect()
}

/// The entries of a plain-TOML lock as normalized `section.key -> value` pairs (quotes and
/// whitespace stripped; comments and blanks skipped), so a format upgrade that only adds
/// lines compares equal on everything that was already there. A repeated key is reported in
/// the second return (with the first value kept): a hand-edited lock must not hide a breaking
/// change behind the last duplicate.
fn sal_e04_toml_entries(text: &str) -> (std::collections::BTreeMap<String, String>, Vec<String>) {
    let mut section = String::new();
    let mut entries = std::collections::BTreeMap::new();
    let mut duplicates: Vec<String> = Vec::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(head) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            section = head.trim().to_owned();
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            let key = key.trim().trim_matches('"');
            let dotted = if section.is_empty() { key.to_owned() } else { format!("{section}.{key}") };
            if entries.contains_key(&dotted) {
                duplicates.push(dotted);
            } else {
                entries.insert(dotted, value.trim().to_owned());
            }
        }
    }
    (entries, duplicates)
}

/// The `fid` of a flows.lock inline-table value (`{ fid = 2, gen = 1, … }`), as written.
fn sal_e04_fid(value: &str) -> Option<String> {
    value.split(',').find_map(|segment| {
        let segment = segment.trim().trim_start_matches('{').trim();
        segment
            .strip_prefix("fid")
            .map(|rest| rest.trim().trim_start_matches('=').trim().trim_end_matches('}').trim().to_owned())
    })
}

/// The lines of an ordered-list lock (variables: one name per line; quick strings: a count
/// line, then `id text` lines whose id is the saved index, so the count line never counts).
fn sal_e04_ordered_lines(name: &str, text: &str) -> Vec<String> {
    let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
    if name == "quick_strings.lock" {
        lines.next();
    }
    lines.map(str::to_owned).collect()
}

/// Why the numbers of `table` are not what saved games know, one line for each thing the modder did, and how to
/// keep the saves. Nothing when every record has the number it had.
fn order_breaks(table: &str, old: &std::collections::BTreeMap<String, String>, new: &std::collections::BTreeMap<String, String>) -> Vec<String> {
    let names = |entries: &std::collections::BTreeMap<String, String>| {
        let mut names: Vec<(usize, String)> = entries.iter().filter_map(|(key, value)| Some((value.parse().ok()?, key.strip_prefix(table)?.strip_prefix('.')?.to_owned()))).collect();
        names.sort();
        names.into_iter().map(|(_, name)| name).collect::<Vec<_>>()
    };
    let (before, after) = (names(old), names(new));
    let (was, is): (std::collections::HashSet<&String>, std::collections::HashSet<&String>) = (before.iter().collect(), after.iter().collect());
    let records = |n: usize| if n == 1 { "1 record".to_owned() } else { format!("{n} records") };
    let mut out = Vec::new();
    for (at, name) in before.iter().enumerate().filter(|(_, name)| !is.contains(name)) {
        let behind = before[at + 1..].iter().filter(|name| is.contains(name)).count();
        let shift = if behind > 0 { format!(", and the {} after it moved up to fill its place", records(behind)) } else { String::new() };
        out.push(format!("{table}: `{name}` (number {at}) was taken out or renamed{shift}. Put it back under the same name to keep old saves; it may be empty, as long as it is there"));
    }
    for (at, name) in after.iter().enumerate().filter(|(_, name)| !was.contains(name)) {
        let behind = after[at + 1..].iter().filter(|name| was.contains(name)).count();
        if behind > 0 {
            out.push(format!("{table}: new `{name}` stands in the middle, at number {at}, and pushed the {} after it down. Take its `after` or `group` line out, so it goes to the end, to keep old saves", records(behind)));
        }
    }
    // of those that were there and still are, the fewest that have to have moved for the new order
    let was_at: std::collections::HashMap<&String, usize> = before.iter().enumerate().map(|(at, name)| (name, at)).collect();
    let stay: Vec<(usize, &String)> = after.iter().enumerate().filter(|(_, name)| was.contains(name)).collect();
    // the longest run of them whose old numbers still go up: `ends[n]` is where the best run of n + 1 ends
    let (mut ends, mut back): (Vec<usize>, Vec<Option<usize>>) = (Vec::new(), Vec::new());
    for (n, (_, name)) in stay.iter().enumerate() {
        let at = ends.partition_point(|end| was_at[stay[*end].1] < was_at[name]);
        back.push(at.checked_sub(1).map(|at| ends[at]));
        if at == ends.len() { ends.push(n) } else { ends[at] = n }
    }
    let mut still = std::collections::HashSet::new();
    let mut next = ends.last().copied();
    while let Some(n) = next {
        still.insert(n);
        next = back[n];
    }
    let moved: Vec<&(usize, &String)> = stay.iter().enumerate().filter(|(n, _)| !still.contains(n)).map(|(_, one)| one).collect();
    if moved.len() > 5 {
        out.push(format!("{table}: {} changed places, `{}` among them. Put them back in the order they had to keep old saves", records(moved.len()), moved[0].1));
    } else {
        out.extend(moved.iter().map(|(at, name)| {
            format!("{table}: `{name}` moved from number {} to {at}, and the ones between with it. Put it back where it was (without a new `after` or `group` line) to keep old saves", was_at[name])
        }));
    }
    out
}

/// Compares the lock texts from before the build with the ones after it and classifies the
/// effect (see the SAL-E04 note above). Pure and deterministic: details come out in sorted
/// key order, never in filesystem or hash order.
pub fn sal_e04_record_effect(
    before: &[(String, String)],
    after: &[(String, String)],
) -> SalE04Effect {
    fn find<'a>(list: &'a [(String, String)], name: &str) -> Option<&'a str> {
        list.iter().find(|(n, _)| n == name).map(|(_, t)| t.as_str())
    }
    let mut effect = SalE04Effect::default();
    for name in SAL_E04_LOCKS {
        let (b_breaking, b_warnings) = (effect.breaking.len(), effect.warnings.len());
        let mut added = 0usize;
        match (find(before, name), find(after, name)) {
            (None, None) => {}
            (None, Some(text)) => {
                added = if name == "variables.lock" || name == "quick_strings.lock" {
                    sal_e04_ordered_lines(name, text).len()
                } else {
                    let (entries, duplicates) = sal_e04_toml_entries(text);
                    for dup in &duplicates {
                        effect.breaking.push(format!("{name}: duplicate key `{dup}` in the lock (the first value was compared)"));
                    }
                    entries.len()
                };
            }
            (Some(_), None) => effect.breaking.push(format!("{name} is gone (it was there before this build)")),
            (Some(old), Some(new)) if old == new => {}
            (Some(old), Some(new)) => match name {
                "flows.lock" => {
                    let (o, o_dups) = sal_e04_toml_entries(old);
                    let (n, n_dups) = sal_e04_toml_entries(new);
                    for dup in o_dups.iter().chain(&n_dups) {
                        effect.breaking.push(format!("{name}: duplicate key `{dup}` in the lock (the first value was compared)"));
                    }
                    for (key, old_value) in &o {
                        match n.get(key) {
                            None => effect.breaking.push(format!(
                                "{key} removed from flows.lock (fid {} lost)",
                                sal_e04_fid(old_value).as_deref().unwrap_or("?")
                            )),
                            Some(new_value) if new_value != old_value => {
                                if sal_e04_fid(old_value) != sal_e04_fid(new_value) {
                                    effect.breaking.push(format!(
                                        "{key}: fid {} -> {}",
                                        sal_e04_fid(old_value).as_deref().unwrap_or("?"),
                                        sal_e04_fid(new_value).as_deref().unwrap_or("?")
                                    ));
                                } else {
                                    effect.warnings.push(format!(
                                        "{key}: shape/gen changed in flows.lock (saved copies of the old gen cancel on load)"
                                    ));
                                }
                            }
                            Some(_) => {}
                        }
                    }
                    added = n.keys().filter(|k| !o.contains_key(*k)).count();
                }
                uw_decomp::fields::LOCK => {
                    let (moved, new) = uw_decomp::fields::moved(old, new);
                    effect.breaking.extend(moved);
                    added = new;
                }
                ORDER_LOCK => {
                    let ((o, _), (n, _)) = (sal_e04_toml_entries(old), sal_e04_toml_entries(new));
                    for table in SAVED_TABLES {
                        effect.breaking.extend(order_breaks(table, &o, &n));
                    }
                    added = n.keys().filter(|k| !o.contains_key(*k)).count();
                }
                "variables.lock" | "quick_strings.lock" => {
                    let (o, n) = (sal_e04_ordered_lines(name, old), sal_e04_ordered_lines(name, new));
                    let what = if name == "variables.lock" { "global" } else { "quick-string" };
                    if n.len() >= o.len() && n[..o.len()] == o[..] {
                        added = n.len() - o.len();
                    } else if let Some(i) = o.iter().zip(&n).position(|(a, b)| a != b) {
                        effect.breaking.push(format!(
                            "{name}: {what} {i} changed ('{}' -> '{}'); saved indices shifted",
                            o[i], n[i]
                        ));
                        added = n.len().saturating_sub(o.len());
                    } else {
                        effect.breaking.push(format!(
                            "{name}: shrank from {} to {} entries; saved indices shifted",
                            o.len(),
                            n.len()
                        ));
                    }
                }
                _ => {
                    let (o, o_dups) = sal_e04_toml_entries(old);
                    let (n, n_dups) = sal_e04_toml_entries(new);
                    for dup in o_dups.iter().chain(&n_dups) {
                        effect.breaking.push(format!("{name}: duplicate key `{dup}` in the lock (the first value was compared)"));
                    }
                    for (key, old_value) in &o {
                        match n.get(key) {
                            None => effect
                                .breaking
                                .push(format!("{key} removed from {name} (was {old_value}); its number is lost")),
                            Some(new_value) if new_value != old_value => effect
                                .breaking
                                .push(format!("{key}: {old_value} -> {new_value} in {name}")),
                            Some(_) => {}
                        }
                    }
                    added = n.keys().filter(|k| !o.contains_key(*k)).count();
                }
            },
        }
        effect.added += added;
        let (rb, rw) = (effect.breaking.len() - b_breaking, effect.warnings.len() - b_warnings);
        if rb > 0 || rw > 0 || added > 0 {
            effect.locks.push((name.to_owned(), rb, rw, added));
        }
    }
    effect
}

/// The 3-line record-effect report (human mode): verdict, per-lock counts, consequence.
pub fn sal_e04_render(effect: &SalE04Effect, save_break_ok: bool) -> String {
    let verdict = match effect.sal_e04_verdict() {
        "breaking" => "BREAKS OLD SAVES",
        other => other,
    };
    let counts = if effect.locks.is_empty() {
        "locks unchanged".to_owned()
    } else {
        effect
            .locks
            .iter()
            .map(|(lock, b, w, a)| format!("{lock}: {b} breaking, {w} warning, +{a} added"))
            .collect::<Vec<_>>()
            .join("; ")
    };
    let consequence = match effect.sal_e04_verdict() {
        "breaking" if save_break_ok => "accepted (--save-break-ok): old saves may break".to_owned(),
        "breaking" => "install blocked: rerun with --save-break-ok to accept (old saves may break)".to_owned(),
        "warning" => "old saves stay valid (saved flow copies of bumped gens cancel on load)".to_owned(),
        _ => "old saves stay valid".to_owned(),
    };
    // each thing that breaks them on a line of its own, the first few of many
    let shown = effect.breaking.iter().take(10).map(|why| format!("  - {why}\n")).collect::<String>();
    let more = if effect.breaking.len() > 10 { format!("  - and {} more\n", effect.breaking.len() - 10) } else { String::new() };
    format!("record effect: {verdict}\n  {counts}\n{shown}{more}  {consequence}\n")
}

/// The install gate: a breaking record effect is an error unless `--save-break-ok` was given.
pub fn sal_e04_gate(effect: &SalE04Effect, save_break_ok: bool) -> Result<(), String> {
    if effect.breaking.is_empty() || save_break_ok {
        return Ok(());
    }
    let more = if effect.breaking.len() > 1 {
        format!(" (+{} more)", effect.breaking.len() - 1)
    } else {
        String::new()
    };
    Err(format!(
        "this breaks old saves: {}{}; nothing was installed - rerun with --save-break-ok to accept the break (old saves may stop loading)",
        effect.breaking[0], more
    ))
}

/// Narrates the record effect of the finished kit run (human lines, or the `save_effect`
/// NDJSON event plus the same lines on stderr) and applies the install gate.
///
/// A refusal also puts the save locks back to the snapshot: by the time the gate runs, this
/// build may already have written them (the core path writes `slots.lock`/`flows.lock` before
/// the shared tail, the tail itself saves the kept lists). Without the restore, the next build
/// would take the new locks as its baseline and the break would pass silently — the gate would
/// have spent its one refusal on nothing.
pub fn sal_e04_report_and_gate(
    dir: &Path,
    before: &[(String, String)],
    save_break_ok: bool,
    json: bool,
) -> Result<(), String> {
    sal_e04_report_placed(dir, before, save_break_ok, json, &|_, _| None)
}

/// [`sal_e04_report_and_gate`], where `said` knows the file and line a record (its table and name) stands at.
pub fn sal_e04_report_placed(
    dir: &Path,
    before: &[(String, String)],
    save_break_ok: bool,
    json: bool,
    said: &dyn Fn(&str, &str) -> Option<String>,
) -> Result<(), String> {
    let mut effect = sal_e04_record_effect(before, &sal_e04_snapshot(dir));
    let pascal = uw_decomp::project::source::is_pascal(dir);
    for why in &mut effect.breaking {
        let at = why.split_once(": ").and_then(|(table, rest)| said(table, rest.split('`').nth(1)?));
        // a name as the modder writes it
        if pascal
            && let Some((before, rest)) = why.split_once('`')
            && let Some((name, after)) = rest.split_once('`')
            && SAVED_TABLES.iter().any(|table| before.starts_with(table))
        {
            *why = format!("{before}`{}`{after}", uw_core::pascal::camel(name, true));
        }
        if let Some(at) = at {
            *why = format!("{at}: {why}");
        }
    }
    if json {
        json_event(serde_json::json!({
            "event": "save_effect",
            "effect": effect.sal_e04_verdict(),
            "breaking": effect.breaking,
            "warnings": effect.warnings,
            "added": effect.added,
            "save_break_ok": save_break_ok,
        }));
        eprint!("{}", sal_e04_render(&effect, save_break_ok));
    } else {
        print!("{}", sal_e04_render(&effect, save_break_ok));
    }
    match sal_e04_gate(&effect, save_break_ok) {
        Ok(()) => Ok(()),
        Err(message) => Err(format!("{message}{}", restore_sal_e04_snapshot(dir, before))),
    }
}

/// Puts every save lock back to its snapshot text (and removes locks the build created where
/// none was before), atomically. Returns the note to append to the refusal message; a lock
/// that cannot be restored is named, never silently dropped.
fn restore_sal_e04_snapshot(dir: &Path, before: &[(String, String)]) -> String {
    let mut failures: Vec<String> = Vec::new();
    for name in SAL_E04_LOCKS {
        let path = dir.join(name);
        let result = match before.iter().find(|(n, _)| n == name) {
            Some((_, text)) => atomic_write_bytes(&path, &uw_kitrun::to_latin1(text)),
            None => {
                if path.exists() {
                    // A lock this build created: removing it returns the project to its exact
                    // pre-build state. (Best effort: a vanished file is already the goal state.)
                    match fs::remove_file(&path) {
                        Ok(()) => Ok(()),
                        Err(_) if !path.exists() => Ok(()),
                        Err(e) => Err(format!("{e}")),
                    }
                } else {
                    Ok(())
                }
            }
        };
        if let Err(e) = result {
            failures.push(format!("{name} ({e})"));
        }
    }
    if failures.is_empty() {
        "; the save locks were restored to their pre-build contents".to_owned()
    } else {
        format!(
            "; WARNING: the save locks could not be fully restored ({}) — check them by hand before the next build",
            failures.join(", ")
        )
    }
}

/// K13 build report: every Native target overridden, wrapped, or disabled by this build, its edit
/// form (`replace`, `when false`, `conditional`, `wrap`, `text`, `record`), and its `native.lock`
/// status (`locked`, `locked (new)`, `relocked`, `unlocked`). Deterministic (sorted by target).
pub fn override_report(
    lowered: &uw_core::Lowered,
    atlas: &uw_atlas::Atlas,
    locked: &[crate::native_guard::LockedEntry],
    applied: Option<&crate::native_guard::Applied>,
) -> String {
    use std::collections::{BTreeMap, BTreeSet};
    use uw_core::{Arg, BlockEdit, EditAt, EditChange};

    // target display -> (lock_key, forms)
    let mut rows: BTreeMap<String, (Option<String>, Vec<&'static str>)> = BTreeMap::new();
    let add = |rows: &mut BTreeMap<String, (Option<String>, Vec<&'static str>)>,
               target: String,
               lock_key: Option<String>,
               form: &'static str| {
        let entry = rows.entry(target).or_insert_with(|| (lock_key.clone(), Vec::new()));
        if entry.0.is_none() {
            entry.0 = lock_key;
        }
        if !entry.1.contains(&form) {
            entry.1.push(form);
        }
    };

    for (table, id, ops) in &lowered.overrides {
        if table == "scripts" {
            let form = if ops.as_deref().is_none_or(<[_]>::is_empty) { "when false" } else { "replace" };
            add(&mut rows, format!("script.{id}"), Some(format!("scripts.{id}")), form);
        }
    }
    for (id, _) in lowered.script_prepends.iter().chain(&lowered.script_appends) {
        add(&mut rows, format!("script.{id}"), Some(format!("scripts.{id}")), "wrap");
    }
    for (menu, _) in &lowered.menu_appends {
        add(&mut rows, format!("menu.{menu}"), None, "wrap");
    }

    let menu_option_id = |menu_name: &str, opt_idx: usize| -> Option<String> {
        let (_, entry) = crate::native_guard::resolve_atlas_entry(atlas.tables.get("menus")?, menu_name)?;
        let val = entry.value.as_array().or_else(|| entry.value.get("list").and_then(serde_json::Value::as_array))?;
        let opts = val.get(5).and_then(|v| v.as_array().or_else(|| v.get("list").and_then(serde_json::Value::as_array)))?;
        let opt = opts.get(opt_idx)?;
        let items = opt.as_array().or_else(|| opt.get("list").and_then(serde_json::Value::as_array))?;
        items.first()?.as_str().map(str::to_owned)
    };

    let is_disable_cond = |ops: &[uw_core::Op]| {
        matches!(ops, [op] if op.name == "eq" && !op.neg && op.args == [Arg::Int(1), Arg::Int(0)])
    };

    for edit in &lowered.native_edits {
        let form = match &edit.change {
            EditChange::Record { .. } => "record",
            EditChange::Conditional { .. } => "conditional",
            EditChange::Text { .. } => "text",
            EditChange::Ops { how: BlockEdit::Prepend | BlockEdit::Append, .. } => "wrap",
            EditChange::Ops { how: BlockEdit::Replace, ops, .. } => {
                if ops.is_empty() || is_disable_cond(ops) {
                    "when false"
                } else {
                    "replace"
                }
            }
        };
        let (target, lock_key) = match &edit.at {
            EditAt::Entry { table, name } => {
                let kind = uw_core::lower::singular(table);
                // the name `native.lock` keeps (`name#n` when the kit repeats it)
                let key = atlas
                    .tables
                    .get(table.as_str())
                    .and_then(|t| crate::native_guard::resolve_atlas_entry(t, name))
                    .map_or_else(|| name.clone(), |(resolved, _)| resolved);
                let path = match &edit.change {
                    EditChange::Ops { path, .. }
                    | EditChange::Conditional { path, .. }
                    | EditChange::Text { path, .. } => path.as_slice(),
                    EditChange::Record { .. } => &[],
                };
                if table == "menus" && path.len() == 3 && path[0] == 5 {
                    let opt = menu_option_id(name, path[1]).unwrap_or_else(|| format!("[{}]", path[1]));
                    (format!("menu.{name}.{opt}"), Some(format!("menus.{key}.{opt}")))
                } else if table == "mission_templates" && path.len() == 3 && path[0] == 5 {
                    (format!("mission_template.{name}[{}]", path[1]), Some(format!("mission_templates.{key}[{}]", path[1])))
                } else if table == "presentations" && path.len() == 3 && path[0] == 3 {
                    (format!("presentation.{name}[{}]", path[1]), Some(format!("presentations.{key}[{}]", path[1])))
                } else {
                    (format!("{kind}.{name}"), Some(format!("{table}.{key}")))
                }
            }
            EditAt::Line { state, n } => (format!("dialog.{state}[{n}]"), Some(format!("dialogs.{state}[{n}]"))),
            EditAt::Indexed { table, index } => {
                let kind = uw_core::lower::singular(table);
                (format!("{kind}[{index}]"), Some(format!("{table}.{index}")))
            }
        };
        add(&mut rows, target, lock_key, form);
    }

    if rows.is_empty() {
        return String::new();
    }

    let locked_set: BTreeSet<String> = locked.iter().map(|e| format!("{}.{}", e.table, e.id)).collect();
    let added_set: BTreeSet<&str> = applied.map(|a| a.added.iter().map(String::as_str).collect()).unwrap_or_default();
    let relocked_set: BTreeSet<&str> =
        applied.map(|a| a.relocked.iter().map(String::as_str).collect()).unwrap_or_default();

    let mut out = format!(
        "overrides ({} Native target{}):\n",
        rows.len(),
        if rows.len() == 1 { "" } else { "s" }
    );
    for (target, (lock_key, forms)) in rows {
        let forms_str = forms.join(", ");
        let status = match lock_key.as_deref() {
            Some(k) if relocked_set.contains(k) => "relocked",
            Some(k) if added_set.contains(k) => "locked (new)",
            Some(k) if locked_set.contains(k) => "locked",
            _ => "unlocked",
        };
        out.push_str(&format!("  {target:<36} {forms_str:<20} {status}\n"));
    }
    out
}

/// What the mod makes unreachable in Native. A replaced menu body that leaves the menu
/// (`change_screen_*`, `jump_to_menu`) means the menu's own options never show, so all of that
/// menu's Native edges are cut; whatever the new code itself mentions still counts as reached.
pub fn impact_report(model: &crate::model::Model, checked: &uw_check::Checked) -> String {
    use crate::model::Target;
    let mut cut = Vec::new();
    let mut new_refs = Vec::new();
    for patch in &checked.patches {
        for op in &patch.ops {
            for arg in &op.args {
                if let uw_check::Value::Ref(text) = arg {
                    if let Some((table, entry)) = model.atlas.resolve_ref(text) {
                        new_refs.push(Target::Entry { table: table.to_owned(), index: entry.index });
                    }
                }
            }
        }
        let leaves = patch.ops.iter().any(|op| op.name.starts_with("change_screen_") || op.name == "jump_to_menu");
        if patch.module == "module_game_menus" && patch.action == uw_check::Action::ReplaceBody && leaves {
            let base = patch.entry.split('#').next().unwrap_or(&patch.entry);
            if let Some((table, entry)) = model.atlas.resolve_ref(&format!("mnu_{base}")) {
                cut.push(Target::Entry { table: table.to_owned(), index: entry.index });
            }
        }
    }
    let mut lost = crate::impact::unreachable_after(model, &cut);
    // Still reached through the new code.
    let mut seen = std::collections::BTreeSet::new();
    let mut queue = new_refs;
    while let Some(node) = queue.pop() {
        if seen.insert(node.clone()) {
            for (next, _) in model.outgoing(&node) {
                if matches!(next, Target::Entry { .. }) {
                    queue.push(next.clone());
                }
            }
        }
    }
    lost.retain(|t| !seen.contains(t));
    let mut report = crate::impact::render(model, &lost);
    // SAL-B18 (G7): entries the mod's new code still links to a menu it cut off.
    let link_problems = crate::impact::sal_b18_link_check(model, &cut);
    report.push_str(&crate::impact::sal_b18_render(model, &link_problems));
    // SAL-C18 (I8): world-relations links, only over an atlas that carries the world tables
    // (a fixture atlas without them would report every missing table instead of real breaks).
    let has_world_tables = ["factions", "parties", "party_templates", "troops", "scenes"]
        .iter()
        .all(|table| model.atlas.tables.contains_key(*table));
    if has_world_tables {
        let world = crate::impact::sal_c18_world_links(model);
        if !world.is_empty() {
            report.push_str(&format!("world links: {} problem(s):\n", world.len()));
            for line in &world {
                report.push_str(&format!("  {line}\n"));
            }
        }
    }
    report
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

/// The game names the check accepts (P5b): the mod folder's own `names.uw` when it has one, otherwise
/// the names [`uw_decomp::names::derive`] reads from the kit's display names. A bad `names.uw` is an
/// error, never a silent fallback to the kit references.
fn install_game_names(atlas: &mut uw_atlas::Atlas, dir: &Path) -> Result<(), String> {
    if dir.join(uw_decomp::names::FILE).is_file() {
        crate::new::install_names(atlas, dir)?;
    } else {
        let names = uw_decomp::names::derive(atlas);
        atlas.set_game_names(&uw_decomp::names::pairs(&names));
    }
    Ok(())
}

/// Empties `dir` for reuse; refuses a non-empty folder without `marker`.
pub(crate) fn reset_dir(dir: &Path, marker: &str) -> Result<(), String> {
    if dir.exists() {
        let empty = fs::read_dir(dir).map_err(|e| e.to_string())?.next().is_none();
        if !empty && !dir.join(marker).is_file() {
            return Err(format!("{} exists and was not made by uw; refusing to delete it", dir.display()));
        }
        fs::remove_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    write(&dir.join(marker), "made by uw; deleted and rebuilt on every `uw build`\n")
}

/// Writes `bytes` to `path` atomically: fully to a sibling temp file first (synced), then
/// renamed over the target, so a crash or power loss mid-write can never leave a truncated
/// lock behind — the old file either stands whole or the new one does. The temp file is made
/// with `create_new` (a fresh counter per attempt) and cleaned up on failure.
pub(crate) fn atomic_write_bytes(path: &Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write as _;
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let mut tmp: Option<PathBuf> = None;
    let mut file = None;
    for attempt in 0..100u32 {
        let candidate = dir.join(format!(".{name}.uw-tmp-{}-{attempt}", std::process::id()));
        match fs::OpenOptions::new().write(true).create_new(true).open(&candidate) {
            Ok(opened) => {
                tmp = Some(candidate);
                file = Some(opened);
                break;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("{}: {e}", candidate.display())),
        }
    }
    let (Some(tmp), Some(mut file)) = (tmp, file) else {
        return Err(format!("{}: could not create a temp file beside it", path.display()));
    };
    let cleanup = |e: String| {
        let _ = fs::remove_file(&tmp);
        e
    };
    file.write_all(bytes).map_err(|e| cleanup(format!("{}: {e}", tmp.display())))?;
    file.sync_all().map_err(|e| cleanup(format!("{}: {e}", tmp.display())))?;
    drop(file);
    fs::rename(&tmp, path).map_err(|e| cleanup(format!("{}: {e}", path.display())))?;
    Ok(())
}

/// [`atomic_write_bytes`] for UTF-8 text (the lock files).
pub(crate) fn atomic_write(path: &Path, text: &str) -> Result<(), String> {
    atomic_write_bytes(path, text.as_bytes())
}

pub(crate) fn copy_tree(from: &Path, to: &Path) -> Result<(), String> {
    fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
    for entry in fs::read_dir(from).map_err(|e| format!("{}: {e}", from.display()))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let target = to.join(entry.file_name());
        if entry.file_type().map_err(|e| e.to_string())?.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), &target).map_err(|e| format!("{}: {e}", entry.path().display()))?;
        }
    }
    Ok(())
}

/// The base module's files for a new install. A file the last install (`old`, made by uw) has unchanged is linked
/// from there instead of copied: a mod with a gigabyte of pictures installs at once. Never linked to the base itself,
/// so nothing done to the mod reaches it; `old` goes away when the new install stands.
fn stage_base(base: &Path, old: &Path, to: &Path) -> Result<(), String> {
    fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
    let stamp = |path: &Path| fs::metadata(path).ok().filter(|meta| meta.is_file()).and_then(|meta| Some((meta.len(), meta.modified().ok()?)));
    for entry in fs::read_dir(base).map_err(|e| format!("{}: {e}", base.display()))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let (from, last, target) = (entry.path(), old.join(entry.file_name()), to.join(entry.file_name()));
        if entry.file_type().map_err(|e| e.to_string())?.is_dir() {
            stage_base(&from, &last, &target)?;
        } else if stamp(&last).is_none_or(|last| stamp(&from) != Some(last)) || fs::hard_link(&last, &target).is_err() {
            fs::copy(&from, &target).map_err(|e| format!("{}: {e}", from.display()))?;
        }
    }
    Ok(())
}

/// [`copy_tree`] over files that may be links: each is taken away first, so the last install keeps its own.
fn lay_over(from: &Path, to: &Path) -> Result<(), String> {
    fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
    for entry in fs::read_dir(from).map_err(|e| format!("{}: {e}", from.display()))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let target = to.join(entry.file_name());
        if entry.file_type().map_err(|e| e.to_string())?.is_dir() {
            lay_over(&entry.path(), &target)?;
        } else {
            if target.exists() {
                fs::remove_file(&target).map_err(|e| format!("{}: {e}", target.display()))?;
            }
            fs::copy(entry.path(), &target).map_err(|e| format!("{}: {e}", entry.path().display()))?;
        }
    }
    Ok(())
}

/// `<modules>/<name>` = a copy of `<modules>/Native` with the built files over it.
///
/// The new install is staged beside the destination and swapped in only once the copy is
/// complete (the old install is renamed aside first and put back if the swap fails): a copy
/// that dies halfway — disk full, a locked file — must never take the working install with it.
pub fn install(out: &Path, modules: &Path, name: &str) -> Result<PathBuf, String> {
    install_on(None, out, modules, name)
}

/// [`install`] over another module than Native (`base`).
pub fn install_on(base: Option<&Path>, out: &Path, modules: &Path, name: &str) -> Result<PathBuf, String> {
    let native = base.map_or_else(|| modules.join("Native"), Path::to_path_buf);
    if !native.join("module.ini").is_file() {
        return Err(format!("{} is not a Warband Native module folder", native.display()));
    }
    if name.eq_ignore_ascii_case("native") {
        return Err("a mod cannot be called Native".into());
    }
    // Defense in depth: every caller sanitizes the name today, but this entry deletes a folder,
    // so it checks the name itself — `../x` must never escape the Modules folder.
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err(format!("mod name '{name}' may only use letters, digits and _"));
    }
    let dest = modules.join(name);
    if dest == native {
        return Err(format!("this mod was opened from {}; give your own another name", native.display()));
    }
    if dest.exists() && !dest.join(MOD_MARKER).is_file() {
        return Err(format!(
            "{} already exists and was not made by uw; refusing to replace it (rename your mod or move that folder)",
            dest.display()
        ));
    }
    let staging = modules.join(format!(".{name}.uw-staging-{}", std::process::id()));
    let backup = modules.join(format!(".{name}.uw-backup-{}", std::process::id()));
    let _ = fs::remove_dir_all(&staging);
    let _ = fs::remove_dir_all(&backup);
    let staged = || -> Result<(), String> {
        stage_base(&native, &dest, &staging)?;
        write(&staging.join(MOD_MARKER), "made by uw build from Native + this mod; `uw build` replaces it\n")?;
        lay_over(out, &staging)
    };
    if let Err(e) = staged() {
        let _ = fs::remove_dir_all(&staging);
        return Err(e);
    }
    if dest.exists() {
        fs::rename(&dest, &backup).map_err(|e| {
            let _ = fs::remove_dir_all(&staging);
            format!("{}: {e}", dest.display())
        })?;
        if let Err(e) = fs::rename(&staging, &dest) {
            let _ = fs::rename(&backup, &dest); // put the working install back
            return Err(format!("{}: {e}", dest.display()));
        }
        let _ = fs::remove_dir_all(&backup);
    } else if let Err(e) = fs::rename(&staging, &dest) {
        let _ = fs::remove_dir_all(&staging);
        return Err(format!("{}: {e}", dest.display()));
    }
    Ok(dest)
}

/// Parses `(path, from_lib)` pairs in order. A lib file may hold only `fn` items (T-079): it is
/// UW's own word library, not a mod.
pub(crate) fn parse_sources(entries: &[(PathBuf, bool)]) -> Result<Vec<uw_check::Source>, String> {
    match parse_sources_collect(entries) {
        Ok(sources) => Ok(sources),
        Err(CheckFailure::Message(message)) => Err(message),
        Err(CheckFailure::Parse(problems)) | Err(CheckFailure::Errors(problems)) => {
            crate::anlam::eprint_noted(problems.iter().map(|p| p.diag.render(&p.file)));
            Err("fix the errors above and run `uw build` again".into())
        }
    }
}

/// [`parse_sources`] without the printing: `Err` is what the caller should show.
fn parse_sources_collect(entries: &[(PathBuf, bool)]) -> Result<Vec<uw_check::Source>, CheckFailure> {
    let mut sources = Vec::new();
    let mut problems = Vec::new();
    for (path, from_lib) in entries {
        let text = fs::read_to_string(path).map_err(|e| CheckFailure::Message(format!("{}: {e}", path.display())))?;
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let file = SourceFile::new(name, text);
        match uw_syntax::parse(&file.text) {
            Ok(tree) => {
                if *from_lib
                    && (tree.module.is_some()
                        || tree.items.iter().any(|item| !matches!(item, uw_syntax::Item::Fn { .. })))
                {
                    return Err(CheckFailure::Message(format!("{}: a lib file may only hold `fn` items", path.display())));
                }
                sources.push(uw_check::Source { file, tree });
            }
            Err(diag) => problems.push(Problem { path: path.clone(), file, diag }),
        }
    }
    if problems.is_empty() {
        Ok(sources)
    } else {
        Err(CheckFailure::Parse(problems))
    }
}

/// Every `.uw` file of the nearest `lib` folder (UW's own words), sorted.
pub(crate) fn lib_files(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let Some(lib) = find_lib(dir) else { return Ok(Vec::new()) };
    let mut paths: Vec<PathBuf> = Vec::new();
    for entry in fs::read_dir(&lib).map_err(|e| format!("{}: {e}", lib.display()))? {
        let entry = entry.map_err(|e| format!("{}: {e}", lib.display()))?;
        let path = entry.path();
        if path.extension().is_some_and(|x| x == "uw") {
            paths.push(path);
        }
    }
    paths.sort();
    Ok(paths)
}

/// The `lib` folder of this or a parent folder, found like the atlas.
fn find_lib(dir: &Path) -> Option<PathBuf> {
    let mut starts = vec![dir.to_path_buf()];
    if let Ok(cwd) = std::env::current_dir() {
        starts.push(cwd);
    }
    starts
        .iter()
        .flat_map(|s| s.ancestors().map(|a| a.join("lib")).collect::<Vec<_>>())
        .find(|p| p.is_dir())
}

pub(crate) fn find_up(dir: &Path, rel: &str) -> Option<PathBuf> {
    let mut starts = vec![dir.to_path_buf()];
    if let Ok(cwd) = std::env::current_dir() {
        starts.push(cwd);
    }
    starts
        .iter()
        .flat_map(|s| s.ancestors().map(|a| a.join(rel)).collect::<Vec<_>>())
        .find(|p| p.is_file())
}

/// A `Module_system*` folder with `build_module.bat` next to `dir` or one of its parents.
pub(crate) fn find_kit(dir: &Path) -> Option<PathBuf> {
    for ancestor in dir.ancestors() {
        let Ok(entries) = fs::read_dir(ancestor) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_lowercase();
            if name.starts_with("module_system") && path.join("build_module.bat").is_file() {
                return Some(path);
            }
        }
    }
    None
}

/// Warband's Modules folder (UW_MODULES, Steam libraries/VDF, Registry, GOG).
pub(crate) fn find_modules() -> Option<PathBuf> {
    crate::setup::find_modules()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("uw-build-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn fake_modules(root: &Path) -> (PathBuf, PathBuf) {
        let modules = root.join("Modules");
        fs::create_dir_all(modules.join("Native").join("Data")).unwrap();
        fs::write(modules.join("Native").join("module.ini"), "native").unwrap();
        fs::write(modules.join("Native").join("menus.txt"), "native menus").unwrap();
        fs::write(modules.join("Native").join("Data").join("x.txt"), "data").unwrap();
        let out = root.join("out");
        fs::create_dir_all(&out).unwrap();
        fs::write(out.join("menus.txt"), "uw menus").unwrap();
        (modules, out)
    }

    #[test]
    fn install_copies_native_then_overlays_and_marks() {
        let root = temp("install");
        let (modules, out) = fake_modules(&root);
        let dest = install(&out, &modules, "praven_start").unwrap();
        assert_eq!(fs::read_to_string(dest.join("menus.txt")).unwrap(), "uw menus");
        assert_eq!(fs::read_to_string(dest.join("Data").join("x.txt")).unwrap(), "data");
        assert!(dest.join(MOD_MARKER).is_file());
        // Native itself is untouched.
        assert_eq!(fs::read_to_string(modules.join("Native").join("menus.txt")).unwrap(), "native menus");
        // A second build replaces its own folder.
        fs::write(dest.join("stale.txt"), "old").unwrap();
        install(&out, &modules, "praven_start").unwrap();
        assert!(!dest.join("stale.txt").exists());
        let _ = fs::remove_dir_all(&root);
    }

    /// Each thing the modder did to the numbers of saved games is said by itself, with what keeps the saves.
    #[test]
    fn a_change_of_numbers_says_what_did_it() {
        let lock = |items: &[&str]| {
            let names: Vec<String> = items.iter().map(|name| (*name).to_owned()).collect();
            vec![(ORDER_LOCK.to_owned(), order_lock(&|table| if table == "items" { names.clone() } else { Vec::new() }))]
        };
        let breaks = |items: &[&str]| sal_e04_record_effect(&lock(&["bread", "ale", "wine", "salt"]), &lock(items)).breaking;
        assert!(breaks(&["bread", "ale", "wine", "salt", "oil"]).is_empty(), "at the end nothing moves");
        assert_eq!(
            breaks(&["bread", "wine", "salt"]),
            ["items: `ale` (number 1) was taken out or renamed, and the 2 records after it moved up to fill its place. Put it back under the same name to keep old saves; it may be empty, as long as it is there"]
        );
        assert_eq!(
            breaks(&["bread", "oil", "ale", "wine", "salt"]),
            ["items: new `oil` stands in the middle, at number 1, and pushed the 3 records after it down. Take its `after` or `group` line out, so it goes to the end, to keep old saves"]
        );
        assert_eq!(breaks(&["wine", "bread", "ale", "salt"]), ["items: `wine` moved from number 2 to 0, and the ones between with it. Put it back where it was (without a new `after` or `group` line) to keep old saves"]);
        assert!(breaks(&["salt", "bread", "ale", "wine"])[0].starts_with("items: `salt` moved from number 3 to 0,"));
        // two things at once are two lines, and the last one gone moves nothing
        assert_eq!(breaks(&["oil", "bread", "ale", "wine"]).len(), 2);
        assert!(breaks(&["bread", "ale", "wine"])[0].contains("`salt` (number 3) was taken out or renamed. Put"));
        let shown = sal_e04_render(&sal_e04_record_effect(&lock(&["bread", "ale"]), &lock(&["bread"])), false);
        assert!(shown.starts_with("record effect: BREAKS OLD SAVES\n") && shown.contains("  - items: `ale`"), "{shown}");
    }

    #[test]
    fn a_second_install_links_what_did_not_change_and_never_touches_the_base() {
        let modules = std::env::temp_dir().join(format!("uw-install-links-{}", std::process::id()));
        let _ = fs::remove_dir_all(&modules);
        let (native, out, dest) = (modules.join("Native"), modules.join("out"), modules.join("mine"));
        for (file, text) in [("module.ini", "ini"), ("scripts.txt", "native"), ("Resource/a.brf", "picture"), ("Resource/b.brf", "other")] {
            fs::create_dir_all(native.join(file).parent().unwrap()).unwrap();
            fs::write(native.join(file), text).unwrap();
        }
        fs::create_dir_all(&out).unwrap();
        fs::write(out.join("scripts.txt"), "first").unwrap();
        install(&out, &modules, "mine").unwrap();
        // somebody works in the installed folder: the next install brings the base's file back
        fs::write(dest.join("Resource/b.brf"), "touched by hand").unwrap();
        fs::write(out.join("scripts.txt"), "second").unwrap();
        install(&out, &modules, "mine").unwrap();
        let read = |path: &Path| fs::read_to_string(path).unwrap();
        assert_eq!([read(&dest.join("scripts.txt")), read(&dest.join("Resource/a.brf")), read(&dest.join("Resource/b.brf"))], ["second", "picture", "other"]);
        fs::write(dest.join("Resource/a.brf"), "mine now").unwrap();
        fs::write(dest.join("scripts.txt"), "mine now").unwrap();
        assert_eq!([read(&native.join("Resource/a.brf")), read(&native.join("scripts.txt"))], ["picture", "native"]);
        assert_eq!(fs::read_dir(&modules).unwrap().count(), 3, "nothing is left behind");
        let _ = fs::remove_dir_all(&modules);
    }

    #[test]
    fn install_refuses_foreign_folders_and_native() {
        let root = temp("refuse");
        let (modules, out) = fake_modules(&root);
        fs::create_dir_all(modules.join("BenimModum")).unwrap();
        fs::write(modules.join("BenimModum").join("precious.txt"), "keep").unwrap();
        let err = install(&out, &modules, "BenimModum").unwrap_err();
        assert!(err.contains("refusing to replace it"), "{err}");
        assert_eq!(fs::read_to_string(modules.join("BenimModum").join("precious.txt")).unwrap(), "keep");
        assert!(install(&out, &modules, "native").is_err());
        assert_eq!(fs::read_to_string(modules.join("Native").join("menus.txt")).unwrap(), "native menus");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn game_names_come_from_the_mods_file_or_the_kits_display_names() {
        let root = temp("names");
        let golden = || {
            let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/atlas_golden.json");
            uw_atlas::Atlas::from_path(path).unwrap()
        };
        // No `names.uw`: the derived Native names are installed ("Praven" -> `praven`).
        let mut atlas = golden();
        install_game_names(&mut atlas, &root).unwrap();
        assert_eq!(atlas.reference_for("praven"), Some("p_town_6"));
        // The mod's own `names.uw` is what the check accepts, not the derived names.
        fs::write(root.join(uw_decomp::names::FILE), "golden_town = p_town_6\n").unwrap();
        let mut atlas = golden();
        install_game_names(&mut atlas, &root).unwrap();
        assert_eq!(atlas.reference_for("golden_town"), Some("p_town_6"));
        assert_eq!(atlas.reference_for("praven"), None);
        // A wrong line stops the build instead of falling back to the kit references.
        fs::write(root.join(uw_decomp::names::FILE), "golden_town = p_town_99\n").unwrap();
        assert!(install_game_names(&mut golden(), &root).is_err());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn lib_files_are_parsed_before_the_mod_and_hold_only_fns() {
        let root = temp("lib");
        let lib = root.join("lib");
        fs::create_dir_all(&lib).unwrap();
        fs::write(
            lib.join("core.uw"),
            "fn give_gold(:amount) {\n    troop_add_gold(trp_player, :amount)\n}\n",
        )
        .unwrap();
        let mod_dir = root.join("mod");
        fs::create_dir_all(&mod_dir).unwrap();
        let mod_file = mod_dir.join("mod.uw");
        fs::write(&mod_file, "mod m\n\non game.start {\n    give_gold(100)\n}\n").unwrap();

        let entries = |with_mod: bool| -> Vec<(PathBuf, bool)> {
            let mut entries: Vec<(PathBuf, bool)> =
                lib_files(&mod_dir).unwrap().into_iter().map(|path| (path, true)).collect();
            if with_mod {
                entries.push((mod_file.clone(), false));
            }
            entries
        };
        let sources = parse_sources(&entries(true)).unwrap();
        assert_eq!(
            sources.iter().map(|s| s.file.name.as_str()).collect::<Vec<_>>(),
            ["core.uw", "mod.uw"]
        );
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/atlas_golden.json");
        let atlas = uw_atlas::Atlas::from_path(path).unwrap();
        assert!(uw_check::check(&atlas, &sources, "m").is_ok());

        // A mod fn with a lib fn's name is an error: the lib file came first.
        fs::write(
            &mod_file,
            "mod m\n\nfn give_gold(:amount) {\n    troop_add_gold(trp_player, :amount)\n}\n\non game.start {\n    give_gold(100)\n}\n",
        )
        .unwrap();
        let sources = parse_sources(&entries(true)).unwrap();
        let errors = uw_check::check(&atlas, &sources, "m").unwrap_err();
        assert!(errors[0].diag.message.contains("already defined at core.uw:"), "{}", errors[0].diag.message);

        // A lib file may hold only `fn` items, and the error names the file.
        fs::write(lib.join("bad.uw"), "mod bad\n").unwrap();
        let err = match parse_sources(&entries(false)) {
            Ok(_) => panic!("a lib file with a `mod` item must be an error"),
            Err(err) => err,
        };
        assert!(err.contains("bad.uw") && err.contains("only hold `fn` items"), "{err}");
        let _ = fs::remove_dir_all(&root);
    }

    // --- W3 suppression confession (the gate tests moved to `core_build` with the gate, W9-16 K1) ---

    #[test]
    fn w3_suppressed_line_speaks_once_for_the_whole_count() {
        assert_eq!(w3_suppressed_line(0), None);
        assert_eq!(
            w3_suppressed_line(1).as_deref(),
            Some("1 assumed-number note suppressed (declare types to silence)")
        );
        assert_eq!(
            w3_suppressed_line(424).as_deref(),
            Some("424 assumed-number notes suppressed (declare types to silence)")
        );
    }

    #[test]
    fn reset_dir_only_clears_marked_folders() {
        let root = temp("reset");
        let foreign = root.join("foreign");
        fs::create_dir_all(&foreign).unwrap();
        fs::write(foreign.join("a.txt"), "keep").unwrap();
        assert!(reset_dir(&foreign, OVERLAY_MARKER).is_err());
        assert!(foreign.join("a.txt").is_file());
        let ours = root.join("ours");
        reset_dir(&ours, OVERLAY_MARKER).unwrap();
        fs::write(ours.join("old.py"), "x").unwrap();
        reset_dir(&ours, OVERLAY_MARKER).unwrap();
        assert!(!ours.join("old.py").exists() && ours.join(OVERLAY_MARKER).is_file());
        let _ = fs::remove_dir_all(&root);
    }

    // --- A6.0 `uw build --experiment <dosya.py>` hook (W5-11) ---
    //
    // Same deterministic stop as the `build_json` integration test: a bogus explicit Python 2.7
    // stops the build after emit, so the fresh overlay is where the hook's effect is observed
    // (and where a refused patch must leave no trace). The fixture plants
    // `target/uw-staging/atlas.json` in the project so `build_work_dir` keeps the whole build
    // inside the temp project.

    struct ExperimentFixture {
        root: PathBuf,
        proj: PathBuf,
        kit: PathBuf,
        atlas: PathBuf,
        experiment: PathBuf,
        mod_name: String,
    }

    fn experiment_fixture(name: &str, experiment_text: &str) -> ExperimentFixture {
        let root = temp(&format!("exp-{name}"));
        let proj = root.join("proj");
        let atlas_dir = proj.join("target").join("uw-staging");
        fs::create_dir_all(&atlas_dir).unwrap();
        let atlas_src = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/atlas_golden.json"));
        fs::copy(atlas_src, atlas_dir.join("atlas.json")).unwrap();
        let kit = root.join("kit");
        fs::create_dir_all(&kit).unwrap();
        fs::write(kit.join("module_scripts.py"), "scripts = []\n").unwrap();
        let experiment = root.join("deney.py");
        fs::write(&experiment, experiment_text).unwrap();
        ExperimentFixture {
            root,
            proj,
            kit,
            atlas: atlas_src.to_path_buf(),
            experiment,
            mod_name: format!("expmod_{name}"),
        }
    }

    fn experiment_checked(mod_name: &str) -> uw_check::Checked {
        uw_check::Checked {
            name: mod_name.to_owned(),
            empty_starts: Vec::new(),
            patches: vec![uw_check::Patch {
                module: "module_scripts".into(),
                var: "scripts".into(),
                entry: "game_start".into(),
                path: vec![1],
                action: uw_check::Action::ReplaceBody,
                ops: Vec::new(),
                origin: "test.uw:1".into(),
            }],
        }
    }

    fn experiment_options(fx: &ExperimentFixture, experiment: Option<PathBuf>) -> Options {
        Options {
            dir: fx.proj.clone(),
            atlas: Some(fx.atlas.clone()),
            kit: Some(fx.kit.clone()),
            // Bogus on purpose: the build stops deterministically right after emit (the
            // `build_json` pattern), before the kit could run.
            python: Some(fx.root.join("no-python.exe")),
            modules: None,
            install: false,
            debug: false,
            relock_native: false,
            relock: Vec::new(),
            save_break_ok: false,
            json: false,
            verbose: false,
            experiment,
        }
    }

    fn experiment_overlay(fx: &ExperimentFixture) -> PathBuf {
        crate::setup::build_work_dir(&fx.proj, &fx.mod_name).join("overlay")
    }

    #[test]
    fn experiment_patch_lands_in_fresh_overlay_and_no_flag_build_is_unchanged() {
        let snippet = "scripts = _uw.append_ops(scripts, \"game_start\", 1, [\n    (assign, reg0, reg0),\n    (display_message, \"@deney\"),\n])\n";
        let fx = experiment_fixture("applied", snippet);
        let kit_before = fs::read_to_string(fx.kit.join("module_scripts.py")).unwrap();
        let experiment_before = fs::read_to_string(&fx.experiment).unwrap();
        let atlas_before = fs::read(fx.proj.join("target/uw-staging/atlas.json")).unwrap();

        let err = build_checked(
            &fx.proj,
            &experiment_checked(&fx.mod_name),
            experiment_options(&fx, Some(fx.experiment.clone())),
        )
        .unwrap_err();
        // The bogus Python is what stops the build: the experiment hook already ran before it.
        assert!(err.contains("Python 2.7 not found"), "{err}");

        let overlay = experiment_overlay(&fx);
        let patched = fs::read_to_string(overlay.join("module_scripts.py")).unwrap();
        assert!(
            patched.contains("DENEY YAMASI") && patched.contains("(display_message, \"@deney\")"),
            "{patched}"
        );
        let marker = overlay.join(crate::patchload::EXPERIMENT_MARKER);
        assert!(marker.is_file());
        assert!(fs::read_to_string(&marker).unwrap().contains("DENEY YAMASI"));
        // Patchload contract: only the fresh overlay (this build's disposable staging copy) is
        // written; the kit, the project atlas and the experiment file itself are untouched.
        assert_eq!(fs::read_to_string(fx.kit.join("module_scripts.py")).unwrap(), kit_before);
        assert_eq!(fs::read_to_string(&fx.experiment).unwrap(), experiment_before);
        assert_eq!(fs::read(fx.proj.join("target/uw-staging/atlas.json")).unwrap(), atlas_before);

        // No flag: the rebuilt overlay carries no experiment at all (production build unchanged).
        let err = build_checked(
            &fx.proj,
            &experiment_checked(&fx.mod_name),
            experiment_options(&fx, None),
        )
        .unwrap_err();
        assert!(err.contains("Python 2.7 not found"), "{err}");
        let plain = fs::read_to_string(overlay.join("module_scripts.py")).unwrap();
        assert!(!plain.contains("DENEY YAMASI"), "{plain}");
        assert!(!overlay.join(crate::patchload::EXPERIMENT_MARKER).exists());

        let _ = fs::remove_dir_all(&fx.root);
    }

    #[test]
    fn experiment_unknown_op_is_refused_before_the_kit_and_leaves_no_trace() {
        let bad = "scripts = _uw.append_ops(scripts, \"game_start\", 1, [(uw_no_such_op_xyz, reg0)])\n";
        let fx = experiment_fixture("badop", bad);
        let kit_before = fs::read_to_string(fx.kit.join("module_scripts.py")).unwrap();

        let err = build_checked(
            &fx.proj,
            &experiment_checked(&fx.mod_name),
            experiment_options(&fx, Some(fx.experiment.clone())),
        )
        .unwrap_err();
        assert!(err.contains("unknown op") && err.contains("uw_no_such_op_xyz"), "{err}");
        // Refused before kitrun — indeed before the Python lookup that would stop the build next.
        assert!(!err.contains("Python 2.7 not found"), "{err}");

        let overlay = experiment_overlay(&fx);
        let plain = fs::read_to_string(overlay.join("module_scripts.py")).unwrap();
        assert!(!plain.contains("DENEY YAMASI"), "{plain}");
        assert!(!overlay.join(crate::patchload::EXPERIMENT_MARKER).exists());
        assert_eq!(fs::read_to_string(fx.kit.join("module_scripts.py")).unwrap(), kit_before);

        let _ = fs::remove_dir_all(&fx.root);
    }
}

#[cfg(test)]
mod impact_tests {
    use uw_check::{Action, Checked, Op, Patch, Value};

    fn model() -> crate::model::Model {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/atlas_impact.json");
        crate::model::Model::new(uw_atlas::Atlas::from_path(path).unwrap())
    }

    fn menu_patch(ops: Vec<Op>) -> Checked {
        Checked {
            name: "t".into(),
            empty_starts: Vec::new(),
            patches: vec![Patch {
                module: "module_game_menus".into(),
                var: "game_menus".into(),
                entry: "a".into(),
                path: vec![4],
                action: Action::ReplaceBody,
                ops,
                origin: "t.uw:1".into(),
            }],
        }
    }

    fn op(name: &str, args: Vec<Value>) -> Op {
        Op { name: name.into(), args, origin: "t.uw:2".into() }
    }

    #[test]
    fn leaving_a_menu_reports_what_it_no_longer_reaches() {
        let m = model();
        let report = super::impact_report(&m, &menu_patch(vec![op("change_screen_map", vec![])]));
        assert!(report.starts_with("impact: 2 Native entries"), "{report}");
        // The new code jumps to c itself: only b is lost.
        let report = super::impact_report(&m, &menu_patch(vec![op("jump_to_menu", vec![Value::Ref("mnu_c".into())])]));
        assert!(report.starts_with("impact: 1 Native entries"), "{report}");
        assert!(report.contains("menu_b") && !report.contains("menu_c"), "{report}");
        // A body that stays in the menu cuts nothing.
        assert_eq!(super::impact_report(&m, &menu_patch(vec![op("display_message", vec![Value::Text("@x".into())])])), "");
    }

    #[test]
    fn override_report_lists_targets_forms_and_lock_status_deterministically() {
        let atlas = uw_atlas::Atlas::from_str(
            r#"{"schema":1,"kit_hash":"rep","ops":[],"hooks":[],"ranges":[],"constants":[],"tables":{
            "scripts":{"module":"module_scripts","var":"scripts","id_file":"ID_scripts","id_prefix":"script_","ref_tag":"script",
              "entries":[{"index":0,"name":"game_get_troop_wage","id":"script_game_get_troop_wage","dup":null,"line":1,"value":null},
                         {"index":1,"name":"give_center_to_lord","id":"script_give_center_to_lord","dup":null,"line":2,"value":null}]},
            "menus":{"module":"module_game_menus","var":"game_menus","id_file":"ID_menus","id_prefix":"menu_","ref_tag":"mnu",
              "entries":[{"index":0,"name":"camp","id":"menu_camp","dup":null,"line":1,"value":["camp",0,"Camp","none",{"list":[]},{"list":[["camp_action",{"list":[]},"Act",{"list":[]}]]}]}]},
            "dialogs":{"module":"module_dialogs","var":"dialogs","id_file":null,"id_prefix":null,"ref_tag":null,
              "entries":[{"index":0,"name":null,"id":null,"dup":null,"line":1,"value":[0,"start",{"list":[]},"Hi","close_window",{"list":[]}]}]},
            "simple_triggers":{"module":"module_simple_triggers","var":"simple_triggers","id_file":null,"id_prefix":null,"ref_tag":null,
              "entries":[{"index":0,"name":null,"id":null,"dup":null,"line":1,"value":[24.0,{"list":[]}]}]},
            "troops":{"module":"module_troops","var":"troops","id_file":"ID_troops","id_prefix":"trp_","ref_tag":"trp",
              "entries":[{"index":0,"name":"swadian_recruit","id":"trp_swadian_recruit","dup":null,"line":1,"value":null}]}}}"#,
        )
        .unwrap();
        let lowered = uw_core::Lowered {
            overrides: vec![
                ("scripts".into(), "game_get_troop_wage".into(), Some(vec![uw_core::Op { name: "set_trigger_result".into(), args: vec![uw_core::Arg::Int(1)], neg: false, this_or_next: false }])),
                ("scripts".into(), "give_center_to_lord".into(), Some(vec![])),
            ],
            menu_appends: vec![("camp".into(), vec![])],
            native_edits: vec![
                uw_core::NativeEdit {
                    at: uw_core::EditAt::Entry { table: "menus".into(), name: "camp".into() },
                    change: uw_core::EditChange::Conditional { path: vec![5, 0, 3], cond: vec![], body: vec![], keep_reg0: false },
                    origin: "m:1".into(),
                },
                uw_core::NativeEdit {
                    at: uw_core::EditAt::Line { state: "start".into(), n: 0 },
                    change: uw_core::EditChange::Text { path: vec![3], text: "Hello".into() },
                    origin: "m:2".into(),
                },
                uw_core::NativeEdit {
                    at: uw_core::EditAt::Indexed { table: "simple_triggers".into(), index: 0 },
                    change: uw_core::EditChange::Ops { path: vec![1], how: uw_core::BlockEdit::Replace, ops: vec![] },
                    origin: "m:3".into(),
                },
                uw_core::NativeEdit {
                    at: uw_core::EditAt::Entry { table: "troops".into(), name: "swadian_recruit".into() },
                    change: uw_core::EditChange::Record { kind: "troop".into(), body: "level 5".into() },
                    origin: "m:4".into(),
                },
            ],
            ..uw_core::Lowered::default()
        };
        let locked = crate::native_guard::locked_entries(&lowered, &atlas);
        let applied = crate::native_guard::Applied {
            added: vec!["dialogs.start[0]".into()],
            relocked: vec!["scripts.game_get_troop_wage".into()],
            wrote: true,
        };
        let got = super::override_report(&lowered, &atlas, &locked, Some(&applied));
        let expected = "\
overrides (7 Native targets):
  dialog.start[0]                      text                 locked (new)
  menu.camp                            wrap                 unlocked
  menu.camp.camp_action                conditional          locked
  script.game_get_troop_wage           replace              relocked
  script.give_center_to_lord           when false           locked
  simple_trigger[0]                    when false           locked
  troop.swadian_recruit                record               locked
";
        assert_eq!(got, expected);
    }
}
