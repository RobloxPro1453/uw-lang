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
    /// `--json`: NDJSON events on stdout (`start`, `checked`, `generated`, `building`, `built`,
    /// `installed`/`output`, `error`, and a closing `done`); human progress stays off stdout.
    pub json: bool,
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
    let mut paths: Vec<PathBuf> = fs::read_dir(&dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "uw"))
        .filter(|p| p.file_name().and_then(|n| n.to_str()) != Some(uw_decomp::names::FILE))
        .collect();
    paths.sort();
    if paths.is_empty() {
        return Err(format!("no .uw files in {}", dir.display()));
    }
    Ok((dir, paths))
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
    build_checked(&dir, &checked, opts)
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

/// One finding of the core type/scale checker ([`uw_core::check::check_file_with`] over the
/// embedded kit data), with everything the build's human frames and `--json` objects need.
#[derive(Debug)]
pub(crate) struct CoreDiag {
    /// The file as shown (`features/x.uw`, `main.uw`).
    pub shown: String,
    /// The rendered `error[…]: …` / `warning[…]: …` frame for human output.
    pub rendered: String,
    pub severity: uw_core::check::Severity,
    pub code: &'static str,
    pub message: String,
    pub help: String,
    pub line: usize,
    pub column: usize,
    pub end_line: usize,
    pub end_column: usize,
}

/// Runs the core checker ([`uw_core::check::check_file_with`] over [`uw_core::ty::KitData::embedded`])
/// over every file [`crate::core_build::read_project`] reads from a core project `dir`. A file that
/// does not parse is a `String` error (the core build's own parse already failed earlier in the run,
/// so this is unreachable in the normal build order and only keeps this helper total).
pub(crate) fn core_project_diagnostics(dir: &Path) -> Result<Vec<CoreDiag>, String> {
    let kit = uw_core::ty::KitData::embedded();
    let mut out = Vec::new();
    for (feature, shown, text) in crate::core_build::read_project(dir)? {
        let file = uw_core::parse(&feature, &shown, &text)
            .map_err(|errs| errs.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("\n"))?;
        let report = uw_core::check::check_file_with(&file, kit);
        let src = SourceFile::new(shown.clone(), text);
        for d in report.diagnostics {
            let (line, column) = src.line_col(d.span.start);
            let (end_line, end_column) = src.line_col(d.span.end);
            out.push(CoreDiag {
                shown: shown.clone(),
                rendered: d.render_in(&file),
                severity: d.severity,
                code: d.code,
                message: d.message.clone(),
                help: d.help.clone().unwrap_or_default(),
                line,
                column,
                end_line,
                end_column,
            });
        }
    }
    Ok(out)
}

/// Splits checker findings into (errors, shown warnings, suppressed `W3`s). The provisional
/// assumed-number note (`W3`, U15) is not shown per finding — the golden harness suppresses it the
/// same way (`crates/uw_core/tests/golden.rs`: hundreds in ordinary cases would bury the real
/// findings; alex/company measure 424/1684). Every other warning (today `W2`) is shown. Ratifying
/// or dropping `W3` is a checker decision, not this hook's (K-item in the lane report). The
/// suppression is still confessed to the user once, never per finding: see [`w3_suppressed_line`]
/// and the `run_core_checker` docs.
fn core_diag_split(diags: &[CoreDiag]) -> (usize, usize, usize) {
    let mut errors = 0;
    let mut warnings = 0;
    let mut suppressed = 0;
    for d in diags {
        if d.severity.is_error() {
            errors += 1;
        } else if d.code == uw_core::error::W_ASSUMED_NUMBER {
            suppressed += 1;
        } else {
            warnings += 1;
        }
    }
    (errors, warnings, suppressed)
}

/// The one human-mode line confessing the suppressed `W3` count (`424 assumed-number notes
/// suppressed (declare types to silence)`), or `None` when there is nothing to confess. Printed
/// exactly once to stderr by `run_core_checker`; never per finding, and never in `--json` mode
/// (where the count rides the closing `done` summary instead — see that fn's docs).
fn w3_suppressed_line(suppressed: usize) -> Option<String> {
    match suppressed {
        0 => None,
        1 => Some("1 assumed-number note suppressed (declare types to silence)".to_owned()),
        n => Some(format!("{n} assumed-number notes suppressed (declare types to silence)")),
    }
}

/// One checker finding as a `--json` diagnostic object (the `uw check --json` fields, plus `event`).
fn core_diag_json(dir: &Path, d: &CoreDiag, notes: &mut crate::anlam::TrapNotes) -> serde_json::Value {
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

/// The core checker gate of `uw build`: for a core project, check its files with the embedded kit
/// data, print the findings in the build's existing formats (human frames on stderr, NDJSON
/// diagnostics on stdout under `--json`), and fail on errors (E-codes) like parse errors do.
/// Warnings print but never fail; there is no flag to promote them. A legacy mod folder (the
/// `uw_syntax` front end) is untouched: the checker is defined on the core AST, and legacy files
/// do not parse as core (a converter is a separate K-item).
///
/// Hook point: [`build_checked_with`] is the one build step in this file that core projects also
/// reach (after `core_build` parsed and lowered, before anything is emitted or installed), so the
/// gate sits at its head. The better home is `core_build::lower_project` right after parsing and
/// the import filter, before lowering — that file is outside this lane's scope (K-item); moving
/// the call there also drops this helper's re-read of the project and its check of files the
/// import filter left out.
///
/// W3 suppression, honestly: the provisional assumed-number note is never printed per finding —
/// not as a human frame and not as a `--json` diagnostic object. Human mode prints exactly one
/// stderr summary line when the count is positive ([`w3_suppressed_line`]); `--json` prints no
/// W3 object but counts every suppressed note in the closing `done` summary under
/// `summary.warnings` (see [`json_finish`]). Ratifying or dropping `W3` stays a checker
/// decision (K-item), so this hook only makes the suppression visible, never silent.
///
/// Scale locking: when this gate passes, [`build_checked_with`] calls
/// [`lock_declared_scales_in`] immediately after, which lands every declared field's inferred
/// scale in `slots.lock` `[scale]`; a scale-guard refusal there (`KAYIT KIRAR`) fails the build.
fn run_core_checker(dir: &Path, json: bool) -> Result<(), String> {
    if !crate::core_build::is_core_project(dir) {
        return Ok(());
    }
    let diags = core_project_diagnostics(dir)?;
    let (errors, _, suppressed) = core_diag_split(&diags);
    if json {
        let mut notes = crate::anlam::TrapNotes::default();
        for d in &diags {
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
    if errors > 0 {
        return Err(format!(
            "{} {} found; nothing was built",
            errors,
            if errors == 1 { "error" } else { "errors" }
        ));
    }
    Ok(())
}

/// Lands every declared field's inferred scale (`var agent.stamina = 100`) of a core project in
/// its `slots.lock` `[scale]`, through [`uw_core::check::lock_declared_scales`] (the pure bridge
/// to [`uw_core::slots::SlotLock::set_scale`]). Called by [`build_checked_with`] immediately
/// after [`run_core_checker`] passes — before anything is emitted — so a checker error never
/// locks a scale, and a locking failure never reaches the kit.
///
/// Guard behaviour: `set_scale` refuses a scale that differs from the one already locked with a
/// `KAYIT KIRAR` error (saved values were written at the locked scale). That refusal propagates
/// here verbatim and fails the build loudly; the in-memory lock is discarded and the on-disk
/// `slots.lock` is not rewritten at all, so a refused change leaves the file byte-for-byte as it
/// was (never a half-locked write, never a silent proceed).
///
/// Byte-stability: the lock is re-read from disk (a core build may have just rewritten its
/// placements this same run) and rewritten only when locking actually changed it. A project
/// that declares no scales — or whose declared scales are already locked at the same scale —
/// compares equal and the file is untouched, whatever bytes it held (even a hand-formatted or
/// format-1 lock keeps its exact bytes); an absent lock stays absent. Legacy mod folders (not
/// core projects) are skipped entirely.
fn lock_declared_scales_in(dir: &Path, json: bool) -> Result<(), String> {
    if !crate::core_build::is_core_project(dir) {
        return Ok(());
    }
    let mut files = Vec::new();
    for (feature, shown, text) in crate::core_build::read_project(dir)? {
        files.push(
            uw_core::parse(&feature, &shown, &text)
                .map_err(|errs| errs.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("\n"))?,
        );
    }
    let lock_path = dir.join(crate::core_build::LOCK_FILE);
    let mut lock = match fs::read_to_string(&lock_path) {
        Ok(text) => uw_core::slots::SlotLock::parse(&text)?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => uw_core::slots::SlotLock::new(),
        Err(e) => return Err(format!("{}: {e}", lock_path.display())),
    };
    let before = lock.clone();
    let refs: Vec<_> = files.iter().collect();
    // The KAYIT KIRAR guard message (if any) goes up unchanged and nothing below runs.
    uw_core::check::lock_declared_scales(&mut lock, &refs)?;
    if lock == before {
        return Ok(());
    }
    write(&lock_path, &lock.to_text())?;
    if json {
        json_event(serde_json::json!({"event": "wrote", "file": crate::core_build::LOCK_FILE}));
    } else {
        println!(
            "wrote     {} (commit it: saved games depend on these scales)",
            crate::core_build::LOCK_FILE
        );
    }
    Ok(())
}

/// Steps 3-5 of `uw build` for checked patches, whatever made them (a `.uw` mod folder, or a core
/// language project, `crate::core_build`): emit the overlay, run the kit in staging, install.
pub fn build_checked(dir: &Path, checked: &uw_check::Checked, opts: Options) -> Result<(), String> {
    build_checked_with(dir, checked, opts, &mut |_, _, _| Ok(()))
}

/// [`build_checked`] with a check run after the kit built the mod and before it is installed:
/// `before_install(work folder, staging folder, Python 2.7)`; an `Err` stops the build with nothing installed.
pub fn build_checked_with(
    dir: &Path,
    checked: &uw_check::Checked,
    opts: Options,
    before_install: &mut dyn FnMut(&Path, &Path, &Path) -> Result<(), String>,
) -> Result<(), String> {
    let dir = dir.to_path_buf();
    // 2b. The core type/scale checker gate (E-codes fail here, before anything is emitted;
    // see `run_core_checker` for why this shared tail is the hook point in this file).
    run_core_checker(&dir, opts.json)?;
    // 2c. Lock the declared field scales into `slots.lock` `[scale]` — only after the checker
    // passed, still before anything is emitted; a `KAYIT KIRAR` scale-guard refusal fails the
    // build here with the guard's message and leaves the lock on disk untouched.
    lock_declared_scales_in(&dir, opts.json)?;
    // 3. Emit the overlay.
    let kit = crate::setup::ensure_kit(&dir, opts.kit, false)?;
    let work = crate::setup::build_work_dir(&dir, &checked.name);
    let overlay = work.join("overlay");
    reset_dir(&overlay, OVERLAY_MARKER)?;
    let emitted = uw_emit::emit(checked, opts.debug);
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
    } else {
        println!("generated {}", overlay.display());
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
        println!("building  with the kit (about 30 seconds)...");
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
        println!("built     {} files in {:.0} s", report.outputs.len(), report.total_seconds);
    }
    save_kept_order(&dir, &out, opts.json)?;
    before_install(&work, &work.join("staging"), &python_used)?;

    // 5. Install.
    if !opts.install {
        if opts.json {
            json_event(serde_json::json!({"event": "output", "dir": out.display().to_string(), "installed": false}));
        } else {
            println!("done      output in {} (not installed: --no-install)", out.display());
        }
        return Ok(());
    }
    let modules = opts.modules.or_else(find_modules).ok_or(
        "Warband's Modules folder not found; pass --modules <folder> or --no-install",
    )?;
    let dest = install(&out, &modules, &checked.name)?;
    if opts.json {
        json_event(serde_json::json!({"event": "installed", "dest": dest.display().to_string()}));
    } else {
        println!("installed {}", dest.display());
        println!("done      pick '{}' in the Warband launcher", checked.name);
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
            uw_kitrun::write_latin1(&path, &text).map_err(|e| format!("{}: {e}", path.display()))?;
            if json {
                json_event(serde_json::json!({"event": "wrote", "file": lock}));
            } else {
                println!("wrote     {lock} (commit it: saved games depend on this order)");
            }
        }
    }
    Ok(())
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
    crate::impact::render(model, &lost)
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

/// `<modules>/<name>` = a copy of `<modules>/Native` with the built files over it.
pub fn install(out: &Path, modules: &Path, name: &str) -> Result<PathBuf, String> {
    let native = modules.join("Native");
    if !native.join("module.ini").is_file() {
        return Err(format!("{} is not a Warband Native module folder", native.display()));
    }
    if name.eq_ignore_ascii_case("native") {
        return Err("a mod cannot be called Native".into());
    }
    let dest = modules.join(name);
    if dest.exists() {
        if !dest.join(MOD_MARKER).is_file() {
            return Err(format!(
                "{} already exists and was not made by uw; refusing to replace it (rename your mod or move that folder)",
                dest.display()
            ));
        }
        fs::remove_dir_all(&dest).map_err(|e| format!("{}: {e}", dest.display()))?;
    }
    copy_tree(&native, &dest)?;
    write(&dest.join(MOD_MARKER), "made by uw build from Native + this mod; `uw build` replaces it\n")?;
    copy_tree(out, &dest)?;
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
    let mut paths: Vec<PathBuf> = fs::read_dir(&lib)
        .map_err(|e| format!("{}: {e}", lib.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "uw"))
        .collect();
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

    // --- Core type/scale checker gate (W7-5) ---

    fn core_diag_dir(name: &str, main: &str) -> PathBuf {
        let root = temp(name);
        fs::write(root.join("main.uw"), main).unwrap();
        root
    }

    #[test]
    fn core_checker_surfaces_e2_e3_w2_and_suppresses_w3() {
        // E2: text + number is a type mismatch (error).
        let dir = core_diag_dir("diag-e2", "const X = \"hi\" + 1\n");
        let diags = core_project_diagnostics(&dir).unwrap();
        let e2 = diags.iter().find(|d| d.code == uw_core::error::E2_TYPE_MISUSE).expect("an E2 finding");
        assert!(e2.severity.is_error());
        // The rendered code spelling (short `E2` vs canonical long) is the checker's catalog
        // choice; the stored code is the short catalog code either way.
        assert!(e2.rendered.starts_with("error[") && e2.rendered.contains("arithmetic needs numbers"), "{}", e2.rendered);
        assert_eq!(e2.code, uw_core::error::E2_TYPE_MISUSE);
        assert_eq!(core_diag_split(&diags).0, 1, "{:?}", diags.iter().map(|d| d.code).collect::<Vec<_>>());
        let _ = fs::remove_dir_all(&dir);

        // E3 (`int` as a type word) is rejected by the core parser before the checker runs in
        // this tree, so a file written that way never reaches `check_file_with`: the helper
        // surfaces the parser's rejection instead of checker findings.
        let dir = core_diag_dir("diag-e3", "fn f(x: int) {\n}\n");
        let err = core_project_diagnostics(&dir).unwrap_err();
        assert!(err.contains("`int` is an earlier spelling"), "{err}");
        let _ = fs::remove_dir_all(&dir);

        // W2: a fractional constant into a known whole-number (Raw) setter warns, never errors.
        let dir = core_diag_dir("diag-w2", "fn f() {\n    a.speed_modifier = 1.5\n}\n");
        let diags = core_project_diagnostics(&dir).unwrap();
        assert!(diags.iter().any(|d| d.code == uw_core::error::W2_FRACTION_TO_WHOLE && !d.severity.is_error()), "{:?}", diags.iter().map(|d| d.code).collect::<Vec<_>>());
        let (errors, warnings, _) = core_diag_split(&diags);
        assert_eq!((errors, warnings), (0, 1));
        let _ = fs::remove_dir_all(&dir);

        // W3 (assumed number) is suppressed per finding, like the golden harness.
        let dir = core_diag_dir("diag-w3", "const X = gold\n");
        let diags = core_project_diagnostics(&dir).unwrap();
        assert!(!diags.is_empty() && diags.iter().all(|d| d.code == uw_core::error::W_ASSUMED_NUMBER));
        let (errors, warnings, suppressed) = core_diag_split(&diags);
        assert_eq!((errors, warnings), (0, 0));
        assert!(suppressed >= 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn core_diag_json_carries_code_severity_and_columns() {
        let dir = core_diag_dir("diag-json", "const X = \"hi\" + 1\n");
        let diags = core_project_diagnostics(&dir).unwrap();
        let d = diags.iter().find(|d| d.code == uw_core::error::E2_TYPE_MISUSE).expect("an E2 finding");
        let mut notes = crate::anlam::TrapNotes::default();
        let v = core_diag_json(&dir, d, &mut notes);
        assert_eq!(v["event"], "error");
        assert_eq!(v["severity"], "error");
        assert_eq!(v["code"], "E0302");
        assert_eq!(v["line"], 1);
        assert!(v["column"].as_u64().is_some_and(|c| c >= 1), "{v}");
        assert!(v["file"].as_str().is_some_and(|f| f.ends_with("main.uw")), "{v}");
        assert!(v["help"].as_str().is_some_and(|h| h.contains("both sides")), "{v}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn core_checker_error_fails_the_build_before_any_emit() {
        let fx = experiment_fixture("checkfail", "");
        fs::write(fx.proj.join("main.uw"), "const X = \"hi\" + 1\n").unwrap();
        let err = build_checked(&fx.proj, &experiment_checked(&fx.mod_name), experiment_options(&fx, None)).unwrap_err();
        assert!(err.contains("1 error found; nothing was built"), "{err}");
        // The gate runs before the overlay is reset or written: nothing was emitted.
        assert!(!experiment_overlay(&fx).join("module_scripts.py").exists());
        let _ = fs::remove_dir_all(&fx.root);
    }

    #[test]
    fn core_checker_warning_does_not_fail_the_build() {
        let fx = experiment_fixture("checkwarn", "");
        fs::write(fx.proj.join("main.uw"), "fn f() {\n    a.speed_modifier = 1.5\n}\n").unwrap();
        // The W2 warning prints but the build proceeds: it stops at the fixture's bogus Python,
        // after the overlay was emitted (the experiment tests' deterministic stop).
        let err = build_checked(&fx.proj, &experiment_checked(&fx.mod_name), experiment_options(&fx, None)).unwrap_err();
        assert!(err.contains("Python 2.7 not found"), "{err}");
        assert!(experiment_overlay(&fx).join("module_scripts.py").is_file());
        let _ = fs::remove_dir_all(&fx.root);
    }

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

    // --- Declared-scale locking into `slots.lock` (W8-16) ---

    #[test]
    fn declared_scales_lock_into_slots_lock_once_and_then_bytes_hold() {
        // `1.5` is a fractional literal (Milli), `100` a whole one (Raw).
        let dir = core_diag_dir("scale-lock", "var troop.loyalty = 1.5\nvar agent.stamina = 100\n");
        let lock_path = dir.join(crate::core_build::LOCK_FILE);
        fs::write(&lock_path, "[troop]\nloyalty = 520\n").unwrap();
        lock_declared_scales_in(&dir, false).unwrap();
        let text = fs::read_to_string(&lock_path).unwrap();
        assert!(text.contains("loyalty = 520"), "the placement is kept:\n{text}");
        assert!(text.contains("[scale]"), "{text}");
        assert!(text.contains("\"troop.loyalty\" = \"milli\""), "{text}");
        assert!(text.contains("\"agent.stamina\" = \"raw\""), "{text}");
        let lock = uw_core::slots::SlotLock::parse(&text).unwrap();
        assert_eq!(lock.scale("troop", "loyalty"), Some(uw_core::ty::Scale::Milli));
        assert_eq!(lock.scale("agent", "stamina"), Some(uw_core::ty::Scale::Raw));
        // Locking the same scales again changes nothing: not one byte moves.
        lock_declared_scales_in(&dir, false).unwrap();
        assert_eq!(fs::read(&lock_path).unwrap(), text.as_bytes());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn no_declared_scales_never_rewrites_slots_lock() {
        let dir = core_diag_dir("scale-none", "fn f() {\n}\n");
        let lock_path = dir.join(crate::core_build::LOCK_FILE);
        // Hand spacing a canonical rewrite would change: proof the file is not rewritten at all.
        let original = "[troop]\nloyalty=520\n";
        fs::write(&lock_path, original).unwrap();
        lock_declared_scales_in(&dir, false).unwrap();
        assert_eq!(fs::read_to_string(&lock_path).unwrap(), original);
        let _ = fs::remove_dir_all(&dir);

        // And no lock at all stays absent (no empty lock is invented).
        let dir = core_diag_dir("scale-absent", "fn f() {\n}\n");
        lock_declared_scales_in(&dir, false).unwrap();
        assert!(!dir.join(crate::core_build::LOCK_FILE).exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn scale_guard_refusal_writes_nothing() {
        let dir = core_diag_dir("scale-guard", "var troop.loyalty = 1.5\n");
        let lock_path = dir.join(crate::core_build::LOCK_FILE);
        let original = "[schema]\nformat = 2\nsave_schema = 0\n\n[scale]\n\"troop.loyalty\" = \"raw\"\n";
        fs::write(&lock_path, original).unwrap();
        let err = lock_declared_scales_in(&dir, false).unwrap_err();
        assert!(err.contains("KAYIT KIRAR") && err.contains("troop.loyalty"), "{err}");
        assert_eq!(fs::read_to_string(&lock_path).unwrap(), original, "a refused locking rewrites nothing");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn declared_scale_lands_in_slots_lock_before_the_kit_stop() {
        let fx = experiment_fixture("scalelock", "");
        fs::write(fx.proj.join("main.uw"), "var troop.loyalty = 1.5\n").unwrap();
        // The bogus Python stops the build only after locking and emit: observing the lock here
        // proves the scale landed before the kit run, on a build that then fails.
        let err = build_checked(&fx.proj, &experiment_checked(&fx.mod_name), experiment_options(&fx, None)).unwrap_err();
        assert!(err.contains("Python 2.7 not found"), "{err}");
        let lock_path = fx.proj.join(crate::core_build::LOCK_FILE);
        let text = fs::read_to_string(&lock_path).unwrap();
        assert!(text.contains("[scale]") && text.contains("\"troop.loyalty\" = \"milli\""), "{text}");
        assert!(experiment_overlay(&fx).join("module_scripts.py").is_file());
        // A second build locks the same scale: the lock bytes are identical.
        let err = build_checked(&fx.proj, &experiment_checked(&fx.mod_name), experiment_options(&fx, None)).unwrap_err();
        assert!(err.contains("Python 2.7 not found"), "{err}");
        assert_eq!(fs::read(&lock_path).unwrap(), text.as_bytes());
        let _ = fs::remove_dir_all(&fx.root);
    }

    #[test]
    fn scale_guard_refusal_fails_the_build_before_any_emit() {
        let fx = experiment_fixture("scaleguard", "");
        fs::write(fx.proj.join("main.uw"), "var troop.loyalty = 1.5\n").unwrap();
        let lock_path = fx.proj.join(crate::core_build::LOCK_FILE);
        let original = "[schema]\nformat = 2\nsave_schema = 0\n\n[scale]\n\"troop.loyalty\" = \"raw\"\n";
        fs::write(&lock_path, original).unwrap();
        let err = build_checked(&fx.proj, &experiment_checked(&fx.mod_name), experiment_options(&fx, None)).unwrap_err();
        assert!(err.contains("KAYIT KIRAR") && err.contains("troop.loyalty"), "{err}");
        assert!(!err.contains("Python 2.7 not found"), "{err}");
        // Nothing was emitted and the lock on disk is untouched.
        assert!(!experiment_overlay(&fx).join("module_scripts.py").exists());
        assert_eq!(fs::read_to_string(&lock_path).unwrap(), original);
        let _ = fs::remove_dir_all(&fx.root);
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
            json: false,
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
