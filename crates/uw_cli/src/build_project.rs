//! P3b: build a whole-table project with the kit and, when asked,
//! compare every output `.txt` with the Native baseline (`kit-meta/native.baseline.json`, sha256 per
//! file).
//!
//! `uw build-project --native-check`: the 27 modules are written from the atlas values themselves.
//! This proves the module writer (`uw_decomp::project::pymodule`) before a project folder feeds it.
//! `uw build-project <dir>`: the same modules from the project folder (`project::load`), installed
//! with `uw build`'s safety rules.
//! The kit folder is never written (staging copy, `uw_kitrun`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::Value as Json;
use uw_decomp::project::pymodule::module_text;
use uw_decomp::records::{self, Schema};

const OVERLAY_MARKER: &str = ".uw-overlay";
const USAGE: &str = "usage:
  uw build-project <dir> [--compare-native] [--no-install] [--verbose] [--json] [--save-break-ok]
      write the project folder's whole tables, build them with the kit and install the mod;
      --compare-native: say how many output files are byte-identical to Native;
      --verbose: print every translation line a strip_suffix/add_suffix rule changed;
      --save-break-ok: accept a breaking save-lock change (old saves may stop loading);
      --json: NDJSON events on stdout (same schema as `uw build --json`)
  uw build-project --native-check
      the same, but the modules come from the atlas values themselves (no project folder)";

/// The module files of a whole-table build: `module_<t>.py` text per atlas table, records in order.
pub fn modules(atlas: &uw_atlas::Atlas, records: &BTreeMap<String, Vec<Json>>) -> Vec<(String, String)> {
    atlas
        .tables
        .iter()
        .filter_map(|(name, table)| {
            let values = records.get(name)?;
            // The kit's own module comes along as `native_<module>.py`: its imports and helpers
            // (`find_troop`, `level_bits` …) stay visible to `process_*`; only the list is replaced.
            let text = format!("from native_{} import *
{}", table.module, module_text(&table.var, values));
            Some((format!("{}.py", table.module), text))
        })
        .collect()
}

/// The whole-table modules plus the project's own items (`events/*.uw`: `dialog`, `every`, `override`
/// …), checked and patched through the same uw_check path as `uw build`, against the project's atlas
/// and record schemas (T-123). A project without items, and one in Pascal, gets exactly [`modules`].
fn modules_with_items(
    atlas: &uw_atlas::Atlas,
    schemas: &[Schema],
    dir: &Path,
    name: &str,
    records: &BTreeMap<String, Vec<Json>>,
) -> Result<Vec<(String, String)>, String> {
    if uw_decomp::project::source::is_pascal(dir) {
        return Ok(modules(atlas, records));
    }
    let events = dir.join("events");
    let mut paths: Vec<PathBuf> = Vec::new();
    if events.is_dir() {
        let entries = std::fs::read_dir(&events).map_err(|e| format!("{}: {e}", events.display()))?;
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|ext| ext == "uw") {
                paths.push(path);
            }
        }
    }
    if paths.is_empty() {
        return Ok(modules(atlas, records));
    }
    paths.sort();
    // Items may call the project's `fn` words (`lib/`, `fns/`), so those come first.
    let mut sources = word_sources(dir)?;
    let entries: Vec<(PathBuf, bool)> = paths.into_iter().map(|path| (path, false)).collect();
    sources.extend(crate::build::parse_sources(&entries)?);
    let checked = match uw_check::check_with_schemas(atlas, &sources, name, schemas) {
        Ok(checked) => checked,
        Err(errors) => {
            crate::anlam::eprint_noted(errors.iter().map(|error| error.diag.render(&sources[error.file].file)));
            return Err(format!(
                "{} problem{} in {}; nothing was built",
                errors.len(),
                if errors.len() == 1 { "" } else { "s" },
                events.display()
            ));
        }
    };
    let mut by_module: BTreeMap<String, Vec<&uw_check::Patch>> = BTreeMap::new();
    for patch in &checked.patches {
        by_module.entry(patch.module.clone()).or_default().push(patch);
    }
    let mut modules = modules(atlas, records);
    for (module, patches) in &by_module {
        let file = format!("{module}.py");
        let section = uw_emit::section(module, patches, false);
        match modules.iter_mut().find(|(module_file, _)| module_file == &file) {
            Some((_, text)) => {
                text.push('\n');
                text.push_str(&section);
            }
            // A table the project does not have as records: a module of its own, like `uw build`.
            None => modules.push((file, format!("from native_{module} import *\n{section}"))),
        }
    }
    if !by_module.is_empty() {
        modules.push(("uw_runtime.py".into(), uw_emit::UW_RUNTIME.to_owned()));
    }
    Ok(modules)
}

/// A finished kit run and where the files it wrote are.
pub struct Built {
    pub report: uw_kitrun::Report,
    /// `<staging>/out`, the files the kit wrote (what `install` copies).
    pub out: PathBuf,
}

/// Writes `modules` (and the kit's own `native_<module>.py` next to them) into an overlay under
/// `<root>/target/uw-build/<name>` and runs the kit on it.
pub fn build(
    root: &Path,
    kit: &Path,
    python: &Path,
    name: &str,
    modules: &[(String, String)],
    kept: uw_kitrun::Kept,
) -> Result<Built, String> {
    let work = root.join("target").join("uw-build").join(name);
    let overlay = work.join("overlay");
    crate::build::reset_dir(&overlay, OVERLAY_MARKER)?;
    for (file, text) in modules {
        let path = overlay.join(file);
        std::fs::write(&path, text.as_bytes()).map_err(|e| format!("{}: {e}", path.display()))?;
        let native = kit.join(file);
        // `uw_runtime.py` is uw's own helper (T-123), not a kit module: it has no native copy.
        if native.is_file() {
            let copy = overlay.join(format!("native_{file}"));
            std::fs::copy(&native, &copy).map_err(|e| format!("{}: {e}", native.display()))?;
        }
    }
    let stage = uw_kitrun::StageOptions {
        kit: kit.to_path_buf(),
        staging: work.join("staging"),
        no_ids: false,
        overlay: Some(overlay),
        kept,
    };
    let report = uw_kitrun::build(&stage, python).map_err(|e| e.to_string())?;
    let out = work.join("staging").join("out");
    Ok(Built { report, out })
}

/// Set, a project in Pascal is built by the kit's own Python too, to compare the two.
const WITH_KIT: &str = "UW_WITH_KIT";

/// Writes the game's files from the records, without the kit and without Python, to the place [`build`] uses.
fn write_module(root: &Path, dir: &Path, name: &str, atlas: &uw_atlas::Atlas, records: &BTreeMap<String, Vec<Json>>) -> Result<Built, String> {
    use uw_decomp::txt::write;
    let start = std::time::Instant::now();
    let kept = crate::build::kept_order(dir);
    let bytes = |text: Option<String>| text.map(|text| uw_kitrun::to_latin1(&text));
    let kept = write::Kept::read(bytes(kept.variables).as_deref(), bytes(kept.quick_strings).as_deref());
    uw_atlas::pace::mark("the records are ready to be written");
    let written = write::module(atlas, records, &kept)?;
    uw_atlas::pace::mark("the game's files are made");
    let staging = root.join("target").join("uw-build").join(name).join("staging");
    crate::build::reset_dir(&staging, uw_kitrun::STAGING_MARKER)?;
    let out = staging.join("out");
    std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    for (file, bytes) in &written.files {
        std::fs::write(out.join(file), bytes).map_err(|e| format!("{}: {e}", out.join(file).display()))?;
    }
    for problem in &written.problems {
        eprintln!("warning: {problem}");
    }
    let report = uw_kitrun::Report {
        kit_hash: atlas.kit_hash.clone().unwrap_or_default(),
        no_ids: true,
        overlay: None,
        steps: Vec::new(),
        failed_steps: Vec::new(),
        outputs: uw_kitrun::outputs(&out).map_err(|e| e.to_string())?,
        total_seconds: start.elapsed().as_secs_f64(),
    };
    Ok(Built { report, out })
}

/// Copies the project's `assets/` tree into `<out>/assets`, preserving relative paths, and returns
/// how many files were copied (`None` when the project has no `assets/` folder: the build is then
/// exactly as before). Entries are visited in sorted order at every level, so the copy is
/// deterministic. An unreadable file fails the copy naming that file: `out` is build output that
/// the install step would ship, and a half-copied tree must never ship silently.
///
/// Symlinks follow the kit staging copy (`uw_kitrun`'s `copy_tree`, `crate::build::copy_tree`):
/// `file_type` does not follow links, so a link is never recursed into as a folder, and `fs::copy`
/// copies a linked file's content. A link to a folder (or a broken link) therefore fails loudly
/// through `fs::copy`, naming the link.
fn copy_project_assets(project: &Path, out: &Path) -> Result<Option<usize>, String> {
    let from = project.join("assets");
    if !from.is_dir() {
        return Ok(None);
    }
    let mut files = 0;
    copy_assets_tree(&from, &out.join("assets"), &mut files)?;
    Ok(Some(files))
}

/// [`copy_project_assets`]'s recursive walk: sorted entries, folders recursed, everything else
/// copied with `fs::copy` (byte-identical), counted in `files`.
fn copy_assets_tree(from: &Path, to: &Path, files: &mut usize) -> Result<(), String> {
    std::fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
    let mut entries: Vec<_> = std::fs::read_dir(from)
        .map_err(|e| format!("{}: {e}", from.display()))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("{}: {e}", from.display()))?;
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let path = entry.path();
        let target = to.join(entry.file_name());
        if entry.file_type().map_err(|e| format!("{}: {e}", path.display()))?.is_dir() {
            copy_assets_tree(&path, &target, files)?;
        } else {
            std::fs::copy(&path, &target).map_err(|e| format!("{}: {e}", path.display()))?;
            *files += 1;
        }
    }
    Ok(())
}

/// SAL-D06 (J6): the four folders a Warband module is read from, in print order.
const SAL_D06_OUTPUT_FOLDERS: [&str; 4] = ["Resource", "SceneObj", "Sounds", "Music"];

/// SAL-D06: what [`sal_d06_complete_output_folders`] copied, and how many files it left alone
/// because the destination already held the same bytes (hash-skip).
#[derive(Debug, Default, PartialEq, Eq)]
struct SalD06Report {
    copied: usize,
    skipped: usize,
}

/// SAL-D06 (J6): makes the output folder complete in the folders the game reads —
/// `Resource/`, `SceneObj/`, `Sounds/`, `Music/` at the module root (the project
/// `assets/` tree still ships as `assets/`, see [`copy_project_assets`]).
///
/// For each folder the winning source file per relative path is copied: the project's
/// `assets/<folder>` (the lowercase spelling, e.g. `assets/sounds`, counts too) beats
/// `native/<folder>` when `native` is given, so a project's own file is never overwritten
/// by Native's on a later run and a file Native already supplied at the same path is
/// written once, by the winner only. With `native` = `None` only the project's files
/// overlay (what the install path wants: `build::install` has just copied Native whole)
/// and the folders are still created, empty when nothing provides them.
///
/// A destination file with the same size and the same sha256 as the source is left
/// untouched (hash-skip: no copy, its mtime does not move); anything else is copied
/// byte-identical with `fs::copy`, and an unreadable source fails naming that file, so
/// a half-completed output never ships silently. Native is only read. Entries are
/// visited in sorted order at every level, so the copy is deterministic.
fn sal_d06_complete_output_folders(
    project: &Path,
    native: Option<&Path>,
    out: &Path,
) -> Result<SalD06Report, String> {
    let mut report = SalD06Report::default();
    for folder in SAL_D06_OUTPUT_FOLDERS {
        let dest = out.join(folder);
        std::fs::create_dir_all(&dest).map_err(|e| format!("{}: {e}", dest.display()))?;
        // Relative path -> winning source file, plus every source folder (empty ones included).
        let mut files: BTreeMap<PathBuf, PathBuf> = BTreeMap::new();
        let mut dirs: BTreeSet<PathBuf> = BTreeSet::new();
        if let Some(native) = native {
            let from = native.join(folder);
            if from.is_dir() {
                sal_d06_collect(&from, &from, &mut files, &mut dirs)?;
            }
        }
        if let Some(from) = sal_d06_project_folder(project, folder) {
            // Collected last so the project's file wins a shared relative path.
            sal_d06_collect(&from, &from, &mut files, &mut dirs)?;
        }
        for dir in &dirs {
            let path = dest.join(dir);
            std::fs::create_dir_all(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        }
        for (rel, source) in &files {
            let target = dest.join(rel);
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
            }
            if sal_d06_same_file(source, &target) {
                report.skipped += 1;
            } else {
                std::fs::copy(source, &target).map_err(|e| format!("{}: {e}", source.display()))?;
                report.copied += 1;
            }
        }
    }
    Ok(report)
}

/// SAL-D06: the project's own folder for one output folder — `assets/<Folder>`, or its
/// lowercase spelling (`assets/sounds`, `assets/music`).
fn sal_d06_project_folder(project: &Path, folder: &str) -> Option<PathBuf> {
    let assets = project.join("assets");
    for name in [folder, &folder.to_ascii_lowercase()] {
        let path = assets.join(name);
        if path.is_dir() {
            return Some(path);
        }
    }
    None
}

/// SAL-D06: collects one source folder into the winner map: sorted entries, folders
/// recorded (so empty ones are recreated) and recursed into, everything else entered
/// by its relative path — a later source overwrites an earlier one's entry. A symlink
/// is never recursed into as a folder (same rule as [`copy_assets_tree`]), so a link
/// to a folder or a broken link fails loudly at the copy, naming the link.
fn sal_d06_collect(
    from: &Path,
    base: &Path,
    files: &mut BTreeMap<PathBuf, PathBuf>,
    dirs: &mut BTreeSet<PathBuf>,
) -> Result<(), String> {
    let mut entries: Vec<_> = std::fs::read_dir(from)
        .map_err(|e| format!("{}: {e}", from.display()))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("{}: {e}", from.display()))?;
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let path = entry.path();
        let rel = path
            .strip_prefix(base)
            .map_err(|e| format!("{}: {e}", path.display()))?
            .to_path_buf();
        if entry.file_type().map_err(|e| format!("{}: {e}", path.display()))?.is_dir() {
            dirs.insert(rel);
            sal_d06_collect(&path, base, files, dirs)?;
        } else {
            files.insert(rel, path);
        }
    }
    Ok(())
}

/// SAL-D06: true when `dest` already holds `source`'s bytes — same size, and (for
/// equal sizes) the same sha256, so a same-size edit is still recopied. An unreadable
/// side is simply "not the same": the copy that follows then fails naming the file.
fn sal_d06_same_file(source: &Path, dest: &Path) -> bool {
    let (Ok(source_meta), Ok(dest_meta)) = (std::fs::metadata(source), std::fs::metadata(dest)) else {
        return false;
    };
    if !dest_meta.is_file() || source_meta.len() != dest_meta.len() {
        return false;
    }
    if let (Ok(source_path), Ok(dest_path)) = (std::fs::canonicalize(source), std::fs::canonicalize(dest)) {
        if source_path == dest_path {
            return true;
        }
    }
    match (uw_kitrun::sha256_file(source), uw_kitrun::sha256_file(dest)) {
        (Ok(want), Ok(got)) => want == got,
        _ => false,
    }
}

/// SAL-D06: reports one completion — a JSON event always, a human line only when
/// something was actually copied.
fn sal_d06_announce(report: &SalD06Report, json: bool) {
    if json {
        crate::build::json_event(serde_json::json!({
            "event": "output_folders", "copied": report.copied, "skipped": report.skipped,
        }));
    } else if report.copied > 0 {
        println!(
            "folders   {} file(s) copied into Resource/SceneObj/Sounds/Music ({} unchanged)",
            report.copied, report.skipped
        );
    }
}

/// The kit's failed steps, one block each (its last stderr lines).
pub fn failure_lines(report: &uw_kitrun::Report) -> Vec<String> {
    let mut lines = Vec::new();
    for step in report.steps.iter().filter(|s| s.exit != 0) {
        lines.push(format!("kit step {} failed:", step.step));
        lines.extend(step.stderr.lines().rev().take(8).collect::<Vec<_>>().into_iter().rev().map(|l| format!("    {l}")));
    }
    lines
}

/// Compares the kit's outputs with Native: the differing files' lines, how many outputs are
/// byte-identical and how many the baseline holds.
pub fn compare(root: &Path, report: &uw_kitrun::Report) -> Result<(Vec<String>, usize, usize), String> {
    let baseline_path = root.join("kit-meta").join("native.baseline.json");
    let baseline: Json = serde_json::from_str(
        &std::fs::read_to_string(&baseline_path).map_err(|e| format!("{}: {e}", baseline_path.display()))?,
    )
    .map_err(|e| format!("{}: {e}", baseline_path.display()))?;
    let want = baseline["outputs"].as_object().ok_or("baseline has no outputs")?;
    let mut same = 0;
    let mut lines = Vec::new();
    for (file, info) in want {
        match report.outputs.get(file) {
            Some(got) if Some(got.sha256.as_str()) == info["sha256"].as_str() => same += 1,
            Some(got) => lines.push(format!("differs  {file} ({} bytes, Native {})", got.bytes, info["bytes"])),
            None => lines.push(format!("missing  {file}")),
        }
    }
    for file in report.outputs.keys().filter(|f| !want.contains_key(*f)) {
        lines.push(format!("extra    {file}"));
    }
    Ok((lines, same, want.len()))
}

/// `outputs N/32 byte-identical to Native` (and the time the kit took).
pub fn outputs_line(same: usize, want: usize, seconds: f64) -> String {
    format!("outputs  {same}/{want} byte-identical to Native ({seconds:.0} s)")
}

/// Runs the kit on `modules` (overlay) and compares the outputs with the baseline. Returns the lines of
/// the report and whether every output is byte-identical.
pub fn build_and_compare(
    root: &Path,
    kit: &Path,
    python: &Path,
    name: &str,
    modules: &[(String, String)],
) -> Result<(Vec<String>, bool), String> {
    let built = build(root, kit, python, name, modules, uw_kitrun::Kept::default())?;
    let report = &built.report;
    let mut lines = failure_lines(report);
    let (mut differences, same, want) = compare(root, report)?;
    lines.append(&mut differences);
    let ok = report.failed_steps.is_empty() && same == want && report.outputs.len() == want;
    lines.insert(0, outputs_line(same, want, report.total_seconds));
    Ok((lines, ok))
}

/// What the command line asked for.
#[derive(Debug, PartialEq)]
pub struct Args {
    /// The project folder (`--native-check` has none).
    pub dir: Option<PathBuf>,
    /// Build the atlas values themselves, no project folder.
    pub native_check: bool,
    /// Compare every output with Native.
    pub compare_native: bool,
    /// Install the result as `<Warband>/Modules/<project folder name>`.
    pub install: bool,
    /// Print every translation line a suffix rule changed, not just the summary.
    pub verbose: bool,
    /// Optional explicit atlas path (`--atlas <path>`).
    pub atlas: Option<PathBuf>,
    /// `--json`: NDJSON events on stdout instead of human progress.
    pub json: bool,
    /// `--save-break-ok`: accept a breaking save-lock change (the SAL-E04 gate).
    pub save_break_ok: bool,
}

pub fn parse_args(args: &[String]) -> Result<Args, String> {
    let mut parsed = Args {
        dir: None,
        native_check: false,
        compare_native: false,
        install: true,
        verbose: false,
        atlas: None,
        json: false,
        save_break_ok: false,
    };
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--native-check" => parsed.native_check = true,
            "--compare-native" => parsed.compare_native = true,
            "--no-install" => parsed.install = false,
            "--verbose" => parsed.verbose = true,
            "--json" => parsed.json = true,
            "--save-break-ok" => parsed.save_break_ok = true,
            "--atlas" => match it.next() {
                Some(path) if !path.starts_with("--") => parsed.atlas = Some(PathBuf::from(path)),
                _ => return Err(format!("--atlas needs a path\n{USAGE}")),
            },
            other if other.starts_with('-') => return Err(format!("unknown argument `{other}`\n{USAGE}")),
            other if parsed.dir.is_none() => parsed.dir = Some(PathBuf::from(other)),
            other => return Err(format!("unexpected argument `{other}`\n{USAGE}")),
        }
    }
    if parsed.native_check && parsed.atlas.is_some() {
        return Err(format!("--native-check uses the kit's own atlas: it takes no --atlas\n{USAGE}"));
    }
    if parsed.native_check && parsed.dir.is_some() {
        return Err(format!("--native-check builds the atlas values themselves; no project folder is needed\n{USAGE}"));
    }
    if !parsed.native_check && parsed.dir.is_none() {
        return Err(format!("which project folder should I build?\n{USAGE}"));
    }
    Ok(parsed)
}

/// A build failure's exit code: in `--json` mode the `error` + `done` lines, else `error: ...` on stderr.
fn fail(json: bool, message: &str) -> ExitCode {
    if json {
        crate::build::json_finish(false, Some(message))
    } else {
        crate::fail(message)
    }
}

pub fn cmd(args: &[String]) -> ExitCode {
    // A parse failure still owes `--json` callers their closing lines.
    let json = args.iter().any(|a| a == "--json");
    let args = match parse_args(args) {
        Ok(args) => args,
        Err(message) => return fail(json, &message),
    };
    if args.json {
        crate::build::json_begin();
        crate::setup::progress_to_stderr();
        crate::build::json_event(serde_json::json!({
            "event": "start",
            "dir": args.dir.as_ref().map(|d| d.display().to_string()),
        }));
    }
    if args.native_check {
        return native_check(args.json);
    }
    let Some(dir) = args.dir.as_deref() else {
        return fail(args.json, &format!("which project folder should I build?\n{USAGE}"));
    };
    build_project(dir, &args)
}

/// `uw build-project --native-check`: the modules are the atlas values themselves.
fn native_check(json: bool) -> ExitCode {
    let root = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let model = match crate::load(None) {
        Ok(model) => model,
        Err(message) => return fail(json, &message),
    };
    let Some(kit) = crate::setup::find_existing_kit(&root, None) else {
        return fail(json, "Module System kit not found (run `uw setup`)");
    };
    let Some(python) = crate::setup::find_python27(None) else {
        return fail(json, "Python 2.7 not found");
    };
    let records: BTreeMap<String, Vec<Json>> = model
        .atlas
        .tables
        .iter()
        .map(|(name, table)| (name.clone(), table.entries.iter().map(|e| e.value.clone()).collect()))
        .collect();
    let modules = modules(&model.atlas, &records);
    if json {
        crate::build::json_event(serde_json::json!({"event": "checked", "modules": modules.len()}));
    } else {
        println!("modules  {} written from the atlas", modules.len());
    }
    match build_and_compare(&root, &kit, &python, "_native_check", &modules) {
        Ok((lines, ok)) => {
            if json {
                if ok {
                    crate::build::json_finish(true, None)
                } else {
                    fail(true, "the native-check build did not pass")
                }
            } else {
                for line in lines {
                    println!("{line}");
                }
                if ok { ExitCode::SUCCESS } else { ExitCode::FAILURE }
            }
        }
        Err(message) => fail(json, &message),
    }
}

/// The `fn` sources a project's record blocks may call: `lib/*.uw` (UW's own words) and the
/// project's `fns/*.uw` files, in that order so a project `fn` cannot replace a lib one (T-084).
fn word_sources(dir: &Path) -> Result<Vec<uw_check::Source>, String> {
    let mut entries: Vec<(PathBuf, bool)> =
        crate::build::lib_files(dir)?.into_iter().map(|path| (path, true)).collect();
    let words = dir.join("fns");
    if words.is_dir() {
        let mut paths: Vec<PathBuf> = std::fs::read_dir(&words)
            .map_err(|e| format!("{}: {e}", words.display()))?
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| path.extension().is_some_and(|ext| ext == "uw"))
            .collect();
        paths.sort();
        entries.extend(paths.into_iter().map(|path| (path, true)));
    }
    crate::build::parse_sources(&entries)
}

/// Translation keys whose Native text no longer applies because the project renamed the record,
/// with the record's new text: `id` for a changed `name`, `id_pl` for a changed `plural_name`.
fn renamed_keys(
    atlas: &uw_atlas::Atlas,
    schemas: &[Schema],
    records: &BTreeMap<String, Vec<Json>>,
) -> BTreeMap<String, String> {
    let mut keys = BTreeMap::new();
    for schema in schemas {
        let Some(table) = atlas.tables.get(&schema.table) else { continue };
        let Some(values) = records.get(&schema.table) else { continue };
        let name = schema.fields.iter().position(|field| field.name == "name");
        let plural = schema.fields.iter().position(|field| field.name == "plural_name");
        if name.is_none() && plural.is_none() {
            continue;
        }
        for (entry, value) in table.entries.iter().zip(values) {
            let Some(id) = &entry.id else { continue };
            if let Some(index) = name {
                if field(value, index) != field(&entry.value, index) {
                    keys.insert(id.clone(), text_of(value, index));
                }
            }
            if let Some(index) = plural {
                if field(value, index) != field(&entry.value, index) {
                    keys.insert(format!("{id}_pl"), text_of(value, index));
                }
            }
        }
    }
    keys
}

/// One field as text (`""` when it is not a string).
fn text_of(value: &Json, index: usize) -> String {
    field(value, index).and_then(Json::as_str).unwrap_or_default().to_owned()
}

/// A town/castle/village name: what the project calls it and what Native called it (T-094).
#[derive(Debug)]
struct TownName {
    current: String,
    native: String,
}

/// Every town/castle/village with its project name and its Native name: town-ness is the record's
/// own folder (`parties/towns/…`, `layout::path_for`), the name is the schema's `name` field.
fn town_names(
    atlas: &uw_atlas::Atlas,
    schemas: &[Schema],
    records: &BTreeMap<String, Vec<Json>>,
) -> BTreeMap<String, TownName> {
    let mut towns = BTreeMap::new();
    for schema in schemas.iter().filter(|schema| schema.table == "parties") {
        let Some(table) = atlas.tables.get(&schema.table) else { continue };
        let Some(values) = records.get(&schema.table) else { continue };
        let Some(index) = schema.fields.iter().position(|field| field.name == "name") else { continue };
        for (entry, value) in table.entries.iter().zip(values) {
            let Some(id) = &entry.id else { continue };
            let path = uw_decomp::project::layout::path_for(atlas, schema, entry);
            if !["parties/towns/", "parties/castles/", "parties/villages/"]
                .iter()
                .any(|folder| path.starts_with(folder))
            {
                continue;
            }
            let current = text_of(value, index);
            if current.is_empty() {
                continue;
            }
            towns.insert(id.clone(), TownName { current, native: text_of(&entry.value, index) });
        }
    }
    towns
}

/// A record field by schema index: a tuple is a JSON array, a `list=true` table is `{"list": …}`.
fn field(value: &Json, index: usize) -> Option<&Json> {
    match value {
        Json::Array(values) => values.get(index),
        Json::Object(map) => map.get("list")?.as_array()?.get(index),
        _ => None,
    }
}

/// The project's text for one record in one language (`name_<code> "…"`, T-113).
#[derive(Debug)]
struct NameText {
    /// The atlas table, so a line the copied csv does not hold yet goes to `<table>.csv`.
    table: String,
    text: String,
}

/// What installing a project's translations changes besides copying: the translation keys of
/// renamed records, the per-language town suffix from `uw.toml` (T-094), its suffix rules and the
/// project's per-language record names (T-113).
#[derive(Debug, Default)]
struct LanguageRules {
    /// Translation key (`p_town_6`, `trp_x_pl`) -> the record's new text.
    renamed: BTreeMap<String, String>,
    /// Town/castle/village id -> its project name and its Native name.
    towns: BTreeMap<String, TownName>,
    /// Language folder name (`tr`) -> the configured town suffix.
    suffixes: BTreeMap<String, String>,
    /// Language folder name (`tr`) -> record id -> the project's own text in that language.
    names: BTreeMap<String, BTreeMap<String, NameText>>,
    /// Language folder name (`tr`) -> its `[languages.tr]` strip/add suffix rules.
    edits: BTreeMap<String, uw_decomp::project::LanguageRule>,
    /// Print every changed translation line, not just the per-language summary.
    verbose: bool,
}

/// [`LanguageRules`] from the project: its renamed records, its towns, the `name_<code>` lines and
/// its `uw.toml` settings.
fn language_rules(
    atlas: &uw_atlas::Atlas,
    schemas: &[Schema],
    records: &BTreeMap<String, Vec<Json>>,
    names: &[uw_decomp::project::LanguageName],
    verbose: bool,
    project: &Path,
) -> Result<LanguageRules, String> {
    let config = uw_decomp::project::language_rules(project)?;
    let suffixes = config
        .iter()
        .filter_map(|(language, rule)| Some((language.clone(), rule.town_suffix.clone()?)))
        .collect();
    Ok(LanguageRules {
        renamed: renamed_keys(atlas, schemas, records),
        towns: town_names(atlas, schemas, records),
        suffixes,
        names: record_names(names),
        edits: config,
        verbose,
    })
}

/// The loaded `name_<code>` lines as language -> record id -> text.
fn record_names(names: &[uw_decomp::project::LanguageName]) -> BTreeMap<String, BTreeMap<String, NameText>> {
    let mut map: BTreeMap<String, BTreeMap<String, NameText>> = BTreeMap::new();
    for name in names {
        map.entry(name.language.clone()).or_default().insert(
            name.id.clone(),
            NameText { table: name.table.clone(), text: name.text.clone() },
        );
    }
    map
}

/// Replaces `<dest>/languages` with the project's own `languages/`, leaving out the lines of the
/// renamed records in `rules` and applying its suffix rules and per-record names. The project's files
/// are only read. Returns one warning per dropped line, then the per-language suffix summary. With no
/// project `languages/`, Native's own (`<Modules>/Native/languages`) is used, filtered the same way.
fn install_languages(project: &Path, dest: &Path, rules: &LanguageRules) -> Result<Vec<String>, String> {
    let to = dest.join("languages");
    // The project's own translations; a project made before it had them (or with none) uses Native's,
    // so the game never loses its language (an earlier bug turned the whole game English).
    let own = project.join("languages");
    let native = dest.parent().map(|modules| modules.join("Native").join("languages"));
    let from = if own.is_dir() {
        own
    } else if let Some(native) = native.filter(|path| path.is_dir()) {
        native
    } else {
        return Ok(Vec::new()); // nothing to install from: leave the installed copy as it is
    };
    // Build the filtered copy beside the installed one and swap it in only when complete: a
    // copy that dies halfway (disk full, a locked file) must leave the installed languages
    // standing, exactly like `build::install`.
    let staging = dest.join(format!(".languages.uw-staging-{}", std::process::id()));
    let backup = dest.join(format!(".languages.uw-backup-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&staging);
    let _ = std::fs::remove_dir_all(&backup);
    let mut warnings = Vec::new();
    let mut stats = SuffixStats::for_rules(rules);
    let prepared = copy_languages_filtered(&from, &staging, &from, rules, &mut warnings, &mut stats)
        .and_then(|()| write_missing_names(&staging, rules, &stats.applied));
    if let Err(message) = prepared {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(message);
    }
    let mut lines = warnings;
    lines.extend(stats.summary(rules.verbose));
    if to.exists() {
        std::fs::rename(&to, &backup).map_err(|e| {
            let _ = std::fs::remove_dir_all(&staging);
            format!("{}: {e}", to.display())
        })?;
    }
    if let Err(e) = std::fs::rename(&staging, &to) {
        if backup.exists() {
            let _ = std::fs::rename(&backup, &to); // put the installed languages back
        }
        return Err(format!("{}: {e}", to.display()));
    }
    let _ = std::fs::remove_dir_all(&backup);
    Ok(lines)
}

/// How many translation lines each `strip_suffix`/`add_suffix` rule changed, and which `name_<code>`
/// lines a copied csv already held (T-113).
#[derive(Debug, Default)]
struct SuffixStats {
    /// `(language, ending, added)` -> one detail line per changed translation.
    changes: BTreeMap<(String, String, bool), Vec<String>>,
    /// `(language, record id)`: the project's own name for that record was written.
    applied: std::collections::BTreeSet<(String, String)>,
}

impl SuffixStats {
    /// Every configured rule, so a rule that changed nothing still says so (`tr: 0 çeviriden …`).
    fn for_rules(rules: &LanguageRules) -> SuffixStats {
        let mut stats = SuffixStats::default();
        for (language, rule) in &rules.edits {
            for ending in &rule.strip_suffix {
                if !ending.is_empty() {
                    stats.changes.entry((language.clone(), ending.clone(), false)).or_default();
                }
            }
            for ending in &rule.add_suffix {
                if !ending.is_empty() {
                    stats.changes.entry((language.clone(), ending.clone(), true)).or_default();
                }
            }
        }
        stats
    }

    fn record(&mut self, language: &str, ending: &str, added: bool, detail: String) {
        self.changes.entry((language.to_owned(), ending.to_owned(), added)).or_default().push(detail);
    }

    /// One Turkish line per rule (`tr: 22 çeviriden ' Şehri' kaldırıldı`); with `verbose` each changed
    /// line follows its rule.
    fn summary(&self, verbose: bool) -> Vec<String> {
        let mut lines = Vec::new();
        for ((language, ending, added), details) in &self.changes {
            let count = details.len();
            lines.push(if *added {
                format!("{language}: {count} çeviriye '{ending}' eklendi")
            } else {
                format!("{language}: {count} çeviriden '{ending}' kaldırıldı")
            });
            if verbose {
                lines.extend(details.iter().cloned());
            }
        }
        lines
    }
}

/// Writes the project's `name_<code>` texts the copied csv files did not hold yet (T-113): a
/// `id|text` line in `languages/<code>/<table>.csv`, where the game looks the record's name up.
fn write_missing_names(
    to: &Path,
    rules: &LanguageRules,
    applied: &std::collections::BTreeSet<(String, String)>,
) -> Result<(), String> {
    for (language, names) in &rules.names {
        for (id, name) in names {
            if applied.contains(&(language.clone(), id.clone())) {
                continue;
            }
            let dir = to.join(language);
            std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            let path = dir.join(format!("{}.csv", name.table));
            let mut bytes = match std::fs::read(&path) {
                Ok(bytes) => bytes,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
                Err(e) => return Err(format!("{}: {e}", path.display())),
            };
            // Keep the file's own line-ending style: appending `\n` to a CRLF file made mixed
            // endings (and an unterminated last line stayed unterminated before the new row).
            let ending: &[u8] = if dominant_translation_ending(&bytes) == "\r\n" {
                b"\r\n"
            } else {
                b"\n"
            };
            if !bytes.is_empty() && !bytes.ends_with(b"\n") {
                bytes.extend_from_slice(ending);
            }
            bytes.extend_from_slice(format!("{id}|{}", name.text).as_bytes());
            bytes.extend_from_slice(ending);
            std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        }
    }
    Ok(())
}

/// Line ending a generated translation row should use: CRLF when the file already has more
/// CRLF endings than LF-only endings, LF when it has LF endings (including brand-new files,
/// keeping their historical `\n` shape).
fn dominant_translation_ending(bytes: &[u8]) -> &'static str {
    let mut crlf = 0usize;
    let mut lf = 0usize;
    for (i, &b) in bytes.iter().enumerate() {
        if b == b'\n' {
            if i > 0 && bytes[i - 1] == b'\r' {
                crlf += 1;
            } else {
                lf += 1;
            }
        }
    }
    if crlf > lf && crlf > 0 {
        "\r\n"
    } else {
        "\n"
    }
}

fn copy_languages_filtered(
    from: &Path,
    to: &Path,
    source_root: &Path,
    rules: &LanguageRules,
    warnings: &mut Vec<String>,
    stats: &mut SuffixStats,
) -> Result<(), String> {
    std::fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
    for entry in std::fs::read_dir(from).map_err(|e| format!("{}: {e}", from.display()))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        let target = to.join(entry.file_name());
        if entry.file_type().map_err(|e| e.to_string())?.is_dir() {
            copy_languages_filtered(&path, &target, source_root, rules, warnings, stats)?;
        } else if path.extension().is_some_and(|ext| ext == "csv") {
            let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            let relative = path.strip_prefix(source_root).unwrap_or(&path);
            let file = format!("languages/{}", relative.to_string_lossy().replace('\\', "/"));
            // The language is the first folder under `languages/` (`languages/tr/parties.csv`).
            let language = relative.components().next().and_then(|part| part.as_os_str().to_str());
            let kept = filter_translation_lines(&bytes, rules, language, &file, warnings, stats);
            std::fs::write(&target, kept).map_err(|e| format!("{}: {e}", target.display()))?;
        } else {
            std::fs::copy(&path, &target).map_err(|e| format!("{}: {e}", path.display()))?;
        }
    }
    Ok(())
}

/// Keeps every line except the `id|text` lines of a renamed record whose text does not say the new
/// name yet; a line that already does is kept (T-094). Untouched lines stay byte-identical (BOM,
/// CRLF and a last line without a newline included). A town line gets the language's `town_suffix`;
/// then the language's `strip_suffix`/`add_suffix` rules, and last the record's own `name_<code>`,
/// which wins over whatever the old translation said (T-113).
fn filter_translation_lines(
    bytes: &[u8],
    rules: &LanguageRules,
    language: Option<&str>,
    file: &str,
    warnings: &mut Vec<String>,
    stats: &mut SuffixStats,
) -> Vec<u8> {
    let suffix = language.and_then(|language| rules.suffixes.get(language));
    let edit = language.and_then(|language| rules.edits.get(language));
    let names = language.and_then(|language| rules.names.get(language));
    let mut kept = Vec::with_capacity(bytes.len());
    for line in bytes.split_inclusive(|&byte| byte == b'\n') {
        if let Some(key) = translation_key(line).and_then(|key| std::str::from_utf8(key).ok()) {
            if let Some(name) = rules.renamed.get(key) {
                let says_new_name = !name.is_empty()
                    && translation_text(line).is_some_and(|text| crate::rename::contains_word(text, name));
                if !says_new_name {
                    warnings.push(format!("translation dropped: {key} ({file}): renamed in the project"));
                    continue;
                }
            }
            let after_suffix = match (suffix, rules.towns.get(key)) {
                (Some(suffix), Some(town)) => with_town_suffix(line, town, suffix),
                _ => line.to_vec(),
            };
            kept.extend_from_slice(&edited_line(&after_suffix, key, file, language, edit, names, stats));
            continue;
        }
        kept.extend_from_slice(line);
    }
    kept
}

/// One `id|text` line after the language's suffix rules and the record's own `name_<code>`: the new
/// bytes, or the line as it came when neither changed it.
fn edited_line(
    line: &[u8],
    key: &str,
    file: &str,
    language: Option<&str>,
    edit: Option<&uw_decomp::project::LanguageRule>,
    names: Option<&BTreeMap<String, NameText>>,
    stats: &mut SuffixStats,
) -> Vec<u8> {
    let Some((head, body, ending)) = translation_parts(line) else { return line.to_vec() };
    let text = std::str::from_utf8(body).ok();
    let mut new_text = text.map(str::to_owned);
    if let (Some(edit), Some(text)) = (edit, text) {
        let (edited, changes) = with_suffix_rules(text, edit);
        if let Some(language) = language {
            for (ending, added) in changes {
                stats.record(
                    language,
                    &ending,
                    added,
                    format!("  {key} ({file}): \"{text}\" → \"{edited}\""),
                );
            }
        }
        new_text = Some(edited);
    }
    if let Some(name) = names.and_then(|names| names.get(key)) {
        if let Some(language) = language {
            stats.applied.insert((language.to_owned(), key.to_owned()));
        }
        new_text = Some(name.text.clone());
    }
    match new_text {
        Some(new_text) if Some(new_text.as_str()) != text => {
            let mut out = head.to_vec();
            out.extend_from_slice(new_text.as_bytes());
            out.extend_from_slice(ending);
            out
        }
        _ => line.to_vec(),
    }
}

/// One translation text with the language's `strip_suffix` endings removed, then its `add_suffix`
/// endings added (T-113). Returns the new text and what changed, so the build can count it.
fn with_suffix_rules(text: &str, edit: &uw_decomp::project::LanguageRule) -> (String, Vec<(String, bool)>) {
    let mut out = text.to_owned();
    let mut changes = Vec::new();
    for ending in &edit.strip_suffix {
        if !ending.is_empty() && out.ends_with(ending.as_str()) {
            out.truncate(out.len() - ending.len());
            changes.push((ending.clone(), false));
        }
    }
    for ending in &edit.add_suffix {
        if !ending.is_empty() {
            out.push_str(ending);
            changes.push((ending.clone(), true));
        }
    }
    (out, changes)
}

/// The `id|` head, the text and the line ending of an `id|text` line; the BOM stays in the head. The
/// text half is `None` in [`translation_text`] terms when it is not UTF-8; here it is given raw.
fn translation_parts(line: &[u8]) -> Option<(&[u8], &[u8], &[u8])> {
    let body = line.strip_prefix(&b"\xef\xbb\xbf"[..]).unwrap_or(line);
    let end = body.iter().position(|&byte| byte == b'|')?;
    let bar = line.len() - body.len() + end;
    let text = &line[bar + 1..];
    let end = text.iter().rposition(|&byte| byte != b'\r' && byte != b'\n').map_or(0, |i| i + 1);
    Some((&line[..=bar], &text[..end], &text[end..]))
}

/// One `id|text` line with the town's Native suffix replaced by `suffix` (T-094): the text reads
/// `<name><suffix>`, the name being the project's or Native's, and the new text is the project's
/// name + `suffix`. A text that starts with neither name (a fully localized one) stays as it is.
fn with_town_suffix(line: &[u8], town: &TownName, suffix: &str) -> Vec<u8> {
    let Some(bar) = line.iter().position(|&byte| byte == b'|') else { return line.to_vec() };
    let Some(text) = std::str::from_utf8(&line[bar + 1..]).ok() else { return line.to_vec() };
    if !starts_with_word(text, &town.current) && !starts_with_word(text, &town.native) {
        return line.to_vec();
    }
    let ending = &text[text.trim_end_matches(['\r', '\n']).len()..];
    let mut out = line[..=bar].to_vec();
    out.extend_from_slice(town.current.as_bytes());
    out.extend_from_slice(suffix.as_bytes());
    out.extend_from_slice(ending.as_bytes());
    out
}

/// True when `text` starts with `word` as a whole word (`Praven Şehri` for `Praven`).
fn starts_with_word(text: &str, word: &str) -> bool {
    !word.is_empty()
        && text.starts_with(word)
        && text[word.len()..].chars().next().is_none_or(|c| !crate::rename::is_word_char(c))
}

fn translation_key(line: &[u8]) -> Option<&[u8]> {
    let line = line.strip_prefix(&b"\xef\xbb\xbf"[..]).unwrap_or(line);
    let end = line.iter().position(|&byte| byte == b'|')?;
    Some(&line[..end])
}

/// The text half of an `id|text` line.
fn translation_text(line: &[u8]) -> Option<&str> {
    let line = line.strip_prefix(&b"\xef\xbb\xbf"[..]).unwrap_or(line);
    let end = line.iter().position(|&byte| byte == b'|')?;
    std::str::from_utf8(&line[end + 1..]).ok()
}

/// The project's atlas (with its game names) and record schemas, without the kit.
pub fn project_atlas(dir: &Path, atlas: Option<PathBuf>) -> Result<(uw_atlas::Atlas, Vec<Schema>), String> {
    let (mut atlas, schemas) = crate::new::atlas_and_schemas(dir, atlas)?;
    crate::new::install_names(&mut atlas, dir)?;
    Ok((atlas, schemas))
}

/// The atlas' `kit_hash` against the kit's own hash, for `uw build-project --atlas <path>`: an atlas of
/// another Module System kit carries other record values and operation codes, so building against it would
/// write the wrong tables without a word. `Ok(None)` is a clean match; `Err` is a mismatch that must stop the
/// build; `Ok(Some(why))` is a check that could not run, with the reason (an atlas without a `kit_hash`, or a
/// `kit_hash` that is not a hash at all), so the build goes on as before.
pub fn check_atlas_kit(atlas: &uw_atlas::Atlas, atlas_path: &Path, kit: &Path) -> Result<Option<String>, String> {
    let Some(expected) = atlas.kit_hash.as_deref() else {
        return Ok(Some(format!(
            "{} has no kit_hash: which kit it came from is not known",
            atlas_path.display()
        )));
    };
    // A kit hash is the hex of a sha256 (uw_kitrun::kit_hash). Anything else cannot be compared, and calling
    // it "another kit" would be a guess: `uw setup` used to write its staging path here, so name the real
    // problem and the way out instead.
    let is_hash = expected.len() == 64 && expected.bytes().all(|b| b.is_ascii_hexdigit());
    if !is_hash {
        return Ok(Some(format!(
            "{}: its kit_hash is '{expected}', which is not a kit hash: make the atlas again (`uw setup --force`)",
            atlas_path.display()
        )));
    }
    let found = uw_kitrun::kit_hash(kit).map_err(|e| format!("{}: {e}", kit.display()))?;
    if found == expected {
        return Ok(None);
    }
    Err(format!(
        "{}: this atlas was made from another Module System kit (atlas {expected}, the kit at {} is {found}). \
         An atlas of another kit has other record values and operation codes, so the build would write the \
         wrong tables: make the atlas from this kit (`uw setup --force`), or build with the kit it came from",
        atlas_path.display(),
        kit.display()
    ))
}

/// Why a project's records did not load: the word sources failed (one message), or the records had
/// problems (one line each).
pub enum LoadFailure {
    Words(String),
    Records(Vec<String>),
}

/// Loads the project folder's records (parse + check through its lib/fns words), without the kit.
pub fn load_records(
    dir: &Path,
    atlas: &uw_atlas::Atlas,
    schemas: &[Schema],
) -> Result<BTreeMap<String, Vec<Json>>, LoadFailure> {
    load_records_with_owners(dir, atlas, schemas).map(|(records, _owners)| records)
}

/// [`load_records`], plus the project's `owner` lines as full `party -> faction` references.
pub fn load_records_with_owners(
    dir: &Path,
    atlas: &uw_atlas::Atlas,
    schemas: &[Schema],
) -> Result<(BTreeMap<String, Vec<Json>>, BTreeMap<String, String>), LoadFailure> {
    load_records_with_owners_and_names(dir, atlas, schemas).map(|(records, owners, _names)| (records, owners))
}

/// [`load_records_with_owners`], plus the project's `name_<code> "…"` lines (T-113).
pub fn load_records_with_owners_and_names(
    dir: &Path,
    atlas: &uw_atlas::Atlas,
    schemas: &[Schema],
) -> Result<
    (BTreeMap<String, Vec<Json>>, BTreeMap<String, String>, Vec<uw_decomp::project::LanguageName>),
    LoadFailure,
> {
    load_records_with_owners_names_and_lords(dir, atlas, schemas)
        .map(|(records, owners, names, ..)| (records, owners, names))
}

/// [`load_records_with_owners_and_names`], plus the project's `lord` lines (T-116) and the scenes that have
/// another one's layout.
pub fn load_records_with_owners_names_and_lords(
    dir: &Path,
    atlas: &uw_atlas::Atlas,
    schemas: &[Schema],
) -> Result<ReadRecords, LoadFailure> {
    let before = uw_decomp::project::is_second_text(dir).then(|| crate::kept::Before::of(dir, atlas, schemas)).flatten();
    uw_atlas::pace::mark("what the project is made of is known");
    if let Some(found) = before.as_ref().and_then(|before| before.last(dir, atlas)) {
        found.notes.iter().for_each(|note| eprintln!("  {note}"));
        crate::extras::remember(Some((dir.to_owned(), found.extras)));
        uw_atlas::pace::mark("the records are as they were");
        return Ok(found.read);
    }
    crate::extras::remember(None);
    let read = read_records(dir, atlas, schemas, before.as_ref()).map(|(read, notes)| {
        // said every time: a file deleted by mistake must not go unnoticed
        notes.iter().for_each(|note| eprintln!("  {note}"));
        if let Some((before, extras)) = before.zip(crate::extras::checked(dir).ok()) {
            before.keep(dir, atlas, &read, extras, notes);
            uw_atlas::pace::mark("the records are kept");
        }
        read
    });
    read.map_err(|failure| match failure {
        LoadFailure::Records(errors) if uw_decomp::project::source::is_pascal(dir) => {
            let mut files = Vec::new();
            let _ = crate::readable::uw_files(dir, &mut files);
            let sources = uw_decomp::project::source::Sources::open(dir, &files, Some(atlas));
            let errors = errors.into_iter().map(|error| sources.extended.said(error)).collect();
            LoadFailure::Records(crate::mistakes::all(dir, atlas, schemas, errors))
        }
        other => other,
    })
}

use uw_decomp::project::sal_b17_mixed::MixedReport;

pub type ReadRecords =
    (BTreeMap<String, Vec<Json>>, BTreeMap<String, String>, Vec<uw_decomp::project::LanguageName>, Vec<uw_decomp::project::LordLine>, uw_decomp::project::sal_b17_mixed::MixedReport);

/// The records, and what is to be said of them each time.
fn read_records(dir: &Path, atlas: &uw_atlas::Atlas, schemas: &[Schema], before: Option<&crate::kept::Before>) -> Result<(ReadRecords, Vec<String>), LoadFailure> {
    if uw_decomp::project::is_second_text(dir) {
        let mut reader = crate::readable::Project::open(dir, atlas, schemas).map_err(LoadFailure::Records)?;
        reader.keep_in(before.map(|before| before.game(dir)));
        let load = || uw_decomp::project::sal_b17_mixed::load_mixed_warning(atlas, schemas, dir, &mut |schema, text| reader.record(schema, text), &mut || reader.take_warnings());
        let mut loaded = load();
        uw_atlas::pace::mark("the records are read");
        // ends: each time a block has fewer registers to choose from
        while loaded.is_ok() && reader.texts_clash() {
            loaded = load();
        }
        uw_atlas::pace::mark("no two texts meet");
        return loaded
            .map(|mut loaded| {
                loaded.report.fields = reader.fields().to_vec();
                loaded.report.vars = reader.vars();
                if let Ok(extras) = crate::extras::checked(dir) {
                    loaded.report.warnings.extend(crate::bring::problems(dir, &extras, atlas).1.into_iter().map(|warning| reader.placed(warning)));
                }
                crate::bring::mark_music(dir, &mut loaded.records);
                let mut pieces = Vec::new();
                let _ = crate::readable::uw_files(&dir.join("pieces"), &mut pieces);
                let added: String = pieces.iter().filter_map(|file| std::fs::read_to_string(file).ok()).collect();
                let notes = loaded.removed.iter().map(|gone| gone.note().to_string()).chain(uw_decomp::project::unwatched(atlas, &loaded.records)).chain(uw_decomp::project::unopened(atlas, &loaded.records)).chain(uw_decomp::project::uncalled(atlas, &loaded.records, &added)).collect();
                ((loaded.records, loaded.owners, loaded.names, loaded.lords, loaded.report), notes)
            })
            .map_err(LoadFailure::Records);
    }
    let words = word_sources(dir).map_err(LoadFailure::Words)?;
    let mut compile =
        |text: &str| crate::roundtrip::compile_with(atlas, text, &words).map(|ops| records::ops_to_json(&ops));
    let mut parse = |schema: &Schema, text: &str| records::parse_with_blocks(atlas, schema, text, &mut compile);
    // Mixed mode (SAL-B17): `base = "native"` in `uw.toml` fills undumped locked records from
    // the atlas at their locked places; every other mode delegates to the full load unchanged.
    uw_decomp::project::sal_b17_mixed::load_mixed(atlas, schemas, dir, &mut parse)
        .map(|loaded| ((loaded.records, loaded.owners, loaded.names, loaded.lords, loaded.report), Vec::new()))
        .map_err(LoadFailure::Records)
}

/// `uw build-project <dir>`: the same build, from the project folder.
fn build_project(dir: &Path, args: &Args) -> ExitCode {
    // One build per project at a time (interleaved lock writes would corrupt the baseline the
    // SAL-E04 gate compares against), and the save-lock snapshot before this build writes any.
    let _project_lock = match crate::rename::ProjectLock::hold(dir) {
        Ok(lock) => lock,
        Err(message) => return fail(args.json, &message),
    };
    let mut sal_e04_before = crate::build::sal_e04_snapshot(dir);
    let root = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let (atlas, schemas) = match project_atlas(dir, args.atlas.clone()) {
        Ok(found) => found,
        Err(message) => return fail(args.json, &message),
    };
    // An atlas handed in with `--atlas` must be of the kit this build runs: another kit's atlas carries other
    // record values and operation codes, so using it would write the wrong tables without a word. Check it
    // here, before the records load, so a wrong atlas is named as such rather than as a flood of record
    // problems; when this machine has no kit yet (`ensure_kit` downloads one on first use), check below.
    // A project in Pascal is written without a kit, so there is nothing to disagree with.
    let own = uw_decomp::project::source::is_pascal(dir) && std::env::var_os(WITH_KIT).is_none();
    let existing_kit = (!own).then(|| crate::setup::find_existing_kit(dir, None)).flatten();
    if let (Some(given), Some(kit)) = (args.atlas.as_deref(), existing_kit.as_deref()) {
        match check_atlas_kit(&atlas, given, kit) {
            Ok(None) => {}
            Ok(Some(skipped)) => {
                if args.verbose && !args.json {
                    println!("atlas     {skipped}");
                }
            }
            Err(message) => return fail(args.json, &message),
        }
    }
    let (mut records, owners, names, lords, MixedReport { copies, fields, warnings, places, .. }) = match load_records_with_owners_names_and_lords(dir, &atlas, &schemas) {
        Ok(records) => records,
        Err(LoadFailure::Words(message)) => return fail(args.json, &message),
        Err(LoadFailure::Records(errors)) => {
            for line in &crate::mistakes::shown(&errors) {
                eprintln!("  {line}");
            }
            return fail(args.json, &format!(
                "{} problem{} in {}; nothing was built",
                errors.len(),
                if errors.len() == 1 { "" } else { "s" },
                dir.display()
            ));
        }
    };
    crate::check::say_warnings(dir, &warnings, args.json);
    let order = crate::build::order_lock(&|table| {
        let values = records.get(table).map(Vec::as_slice).unwrap_or(&[]);
        values.iter().filter_map(|value| Some(uw_decomp::items(value)?.first()?.as_str()?.to_owned())).collect()
    });
    // built before `order.lock` was kept: its records stood in Native's order
    let known = |name: &str| sal_e04_before.iter().any(|(lock, _)| lock == name);
    if known("variables.lock") && !known(crate::build::ORDER_LOCK) {
        let native = |table: &str| atlas.tables.get(table).map(|table| table.entries.iter().filter_map(|entry| entry.name.clone()).collect()).unwrap_or_default();
        sal_e04_before.push((crate::build::ORDER_LOCK.to_owned(), crate::build::order_lock(&native)));
    }
    let changes = match uw_decomp::project::apply_owners(&atlas, &mut records, &owners) {
        Ok(changes) => changes,
        Err(errors) => {
            for line in &errors {
                eprintln!("  {line}");
            }
            return fail(args.json, &format!(
                "{} problems with owners in {}; nothing was built",
                errors.len(),
                dir.display()
            ));
        }
    };
    let notices = match uw_decomp::project::apply_lords(&atlas, &mut records, &owners, &lords) {
        Ok(notices) => notices,
        Err(errors) => {
            for line in &errors {
                eprintln!("  {line}");
            }
            return fail(args.json, &format!(
                "{} problems with lords in {}; nothing was built",
                errors.len(),
                dir.display()
            ));
        }
    };
    for notice in &notices {
        eprintln!("{notice}");
    }
    if !changes.is_empty() {
        let towns = town_names(&atlas, &schemas, &records);
        for change in &changes {
            let name = towns.get(&change.party).map(|town| town.current.as_str()).unwrap_or(&change.party);
            let from = atlas.game_name(&change.from).unwrap_or(&change.from);
            let to = atlas.game_name(&change.to).unwrap_or(&change.to);
            eprintln!("{name}: sahibi {from} → {to} (game_start)");
            for line in crate::effects::lines(change) {
                eprintln!("{line}");
            }
        }
    }
    // The mod name is the project folder's name, checked like `uw build` checks it.
    let Some(name) = dir.file_name().map(|n| n.to_string_lossy().into_owned()) else {
        return fail(args.json, &format!("{} has no folder name to use as the mod name", dir.display()));
    };
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return fail(args.json, &format!("mod name '{name}' may only use letters, digits and _"));
    }
    let built = if own {
        if args.json {
            crate::build::json_event(serde_json::json!({"event": "checked", "modules": records.len()}));
        }
        match write_module(&root, dir, &name, &atlas, &records) {
            Ok(built) => built,
            Err(message) => return fail(args.json, &message),
        }
    } else {
    let modules = match modules_with_items(&atlas, &schemas, dir, &name, &records) {
        Ok(modules) => modules,
        Err(message) => return fail(args.json, &message),
    };
    if args.json {
        crate::build::json_event(serde_json::json!({"event": "checked", "modules": modules.len()}));
    } else {
        println!("modules  {} written from {}", modules.len(), dir.display());
    }
    let kit = match crate::setup::ensure_kit(dir, None, false) {
        Ok(kit) => kit,
        Err(message) => return fail(args.json, &message),
    };
    // The check the earlier block skipped because this machine had no kit yet: now the kit exists, and it is
    // the one the build will run. (Both blocks cannot fire: the first only runs with a kit already found.)
    if let Some(given) = args.atlas.as_deref().filter(|_| existing_kit.is_none()) {
        match check_atlas_kit(&atlas, given, &kit) {
            Ok(None) => {}
            Ok(Some(skipped)) => {
                if args.verbose && !args.json {
                    println!("atlas     {skipped}");
                }
            }
            Err(message) => return fail(args.json, &message),
        }
    }
    let Some(python) = crate::setup::find_python27(None) else {
        return fail(args.json, "Python 2.7 not found");
    };
    match build(&root, &kit, &python, &name, &modules, crate::build::kept_order(dir)) {
        Ok(built) => built,
        Err(message) => return fail(args.json, &message),
    }
    };
    for line in failure_lines(&built.report) {
        eprintln!("{line}");
    }
    for problem in built.report.steps.iter().flat_map(|s| &s.problems) {
        eprintln!("{}", crate::anlam::with_trap_notes(format!("kit warning: {problem}")));
    }
    if args.json {
        crate::build::json_event(
            serde_json::json!({"event": "built", "files": built.report.outputs.len(), "seconds": built.report.total_seconds}),
        );
    } else {
        println!("built     {} files in {:.1} s", built.report.outputs.len(), built.report.total_seconds);
    }
    let mut ok = built.report.failed_steps.is_empty();
    if args.compare_native {
        match compare(&root, &built.report) {
            Ok((lines, same, want)) => {
                if args.json {
                    crate::build::json_event(serde_json::json!({"event": "compared", "same": same, "want": want}));
                } else {
                    println!("{}", outputs_line(same, want, built.report.total_seconds));
                    for line in lines {
                        println!("{line}");
                    }
                }
                ok = ok && same == want && built.report.outputs.len() == want;
            }
            Err(message) => return fail(args.json, &message),
        }
    }
    if !ok {
        return fail(args.json, "the build did not pass (see above); nothing was installed");
    }
    // The project's own assets (.brf/.dds …) ship with the build: copy them into the staging
    // output after the kit build succeeded and before anything is installed, so a copy failure
    // stops the build here instead of shipping a half-copied mod.
    let assets_step = (|| -> Result<Option<(usize, crate::assets::SalD01GrowOutcome)>, String> {
        // a Pascal project's files are brought by `extras` under names the game takes
        if !dir.join("assets").is_dir() || uw_decomp::project::source::is_pascal(dir) {
            return Ok(None);
        }
        // SAL-D01: the asset identities lock (`assets.lock`) grows before anything is copied,
        // so a bad or colliding asset name stops the build with the lock byte-identical.
        let report = crate::assets::scan_assets(dir);
        let mut lock = crate::assets::sal_d01_load_lock(dir)?;
        let outcome = crate::assets::sal_d01_grow_lock(&mut lock, &report)?;
        let files = copy_project_assets(dir, &built.out)?.unwrap_or(0);
        crate::assets::sal_d01_store_lock(dir, &lock)?;
        Ok(Some((files, outcome)))
    })();
    match assets_step {
        Ok(Some((files, outcome))) => {
            if args.json {
                crate::build::json_event(serde_json::json!({
                    "event": "assets", "files": files,
                    "changed": outcome.changes.len(), "warnings": outcome.warnings,
                }));
            } else {
                println!("assets    {files} file(s) copied");
                if !outcome.changes.is_empty() {
                    println!("wrote     assets.lock (commit it: asset numbers are saved-game identity)");
                }
                for warning in &outcome.warnings {
                    eprintln!("warning: {warning}");
                }
            }
        }
        Ok(None) => {}
        Err(message) => return fail(args.json, &message),
    }
    let native_module = crate::base::module(dir);
    match crate::extras::ship(dir, &built.out, native_module.as_deref()).and_then(|mut lines| {
        lines.extend(crate::extras::scenes(&copies, dir, &built.out, native_module.as_deref())?);
        Ok(lines)
    }) {
        Ok(lines) if !args.json => lines.iter().for_each(|line| println!("{line}")),
        Ok(_) => {}
        Err(message) => return fail(args.json, &message),
    }
    uw_atlas::pace::mark("the extras are shipped");
    if let Err(message) = crate::build::save_kept_order(dir, &built.out, args.json) {
        return fail(args.json, &message);
    }
    if let Err(message) = crate::fields::save(dir, &built.out, &name, &fields, args.json) {
        return fail(args.json, &message);
    }
    // SAL-E04: the same record-effect report and gate as the other build paths (a refusal
    // restores the save locks to the snapshot taken at this build's entry).
    let order_path = dir.join(crate::build::ORDER_LOCK);
    if let Err(e) = std::fs::write(&order_path, order) {
        return fail(args.json, &format!("{}: {e}", order_path.display()));
    }
    let said = |table: &str, name: &str| places.iter().find(|place| place.table == table && place.id == name).map(|place| place.said.clone());
    if let Err(message) = crate::build::sal_e04_report_placed(dir, &sal_e04_before, args.save_break_ok, args.json, &said) {
        return fail(args.json, &message);
    }
    uw_atlas::pace::mark("the locks are written");
    if !args.install {
        // SAL-D06: a `--no-install` output is completed from Native (read-only) so it is a
        // whole module folder, project files winning over Native's. With no Warband
        // install found there is nothing to complete from: the four folders are still
        // created and the build succeeds as before.
        // The whole of Native, or of a big mod, is a gigabyte: a Pascal project's output is what it makes itself.
        let native = if own { None } else { crate::base::module(dir) };
        match sal_d06_complete_output_folders(dir, native.as_deref(), &built.out) {
            Ok(report) => sal_d06_announce(&report, args.json),
            Err(message) => return fail(args.json, &message),
        }
        if args.json {
            crate::build::json_event(
                serde_json::json!({"event": "output", "dir": built.out.display().to_string(), "installed": false}),
            );
            return crate::build::json_finish(true, None);
        }
        println!("done      output in {} (not installed: --no-install)", built.out.display());
        return ExitCode::SUCCESS;
    }
    let Some(modules_dir) = crate::build::find_modules() else {
        return fail(args.json, "Warband's Modules folder not found; pass --no-install");
    };
    match crate::build::install_on(crate::base::module(dir).as_deref(), &built.out, &modules_dir, &name) {
        Ok(dest) => {
            for other in crate::base::others(dir) {
                match crate::base::bring(&other, &modules_dir.join("Native"), &dest) {
                    Ok(files) if !args.json => println!("{:<9} {files} file(s) from {}", "folders", other.display()),
                    Ok(_) => {}
                    Err(message) => return fail(args.json, &message),
                }
            }
            // SAL-D06: `install` has just copied Native whole, so the installed folder
            // already holds its four folders; completion here only overlays the project's
            // own files (hash-skipped when the installed copy already matches) and creates
            // any of the four folders Native itself did not have.
            match sal_d06_complete_output_folders(dir, None, &dest) {
                Ok(report) => sal_d06_announce(&report, args.json),
                Err(message) => return fail(args.json, &message),
            }
            let rules = match language_rules(&atlas, &schemas, &records, &names, args.verbose, dir) {
                Ok(rules) => rules,
                Err(message) => return fail(args.json, &message),
            };
            match install_languages(dir, &dest, &rules) {
                Ok(lines) => {
                    if !args.json {
                        for line in lines {
                            println!("{line}");
                        }
                    }
                }
                Err(message) => return fail(args.json, &message),
            }
            if args.json {
                crate::build::json_event(serde_json::json!({"event": "installed", "dest": dest.display().to_string()}));
                crate::build::json_finish(true, None)
            } else {
                println!("installed {}", dest.display());
                println!("done      pick '{}' in the Warband launcher", name);
                ExitCode::SUCCESS
            }
        }
        Err(message) => fail(args.json, &message),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two tables; the module texts and the mod name come from these.
    const TINY_ATLAS: &str = r#"{
      "schema": 1, "kit_hash": "t057", "ops": [], "hooks": [], "ranges": [],
      "tables": {
        "factions": {"module":"module_factions","var":"factions","id_file":"ID_factions","id_prefix":"fac_",
          "entries": [
            {"index":0,"name":"no_faction","id":"fac_no_faction","dup":null,"line":1,
              "value":["no_faction","No Faction",0,10,[],[]]}
          ]},
        "items": {"module":"module_items","var":"items","id_file":"ID_items","id_prefix":"itm_",
          "entries": [
            {"index":0,"name":"sword","id":"itm_sword","dup":null,"line":2,
              "value":["sword","Sword",0,0,0]}
          ]}
      }
    }"#;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    /// The atlas' own values per table, like `--native-check` builds them.
    fn atlas_records(atlas: &uw_atlas::Atlas) -> BTreeMap<String, Vec<Json>> {
        atlas
            .tables
            .iter()
            .map(|(name, table)| (name.clone(), table.entries.iter().map(|e| e.value.clone()).collect()))
            .collect()
    }

    #[test]
    fn arguments_take_a_folder_and_the_flags() {
        let parsed = parse_args(&args(&["modum"])).unwrap();
        assert_eq!(parsed.dir, Some(PathBuf::from("modum")));
        assert!(parsed.install && !parsed.compare_native && !parsed.native_check && !parsed.verbose, "{parsed:?}");

        let parsed = parse_args(&args(&["modum", "--compare-native", "--no-install", "--verbose"])).unwrap();
        assert_eq!(parsed.dir, Some(PathBuf::from("modum")));
        assert!(parsed.compare_native && !parsed.install && parsed.verbose, "{parsed:?}");

        // `--native-check` keeps working and needs no folder.
        let parsed = parse_args(&args(&["--native-check"])).unwrap();
        assert!(parsed.native_check && parsed.dir.is_none() && parsed.install, "{parsed:?}");
    }

    #[test]
    fn arguments_reject_unknown_flags_and_missing_folder() {
        assert!(parse_args(&args(&[])).is_err());
        let err = parse_args(&args(&["--what"])).unwrap_err();
        assert!(err.contains("unknown argument `--what`"), "{err}");
        let err = parse_args(&args(&["one", "two"])).unwrap_err();
        assert!(err.contains("unexpected argument `two`"), "{err}");
        let err = parse_args(&args(&["--native-check", "modum"])).unwrap_err();
        assert!(err.contains("no project folder is needed"), "{err}");
    }

    #[test]
    fn module_texts_import_the_native_module_and_name_their_table() {
        let atlas = uw_atlas::Atlas::from_str(TINY_ATLAS).unwrap();
        let modules = modules(&atlas, &atlas_records(&atlas));
        let mut files: Vec<&str> = modules.iter().map(|(file, _)| file.as_str()).collect();
        files.sort();
        assert_eq!(files, ["module_factions.py", "module_items.py"]);
        for (file, text) in &modules {
            let module = file.strip_suffix(".py").unwrap();
            assert!(text.starts_with(&format!("from native_{module} import *\n")), "{text}");
            let table = atlas.tables.values().find(|t| t.module == module).unwrap();
            assert!(text.contains(&format!("\n{} = [\n", table.var)), "{text}");
        }
        let factions = &modules.iter().find(|(file, _)| file == "module_factions.py").unwrap().1;
        assert!(factions.contains(r#"("no_faction", "No Faction", 0, 10, (), ())"#), "{factions}");
    }

    #[test]
    fn a_table_without_records_gets_no_module() {
        let atlas = uw_atlas::Atlas::from_str(TINY_ATLAS).unwrap();
        let mut records = atlas_records(&atlas);
        records.remove("items");
        let modules = modules(&atlas, &records);
        assert_eq!(modules.len(), 1, "{modules:?}");
        assert_eq!(modules[0].0, "module_factions.py");
    }

    #[test]
    fn a_given_atlas_of_another_kit_is_refused_and_a_matching_one_is_kept() {
        let root = std::env::temp_dir().join(format!("uw-build-project-kit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        // Two "kits": a folder is a kit when it has `build_module.bat`, and the hash covers every other file.
        let kit = root.join("kit");
        std::fs::create_dir_all(&kit).unwrap();
        std::fs::write(kit.join("build_module.bat"), "python process_init.py\n").unwrap();
        std::fs::write(kit.join("module_scripts.py"), "scripts = []\n").unwrap();
        let hash = uw_kitrun::kit_hash(&kit).unwrap();
        let atlas_path = root.join("atlas.json");
        let atlas_with = |hash: &str| {
            uw_atlas::Atlas::from_str(&format!(
                r#"{{"schema":1,"kit_hash":"{hash}","ops":[],"hooks":[],"ranges":[],"tables":{{}}}}"#
            ))
            .unwrap()
        };
        // the atlas of this kit builds
        assert_eq!(check_atlas_kit(&atlas_with(&hash), &atlas_path, &kit), Ok(None));
        // another kit's atlas stops the build, and the message names both hashes and how to fix it
        let other = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        let err = check_atlas_kit(&atlas_with(other), &atlas_path, &kit).unwrap_err();
        assert!(err.contains("another Module System kit"), "{err}");
        assert!(err.contains(other), "{err}");
        assert!(err.contains(&hash), "the error names the kit's own hash too: {err}");
        assert!(err.contains("uw setup --force"), "the error says how to fix it: {err}");
        // a hash that moved with the kit's content is caught, not read as "another atlas": edit the kit
        std::fs::write(kit.join("module_scripts.py"), "scripts = []\n# edited\n").unwrap();
        let changed = uw_kitrun::kit_hash(&kit).unwrap();
        assert_ne!(changed, hash);
        assert!(check_atlas_kit(&atlas_with(&hash), &atlas_path, &kit).is_err());
        // an atlas with no `kit_hash` cannot be compared either
        let no_hash = uw_atlas::Atlas::from_str(r#"{"schema":1,"kit_hash":null,"ops":[],"hooks":[],"ranges":[],"tables":{}}"#).unwrap();
        assert!(check_atlas_kit(&no_hash, &atlas_path, &kit).unwrap().is_some());
        // `uw setup` used to put its staging path here; that is a broken atlas, not another kit, and the
        // reason says so instead of pretending the atlas matches
        let from_setup = atlas_with(r"C:/uw/atlas-staging/out/");
        let why = check_atlas_kit(&from_setup, &atlas_path, &kit).unwrap().unwrap();
        assert!(why.contains("is not a kit hash"), "{why}");
        assert!(why.contains("uw setup --force"), "{why}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn compare_counts_identical_outputs_and_lists_the_others() {
        let root = std::env::temp_dir().join(format!("uw-build-project-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("kit-meta")).unwrap();
        std::fs::write(
            root.join("kit-meta").join("native.baseline.json"),
            r#"{"outputs": {"menus.txt": {"bytes": 5, "sha256": "aa"}, "scripts.txt": {"bytes": 3, "sha256": "bb"}}}"#,
        )
        .unwrap();
        let mut outputs = BTreeMap::new();
        outputs.insert("menus.txt".to_owned(), uw_kitrun::OutputFile { bytes: 5, sha256: "aa".into() });
        outputs.insert("scripts.txt".to_owned(), uw_kitrun::OutputFile { bytes: 3, sha256: "cc".into() });
        outputs.insert("extra.txt".to_owned(), uw_kitrun::OutputFile { bytes: 1, sha256: "dd".into() });
        let report = uw_kitrun::Report {
            kit_hash: "t057".into(),
            no_ids: false,
            overlay: None,
            steps: Vec::new(),
            failed_steps: Vec::new(),
            total_seconds: 1.0,
            outputs,
        };
        let (lines, same, want) = compare(&root, &report).unwrap();
        assert_eq!((same, want), (1, 2));
        assert!(lines.iter().any(|l| l.contains("differs  scripts.txt")), "{lines:?}");
        assert!(lines.iter().any(|l| l.contains("extra    extra.txt")), "{lines:?}");
        assert_eq!(outputs_line(same, want, 1.0), "outputs  1/2 byte-identical to Native (1 s)");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_project_block_calls_a_word_from_lib_and_its_fns_folder() {
        let root = std::env::temp_dir().join(format!("uw-build-project-words-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("lib")).unwrap();
        std::fs::create_dir_all(root.join("fns")).unwrap();
        std::fs::write(
            root.join("lib").join("core.uw"),
            "fn give_gold(:amount) {\n    troop_add_gold(trp_player, :amount)\n}\n",
        )
        .unwrap();
        std::fs::write(
            root.join("fns").join("mine.uw"),
            "fn tip(:amount) {\n    give_gold(:amount)\n}\n\
             fn player.gold.add(:value) {\n    give_gold(:value)\n}\n",
        )
        .unwrap();

        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/atlas_golden.json");
        let atlas = uw_atlas::Atlas::from_path(path).unwrap();
        let words = word_sources(&root).expect("lib and fns parse");
        let names: Vec<&str> = words.iter().map(|source| source.file.name.as_str()).collect();
        assert_eq!(names, ["core.uw", "mine.uw"]);

        let ops = crate::roundtrip::compile_with(&atlas, "tip(5)\nplayer.gold += 5", &words)
            .expect("the project's words inline");
        let text = uw_decomp::decompile::decompile(&atlas, &ops, uw_decomp::decompile::Mode::Structured);
        assert_eq!(text.matches("troop_add_gold").count(), 2, "{text}");

        // The module built from the record holds the operation the word inlined to (1528).
        let value = serde_json::json!([null, null, null, null, [], records::ops_to_json(&ops)]);
        let records = BTreeMap::from([("menus".to_owned(), vec![value])]);
        let modules = modules(&atlas, &records);
        assert!(modules[0].1.contains("1528"), "{}", modules[0].1);

        let _ = std::fs::remove_dir_all(&root);
    }

    /// One parties record and one troop, enough for the translation rename check.
    const LANGUAGE_ATLAS: &str = r#"{
      "schema": 1, "kit_hash": "t089", "ops": [], "hooks": [], "ranges": [],
      "tables": {
        "parties": {"module":"module_parties","var":"parties","id_file":"ID_parties","id_prefix":"p_",
          "entries": [
            {"index":0,"name":"town_6","id":"p_town_6","dup":null,"line":1,
              "value":["town_6","Praven",0]}
          ]},
        "troops": {"module":"module_troops","var":"troops","id_file":"ID_troops","id_prefix":"trp_",
          "entries": [
            {"index":0,"name":"swadian_recruit","id":"trp_swadian_recruit","dup":null,"line":2,
              "value":{"list":["swadian_recruit","Swadian Recruit","Swadian Recruits",0]}}
          ]}
      }
    }"#;

    const PARTY_SCHEMA: &str = r#"table = "parties"
kind = "party"
id_prefix = "p_"

[[fields]]
name = "id"
ty = "raw"
source = "module_parties.py:10"

[[fields]]
name = "name"
ty = "raw"
source = "module_parties.py:12"

[[fields]]
name = "x"
ty = "raw"
source = "module_parties.py:13"
"#;

    const TROOP_SCHEMA: &str = r#"table = "troops"
kind = "troop"
id_prefix = "trp_"
list = true

[[fields]]
name = "id"
ty = "raw"
source = "module_troops.py:13"

[[fields]]
name = "name"
ty = "raw"
source = "module_troops.py:14"

[[fields]]
name = "plural_name"
ty = "raw"
source = "module_troops.py:15"

[[fields]]
name = "x"
ty = "raw"
source = "module_troops.py:16"
"#;

    fn language_scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("uw-build-project-language-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn an_installed_renamed_record_loses_its_line_and_the_project_keeps_it() {
        let root = language_scratch("party");
        let project = root.join("proje");
        let dest = root.join("Modules").join("proje");
        std::fs::create_dir_all(project.join("languages").join("tr")).unwrap();
        std::fs::create_dir_all(dest.join("languages").join("tr")).unwrap();
        let line = "p_town_6|Praven Şehri\n";
        std::fs::write(project.join("languages").join("tr").join("parties.csv"), line).unwrap();
        // Native's copy in the installed folder (what the bug came from) and a file only it has.
        std::fs::write(dest.join("languages").join("tr").join("parties.csv"), line).unwrap();
        std::fs::write(dest.join("languages").join("tr").join("old.csv"), "p_town_6|eski\n").unwrap();

        let atlas = uw_atlas::Atlas::from_str(LANGUAGE_ATLAS).unwrap();
        let schemas = [Schema::from_toml(PARTY_SCHEMA).unwrap()];
        let records = BTreeMap::from([(
            "parties".to_owned(),
            vec![serde_json::json!(["town_6", "Adam Siken", 0])],
        )]);
        let rules = LanguageRules { renamed: renamed_keys(&atlas, &schemas, &records), ..LanguageRules::default() };
        assert_eq!(rules.renamed.keys().cloned().collect::<Vec<_>>(), ["p_town_6"]);
        assert_eq!(rules.renamed["p_town_6"], "Adam Siken");

        let warnings = install_languages(&project, &dest, &rules).unwrap();
        assert_eq!(
            warnings,
            ["translation dropped: p_town_6 (languages/tr/parties.csv): renamed in the project"]
        );
        assert_eq!(std::fs::read_to_string(dest.join("languages").join("tr").join("parties.csv")).unwrap(), "");
        assert!(!dest.join("languages").join("tr").join("old.csv").exists(), "Native's copy is replaced");
        // The project's own file is untouched.
        assert_eq!(std::fs::read_to_string(project.join("languages").join("tr").join("parties.csv")).unwrap(), line);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_changed_plural_drops_only_the_plural_line() {
        let root = language_scratch("plural");
        let project = root.join("proje");
        let dest = root.join("Modules").join("proje");
        std::fs::create_dir_all(project.join("languages").join("tr")).unwrap();
        std::fs::write(
            project.join("languages").join("tr").join("troops.csv"),
            "trp_swadian_recruit|Swadian Recruit\ntrp_swadian_recruit_pl|Swadian Recruits\n",
        )
        .unwrap();

        let atlas = uw_atlas::Atlas::from_str(LANGUAGE_ATLAS).unwrap();
        let schemas = [Schema::from_toml(TROOP_SCHEMA).unwrap()];
        let records = BTreeMap::from([(
            "troops".to_owned(),
            vec![serde_json::json!({"list": ["swadian_recruit", "Swadian Recruit", "Swadian Askerler", 0]})],
        )]);
        let rules = LanguageRules { renamed: renamed_keys(&atlas, &schemas, &records), ..LanguageRules::default() };
        assert_eq!(rules.renamed.keys().cloned().collect::<Vec<_>>(), ["trp_swadian_recruit_pl"]);

        let warnings = install_languages(&project, &dest, &rules).unwrap();
        assert_eq!(
            warnings,
            ["translation dropped: trp_swadian_recruit_pl (languages/tr/troops.csv): renamed in the project"]
        );
        assert_eq!(
            std::fs::read_to_string(dest.join("languages").join("tr").join("troops.csv")).unwrap(),
            "trp_swadian_recruit|Swadian Recruit\n"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn translation_filtering_keeps_untouched_lines_byte_identical() {
        let mut warnings = Vec::new();
        let bytes = b"\xef\xbb\xbfp_town_5|Uxkhal\r\np_town_6|Praven\r\np_town_6|tekrar";
        let rules = LanguageRules {
            renamed: BTreeMap::from([("p_town_6".to_owned(), "Adam Siken".to_owned())]),
            ..LanguageRules::default()
        };
        let kept =
            filter_translation_lines(bytes, &rules, None, "languages/tr/parties.csv", &mut warnings, &mut SuffixStats::default());
        assert_eq!(kept, b"\xef\xbb\xbfp_town_5|Uxkhal\r\n");
        assert_eq!(
            warnings,
            [
                "translation dropped: p_town_6 (languages/tr/parties.csv): renamed in the project",
                "translation dropped: p_town_6 (languages/tr/parties.csv): renamed in the project"
            ]
        );
    }

    #[test]
    fn a_translation_that_already_says_the_new_name_is_kept() {
        let mut warnings = Vec::new();
        let bytes = "p_town_6|Praven Şehri\np_town_6|Adam Siken Şehri\np_town_6|Pravenfall\n".as_bytes();
        let rules = LanguageRules {
            renamed: BTreeMap::from([("p_town_6".to_owned(), "Adam Siken".to_owned())]),
            ..LanguageRules::default()
        };
        let kept =
            filter_translation_lines(bytes, &rules, None, "languages/tr/parties.csv", &mut warnings, &mut SuffixStats::default());
        assert_eq!(kept, "p_town_6|Adam Siken Şehri\n".as_bytes());
        assert_eq!(warnings.len(), 2, "{warnings:?}");
    }

    #[test]
    fn a_town_suffix_replaces_the_native_suffix_of_a_town_name() {
        const TOWNS: &str = r#"{
          "schema": 1, "kit_hash": "t094", "ops": [], "hooks": [],
          "ranges": [
            {"name": "towns_begin", "value": "p_town_6", "line": 1552},
            {"name": "towns_end", "value": 1, "line": 1556}
          ],
          "tables": {
            "parties": {"module":"module_parties","var":"parties","id_file":"ID_parties","id_prefix":"p_",
              "entries": [
                {"index":0,"name":"town_6","id":"p_town_6","dup":null,"line":1,
                  "value":["town_6","Praven",0]}
              ]}
          }
        }"#;
        let atlas = uw_atlas::Atlas::from_str(TOWNS).unwrap();
        let schemas = [Schema::from_toml(PARTY_SCHEMA).unwrap()];
        let records = BTreeMap::from([(
            "parties".to_owned(),
            vec![serde_json::json!(["town_6", "Adam Siken", 0])],
        )]);
        let towns = town_names(&atlas, &schemas, &records);
        assert_eq!(towns["p_town_6"].current, "Adam Siken");
        assert_eq!(towns["p_town_6"].native, "Praven");

        let mut warnings = Vec::new();
        let bytes = "p_town_6|Praven Şehri\np_town_6|Adam Siken Kalesi\np_town_5|Uxkhal\n".as_bytes();
        let renamed = LanguageRules {
            towns: town_names(&atlas, &schemas, &records),
            suffixes: BTreeMap::from([("tr".to_owned(), String::new())]),
            ..LanguageRules::default()
        };
        assert_eq!(
            filter_translation_lines(
                bytes,
                &renamed,
                Some("tr"),
                "languages/tr/parties.csv",
                &mut warnings,
                &mut SuffixStats::default()
            ),
            "p_town_6|Adam Siken\np_town_6|Adam Siken\np_town_5|Uxkhal\n".as_bytes()
        );
        let suffixed = LanguageRules {
            towns: town_names(&atlas, &schemas, &records),
            suffixes: BTreeMap::from([("tr".to_owned(), " Şehri".to_owned())]),
            ..LanguageRules::default()
        };
        assert_eq!(
            filter_translation_lines(
                bytes,
                &suffixed,
                Some("tr"),
                "languages/tr/parties.csv",
                &mut warnings,
                &mut SuffixStats::default()
            ),
            "p_town_6|Adam Siken Şehri\np_town_6|Adam Siken Şehri\np_town_5|Uxkhal\n".as_bytes()
        );
        assert!(warnings.is_empty(), "{warnings:?}");
    }

    /// The loaded names as `LanguageRules.names`; one record can hold one name per language.
    fn names(list: &[(&str, &str, &str, &str)]) -> BTreeMap<String, BTreeMap<String, NameText>> {
        let list: Vec<uw_decomp::project::LanguageName> = list
            .iter()
            .map(|(table, id, language, text)| uw_decomp::project::LanguageName {
                table: (*table).to_owned(),
                id: (*id).to_owned(),
                language: (*language).to_owned(),
                text: (*text).to_owned(),
            })
            .collect();
        record_names(&list)
    }

    #[test]
    fn a_name_tr_line_overrides_the_installed_translation_line() {
        let root = language_scratch("name");
        let project = root.join("proje");
        let dest = root.join("Modules").join("proje");
        std::fs::create_dir_all(project.join("languages").join("tr")).unwrap();
        let line = "p_town_6|Praven Şehri\np_town_5|Uxkhal\n";
        std::fs::write(project.join("languages").join("tr").join("parties.csv"), line).unwrap();
        let rules = LanguageRules {
            names: names(&[("parties", "p_town_6", "tr", "Adam Siken"), ("parties", "p_town_1", "de", "Praven")]),
            ..LanguageRules::default()
        };

        let lines = install_languages(&project, &dest, &rules).unwrap();
        assert!(lines.is_empty(), "{lines:?}");
        assert_eq!(
            std::fs::read_to_string(dest.join("languages").join("tr").join("parties.csv")).unwrap(),
            "p_town_6|Adam Siken\np_town_5|Uxkhal\n"
        );
        // A language folder the source does not have gets the name all the same.
        assert_eq!(
            std::fs::read_to_string(dest.join("languages").join("de").join("parties.csv")).unwrap(),
            "p_town_1|Praven\n"
        );
        // The project's own file is only read.
        assert_eq!(std::fs::read_to_string(project.join("languages").join("tr").join("parties.csv")).unwrap(), line);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn write_missing_names_keeps_file_line_endings() {
        let root = language_scratch("names-ending");
        let dest = root.join("staging");
        std::fs::create_dir_all(dest.join("languages").join("tr")).unwrap();
        // Existing CRLF file without a final newline: new row is CRLF and the last row is ended.
        std::fs::write(
            dest.join("languages/tr/parties.csv"),
            b"\xef\xbb\xbfp_town_5|Uxkhal\r\np_town_6|Old",
        )
        .unwrap();
        // Existing LF file keeps LF.
        std::fs::write(dest.join("languages/tr/troops.csv"), b"trp_a|A\n").unwrap();
        let rules = LanguageRules {
            names: names(&[
                ("parties", "p_town_6", "tr", "Yeni"),
                ("troops", "trp_b", "tr", "B"),
                ("factions", "fac_new", "tr", "Yeni Fraksiyon"),
            ]),
            ..LanguageRules::default()
        };
        write_missing_names(&dest.join("languages"), &rules, &std::collections::BTreeSet::default()).unwrap();
        assert_eq!(
            std::fs::read(dest.join("languages/tr/parties.csv")).unwrap(),
            b"\xef\xbb\xbfp_town_5|Uxkhal\r\np_town_6|Old\r\np_town_6|Yeni\r\n"
        );
        assert_eq!(
            std::fs::read(dest.join("languages/tr/troops.csv")).unwrap(),
            b"trp_a|A\ntrp_b|B\n"
        );
        // A brand-new file keeps the historical LF shape.
        assert_eq!(
            std::fs::read(dest.join("languages/tr/factions.csv")).unwrap(),
            b"fac_new|Yeni Fraksiyon\n"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn strip_suffix_removes_the_ending_and_reports_it() {
        let mut warnings = Vec::new();
        let mut stats = SuffixStats::default();
        let rules = LanguageRules {
            edits: BTreeMap::from([(
                "tr".to_owned(),
                uw_decomp::project::LanguageRule {
                    strip_suffix: vec![" Şehri".to_owned(), " Kalesi".to_owned()],
                    ..uw_decomp::project::LanguageRule::default()
                },
            )]),
            ..LanguageRules::default()
        };
        let bytes = "p_town_6|Praven Şehri\np_town_7|Tulga Kalesi\np_town_5|Uxkhal\n".as_bytes();
        let kept =
            filter_translation_lines(bytes, &rules, Some("tr"), "languages/tr/parties.csv", &mut warnings, &mut stats);
        assert_eq!(kept, "p_town_6|Praven\np_town_7|Tulga\np_town_5|Uxkhal\n".as_bytes());
        assert!(warnings.is_empty(), "{warnings:?}");
        let summary = stats.summary(false);
        assert_eq!(
            summary,
            ["tr: 1 çeviriden ' Kalesi' kaldırıldı", "tr: 1 çeviriden ' Şehri' kaldırıldı"],
            "{summary:?}"
        );
        let verbose = stats.summary(true);
        assert_eq!(verbose.len(), 4, "{verbose:?}");
        assert!(verbose.iter().any(|line| line.contains("Praven Şehri")), "{verbose:?}");
    }

    #[test]
    fn add_suffix_adds_the_ending_and_reports_it() {
        let mut stats = SuffixStats::default();
        let rules = LanguageRules {
            edits: BTreeMap::from([(
                "tr".to_owned(),
                uw_decomp::project::LanguageRule {
                    add_suffix: vec![" Şehri".to_owned()],
                    ..uw_decomp::project::LanguageRule::default()
                },
            )]),
            ..LanguageRules::default()
        };
        let kept = filter_translation_lines(
            "p_town_6|Praven\np_town_5|Uxkhal\n".as_bytes(),
            &rules,
            Some("tr"),
            "languages/tr/parties.csv",
            &mut Vec::new(),
            &mut stats,
        );
        assert_eq!(kept, "p_town_6|Praven Şehri\np_town_5|Uxkhal Şehri\n".as_bytes());
        assert_eq!(stats.summary(false), ["tr: 2 çeviriye ' Şehri' eklendi"]);
    }

    #[test]
    fn a_verbose_install_lists_each_changed_translation_line() {
        let root = language_scratch("verbose");
        let project = root.join("proje");
        let dest = root.join("Modules").join("proje");
        std::fs::create_dir_all(project.join("languages").join("tr")).unwrap();
        std::fs::write(project.join("languages").join("tr").join("parties.csv"), "p_town_6|Praven Şehri\n").unwrap();
        let rules = LanguageRules {
            edits: BTreeMap::from([(
                "tr".to_owned(),
                uw_decomp::project::LanguageRule {
                    strip_suffix: vec![" Şehri".to_owned(), " Kalesi".to_owned()],
                    ..uw_decomp::project::LanguageRule::default()
                },
            )]),
            verbose: true,
            ..LanguageRules::default()
        };
        let lines = install_languages(&project, &dest, &rules).unwrap();
        assert_eq!(
            lines,
            [
                "tr: 0 çeviriden ' Kalesi' kaldırıldı",
                "tr: 1 çeviriden ' Şehri' kaldırıldı",
                "  p_town_6 (languages/tr/parties.csv): \"Praven Şehri\" → \"Praven\""
            ]
        );
        assert_eq!(
            std::fs::read_to_string(dest.join("languages").join("tr").join("parties.csv")).unwrap(),
            "p_town_6|Praven\n"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn an_unchanged_project_installs_the_language_folder_byte_identical() {
        let root = language_scratch("identical");
        let project = root.join("proje");
        let dest = root.join("Modules").join("proje");
        std::fs::create_dir_all(project.join("languages").join("tr")).unwrap();
        let bytes = b"\xef\xbb\xbfp_town_6|Praven \xc5\x9eehri\r\np_town_5|Uxkhal";
        std::fs::write(project.join("languages").join("tr").join("parties.csv"), bytes).unwrap();

        let lines = install_languages(&project, &dest, &LanguageRules::default()).unwrap();
        assert!(lines.is_empty(), "{lines:?}");
        assert_eq!(std::fs::read(dest.join("languages").join("tr").join("parties.csv")).unwrap(), bytes);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_non_utf8_translation_line_survives_a_suffix_rule() {
        let root = language_scratch("non-utf8");
        let project = root.join("proje");
        let dest = root.join("Modules").join("proje");
        std::fs::create_dir_all(project.join("languages").join("tr")).unwrap();
        let bytes = b"p_town_6|Praven \xff\xfe\np_town_5|Uxkhal\n";
        std::fs::write(project.join("languages").join("tr").join("parties.csv"), bytes).unwrap();
        let rules = LanguageRules {
            edits: BTreeMap::from([(
                "tr".to_owned(),
                uw_decomp::project::LanguageRule {
                    add_suffix: vec![" Şehri".to_owned()],
                    ..uw_decomp::project::LanguageRule::default()
                },
            )]),
            ..LanguageRules::default()
        };

        install_languages(&project, &dest, &rules).unwrap();
        assert_eq!(
            std::fs::read(dest.join("languages").join("tr").join("parties.csv")).unwrap(),
            b"p_town_6|Praven \xff\xfe\np_town_5|Uxkhal \xC5\x9Eehri\n"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn uw_toml_gives_each_language_its_strip_and_add_suffixes() {
        let root = language_scratch("edits");
        std::fs::write(
            root.join("uw.toml"),
            "base = \"native-export\"\n[languages.tr]\nstrip_suffix = [\" Şehri\", \" Kalesi\"]\n\
             add_suffix = [\" Bey\"]\n[languages.en]\ntown_suffix = \" Town\"\n",
        )
        .unwrap();
        let rules = uw_decomp::project::language_rules(&root).unwrap();
        assert_eq!(rules["tr"].strip_suffix, [" Şehri", " Kalesi"]);
        assert_eq!(rules["tr"].add_suffix, [" Bey"]);
        assert_eq!(rules["tr"].town_suffix, None);
        assert_eq!(rules["en"].town_suffix.as_deref(), Some(" Town"));
        // A suffix rule that is not a list of strings is an error, not a silent no-op.
        std::fs::write(root.join("uw.toml"), "[languages.tr]\nstrip_suffix = \" Şehri\"\n").unwrap();
        let err = uw_decomp::project::language_rules(&root).unwrap_err();
        assert!(err.contains("strip_suffix must be a list of strings"), "{err}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn uw_toml_gives_each_language_its_town_suffix() {
        let root = language_scratch("suffix");
        assert_eq!(uw_decomp::project::town_suffixes(&root).unwrap(), BTreeMap::new());
        std::fs::write(
            root.join("uw.toml"),
            "base = \"native-export\"\n[languages.tr]\ntown_suffix = \"\"\n[languages.en]\ntown_suffix = \" Town\"\n",
        )
        .unwrap();
        let suffixes = uw_decomp::project::town_suffixes(&root).unwrap();
        assert_eq!(suffixes["tr"], "");
        assert_eq!(suffixes["en"], " Town");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_project_without_languages_installs_natives_filtered_never_none() {
        // Regression case: an older project had no languages/, the install removed Native's copy and
        // the whole game turned English. Now Native's own languages are installed, filtered.
        let root = std::env::temp_dir().join(format!("uw-lang-fallback-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let project = root.join("proje_src");
        let modules = root.join("Modules");
        let native_tr = modules.join("Native").join("languages").join("tr");
        let dest = modules.join("proje");
        std::fs::create_dir_all(&project).unwrap();
        std::fs::create_dir_all(&native_tr).unwrap();
        std::fs::create_dir_all(dest.join("languages").join("tr")).unwrap();
        std::fs::write(native_tr.join("parties.csv"), "p_town_5|Uxkhal
p_town_6|Praven Şehri
").unwrap();
        std::fs::write(native_tr.join("ui.csv"), "ui_x|Tamam
").unwrap();
        let rules = LanguageRules {
            renamed: BTreeMap::from([("p_town_6".to_owned(), "Adam Siken".to_owned())]),
            ..LanguageRules::default()
        };
        let warnings = install_languages(&project, &dest, &rules).unwrap();
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        let tr = dest.join("languages").join("tr");
        assert_eq!(std::fs::read_to_string(tr.join("parties.csv")).unwrap(), "p_town_5|Uxkhal
");
        assert_eq!(std::fs::read_to_string(tr.join("ui.csv")).unwrap(), "ui_x|Tamam
");
        // Native's own files are only read.
        assert!(std::fs::read_to_string(native_tr.join("parties.csv")).unwrap().contains("Praven"));
        let _ = std::fs::remove_dir_all(&root);
    }

    fn assets_scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("uw-build-project-assets-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_project_without_assets_copies_nothing() {
        let root = assets_scratch("missing");
        let project = root.join("proje");
        let out = root.join("out");
        std::fs::create_dir_all(&project).unwrap();

        assert_eq!(copy_project_assets(&project, &out), Ok(None));
        assert!(!out.join("assets").exists(), "no assets folder in the output either");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn an_empty_assets_folder_copies_as_zero_files() {
        let root = assets_scratch("empty");
        let project = root.join("proje");
        let out = root.join("out");
        std::fs::create_dir_all(project.join("assets")).unwrap();

        assert_eq!(copy_project_assets(&project, &out), Ok(Some(0)));
        assert!(out.join("assets").is_dir());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn project_assets_copy_byte_identical_with_paths_preserved() {
        let root = assets_scratch("copy");
        let project = root.join("proje");
        let out = root.join("out");
        let assets = project.join("assets");
        std::fs::create_dir_all(assets.join("textures").join("deep")).unwrap();
        std::fs::create_dir_all(assets.join("empty-dir")).unwrap();
        let binary: Vec<u8> = (0u8..=255).collect();
        std::fs::write(assets.join("textures").join("deep").join("mesh.brf"), &binary).unwrap();
        std::fs::write(assets.join("textures").join("skin.dds"), b"dds-bytes\x00\xff").unwrap();
        std::fs::write(assets.join("readme.txt"), "tokencat\n").unwrap();
        std::fs::write(assets.join("zero.bin"), b"").unwrap();

        assert_eq!(copy_project_assets(&project, &out), Ok(Some(4)));
        let copied = out.join("assets");
        assert_eq!(std::fs::read(copied.join("textures/deep/mesh.brf")).unwrap(), binary);
        assert_eq!(std::fs::read(copied.join("textures/skin.dds")).unwrap(), b"dds-bytes\x00\xff");
        assert_eq!(std::fs::read_to_string(copied.join("readme.txt")).unwrap(), "tokencat\n");
        assert_eq!(std::fs::read(copied.join("zero.bin")).unwrap(), b"");
        assert!(copied.join("empty-dir").is_dir(), "empty folders come along too");
        // The project's own files are only read.
        assert_eq!(std::fs::read(assets.join("textures/deep/mesh.brf")).unwrap(), binary);

        // A second run over the same output is identical (same count, same bytes).
        assert_eq!(copy_project_assets(&project, &out), Ok(Some(4)));
        assert_eq!(std::fs::read(copied.join("textures/deep/mesh.brf")).unwrap(), binary);
        assert_eq!(std::fs::read(copied.join("zero.bin")).unwrap(), b"");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn an_unreadable_asset_fails_the_copy_naming_the_file() {
        let root = assets_scratch("unreadable");
        let project = root.join("proje");
        let out = root.join("out");
        let assets = project.join("assets");
        std::fs::create_dir_all(&assets).unwrap();
        std::fs::write(assets.join("a.txt"), "copied first (sorted order)\n").unwrap();
        std::fs::write(assets.join("b.bin"), "cannot land here\n").unwrap();
        // A folder where the copy target file must go: `fs::copy` refuses it on every platform.
        std::fs::create_dir_all(out.join("assets").join("b.bin")).unwrap();

        let err = copy_project_assets(&project, &out).unwrap_err();
        assert!(err.contains(&assets.join("b.bin").display().to_string()), "the error names the file: {err}");
        // Sorted order copied `a.txt` before failing: the staging output is partial, which is
        // exactly why the caller fails the build before installing anything.
        assert_eq!(std::fs::read_to_string(out.join("assets/a.txt")).unwrap(), "copied first (sorted order)\n");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn a_symlinked_file_copies_its_targets_content() {
        let root = assets_scratch("symlink");
        let project = root.join("proje");
        let out = root.join("out");
        let assets = project.join("assets");
        std::fs::create_dir_all(&assets).unwrap();
        let target = root.join("elsewhere.dds");
        std::fs::write(&target, b"linked-bytes").unwrap();
        std::os::unix::fs::symlink(&target, assets.join("skin.dds")).unwrap();

        assert_eq!(copy_project_assets(&project, &out), Ok(Some(1)));
        let copied = out.join("assets/skin.dds");
        assert_eq!(std::fs::read(&copied).unwrap(), b"linked-bytes");
        assert!(!std::fs::symlink_metadata(&copied).unwrap().file_type().is_symlink());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn a_broken_symlink_fails_the_copy_naming_the_link() {
        let root = assets_scratch("broken-link");
        let project = root.join("proje");
        let out = root.join("out");
        let assets = project.join("assets");
        std::fs::create_dir_all(&assets).unwrap();
        let link = assets.join("gone.dds");
        std::os::unix::fs::symlink(root.join("no-such-file.dds"), &link).unwrap();

        let err = copy_project_assets(&project, &out).unwrap_err();
        assert!(err.contains(&link.display().to_string()), "the error names the link: {err}");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// SAL-D06: writes `bytes` at `base/rel`, creating the folders on the way.
    fn sal_d06_write(base: &Path, rel: &str, bytes: &[u8]) {
        let path = base.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, bytes).unwrap();
    }

    /// SAL-D06: every file under `root`, sorted, with its modification time.
    fn sal_d06_files(root: &Path) -> Vec<(PathBuf, std::time::SystemTime)> {
        fn walk(dir: &Path, found: &mut Vec<(PathBuf, std::time::SystemTime)>) {
            let mut paths: Vec<PathBuf> = std::fs::read_dir(dir)
                .unwrap()
                .flatten()
                .map(|entry| entry.path())
                .collect();
            paths.sort();
            for path in paths {
                if path.is_dir() {
                    walk(&path, found);
                } else {
                    found.push((path.clone(), std::fs::metadata(&path).unwrap().modified().unwrap()));
                }
            }
        }
        let mut found = Vec::new();
        if root.is_dir() {
            walk(root, &mut found);
        }
        found
    }

    #[test]
    fn sal_d06_completes_the_four_folders_and_a_second_run_copies_nothing() {
        let root = assets_scratch("sal-d06-full");
        let project = root.join("proje");
        let native = root.join("Native");
        let out = root.join("out");

        // Native supplies the baseline of all four folders.
        sal_d06_write(&native, "Resource/core.brf", b"native-resource");
        sal_d06_write(&native, "Resource/sub/tex.dds", b"native-tex");
        std::fs::create_dir_all(native.join("Resource/empty-dir")).unwrap();
        sal_d06_write(&native, "SceneObj/scene.sco", b"native-scene");
        sal_d06_write(&native, "Sounds/horn.ogg", b"native-horn");
        sal_d06_write(&native, "Music/theme.ogg", b"native-theme");
        // The project's own files: an override of horn.ogg, a byte-identical core.brf,
        // a lowercase `music/` folder and one SceneObj file Native does not have.
        sal_d06_write(&project, "assets/Sounds/horn.ogg", b"project-horn-longer");
        sal_d06_write(&project, "assets/Resource/core.brf", b"native-resource");
        sal_d06_write(&project, "assets/music/extra.ogg", b"project-music");
        sal_d06_write(&project, "assets/SceneObj/custom.sco", b"project-scene");

        let first = sal_d06_complete_output_folders(&project, Some(&native), &out).unwrap();
        assert_eq!(first, SalD06Report { copied: 7, skipped: 0 });
        for folder in SAL_D06_OUTPUT_FOLDERS {
            assert!(out.join(folder).is_dir(), "the output holds {folder}/");
        }
        assert!(out.join("Resource/empty-dir").is_dir(), "empty source folders come along too");
        assert_eq!(std::fs::read(out.join("Resource/core.brf")).unwrap(), b"native-resource");
        assert_eq!(std::fs::read(out.join("Resource/sub/tex.dds")).unwrap(), b"native-tex");
        assert_eq!(std::fs::read(out.join("SceneObj/scene.sco")).unwrap(), b"native-scene");
        assert_eq!(std::fs::read(out.join("SceneObj/custom.sco")).unwrap(), b"project-scene");
        // The project's file wins over Native's at the same path.
        assert_eq!(std::fs::read(out.join("Sounds/horn.ogg")).unwrap(), b"project-horn-longer");
        assert_eq!(std::fs::read(out.join("Music/theme.ogg")).unwrap(), b"native-theme");
        // The lowercase project folder lands in the game's `Music/`.
        assert_eq!(std::fs::read(out.join("Music/extra.ogg")).unwrap(), b"project-music");
        // Native and the project are only read.
        assert_eq!(std::fs::read(native.join("Sounds/horn.ogg")).unwrap(), b"native-horn");

        // Hash-skip proof: with every output file read-only, a second run can only
        // succeed by writing nothing — any copy attempt would be refused — and it
        // reports exactly that, with every file's mtime unmoved.
        let before = sal_d06_files(&out);
        assert_eq!(before.len(), 7, "{before:?}");
        for (path, _) in &before {
            let mut permissions = std::fs::metadata(path).unwrap().permissions();
            permissions.set_readonly(true);
            std::fs::set_permissions(path, permissions).unwrap();
        }
        let second = sal_d06_complete_output_folders(&project, Some(&native), &out).unwrap();
        assert_eq!(second, SalD06Report { copied: 0, skipped: 7 });
        assert_eq!(sal_d06_files(&out), before, "the second run wrote no file");
        for (path, _) in &before {
            let mut permissions = std::fs::metadata(path).unwrap().permissions();
            permissions.set_readonly(false);
            std::fs::set_permissions(path, permissions).unwrap();
        }

        // A same-size edit hashes differently and a deleted file is missing: both are
        // recopied from the winning source, the untouched five are hash-skipped.
        sal_d06_write(&out, "Sounds/horn.ogg", b"Xroject-horn-longer");
        std::fs::remove_file(out.join("Music/theme.ogg")).unwrap();
        let third = sal_d06_complete_output_folders(&project, Some(&native), &out).unwrap();
        assert_eq!(third, SalD06Report { copied: 2, skipped: 5 });
        assert_eq!(std::fs::read(out.join("Sounds/horn.ogg")).unwrap(), b"project-horn-longer");
        assert_eq!(std::fs::read(out.join("Music/theme.ogg")).unwrap(), b"native-theme");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn sal_d06_without_any_source_still_creates_the_four_folders() {
        let root = assets_scratch("sal-d06-empty");
        let project = root.join("proje");
        let out = root.join("out");
        std::fs::create_dir_all(&project).unwrap();

        let report = sal_d06_complete_output_folders(&project, None, &out).unwrap();
        assert_eq!(report, SalD06Report::default());
        for folder in SAL_D06_OUTPUT_FOLDERS {
            assert!(out.join(folder).is_dir(), "the output holds an (empty) {folder}/");
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn sal_d06_a_file_blocking_a_folder_fails_naming_it() {
        let root = assets_scratch("sal-d06-blocked");
        let project = root.join("proje");
        let out = root.join("out");
        std::fs::create_dir_all(&project).unwrap();
        std::fs::create_dir_all(&out).unwrap();
        std::fs::write(out.join("Resource"), b"not a folder").unwrap();

        let err = sal_d06_complete_output_folders(&project, None, &out).unwrap_err();
        assert!(err.contains(&out.join("Resource").display().to_string()), "the error names the path: {err}");
        let _ = std::fs::remove_dir_all(&root);
    }
}