//! `uw report [folder]` and `uw llm [folder] [--out <file>]`: paste-ready, deterministic
//! summaries of a UW project (ROADMAP L6, decisions L-K4/L-K5).
//!
//! Integrator wiring (this module is deliberately not referenced from `main.rs` yet):
//!
//! ```text
//! mod report;
//! Some("report") => report::cmd(&args[1..]),
//! Some("llm") => report::llm_cmd(&args[1..]),
//! ```
//!
//! Contract (v1):
//! - `uw report [folder] [--atlas <p>] [--no-check] [--json] [--out <file>]`: one text block with the
//!   project kind, the entry file (`uw.toml`'s top-level `entry`, else `main.uw`), every `.uw`
//!   file (relative path) with its line count, the top-level layout,
//!   which lock files are present, the tables touched (parsed from `native.lock` changed
//!   entries and/or `uw.lock` record order when present), the import tree, the files the entry
//!   file does not import, the save-effect feature → module table (moved files whose names came from
//!   `slots.lock` are marked), the flows and their measured costs, and a check summary. The check is the
//!   same read-only work `uw check` does (`core_build::lower_project` / `build::check_sources` /
//!   `build_project::load_records`); when it cannot run (no atlas, setup message) the report
//!   says `check: not run` with the reason instead of guessing. Exit 0 whenever a report was
//!   produced — a failing check is *content* of the report, not its failure. `--no-check`
//!   skips the check (`check: not run — skipped by --no-check`). `--json` prints the same facts
//!   as one JSON object (including `entry` and `flow_costs`).
//! - `uw llm [folder] [--out <file>] [--atlas <p>] [--no-check]`: an LLM-facing markdown
//!   document (project layout above plus vocabulary pointers — `uw words`, `uw explain`,
//!   `uw why`, `uw check`, `uw graph` — and the kit trap list). Written to `--out` when given,
//!   otherwise stdout. Nothing is written anywhere else.
//! - Determinism and privacy: no timestamps, sorted everything, and **no personal paths**.
//!   Paths appear only relative to the project folder (or as a bare folder name); absolute
//!   paths coming from lower layers (atlas errors, lock messages) are scrubbed before they
//!   reach either document (ROADMAP L6 test `report_no_personal_paths`).
//!
//! Deferred beyond v1: the error + source excerpt + last `rgl_log` lines block of L-K4
//! (`uw log` already maps log lines; a `uw report --log` tail is the natural follow-up), a
//! public enumeration API in `anlam` (the trap list below is parsed from the same embedded
//! `kit-meta/anlam/tuzaklar/*.md` files `anlam` reads), the closed-vocabulary list and 10
//! examples of L-K5 (real content needs a source decision from the integrator), and writing
//! `docs/LLM.md` itself (needs a `docs/HARITA.md` entry — the integrator's job; here the
//! output path is an argument).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const REPORT_USAGE: &str = "usage:
  uw report [folder] [--atlas <atlas.json>] [--no-check] [--json] [--out <file>]
      print a paste-ready summary of a UW mod folder (kind, .uw files and lines,
      tables touched from its lock files, import tree, save effect, check summary);
      --json prints the same facts as one JSON object (with flow_costs);
      --out writes it to a file";
const LLM_USAGE: &str = "usage:
  uw llm [folder] [--out <file>] [--atlas <atlas.json>] [--no-check]
      print (or write with --out) an LLM-facing summary document of a UW mod folder:
      layout, vocabulary pointers (`uw words`, `uw explain`) and the kit trap list";

/// Lock files whose presence the report names (root of the project folder).
const KNOWN_LOCKS: &[&str] = &[
    "uw.lock",
    "native.lock",
    "slots.lock",
    "variables.lock",
    "quick_strings.lock",
    "order.lock",
    "triggers.lock",
    "flows.lock",
];

/// Directory names a mod walk never descends into (build products, not sources).
const SKIP_DIRS: &[&str] = &[".git", "target"];

/// How many check notes and lock entry ids a document shows before `(+N more)`.
const MAX_SHOWN: usize = 5;
const MAX_IDS_SHOWN: usize = 10;

/// What kind of folder this is, in the report's own words (mirrors `main::ProjectKind`, plus
/// the mixed-folder case `detect_project` rejects).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Core,
    WholeTable,
    LegacyFolder,
    Invalid,
}

impl Kind {
    fn label(self) -> &'static str {
        match self {
            Kind::Core => "core (entry file + project .uw files)",
            Kind::WholeTable => "whole-table (uw.lock record export)",
            Kind::LegacyFolder => "legacy-folder (.uw files at the top level)",
            Kind::Invalid => "invalid",
        }
    }
}

/// One `.uw` file: path relative to the project folder (forward slashes) and its line count.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UwFile {
    pub rel: String,
    pub lines: usize,
}

/// One table in a lock file: entries are record ids (`native.lock`) or, for `uw.lock`, the
/// ids in record order (only their count is shown there).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableTouch {
    pub table: String,
    pub ids: Vec<String>,
}

/// The tables one lock file records.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LockTables {
    /// `native.lock` or `uw.lock`.
    pub source: &'static str,
    pub tables: Vec<TableTouch>,
}

/// The check part of a report: either it ran (same work as `uw check`, read-only) or it could
/// not, with the reason — never a silent zero.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckSummary {
    Ran {
        errors: usize,
        warnings: usize,
        notes: Vec<String>,
    },
    NotRun {
        reason: String,
    },
}

/// Measured cost facts of one lowered flow (ROADMAP D4k): what the report can count
/// without inventing anything — the copies count recorded in `flows.lock`, the flow's
/// own generated globals (`$uw_<module>_<name>__…`: state/due/gen/kept locals, one set
/// per copy), and the operations of its generated start and step scripts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowCost {
    pub fid: i64,
    /// Concurrent copies allowed (`max N`, or 1); each copy has its own globals.
    pub copies: i64,
    /// Locked generation from `flows.lock` (`INITIAL_GEN` = 1 for a new flow).
    pub r#gen: i64,
    /// The flow's step script only runs inside a mission (D3k-c).
    pub mission_bound: bool,
    /// Distinct generated globals the flow's start/step scripts reference.
    pub globals: usize,
    /// Operations in the generated start script (one-time start cost).
    pub start_ops: usize,
    /// Operations in the generated step script (the per-step branch set).
    pub step_ops: usize,
}

/// One `import` line of a file: the resolved target (a project file's relative path, a builtin
/// `std.<name>`, or the written dotted path when it names no project file) and its `as` name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportEdge {
    pub target: String,
    /// The `as` alias written on the line, if any.
    pub alias: Option<String>,
    /// True for a builtin `std.*` import (not a project file).
    pub builtin: bool,
}

/// The imports of one project file, in written order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileImports {
    /// The file's path relative to the project folder (`main.uw`, `features/x.uw`).
    pub rel: String,
    pub imports: Vec<ImportEdge>,
}

/// One row of the save-effect table: a file's feature name and the engine-name part its
/// saved names carry. `moved` is true when the module differs from the name the file's
/// current path would derive (the file moved and `slots.lock` kept the old names).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleEntry {
    pub feature: String,
    pub module: String,
    pub moved: bool,
}

/// Everything both documents are rendered from. All paths inside are relative names only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportData {
    pub folder_name: String,
    pub kind: Kind,
    /// The root entry file: `uw.toml`'s top-level `entry` when present, otherwise `main.uw`.
    /// This is where the import tree starts and the file the build means by `main`.
    pub entry: String,
    /// Why the kind is `Invalid` (scrubbed), when it is.
    pub invalid_reason: Option<String>,
    pub uw_files: Vec<UwFile>,
    /// Top-level entry names, directories with a trailing `/`, sorted.
    pub layout: Vec<String>,
    pub locks_present: Vec<&'static str>,
    pub lock_tables: Vec<LockTables>,
    pub check: CheckSummary,
    /// Flows the check's lowering produced (Core only; empty otherwise).
    pub flows: Vec<uw_core::FlowMeta>,
    /// Measured cost facts per flow, keyed by `fid` (Core check only; empty otherwise).
    pub flow_costs: Vec<FlowCost>,
    /// Per-file imports for the import tree (Core only; empty otherwise).
    pub imports: Vec<FileImports>,
    /// Project `.uw` files the build leaves out (not reachable from the entry file), sorted.
    pub unimported: Vec<String>,
    /// Feature name → engine-name part (save effect), sorted by feature name.
    pub modules: Vec<ModuleEntry>,
}

struct Args {
    folder: PathBuf,
    atlas: Option<PathBuf>,
    out: Option<PathBuf>,
    run_check: bool,
    json: bool,
}

fn parse_args(args: &[String], usage: &str, allow_out: bool) -> Result<Args, String> {
    let mut out = Args {
        folder: PathBuf::from("."),
        atlas: None,
        out: None,
        run_check: true,
        json: false,
    };
    let mut folder_given = false;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--no-check" => out.run_check = false,
            "--json" => out.json = true,
            "--atlas" => match it.next() {
                Some(path) => out.atlas = Some(PathBuf::from(path)),
                None => return Err(format!("--atlas needs a path\n{usage}")),
            },
            "--out" if allow_out => match it.next() {
                Some(path) => out.out = Some(PathBuf::from(path)),
                None => return Err(format!("--out needs a file name\n{usage}")),
            },
            _ if arg.starts_with('-') => {
                return Err(format!("unexpected argument '{arg}'\n{usage}"));
            }
            _ if !folder_given => {
                out.folder = PathBuf::from(arg);
                folder_given = true;
            }
            _ => return Err(format!("unexpected argument '{arg}'\n{usage}")),
        }
    }
    Ok(out)
}

/// `uw report [folder] ...`. Also accepts a leading `report`/`llm` word, so the integrator may
/// wire either subcommand to this one entry point.
pub fn cmd(args: &[String]) -> ExitCode {
    match args.first().map(String::as_str) {
        Some("llm") => return llm_cmd(&args[1..]),
        Some("report") => return cmd(&args[1..]),
        _ => {}
    }
    finish(args, false)
}

/// `uw llm [folder] [--out <file>] ...`.
pub fn llm_cmd(args: &[String]) -> ExitCode {
    finish(args, true)
}

fn finish(args: &[String], llm: bool) -> ExitCode {
    let usage = if llm { LLM_USAGE } else { REPORT_USAGE };
    let parsed = match parse_args(args, usage, true) {
        Ok(parsed) => parsed,
        Err(message) => return crate::fail(&message),
    };
    let dir = match crate::enter_home(&parsed.folder) {
        Ok(dir) => dir,
        Err(message) => return crate::fail(&message),
    };
    let dir = dir.canonicalize().unwrap_or(dir);
    let dir = crate::plain(dir);
    let data = match collect_inner(&dir, parsed.run_check, parsed.atlas) {
        Ok(data) => data,
        Err(message) => return crate::fail(&message),
    };
    let text = if llm {
        render_llm(&data)
    } else if parsed.json {
        render_report_json(&data)
    } else {
        render_report(&data)
    };
    match &parsed.out {
        Some(path) => {
            if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
                if let Err(err) = std::fs::create_dir_all(parent) {
                    return crate::fail(&format!("{}: {err}", path.display()));
                }
            }
            match std::fs::write(path, &text) {
                Ok(()) => {
                    println!("wrote {}", path.display());
                    ExitCode::SUCCESS
                }
                Err(err) => crate::fail(&format!("{}: {err}", path.display())),
            }
        }
        None => {
            print!("{text}");
            ExitCode::SUCCESS
        }
    }
}

fn collect_inner(
    dir: &Path,
    run_check: bool,
    atlas: Option<PathBuf>,
) -> Result<ReportData, String> {
    if !dir.is_dir() {
        return Err(format!("'{}' is not a folder", dir.display()));
    }
    let (kind, invalid_reason) = match crate::detect_project(dir) {
        Ok(crate::ProjectKind::Core) => (Kind::Core, None),
        Ok(crate::ProjectKind::WholeTable) => (Kind::WholeTable, None),
        Ok(crate::ProjectKind::LegacyFolder) => (Kind::LegacyFolder, None),
        Err(message) => (Kind::Invalid, Some(scrub(&message, dir))),
    };
    // `detect_project` already validated `uw.toml`'s entry for Core projects; an invalid or
    // missing file falls back to `main.uw` without pretending the entry is broken here.
    let entry = uw_core::project::entry_file(dir);
    let uw_files = collect_uw_files(dir);
    let locks_present: Vec<&'static str> = KNOWN_LOCKS
        .iter()
        .copied()
        .filter(|name| dir.join(name).is_file())
        .collect();
    let mut lock_tables = Vec::new();
    if locks_present.contains(&"native.lock") {
        if let Ok(text) = std::fs::read_to_string(dir.join("native.lock")) {
            lock_tables.push(LockTables {
                source: "native.lock",
                tables: parse_native_lock(&text),
            });
        }
    }
    if locks_present.contains(&"uw.lock") {
        if let Ok(text) = std::fs::read_to_string(dir.join("uw.lock")) {
            lock_tables.push(LockTables {
                source: "uw.lock",
                tables: parse_uw_lock(&text),
            });
        }
    }
    let import_analysis = if kind == Kind::Core {
        analyze_imports(dir, &entry)
    } else {
        ImportAnalysis {
            files: Vec::new(),
            unimported: Vec::new(),
        }
    };
    let output = if !run_check {
        CheckOutput::empty(CheckSummary::NotRun {
            reason: "skipped by --no-check".to_owned(),
        })
    } else if kind == Kind::Invalid {
        CheckOutput::empty(CheckSummary::NotRun {
            reason: "the folder mixes a whole-table export with core code".to_owned(),
        })
    } else {
        do_check(dir, kind, atlas)
    };
    let CheckOutput {
        check,
        flows,
        flow_costs,
        mut modules,
    } = output;
    if modules.is_empty() && kind == Kind::Core {
        modules = locked_module_entries(dir);
    }
    Ok(ReportData {
        folder_name: folder_name(dir),
        kind,
        entry,
        invalid_reason,
        uw_files,
        layout: top_level_layout(dir),
        locks_present,
        lock_tables,
        check,
        flows,
        flow_costs,
        imports: import_analysis.files,
        unimported: import_analysis.unimported,
        modules,
    })
}

/// The folder's own name only — never a path (the report must be pasteable into a public repo).
fn folder_name(dir: &Path) -> String {
    dir.file_name()
        .and_then(|n| n.to_str())
        .filter(|n| !n.is_empty())
        .unwrap_or("project")
        .to_owned()
}

/// Every `.uw` file under `dir` (recursive, skipping `.git`/`target`), sorted by relative path,
/// with its line count. An unreadable file still counts, with the lines its bytes hold.
fn collect_uw_files(dir: &Path) -> Vec<UwFile> {
    fn walk(base: &Path, dir: &Path, out: &mut Vec<UwFile>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        paths.sort();
        for path in paths {
            if path.is_dir() {
                let name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or_default();
                if !SKIP_DIRS.contains(&name) {
                    walk(base, &path, out);
                }
            } else if path.extension().is_some_and(|ext| ext == "uw") {
                let rel = path
                    .strip_prefix(base)
                    .map(|p| {
                        p.components()
                            .map(|c| c.as_os_str().to_string_lossy().into_owned())
                            .collect::<Vec<_>>()
                            .join("/")
                    })
                    .unwrap_or_else(|_| {
                        path.file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned()
                    });
                let lines = std::fs::read(&path)
                    .map(|bytes| count_lines(&bytes))
                    .unwrap_or(0);
                out.push(UwFile { rel, lines });
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out.sort_by(|a, b| a.rel.cmp(&b.rel));
    out
}

fn count_lines(bytes: &[u8]) -> usize {
    if bytes.is_empty() {
        return 0;
    }
    // `str::lines` counts a final line without (or with) its newline, and no phantom line after it.
    String::from_utf8_lossy(bytes).lines().count()
}

/// The project's top-level entry names (directories keep a trailing `/`), sorted.
fn top_level_layout(dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .flatten()
        .map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            if e.path().is_dir() {
                format!("{name}/")
            } else {
                name
            }
        })
        .collect();
    names.sort();
    names
}

/// `native.lock`: `[table]` sections with `id = "fingerprint"` lines (the form `native_guard`
/// writes). Comment lines and keys before any section are ignored.
fn parse_native_lock(text: &str) -> Vec<TableTouch> {
    let mut tables: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut current: Option<String> = None;
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(section) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            current = Some(section.trim().to_owned());
            tables.entry(section.trim().to_owned()).or_default();
            continue;
        }
        if let (Some(table), Some((key, _))) = (&current, line.split_once('=')) {
            let key = key.trim().trim_matches('"').to_owned();
            if !key.is_empty() {
                tables.entry(table.clone()).or_default().push(key);
            }
        }
    }
    tables
        .into_iter()
        .map(|(table, mut ids)| {
            ids.sort();
            TableTouch { table, ids }
        })
        .collect()
}

/// `uw.lock`: the `[tables]` section of `key = ["id", ...]` arrays (the form
/// `uw_decomp::project::write_lock` writes; arrays may span lines).
fn parse_uw_lock(text: &str) -> Vec<TableTouch> {
    let mut tables: Vec<TableTouch> = Vec::new();
    let mut in_tables = false;
    let mut pending: Option<(String, String)> = None; // (table, accumulated value)
    for raw in text.lines() {
        let line = raw.trim();
        if let Some((_, value)) = &mut pending {
            value.push(' ');
            value.push_str(line);
            if brackets_balanced(value) {
                let (name, done) = pending.take().unwrap();
                tables.push(TableTouch {
                    table: name,
                    ids: quoted_strings(&done),
                });
            }
            continue;
        }
        if line.starts_with('[') {
            in_tables = line == "[tables]";
            continue;
        }
        if !in_tables || line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            let value = value.trim().to_owned();
            if brackets_balanced(&value) {
                tables.push(TableTouch {
                    table: key.trim().to_owned(),
                    ids: quoted_strings(&value),
                });
            } else {
                pending = Some((key.trim().to_owned(), value));
            }
        }
    }
    if let Some((name, done)) = pending {
        tables.push(TableTouch {
            table: name,
            ids: quoted_strings(&done),
        });
    }
    tables.sort_by(|a, b| a.table.cmp(&b.table));
    tables
}

/// True when every `[` in `value` (outside strings) has its `]`.
fn brackets_balanced(value: &str) -> bool {
    let mut depth = 0i32;
    let mut in_string = false;
    let mut escaped = false;
    for c in value.chars() {
        if in_string {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
            }
            continue;
        }
        match c {
            '"' => in_string = true,
            '[' => depth += 1,
            ']' => depth -= 1,
            _ => {}
        }
    }
    depth <= 0
}

/// The `"..."` strings of a TOML array value, unescaped (`\"`, `\\`).
fn quoted_strings(value: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c != '"' {
            continue;
        }
        let mut current = String::new();
        let mut escaped = false;
        for c in chars.by_ref() {
            if escaped {
                current.push(c);
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                break;
            } else {
                current.push(c);
            }
        }
        out.push(current);
    }
    out
}

/// Everything `do_check` produces besides the check summary: the flows and their measured
/// costs, and the save-effect module table (Core check only).
struct CheckOutput {
    check: CheckSummary,
    flows: Vec<uw_core::FlowMeta>,
    flow_costs: Vec<FlowCost>,
    modules: Vec<ModuleEntry>,
}

/// One check note in a single line: the diagnostic code when there is one, the problem's
/// `file:line: message`, and its help when present (newlines folded so one note is one line).
fn problem_note(p: &crate::core_build::Problem) -> String {
    let mut note = String::new();
    if p.code != "uw" {
        note.push_str(&format!("[{}] ", p.code));
    }
    note.push_str(&p.to_string());
    if let Some(help) = &p.help {
        let help = help.split_whitespace().collect::<Vec<_>>().join(" ");
        if !help.is_empty() {
            note.push_str(&format!(" ({help})"));
        }
    }
    note
}

/// The legacy twin of [`problem_note`]: code, message and help on one line.
fn legacy_problem_note(diag: &uw_diag::Diagnostic) -> String {
    let mut note = format!("[{}] {}", diag.code, diag.message);
    if let Some(help) = &diag.help {
        let help = help.split_whitespace().collect::<Vec<_>>().join(" ");
        if !help.is_empty() {
            note.push_str(&format!(" ({help})"));
        }
    }
    note
}

impl CheckOutput {
    fn empty(check: CheckSummary) -> CheckOutput {
        CheckOutput {
            check,
            flows: Vec::new(),
            flow_costs: Vec::new(),
            modules: Vec::new(),
        }
    }
}

/// The read-only check `uw check` performs, by project kind. A setup failure (no atlas, ...)
/// is `NotRun` with the reason; source problems are counted with their first messages.
fn do_check(dir: &Path, kind: Kind, atlas: Option<PathBuf>) -> CheckOutput {
    match kind {
        Kind::Core => {
            let atlas_path = match crate::atlas_path(atlas) {
                Ok(path) => path,
                Err(message) => return CheckOutput::empty(not_run(&message, dir)),
            };
            let atlas = match uw_atlas::Atlas::from_path(&atlas_path) {
                Ok(atlas) => atlas,
                Err(err) => {
                    let name = atlas_path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    return CheckOutput::empty(not_run(&format!("atlas {name}: {err}"), dir));
                }
            };
            let lock = match std::fs::read_to_string(dir.join("slots.lock")) {
                Ok(text) => match uw_core::slots::SlotLock::parse(&text) {
                    Ok(lock) => lock,
                    Err(message) => return CheckOutput::empty(not_run(&message, dir)),
                },
                Err(_) => uw_core::slots::SlotLock::new(),
            };
            match crate::core_build::lower_project(dir, &atlas, &lock, false) {
                Ok(lowered) => {
                    let flows = lowered.flows.clone();
                    let flow_costs = measure_flow_costs(&lowered);
                    let modules = module_entries_from_lowering(dir, &lowered);
                    CheckOutput {
                        check: CheckSummary::Ran {
                            errors: 0,
                            warnings: lowered.warnings.len(),
                            notes: lowered
                                .warnings
                                .iter()
                                .take(MAX_SHOWN)
                                .map(|w| scrub(&w.to_string(), dir))
                                .collect(),
                        },
                        flows,
                        flow_costs,
                        modules,
                    }
                }
                Err(problems) => CheckOutput::empty(CheckSummary::Ran {
                    errors: problems.len(),
                    warnings: 0,
                    notes: problems
                        .iter()
                        .take(MAX_SHOWN)
                        .map(|p| scrub(&problem_note(p), dir))
                        .collect(),
                }),
            }
        }
        Kind::LegacyFolder => {
            let (_dir, paths) = match crate::build::folder(dir) {
                Ok(found) => found,
                Err(message) => return CheckOutput::empty(not_run(&message, dir)),
            };
            match crate::build::check_sources(dir, &paths, atlas) {
                Ok(_) => CheckOutput::empty(CheckSummary::Ran {
                    errors: 0,
                    warnings: 0,
                    notes: Vec::new(),
                }),
                Err(crate::build::CheckFailure::Message(message)) => {
                    CheckOutput::empty(not_run(&message, dir))
                }
                Err(crate::build::CheckFailure::Parse(problems))
                | Err(crate::build::CheckFailure::Errors(problems)) => {
                    CheckOutput::empty(CheckSummary::Ran {
                        errors: problems.len(),
                        warnings: 0,
                        notes: problems
                            .iter()
                            .take(MAX_SHOWN)
                            .map(|p| scrub(&legacy_problem_note(&p.diag), dir))
                            .collect(),
                    })
                }
            }
        }
        Kind::WholeTable => {
            let (atlas, schemas) = match crate::build_project::project_atlas(dir, atlas) {
                Ok(found) => found,
                Err(message) => return CheckOutput::empty(not_run(&message, dir)),
            };
            match crate::build_project::load_records(dir, &atlas, &schemas) {
                Ok(_) => CheckOutput::empty(CheckSummary::Ran {
                    errors: 0,
                    warnings: 0,
                    notes: Vec::new(),
                }),
                Err(crate::build_project::LoadFailure::Words(message)) => {
                    CheckOutput::empty(CheckSummary::Ran {
                        errors: 1,
                        warnings: 0,
                        notes: vec![scrub(&message, dir)],
                    })
                }
                Err(crate::build_project::LoadFailure::Records(errors)) => {
                    CheckOutput::empty(CheckSummary::Ran {
                        errors: errors.len(),
                        warnings: 0,
                        notes: errors
                            .iter()
                            .take(MAX_SHOWN)
                            .map(|e| scrub(e, dir))
                            .collect(),
                    })
                }
            }
        }
        Kind::Invalid => CheckOutput::empty(CheckSummary::NotRun {
            reason: "the folder mixes a whole-table export with core code".to_owned(),
        }),
    }
}

fn not_run(message: &str, dir: &Path) -> CheckSummary {
    CheckSummary::NotRun {
        reason: scrub(message, dir),
    }
}

/// The import graph of a Core project (read-only parse of the project files):
/// per-file imports in written order, and the project files the build leaves out.
struct ImportAnalysis {
    files: Vec<FileImports>,
    unimported: Vec<String>,
}

/// Reads the project files and parses each one only to collect its `import` lines. This
/// follows the compiler's own rules (`read_project` feature names, `resolve_import` target
/// lookup, the `entry` file as the `main` root): when the entry has imports, only what it
/// reaches is built; with no import in the entry every non-`lib/` file is a root and only
/// unimported `lib/` files are left out. Any read/parse failure leaves the analysis empty
/// rather than guessing.
fn analyze_imports(dir: &Path, entry: &str) -> ImportAnalysis {
    let empty = || ImportAnalysis {
        files: Vec::new(),
        unimported: Vec::new(),
    };
    let project = match crate::core_build::read_project(dir) {
        Ok(project) => project,
        Err(_) => return empty(),
    };
    let paths: BTreeMap<String, String> = project
        .iter()
        .map(|(feature, path, _)| (path.clone(), feature.clone()))
        .collect();
    let mut edge_map: BTreeMap<String, Vec<ImportEdge>> = BTreeMap::new();
    for (feature, path, text) in &project {
        let mut edges = Vec::new();
        if let Ok(ast) = uw_core::parse(feature, path, text) {
            for import in &ast.imports {
                let dotted: Vec<&str> = import
                    .path
                    .parts
                    .iter()
                    .map(|part| part.text.as_str())
                    .collect();
                let alias = import.alias.as_ref().map(|a| a.text.clone());
                if dotted.first() == Some(&"std") {
                    edges.push(ImportEdge {
                        target: dotted.join("."),
                        alias,
                        builtin: true,
                    });
                    continue;
                }
                let exists = |candidate: &str| paths.contains_key(candidate);
                let target = match crate::core_build::resolve_import(&dotted, &exists) {
                    Ok(found) => found,
                    Err(_) => dotted.join("."),
                };
                edges.push(ImportEdge {
                    target,
                    alias,
                    builtin: false,
                });
            }
        }
        edge_map.insert(path.clone(), edges);
    }
    let entry_has_imports = edge_map.get(entry).is_some_and(|edges| !edges.is_empty());
    let roots: Vec<String> = if paths.contains_key(entry) && entry_has_imports {
        vec![entry.to_owned()]
    } else {
        project
            .iter()
            .filter(|(_, path, _)| !path.starts_with("lib/"))
            .map(|(_, path, _)| path.clone())
            .collect()
    };
    let mut built: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut stack: Vec<String> = roots.into_iter().rev().collect();
    while let Some(rel) = stack.pop() {
        if !built.insert(rel.clone()) {
            continue;
        }
        if let Some(edges) = edge_map.get(&rel) {
            for edge in edges.iter().rev() {
                if !edge.builtin && edge_map.contains_key(&edge.target) {
                    stack.push(edge.target.clone());
                }
            }
        }
    }
    let mut unimported: Vec<String> = project
        .iter()
        .map(|(_, path, _)| path.clone())
        .filter(|path| !built.contains(path))
        .collect();
    unimported.sort();
    let mut files: Vec<FileImports> = project
        .iter()
        .map(|(_, path, _)| FileImports {
            rel: path.clone(),
            imports: edge_map.get(path).cloned().unwrap_or_default(),
        })
        .collect();
    files.sort_by(|a, b| a.rel.cmp(&b.rel));
    ImportAnalysis { files, unimported }
}

/// The module name a file's current path would derive (mirrors `assign_modules`): a file
/// with a colliding stem carries its path-derived feature name, else `module_part(path)`.
fn expected_module(path: &str, feature: &str) -> String {
    let stem = path
        .strip_suffix(".uw")
        .unwrap_or(path)
        .rsplit('/')
        .next()
        .unwrap_or(path);
    if feature != stem {
        feature.to_owned()
    } else {
        crate::core_build::module_part(path)
    }
}

/// Feature name → engine-name part for the files lowering saw (`Lowered.modules`). The
/// current path comes from the project files (`read_project`), and `slots.lock` is what
/// `assign_modules` read before lowering (`lower_project` was given the parsed lock); a
/// module that differs from the name its current path derives was kept from the lock.
fn module_entries_from_lowering(dir: &Path, lowered: &uw_core::Lowered) -> Vec<ModuleEntry> {
    let feature_paths: BTreeMap<String, String> = crate::core_build::read_project(dir)
        .map(|files| {
            files
                .into_iter()
                .map(|(feature, path, _)| (feature, path))
                .collect()
        })
        .unwrap_or_default();
    lowered
        .modules
        .iter()
        .map(|(feature, module)| {
            let moved = feature_paths
                .get(feature)
                .is_some_and(|path| expected_module(path, feature) != *module);
            ModuleEntry {
                feature: feature.clone(),
                module: module.clone(),
                moved,
            }
        })
        .collect()
}

/// Fallback save-effect table from `slots.lock` alone (when the check did not run or did
/// not lower): every current project file that has a `[modules]` entry, with the module
/// name the lock keeps, sorted by feature name.
fn locked_module_entries(dir: &Path) -> Vec<ModuleEntry> {
    let Ok(text) = std::fs::read_to_string(dir.join("slots.lock")) else {
        return Vec::new();
    };
    let Ok(lock) = uw_core::slots::SlotLock::parse(&text) else {
        return Vec::new();
    };
    let Ok(project) = crate::core_build::read_project(dir) else {
        return Vec::new();
    };
    let path_features: BTreeMap<String, String> = project
        .into_iter()
        .map(|(feature, path, _)| (path, feature))
        .collect();
    let mut entries: Vec<ModuleEntry> = lock
        .modules()
        .filter_map(|(path, module)| {
            let feature = path_features.get(path)?.clone();
            let moved = expected_module(path, &feature) != module;
            Some(ModuleEntry {
                feature,
                module: module.to_owned(),
                moved,
            })
        })
        .collect();
    entries.sort_by(|a, b| a.feature.cmp(&b.feature));
    entries
}

/// The indented import tree starting at the project's entry file (`uw.toml`'s `entry`, else
/// `main.uw`), each line `target` plus `as <alias>` when the import wrote one. A file reached
/// a second time is shown with `(yukarıda)` and not expanded again; a projected cycle is cut
/// the same way (the compiler rejects cycles, so a well-formed project never prints one from
/// an ancestor).
fn import_tree_lines(data: &ReportData) -> Vec<String> {
    let by_rel: BTreeMap<&str, &FileImports> = data
        .imports
        .iter()
        .map(|file| (file.rel.as_str(), file))
        .collect();
    let entry = data.entry.as_str();
    if !by_rel.contains_key(entry) {
        return Vec::new();
    }
    fn walk(
        rel: &str,
        depth: usize,
        by_rel: &BTreeMap<&str, &FileImports>,
        visited: &mut std::collections::BTreeSet<String>,
        lines: &mut Vec<String>,
    ) {
        let Some(file) = by_rel.get(rel) else {
            return;
        };
        for edge in &file.imports {
            let label = match &edge.alias {
                Some(alias) => format!("{} as {alias}", edge.target),
                None => edge.target.clone(),
            };
            let indent = "  ".repeat(depth);
            if edge.builtin || !by_rel.contains_key(edge.target.as_str()) {
                lines.push(format!("{indent}{label}"));
                continue;
            }
            if visited.contains(&edge.target) {
                lines.push(format!("{indent}{label} (yukarıda)"));
                continue;
            }
            visited.insert(edge.target.clone());
            lines.push(format!("{indent}{label}"));
            walk(&edge.target, depth + 1, by_rel, visited, lines);
        }
    }
    let mut visited = std::collections::BTreeSet::new();
    visited.insert(entry.to_owned());
    let mut lines = vec![entry.to_owned()];
    walk(entry, 1, &by_rel, &mut visited, &mut lines);
    lines
}

/// The heading over the files the build leaves out, naming the entry file it started from.
fn unimported_heading(entry: &str) -> String {
    if entry == uw_core::project::DEFAULT_ENTRY {
        "derlenmeyen dosyalar (main.uw'nin import etmediği)".to_owned()
    } else {
        format!("derlenmeyen dosyalar ({entry} dosyasının import etmediği)")
    }
}

/// Measures each flow's cost from the lowering that produced it (ROADMAP D4k):
/// copies/gen from the flows lock, and from the generated scripts the flow's own
/// globals and operation counts. Nothing here is an estimate: every number is read
/// off the lowered build.
fn measure_flow_costs(lowered: &uw_core::Lowered) -> Vec<FlowCost> {
    lowered
        .flows
        .iter()
        .map(|flow| {
            let module = lowered
                .modules
                .get(&flow.feature)
                .cloned()
                .unwrap_or_else(|| flow.feature.clone());
            let start = format!("uw_{module}_{}", flow.name);
            // A named flow's start script is `uw_<module>_<name>`; an anonymous `after`
            // flow's start script is pushed as `script_uw_<module>_<name>` (flow.rs).
            let start_ops = script_ops(lowered, &start)
                .or_else(|| script_ops(lowered, &format!("script_{start}")))
                .unwrap_or(&[]);
            let step_name = format!("uw_{module}_{}__step", flow.name);
            let step_ops = script_ops(lowered, &step_name).unwrap_or(&[]);
            let global_prefix = format!("$uw_{module}_{}__", flow.name);
            let mut globals = std::collections::BTreeSet::new();
            for op in start_ops.iter().chain(step_ops.iter()) {
                for arg in &op.args {
                    if let uw_core::Arg::Global(name) = arg {
                        if name.starts_with(&global_prefix) {
                            globals.insert(name.clone());
                        }
                    }
                }
            }
            let entry = lowered.flows_lock.get(&flow.feature, &flow.name);
            FlowCost {
                fid: flow.fid,
                copies: lowered.flows_lock.copies_of(&flow.feature, &flow.name),
                r#gen: entry.map_or(uw_core::flows_lock::INITIAL_GEN, |e| e.r#gen),
                mission_bound: entry.is_some_and(|e| e.mission_bound),
                globals: globals.len(),
                start_ops: start_ops.len(),
                step_ops: step_ops.len(),
            }
        })
        .collect()
}

fn script_ops<'a>(lowered: &'a uw_core::Lowered, name: &str) -> Option<&'a [uw_core::Op]> {
    lowered
        .scripts
        .iter()
        .find(|(script, _)| script == name)
        .map(|(_, ops)| ops.as_slice())
}

/// One line of `message` with every personal path removed: the project folder and the home
/// folder (either slash direction) become `.`, and any other absolute path (`X:\...`,
/// `\\?\...`, `/home/<user>/...`) collapses to its last component's placeholder — a pasted
/// report must never carry the author's machine layout.
pub fn scrub(message: &str, dir: &Path) -> String {
    let mut out = message.replace('\n', " ").replace('\r', " ");
    let mut needles: Vec<String> = vec![dir.display().to_string()];
    if let Ok(canon) = dir.canonicalize() {
        needles.push(canon.display().to_string());
    }
    for var in ["USERPROFILE", "HOME"] {
        if let Ok(home) = std::env::var(var) {
            if !home.is_empty() {
                needles.push(home.clone());
                needles.push(home.replace('\\', "/"));
            }
        }
    }
    needles.sort_by(|a, b| b.len().cmp(&a.len()));
    needles.dedup();
    for needle in &needles {
        if !needle.is_empty() {
            out = out.replace(needle, ".");
            let plain = needle.strip_prefix(r"\\?\").unwrap_or(needle);
            if plain != needle.as_str() && !plain.is_empty() {
                out = out.replace(plain, ".");
            }
        }
    }
    scrub_absolute_paths(&out)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Removes leftover absolute paths that were not under the project or home folder.
fn scrub_absolute_paths(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let starts = |i: usize, prefix: &str| {
        chars[i..].iter().zip(prefix.chars()).all(|(a, b)| a == &b)
            && chars.len() - i >= prefix.chars().count()
    };
    let boundary = |i: usize| {
        i == 0
            || chars[i - 1].is_whitespace()
            || matches!(chars[i - 1], '"' | '\'' | '`' | '(' | '<' | '=')
    };
    let path_char =
        |c: char| !c.is_whitespace() && !matches!(c, '"' | '\'' | '`' | '<' | '>' | ',' | ';');
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        // Windows long-path prefix or UNC path (`\\?\C:\...`, `\\server\share\...`).
        if boundary(i) && starts(i, r"\\") {
            let mut j = i;
            while j < chars.len() && path_char(chars[j]) {
                j += 1;
            }
            out.push_str("<path>");
            i = j;
            continue;
        }
        // Windows drive path (`C:\...` or `C:/...`).
        if boundary(i)
            && chars[i].is_ascii_alphabetic()
            && chars.get(i + 1) == Some(&':')
            && matches!(chars.get(i + 2), Some('\\') | Some('/'))
        {
            let mut j = i;
            while j < chars.len() && path_char(chars[j]) {
                j += 1;
            }
            out.push_str("<path>");
            i = j;
            continue;
        }
        // Unix home path (`/home/<user>/...`, `/Users/<user>/...`, `/root/...`): drop the
        // prefix and the user name, keep the rest relative (`./kit/x.py`).
        if boundary(i) && chars[i] == '/' {
            let mut consumed = false;
            for prefix in ["/home/", "/Users/", "/root/"] {
                if starts(i, prefix) {
                    let mut j = i + prefix.len();
                    while j < chars.len() && chars[j] != '/' && !chars[j].is_whitespace() {
                        j += 1;
                    }
                    out.push('.');
                    i = j;
                    consumed = true;
                    break;
                }
            }
            if consumed {
                continue;
            }
            let after_root_ok = match chars.get(i + 5) {
                None => true,
                Some(c) => c.is_whitespace() || matches!(c, '"' | '\'' | '`' | ',' | ';'),
            };
            if starts(i, "/root") && after_root_ok {
                out.push('.');
                i += 5;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

fn plural(n: usize, one: &str, many: &str) -> String {
    if n == 1 {
        format!("{n} {one}")
    } else {
        format!("{n} {many}")
    }
}

fn check_lines(check: &CheckSummary) -> Vec<String> {
    match check {
        CheckSummary::Ran {
            errors,
            warnings,
            notes,
        } => {
            let mut lines = vec![format!(
                "check: ran — {}, {}",
                plural(*errors, "error", "errors"),
                plural(*warnings, "warning", "warnings")
            )];
            // Notes are capped at MAX_SHOWN; the count in the first line stays exact.
            for note in notes {
                lines.push(format!("  - {note}"));
            }
            lines
        }
        CheckSummary::NotRun { reason } => vec![format!(
            "check: not run — {reason} (run `uw check` for details)"
        )],
    }
}

fn lock_table_lines(data: &ReportData) -> Vec<String> {
    let mut lines = Vec::new();
    for lock in &data.lock_tables {
        let what = if lock.source == "native.lock" {
            "changed Native entries"
        } else {
            "whole-table record order"
        };
        lines.push(format!("  {} ({what}):", lock.source));
        if lock.tables.is_empty() {
            lines.push("    (no table sections read)".to_owned());
            continue;
        }
        for table in &lock.tables {
            if lock.source == "native.lock" {
                let shown: Vec<&str> = table
                    .ids
                    .iter()
                    .take(MAX_IDS_SHOWN)
                    .map(String::as_str)
                    .collect();
                let mut line = format!(
                    "    {} ({}): {}",
                    table.table,
                    plural(table.ids.len(), "entry", "entries"),
                    shown.join(", ")
                );
                if table.ids.len() > MAX_IDS_SHOWN {
                    line.push_str(&format!(" (+{} more)", table.ids.len() - MAX_IDS_SHOWN));
                }
                lines.push(line);
            } else {
                lines.push(format!(
                    "    {}: {}",
                    table.table,
                    plural(table.ids.len(), "record", "records")
                ));
            }
        }
    }
    lines
}

/// The `uw report` document.
pub fn render_report(data: &ReportData) -> String {
    let total_lines: usize = data.uw_files.iter().map(|f| f.lines).sum();
    let mut out = String::new();
    out.push_str("uw report\n");
    out.push_str(&format!("folder: {}\n", data.folder_name));
    if data.kind == Kind::Core {
        out.push_str(&format!("entry: {}\n", data.entry));
    }
    match data.kind {
        Kind::Invalid => {
            out.push_str("kind: invalid\n");
            if let Some(reason) = &data.invalid_reason {
                out.push_str(&format!("  {reason}\n"));
            }
        }
        kind => out.push_str(&format!("kind: {}\n", kind.label())),
    }
    out.push_str(&format!(
        "uw files: {}, {}\n",
        plural(data.uw_files.len(), "file", "files"),
        plural(total_lines, "line", "lines")
    ));
    if data.uw_files.is_empty() {
        out.push_str("  (none)\n");
    } else {
        for file in &data.uw_files {
            out.push_str(&format!(
                "  {}: {}\n",
                file.rel,
                plural(file.lines, "line", "lines")
            ));
        }
    }
    out.push_str(&format!(
        "top level: {}\n",
        if data.layout.is_empty() {
            "(empty)".to_owned()
        } else {
            data.layout.join(", ")
        }
    ));
    out.push_str(&format!(
        "locks present: {}\n",
        if data.locks_present.is_empty() {
            "(none)".to_owned()
        } else {
            data.locks_present.join(", ")
        }
    ));
    out.push_str("tables touched:\n");
    if data.lock_tables.is_empty() {
        out.push_str("  (none recorded)\n");
    } else {
        for line in lock_table_lines(data) {
            out.push_str(&line);
            out.push('\n');
        }
    }
    if data.kind == Kind::Core {
        out.push_str("İçe aktarma ağacı:\n");
        for line in import_tree_lines(data) {
            out.push_str(&line);
            out.push('\n');
        }
        out.push_str(&format!("{}:\n", unimported_heading(&data.entry)));
        if data.unimported.is_empty() {
            out.push_str("  (yok)\n");
        } else {
            for rel in &data.unimported {
                out.push_str(&format!("  {rel}\n"));
            }
        }
    }
    if !data.modules.is_empty() {
        out.push_str("Kayıt etkisi (feature -> module):\n");
        for entry in &data.modules {
            if entry.moved {
                out.push_str(&format!(
                    "  {} -> {} (taşındı, adlar kilitten)\n",
                    entry.feature, entry.module
                ));
            } else {
                out.push_str(&format!("  {} -> {}\n", entry.feature, entry.module));
            }
        }
    }
    if !data.flows.is_empty() {
        out.push_str("flows:\n");
        let mut flows: Vec<&uw_core::FlowMeta> = data.flows.iter().collect();
        flows.sort_by_key(|f| f.fid);
        for f in flows {
            let clocks = if f.clocks.is_empty() {
                "none".to_owned()
            } else {
                f.clocks
                    .iter()
                    .map(|c| match c {
                        uw_core::ast::Clock::Game => "game",
                        uw_core::ast::Clock::Mission => "mission",
                    })
                    .collect::<Vec<_>>()
                    .join("+")
            };
            let base = format!(
                "  {}.{} fid={} states={} clocks={}",
                f.feature, f.name, f.fid, f.states, clocks
            );
            match data.flow_costs.iter().find(|cost| cost.fid == f.fid) {
                Some(cost) => out.push_str(&format!(
                    "{base} copies={} gen={} mission_bound={} globals={} start_ops={} step_ops={}\n",
                    cost.copies,
                    cost.r#gen,
                    if cost.mission_bound { "yes" } else { "no" },
                    cost.globals,
                    cost.start_ops,
                    cost.step_ops
                )),
                None => out.push_str(&format!("{base}\n")),
            }
        }
    }
    for line in check_lines(&data.check) {
        out.push_str(&line);
        out.push('\n');
    }
    out
}

/// The `uw report --json` document: the report's facts as one JSON object. Every flow's
/// measured cost is included under `flow_costs` (one object per flow, same order/keys as
/// [`FlowCost`]); paths are relative only and everything is sorted.
pub fn render_report_json(data: &ReportData) -> String {
    let kind = match data.kind {
        Kind::Core => "core",
        Kind::WholeTable => "whole-table",
        Kind::LegacyFolder => "legacy-folder",
        Kind::Invalid => "invalid",
    };
    let check = match &data.check {
        CheckSummary::Ran {
            errors,
            warnings,
            notes,
        } => serde_json::json!({
            "status": "ran",
            "errors": errors,
            "warnings": warnings,
            "notes": notes,
        }),
        CheckSummary::NotRun { reason } => serde_json::json!({
            "status": "not_run",
            "reason": reason,
        }),
    };
    let uw_files: Vec<serde_json::Value> = data
        .uw_files
        .iter()
        .map(|file| serde_json::json!({"path": file.rel, "lines": file.lines}))
        .collect();
    let lock_tables: Vec<serde_json::Value> = data
        .lock_tables
        .iter()
        .map(|lock| {
            let tables: Vec<serde_json::Value> = lock
                .tables
                .iter()
                .map(|table| serde_json::json!({"table": table.table, "ids": table.ids}))
                .collect();
            serde_json::json!({"source": lock.source, "tables": tables})
        })
        .collect();
    let flows: Vec<serde_json::Value> = data
        .flows
        .iter()
        .map(|flow| {
            let clocks: Vec<&str> = flow
                .clocks
                .iter()
                .map(|clock| match clock {
                    uw_core::ast::Clock::Game => "game",
                    uw_core::ast::Clock::Mission => "mission",
                })
                .collect();
            serde_json::json!({
                "feature": flow.feature,
                "name": flow.name,
                "fid": flow.fid,
                "states": flow.states,
                "clocks": clocks,
            })
        })
        .collect();
    let flow_costs: Vec<serde_json::Value> = data
        .flow_costs
        .iter()
        .map(|cost| {
            serde_json::json!({
                "fid": cost.fid,
                "copies": cost.copies,
                "gen": cost.r#gen,
                "mission_bound": cost.mission_bound,
                "globals": cost.globals,
                "start_ops": cost.start_ops,
                "step_ops": cost.step_ops,
            })
        })
        .collect();
    let modules: Vec<serde_json::Value> = data
        .modules
        .iter()
        .map(|entry| {
            serde_json::json!({
                "feature": entry.feature,
                "module": entry.module,
                "moved": entry.moved,
            })
        })
        .collect();
    let imports: Vec<serde_json::Value> = data
        .imports
        .iter()
        .map(|file| {
            let edges: Vec<serde_json::Value> = file
                .imports
                .iter()
                .map(|edge| {
                    serde_json::json!({
                        "target": edge.target,
                        "alias": edge.alias,
                        "builtin": edge.builtin,
                    })
                })
                .collect();
            serde_json::json!({"file": file.rel, "imports": edges})
        })
        .collect();
    let doc = serde_json::json!({
        "folder": data.folder_name,
        "kind": kind,
        "entry": data.entry,
        "invalid_reason": data.invalid_reason,
        "uw_files": uw_files,
        "layout": data.layout,
        "locks_present": data.locks_present,
        "lock_tables": lock_tables,
        "check": check,
        "flows": flows,
        "flow_costs": flow_costs,
        "modules": modules,
        "imports": imports,
        "import_tree": import_tree_lines(data),
        "unimported": data.unimported,
    });
    let mut text = serde_json::to_string_pretty(&doc).unwrap_or_else(|_| "{}".to_owned());
    text.push('\n');
    text
}

/// One trap row of the LLM document: where, the one-line summary, and what UW should do.
struct TrapLine {
    file: &'static str,
    number: String,
    summary: String,
    fix: Option<String>,
}

/// Every trap row of the embedded `kit-meta/anlam/tuzaklar/*.md` tables (the same files
/// `anlam` reads; parsed here because v1 has no enumeration API there), in file order.
fn trap_lines() -> Vec<TrapLine> {
    const TRAPS: &[(&str, &str)] = &[
        (
            "tuzak-1",
            include_str!("../../../kit-meta/anlam/tuzaklar/tuzak-1.md"),
        ),
        (
            "tuzak-2",
            include_str!("../../../kit-meta/anlam/tuzaklar/tuzak-2.md"),
        ),
    ];
    let clean = |s: &str| {
        s.replace("<br>", " ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };
    let mut out = Vec::new();
    for (file, text) in TRAPS {
        for line in text.lines() {
            let line = line.trim();
            if !line.starts_with('|') {
                continue;
            }
            let cells: Vec<&str> = line.trim_matches('|').split('|').map(str::trim).collect();
            if cells.len() < 3
                || cells[0].is_empty()
                || !cells[0].chars().all(|c| c.is_ascii_digit())
            {
                continue;
            }
            let summary = clean(cells[1]);
            if summary.is_empty() {
                continue;
            }
            let fix = cells.get(4).map(|c| clean(c)).filter(|c| !c.is_empty());
            out.push(TrapLine {
                file,
                number: cells[0].to_owned(),
                summary,
                fix,
            });
        }
    }
    out
}

/// The `uw llm` document: the report's facts in markdown, plus how to look names up and the
/// kit traps. Content is the project folder's real files plus this binary's embedded kit
/// tables only — no invented names, no timestamps, no absolute paths.
pub fn render_llm(data: &ReportData) -> String {
    let total_lines: usize = data.uw_files.iter().map(|f| f.lines).sum();
    let mut out = String::new();
    out.push_str("# UW mod — summary for an LLM tool\n\n");
    out.push_str(&format!(
        "Generated by `uw llm` (uw {}). Paste-ready and deterministic: relative paths only, \
         no dates, no machine-specific paths.\n\n",
        env!("CARGO_PKG_VERSION")
    ));
    out.push_str("## This project\n\n");
    out.push_str(&format!("- Folder: `{}`\n", data.folder_name));
    if data.kind == Kind::Core {
        out.push_str(&format!("- Entry file: `{}`\n", data.entry));
    }
    match data.kind {
        Kind::Invalid => {
            out.push_str("- Kind: **invalid**\n");
            if let Some(reason) = &data.invalid_reason {
                out.push_str(&format!("  - {reason}\n"));
            }
        }
        kind => out.push_str(&format!("- Kind: {}\n", kind.label())),
    }
    out.push_str(&format!(
        "- `.uw` files: {}, {}\n",
        plural(data.uw_files.len(), "file", "files"),
        plural(total_lines, "line", "lines")
    ));
    out.push_str(&format!(
        "- Lock files present: {}\n",
        if data.locks_present.is_empty() {
            "none".to_owned()
        } else {
            data.locks_present.join(", ")
        }
    ));
    for line in check_lines(&data.check) {
        // The check line(s) as-is, turned into a bullet.
        out.push_str(&format!(
            "- {}\n",
            line.strip_prefix("check: ").unwrap_or(&line)
        ));
    }
    out.push_str("\n### .uw files\n\n");
    if data.uw_files.is_empty() {
        out.push_str("- (none)\n");
    } else {
        for file in &data.uw_files {
            out.push_str(&format!(
                "- `{}` — {}\n",
                file.rel,
                plural(file.lines, "line", "lines")
            ));
        }
    }
    out.push_str("\n### Top-level layout\n\n");
    if data.layout.is_empty() {
        out.push_str("- (empty)\n");
    } else {
        for entry in &data.layout {
            out.push_str(&format!("- `{entry}`\n"));
        }
    }
    out.push_str("\n### Tables touched (from the lock files)\n\n");
    if data.lock_tables.is_empty() {
        out.push_str(
            "No `native.lock` or `uw.lock` in this folder, so no table list is recorded.\n",
        );
    } else {
        for line in lock_table_lines(data) {
            out.push_str(&format!("{}\n", line.trim_start()));
        }
    }
    if data.kind == Kind::Core {
        out.push_str("\n### İçe aktarma ağacı\n\n```text\n");
        for line in import_tree_lines(data) {
            out.push_str(&line);
            out.push('\n');
        }
        out.push_str("```\n");
        out.push_str(&format!("\n### {}\n\n", unimported_heading(&data.entry)));
        if data.unimported.is_empty() {
            out.push_str("- (yok)\n");
        } else {
            for rel in &data.unimported {
                out.push_str(&format!("- `{rel}`\n"));
            }
        }
    }
    if !data.modules.is_empty() {
        out.push_str("\n### Kayıt etkisi (feature -> module)\n\n");
        for entry in &data.modules {
            if entry.moved {
                out.push_str(&format!(
                    "- `{}` → `{}` (taşındı, adlar kilitten)\n",
                    entry.feature, entry.module
                ));
            } else {
                out.push_str(&format!("- `{}` → `{}`\n", entry.feature, entry.module));
            }
        }
    }
    out.push_str(
        "\n## Looking up a name (never invent one)\n\n\
         UW names come from the kit, not from memory. Before writing any game, operation, \
         hook or field name, look it up:\n\n\
         - `uw words [folder]` — every name a `.uw` file may use (game names, `fn` words, \
         object fields, keywords), one per line; `--json` for structured output.\n\
         - `uw explain <thing>` — what one name means, who uses it, and the kit trap notes \
         for it (add `--json` or `--all` as needed).\n\
         - `uw why \"<error text>\"` — explain a pasted compiler or game error with the kit \
         trap notes for the names in it.\n\
         - `uw check [folder]` — parse and check the mod without building; run it before \
         handing code over.\n\
         - `uw graph <thing>` — what a menu, script or name leads to.\n\n\
         Rules of thumb:\n\n\
         - A name that `uw words` / `uw explain` does not know does not exist; find the real \
         one instead of guessing a spelling.\n\
         - Scales and registers are the compiler's job: write the value, not the `x1000` \
         arithmetic or a raw register.\n\
         - Structure first (`fn`, `if`, `for`, `var`, events, your own `class` / library \
         files), mechanics second: there are no built-in mechanic words.\n",
    );
    let traps = trap_lines();
    out.push_str(&format!(
        "\n## Kit traps to avoid ({}, from `kit-meta/anlam/tuzaklar/`)\n\n",
        plural(traps.len(), "trap row", "trap rows")
    ));
    for trap in &traps {
        out.push_str(&format!(
            "- {} #{}: {}\n",
            trap.file, trap.number, trap.summary
        ));
        if let Some(fix) = &trap.fix {
            out.push_str(&format!("  - UW should: {fix}\n"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    fn temp_project(name: &str) -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let root =
            std::env::temp_dir().join(format!("uw-report-test-{}-{name}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    fn write(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn core_project(name: &str) -> PathBuf {
        let root = temp_project(name);
        write(
            &root.join("main.uw"),
            "on game.start {\n    display.message(\"hi\")\n}\n",
        );
        write(
            &root.join("features/mill.uw"),
            "// mill\nfn has_mill() -> bool {\n    true\n}\n",
        );
        write(&root.join("notes.txt"), "not uw\n");
        root
    }

    fn assert_no_personal_paths(text: &str, root: &Path) {
        assert!(
            !text.contains(&root.display().to_string()),
            "absolute project path leaked:\n{text}"
        );
        assert!(!text.contains(r"\\?\"), "long-path prefix leaked:\n{text}");
        for var in ["USERPROFILE", "HOME"] {
            if let Ok(home) = std::env::var(var) {
                if home.len() >= 3 {
                    assert!(!text.contains(&home), "home path ({var}) leaked:\n{text}");
                    assert!(
                        !text.contains(&home.replace('\\', "/")),
                        "home path ({var}, / form) leaked:\n{text}"
                    );
                }
            }
        }
    }

    #[test]
    fn report_counts_uw_files_lines_and_layout() {
        let root = core_project("counts");
        let data = collect_inner(&root, false, None).unwrap();
        assert_eq!(data.kind, Kind::Core);
        assert_eq!(
            data.folder_name,
            root.file_name().unwrap().to_string_lossy()
        );
        let rels: Vec<(&str, usize)> = data
            .uw_files
            .iter()
            .map(|f| (f.rel.as_str(), f.lines))
            .collect();
        assert_eq!(rels, [("features/mill.uw", 4), ("main.uw", 3)]);
        assert!(data.layout.contains(&"main.uw".to_owned()));
        assert!(data.layout.contains(&"features/".to_owned()));
        let text = render_report(&data);
        assert!(text.contains("kind: core"), "{text}");
        assert!(text.contains("uw files: 2 files, 7 lines"), "{text}");
        assert!(text.contains("check: not run"), "{text}");
        assert_no_personal_paths(&text, &root);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn report_tables_touched_from_native_and_uw_locks() {
        let root = core_project("locks");
        write(
            &root.join("native.lock"),
            "# GENERATED by uw\n\n[scripts]\ngame_start = \"abc\"\n[menus]\ncamp = \"def\"\nstart = \"ghi\"\n",
        );
        write(&root.join("slots.lock"), "[party]\nmill = 1\n");
        let data = collect_inner(&root, false, None).unwrap();
        assert_eq!(data.locks_present, ["native.lock", "slots.lock"]);
        let text = render_report(&data);
        assert!(
            text.contains("native.lock (changed Native entries):"),
            "{text}"
        );
        assert!(text.contains("scripts (1 entry): game_start"), "{text}");
        assert!(text.contains("menus (2 entries): camp, start"), "{text}");
        assert_no_personal_paths(&text, &root);

        let whole = temp_project("wholelock");
        write(
            &whole.join("uw.lock"),
            "kit_hash = \"x\"\n\n[tables]\nscripts = [\n    \"game_start\",\n    \"game_load\",\n]\ntroops = [\"knight\"]\n",
        );
        write(&whole.join("troops.uw"), "troop knight {}\n");
        let data = collect_inner(&whole, false, None).unwrap();
        assert_eq!(data.kind, Kind::WholeTable);
        let text = render_report(&data);
        assert!(
            text.contains("uw.lock (whole-table record order):"),
            "{text}"
        );
        assert!(text.contains("scripts: 2 records"), "{text}");
        assert!(text.contains("troops: 1 record"), "{text}");
        assert_no_personal_paths(&text, &whole);
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&whole);
    }

    #[test]
    fn report_mixed_project_is_invalid_not_a_crash() {
        let root = core_project("mixed");
        write(&root.join("uw.lock"), "kit_hash = \"x\"\n");
        let data = collect_inner(&root, false, None).unwrap();
        assert_eq!(data.kind, Kind::Invalid);
        let text = render_report(&data);
        assert!(text.contains("kind: invalid"), "{text}");
        assert!(text.contains("uw.lock"), "{text}");
        assert_no_personal_paths(&text, &root);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn report_missing_folder_is_an_error() {
        let missing =
            std::env::temp_dir().join(format!("uw-report-missing-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&missing);
        let err = collect_inner(&missing, false, None).unwrap_err();
        assert!(err.contains("is not a folder"), "{err}");
    }

    #[test]
    fn report_arg_parsing_rejects_unknown_and_extra() {
        let v = |parts: &[&str]| parts.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(parse_args(&v(&["--nope"]), REPORT_USAGE, true).is_err());
        assert!(parse_args(&v(&["a", "b"]), REPORT_USAGE, true).is_err());
        assert!(parse_args(&v(&["--out"]), REPORT_USAGE, true).is_err());
        assert!(parse_args(&v(&["--atlas"]), REPORT_USAGE, true).is_err());
        let parsed = parse_args(&v(&["mod", "--no-check"]), REPORT_USAGE, true).unwrap();
        assert_eq!(parsed.folder, PathBuf::from("mod"));
        assert!(!parsed.run_check);
    }

    #[test]
    fn report_scrubs_personal_paths_from_messages() {
        let root = core_project("scrub");
        let home = std::env::var("USERPROFILE")
            .or_else(|_| std::env::var("HOME"))
            .unwrap_or_default();
        let message = format!(
            "{}: error at {} and {} plus D:\\secret\\deep\\atlas.json and /home/someone/kit/x.py",
            root.join("main.uw").display(),
            root.join("features").join("mill.uw").display(),
            home
        );
        let cleaned = scrub(&message, &root);
        assert!(!cleaned.contains(&root.display().to_string()), "{cleaned}");
        if home.len() >= 3 {
            assert!(!cleaned.contains(&home), "{cleaned}");
            assert!(!cleaned.contains(&home.replace('\\', "/")), "{cleaned}");
        }
        assert!(!cleaned.contains("secret"), "{cleaned}");
        assert!(!cleaned.contains("/home/someone"), "{cleaned}");
        assert_no_personal_paths(&cleaned, &root);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn report_render_is_deterministic() {
        let root = core_project("determ");
        write(
            &root.join("native.lock"),
            "[scripts]\ngame_start = \"abc\"\n",
        );
        let first = render_report(&collect_inner(&root, false, None).unwrap());
        let second = render_report(&collect_inner(&root, false, None).unwrap());
        assert_eq!(first, second);
        let llm_first = render_llm(&collect_inner(&root, false, None).unwrap());
        let llm_second = render_llm(&collect_inner(&root, false, None).unwrap());
        assert_eq!(llm_first, llm_second);
        let _ = std::fs::remove_dir_all(&root);
    }

    /** True when `text` carries an ISO-like `YYYY-MM-DD` date. Bare-substring
     *  checks (`"1970"`) false-positive on temp folder names that embed the
     *  pid (`uw-report-test-19704-...`), which made this test fail whenever
     *  the pid happened to contain the substring — the intent is only that
     *  the rendered document embeds no generation date. */
    fn has_iso_date(text: &str) -> bool {
        let b = text.as_bytes();
        b.windows(10).any(|w| {
            w[4] == b'-'
                && w[7] == b'-'
                && w.iter()
                    .enumerate()
                    .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
        })
    }

    #[test]
    fn report_llm_document_has_pointers_traps_and_no_personal_paths() {
        let root = core_project("llmdoc");
        let data = collect_inner(&root, false, None).unwrap();
        let text = render_llm(&data);
        assert!(text.contains("## This project"), "{text}");
        assert!(text.contains("`features/mill.uw`"), "{text}");
        assert!(text.contains("`uw words"), "{text}");
        assert!(text.contains("`uw explain <thing>`"), "{text}");
        assert!(text.contains("`uw check [folder]`"), "{text}");
        assert!(text.contains("Kit traps to avoid"), "{text}");
        assert!(text.contains("tuzak-1 #2:"), "{text}");
        assert!(text.contains("set_relation"), "{text}");
        assert!(text.contains("UW should:"), "{text}");
        assert!(!has_iso_date(&text), "no dates:\n{text}");
        assert_no_personal_paths(&text, &root);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn report_flow_lines_carry_states_clocks_and_measured_cost() {
        let root = temp_project("flows");
        write(&root.join("main.uw"), "import escort\n");
        write(
            &root.join("features/escort.uw"),
            "var ticks = 0\nvar mark: flow\n\nfn follow() {\n    wait 1 second\n    ticks += 1\n}\n\nfn patrol() max 2 {\n    wait 1 hour\n    ticks += 1\n}\n\nfn go() {\n    start follow()\n    start patrol()\n    mark = after 2 hours {\n        ticks += 1\n    }\n}\n",
        );
        let atlas = Some(PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../uw_core/tests/fixtures/atlas_kit.json"
        )));
        let data = collect_inner(&root, true, atlas).unwrap();
        assert_eq!(data.kind, Kind::Core);
        assert!(
            matches!(data.check, CheckSummary::Ran { errors: 0, .. }),
            "{:?}",
            data.check
        );
        let follow = data
            .flows
            .iter()
            .find(|f| f.name == "follow")
            .expect("follow flow");
        let patrol = data
            .flows
            .iter()
            .find(|f| f.name == "patrol")
            .expect("patrol flow");
        let cost = |fid: i64| {
            data.flow_costs
                .iter()
                .find(|c| c.fid == fid)
                .expect("flow cost")
        };
        let follow_cost = cost(follow.fid);
        let patrol_cost = cost(patrol.fid);
        assert_eq!(follow_cost.copies, 1);
        assert_eq!(patrol_cost.copies, 2);
        assert_eq!(follow_cost.r#gen, 1);
        assert!(follow_cost.mission_bound);
        assert!(!patrol_cost.mission_bound);
        assert!(follow_cost.globals > 0 && follow_cost.start_ops > 0 && follow_cost.step_ops > 0);
        assert!(
            patrol_cost.globals > follow_cost.globals,
            "two copies keep two sets of globals: {patrol_cost:?} vs {follow_cost:?}"
        );
        assert!(patrol_cost.start_ops > 0 && patrol_cost.step_ops > 0);
        assert!(data.flows.len() >= 3, "{:?}", data.flows);
        for flow in &data.flows {
            let c = cost(flow.fid);
            assert!(
                c.start_ops > 0 && c.step_ops > 0 && c.globals > 0,
                "{flow:?} {c:?}"
            );
        }
        let text = render_report(&data);
        assert!(text.contains("flows:\n"), "{text}");
        assert!(
            text.contains(&format!(
                "  escort.follow fid={} states={} clocks=mission copies=1 gen=1 mission_bound=yes globals={} start_ops={} step_ops={}",
                follow.fid, follow.states, follow_cost.globals, follow_cost.start_ops, follow_cost.step_ops
            )),
            "{text}"
        );
        assert!(
            text.contains(&format!(
                "  escort.patrol fid={} states={} clocks=game copies=2 gen=1 mission_bound=no globals={} start_ops={} step_ops={}",
                patrol.fid, patrol.states, patrol_cost.globals, patrol_cost.start_ops, patrol_cost.step_ops
            )),
            "{text}"
        );
        assert_eq!(
            text.lines().filter(|l| l.starts_with("  escort.")).count(),
            data.flows.len(),
            "one line per flow:\n{text}"
        );
        assert_eq!(text, render_report(&data));
        assert_no_personal_paths(&text, &root);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn report_flow_cost_uses_the_real_module_of_a_colliding_file() {
        let root = temp_project("collide");
        write(&root.join("main.uw"), "// main\n");
        write(&root.join("features/stamina.uw"), "// first stamina\n");
        write(
            &root.join("features/ozellikler/stamina.uw"),
            "var ticks = 0\nvar mark: flow\n\nfn follow() {\n    wait 1 second\n    ticks += 1\n}\n\nfn go() {\n    start follow()\n}\n",
        );
        write(&root.join("ozellikler_stamina.uw"), "// root stamina\n");
        // A lock written before `[modules]`: each file keeps the part in its own file name,
        // so both colliding stamina.uw files build under the same engine-name part `stamina`.
        write(&root.join("slots.lock"), "");
        let atlas = Some(PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../uw_core/tests/fixtures/atlas_kit.json"
        )));
        let data = collect_inner(&root, true, atlas).unwrap();
        assert!(
            matches!(data.check, CheckSummary::Ran { errors: 0, .. }),
            "{:?}",
            data.check
        );
        let follow = data
            .flows
            .iter()
            .find(|f| f.name == "follow")
            .expect("follow flow");
        assert_eq!(follow.feature, "ozellikler_stamina_2");
        let cost = data
            .flow_costs
            .iter()
            .find(|c| c.fid == follow.fid)
            .expect("flow cost");
        assert!(
            cost.start_ops > 0 && cost.step_ops > 0 && cost.globals > 0,
            "flow cost must be measured from the real module, not guessed: {cost:?}\nflows: {:?}",
            data.flows
        );
        let text = render_report(&data);
        assert!(
            text.contains(&format!(
                "  ozellikler_stamina_2.follow fid={} states={} clocks=mission copies=1 gen=1 mission_bound=yes globals={} start_ops={} step_ops={}",
                follow.fid, follow.states, cost.globals, cost.start_ops, cost.step_ops
            )),
            "{text}"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn report_llm_out_writes_the_document_to_the_given_file() {
        let root = core_project("llmout");
        let out = root.join("sub").join("LLM.md");
        let args: Vec<String> = vec![
            root.display().to_string(),
            "--no-check".to_owned(),
            "--out".to_owned(),
            out.display().to_string(),
        ];
        assert_eq!(llm_cmd(&args), ExitCode::SUCCESS);
        let text = std::fs::read_to_string(&out).unwrap();
        assert!(text.contains("## This project"), "{text}");
        assert!(text.contains("`uw explain <thing>`"), "{text}");
        assert_no_personal_paths(&text, &root);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn report_lists_files_main_does_not_import_under_their_own_heading() {
        let root = temp_project("unimported");
        write(&root.join("main.uw"), "import alpha\n");
        write(&root.join("features/alpha.uw"), "// alpha\n");
        write(&root.join("features/unused.uw"), "// unused\n");
        write(&root.join("lib/unused_lib.uw"), "// lib\n");
        let data = collect_inner(&root, false, None).unwrap();
        assert_eq!(data.unimported, ["features/unused.uw", "lib/unused_lib.uw"]);
        let text = render_report(&data);
        let heading = "derlenmeyen dosyalar (main.uw'nin import etmediği):\n";
        let start = text.find(heading).expect("unimported heading");
        let section = &text[start..];
        assert!(section.starts_with(heading), "{section}");
        assert!(section.contains("\n  features/unused.uw\n"), "{section}");
        assert!(section.contains("\n  lib/unused_lib.uw\n"), "{section}");
        assert!(!section.contains("\n  features/alpha.uw\n"), "{section}");
        assert_no_personal_paths(&text, &root);

        // No import in main.uw: every non-lib file is built, only an unimported lib/ file is left out.
        let legacy = temp_project("unimported-legacy");
        write(&legacy.join("main.uw"), "// no imports\n");
        write(&legacy.join("features/used.uw"), "// used\n");
        write(&legacy.join("lib/unused.uw"), "// unused lib\n");
        let data = collect_inner(&legacy, false, None).unwrap();
        assert_eq!(data.unimported, ["lib/unused.uw"]);
        let text = render_report(&data);
        assert!(text.contains("  lib/unused.uw\n"), "{text}");
        assert_no_personal_paths(&text, &legacy);
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&legacy);
    }

    #[test]
    fn report_import_tree_shows_alias_indentation_and_repeated_file() {
        let root = temp_project("importtree");
        write(
            &root.join("main.uw"),
            "import alpha\nimport beta as b\nimport std.math as m\n",
        );
        write(&root.join("features/alpha.uw"), "import gamma\n");
        write(&root.join("features/beta.uw"), "import gamma\n");
        write(&root.join("features/gamma.uw"), "// gamma\n");
        write(&root.join("features/extra.uw"), "// extra\n");
        let data = collect_inner(&root, false, None).unwrap();
        let text = render_report(&data);
        let heading = "İçe aktarma ağacı:\n";
        let start = text.find(heading).expect("import tree heading");
        let expected = "İçe aktarma ağacı:\n\
main.uw\n\
\x20\x20features/alpha.uw\n\
\x20\x20\x20\x20features/gamma.uw\n\
\x20\x20features/beta.uw as b\n\
\x20\x20\x20\x20features/gamma.uw (yukarıda)\n\
\x20\x20std.math as m\n";
        assert!(
            text[start..].starts_with(expected),
            "tree was:\n{}",
            &text[start..]
        );
        assert_eq!(data.unimported, ["features/extra.uw"]);
        assert!(
            text.contains("  features/extra.uw\n"),
            "the unimported file is listed:\n{text}"
        );
        assert_no_personal_paths(&text, &root);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn report_save_effect_marks_moved_files_whose_names_came_from_the_lock() {
        let root = temp_project("saveeffect");
        write(&root.join("main.uw"), "import moved\nimport fresh\n");
        write(&root.join("features/moved.uw"), "// moved\n");
        write(&root.join("features/fresh.uw"), "// fresh\n");
        write(
            &root.join("slots.lock"),
            "[modules]\n\"main.uw\" = \"main\"\n\"features/moved.uw\" = \"old_names\"\n",
        );
        let atlas = Some(PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../uw_core/tests/fixtures/atlas_kit.json"
        )));
        let data = collect_inner(&root, true, atlas).unwrap();
        assert!(
            matches!(data.check, CheckSummary::Ran { errors: 0, .. }),
            "{:?}",
            data.check
        );
        let by_feature = |feature: &str| {
            data.modules
                .iter()
                .find(|entry| entry.feature == feature)
                .unwrap_or_else(|| panic!("module entry {feature}: {:?}", data.modules))
        };
        assert_eq!(by_feature("moved").module, "old_names");
        assert!(by_feature("moved").moved);
        assert_eq!(by_feature("fresh").module, "fresh");
        assert!(!by_feature("fresh").moved);
        assert_eq!(by_feature("main").module, "main");
        assert!(!by_feature("main").moved);
        let text = render_report(&data);
        assert!(text.contains("Kayıt etkisi (feature -> module):\n"), "{text}");
        assert!(
            text.contains("  moved -> old_names (taşındı, adlar kilitten)\n"),
            "{text}"
        );
        assert!(text.contains("  fresh -> fresh\n"), "{text}");
        assert!(!text.contains("  fresh -> fresh ("), "{text}");
        assert!(text.contains("  main -> main\n"), "{text}");
        assert_no_personal_paths(&text, &root);

        // Without a check the lock's [modules] table is still reported (names read from slots.lock).
        let data = collect_inner(&root, false, None).unwrap();
        let text = render_report(&data);
        assert!(
            text.contains("  moved -> old_names (taşındı, adlar kilitten)\n"),
            "{text}"
        );
        assert!(text.contains("  main -> main\n"), "{text}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn report_json_includes_flow_costs_and_is_valid_and_deterministic() {
        let root = temp_project("json");
        write(&root.join("main.uw"), "import escort\n");
        write(
            &root.join("features/escort.uw"),
            "var ticks = 0\nvar mark: flow\n\nfn follow() {\n    wait 1 second\n    ticks += 1\n}\n\nfn patrol() max 2 {\n    wait 1 hour\n    ticks += 1\n}\n\nfn go() {\n    start follow()\n    start patrol()\n}\n",
        );
        let atlas = Some(PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../uw_core/tests/fixtures/atlas_kit.json"
        )));
        let data = collect_inner(&root, true, atlas).unwrap();
        assert!(
            matches!(data.check, CheckSummary::Ran { errors: 0, .. }),
            "{:?}",
            data.check
        );
        assert!(!data.flow_costs.is_empty());
        let json_text = render_report_json(&data);
        assert_eq!(json_text, render_report_json(&data));
        let doc: serde_json::Value = serde_json::from_str(&json_text).unwrap();
        assert_eq!(doc["folder"], data.folder_name.as_str());
        assert_eq!(doc["kind"], "core");
        let costs = doc["flow_costs"].as_array().expect("flow_costs array");
        assert_eq!(costs.len(), data.flow_costs.len());
        for expected in &data.flow_costs {
            let got = costs
                .iter()
                .find(|c| c["fid"].as_i64() == Some(expected.fid))
                .unwrap_or_else(|| panic!("flow cost fid {} in {costs:?}", expected.fid));
            assert_eq!(got["copies"].as_i64(), Some(expected.copies));
            assert_eq!(got["gen"].as_i64(), Some(expected.r#gen));
            assert_eq!(got["mission_bound"].as_bool(), Some(expected.mission_bound));
            assert_eq!(got["globals"].as_u64(), Some(expected.globals as u64));
            assert_eq!(got["start_ops"].as_u64(), Some(expected.start_ops as u64));
            assert_eq!(got["step_ops"].as_u64(), Some(expected.step_ops as u64));
        }
        let flows = doc["flows"].as_array().expect("flows array");
        assert_eq!(flows.len(), data.flows.len());
        for flow in &data.flows {
            let got = flows
                .iter()
                .find(|f| f["fid"].as_i64() == Some(flow.fid))
                .unwrap();
            assert_eq!(got["feature"], flow.feature.as_str());
            assert_eq!(got["name"], flow.name.as_str());
            assert_eq!(got["states"].as_u64(), Some(flow.states as u64));
        }
        assert!(doc["uw_files"].is_array());
        assert!(doc["lock_tables"].is_array());
        assert!(doc["modules"].is_array());
        assert!(doc["imports"].is_array());
        assert!(doc["unimported"].is_array());
        assert!(doc["import_tree"].is_array());
        assert!(doc["check"]["status"] == "ran");
        assert_no_personal_paths(&json_text, &root);

        // `uw report --json` is parsed and writes JSON: exercise the CLI path with --no-check.
        let out = root.join("report.json");
        let args: Vec<String> = vec![
            root.display().to_string(),
            "--no-check".to_owned(),
            "--json".to_owned(),
            "--out".to_owned(),
            out.display().to_string(),
        ];
        assert_eq!(cmd(&args), ExitCode::SUCCESS);
        let written: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
        assert_eq!(written["kind"], "core");
        assert!(written["flow_costs"].is_array());
        let parsed = parse_args(&vec!["--json".to_owned()], REPORT_USAGE, true).unwrap();
        assert!(parsed.json);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn report_follows_configured_uw_toml_entry_for_tree_unimported_and_json() {
        let root = temp_project("entry");
        write(
            &root.join("uw.toml"),
            "base = \"native\"\nentry = \"giris.uw\"\n",
        );
        write(&root.join("giris.uw"), "import ek\n");
        write(&root.join("features/ek.uw"), "// ek\n");
        write(&root.join("features/unused.uw"), "// unused\n");
        assert!(!root.join("main.uw").exists());
        let data = collect_inner(&root, false, None).unwrap();
        assert_eq!(data.kind, Kind::Core);
        assert_eq!(data.entry, "giris.uw");
        assert_eq!(data.unimported, ["features/unused.uw"]);
        assert_eq!(
            import_tree_lines(&data),
            ["giris.uw", "  features/ek.uw"],
            "the tree starts at the configured entry"
        );
        let text = render_report(&data);
        assert!(text.contains("entry: giris.uw\n"), "{text}");
        assert!(
            text.contains("İçe aktarma ağacı:\ngiris.uw\n  features/ek.uw\n"),
            "{text}"
        );
        assert!(
            text.contains("derlenmeyen dosyalar (giris.uw dosyasının import etmediği):\n"),
            "{text}"
        );
        assert!(text.contains("  features/unused.uw\n"), "{text}");
        assert!(
            !text.contains("main.uw"),
            "the configured entry replaces main.uw in the report:\n{text}"
        );
        let json_text = render_report_json(&data);
        let doc: serde_json::Value = serde_json::from_str(&json_text).unwrap();
        assert_eq!(doc["entry"], "giris.uw");
        assert_eq!(
            doc["import_tree"],
            serde_json::json!(["giris.uw", "  features/ek.uw"])
        );
        let llm_text = render_llm(&data);
        assert!(
            llm_text.contains("- Entry file: `giris.uw`\n"),
            "{llm_text}"
        );
        assert!(
            llm_text.contains("### derlenmeyen dosyalar (giris.uw dosyasının import etmediği)\n"),
            "{llm_text}"
        );
        assert_no_personal_paths(&text, &root);
        assert_no_personal_paths(&json_text, &root);
        assert_no_personal_paths(&llm_text, &root);
        assert_eq!(text, render_report(&collect_inner(&root, false, None).unwrap()));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn report_configured_entry_in_a_subfolder_works_without_imports() {
        let root = temp_project("entry-sub");
        write(&root.join("uw.toml"), "entry = \"src/giris.uw\"\n");
        write(&root.join("src/giris.uw"), "// entry in a folder\n");
        write(&root.join("features/a.uw"), "// a\n");
        write(&root.join("lib/b.uw"), "// b\n");
        let data = collect_inner(&root, false, None).unwrap();
        assert_eq!(data.kind, Kind::Core);
        assert_eq!(data.entry, "src/giris.uw");
        assert_eq!(data.unimported, ["lib/b.uw"]);
        assert_eq!(import_tree_lines(&data), ["src/giris.uw"]);
        let text = render_report(&data);
        assert!(text.contains("entry: src/giris.uw\n"), "{text}");
        assert!(
            text.contains("derlenmeyen dosyalar (src/giris.uw dosyasının import etmediği):\n"),
            "{text}"
        );
        assert!(!text.contains("main.uw"), "{text}");
        let json_text = render_report_json(&data);
        let doc: serde_json::Value = serde_json::from_str(&json_text).unwrap();
        assert_eq!(doc["entry"], "src/giris.uw");
        assert_eq!(doc["import_tree"], serde_json::json!(["src/giris.uw"]));
        assert_no_personal_paths(&text, &root);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn report_check_and_save_effect_follow_configured_entry() {
        let root = temp_project("entry-check");
        write(&root.join("uw.toml"), "entry = \"giris.uw\"\n");
        write(&root.join("giris.uw"), "import ek\nvar x = 0\n");
        write(&root.join("features/ek.uw"), "var y = 1\n");
        let atlas = Some(PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../uw_core/tests/fixtures/atlas_kit.json"
        )));
        let data = collect_inner(&root, true, atlas).unwrap();
        assert_eq!(data.kind, Kind::Core);
        assert_eq!(data.entry, "giris.uw");
        assert!(
            matches!(data.check, CheckSummary::Ran { errors: 0, .. }),
            "{:?}",
            data.check
        );
        let entry_module = data
            .modules
            .iter()
            .find(|entry| entry.feature == "main")
            .unwrap_or_else(|| panic!("entry module entry: {:?}", data.modules));
        assert_eq!(entry_module.module, "main");
        assert!(!entry_module.moved);
        let text = render_report(&data);
        assert!(text.contains("entry: giris.uw\n"), "{text}");
        assert!(text.contains("  main -> main\n"), "{text}");
        assert_no_personal_paths(&text, &root);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn report_invalid_uw_toml_entry_is_invalid_with_scrubbed_reason() {
        let root = core_project("badentry");
        write(&root.join("uw.toml"), "entry = \"../disari.uw\"\n");
        let data = collect_inner(&root, false, None).unwrap();
        assert_eq!(data.kind, Kind::Invalid);
        let reason = data.invalid_reason.as_deref().unwrap_or_default();
        assert!(reason.contains("entry"), "{reason}");
        let text = render_report(&data);
        assert!(text.contains("kind: invalid"), "{text}");
        assert_no_personal_paths(&text, &root);
        let _ = std::fs::remove_dir_all(&root);
    }
}
