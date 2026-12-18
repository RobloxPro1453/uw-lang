//! `uw check [folder] [--json]`: parse and check a UW mod (a folder with `main.uw`; `.uw` files may
//! live in any folder) or a `uw new --from native` project (`uw.lock`) without running the kit. `--json` prints one object
//! per error and a summary line last (T-100, T-101).

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::build::{CheckFailure, Problem};
use crate::build_project::LoadFailure;

const USAGE: &str = "usage:
  uw check [folder] [--json] [--atlas <atlas.json>]
      parse and check a UW mod (a folder with `main.uw`; `.uw` files in any folder) or a `uw new --from native` project (`uw.lock`) without building;
      --json: one JSON object per error, then {\"summary\":{\"errors\":N,\"warnings\":M}};
      core projects: the summary adds \"assumed_number\":K only when K>0 for suppressed assumed-number notes;
      \"warnings\" counts shown warnings only, so the suppressed count rides separately (additive field)";

/// One error as `--json` prints it (1-based line and column, end exclusive).
struct Found {
    file: String,
    line: usize,
    column: usize,
    end_line: usize,
    end_column: usize,
    code: String,
    message: String,
    help: String,
}

pub fn cmd(args: &[String]) -> ExitCode {
    let mut json = false;
    let mut atlas = None;
    let mut dir = None;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--json" => json = true,
            "--atlas" => {
                if atlas.is_some() {
                    return crate::fail(&format!("--atlas was given twice\n{USAGE}"));
                }
                match it.next() {
                    Some(path) if !path.starts_with('-') => atlas = Some(PathBuf::from(path)),
                    _ => return crate::fail("--atlas needs a path"),
                }
            }
            // An unknown flag is never a folder name (a typo'd `--jsoon` must not silently
            // check whatever folder the mistyped flag happens to name).
            _ if arg.starts_with('-') => return crate::fail(&format!("unknown argument '{arg}'\n{USAGE}")),
            _ if dir.is_none() => dir = Some(PathBuf::from(arg)),
            _ => return crate::fail(&format!("unexpected argument '{arg}'\n{USAGE}")),
        }
    }
    let dir = dir.unwrap_or_else(|| PathBuf::from("."));
    let dir = match crate::enter_home(&dir) {
        Ok(dir) => dir,
        Err(message) => return crate::fail(&message),
    };
    let dir = dir.canonicalize().unwrap_or(dir);
    let dir = match dir.to_str().and_then(|s| s.strip_prefix(r"\\?\")) {
        Some(plain) => PathBuf::from(plain),
        None => dir,
    };
    match crate::detect_project(&dir) {
        Ok(crate::ProjectKind::Core) => check_core(&dir, atlas, json),
        Ok(crate::ProjectKind::WholeTable) => check_project(&dir, atlas, json),
        Ok(crate::ProjectKind::LegacyFolder) => check_folder(&dir, atlas, json),
        Err(message) => {
            if json {
                emit(Found {
                    file: dir.join("main.uw").display().to_string(),
                    line: 1,
                    column: 1,
                    end_line: 1,
                    end_column: 1,
                    code: "uw".to_owned(),
                    message: message.clone(),
                    help: "run `uw create <mod_name>` to start a core UW mod (a folder with `main.uw`)".to_owned(),
                });
                summary(true, 1);
                ExitCode::FAILURE
            } else {
                failed(&dir, &message, false)
            }
        }
    }
}

fn check_folder(dir: &Path, atlas: Option<PathBuf>, json: bool) -> ExitCode {
    let (dir, paths) = match crate::build::folder(dir) {
        Ok(found) => found,
        Err(message) => return failed(dir, &message, json),
    };
    match crate::build::check_sources(&dir, &paths, atlas) {
        Ok(checked) => {
            // W8-40 phase 0: alongside the legacy check that just passed, run the core checker
            // over the converted sources (`crate::legacy_conv`). Findings merge by severity
            // through the shared split (`core_build::core_diag_split` — W3s suppressed, never
            // per finding), so an E2 fails this check at error parity with the legacy errors.
            // On the Err arms below the converted checker does not run: the legacy parse/check
            // errors are already the report, with no second voice.
            let (diags, skipped) = crate::legacy_conv::check_sources_for_check(&checked.sources);
            let (errors, warnings, suppressed) = crate::core_build::core_diag_split(&diags);
            let mut notes = crate::anlam::TrapNotes::default();
            for d in &diags {
                if d.code == uw_core::error::W_ASSUMED_NUMBER {
                    continue;
                }
                emit_core_diag(&dir, d, json, &mut notes);
            }
            if json {
                println!("{}", legacy_summary_json(errors, warnings, suppressed, skipped));
            } else {
                if let Some(line) = crate::build::w3_suppressed_line(suppressed) {
                    eprintln!("{line}");
                }
                if let Some(line) = legacy_skipped_line(skipped) {
                    eprintln!("{line}");
                }
            }
            if errors == 0 { ExitCode::SUCCESS } else { ExitCode::FAILURE }
        }
        Err(CheckFailure::Message(message)) => failed(&dir, &message, json),
        Err(CheckFailure::Parse(problems)) | Err(CheckFailure::Errors(problems)) => {
            if json {
                let mut notes = crate::anlam::TrapNotes::default();
                for p in &problems {
                    let mut f = found(&p.path, &p.file, p);
                    f.help = help_with_notes(&mut notes, &f.message, std::mem::take(&mut f.help));
                    emit(f);
                }
                summary(true, problems.len());
            } else {
                crate::anlam::eprint_noted(problems.iter().map(|p| p.diag.render(&p.file)));
            }
            ExitCode::FAILURE
        }
    }
}

/// A project's errors carry their file and (after the record splitter keeps the line) their line;
/// record errors that name no position stay at the top of their file.
fn check_project(dir: &Path, atlas: Option<PathBuf>, json: bool) -> ExitCode {
    let (atlas, schemas) = match crate::build_project::project_atlas(dir, atlas) {
        Ok(found) => found,
        Err(message) => return failed(dir, &message, json),
    };
    match crate::build_project::load_records(dir, &atlas, &schemas) {
        Ok(_) => {
            summary(json, 0);
            ExitCode::SUCCESS
        }
        Err(LoadFailure::Words(message)) => failed(dir, &message, json),
        Err(LoadFailure::Records(errors)) => {
            if json {
                let files = uw_files(dir);
                for error in &errors {
                    emit(project_problem(dir, &files, error));
                }
                summary(true, errors.len());
            } else {
                for line in crate::anlam::noted(errors.iter().map(|error| format!("  {error}"))) {
                    eprintln!("{line}");
                }
            }
            ExitCode::FAILURE
        }
    }
}

fn found(path: &Path, file: &uw_diag::SourceFile, p: &Problem) -> Found {
    let (line, column) = file.line_col(p.diag.span.start);
    let (end_line, end_column) = file.line_col(p.diag.span.end);
    Found {
        file: path.display().to_string(),
        line,
        column,
        end_line,
        end_column,
        code: p.diag.code.to_string(),
        message: p.diag.message.clone(),
        help: p.diag.help.clone().unwrap_or_default(),
    }
}

/// One legacy checker finding ([`crate::build::CoreDiag`] from `crate::legacy_conv`) in
/// `check_core`'s output shapes: the same JSON fields as every other `uw check --json` line
/// (no `event` — that is `uw build --json`'s extra), canonical code; human mode prints the
/// rendered frame. Core projects emit [`crate::core_build::Problem`]s through
/// [`emit_checker_problem`] instead (SAL-A03: one checker loop in `core_build`).
fn emit_core_diag(dir: &Path, d: &crate::build::CoreDiag, json: bool, notes: &mut crate::anlam::TrapNotes) {
    if json {
        let help = help_with_notes(notes, &d.message, d.help.clone());
        println!(
            "{}",
            serde_json::json!({
                "file": dir.join(&d.shown).display().to_string(), "line": d.line, "column": d.column,
                "end_line": d.end_line, "end_column": d.end_column,
                "severity": d.severity.word(), "code": uw_core::error::canonical_code(d.code),
                "message": d.message, "help": help,
            })
        );
    } else {
        eprintln!("{}\n", notes.attach(d.rendered.clone()));
    }
}

/// One core-project checker finding ([`crate::core_build::Problem`] from the single checker
/// loop, [`crate::core_build::project_checker_problems`]) in `check_core`'s output shapes:
/// `--json` fields (no `event`), human mode the problem's own rendered frame — the checker's
/// `error[E0302]: …` frame, byte-identical to what the deleted `check.rs` loop drew.
fn emit_checker_problem(
    dir: &Path,
    problem: &crate::core_build::Problem,
    json: bool,
    notes: &mut crate::anlam::TrapNotes,
) {
    if json {
        let (line, column, end_line, end_column) = problem.columns();
        let help = help_with_notes(notes, &problem.message, problem.help.clone().unwrap_or_default());
        println!(
            "{}",
            serde_json::json!({
                "file": problem.path.as_ref().map_or_else(|| dir.join("main.uw").display().to_string(), |path| dir.join(path).display().to_string()),
                "line": line, "column": column,
                "end_line": end_line, "end_column": end_column,
                "severity": problem.severity.word(), "code": problem.code, "message": problem.message, "help": help,
            })
        );
    } else {
        eprintln!("{}\n", notes.attach(problem.render()));
    }
}

/// The `--json` summary line's object for a core project. `warnings` counts the warnings that
/// were shown (the lowering's plus the checker's shown ones); the suppressed assumed-number
/// count rides separately as `assumed_number`, present only when positive, so an existing
/// consumer reading `errors`/`warnings` sees exactly what it saw before (plus one additive
/// field when W3s were suppressed).
fn core_summary_json(errors: usize, warnings: usize, assumed_number: usize) -> serde_json::Value {
    let mut summary = serde_json::json!({"errors": errors, "warnings": warnings});
    if assumed_number > 0 {
        summary["assumed_number"] = serde_json::json!(assumed_number);
    }
    serde_json::json!({"summary": summary})
}

/// The one human-mode line confessing the suppressed assumed-number count is
/// [`crate::build::w3_suppressed_line`] (shared with the build gate since SAL-A03; it was this
/// file's own copy of the same three lines).

/// The `--json` summary line's object for a legacy folder: `errors`/`warnings` count the
/// shown converted-checker findings, and the suppressed counts ride additively (present only
/// when positive, mirroring [`core_summary_json`]): `assumed_number` for suppressed W3s and
/// `skipped_legacy` for the constructs the legacy converter skipped (record-text field lines
/// and `area` items — see `crate::legacy_conv`). A consumer reading `errors`/`warnings`
/// sees exactly what it saw before.
fn legacy_summary_json(
    errors: usize,
    warnings: usize,
    assumed_number: usize,
    skipped_legacy: usize,
) -> serde_json::Value {
    let mut summary = serde_json::json!({"errors": errors, "warnings": warnings});
    if assumed_number > 0 {
        summary["assumed_number"] = serde_json::json!(assumed_number);
    }
    if skipped_legacy > 0 {
        summary["skipped_legacy"] = serde_json::json!(skipped_legacy);
    }
    serde_json::json!({"summary": summary})
}

/// The one human-mode line confessing the skipped legacy constructs (the `--json` twin of
/// `skipped_legacy` above): never per construct, and not in `--json` mode.
fn legacy_skipped_line(skipped: usize) -> Option<String> {
    match skipped {
        0 => None,
        1 => Some(
            "1 legacy construct skipped for checking \
             (record fields and areas have no core expression form)"
                .to_owned(),
        ),
        n => Some(format!(
            "{n} legacy constructs skipped for checking \
             (record fields and areas have no core expression form)"
        )),
    }
}

/// One lowering problem in `check_core` output: the JSON object (its own code/severity, `uw`
/// for lowering problems exactly as before) or the drawn frame / one-liner, with trap notes
/// attached once per run.
fn emit_core_problem(
    dir: &Path,
    problem: &crate::core_build::Problem,
    json: bool,
    notes: &mut crate::anlam::TrapNotes,
) {
    let severity = problem.severity.word();
    let (file, line, column, end_line, end_column, message) = match &problem.path {
        Some(path) => {
            let (line, column, end_line, end_column) = problem.columns();
            (dir.join(path).display().to_string(), line, column, end_line, end_column, problem.message.clone())
        }
        // `path/to/x.uw:12: message` (a file of the project), or a message with no place.
        None => {
            let text = &problem.message;
            let mut parts = text.splitn(3, ':');
            match (parts.next(), parts.next(), parts.next()) {
                (Some(file), Some(line), Some(message)) if line.trim().parse::<usize>().is_ok() => {
                    let line = line.trim().parse::<usize>().unwrap_or(1).max(1);
                    (dir.join(file).display().to_string(), line, 1, line, 1, message.trim().to_owned())
                }
                _ => (dir.join("main.uw").display().to_string(), 1, 1, 1, 1, text.clone()),
            }
        }
    };
    let mut help = problem.help.clone().unwrap_or_default();
    if json {
        help = help_with_notes(notes, &message, help);
        println!(
            "{}",
            serde_json::json!({
                "file": file, "line": line, "column": column, "end_line": end_line, "end_column": end_column,
                "severity": severity, "code": problem.code, "message": message, "help": help,
            })
        );
    } else if problem.is_error() && problem.path.is_some() {
        eprintln!("{}\n", notes.attach(problem.render()));
    } else {
        eprintln!("{}", notes.attach(format!("{severity}: {file}:{line}: {message}")));
    }
}

/// Checker findings in `check_core` output are [`crate::core_build::Problem`]s, emitted by
/// [`emit_checker_problem`] above; the lowering's own problems go through
/// [`emit_core_problem`]. Both read code/severity off the problem (SAL-A03).

/// A core language project (a folder with `main.uw`; `.uw` files may live in any folder): parse and lower it the way `uw build` does, without the
/// kit, so an editor can show the errors as they are typed: with `--json`, one object per error with its exact
/// columns and its suggestions as `help`; without, the same drawing `uw build` prints. The core
/// type/scale checker findings (the `uw build` gate) are merged in by severity — checker
/// errors after the lowering's errors, checker warnings after its warnings — so the lowering's
/// own output order and codes (`uw`) are unchanged. Errors fail the check, warnings do not.
fn check_core(dir: &Path, atlas: Option<PathBuf>, json: bool) -> ExitCode {
    let settings = match crate::core_build_empty::settings_of(dir) {
        Ok(settings) => settings,
        Err(message) => return failed(dir, &message, json),
    };
    if let Err(message) = crate::core_build_empty::check_base_unchanged(dir, settings.base) {
        return failed(dir, &message, json);
    }
    let atlas_path = match crate::atlas_path(atlas) {
        Ok(path) => path,
        Err(message) => return failed(dir, &message, json),
    };
    let atlas = match uw_atlas::Atlas::from_path(&atlas_path) {
        Ok(atlas) => atlas,
        Err(err) => return failed(dir, &format!("{}: {err}", atlas_path.display()), json),
    };
    let lock_path = dir.join("slots.lock");
    let lock = match std::fs::read_to_string(&lock_path) {
        Ok(text) => match uw_core::slots::SlotLock::parse(&text) {
            Ok(lock) => lock,
            Err(message) => return failed(dir, &message, json),
        },
        // Only a missing lock is a fresh lock; an unreadable one is an error, never an
        // empty lock pretending the project was never numbered.
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => uw_core::slots::SlotLock::new(),
        Err(e) => return failed(dir, &format!("{}: {e}", lock_path.display()), json),
    };
    let (errors, warnings) = match crate::core_build::lower_project(dir, &atlas, &lock, false) {
        Ok(lowered) => (
            Vec::new(),
            lowered.warnings.iter().map(|w| crate::core_build::Problem::warning(w.to_string())).collect::<Vec<_>>(),
        ),
        // A failed lowering still carries its warnings (warning-severity problems): split
        // them out instead of dropping them.
        Err(problems) => problems.into_iter().partition::<Vec<_>, _>(|p| p.is_error()),
    };
    // The build gate's checker, merged in — the ONE loop (`core_build::checker_problems` over
    // the same kept-file set the gate uses, via `project_checker_problems`): its errors count
    // as errors, its shown warnings as warnings, and the suppressed assumed-number notes count
    // separately (see `problem_split`). W3s are never emitted per finding, as before.
    let checker = crate::core_build::project_checker_problems(dir);
    let (checker_errors, checker_warnings, suppressed) = crate::core_build::problem_split(&checker);
    let total_errors = errors.len() + checker_errors;
    let total_warnings = warnings.len() + checker_warnings;
    let shown = |p: &crate::core_build::Problem| p.code != uw_core::error::W0303_ASSUMED_NUMBER;
    let mut notes = crate::anlam::TrapNotes::default();
    for problem in &errors {
        emit_core_problem(dir, problem, json, &mut notes);
    }
    for problem in checker.iter().filter(|p| p.is_error() && shown(p)) {
        emit_checker_problem(dir, problem, json, &mut notes);
    }
    for problem in &warnings {
        emit_core_problem(dir, problem, json, &mut notes);
    }
    for problem in checker.iter().filter(|p| !p.is_error() && shown(p)) {
        emit_checker_problem(dir, problem, json, &mut notes);
    }
    if !json {
        if let Some(line) = crate::build::w3_suppressed_line(suppressed) {
            eprintln!("{line}");
        }
    }
    if json {
        println!("{}", core_summary_json(total_errors, total_warnings, suppressed));
    } else if total_errors == 0 {
        println!("ok: no errors");
    }
    if total_errors == 0 { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

/// `help` with the kit's trap notes for `message` and `help` added as lines: the editor shows `help`
/// under the squiggle (`uw check --json`).
pub(crate) fn help_with_notes(notes: &mut crate::anlam::TrapNotes, message: &str, mut help: String) -> String {
    let noted = notes.attach(format!("{message}\n{help}"));
    for note in noted.lines().filter_map(|l| l.trim().strip_prefix("= note: ")) {
        if !help.is_empty() {
            help.push('\n');
        }
        help.push_str(note);
    }
    help
}

fn emit(p: Found) {
    println!(
        "{}",
        serde_json::json!({
            "file": p.file,
            "line": p.line,
            "column": p.column,
            "end_line": p.end_line,
            "end_column": p.end_column,
            "severity": "error",
            "code": p.code,
            "message": p.message,
            "help": p.help,
        })
    );
}

fn summary(json: bool, errors: usize) {
    if json {
        println!("{}", serde_json::json!({"summary": {"errors": errors, "warnings": 0}}));
    }
}

fn failed(dir: &Path, message: &str, json: bool) -> ExitCode {
    if json {
        // One JSON object per error, like every other `check --json` failure: an editor must
        // never get a bare summary (or plain stderr text) for a setup failure such as a
        // missing atlas. The error has no place of its own, so it points at the top of main.uw.
        emit(Found {
            file: dir.join("main.uw").display().to_string(),
            line: 1,
            column: 1,
            end_line: 1,
            end_column: 1,
            code: "uw".to_owned(),
            message: message.to_owned(),
            help: String::new(),
        });
    } else {
        eprintln!("error: {message}");
    }
    summary(json, 1);
    ExitCode::FAILURE
}

/// One project error line (`<file>: line N[:C]: error[CODE]: message`) as the JSON object.
/// `files` is the project's `.uw` list, walked once by the caller for every error.
fn project_problem(dir: &Path, files: &[PathBuf], error: &str) -> Found {
    let (file, rest) = match files.iter().find_map(|file| {
        error.strip_prefix(&format!("{}: ", file.display())).map(|rest| (file.clone(), rest))
    }) {
        Some(found) => found,
        // Errors that name two files (a duplicate id) point at the first one.
        None => match files.iter().find(|file| error.contains(&file.display().to_string())) {
            Some(file) => (file.clone(), error),
            None => (dir.join("uw.lock"), error),
        },
    };
    let (line, column, rest) = project_line(rest);
    let (line, column) = (line.max(1), column.max(1));
    let (code, message) = project_code(rest);
    Found {
        file: file.display().to_string(),
        line,
        column,
        end_line: line,
        end_column: column,
        code,
        message,
        help: String::new(),
    }
}

/// `line N: message` or `line N:C: message`; anything else has no position.
fn project_line(rest: &str) -> (usize, usize, &str) {
    let Some(after) = rest.strip_prefix("line ") else { return (1, 1, rest) };
    let Some((head, tail)) = after.split_once(':') else { return (1, 1, rest) };
    let Ok(line) = head.parse::<usize>() else { return (1, 1, rest) };
    if let Some((column, tail)) = tail.split_once(':') {
        if !column.is_empty() && column.chars().all(|c| c.is_ascii_digit()) {
            return (line, column.parse().unwrap_or(1), tail.trim_start());
        }
    }
    (line, 1, tail.trim_start())
}

fn project_code(rest: &str) -> (String, String) {
    let Some(after) = rest.strip_prefix("error[") else { return (String::new(), rest.to_string()) };
    let Some((code, message)) = after.split_once("]: ") else { return (String::new(), rest.to_string()) };
    (code.to_string(), message.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str, main: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("uw-check-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("main.uw"), main).unwrap();
        dir
    }

    /// The one checker loop's findings for `dir` (SAL-A03: `core_build` owns the loop now).
    fn checker(dir: &Path) -> Vec<crate::core_build::Problem> {
        crate::core_build::project_checker_problems(dir)
    }

    #[test]
    fn checker_surfaces_e2_with_canonical_code_and_suppresses_w3() {
        // E2: text + number. The problem carries the canonical long code (`E0302`) it renders
        // with, and its own severity — the fields the old `CheckerFinding` copied out.
        let dir = scratch("e2", "const X = \"hi\" + 1\n");
        let findings = checker(&dir);
        let e2 = findings.iter().find(|f| f.is_error()).expect("an E2 error finding");
        assert_eq!(e2.code, "E0302");
        assert_eq!(e2.severity.word(), "error");
        assert_eq!(e2.line, 1);
        assert!(e2.columns().1 >= 1, "{:?}", e2.columns());
        assert!(e2.render().starts_with("error[E0302]:"), "{}", e2.render());
        assert!(e2.path.as_deref().is_some_and(|p| p.ends_with("main.uw")), "{:?}", e2.path);
        let _ = std::fs::remove_dir_all(&dir);

        // W3 (assumed number): the loop returns it (code `W0303`); the split suppresses it —
        // never a shown finding, counted separately.
        let dir = scratch("w3", "const X = gold\n");
        let findings = checker(&dir);
        let (errors, warnings, suppressed) = crate::core_build::problem_split(&findings);
        assert_eq!((errors, warnings), (0, 0), "{:?}", findings.iter().map(|f| f.code).collect::<Vec<_>>());
        assert!(findings.iter().all(|f| f.code == "W0303"));
        assert!(suppressed >= 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn checker_warning_is_shown_as_warning_not_error() {
        // W2: a fractional constant into a known whole-number (Raw) setter warns.
        let dir = scratch("w2", "fn f() {\n    a.speed_modifier = 1.5\n}\n");
        let findings = checker(&dir);
        let w2 = findings
            .iter()
            .find(|f| f.code == "W0302")
            .unwrap_or_else(|| panic!("a W2 finding: {:?}", findings.iter().map(|f| f.code).collect::<Vec<_>>()));
        assert!(!w2.is_error());
        assert_eq!(w2.severity.word(), "warning");
        assert!(w2.render().starts_with("warning[W0302]:"), "{}", w2.render());
        assert!(!findings.iter().any(|f| f.is_error()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_that_does_not_core_parse_gains_no_checker_findings() {
        // The `int` type word is rejected by the core parser before the checker runs, so the
        // helper surfaces nothing for the file (the lowering's parse error is the one report).
        let dir = scratch("unparsable", "fn f(x: int) {\n}\n");
        let findings = checker(&dir);
        assert!(findings.is_empty(), "{:?}", findings.iter().map(|f| f.code).collect::<Vec<_>>());
        assert_eq!(crate::core_build::problem_split(&findings), (0, 0, 0));
        let _ = std::fs::remove_dir_all(&dir);

        // A project `read_project` cannot read (duplicate feature name) also yields nothing:
        // the lowering already names that problem, the checker must not add a second voice.
        let dir = scratch("dup", "const X = 1\n");
        let features = dir.join("features");
        std::fs::create_dir_all(features.join("a")).unwrap();
        std::fs::create_dir_all(features.join("b")).unwrap();
        std::fs::write(features.join("a").join("x.uw"), "const A = 1\n").unwrap();
        std::fs::write(features.join("b").join("x.uw"), "const B = 1\n").unwrap();
        let findings = checker(&dir);
        assert!(findings.is_empty());
        assert_eq!(crate::core_build::problem_split(&findings), (0, 0, 0));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_core_summary_keeps_warnings_meaning_and_counts_w3_separately() {
        // No suppressed notes: the summary object is byte-for-byte the pre-checker shape.
        let clean = core_summary_json(0, 2, 0);
        assert_eq!(clean, serde_json::json!({"summary": {"errors": 0, "warnings": 2}}));
        // With suppressed notes: `warnings` still counts shown warnings only, and the W3
        // count rides in its own additive field.
        let with_w3 = core_summary_json(1, 0, 424);
        assert_eq!(with_w3["summary"]["errors"], 1);
        assert_eq!(with_w3["summary"]["warnings"], 0);
        assert_eq!(with_w3["summary"]["assumed_number"], 424);
        assert_eq!(crate::build::w3_suppressed_line(0), None);
        assert_eq!(
            crate::build::w3_suppressed_line(1).as_deref(),
            Some("1 assumed-number note suppressed (declare types to silence)")
        );
        assert_eq!(
            crate::build::w3_suppressed_line(424).as_deref(),
            Some("424 assumed-number notes suppressed (declare types to silence)")
        );
    }

    #[test]
    fn the_legacy_summary_counts_shown_findings_and_skipped_separately() {
        // Nothing suppressed or skipped: byte-for-byte the pre-converter shape.
        let clean = legacy_summary_json(0, 0, 0, 0);
        assert_eq!(clean, serde_json::json!({"summary": {"errors": 0, "warnings": 0}}));
        // W3s and skipped constructs ride in their own additive fields; `warnings` still
        // counts shown warnings only.
        let with_counts = legacy_summary_json(1, 2, 424, 3);
        assert_eq!(with_counts["summary"]["errors"], 1);
        assert_eq!(with_counts["summary"]["warnings"], 2);
        assert_eq!(with_counts["summary"]["assumed_number"], 424);
        assert_eq!(with_counts["summary"]["skipped_legacy"], 3);
        assert_eq!(legacy_skipped_line(0), None);
        assert_eq!(
            legacy_skipped_line(1).as_deref(),
            Some(
                "1 legacy construct skipped for checking \
                 (record fields and areas have no core expression form)"
            )
        );
        assert!(legacy_skipped_line(7).unwrap().starts_with("7 legacy constructs skipped"));
    }

    #[test]
    fn a_project_error_line_splits_into_position_and_code() {
        assert_eq!(project_line("line 4: expected `}`"), (4, 1, "expected `}`"));
        assert_eq!(project_line("line 4:9: error[E0001]: unknown name"), (4, 9, "error[E0001]: unknown name"));
        assert_eq!(project_code("error[E0001]: unknown name"), ("E0001".to_string(), "unknown name".to_string()));
        let plain = "factions x: kayıt silinmiş";
        assert_eq!(project_line(plain), (1, 1, plain));
        assert_eq!(project_code(plain), (String::new(), plain.to_string()));
    }
}

/// Every `.uw` file under `dir`, sorted. Symlinked directories are never descended into
/// (a link cycle would otherwise recurse forever, and a link target outside the project is
/// not a project source); a canonical visited set guards the rest.
fn uw_files(dir: &Path) -> Vec<PathBuf> {
    fn walk(dir: &Path, files: &mut Vec<PathBuf>, visited: &mut std::collections::BTreeSet<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let Ok(file_type) = entry.file_type() else { continue };
            if file_type.is_symlink() {
                continue;
            }
            let path = entry.path();
            if file_type.is_dir() {
                if let Ok(canonical) = path.canonicalize() {
                    if !visited.insert(canonical) {
                        continue;
                    }
                }
                walk(&path, files, visited);
            } else if path.extension().is_some_and(|ext| ext == "uw") {
                files.push(path);
            }
        }
    }
    let mut files = Vec::new();
    let mut visited = std::collections::BTreeSet::new();
    if let Ok(canonical) = dir.canonicalize() {
        visited.insert(canonical);
    }
    walk(dir, &mut files, &mut visited);
    files.sort();
    files
}
