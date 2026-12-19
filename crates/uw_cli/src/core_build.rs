//! `uw build` for a core language project (D4; docs/dil/CORE-v0.md §1): `main.uw` + the project's other `.uw` files.
//!
//! The core lowering (`uw_core`) gives operations and generated entries; here they become the same
//! `uw_check` patches the old front end makes, so emitting, the kit run in staging and the install are
//! the very same code (`build::build_checked`): the kit folder is never written, an installed folder is
//! replaced only when it carries uw's marker, Native's own entries stay as they are.
//!
//! `slots.lock` (the slot number of every object field, saved games depend on it) is read from the
//! project folder and written back only when the lowering succeeded and something was added.
//! `flows.lock` (the fid and generation of every flow that waits, ROADMAP D6) is read beside it
//! and grown the same way after a successful lowering.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use uw_atlas::Atlas;
use uw_check::{Action, Checked, NewTrigger, Patch, Value};
use uw_core::flows_lock::{FlowChange, FlowsLock};
use uw_core::lower::{lower_with_outcome, time, CoreData, LowerOptions};
use uw_core::slots::SlotLock;
use uw_core::{Arg, BlockEdit, EditAt, EditChange, FlowMeta, Lowered, MissionTarget, TriggerWhen};

use crate::build;

/// The slot lock's file name in the project folder.
pub const LOCK_FILE: &str = "slots.lock";
/// The flows lock's file name in the project folder (ROADMAP D6).
pub const FLOWS_LOCK_FILE: &str = "flows.lock";
/// The trigger list of a mission template (module_mission_templates.py: id, flags, type, text,
/// groups, triggers).
const TEMPLATE_TRIGGERS_FIELD: usize = 5;
/// The enter-operations field of a menu record (module_game_menus.py header comment, field 5 counted from 1).
const MENU_ENTER_FIELD: usize = 4;
/// The option list of a menu record (field 6 counted from 1).
const MENU_OPTIONS_FIELD: usize = 5;
/// The trigger list of a scene prop record (module_scene_props.py: id, flags, mesh, physics, triggers).
const SCENE_PROP_TRIGGERS_FIELD: usize = 4;
/// The trigger list of an item record (module_items.py field 9 counted from 1; absent on most items —
/// the runtime grows the record with zeros when the field is missing).
const ITEM_TRIGGERS_FIELD: usize = 8;
/// The trigger list of a map icon record at full length (process_map_icons.py reads index 8 when the
/// tuple has 9 fields; a 6-field tuple carries its triggers at index 5 instead).
const MAP_ICON_TRIGGERS_FIELD: usize = 8;
const MAP_ICON_SHORT_TRIGGERS_FIELD: usize = 5;
/// Target mission template prefixes excluded from single-player dispatch come from
/// `kit-meta/core/targets.toml` via `uw_core::lower::excluded_template_prefixes()`.

/// True when `dir` is a core project: it has its entry file (`uw.toml`'s `entry`, else `main.uw`)
/// and it is not an old-syntax mod file (those start with a `mod <name>` line).
pub fn is_core_project(dir: &Path) -> bool {
    let entry = uw_core::project::entry_file(dir);
    match fs::read_to_string(dir.join(entry)) {
        Ok(text) => !text.lines().any(|line| line.trim_start().starts_with("mod ")),
        Err(_) => false,
    }
}

/// The project's files as (feature, shown path, text): the entry file (`main` feature) first, then every
/// other `.uw` file of the project (at the root or under any folders) sorted by path.
///
/// Feature naming keeps saved games and existing locks compatible: a file whose file name (stem) is
/// unique in the project keeps EXACTLY its stem as its feature (`features/sistemler/stamina.uw` →
/// `stamina`). Only when several files share a stem do those clashing files get path-derived feature
/// names from [`module_part`] (`ozellikler/stamina.uw` → `ozellikler_stamina`, `deneme/stamina.uw` →
/// `deneme_stamina`). All unique-stem names are reserved first; a path-derived name that collides with
/// a reserved or already assigned feature gets `_2`, `_3`, … in sorted shown-path order, so the result
/// never depends on directory scan order.
///
/// A `lib/` file is a library (DIL_V1 §9): it is built only when some built file imports it (`import lib.sight`).
pub fn read_project(dir: &Path) -> Result<Vec<(String, String, String)>, String> {
    read_project_with_warnings(dir).map(|(files, _)| files)
}

/// [`read_project`] plus the information warnings found while scanning: one for every folder skipped
/// because it has its own entry file (a separate project nested inside this one).
fn read_project_with_warnings(
    dir: &Path,
) -> Result<(Vec<(String, String, String)>, Vec<uw_core::Error>), String> {
    let read = |path: &Path| fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()));
    let entry = uw_core::project::entry_file_checked(dir)?;
    let entry_path = dir.join(&entry);
    let entry_text = read(&entry_path).map_err(|e| {
        if fs::metadata(&entry_path).is_err() {
            format!(
                "{}: entry = \"{entry}\" names a file that does not exist ({e})",
                dir.join(uw_core::project::UW_TOML_FILE).display()
            )
        } else {
            e
        }
    })?;
    let mut files = vec![("main".to_owned(), entry.clone(), entry_text)];
    // `std/` is the standard library shipped inside uw (C1.5): `import std.x` always means that one
    let own_std = dir.join("std");
    if own_std.is_dir() {
        let mut theirs = Vec::new();
        collect_uw(&own_std, "std", &mut theirs)?;
        if let Some((shown, _)) = theirs.first() {
            let name = shown.trim_start_matches("std/").trim_end_matches(".uw");
            let clash = if uw_core::lower::std_sources().iter().any(|(std, _)| *std == name) {
                format!("`std.{name}` is already a standard library file of uw")
            } else {
                "the `std` folder name belongs to uw's standard library".to_owned()
            };
            return Err(format!("{shown}: {clash}; put your own library files under lib/ (`import lib.{name}`)"));
        }
    }
    // UW is a general-purpose language: no folder name is imposed (sahibi, 2026-12-18). Every `.uw`
    // file of the project counts, at the root or under any folders the modder likes; `features/` and
    // `lib/` are only conventions. Skipped: hidden folders (`.uw-studio`, `.git`), build output
    // (`target`, `node_modules`), `std/` (checked above) and any folder with its own entry file
    // (another project nested inside this one). The single scan lives in `uw_core::project`.
    let found = uw_core::project::project_uw_files(dir);
    let nested_projects = uw_core::project::project_uw_nested(dir);
    let warnings = nested_projects
        .into_iter()
        .map(|(rel, nested_entry)| uw_core::Error {
            file: entry.clone(),
            line: 0,
            message: format!(
                "{rel}/ has its own {nested_entry}, so it is a separate project and is not built with this one"
            ),
            ..Default::default()
        })
        .collect();
    // Count stems first: only same-stem clashes get path-derived feature names; every unique stem keeps
    // its file name byte-for-byte (saved games and existing lock keys depend on it).
    let mut stem_count: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for (shown, _) in &found {
        let stem = stem_of(shown);
        if stem == "main" {
            return Err(format!("{shown}: `main` is reserved for the entry file; give this file another name"));
        }
        if !is_valid_uw_stem(stem) {
            let prefix = shown.strip_suffix(&format!("{stem}.uw")).unwrap_or("");
            let suggestion = format!("{prefix}{}.uw", suggested_uw_stem(stem));
            return Err(format!(
                "{shown}: `{stem}` is not a valid UW name (letters, digits and `_`, not starting with a digit), \
                 so it cannot be imported; rename the file to `{suggestion}`"
            ));
        }
        *stem_count.entry(stem.to_owned()).or_insert(0) += 1;
    }
    // Reserve every unique-stem feature name first (and "main"), before assigning derived names.
    let mut used: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    used.insert("main".to_owned());
    for (shown, _) in &found {
        let stem = stem_of(shown);
        if stem_count.get(stem).copied().unwrap_or(0) == 1 {
            used.insert(stem.to_owned());
        }
    }
    for (shown, path) in &found {
        let stem = stem_of(shown);
        let feature = if stem_count.get(stem).copied().unwrap_or(0) == 1 {
            stem.to_owned()
        } else {
            let base = module_part(shown);
            let mut name = base.clone();
            let mut n = 2u32;
            while !used.insert(name.clone()) {
                name = format!("{base}_{n}");
                n += 1;
            }
            name
        };
        files.push((feature, shown.clone(), read(path)?));
    }
    Ok((files, warnings))
}

/// True when `stem` is a valid UW identifier (`[A-Za-z_][A-Za-z0-9_]*`, DIL_V1 §1): only such a file
/// name can be written in an `import` line, so any other `.uw` file could never be reached.
fn is_valid_uw_stem(stem: &str) -> bool {
    let mut chars = stem.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => chars.all(|c| c.is_ascii_alphanumeric() || c == '_'),
        _ => false,
    }
}

/// A valid file name suggested when an invalid one is refused (`benim dosyam` → `benim_dosyam`,
/// `a-b` → `a_b`, `1x` → `f_1x`).
fn suggested_uw_stem(stem: &str) -> String {
    let mapped: String =
        stem.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect();
    if mapped.is_empty() || mapped.as_bytes()[0].is_ascii_digit() {
        format!("f_{mapped}")
    } else {
        mapped
    }
}

/// Every `.uw` file under `dir` (shown as `shown/...`), depth first.
fn collect_uw(dir: &Path, shown: &str, out: &mut Vec<(String, PathBuf)>) -> Result<(), String> {
    for entry in fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            collect_uw(&path, &format!("{shown}/{name}"), out)?;
        } else if path.extension().is_some_and(|ext| ext == "uw") {
            out.push((format!("{shown}/{name}"), path));
        }
    }
    Ok(())
}

/// The file an import names first (DIL_V1 §9, folders free since 2026-12-18): `import a.b` → `a/b.uw` from
/// the project root, so `import lib.sight` → `lib/sight.uw`. [`resolve_import`] also tries the older
/// `features/a/b.uw`. `std.` is the standard library, which has no project file ([`imported_files`] checks
/// it against `uw_core::lower::std_sources`).
pub fn import_target(parts: &[&str]) -> Result<String, String> {
    match parts {
        ["std", ..] => Err("the standard library is built into uw; it has no file in the project".to_owned()),
        _ => Ok(format!("{}.uw", parts.join("/"))),
    }
}

/// The project file (shown path) an import reaches, Python-like from the project root: `a/b.uw`; the older
/// `features/a/b.uw`; nothing else (there is no bare-name search across folders). `Err` names both places
/// it looked.
pub fn resolve_import(parts: &[&str], exists: &dyn Fn(&str) -> bool) -> Result<String, String> {
    let direct = import_target(parts)?;
    let legacy = format!("features/{direct}");
    for candidate in [&direct, &legacy] {
        if exists(candidate) {
            return Ok(candidate.clone());
        }
    }
    Err(format!("there is no {direct} (nor {legacy})"))
}

/// The files the build uses, in depth-first preorder from `main.uw` (ROADMAP D5k-c): `main.uw` first, then
/// each import in the order it is written, recursively (a file reached again keeps its first place), so
/// listeners run in import order rather than path order. When `main.uw` imports anything, only `main.uw` and
/// what it imports (and what those import, and so on) are built; every other file is reported as not imported.
/// With no `import` in `main.uw`, every project `.uw` file is built (projects written before imports) together
/// with the `lib/` files they import, starting from those files in the input (path-sorted) order — with no
/// written order to follow, that order is the deterministic tie-break for this legacy case. An import of a
/// missing file is an error either way. Returns the kept files and one warning per file left out (and, for a
/// project with no import at all, one warning that says how to add them).
pub fn imported_files(
    mut parsed: Vec<uw_core::ast::File>,
    shown: &dyn Fn(&str) -> String,
) -> Result<(Vec<uw_core::ast::File>, Vec<uw_core::Error>), Vec<String>> {
    let by_path: std::collections::BTreeMap<String, usize> =
        parsed.iter().enumerate().map(|(i, file)| (shown(&file.feature), i)).collect();
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    let mut edges: Vec<Vec<usize>> = vec![Vec::new(); parsed.len()];
    let mut edge_lines: Vec<Vec<u32>> = vec![Vec::new(); parsed.len()];
    let mut bindings: Vec<std::collections::BTreeMap<String, String>> =
        vec![std::collections::BTreeMap::new(); parsed.len()];
    for (i, file) in parsed.iter().enumerate() {
        for import in &file.imports {
            let dotted: Vec<&str> = import.path.parts.iter().map(|part| part.text.as_str()).collect();
            if dotted.first() == Some(&"std") {
                // C1.5: the standard library is lowered with every project; the import names one of its files
                let place = format!("{}:{}: import {}", shown(&file.feature), import.path.span.line, dotted.join("."));
                let std = uw_core::lower::std_sources();
                match dotted[1..] {
                    [name] if std.iter().any(|(std, _)| *std == name) => {
                        if let Some(own) = parsed.iter().find(|other| other.feature == name) {
                            errors.push(format!(
                                "{place}: {} has the same name, so `{name}.x` would not say which one; rename that file",
                                shown(&own.feature)
                            ));
                        } else if let Some(bound) = import.bound_name() {
                            bindings[i].insert(bound.to_owned(), name.to_owned());
                        }
                    }
                    _ => {
                        let names: Vec<String> = std.iter().map(|(name, _)| format!("std.{name}")).collect();
                        errors.push(format!("{place}: the standard library has no such file (it has {})", names.join(", ")));
                    }
                }
                continue;
            }
            let exists = |path: &str| by_path.contains_key(path);
            let wanted = match resolve_import(&dotted, &exists) {
                Ok(wanted) => wanted,
                Err(why) => {
                    errors.push(format!("{}:{}: import {}: {why}", shown(&file.feature), import.path.span.line, dotted.join(".")));
                    continue;
                }
            };
            // The root path is read first and `features/` is only a fallback: when both files exist,
            // say which one this import reaches so the other is never chosen by accident.
            if let Ok(direct) = import_target(&dotted) {
                let legacy = format!("features/{direct}");
                if by_path.contains_key(&direct) && by_path.contains_key(&legacy) {
                    warnings.push(uw_core::Error {
                        file: shown(&file.feature),
                        line: import.path.span.line,
                        message: format!(
                            "import {} reads {direct}; {legacy} has the same path and is not this import",
                            dotted.join(".")
                        ),
                        ..Default::default()
                    });
                }
            }
            if wanted == shown(&file.feature) {
                errors.push(format!("{}:{}: a file cannot import itself", shown(&file.feature), import.path.span.line));
                continue;
            }
            let target = by_path[&wanted];
            edges[i].push(target);
            edge_lines[i].push(import.path.span.line);
            if let Some(bound) = import.bound_name() {
                bindings[i].insert(bound.to_owned(), parsed[target].feature.clone());
            }
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    // Each file names its imports through the target's real feature (a path-derived one for colliding
    // same-stem files), so `stamina.MAX` reaches the right file even when two folders share a file name.
    for (file, map) in parsed.iter_mut().zip(bindings) {
        file.bindings = map;
    }
    // a file that imports itself through others (DIL_V1 §9: a cycle is an error)
    if let Some(cycle) = import_cycle(&edges) {
        let mut chain = Vec::new();
        for pair in cycle.windows(2) {
            let (from, to) = (pair[0], pair[1]);
            let line = edges[from]
                .iter()
                .position(|&target| target == to)
                .map_or(0, |k| edge_lines[from][k]);
            chain.push(format!("{}:{line}", shown(&parsed[from].feature)));
        }
        if let Some(&last) = cycle.last() {
            chain.push(shown(&parsed[last].feature));
        }
        return Err(vec![format!("imports go round in a circle: {}", chain.join(" → "))]);
    }
    let entry = parsed
        .iter()
        .find(|file| file.feature == "main")
        .map(|file| shown(&file.feature))
        .unwrap_or_else(|| "main.uw".to_owned());
    let main = parsed.iter().position(|file| file.feature == "main");
    let is_lib = |file: &uw_core::ast::File| shown(&file.feature).starts_with("lib/");
    let roots: Vec<usize> = match main.filter(|&m| !parsed[m].imports.is_empty()) {
        Some(main) => vec![main],
        None => {
            // a project written before imports: every project .uw file, and the lib/ files they import;
            // the roots keep the input order (read_project's path sort), the legacy deterministic tie-break
            let roots: Vec<usize> = (0..parsed.len()).filter(|&i| !is_lib(&parsed[i])).collect();
            let unimported: Vec<String> = parsed
                .iter()
                .filter(|f| f.feature != "main" && !is_lib(f))
                .map(|f| shown(&f.feature))
                .collect();
            if !unimported.is_empty() {
                warnings.push(uw_core::Error {
                    file: entry.clone(),
                    line: 0,
                    message: format!(
                        "{entry} imports nothing, so all {} project files are built; `uw fix imports` writes their `import` lines into {entry} (a file then runs only where it is imported)",
                        unimported.len()
                    ),
                    ..Default::default()
                });
            }
            roots
        }
    };
    // D5k-c: depth-first preorder from the roots — the entry file first, then each import in written order,
    // recursively, keeping only the first visit to a file reached more than once.
    let order = dfs_preorder(&roots, &edges);
    let mut keep = vec![false; parsed.len()];
    for &i in &order {
        keep[i] = true;
    }
    for (i, file) in parsed.iter().enumerate() {
        if !keep[i] {
            // C2.5 (U15): a listener in a file nobody imports never fires; say which, not only "not built"
            let listeners: Vec<u32> = file
                .items
                .iter()
                .filter_map(|item| match item {
                    uw_core::ast::Item::On { span, .. }
                    | uw_core::ast::Item::Every { span, .. } => Some(span.line),
                    _ => None,
                })
                .collect();
            let message = if listeners.is_empty() {
                format!("not built: {entry} does not import it (nor does any file it imports)")
            } else {
                let lines: Vec<String> = listeners.iter().map(u32::to_string).collect();
                format!(
                    "not built: {entry} does not import it (nor does any file it imports), so its {} listener(s) (`on`/`every`, line {}) never run; add `import` for it where it should run",
                    listeners.len(),
                    lines.join(", ")
                )
            };
            warnings.push(uw_core::Error { file: shown(&file.feature), line: 0, message, ..Default::default() });
        }
    }
    // An import in any file other than the entry file is there for the names it binds (`b.x`, `x.y`); if the file
    // never uses that name, say so. The entry file is skipped: its imports enable the imported files' listeners.
    for &i in &order {
        let file = &parsed[i];
        if file.feature == "main" {
            continue;
        }
        let (tokens, _, _) = uw_core::lex::lex(&shown(&file.feature), &file.source);
        for import in &file.imports {
            let Some(bound) = import.bound_name() else { continue };
            let used = tokens.windows(2).any(|pair| {
                matches!(&pair[0].tok, uw_core::lex::Tok::Word(word) if word == bound)
                    && matches!(pair[1].tok, uw_core::lex::Tok::Dot)
            });
            if used {
                continue;
            }
            let dotted: Vec<&str> = import.path.parts.iter().map(|part| part.text.as_str()).collect();
            let import_text = match &import.alias {
                Some(alias) => format!("import {} as {}", dotted.join("."), alias.text),
                None => format!("import {}", dotted.join(".")),
            };
            warnings.push(uw_core::Error {
                file: shown(&file.feature),
                line: import.path.span.line,
                message: format!(
                    "{import_text}: `{bound}` is never used in this file; remove the line, or keep it only if you want its listeners to run"
                ),
                ..Default::default()
            });
        }
    }
    // the kept files leave in preorder; every other file was reported (and dropped) above
    let mut slots: Vec<Option<uw_core::ast::File>> = parsed.into_iter().map(Some).collect();
    let kept: Vec<uw_core::ast::File> =
        order.into_iter().map(|i| slots[i].take().expect("preorder visits each kept file once")).collect();
    Ok((kept, warnings))
}

/// Depth-first preorder from `roots`: each root in order, then its imports in the order they are written
/// (`edges[i]` is built in that order), recursively, keeping only the first visit to a file. A file is
/// marked seen when first reached, before its imports are followed, so a cycle ends the walk instead of
/// looping (the caller reports a cycle as an error before this runs; the walk itself stays total).
fn dfs_preorder(roots: &[usize], edges: &[Vec<usize>]) -> Vec<usize> {
    let mut seen = vec![false; edges.len()];
    let mut order = Vec::new();
    // an explicit stack with roots and children pushed reversed gives the recursive preorder
    let mut stack: Vec<usize> = roots.iter().rev().copied().collect();
    while let Some(i) = stack.pop() {
        if seen[i] {
            continue;
        }
        seen[i] = true;
        order.push(i);
        stack.extend(edges[i].iter().rev().copied());
    }
    order
}

/// One import cycle (the files in order, the first again at the end), if there is one.
fn import_cycle(edges: &[Vec<usize>]) -> Option<Vec<usize>> {
    // 0 = not seen, 1 = on the current path, 2 = done
    fn visit(i: usize, edges: &[Vec<usize>], state: &mut [u8], path: &mut Vec<usize>) -> Option<Vec<usize>> {
        state[i] = 1;
        path.push(i);
        for &j in &edges[i] {
            if state[j] == 1 {
                let from = path.iter().position(|&k| k == j).unwrap_or(0);
                let mut cycle = path[from..].to_vec();
                cycle.push(j);
                return Some(cycle);
            }
            if state[j] == 0 {
                if let Some(cycle) = visit(j, edges, state, path) {
                    return Some(cycle);
                }
            }
        }
        path.pop();
        state[i] = 2;
        None
    }
    let mut state = vec![0u8; edges.len()];
    for i in 0..edges.len() {
        if state[i] == 0 {
            if let Some(cycle) = visit(i, edges, &mut state, &mut Vec::new()) {
                return Some(cycle);
            }
        }
    }
    None
}

/// The mod's name from its folder: lower case, anything but a letter or digit becomes `_`.
pub fn mod_name(dir: &Path) -> String {
    let raw = dir.file_name().and_then(|n| n.to_str()).unwrap_or("uw_mod");
    raw.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' }).collect()
}

/// One error (or warning) of a core project, with what is needed to point at it: the file as shown
/// (`features/x.uw`), the line, the byte range and the file's text. A message's first line is the error;
/// further lines are suggestions (`did you mean …`), printed as `help:` lines.
///
/// A problem also carries its diagnostic `code` and `severity` (SAL-A03, plan §4: one finding
/// type for the lowering, the parser, the build gate and `uw check`). Lowering/parser/plain
/// problems keep the historical code `"uw"` and error severity — their rendered frame stays the
/// plain `error: …` it always was — while a checker finding ([`Problem::from_checker_diag`])
/// carries the canonical long code (`E0302`, `W0303`, …) and the checker's own severity, so
/// its frame renders as `error[E0302]: …` / `warning[W0302]: …` exactly as the checker drew it.
#[derive(Debug, Clone, PartialEq)]
pub struct Problem {
    /// The file as shown, or `None` for a message that names no file (it may carry its own place).
    pub path: Option<String>,
    /// 1-based line; 0 when the error has no line.
    pub line: u32,
    pub message: String,
    pub help: Option<String>,
    /// Byte range in `text`, kept only when it lies on `line` of `text` (else the caret would lie).
    pub span: Option<(usize, usize)>,
    /// The file's text, shared by every problem of that file (one copy however many errors it has).
    pub text: Option<Arc<str>>,
    /// Canonical diagnostic code: a checker code (`E0302`, `W0303`, …) for checker findings,
    /// `"uw"` for lowering, parser and plain problems (the code `--json` always printed there).
    pub code: &'static str,
    /// Error or warning, as `uw check --json`'s `severity` field and the frame's leading word.
    pub severity: uw_diag::Severity,
}

impl Problem {
    /// A message that is printed as it is (`path:line: …` already inside, or no place at all).
    pub fn plain(message: String) -> Problem {
        Problem {
            path: None,
            line: 0,
            message,
            help: None,
            span: None,
            text: None,
            code: "uw",
            severity: uw_diag::Severity::Error,
        }
    }

    /// A [`Problem::plain`] that is a warning (a lowering warning: `--json` severity `warning`,
    /// code still `"uw"`), so callers no longer pass the severity beside the problem.
    pub fn warning(message: String) -> Problem {
        Problem { severity: uw_diag::Severity::Warning, ..Problem::plain(message) }
    }

    /// True when this problem fails a check/build (severity `error`).
    pub fn is_error(&self) -> bool {
        self.severity.is_error()
    }

    /// One finding of the core type/scale checker over `file` (the single checker loop,
    /// [`checker_problems`], is the only caller): the span and text ride along so `render`
    /// draws the checker's own frame and `columns` gives the editor exact positions.
    pub fn from_checker_diag(file: &uw_core::ast::File, text: &Arc<str>, diag: &uw_diag::Diagnostic) -> Problem {
        let src = uw_diag::SourceFile::new(file.path.as_str(), text.as_ref());
        let (line, _) = src.line_col(diag.span.start);
        Problem {
            path: Some(file.path.clone()),
            line: line as u32,
            message: diag.message.clone(),
            help: diag.help.clone(),
            span: Some((diag.span.start, diag.span.end)),
            text: Some(text.clone()),
            code: uw_core::error::canonical_code(diag.code),
            severity: diag.severity(),
        }
    }

    /// An error of the core lowering or parser; `shown` is its file as shown, `text` that file's text
    /// (`None` for a standard library file, which the project does not hold).
    pub fn from_error(error: &uw_core::Error, shown: String, text: Option<&Arc<str>>) -> Problem {
        let mut lines = error.message.lines();
        let message = lines.next().unwrap_or_default().trim_end().to_owned();
        // Continuation lines are the error's suggestions. Some core producers still write a
        // `help:` prefix on them; strip it here so the renderer's `= help:` is the only one.
        let help: Vec<&str> = lines
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(|line| line.strip_prefix("help:").map(str::trim_start).unwrap_or(line))
            .filter(|line| !line.is_empty())
            .collect();
        let span = match (error.span, text) {
            (Some((start, end)), Some(text))
                if error.line > 0
                    && start <= end
                    && end <= text.len()
                    && text.is_char_boundary(start)
                    && text.is_char_boundary(end)
                    && text[..start].matches('\n').count() + 1 == error.line as usize =>
            {
                Some((start, end))
            }
            _ => None,
        };
        let code = if error.code.is_empty() {
            "uw"
        } else {
            uw_core::error::canonical_code(error.code)
        };
        Problem {
            path: Some(shown),
            line: error.line,
            message,
            help: (!help.is_empty()).then(|| help.join("\n")),
            span,
            text: text.cloned(),
            code,
            severity: uw_diag::Severity::Error,
        }
    }

    /// `(line, column, end line, end column)`, 1-based, for an editor; the whole line when the range is unknown.
    pub fn columns(&self) -> (usize, usize, usize, usize) {
        let line = (self.line as usize).max(1);
        match (self.span, &self.text) {
            (Some((start, end)), Some(text)) => {
                let file = uw_diag::SourceFile::new("", text.as_ref());
                let (l, c) = file.line_col(start);
                let (el, ec) = file.line_col(end.max(start + 1).min(text.len()));
                // at least one column wide on one line; a range over lines keeps its own end
                (l, c, el, if el == l { ec.max(c + 1) } else { ec })
            }
            _ => (line, 1, line, 1000),
        }
    }

    /// The error as `uw build` prints it: `error: …`, `--> file:line:col`, the source line, `^^^` under
    /// the place and one `help:` line per suggestion (the `uw_diag` layout of the old front end).
    /// A catalogued finding carries its canonical code, so its frame is `error[E0302]: …` /
    /// `error[E0307]: …` / `warning[W0302]: …`; an uncatalogued problem (`code == "uw"`) keeps `error:`.
    pub fn render(&self) -> String {
        let Some(path) = &self.path else { return self.message.clone() };
        if let (Some((start, end)), Some(text)) = (self.span, &self.text) {
            let diag = uw_diag::Diagnostic {
                code: if self.code == "uw" { "" } else { self.code },
                message: self.message.clone(),
                span: uw_diag::Span { start, end },
                notes: Vec::new(),
                help: self.help.clone(),
            };
            return diag.render(&uw_diag::SourceFile::new(path.as_str(), text.as_ref()));
        }
        let word = self.severity.word();
        let label = if self.code == "uw" {
            word.to_owned()
        } else {
            format!("{word}[{}]", self.code)
        };
        let mut out = if self.line > 0 {
            format!("{label}: {}\n --> {path}:{}", self.message, self.line)
        } else {
            format!("{label}: {}\n --> {path}", self.message)
        };
        let gutter = self.line.to_string().len();
        let source = self.text.as_deref().and_then(|text| text.lines().nth((self.line as usize).checked_sub(1)?));
        if let Some(source) = source {
            out.push_str(&format!("\n{:gutter$} |\n{} | {}", "", self.line, source.trim_end()));
        }
        for help in self.help.iter().flat_map(|h| h.lines()) {
            out.push_str(&format!("\n   = help: {help}"));
        }
        out
    }
}

impl std::fmt::Display for Problem {
    /// One line, `features/x.uw:12: message` (warnings, logs).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.path {
            Some(path) if self.line > 0 => write!(f, "{path}:{}: {}", self.line, self.message),
            Some(path) => write!(f, "{path}: {}", self.message),
            None => f.write_str(&self.message),
        }
    }
}

/// One finding of the core type/scale checker in the shape the *legacy* checker path
/// (`crate::legacy_conv::check_sources_for_check`, which this lane does not touch) produces:
/// short code, pre-rendered frame, ready-made columns. Core projects no longer use this type —
/// the single checker loop ([`checker_problems`]) yields [`Problem`]s directly — but the legacy
/// build/check emission still consumes it, so it stays until `legacy_conv` migrates (K-item).
#[derive(Debug, Clone)]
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

/// THE single checker loop (SAL-A03, plan §4): the core type/scale checker's findings over
/// `parsed`, as [`Problem`]s carrying code + severity, in file order. This is the one place in
/// `uw_cli` that runs `check_file_with` over core files and converts a diagnostic — the build
/// gate ([`lower_project_gated`], over the kept files after [`imported_files`]) and `uw check`
/// ([`project_checker_problems`], over the same kept set) both consume exactly this loop, so
/// neither can drift from the other. Files the import filter left out are not checked (W9-16:
/// a file that is not built cannot fail the build, and `uw check` now says the same thing).
/// All findings ride along, `W3` included; suppression is the emitters' split
/// ([`problem_split`]), never this loop's.
pub(crate) fn checker_problems(parsed: &[uw_core::ast::File]) -> Vec<Problem> {
    let kit = uw_core::ty::KitData::embedded();
    let mut out = Vec::new();
    for file in parsed {
        let report = uw_core::check::check_file_with(file, kit);
        let text: Arc<str> = Arc::from(file.source.as_str());
        for d in &report.diagnostics {
            out.push(Problem::from_checker_diag(file, &text, d));
        }
    }
    out
}

/// The checker findings of the project in `dir`, for the read-only `uw check` (SAL-A03): the
/// same kept-file set and the same loop as the build gate ([`checker_problems`] over
/// [`imported_files`]' survivors), over a fresh parse. Guards so the checker never invents
/// errors of its own, exactly as the deleted `check.rs` loop behaved: a `read_project` failure
/// yields no findings (the lowering already reported it), a file that does not core-parse is
/// skipped (its parse error is already in the lowering's list), and when the import filter
/// itself refuses (a missing/cyclic import — the lowering reports that too) the survivors are
/// checked unfiltered rather than silencing the checker outright. Modules are not assigned
/// here (nothing is written, and the checker does not need the lock); the gated build assigns
/// them before its checker run, as before.
pub fn project_checker_problems(dir: &Path) -> Vec<Problem> {
    let files = match read_project(dir) {
        Ok(files) => files,
        Err(_) => return Vec::new(),
    };
    let shown = |feature: &str| -> String {
        files
            .iter()
            .find(|(f, _, _)| f == feature)
            .map_or_else(|| feature.to_owned(), |(_, path, _)| path.clone())
    };
    let parsed: Vec<uw_core::ast::File> = files
        .iter()
        .filter_map(|(feature, path, text)| uw_core::parse(feature, path, text).ok())
        .collect();
    let kept = match imported_files(parsed.clone(), &shown) {
        Ok((kept, _left_out)) => kept,
        Err(_) => parsed,
    };
    checker_problems(&kept)
}

/// Splits checker findings into (errors, shown warnings, suppressed `W3`s). The provisional
/// assumed-number note (`W3`, U15) is not shown per finding — the golden harness suppresses it the
/// same way (`crates/uw_core/tests/golden.rs`: hundreds in ordinary cases would bury the real
/// findings; the prior audit's alex/company baseline is 472/1695). Every other warning (today `W2`) is shown. Ratifying
/// or dropping `W3` is a checker decision, not this hook's (K-item in the lane report). The
/// suppression is still confessed to the user once, never per finding: see the `w3_suppressed_line`
/// in `build.rs` and the `emit_checker_problems` docs there.
pub(crate) fn core_diag_split(diags: &[CoreDiag]) -> (usize, usize, usize) {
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

/// What a gated lowering ([`lower_project_gated`]) additionally learned, beside the lowering
/// itself: the checker findings (warnings and suppressed `W3`s ride along for the build's
/// emission; checker errors never reach here — they are [`LowerProjectError::Checker`]), whether
/// locking the declared scales changed the lock, and whether the module table / the slot
/// placements changed it. `run` uses the two change flags (with its own relock-native removal)
/// to reproduce the two `wrote slots.lock` lines the old gate wrote separately (placements,
/// then scales).
/// [`problem_split`] is [`core_diag_split`] over [`Problem`]s: the same (errors, shown
/// warnings, suppressed `W3`s) triple, comparing the canonical code (`W0303`) the problem
/// carries. One split semantics for every emitter (the legacy `CoreDiag` split above stays
/// for `legacy_conv`'s shape until that migrates).
pub(crate) fn problem_split(problems: &[Problem]) -> (usize, usize, usize) {
    let mut errors = 0;
    let mut warnings = 0;
    let mut suppressed = 0;
    for p in problems {
        if p.severity.is_error() {
            errors += 1;
        } else if p.code == uw_core::error::W0303_ASSUMED_NUMBER {
            suppressed += 1;
        } else {
            warnings += 1;
        }
    }
    (errors, warnings, suppressed)
}

pub(crate) struct GatedLowering {
    pub lowered: Lowered,
    pub checker: Vec<Problem>,
    pub scale_changed: bool,
    pub modules_changed: bool,
    pub placements_changed: bool,
}

/// Why a gated lowering stopped. `Problems` is the ungated lowering's own failures (parse,
/// imports, modules, lowering); `Checker` carries every checker finding (the build prints them
/// and fails on the error count, exactly as the old `build.rs` gate did); `ScaleGuard` is the
/// save-break refusal of [`uw_core::check::lock_declared_scales`] as a coded `E0307` problem
/// (path `slots.lock`, no source span), with the findings computed before it (warnings the old
/// gate printed before the refusal stopped the build).
#[derive(Debug)]
pub(crate) enum LowerProjectError {
    Problems(Vec<Problem>),
    Checker(Vec<Problem>),
    ScaleGuard(Problem, Vec<Problem>),
}

/// Parses and lowers the project. Errors come back with their place and the file's text, so the
/// build can draw them (`Problem::render`) and `uw check --json` can give the editor exact columns.
///
/// This ungated entry is what the read-only callers keep (`report` and `flow_json` only lower;
/// `uw check` lowers through it and merges the checker in from [`project_checker_problems`]):
/// it writes nothing and runs neither the checker gate nor the scale lock. The build path uses
/// [`lower_project_gated`] (W9-16 K1), which shares this body and adds the gate before lowering,
/// so a checker error or a scale-guard refusal stops the build before `run` writes either lock
/// (atomicity). The checker itself is one loop ([`checker_problems`]) for both entries since
/// SAL-A03 — `check.rs`'s own loop is gone; what still differs is only *when* each caller runs
/// it (the gate pre-lowering over the kept files, `uw check` merged beside the lowering's own
/// problems) and that `uw check` shows checker findings even when the lowering failed, over a
/// fresh parse (see [`project_checker_problems`]' guards).
pub fn lower_project(dir: &Path, atlas: &Atlas, lock: &SlotLock, debug: bool) -> Result<Lowered, Vec<Problem>> {
    lower_project_inner(dir, atlas, lock, debug, false).map(|gated| gated.lowered).map_err(|err| match err {
        LowerProjectError::Problems(problems) => problems,
        LowerProjectError::Checker(_) | LowerProjectError::ScaleGuard(..) => {
            unreachable!("the ungated lowering never runs the checker/scale gate")
        }
    })
}

/// [`lower_project`] with the build's checker + scale-lock gate inside the lowering, before
/// `lower_with` and before anything is written (W9-16 K1): the checker runs over the kept files
/// ([`checker_problems`], the one loop `uw check` shares); an E-finding aborts as [`LowerProjectError::Checker`]; then every
/// declared field's scale is locked into the in-memory lock clone
/// ([`uw_core::check::lock_declared_scales`]), so a save-break refusal aborts as
/// [`LowerProjectError::ScaleGuard`] with the lock on disk untouched — `run` has not written
/// `flows.lock` or `slots.lock` yet at this point, which is exactly the atomicity the old
/// `build.rs` gate (after those writes) could not give. On success the lowered `slot_lock`
/// already carries the `[scale]` entries, so the build's single `slots.lock` write lands them.
pub(crate) fn lower_project_gated(
    dir: &Path,
    atlas: &Atlas,
    lock: &SlotLock,
    debug: bool,
) -> Result<GatedLowering, LowerProjectError> {
    lower_project_inner(dir, atlas, lock, debug, true)
}

fn lower_project_inner(
    dir: &Path,
    atlas: &Atlas,
    lock: &SlotLock,
    debug: bool,
    gated: bool,
) -> Result<GatedLowering, LowerProjectError> {
    let (files, read_warnings) =
        read_project_with_warnings(dir).map_err(|e| LowerProjectError::Problems(vec![Problem::plain(e)]))?;
    let shared: Vec<Arc<str>> = files.iter().map(|(_, _, text)| Arc::from(text.as_str())).collect();
    let shown = |feature: &str| -> String {
        files
            .iter()
            .find(|(f, _, _)| f == feature)
            .map_or_else(|| feature.to_owned(), |(_, path, _)| path.clone())
    };
    // The text of a file named by its feature (lowering) or by its shown path (parser).
    let text_of = |name: &str| -> Option<&Arc<str>> {
        files.iter().position(|(f, path, _)| f == name || path == name).map(|i| &shared[i])
    };
    let mut parsed = Vec::new();
    let mut errors = Vec::new();
    for ((feature, path, text), shared) in files.iter().zip(&shared) {
        match crate::debug_counters::global_measure(crate::debug_counters::Phase::Parse, text.len() as u64, || {
            uw_core::parse(feature, path, text)
        }) {
            Ok(file) => parsed.push(file),
            Err(errs) => errors.extend(errs.iter().map(|e| Problem::from_error(e, path.clone(), Some(shared)))),
        }
    }
    if !errors.is_empty() {
        return Err(LowerProjectError::Problems(errors));
    }
    let every_path: Vec<String> = files.iter().map(|(_, path, _)| path.clone()).collect();
    let (mut parsed, mut left_out) = imported_files(parsed, &shown).map_err(|errs| {
        LowerProjectError::Problems(errs.into_iter().map(Problem::plain).collect::<Vec<_>>())
    })?;
    left_out.extend(read_warnings);
    // The empty base (SAL-C11/C13): a bare `native()` wrap/copy has no Native body to keep,
    // and unwritten channeled `game_*` hooks emit W2 warnings in both `uw check` and `uw build`.
    let empty_base = crate::core_build_empty::base_of(dir)
        .unwrap_or(crate::core_build_empty::Base::Native)
        == crate::core_build_empty::Base::Empty;
    if empty_base {
        let problems = crate::core_build_native_empty::native_call_problems(&parsed);
        if !problems.is_empty() {
            return Err(LowerProjectError::Problems(problems));
        }
    }
    let mut lock = lock.clone();
    let incoming_lock = lock.clone();
    // a lock from before `[modules]` does not list the files it was built from: the last build's source map does
    let built_before = if lock.is_legacy() { sourcemap_files(&sourcemap_path(dir, &mod_name(dir))) } else { Vec::new() };
    assign_modules(&mut parsed, &every_path, &built_before, &mut lock).map_err(|errs| {
        LowerProjectError::Problems(
            errs.into_iter()
                .map(|(path, message)| {
                    Problem::from_error(
                        &uw_core::Error { file: path.clone(), message, ..Default::default() },
                        path.clone(),
                        text_of(&path),
                    )
                })
                .collect::<Vec<_>>(),
        )
    })?;
    let modules_changed = lock != incoming_lock;
    // The build gate (W9-16 K1), in memory only: checker first, then the declared scales into
    // the lock clone. Either refusal returns before `lower_with` — and `run` writes no lock
    // before this returns `Ok`, so a refusal leaves `slots.lock`/`flows.lock` byte-for-byte.
    let mut checker = Vec::new();
    let mut scale_changed = false;
    if gated {
        checker = crate::debug_counters::global_measure(crate::debug_counters::Phase::Check, 0, || {
            checker_problems(&parsed)
        });
        if checker.iter().any(|d| d.is_error()) {
            return Err(LowerProjectError::Checker(checker));
        }
        let before_scales = lock.clone();
        let refs: Vec<_> = parsed.iter().collect();
        if let Err(err) = uw_core::check::lock_declared_scales(&mut lock, &refs) {
            let problem = Problem::from_error(&err, err.file.clone(), None);
            return Err(LowerProjectError::ScaleGuard(problem, checker));
        }
        scale_changed = lock != before_scales;
    }
    let pre_lowering_lock = lock.clone();
    let mut data =
        CoreData::builtin().map_err(|e| LowerProjectError::Problems(vec![Problem::plain(e.to_string())]))?;
    // D6: declaration-time fid allocation reads the flows lock from the build folder, so a
    // flow keeps its number (and handle) across builds. A corrupt lock stops the build here;
    // a missing one is a first build (the relay guard in `update_flows_lock` still protects
    // an existing staging folder whose lock was deleted).
    let flows_path = dir.join(FLOWS_LOCK_FILE);
    match fs::read_to_string(&flows_path) {
        Ok(text) => {
            data.flows_lock = uw_core::flows_lock::FlowsLock::parse(&text)
                .map_err(|e| LowerProjectError::Problems(vec![Problem::plain(e)]))?;
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => {
            return Err(LowerProjectError::Problems(vec![Problem::plain(format!("{}: {e}", flows_path.display()))]));
        }
    }
    // The outcome form keeps the lowering's warnings beside its errors: a failure carries
    // both (warnings as warning-severity problems), so `uw check` never loses them.
    let mut lowered = lower_with_outcome(&parsed, atlas, &data, &lock, LowerOptions { debug, ..Default::default() }).map_err(|failure| {
        let mut problems: Vec<Problem> =
            failure.errors.iter().map(|e| Problem::from_error(e, shown(&e.file), text_of(&e.file))).collect();
        problems.extend(failure.warnings.iter().map(|e| {
            let mut problem = Problem::from_error(e, shown(&e.file), text_of(&e.file));
            problem.severity = uw_diag::Severity::Warning;
            problem
        }));
        LowerProjectError::Problems(problems)
    })?;
    lowered.warnings.extend(left_out);
    if empty_base {
        match crate::core_build_native_empty::check_empty_base_hooks(&lowered) {
            Ok(report) => lowered
                .warnings
                .extend(report.warning_lines().into_iter().map(|message| uw_core::Error {
                    file: String::new(),
                    message,
                    ..Default::default()
                })),
            Err(errors) => {
                return Err(LowerProjectError::Problems(
                    errors.into_iter().map(Problem::plain).collect::<Vec<_>>(),
                ));
            }
        }
    }
    let placements_changed = lowered.slot_lock != pre_lowering_lock;
    Ok(GatedLowering { lowered, checker, scale_changed, modules_changed, placements_changed })
}

/// The engine-name part of a project file by its place (C1.2k): `features/sistemler/stamina.uw` →
/// `sistemler_stamina`, `lib/sight.uw` → `lib_sight`, `features/mill.uw` → `mill`, `main.uw` → `main`.
pub fn module_part(path: &str) -> String {
    let path = path.strip_suffix(".uw").unwrap_or(path);
    path.strip_prefix("features/").unwrap_or(path).replace('/', "_")
}

/// The file name of a shown path without `.uw` (`features/a/x.uw` → `x`): the name code uses for the file.
fn stem_of(path: &str) -> &str {
    let path = path.strip_suffix(".uw").unwrap_or(path);
    path.rsplit('/').next().unwrap_or(path)
}

/// Gives every built file its engine-name part (C1.2k, C1.4) and keeps it in `lock`: the part `slots.lock` has
/// for the file; for a file built before `[modules]` existed, its file name (what it was built with); else
/// its place ([`module_part`]). A file that is not in the lock while a kept file of the same name is gone was
/// moved: its saved names would change, so that is an error pointing at `uw rename module`. `every_path` is
/// every project file, built or not; `built_before` the files the last build was made from, when known (its
/// source map: only read for a lock from before `[modules]`). Errors are (file as shown, message).
pub fn assign_modules(
    parsed: &mut [uw_core::ast::File],
    every_path: &[String],
    built_before: &[String],
    lock: &mut SlotLock,
) -> Result<(), Vec<(String, String)>> {
    // a lock from before `[modules]` is about to be given the table: a file renamed by hand first would be
    // written into it under its new name, so its saved names would change without a word
    let renamed = legacy_renames(lock, every_path, built_before);
    if !renamed.is_empty() {
        return Err(renamed);
    }
    let mut errors = Vec::new();
    // a lock written before `[modules]`: every project file keeps its file name, built now or later
    keep_legacy_names(lock, every_path);
    // kept files that are no longer in the project: a new file may be one of them moved (or renamed)
    let gone: Vec<(String, String)> = lock
        .modules()
        .filter(|(old, _)| !every_path.iter().any(|p| p == old))
        .map(|(old, part)| (old.to_owned(), part.to_owned()))
        .collect();
    for file in parsed.iter_mut() {
        let path = file.path.clone();
        if let Some(part) = lock.module(&path) {
            file.module = part.to_owned();
            continue;
        }
        // the gone file of the same name first, else any gone file: a new file while a built one is gone may
        // be that file moved under another name, and only the modder knows
        let candidate = gone.iter().find(|(old, _)| stem_of(old) == stem_of(&path)).or(gone.first());
        if let Some((old, part)) = candidate {
            errors.push((
                path.clone(),
                format!(
                    "this file is new while {old}, built before, is gone (its saved names are `uw_{part}_…`); if this is that file moved or renamed, it would get new names and saved games would lose its values\n  run `uw rename module {old} {path}` to keep its names\n  or, if {old} was deleted on purpose (its saved values are lost), delete the line \"{old}\" under [modules] in slots.lock"
                ),
            ));
            continue;
        }
        // A colliding same-stem file already carries its unique path-derived feature (with any `_2` suffix
        // from `read_project`), so its engine-name part follows that feature and never duplicates a module.
        let part = if file.feature != stem_of(&path) { file.feature.clone() } else { module_part(&path) };
        lock.set_module(&path, &part);
        file.module = part;
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

/// The kept names (`slots.lock` lines) that carry the engine-name part of the file that made them:
/// `uwlist_<part>_<name>` (a list), `uwtext_<part>_<name>` (a text's hidden troop), `uwclass_<part>_…` (a class).
const PART_PREFIXES: [&str; 3] = ["uwlist_", "uwtext_", "uwclass_"];

/// True when the kept name `name` was made by the file whose engine-name part is `part`.
fn carries_part(name: &str, part: &str) -> bool {
    PART_PREFIXES
        .iter()
        .any(|prefix| name.strip_prefix(prefix).and_then(|rest| rest.strip_prefix(part)).is_some_and(|rest| rest.starts_with('_')))
}

/// The part a kept name belongs to, chosen among the parts the project accounts for (a file here now, a
/// standard-library file). A file name may hold `_`, so `uwlist_a_b_items` fits both `a` (a list named
/// `b_items`) and `a_b` (a list named `items`); the longest fitting part wins, so `features/a_b.uw`'s
/// names are never read as `features/a.uw`'s. No fitting part means the name belongs to a file the lock
/// remembers and the project lost (that is what asks the modder, never a silent guess).
fn kept_owner<'a>(name: &str, parts: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    parts.into_iter().filter(|part| carries_part(name, part)).max_by_key(|part| part.len())
}

/// The files of a project in `slots.lock` text, each under its file name: what a lock from before `[modules]`
/// gave them, so pasting it keeps every file's names.
fn legacy_modules_block(every_path: &[String]) -> String {
    let mut lock = SlotLock::new();
    for path in every_path {
        lock.set_module(path, stem_of(path));
    }
    let text = lock.to_text();
    text[text.find("[modules]").unwrap_or(0)..].trim_end().to_owned()
}

/// For a lock written before `[modules]` (files were built under their file name, `uw_<file name>_…`): the
/// files that may be a built file renamed by hand. A file is gone when the last build's source map
/// (`built_before`) names it, or when a kept name carries a file name no project file has now (and no standard
/// library file); then every file the lock and the source map do not know may be it. A file moved to another
/// folder under the same file name keeps its names (they are its file name) and is not asked about.
fn legacy_renames(lock: &SlotLock, every_path: &[String], built_before: &[String]) -> Vec<(String, String)> {
    if !lock.is_legacy() {
        return Vec::new();
    }
    let std_names: Vec<&str> = uw_core::lower::std_sources().iter().map(|(name, _)| *name).collect();
    let has_stem = |stem: &str| every_path.iter().any(|p| stem_of(p) == stem) || std_names.contains(&stem);
    let gone: Vec<&String> =
        built_before.iter().filter(|old| !every_path.contains(old) && !has_stem(stem_of(old))).collect();
    // A part the project still answers for: a file here now, a standard-library file, or a file the last
    // build was made from. Without the last one, `uwlist_a_b_items` would be given to `features/a.uw` and
    // the loss of `features/a_b.uw` (renamed by hand) would go unsaid.
    let parts: Vec<&str> = every_path
        .iter()
        .map(|p| stem_of(p))
        .chain(built_before.iter().map(|p| stem_of(p)))
        .chain(std_names.iter().copied())
        .collect();
    let orphan = lock.fields().map(|(_, name, _)| name).find(|name| {
        PART_PREFIXES.iter().any(|prefix| name.starts_with(prefix)) && kept_owner(name, parts.iter().copied()).is_none()
    });
    if gone.is_empty() && orphan.is_none() {
        return Vec::new();
    }
    let known = |path: &str| {
        built_before.iter().any(|old| old == path)
            || lock.fields().any(|(_, name, _)| kept_owner(name, parts.iter().copied()) == Some(stem_of(path)))
    };
    let (what, old) = match (gone.as_slice(), orphan) {
        ([old], _) => (format!("{old}, built before, is gone"), old.to_string()),
        // several gone files: only the modder knows which one this was
        ([_, _, ..], _) => (
            format!("{} (built before) are gone", gone.iter().map(|g| g.as_str()).collect::<Vec<_>>().join(", ")),
            "<the one this file was>".to_owned(),
        ),
        ([], Some(name)) => (
            format!("{LOCK_FILE} keeps `{name}` of a file no project file is named for now"),
            "<its old file name>.uw".to_owned(),
        ),
        ([], None) => return Vec::new(),
    };
    let block = legacy_modules_block(every_path);
    every_path
        .iter()
        .filter(|path| every_path.first().map(String::as_str) != Some(path.as_str()) && !known(path))
        .map(|path| {
            (
                path.clone(),
                format!(
                    "this file is new while {what} ({LOCK_FILE} was written before its [modules] table); if this is that file renamed, it would get new names and saved games would lose its values\n  run `uw rename module {old} {path}` to keep its names\n  or, if this file is really new (the other one was deleted on purpose), add these lines at the end of {LOCK_FILE}:\n{block}"
                ),
            )
        })
        .collect()
}

/// The project files (as shown) the last finished build was made from, by its source map; none when there is
/// no readable map.
fn sourcemap_files(map: &Path) -> Vec<String> {
    let Ok(text) = fs::read_to_string(map) else {
        return Vec::new();
    };
    let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) else {
        return Vec::new();
    };
    let mut files: Vec<String> = json["scripts"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|script| script["file"].as_str())
        .filter(|file| is_project_source_path(file))
        .map(str::to_owned)
        .collect();
    files.sort();
    files.dedup();
    files
}

/// True for a source-map file path that names a project `.uw` file (at the root or in any folder):
/// `std/` belongs to the standard library, and absolute or `..` paths are not project files.
fn is_project_source_path(file: &str) -> bool {
    if !file.ends_with(".uw") {
        return false;
    }
    let normalized = file.replace('\\', "/");
    if normalized.starts_with('/') || (normalized.len() >= 2 && normalized.as_bytes()[1] == b':') {
        return false;
    }
    if normalized.starts_with("std/") || normalized.split('/').any(|part| part == "..") {
        return false;
    }
    true
}

/// For a lock written before `[modules]`: records every project file under its file name (what it was built
/// with), so writing the table does not give any file, built now or not, other names.
fn keep_legacy_names(lock: &mut SlotLock, every_path: &[String]) {
    if lock.is_legacy() {
        for path in every_path {
            if lock.module(path).is_none() {
                lock.set_module(path, stem_of(path));
            }
        }
    }
}

/// Writes a file that must not exist yet (`create_new`): a file or link already at `path` is never followed
/// or written through. A failed write removes what it made.
fn write_new_file(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut file = fs::OpenOptions::new().write(true).create_new(true).open(path)?;
    if let Err(e) = file.write_all(bytes).and_then(|()| file.sync_all()) {
        drop(file);
        let _ = fs::remove_file(path);
        return Err(e);
    }
    Ok(())
}

/// Moves a file to `to` only when nothing is there, in one step the file system itself checks at the
/// moment of the move (a file made at `to` after any earlier look is never replaced): the operating
/// system's "move without replacing" call (`MoveFileExW` without `MOVEFILE_REPLACE_EXISTING` on
/// Windows, `renameat2(RENAME_NOREPLACE)` on Linux). One step means no window in which the old name is
/// gone while the new one is not yet complete. Where that call is not there (older kernels, another
/// file system), a hard link at `to` (fails when `to` exists), else a `create_new` copy, then the old
/// name is removed. If the old name cannot be removed, the new one is taken away again so the file
/// stays where it was.
fn move_no_replace(from: &Path, to: &Path) -> std::io::Result<()> {
    match os::move_no_replace(from, to) {
        Ok(()) => return Ok(()),
        // `to` is taken: report that, never fall through to a copy
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => return Err(e),
        // the call is not there on this system: the fallback below moves the file
        Err(_) => {}
    }
    if fs::hard_link(from, to).is_err() {
        if to.symlink_metadata().is_ok() {
            return Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, format!("{} exists", to.display())));
        }
        let bytes = fs::read(from)?;
        write_new_file(to, &bytes)?;
    }
    // a file saved at `from` meanwhile (an editor replacing it) is never removed: the old name goes only while
    // it still holds what `to` holds, so removing it loses nothing; otherwise both files stay
    let same = matches!((fs::read(from), fs::read(to)), (Ok(a), Ok(b)) if a == b);
    if !same {
        return Err(std::io::Error::other(format!(
            "{} changed while it was moved; both {} and {} are kept",
            from.display(),
            from.display(),
            to.display()
        )));
    }
    if let Err(e) = fs::remove_file(from) {
        let _ = fs::remove_file(to);
        return Err(e);
    }
    Ok(())
}

/// The one-step "move without replacing" of the operating system; [`std::io::ErrorKind::Unsupported`]
/// when this system has no such call (the caller then uses the copy fallback).
mod os {
    use std::path::Path;

    /// No `MOVEFILE_REPLACE_EXISTING`: a file at `new` makes the call fail instead of being replaced.
    #[cfg(windows)]
    pub(super) fn move_no_replace(from: &Path, to: &Path) -> std::io::Result<()> {
        use std::os::windows::ffi::OsStrExt;
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn MoveFileExW(existing: *const u16, new: *const u16, flags: u32) -> i32;
        }
        let wide = |path: &Path| path.as_os_str().encode_wide().chain(std::iter::once(0)).collect::<Vec<u16>>();
        // SAFETY: both pointers are NUL-terminated copies that live until the call returns.
        match unsafe { MoveFileExW(wide(from).as_ptr(), wide(to).as_ptr(), 0) } {
            0 => Err(std::io::Error::last_os_error()),
            _ => Ok(()),
        }
    }

    #[cfg(target_os = "linux")]
    pub(super) fn move_no_replace(from: &Path, to: &Path) -> std::io::Result<()> {
        use std::ffi::CString;
        use std::os::unix::ffi::OsStrExt;
        #[link(name = "c")]
        unsafe extern "C" {
            fn renameat2(old_dir: i32, old: *const i8, new_dir: i32, new: *const i8, flags: u32) -> i32;
        }
        const AT_FDCWD: i32 = -100;
        const RENAME_NOREPLACE: u32 = 1;
        let path = |path: &Path| {
            CString::new(path.as_os_str().as_bytes())
                .map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidInput, format!("{}: a NUL byte", path.display())))
        };
        let (from, to) = (path(from)?, path(to)?);
        // SAFETY: both C strings are NUL-terminated and live until the call returns.
        match unsafe { renameat2(AT_FDCWD, from.as_ptr(), AT_FDCWD, to.as_ptr(), RENAME_NOREPLACE) } {
            0 => Ok(()),
            _ => {
                let error = std::io::Error::last_os_error();
                // ENOSYS/EINVAL: an older kernel or a file system without the flag; the caller copies instead
                match error.raw_os_error() {
                    Some(38 | 22) => Err(std::io::Error::from(std::io::ErrorKind::Unsupported)),
                    _ => Err(error),
                }
            }
        }
    }

    #[cfg(not(any(windows, target_os = "linux")))]
    pub(super) fn move_no_replace(_from: &Path, _to: &Path) -> std::io::Result<()> {
        Err(std::io::Error::from(std::io::ErrorKind::Unsupported))
    }
}

/// One project file whose import lines change in `uw rename module`: the original text and the staged
/// new text, written to `temp` before anything is replaced.
struct ImportEdit {
    shown: String,
    path: PathBuf,
    original: String,
    updated: String,
    temp: PathBuf,
    applied: bool,
}

/// The temporary file an import rewrite is staged in (beside the original, so the final rename is atomic).
fn rename_temp(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(".uw-rename-new");
    PathBuf::from(name)
}

/// Rewrites every import in `text` that resolves to `old` so it names `new_dotted`; `None` when no
/// import names `old`. Only the dotted path span changes, plus ` as <old bound>` when an import without
/// `as` would otherwise bind a different name. Everything else (comments, line order, BOM, CRLF) stays
/// byte-for-byte.
fn rewrite_import_lines(
    feature: &str,
    shown: &str,
    text: &str,
    old: &str,
    new_dotted: &str,
    every_path: &[String],
) -> Result<Option<String>, String> {
    let parsed = uw_core::parse(feature, shown, text).map_err(|errors| {
        let first = errors
            .first()
            .map(|e| format!("{}:{}: {}", shown, e.line, e.message))
            .unwrap_or_else(|| shown.to_owned());
        format!("{first}; nothing was changed")
    })?;
    let exists = |path: &str| every_path.iter().any(|p| p == path);
    let new_bound = new_dotted.rsplit('.').next().unwrap_or(new_dotted);
    let mut edits: Vec<(usize, usize, String)> = Vec::new();
    for import in &parsed.imports {
        let parts: Vec<&str> = import.path.parts.iter().map(|part| part.text.as_str()).collect();
        if resolve_import(&parts, &exists).ok().as_deref() != Some(old) {
            continue;
        }
        let replacement = match &import.alias {
            Some(_) => new_dotted.to_owned(),
            None => {
                let old_bound = import.bound_name().unwrap_or("");
                if old_bound == new_bound {
                    new_dotted.to_owned()
                } else {
                    format!("{new_dotted} as {old_bound}")
                }
            }
        };
        let (start, end) = (import.path.span.start, import.path.span.end);
        if start > end || end > text.len() || !text.is_char_boundary(start) || !text.is_char_boundary(end) {
            return Err(format!("{shown}: an import line has a span outside the file; nothing was changed"));
        }
        edits.push((start, end, replacement));
    }
    if edits.is_empty() {
        return Ok(None);
    }
    edits.sort_by_key(|(start, _, _)| *start);
    for pair in edits.windows(2) {
        if pair[0].1 > pair[1].0 {
            return Err(format!("{shown}: two import lines overlap; nothing was changed"));
        }
    }
    let mut out = text.to_owned();
    for (start, end, replacement) in edits.into_iter().rev() {
        out.replace_range(start..end, &replacement);
    }
    if let Err(errors) = uw_core::parse(feature, shown, &out) {
        let first = errors
            .first()
            .map(|e| format!("{}:{}: {}", shown, e.line, e.message))
            .unwrap_or_else(|| shown.to_owned());
        return Err(format!("{shown}: rewriting its import line would not parse: {first}; nothing was changed"));
    }
    Ok(Some(out))
}

/// Puts the original text of one applied import edit back (new temp beside it, then rename over it).
fn restore_import_edit(edit: &ImportEdit) -> Result<(), String> {
    write_new_file(&edit.temp, edit.original.as_bytes())
        .map_err(|e| format!("{}: could not write the original text back ({e})", edit.path.display()))?;
    fs::rename(&edit.temp, &edit.path).map_err(|e| {
        format!(
            "{}: could not move the original text back ({e}); it is kept at {}",
            edit.path.display(),
            edit.temp.display()
        )
    })
}

/// Puts back every import file already replaced, newest first, and removes staged files never applied.
/// A failed restore leaves its backup at the edit's temp path (reported in the returned errors).
fn rollback_import_edits(edits: &mut [ImportEdit]) -> Vec<String> {
    let mut errors = Vec::new();
    for edit in edits.iter_mut().rev() {
        if !edit.applied {
            continue;
        }
        match restore_import_edit(edit) {
            Ok(()) => edit.applied = false,
            Err(message) => errors.push(message),
        }
    }
    for edit in edits.iter() {
        if !edit.applied {
            let _ = fs::remove_file(&edit.temp);
        }
    }
    errors
}

/// Creates the missing parent folders of `to` one at a time and returns the folders it made (parent
/// first), so a rolled-back rename can remove them again.
fn create_parent_dirs(to: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut missing = Vec::new();
    let mut current = to.parent();
    while let Some(dir) = current {
        if dir.as_os_str().is_empty() || dir.exists() {
            break;
        }
        missing.push(dir.to_path_buf());
        current = dir.parent();
    }
    let mut created = Vec::new();
    for dir in missing.into_iter().rev() {
        match fs::create_dir(&dir) {
            Ok(()) => created.push(dir),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => {
                for made in created.iter().rev() {
                    let _ = fs::remove_dir(made);
                }
                return Err(e);
            }
        }
    }
    Ok(created)
}

fn remove_created_dirs(created: &[PathBuf]) {
    for dir in created.iter().rev() {
        let _ = fs::remove_dir(dir);
    }
}

/// `uw rename module <old.uw> <new.uw>` (C1.4): moves a project file to another place keeping its engine
/// names, and updates every project file's import of it (`import old.path` → `import new.path`, adding
/// `as <old bound>` when an unaliased import's bound name would change). The file is moved when it is still
/// at `old` (never over another file); when it was moved already, only `slots.lock` and the import lines
/// change. All new contents are staged first; a failure leaves the project as it was. Returns what was
/// done, for printing.
pub fn rename_module(dir: &Path, old: &str, new: &str) -> Result<String, String> {
    let (old, new) = (old.replace('\\', "/"), new.replace('\\', "/"));
    for path in [&old, &new] {
        let relative = !path.starts_with('/')
            && !path.contains(':')
            && !path.split('/').any(|part| part.is_empty() || part == ".." || part == ".");
        if !relative || !path.ends_with(".uw") {
            return Err(format!("{path}: name a project file as shown in messages, like a/x.uw or lib/x.uw"));
        }
    }
    // The lock covers reading `slots.lock` and the project up to the last write: a second run of this
    // project would otherwise read the same lock and the second one's write would drop the first one's
    // record (the file would move twice, and one move's names would be lost).
    let _lock = crate::rename::ProjectLock::hold(dir)?;
    let lock_path = dir.join(LOCK_FILE);
    let text = fs::read_to_string(&lock_path)
        .map_err(|_| format!("{LOCK_FILE} is missing: the project was never built, so just move the file"))?;
    let mut lock = SlotLock::parse(&text)?;
    let project_files = read_project(dir)?;
    let every_path: Vec<String> = project_files.iter().map(|(_, path, _)| path.clone()).collect();
    if lock.is_legacy() {
        // writing the table settles every file's name: when another file still looks renamed by hand, it would
        // be written under its new name, so the table is written by hand once instead (all renames at a time)
        let as_before: Vec<String> =
            every_path.iter().map(|p| if *p == new { old.clone() } else { p.clone() }).collect();
        let built_before = sourcemap_files(&sourcemap_path(dir, &mod_name(dir)));
        let others: Vec<String> =
            legacy_renames(&lock, &as_before, &built_before).into_iter().map(|(path, _)| path).collect();
        if !others.is_empty() {
            return Err(format!(
                "{} also look renamed by hand; {LOCK_FILE} was written before its [modules] table, so give every file its old name at once: add these lines at the end of {LOCK_FILE} and, for each renamed file, write its old file name on the right (the name its saved values have)\n{}\nnothing was changed",
                others.join(", "),
                legacy_modules_block(&every_path)
            ));
        }
    }
    // a lock written before `[modules]`: the other files keep their file names once the table is written
    let legacy_old = lock.is_legacy() && lock.module(&old).is_none();
    keep_legacy_names(&mut lock, &every_path);
    if legacy_old && lock.module(&old).is_none() {
        lock.set_module(&old, stem_of(&old)); // moved by hand already: it was built under its file name
    }
    if lock.module(&new).is_some() && every_path.contains(&new) && legacy_old {
        lock.remove_module(&new); // recorded just now from the moved file itself, not built under that name
    }
    if lock.module(&new).is_some() {
        return Err(format!("{new} is already in {LOCK_FILE}; pick another place"));
    }
    let part = match lock.module(&old) {
        Some(part) => part.to_owned(),
        None => return Err(format!("{old} is not in {LOCK_FILE}: it was never built, so just move the file")),
    };
    // code names a file by its file name: another file of that name would make `name.x` say two files
    if let Some(other) = every_path.iter().find(|p| **p != old && **p != new && stem_of(p) == stem_of(&new)) {
        return Err(format!("{other} already has the file name '{}'; pick another name; nothing was changed", stem_of(&new)));
    }
    let (from, to) = (dir.join(&old), dir.join(&new));
    let moved = match (from.is_file(), to.exists()) {
        (true, false) => true,
        // moved by hand already: `new` must be the project file itself, not a folder or another kind of file
        (false, true) if every_path.contains(&new) && to.is_file() => false,
        (false, true) => return Err(format!("{new} is not a project .uw file; nothing was changed")),
        (true, true) => return Err(format!("both {old} and {new} exist; nothing was changed")),
        (false, false) => return Err(format!("neither {old} nor {new} exists; nothing was changed")),
    };
    let new_dotted = new.strip_suffix(".uw").unwrap_or(&new).replace('/', ".");
    let mut import_edits: Vec<ImportEdit> = Vec::new();
    for (feature, shown, text) in &project_files {
        if shown.as_str() == old || shown.as_str() == new {
            continue;
        }
        let Some(updated) =
            rewrite_import_lines(feature, shown, text, &old, &new_dotted, &every_path)?
        else {
            continue;
        };
        let path = dir.join(shown);
        let temp = rename_temp(&path);
        import_edits.push(ImportEdit {
            shown: shown.clone(),
            path,
            original: text.clone(),
            updated,
            temp,
            applied: false,
        });
    }
    lock.remove_module(&old);
    lock.set_module(&new, &part);
    // Prepare everything before touching the project: the new lock beside the old one and each rewritten
    // import file beside its original (files only this run made: never ones found there).
    let fresh = dir.join(format!("{LOCK_FILE}.new"));
    let remove_staged = |fresh: &Path, edits: &[ImportEdit]| {
        let _ = fs::remove_file(fresh);
        for edit in edits {
            let _ = fs::remove_file(&edit.temp);
        }
    };
    write_new_file(&fresh, lock.to_text().as_bytes()).map_err(|e| {
        format!("{}: {e} (remove it if an earlier run left it); nothing was changed", fresh.display())
    })?;
    for edit in &import_edits {
        if let Err(e) = write_new_file(&edit.temp, edit.updated.as_bytes()) {
            remove_staged(&fresh, &import_edits);
            return Err(format!(
                "{}: {e} (remove it if an earlier run left it); nothing was changed",
                edit.temp.display()
            ));
        }
    }
    let mut created_dirs = Vec::new();
    if moved {
        let made = create_parent_dirs(&to).and_then(|dirs| {
            created_dirs = dirs;
            move_no_replace(&from, &to)
        });
        if let Err(e) = made {
            remove_staged(&fresh, &import_edits);
            remove_created_dirs(&created_dirs);
            return Err(format!("{old} -> {new}: {e}; {LOCK_FILE} and the import lines were not changed"));
        }
    }
    let mut apply_failure: Option<(String, String)> = None;
    for edit in &mut import_edits {
        match fs::rename(&edit.temp, &edit.path) {
            Ok(()) => edit.applied = true,
            Err(e) => {
                apply_failure = Some((edit.shown.clone(), e.to_string()));
                break;
            }
        }
    }
    if let Some((shown, error)) = apply_failure {
        let restore_errors = rollback_import_edits(&mut import_edits);
        let _ = fs::remove_file(&fresh);
        let mut message = format!("{shown}: {error}; {LOCK_FILE} was not changed");
        if restore_errors.is_empty() {
            message.push_str("; nothing was changed");
        } else {
            message.push_str(&format!(
                "\n  some import line(s) could not be put back:\n  {}",
                restore_errors.join("\n  ")
            ));
        }
        if moved {
            // put the file back: the lock and the files must agree; never over a file made at `old` meanwhile
            match move_no_replace(&to, &from) {
                Ok(()) => {
                    remove_created_dirs(&created_dirs);
                    message.push_str(&format!(", and {new} was put back at {old}"));
                }
                Err(back) => message.push_str(&format!(
                    "\n  {new} could not be put back at {old} ({back}); both files are kept as they are: move {new} back to {old} by hand"
                )),
            }
        }
        return Err(message);
    }
    if let Err(e) = fs::rename(&fresh, &lock_path) {
        let _ = fs::remove_file(&fresh);
        let restore_errors = rollback_import_edits(&mut import_edits);
        let mut message = format!("{}: {e}; {LOCK_FILE} was not changed", lock_path.display());
        if !restore_errors.is_empty() {
            message.push_str(&format!(
                "\n  some import line(s) could not be put back:\n  {}",
                restore_errors.join("\n  ")
            ));
        }
        if moved {
            // put the file back: the lock and the files must agree; never over a file made at `old` meanwhile
            match move_no_replace(&to, &from) {
                Ok(()) => {
                    remove_created_dirs(&created_dirs);
                    message.push_str(&format!(", and {new} was put back at {old}"));
                }
                Err(back) => message.push_str(&format!(
                    "\n  {new} could not be put back at {old} ({back}); both files are kept as they are: move {new} back to {old} by hand"
                )),
            }
        }
        return Err(message);
    }
    let mut out = format!("{old} -> {new}: its engine names stay `uw_{part}_…` ({LOCK_FILE} updated)");
    if !moved {
        out = format!("{new} (moved already): its engine names stay `uw_{part}_…` ({LOCK_FILE} updated)");
    }
    if !import_edits.is_empty() {
        out.push_str(&format!(
            "\n  updated {} import line(s) to `{new_dotted}`",
            import_edits.len()
        ));
    }
    Ok(out)
}

/// The kit's own script count: the place this mod's scripts start from on a Native base.
fn native_script_count(atlas: &Atlas) -> usize {
    atlas.tables.get("scripts").map_or(0, |table| table.entries.len())
}

/// Script name (`script_uw_probe_double`) → index in the final scripts list: the
/// Native scripts at their atlas places (only when `native_count` is the atlas
/// count, i.e. a Native base), then this mod's own scripts in lowering order
/// starting at `native_count` (the seed count on the empty base). A carried
/// function value (`Arg::ScriptIndex`) resolves through this map.
fn script_index_map(
    atlas: &Atlas,
    lowered: &Lowered,
    native_count: usize,
) -> std::collections::BTreeMap<String, i64> {
    let mut map = std::collections::BTreeMap::new();
    if native_count == native_script_count(atlas) {
        if let Some(table) = atlas.tables.get("scripts") {
            for entry in &table.entries {
                if let Some(name) = &entry.name {
                    map.insert(format!("script_{name}"), entry.index as i64);
                }
            }
        }
    }
    for (pos, (name, _)) in lowered.scripts.iter().enumerate() {
        map.insert(format!("script_{name}"), (native_count + pos) as i64);
    }
    map
}

/// Every carried script index in the lowering must name a script in the final
/// list; an unresolvable one would silently land as -1 in `op`, so it refuses here.
fn check_script_indexes(
    lowered: &Lowered,
    indexes: &std::collections::BTreeMap<String, i64>,
) -> Result<(), String> {
    fn scan(ops: &[uw_core::Op], indexes: &std::collections::BTreeMap<String, i64>) -> Result<(), String> {
        for op in ops {
            for arg in &op.args {
                if let uw_core::Arg::ScriptIndex(name) = arg {
                    if !indexes.contains_key(name) {
                        return Err(format!(
                            "a function value names script '{name}', which is not in this build's script list"
                        ));
                    }
                }
            }
        }
        Ok(())
    }
    for (_, body) in &lowered.scripts {
        scan(body, indexes)?;
    }
    for (_, body) in &lowered.script_appends {
        scan(body, indexes)?;
    }
    for (_, body) in &lowered.script_prepends {
        scan(body, indexes)?;
    }
    for (_, _, body) in &lowered.overrides {
        if let Some(body) = body {
            scan(body, indexes)?;
        }
    }
    for (_, body) in &lowered.menu_appends {
        scan(body, indexes)?;
    }
    for trigger in &lowered.mission_triggers {
        scan(&trigger.conditions, indexes)?;
        scan(&trigger.body, indexes)?;
    }
    for trigger in &lowered.simple_triggers {
        scan(&trigger.body, indexes)?;
    }
    for (_, _, body) in &lowered.scene_prop_triggers {
        scan(body, indexes)?;
    }
    for (_, _, body) in &lowered.item_triggers {
        scan(body, indexes)?;
    }
    for (_, _, body) in &lowered.map_icon_triggers {
        scan(body, indexes)?;
    }
    for presentation in &lowered.presentations {
        scan(&presentation.on_load, indexes)?;
        scan(&presentation.on_run, indexes)?;
        for (_, body) in &presentation.others {
            scan(body, indexes)?;
        }
    }
    for line in &lowered.dialog_lines {
        scan(&line.condition, indexes)?;
        scan(&line.consequence, indexes)?;
    }
    for menu in &lowered.menus {
        scan(&menu.enter, indexes)?;
        for option in &menu.options {
            scan(&option.condition, indexes)?;
            scan(&option.consequence, indexes)?;
        }
    }
    for (_, option) in &lowered.menu_options {
        scan(&option.condition, indexes)?;
        scan(&option.consequence, indexes)?;
    }
    for edit in &lowered.native_edits {
        match &edit.change {
            uw_core::EditChange::Ops { ops, .. } => scan(ops, indexes)?,
            uw_core::EditChange::Conditional { cond, body, .. } => {
                scan(cond, indexes)?;
                scan(body, indexes)?;
            }
            _ => {}
        }
    }
    Ok(())
}

/// One core operation as a patch operation. A name the atlas has as a constant is written bare (its
/// header is imported); any other name is a table reference the kit resolves (`"prsnt_uw_hud"`).
fn op(atlas: &Atlas, script_indexes: &std::collections::BTreeMap<String, i64>, op: &uw_core::Op) -> uw_check::Op {
    let mut name = op.name.clone();
    if op.this_or_next {
        name = format!("this_or_next|{name}");
    }
    if op.neg {
        name = format!("neg|{name}");
    }
    let args = op
        .args
        .iter()
        .map(|arg| match arg {
            Arg::Int(n) => Value::Int(*n),
            Arg::Local(s) | Arg::Global(s) => Value::Ref(s.clone()),
            Arg::Reg(n) => Value::Const { name: format!("reg{n}"), module: "header_common".into() },
            Arg::Name(n) => match atlas.constant(n) {
                Some(constant) => Value::Const { name: n.clone(), module: constant.module.trim_end_matches(".py").to_owned() },
                None => Value::Ref(n.clone()),
            },
            Arg::Text(t) => Value::Text(t.clone()),
            // Checked by `check_script_indexes` before conversion; -1 is unreachable there.
            Arg::ScriptIndex(n) => Value::Int(script_indexes.get(n).copied().unwrap_or(-1)),
        })
        .collect();
    uw_check::Op { name, args, origin: "uw".into() }
}

fn ops(atlas: &Atlas, script_indexes: &std::collections::BTreeMap<String, i64>, list: &[uw_core::Op]) -> Vec<uw_check::Op> {
    list.iter().map(|o| op(atlas, script_indexes, o)).collect()
}

/// A float the way the kit writes it (`1`, `0.5`, never `1.0e0`).
fn number(value: f64) -> String {
    if value.fract() == 0.0 { format!("{}", value as i64) } else { format!("{value}") }
}

/// The single-player mission templates (the dispatcher's targets), as `uw_runtime.find` names them.
pub fn player_templates(atlas: &Atlas) -> Vec<String> {
    let Some(table) = atlas.tables.get("mission_templates") else { return Vec::new() };
    let excluded = uw_core::lower::excluded_template_prefixes();
    table
        .entries
        .iter()
        .filter_map(|entry| {
            let name = entry.name.as_deref()?;
            if excluded.iter().any(|prefix| name.starts_with(prefix.as_str())) {
                return None;
            }
            Some(match entry.dup {
                Some(n) => format!("{name}#{n}"),
                None => name.to_owned(),
            })
        })
        .collect()
}

/// Everything the lowering made, as patches for the emitter.
#[cfg(test)]
pub fn to_patches(name: &str, lowered: &Lowered, atlas: &Atlas) -> Result<Checked, String> {
    to_patches_with(name, lowered, atlas, &[], native_script_count(atlas))
}

/// [`to_patches`] with the record schemas (`kit-meta/records`), which `new <kind> <id> like …` copies through.
pub fn to_patches_with(
    name: &str,
    lowered: &Lowered,
    atlas: &Atlas,
    schemas: &[uw_decomp::records::Schema],
    native_script_count: usize,
) -> Result<Checked, String> {
    let script_indexes = script_index_map(atlas, lowered, native_script_count);
    check_script_indexes(lowered, &script_indexes)?;
    if let Some((table, id, _)) = lowered.overrides.iter().find(|(table, _, _)| table != "scripts") {
        return Err(format!("`override` of a {table} entry ('{id}') is not built yet: only scripts so far (ROADMAP E11)"));
    }
    let mut patches = Vec::new();
    let patch = |module: &str, var: &str, entry: &str, path: Vec<usize>, action: Action, body: Vec<uw_check::Op>| Patch {
        module: module.into(),
        var: var.into(),
        entry: entry.into(),
        path,
        action,
        ops: body,
        origin: "uw core".into(),
    };
    // `override script.x { … }` / `when false` / `-> T`: the script's body replaced whole (field 1)
    for (_, script, body) in &lowered.overrides {
        let body = body.as_deref().unwrap_or_default();
        patches.push(patch("module_scripts", "scripts", script, vec![1], Action::ReplaceBody, ops(atlas, &script_indexes, body)));
    }
    // `override menu.x …` / `menu.x.option` / `dialog.state[n]` / `<kind>.<name> { … }` (ROADMAP E11): what is
    // replaced first, then the wraps, so a wrap lands on the block that is kept. They come before the lines and
    // options the build adds, so a dialog line's place counts Native's lines only.
    let table_mod_var = |table: &str| -> Option<(String, String)> {
        if let Some(t) = atlas.tables.get(table) {
            return Some((t.module.clone(), t.var.clone()));
        }
        match table {
            "scripts" => Some(("module_scripts".into(), "scripts".into())),
            "menus" => Some(("module_game_menus".into(), "game_menus".into())),
            "mission_templates" => Some(("module_mission_templates".into(), "mission_templates".into())),
            "presentations" => Some(("module_presentations".into(), "presentations".into())),
            "triggers" => Some(("module_triggers".into(), "triggers".into())),
            "simple_triggers" => Some(("module_simple_triggers".into(), "simple_triggers".into())),
            _ => None,
        }
    };
    let replaces = |edit: &&uw_core::NativeEdit| !matches!(edit.change, EditChange::Ops { how: BlockEdit::Prepend | BlockEdit::Append, .. });
    let ordered = lowered.native_edits.iter().filter(replaces).chain(lowered.native_edits.iter().filter(|e| !replaces(e)));
    for edit in ordered {
        if let EditChange::Conditional { path, cond, body, keep_reg0 } = &edit.change {
            let plain = |n: &str| uw_core::Op { name: n.into(), args: Vec::new(), neg: false, this_or_next: false };
            let mut before = Vec::with_capacity(cond.len() + body.len() + 7);
            let keep = keep_reg0.then(|| {
                let tag = match &edit.at {
                    EditAt::Entry { name, .. } => name.replace('#', "_"),
                    EditAt::Line { state, n } => format!("{state}_{n}"),
                    EditAt::Indexed { table, index } => format!("{table}_{index}"),
                };
                Arg::Local(format!(":_uw_cond_reg0_{tag}"))
            });
            if let Some(keep) = &keep {
                before.push(uw_core::Op {
                    name: "assign".into(),
                    args: vec![keep.clone(), Arg::Reg(0)],
                    neg: false,
                    this_or_next: false,
                });
            }
            before.push(plain("try_begin"));
            before.extend(cond.iter().cloned());
            if let Some(keep) = &keep {
                before.push(uw_core::Op {
                    name: "assign".into(),
                    args: vec![Arg::Reg(0), keep.clone()],
                    neg: false,
                    this_or_next: false,
                });
            }
            before.push(plain("try_begin"));
            before.extend(body.iter().cloned());
            before.push(plain("try_end"));
            before.push(plain("else_try"));
            if let Some(keep) = &keep {
                before.push(uw_core::Op {
                    name: "assign".into(),
                    args: vec![Arg::Reg(0), keep.clone()],
                    neg: false,
                    this_or_next: false,
                });
            }
            let (mut pre, mut post) = match &edit.at {
                EditAt::Entry { table, name } => {
                    let Some((module, var)) = table_mod_var(table) else {
                        return Err(format!("{}: `override` cannot make Conditional at {table}.{name}", edit.origin));
                    };
                    (
                        patch(&module, &var, name, path.clone(), Action::Prepend, ops(atlas, &script_indexes, &before)),
                        patch(&module, &var, name, path.clone(), Action::Append, ops(atlas, &script_indexes, &[plain("try_end")])),
                    )
                }
                EditAt::Line { state, n } => (
                    patch(
                        "module_dialogs",
                        "dialogs",
                        state,
                        path.clone(),
                        Action::LineOps { state: state.clone(), n: *n, how: "prepend".into() },
                        ops(atlas, &script_indexes, &before),
                    ),
                    patch(
                        "module_dialogs",
                        "dialogs",
                        state,
                        path.clone(),
                        Action::LineOps { state: state.clone(), n: *n, how: "append".into() },
                        ops(atlas, &script_indexes, &[plain("try_end")]),
                    ),
                ),
                EditAt::Indexed { table, index } => {
                    let Some((module, var)) = table_mod_var(table) else {
                        return Err(format!("{}: `override` cannot make Conditional at {table}[{index}]", edit.origin));
                    };
                    (
                        patch(
                            &module,
                            &var,
                            "",
                            path.clone(),
                            Action::IndexOps { index: *index, how: "prepend".into() },
                            ops(atlas, &script_indexes, &before),
                        ),
                        patch(
                            &module,
                            &var,
                            "",
                            path.clone(),
                            Action::IndexOps { index: *index, how: "append".into() },
                            ops(atlas, &script_indexes, &[plain("try_end")]),
                        ),
                    )
                }
            };
            pre.origin = edit.origin.clone();
            post.origin = edit.origin.clone();
            patches.push(pre);
            patches.push(post);
            continue;
        }
        let mut made = match (&edit.at, &edit.change) {
            (EditAt::Entry { table, name }, EditChange::Ops { path, how, ops: body }) => {
                let Some((module, var)) = table_mod_var(table) else {
                    return Err(format!("{}: `override` cannot edit ops of unknown table '{table}'", edit.origin));
                };
                let action = match how {
                    BlockEdit::Replace => Action::ReplaceBody,
                    BlockEdit::Prepend => Action::Prepend,
                    BlockEdit::Append => Action::Append,
                };
                patch(&module, &var, name, path.clone(), action, ops(atlas, &script_indexes, body))
            }
            (EditAt::Entry { table, name }, EditChange::Text { path, text }) if table == "menus" => {
                patch("module_game_menus", "game_menus", name, path.clone(), Action::ReplaceText(text.clone()), Vec::new())
            }
            (EditAt::Line { state, n }, EditChange::Ops { path, how, ops: body }) => {
                let how = match how {
                    BlockEdit::Replace => "replace",
                    BlockEdit::Prepend => "prepend",
                    BlockEdit::Append => "append",
                };
                let action = Action::LineOps { state: state.clone(), n: *n, how: how.into() };
                patch("module_dialogs", "dialogs", state, path.clone(), action, ops(atlas, &script_indexes, body))
            }
            (EditAt::Line { state, n }, EditChange::Text { path, text }) => {
                let action = Action::LineText { state: state.clone(), n: *n, text: text.clone() };
                patch("module_dialogs", "dialogs", state, path.clone(), action, Vec::new())
            }
            (EditAt::Indexed { table, index }, EditChange::Ops { path, how, ops: body }) => {
                let Some((module, var)) = table_mod_var(table) else {
                    return Err(format!("{}: `override` cannot edit ops of unknown table '{table}'", edit.origin));
                };
                let how = match how {
                    BlockEdit::Replace => "replace",
                    BlockEdit::Prepend => "prepend",
                    BlockEdit::Append => "append",
                };
                let action = Action::IndexOps { index: *index, how: how.into() };
                patch(&module, &var, "", path.clone(), action, ops(atlas, &script_indexes, body))
            }
            (EditAt::Entry { table, name }, EditChange::Record { kind, body }) => {
                uw_check::patch_record_entry(atlas, schemas, table, name, kind, body, &edit.origin)?
            }
            (at, change) => return Err(format!("{}: `override` cannot make {change:?} at {at:?} yet", edit.origin)),
        };
        made.origin = edit.origin.clone();
        patches.push(made);
    }
    // after a replacement, so listeners and wraps land on the body that is kept
    for (script, body) in &lowered.script_prepends {
        patches.push(patch("module_scripts", "scripts", script, vec![1], Action::Prepend, ops(atlas, &script_indexes, body)));
    }
    for (script, body) in &lowered.script_appends {
        patches.push(patch("module_scripts", "scripts", script, vec![1], Action::Append, ops(atlas, &script_indexes, body)));
    }
    for (menu, body) in &lowered.menu_appends {
        // A menu record is (id, flags, text, mesh, enter operations, options): field 4 runs when it opens.
        patches.push(patch("module_game_menus", "game_menus", menu, vec![MENU_ENTER_FIELD], Action::Append, ops(atlas, &script_indexes, body)));
    }
    for (script, body) in &lowered.scripts {
        patches.push(patch("module_scripts", "scripts", script, vec![], Action::NewScript, ops(atlas, &script_indexes, body)));
    }
    for trigger in &lowered.simple_triggers {
        // An event simple trigger writes its `ti_*` constant where the check
        // interval stands (module_simple_triggers.py:25,31); an interval one
        // writes its hours.
        let (interval, comment) = match &trigger.event {
            Some(event) => (
                event.clone(),
                format!("uw: event simple trigger ({event})"),
            ),
            None => (
                number(trigger.interval),
                "uw: game-clock dispatcher (every `every`/`after` on game time)".to_owned(),
            ),
        };
        let action = Action::NewSimpleTrigger { interval, comment: Some(comment) };
        patches.push(patch("module_simple_triggers", "simple_triggers", "", vec![], action, ops(atlas, &script_indexes, &trigger.body)));
    }
    // Appended records in their `slots.lock` order: a text variable's hidden troop, a `new` record (checked and
    // copied by the record layer, `uw_check`, like `troop … like …` of record files), or the hidden placeholder of
    // a troop that is gone, so the troops after it keep their numbers.
    for (table, id) in &lowered.appended {
        let record = lowered.new_records.iter().find(|r| &r.table == table && &r.id == id);
        if let Some(record) = record {
            // K6 bridge retired (Tur2-T7): the copy plus written fields go straight through
            // the record layer (`patch_new_record`); no legacy text tour.
            patches.push(uw_check::patch_new_record(
                atlas,
                schemas,
                table,
                &record.like,
                &record.kind,
                &record.id,
                &record.body,
                &record.origin,
            )?);
        } else if table == "troops" {
            // tf_hero|tf_inactive = 0x30: never shown; a text variable's value is its name
            let value = format!("[\"{id}\", \"{{!}}uwtext\", \"{{!}}uwtext\", 0x30, 0, 0, 0, [], 0, 0, 0, 0]");
            patches.push(patch("module_troops", "troops", id, vec![], Action::NewRecord { value }, Vec::new()));
        } else {
            return Err(format!(
                "slots.lock: '{id}' was appended to {table} by an earlier build and is gone from the source; old saves count \
                 on its place, so put its `new` back (or delete its line only if no saved game uses it)"
            ));
        }
    }
    let menu_option = |atlas: &Atlas, option: &uw_core::MenuOpt| uw_check::NewOption {
        id: option.id.clone(),
        condition: ops(atlas, &script_indexes, &option.condition),
        text: option.text.clone(),
        consequence: ops(atlas, &script_indexes, &option.consequence),
        origin: "uw core".into(),
    };
    for menu in &lowered.menus {
        let action = Action::NewMenu {
            flags: menu.flags,
            text: menu.text.clone(),
            mesh: menu.mesh.clone(),
            enter: ops(atlas, &script_indexes, &menu.enter),
            options: menu.options.iter().map(|o| menu_option(atlas, o)).collect(),
        };
        patches.push(patch("module_game_menus", "game_menus", &menu.name, vec![], action, Vec::new()));
    }
    for (menu, option) in &lowered.menu_options {
        // E4: the placement `new menu.<m>.<o> before|after <anchor>` was written with (absent = end).
        let place = match &option.place {
            uw_core::OptionPlace::End => uw_check::OptionPlace::End,
            uw_core::OptionPlace::After(id) => uw_check::OptionPlace::After(id.clone()),
            uw_core::OptionPlace::Before(id) => uw_check::OptionPlace::Before(id.clone()),
        };
        let action = Action::InsertOption { option: menu_option(atlas, option), place };
        patches.push(patch("module_game_menus", "game_menus", menu, vec![MENU_OPTIONS_FIELD], action, Vec::new()));
    }
    // Dialog lines go in front of the kit's lines of their state; the lines of one state stay in source order.
    let mut states: Vec<(String, Vec<uw_check::NewDialogLine>)> = Vec::new();
    for line in &lowered.dialog_lines {
        let new = uw_check::NewDialogLine {
            speaker: if line.player { "anyone|plyr" } else { "anyone" },
            state: line.from.clone(),
            condition: ops(atlas, &script_indexes, &line.condition),
            text: line.text.clone(),
            next: line.to.clone(),
            consequence: ops(atlas, &script_indexes, &line.consequence),
            origin: line.origin.clone(),
        };
        match states.iter_mut().find(|(state, _)| *state == line.from) {
            Some((_, lines)) => lines.push(new),
            None => states.push((line.from.clone(), vec![new])),
        }
    }
    for (state, lines) in states {
        let action = Action::NewDialog { state: state.clone(), lines };
        patches.push(patch("module_dialogs", "dialogs", &state, vec![], action, Vec::new()));
    }
    // Scene prop triggers: (event, ops) pairs at the end of the record's trigger list (field 4), per record in source
    // order; a `new` record is already in the list above.
    let mut props: Vec<(String, Vec<NewTrigger>)> = Vec::new();
    for (prop, head, body) in &lowered.scene_prop_triggers {
        let trigger = NewTrigger { head: head.clone(), conditions: None, body: ops(atlas, &script_indexes, body) };
        match props.iter_mut().find(|(name, _)| name == prop) {
            Some((_, triggers)) => triggers.push(trigger),
            None => props.push((prop.clone(), vec![trigger])),
        }
    }
    for (prop, triggers) in props {
        let action = Action::AppendTriggers { triggers };
        patches.push(patch("module_scene_props", "scene_props", &prop, vec![SCENE_PROP_TRIGGERS_FIELD], action, Vec::new()));
    }
    // Item triggers: (event, ops) pairs at the end of the item's trigger list (field 9 counted
    // from 1), per record in source order. Most items carry no trigger field yet; the runtime
    // grows the record with zeros when the field is absent.
    let mut items_trig: Vec<(String, Vec<NewTrigger>)> = Vec::new();
    for (item, head, body) in &lowered.item_triggers {
        let trigger = NewTrigger { head: head.clone(), conditions: None, body: ops(atlas, &script_indexes, body) };
        match items_trig.iter_mut().find(|(name, _)| name == item) {
            Some((_, triggers)) => triggers.push(trigger),
            None => items_trig.push((item.clone(), vec![trigger])),
        }
    }
    for (item, triggers) in items_trig {
        let action = Action::AppendTriggers { triggers };
        patches.push(patch("module_items", "items", &item, vec![ITEM_TRIGGERS_FIELD], action, Vec::new()));
    }
    // Map icon triggers: at index 8 of a full-length tuple, at index 5 of the 6-field form
    // (process_map_icons.py reads exactly those two shapes); shorter tuples are grown with
    // zero offsets, which is what the kit exporter writes for absent offsets anyway.
    let mut icons_trig: Vec<(String, Vec<NewTrigger>)> = Vec::new();
    for (icon, head, body) in &lowered.map_icon_triggers {
        let trigger = NewTrigger { head: head.clone(), conditions: None, body: ops(atlas, &script_indexes, body) };
        match icons_trig.iter_mut().find(|(name, _)| name == icon) {
            Some((_, triggers)) => triggers.push(trigger),
            None => icons_trig.push((icon.clone(), vec![trigger])),
        }
    }
    for (icon, triggers) in icons_trig {
        // The trigger field follows the record's shape: a six-field icon carries
        // its triggers at index 5, a full-length one at index 8 (the only two
        // shapes `process_map_icons.py` reads). A new icon is absent from the
        // atlas, so its shape comes from the record it was copied from: a copy
        // of a six-field icon (the `custom_banner_*` spellings) stays six-field,
        // and padding that to nine would strand the source's trigger list in
        // the offset slot the kit formats as a float.
        let atlas_len = |name: &str| -> Option<usize> {
            atlas.tables.get("map_icons").and_then(|table| {
                table
                    .entries
                    .iter()
                    .find(|entry| {
                        entry.name.as_deref() == Some(name)
                            || entry
                                .value
                                .as_array()
                                .and_then(|list| list.first())
                                .and_then(|first| first.as_str())
                                == Some(name)
                    })
                    .map(|entry| entry.value.as_array().map_or(0, Vec::len))
            })
        };
        // The record whose shape decides: this project's own `like` source for a
        // new icon (bare or `map_icon.`-prefixed), else the icon itself. A
        // six-field source keeps the short field; anything else (full-length,
        // five-field atlas spellings, unknown names) takes the full field,
        // which the runtime grows with zero offsets — safe for numeric slots.
        let own_like = lowered
            .new_records
            .iter()
            .find(|record| {
                record.table == "map_icons"
                    && (record.id == icon
                        || format!("map_icon.{}", record.id) == icon
                        || icon.strip_prefix("map_icon.") == Some(record.id.as_str()))
            })
            .map(|record| record.like.clone())
            .filter(|like| like != "none");
        let shape_len = match &own_like {
            Some(like) => atlas_len(like).or_else(|| atlas_len(&format!("map_icon.{like}"))),
            None => atlas_len(&icon),
        };
        let field = if shape_len == Some(6) {
            MAP_ICON_SHORT_TRIGGERS_FIELD
        } else {
            MAP_ICON_TRIGGERS_FIELD
        };
        let action = Action::AppendTriggers { triggers };
        patches.push(patch("module_map_icons", "map_icons", &icon, vec![field], action, Vec::new()));
    }
    for presentation in &lowered.presentations {
        let flags = if presentation.flags.is_empty() { "0".to_owned() } else { presentation.flags.join("|") };
        // The background mesh is an id from ID_meshes (module_presentations.py imports them), written bare.
        let mesh = presentation.mesh.clone().unwrap_or_else(|| "0".to_owned());
        let mut triggers = vec![
            NewTrigger { head: "ti_on_presentation_load".into(), conditions: None, body: ops(atlas, &script_indexes, &presentation.on_load) },
            NewTrigger { head: "ti_on_presentation_run".into(), conditions: None, body: ops(atlas, &script_indexes, &presentation.on_run) },
        ];
        for (head, body) in &presentation.others {
            triggers.push(NewTrigger { head: head.clone(), conditions: None, body: ops(atlas, &script_indexes, body) });
        }
        let action = Action::NewPresentation { flags, mesh, triggers };
        patches.push(patch("module_presentations", "presentations", &presentation.name, vec![], action, Vec::new()));
    }
    // Mission triggers, grouped by the templates they go to.
    let mut with_player = Vec::new();
    for trigger in &lowered.mission_triggers {
        let head = match &trigger.when {
            TriggerWhen::Interval(seconds) => format!("{}, 0, 0", number(*seconds)),
            TriggerWhen::Event(event) => format!("{event}, 0, 0"),
        };
        let built = NewTrigger { head, conditions: Some(ops(atlas, &script_indexes, &trigger.conditions)), body: ops(atlas, &script_indexes, &trigger.body) };
        match &trigger.target {
            MissionTarget::WithPlayer => with_player.push(built),
            MissionTarget::Named(names) => {
                for template in names {
                    let action = Action::AppendTriggers { triggers: vec![built.clone()] };
                    patches.push(patch("module_mission_templates", "mission_templates", template, vec![TEMPLATE_TRIGGERS_FIELD], action, Vec::new()));
                }
            }
        }
    }
    if !with_player.is_empty() {
        let templates = player_templates(atlas);
        if templates.is_empty() {
            return Err("the atlas lists no mission templates; rebuild it (docs/DEVELOPMENT.md, Atlas)".into());
        }
        for template in templates {
            let action = Action::AppendTriggers { triggers: with_player.clone() };
            patches.push(patch(
                "module_mission_templates",
                "mission_templates",
                &template,
                vec![TEMPLATE_TRIGGERS_FIELD],
                action,
                Vec::new(),
            ));
        }
    }
    Ok(Checked { name: name.to_owned(), patches, empty_starts: Vec::new() })
}

/// R15 guard (ROADMAP A0.5): if a previous build left a staging folder for this mod but
/// `slots.lock` is missing, refuse to silently generate a brand-new lock that would break existing saves.
fn check_missing_lock(lock_exists: bool, staging_dir: &Path, relock_native: bool) -> Result<(), String> {
    if !lock_exists && staging_dir.is_dir() && !relock_native {
        return Err(format!(
            "{LOCK_FILE} is missing, but a previous build exists at {} — regenerating {LOCK_FILE} from scratch \
             can break existing saved games (SAVE-BREAKING). Restore {LOCK_FILE} (e.g. `git checkout {LOCK_FILE}`), \
             or pass `--relock-native` if you intentionally want to start fresh.",
            staging_dir.display()
        ));
    }
    Ok(())
}

/// R15-style guard for `flows.lock`, mirroring [`check_missing_lock`]: a previous build exists
/// (its staging folder) and this is not the project's first build, but the lock that keeps every
/// flow's fid for saved games is gone. Regenerating it would renumber flows.
fn check_missing_flows_lock(
    flows_exists: bool,
    has_flows: bool,
    staging_dir: &Path,
    first_build: bool,
) -> Result<(), String> {
    if !flows_exists && has_flows && !first_build && staging_dir.is_dir() {
        return Err(format!(
            "{FLOWS_LOCK_FILE} is missing, but a previous build exists at {} — regenerating {FLOWS_LOCK_FILE} from scratch \
             can renumber the flows saved games carry (SAVE-BREAKING). Restore {FLOWS_LOCK_FILE} (e.g. `git checkout {FLOWS_LOCK_FILE}`), \
             or delete that build folder to intentionally start its numbers fresh.",
            staging_dir.display()
        ));
    }
    Ok(())
}

/// What one [`update_flows_lock`] did, for the build's report lines.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct FlowsLockOutcome {
    /// Flows seen for the first time.
    pub started: usize,
    /// Flows whose shape (fingerprint) changed and whose gen went up.
    pub gen_bumped: usize,
    /// Flows no longer in the build (their fids stay locked).
    pub retired: usize,
    /// Retired flows that are in the build again, keeping their fid.
    pub reused: usize,
    /// `<feature>.<flow>` paths a `--relock` actually accepted (the entry changed).
    pub relocked: Vec<String>,
    /// `flows.lock` was (re)written.
    pub wrote: bool,
}

/// Splits `--relock` paths between the two locks: a path naming a flow of this build
/// (`<feature>.<flow>`) that is not also a Native entry this build changes (`native_paths`,
/// `<table>.<id>`) is a `flows.lock` relock; everything else (including `all`) stays Native's,
/// exactly as before.
fn split_relock(
    relock: &[String],
    flows: &[FlowMeta],
    native_paths: &std::collections::BTreeSet<String>,
) -> (Vec<String>, Vec<String>) {
    let mut flow_relocks = Vec::new();
    let mut native_relocks = Vec::new();
    for path in relock {
        let is_flow = flows.iter().any(|f| format!("{}.{}", f.feature, f.name) == *path);
        if is_flow && !native_paths.contains(path) {
            flow_relocks.push(path.clone());
        } else {
            native_relocks.push(path.clone());
        }
    }
    (flow_relocks, native_relocks)
}

/// Grows `<dir>/flows.lock` to this build's flows (`lowered.flows`, fingerprints as 16-digit
/// hex) and returns the outcome plus the new lock text when it changed — or on the first
/// build, even empty, like `slots.lock` — WITHOUT writing it: the caller writes both locks
/// of the family back to back ([`build::atomic_write`]), so the two files never sit
/// half-updated apart. `relock` paths (`<feature>.<flow>`, see [`split_relock`]) are accepted
/// after the grow: their gen resets to the initial one. `staging_dir`/`first_build` feed the
/// missing-lock guard ([`check_missing_flows_lock`]); `first_build` is about `flows.lock`
/// itself (its own file missing), not about `slots.lock`.
///
/// Note: lowering allocates fids from this same lock (`lower_project` reads the file into
/// `CoreData`, `declare` allocates through it), so handle numbers and the lock stay in step.
pub fn plan_flows_lock(
    dir: &Path,
    given: FlowsLock,
    flows: &[FlowMeta],
    relock: &[String],
    staging_dir: &Path,
    first_build: bool,
) -> Result<(FlowsLockOutcome, Option<String>), String> {
    let lock_path = dir.join(FLOWS_LOCK_FILE);
    let old_text = fs::read_to_string(&lock_path).ok();
    check_missing_flows_lock(old_text.is_some(), !flows.is_empty(), staging_dir, first_build)?;
    // The lock lowering itself allocated fids from (`Lowered::flows_lock`, read by
    // `lower_project` from this same file): growing it keeps handle numbers and the
    // lock in step, instead of renumbering after the fact.
    let mut lock = given;
    let original = lock.clone();
    let fingerprints: Vec<String> = flows.iter().map(|f| format!("{:016x}", f.fingerprint)).collect();
    let current: Vec<(&str, &str, &str)> = flows
        .iter()
        .zip(&fingerprints)
        .map(|(f, fp)| (f.feature.as_str(), f.name.as_str(), fp.as_str()))
        .collect();
    let mut outcome = FlowsLockOutcome::default();
    for change in lock.grow(&current) {
        match change {
            FlowChange::Started { .. } => outcome.started += 1,
            FlowChange::GenBumped { .. } => outcome.gen_bumped += 1,
            FlowChange::Retired { .. } => outcome.retired += 1,
            FlowChange::ReusedAfterRetire { .. } => outcome.reused += 1,
        }
    }
    for path in relock {
        let Some(flow) = flows.iter().find(|f| format!("{}.{}", f.feature, f.name) == *path) else {
            return Err(format!(
                "--relock {path}: no such flow in this build (flows: {})",
                if flows.is_empty() {
                    "none".to_owned()
                } else {
                    flows.iter().map(|f| format!("{}.{}", f.feature, f.name)).collect::<Vec<_>>().join(", ")
                }
            ));
        };
        let before = lock.get(&flow.feature, &flow.name).cloned();
        lock.relock(&flow.feature, &flow.name, &format!("{:016x}", flow.fingerprint))?;
        if lock.get(&flow.feature, &flow.name) != before.as_ref() {
            outcome.relocked.push(path.clone());
        }
    }
    let new_text = if lock != original || old_text.is_none() {
        outcome.wrote = true;
        Some(lock.to_text())
    } else {
        None
    };
    Ok((outcome, new_text))
}

/// [`plan_flows_lock`] plus the write: grows `<dir>/flows.lock` and stores it atomically when
/// it changed (or on the first build). The build path uses the plan form so `flows.lock` and
/// `slots.lock` are written as one family; this stays for single-lock callers and tests.
#[cfg(test)]
pub fn update_flows_lock(
    dir: &Path,
    given: FlowsLock,
    flows: &[FlowMeta],
    relock: &[String],
    staging_dir: &Path,
    first_build: bool,
) -> Result<FlowsLockOutcome, String> {
    let (outcome, new_text) = plan_flows_lock(dir, given, flows, relock, staging_dir, first_build)?;
    if let Some(text) = new_text {
        build::atomic_write(&dir.join(FLOWS_LOCK_FILE), &text)?;
    }
    Ok(outcome)
}

/// Removes locked entries that overlap Native kit slot ranges (`<= kit_highest_slot`) so lowering
/// assigns them free slots above Native (`--relock-native`, ROADMAP A0.5). Feature lists (`uwlist_*`
/// on `trp_uwstore`) and appended-record tables (`new_*`) are preserved.
fn relock_native_conflicts(
    lock: &mut SlotLock,
    atlas: &Atlas,
    data: &CoreData,
) -> Vec<(String, String, i64, i64)> {
    let conflicting: Vec<(String, String, i64, i64)> = lock
        .fields()
        .filter_map(|(kind, name, slot)| {
            if kind.starts_with("new_") || kind.starts_with("list_end_") {
                return None;
            }
            if kind == "troop" && name.starts_with("uwlist_") {
                return None;
            }
            let top = uw_core::lower::kit_highest_slot(atlas, data, kind);
            (slot <= top).then(|| (kind.to_owned(), name.to_owned(), slot, top))
        })
        .collect();
    for (kind, name, _, _) in &conflicting {
        lock.remove(kind, name);
        lock.remove(&format!("list_end_{kind}"), name);
    }
    conflicting
}

/// The project folder as one absolute path without Windows' `\\?\` prefix (the build folder is named from it).
pub fn project_dir(dir: &Path) -> Result<PathBuf, String> {
    let dir = dir.canonicalize().map_err(|e| format!("{}: {e}", dir.display()))?;
    Ok(match dir.to_str().and_then(|s| s.strip_prefix(r"\\?\")) {
        Some(plain) => PathBuf::from(plain),
        None => dir,
    })
}

pub const SOURCEMAP_FILE: &str = "sourcemap.json";

/// Where `uw build` leaves the source map of a core project and `uw log` reads it.
pub fn sourcemap_path(dir: &Path, name: &str) -> PathBuf {
    crate::setup::build_work_dir(dir, name).join(SOURCEMAP_FILE)
}

/// The source map (`uw log`): per user `fn` script, its file and line, and per operation its name, the
/// kit's opcode (what the game's `SCRIPT ERROR ON OPCODE` names) and its UW line.
pub fn sourcemap_json(name: &str, lowered: &Lowered, atlas: &Atlas) -> String {
    let scripts: Vec<serde_json::Value> = lowered
        .script_origins
        .iter()
        .map(|origin| {
            let ops: Vec<serde_json::Value> = origin
                .ops
                .iter()
                .map(|(op, line)| serde_json::json!([op, atlas.op(op).map(|o| o.code), line]))
                .collect();
            serde_json::json!({"script": origin.script, "file": origin.file, "line": origin.line, "ops": ops})
        })
        .collect();
    let map = serde_json::json!({"version": 1, "mod": name, "scripts": scripts});
    serde_json::to_string(&map).unwrap_or_default()
}

/// Core problems as `--json` diagnostic objects: the `uw check --json` fields (file as a plain path
/// under `dir`, exact columns, trap notes in `help`), plus `event`. Severity and code ride on
/// each problem ([`Problem::severity`] / [`Problem::code`]); callers no longer pass them beside.
fn json_problems(dir: &Path, problems: &[Problem]) {
    let mut notes = crate::anlam::TrapNotes::default();
    for problem in problems {
        let (file, line, column, end_line, end_column, message) = match &problem.path {
            Some(path) => {
                let (line, column, end_line, end_column) = problem.columns();
                (dir.join(path).display().to_string(), line, column, end_line, end_column, problem.message.clone())
            }
            None => {
                let text = &problem.message;
                let mut parts = text.splitn(3, ':');
                match (parts.next(), parts.next(), parts.next()) {
                    (Some(file), Some(line), Some(message)) if line.trim().parse::<usize>().is_ok() => {
                        let line = line.trim().parse::<usize>().unwrap_or(1).max(1);
                        (dir.join(file).display().to_string(), line, 1, line, 1000, message.trim().to_owned())
                    }
                    _ => (dir.join(uw_core::project::entry_file(dir)).display().to_string(), 1, 1, 1, 1000, text.clone()),
                }
            }
        };
        let help = crate::check::help_with_notes(&mut notes, &message, problem.help.clone().unwrap_or_default());
        crate::build::json_diag(serde_json::json!({
            "event": problem.severity.word(),
            "file": file,
            "line": line,
            "column": column,
            "end_line": end_line,
            "end_column": end_column,
            "severity": problem.severity.word(),
            "code": problem.code,
            "message": message,
            "help": help,
        }));
    }
}

/// `uw build <core project>`.
pub fn run(opts: build::Options) -> Result<(), String> {
    let dir = project_dir(&opts.dir)?;
    // One build per project at a time (the shared tail's own nested hold is avoided by holding
    // only here, at the entry, for the whole run including `build_checked_with`).
    let _project_lock = crate::rename::ProjectLock::hold(&dir)?;
    // SAL-E04: snapshot every save lock before this run writes any of them (the shared tail
    // snapshots again at its head, which for the core path is after `slots.lock`/`flows.lock`
    // are already written — the early snapshot is the one the gate compares).
    let sal_e04_before = build::sal_e04_snapshot(&dir);
    let name = mod_name(&dir);
    // The empty base (SAL-C11): `uw.toml` decides, `base.lock` guards the choice across builds.
    let settings = crate::core_build_empty::settings_of(&dir)?;
    if let Err(e) = crate::core_build_empty::check_base_unchanged(&dir, settings.base) {
        let problem = Problem::plain(e.clone());
        if opts.json {
            json_problems(&dir, &[problem]);
        } else {
            eprintln!("error: {e}");
        }
        return Err(e);
    }
    let empty_base = settings.base == crate::core_build_empty::Base::Empty;
    let atlas_path = crate::debug_counters::global_measure(crate::debug_counters::Phase::AtlasLoad, 0, || {
        crate::setup::ensure_atlas(&dir, opts.atlas.clone(), opts.kit.clone(), opts.python.clone(), false)
    })?;
    let atlas = Atlas::from_path(&atlas_path).map_err(|e| format!("{}: {e}", atlas_path.display()))?;

    let lock_path = dir.join(LOCK_FILE);
    let staging_dir = crate::setup::build_work_dir(&dir, &name).join("staging");
    let old_lock_text = fs::read_to_string(&lock_path).ok();
    check_missing_lock(old_lock_text.is_some(), &staging_dir, opts.relock_native)?;
    let original_lock = match &old_lock_text {
        Some(text) => SlotLock::parse(text)?,
        None => SlotLock::new(),
    };
    let mut lock = original_lock.clone();
    let mut relock_native_removed = false;
    if opts.relock_native && !empty_base {
        let data = CoreData::builtin().map_err(|e| e.to_string())?;
        let moved = relock_native_conflicts(&mut lock, &atlas, &data);
        relock_native_removed = !moved.is_empty();
        if !moved.is_empty() {
            eprintln!("SAVE-BREAKING (--relock-native): re-numbering {} slot(s) out of Native ranges:", moved.len());
            for (kind, field, old_slot, top) in &moved {
                eprintln!("  - {kind}.{field}: was slot {old_slot} (Native uses 0..={top})");
            }
        }
    }
    // The gated lowering (W9-16 K1): checker E-findings and a scale-guard refusal stop the build
    // here, before either lock is written below — the old `build.rs` gate ran after the writes.
    // The checker findings themselves are only printed (at the old gate's point, after the time
    // report) by `build::emit_checker_problems`; a refusal prints its warnings first, then fails
    // with its own message, exactly as the old gate-in-`build_checked_with` sequence did.
    let gated = match crate::debug_counters::global_measure(crate::debug_counters::Phase::Lower, 0, || {
        lower_project_gated(&dir, &atlas, &lock, opts.debug)
    }) {
        Ok(gated) => gated,
        Err(LowerProjectError::Problems(errors)) => {
            if opts.json {
                json_problems(&dir, &errors);
            } else {
                crate::anlam::eprint_noted(errors.iter().map(Problem::render));
            }
            let error_count = errors.iter().filter(|p| p.is_error()).count();
            return Err(format!(
                "{} {} found; nothing was built",
                error_count,
                if error_count == 1 { "error" } else { "errors" }
            ));
        }
        Err(LowerProjectError::Checker(diags)) => {
            let errors = build::emit_checker_problems(&dir, &diags, opts.json);
            return Err(format!(
                "{errors} {} found; nothing was built",
                if errors == 1 { "error" } else { "errors" }
            ));
        }
        Err(LowerProjectError::ScaleGuard(problem, diags)) => {
            let _ = build::emit_checker_problems(&dir, &diags, opts.json);
            if opts.json {
                json_problems(&dir, std::slice::from_ref(&problem));
            } else {
                crate::anlam::eprint_noted([problem.render()]);
            }
            return Err("1 error found; nothing was built".to_owned());
        }
    };
    let GatedLowering { lowered, checker, scale_changed, modules_changed, placements_changed } = gated;
    let verbose = opts.verbose;
    if opts.json {
        let warnings: Vec<Problem> =
            lowered.warnings.iter().map(|w| Problem::warning(w.to_string())).collect();
        json_problems(&dir, &warnings);
    } else {
        for warning in &lowered.warnings {
            let text = warning.to_string();
            // Hide noisy static game-clock op breakdown unless `--verbose` is passed.
            if !verbose && text.starts_with("Game clock:") {
                continue;
            }
            eprintln!("{}", crate::anlam::with_trap_notes(format!("warning: {text}")));
        }
    }
    let files = read_project(&dir)?.len();
    if opts.json {
        crate::build::json_event(
            serde_json::json!({"event": "checked", "files": files, "name": name, "base": settings.base.as_str()}),
        );
    } else {
        println!(
            "[1/4] Kontrol       {files} dosya · '{name}' ({})",
            crate::core_build_empty::describe(&settings)
        );
    }
    if opts.debug && !opts.json {
        println!("debug     every `when` of an option, a talk line and an `on` event prints its parts in game (yes/NO)");
    }

    // E8: the Native entries the mod changes are fingerprinted by the kit and checked against `native.lock`
    // after the kit ran and before anything is installed. Listed here (before the kit run) so a
    // `--relock <feature>.<flow>` can be told apart from a Native relock path below.
    // On the empty base there is no Native entry to fingerprint: the guard stands down.
    let entries = if empty_base { Vec::new() } else { crate::native_guard::locked_entries(&lowered, &atlas) };
    // `flows.lock` (D6) grows like `slots.lock`: both lock texts are planned first — a bad
    // flows.lock stops the build with neither family member written — then written back to
    // back, each atomically, so the two never sit half-updated apart beyond one rename.
    let native_paths: std::collections::BTreeSet<String> =
        entries.iter().map(|e| format!("{}.{}", e.table, e.id)).collect();
    let (flow_relocks, native_relocks) = split_relock(&opts.relock, &lowered.flows, &native_paths);
    let flows_first_build = !dir.join(FLOWS_LOCK_FILE).exists();
    let (flows_outcome, flows_new_text) = plan_flows_lock(
        &dir,
        lowered.flows_lock.clone(),
        &lowered.flows,
        &flow_relocks,
        &staging_dir,
        flows_first_build,
    )?;
    // The slot lock's text, written beside flows' below: it is written when this build added
    // or re-locked a field, locked a new scale, or on the first build even when it is empty —
    // the next build refuses to run without it once staging exists.
    let numbers_changed = old_lock_text.is_none() || placements_changed || modules_changed || relock_native_removed;
    let slots_new_text = (numbers_changed || scale_changed).then(|| lowered.slot_lock.to_text());
    if let Some(text) = &flows_new_text {
        build::atomic_write(&dir.join(FLOWS_LOCK_FILE), text)?;
    }
    if let Some(text) = &slots_new_text {
        build::atomic_write(&lock_path, text)?;
    }
    for path in &flows_outcome.relocked {
        if opts.json {
            crate::build::json_event(
                serde_json::json!({"event": "relocked", "file": FLOWS_LOCK_FILE, "path": path}),
            );
        } else {
            println!("relocked  {path} (flows.lock now holds this shape at gen 1)");
        }
    }
    if flows_outcome.wrote {
        if opts.json {
            crate::build::json_event(serde_json::json!({
                "event": "wrote", "file": FLOWS_LOCK_FILE,
                "started": flows_outcome.started, "gen_bumped": flows_outcome.gen_bumped,
                "retired": flows_outcome.retired, "reused": flows_outcome.reused,
            }));
        } else {
            println!("wrote     {FLOWS_LOCK_FILE} (commit it: saved flow copies carry these numbers)");
            let counts = flows_outcome.started
                + flows_outcome.gen_bumped
                + flows_outcome.retired
                + flows_outcome.reused;
            if counts > 0 {
                let mut line = format!(
                    "flows     {} started, {} gen bumped, {} retired",
                    flows_outcome.started, flows_outcome.gen_bumped, flows_outcome.retired
                );
                if flows_outcome.reused > 0 {
                    line.push_str(&format!(", {} reused", flows_outcome.reused));
                }
                println!("{line}");
            }
        }
    }

    // The slot lock itself was written above, beside `flows.lock`; only its lines print here.
    // The two `wrote` lines of the old two-write sequence are kept apart by what changed (the
    // "numbers" line here for placements/modules/relock-native/first build, the "scales" line after the
    // checker emission below), so a scales-only change prints only the scales line, as before.
    if numbers_changed {
        if opts.json {
            crate::build::json_event(serde_json::json!({"event": "wrote", "file": LOCK_FILE}));
        } else {
            println!("wrote     {LOCK_FILE} (commit it: saved games depend on these numbers)");
        }
    }
    if opts.json {
        eprint!("{}", time::report(&lowered));
    } else {
        print!("{}", time::report(&lowered));
    }
    // The old gate's point: the checker findings computed inside the gated lowering are printed
    // here (warnings and the suppressed-W3 confession; errors already returned above), then the
    // scales `wrote` line the old second lock write printed.
    let _ = build::emit_checker_problems(&dir, &checker, opts.json);
    if scale_changed {
        if opts.json {
            crate::build::json_event(serde_json::json!({"event": "wrote", "file": LOCK_FILE}));
        } else {
            println!("wrote     {LOCK_FILE} (commit it: saved games depend on these scales)");
        }
    }

    let schemas = match crate::roundtrip::find_schemas_from(&dir) {
        Some(found) => crate::roundtrip::load_schemas(&found)?,
        None => crate::embedded_meta::load_builtin_schemas()?,
    };
    // The empty base's seed plan, settled before the lowering is turned into patches:
    // a carried function value resolves to its index in the final script list, whose
    // prefix is exactly the seeds that survive — so the count the bridge offsets by
    // must be the post-`without` seed count, not the full seed list. (An overridden
    // hook script keeps its seed: the override replaces that seed's body in place,
    // and removing the seed would both leave the replacement with no entry to edit
    // and shift every carried index behind it.)
    let mut seed_plan = if empty_base {
        let plan = crate::core_build_empty::SeedPlan {
            records: crate::core_build_hardwired::seed_records(),
            scripts: crate::core_build_native_empty::seed_scripts(),
        };
        // The mod's own `new` records replace their filler seeds by engine id (Tur11-P2:
        // `without()` existed but was never wired into production — a user record carrying a
        // seeded name died at the kit with an add_entry clash, measured 2026-12-11).
        let mut replaced: std::collections::BTreeSet<(String, String)> = Default::default();
        for record in &lowered.new_records {
            let prefix = atlas
                .tables
                .get(&record.table)
                .and_then(|table| table.id_prefix.as_deref())
                .unwrap_or("");
            replaced.insert((record.table.clone(), format!("{prefix}{}", record.id)));
        }
        Some(plan.without(&replaced))
    } else {
        None
    };
    let native_scripts = match &seed_plan {
        Some(plan) => plan.scripts.len(),
        None => native_script_count(&atlas),
    };
    let mut checked = to_patches_with(&name, &lowered, &atlas, &schemas, native_scripts)?;
    if empty_base {
        // The hook half of the empty base (SAL-C13): every kit `game_*` script starts empty and
        // the mod's listeners/answers land on the seeds. The 61 hardwired record placeholders
        // (SAL-C12) are enumerated but not yet whole records — schema defaults alone do not
        // fill them (their required fields are named there), so no record seed is guessed here.
        // Pilot (Tur2-T10) ran and hit the real wall: seeded records clash with the Native
        // base lists by name (kit runtime `add_entry` clash). Tur2-T11 fixes that at emit:
        // seeded lists start empty (`Checked.empty_starts`), so seeds land first by position.
        let plan = seed_plan.take().expect("the empty base plan");
        plan.validate_against(&atlas)?;
        crate::core_build_empty::with_seeds(&mut checked, &plan)?;
        crate::core_build_empty::check_patches(&checked, &plan)?;
        let mut empty_starts: Vec<(String, String)> =
            plan.records.iter().map(|r| (r.module.clone(), r.var.clone())).collect();
        if !plan.scripts.is_empty() {
            empty_starts.push(("module_scripts".to_owned(), "scripts".to_owned()));
        }
        empty_starts.sort();
        empty_starts.dedup();
        checked.empty_starts = empty_starts;
    }
    crate::core_build_empty::record_base(&dir, settings.base)?;
    // (entries were listed above, before the flows grow split `--relock`; only the Native paths go on)
    let relock = native_relocks;
    let project = dir.clone();
    let lowered_for_report = lowered.clone();
    let lowered_for_assets = lowered.clone();
    // The empty base's map preset copies Native's map.txt: an explicit --modules
    // wins, otherwise the installed game is found the same way install finds it
    // (an empty-base build outside the repo must not demand a flag the runbook
    // never mentions).
    let modules_for_map = opts.modules.clone().or_else(crate::setup::find_modules);
    let empty_for_map = empty_base;
    let atlas_for_report = atlas.clone();
    let entries_for_report = entries.clone();
    let json = opts.json;
    build::build_checked_with_snapshot(&dir, &checked, opts, &mut |work, staging, python| {
        let current = crate::native_guard::take_fingerprints(work, staging, python, &entries)?;
        let applied = crate::native_guard::apply(&project, work, &current, &relock)?;
        for path in &applied.relocked {
            if json {
                crate::build::json_event(serde_json::json!({"event": "relocked", "path": path}));
            } else {
                println!("relocked  {path} (native.lock now holds the kit's new version)");
            }
        }
        if applied.wrote {
            if json {
                crate::build::json_event(
                    serde_json::json!({"event": "wrote", "file": crate::native_guard::NATIVE_LOCK_FILE, "entries": current.len()}),
                );
            } else {
                println!(
                    "wrote     {} ({} Native entr{} the mod changes; commit it)",
                    crate::native_guard::NATIVE_LOCK_FILE,
                    current.len(),
                    if current.len() == 1 { "y" } else { "ies" }
                );
            }
        }
        let report = build::override_report(&lowered_for_report, &atlas_for_report, &entries_for_report, Some(&applied));
        if !report.is_empty() {
            if json {
                eprint!("{report}");
            } else if verbose {
                print!("{report}");
            }
            let _ = fs::write(work.join("report.txt"), &report);
        }
        // The asset tail of the core build, into `staging/out` before install: the empty base's
        // map preset (SAL-C20), the referenced project audio (SAL-D04) and the `new scene` files
        // (SAL-D05). Each refuses loudly before writing anything half-way.
        let out = staging.join("out");
        // SAL-D01 asset identities (same contract as the whole-table build): scan and grow
        // `assets.lock` first — a bad or colliding asset name stops the build here with the
        // lock byte-identical — and store it only after the copies below succeed.
        let mut assets_lock: Option<(crate::assets::SalD01AssetsLock, usize)> = None;
        if project.join("assets").is_dir() {
            let report = crate::assets::scan_assets(&project);
            let mut lock = crate::assets::sal_d01_load_lock(&project)?;
            let outcome = crate::assets::sal_d01_grow_lock(&mut lock, &report)?;
            for warning in &outcome.warnings {
                eprintln!("warning: {warning}");
            }
            assets_lock = Some((lock, outcome.changes.len()));
        }
        if empty_for_map {
            let installed = crate::core_build_map_preset::apply_map_preset(
                &project,
                &out,
                crate::core_build_map_preset::MapPreset::resolve(None),
                modules_for_map.as_deref(),
            )?;
            if json {
                crate::build::json_event(serde_json::json!({
                    "event": "map_preset", "source": format!("{:?}", installed.source),
                    "file": installed.path.display().to_string(), "bytes": installed.bytes,
                }));
            } else {
                println!(
                    "map       {} ({:?}, {} bytes)",
                    installed.path.display(),
                    installed.source,
                    installed.bytes
                );
            }
        }
        let audio = crate::core_build_sounds::copy_referenced_audio(&project, &out, &lowered_for_assets)?;
        if !audio.copied.is_empty() {
            if json {
                crate::build::json_event(
                    serde_json::json!({"event": "audio", "copied": audio.copied, "dropped": audio.dropped}),
                );
            } else {
                println!("audio     {} file(s) copied into Sounds/Music", audio.copied.len());
            }
        }
        let scenes = crate::core_build_scenes::apply_scenes(&project, &out, &lowered_for_assets)?;
        for copy in &scenes.copied {
            if json {
                crate::build::json_event(serde_json::json!({
                    "event": "scene", "id": copy.scene_id, "to": copy.to.display().to_string(),
                }));
            } else {
                println!("scene     {} -> {}", copy.scene_id, copy.to.display());
            }
        }
        for unused in &scenes.unused {
            eprintln!("warning: assets/scenes/{unused} is named by no `new scene` record; not copied");
        }
        if let Some((lock, changed)) = &assets_lock {
            crate::assets::sal_d01_store_lock(&project, lock)?;
            if json {
                crate::build::json_event(serde_json::json!({
                    "event": "assets_lock", "changed": changed,
                }));
            } else if *changed > 0 {
                println!("wrote     assets.lock (commit it: asset numbers are saved-game identity)");
            }
        }
        Ok(())
    }, &sal_e04_before, None)?;
    // Only a finished build replaces the source map: `uw log` must read the map of the mod the game runs.
    let map_path = sourcemap_path(&dir, &name);
    if let Some(parent) = map_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    fs::write(&map_path, sourcemap_json(&name, &lowered, &atlas)).map_err(|e| format!("{}: {e}", map_path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use uw_core::{MissionTrigger, Op as CoreOp};

    fn atlas() -> Atlas {
        Atlas::from_str(
            r#"{"schema": 1, "ops": [], "hooks": [], "ranges": [],
                "constants": [{"name": "key_q", "value": 16, "module": "header_triggers", "line": null}],
                "tables": {"mission_templates": {"module": "module_mission_templates", "var": "mission_templates",
                  "id_file": null, "id_prefix": "mt", "ref_tag": "mt", "entries": [
                    {"index": 0, "name": "town_center", "id": "mt_town_center", "dup": null, "line": null, "value": null},
                    {"index": 1, "name": "multiplayer_dm", "id": "mt_multiplayer_dm", "dup": null, "line": null, "value": null},
                    {"index": 2, "name": "arena", "id": null, "dup": 2, "line": null, "value": null}]}}}"#,
        )
        .unwrap()
    }

    fn core_op(name: &str, args: Vec<Arg>, neg: bool) -> CoreOp {
        CoreOp { name: name.into(), args, neg, this_or_next: false }
    }

    #[test]
    fn a_core_project_is_a_main_uw_without_a_mod_line() {
        let root = std::env::temp_dir().join(format!("uw-core-detect-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        assert!(!is_core_project(&root), "no main.uw");
        fs::write(root.join("main.uw"), "mod old_style\n").unwrap();
        assert!(!is_core_project(&root), "old syntax");
        fs::write(root.join("main.uw"), "// the whole game\n").unwrap();
        assert!(is_core_project(&root));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn the_dispatcher_goes_to_every_single_player_template() {
        let mut lowered = Lowered::default();
        lowered.scripts.push(("uw_mission_frame".into(), vec![core_op("key_clicked", vec![Arg::Name("key_q".into())], true)]));
        lowered.mission_triggers.push(MissionTrigger {
            when: TriggerWhen::Interval(0.0),
            conditions: Vec::new(),
            body: vec![core_op("call_script", vec![Arg::Name("script_uw_mission_frame".into())], false)],
            target: MissionTarget::WithPlayer,
        });
        let checked = to_patches("alex", &lowered, &atlas()).unwrap();
        let script = &checked.patches[0];
        assert_eq!(script.action, Action::NewScript);
        assert_eq!(script.ops[0].name, "neg|key_clicked");
        assert_eq!(script.ops[0].args, vec![Value::Const { name: "key_q".into(), module: "header_triggers".into() }]);
        let templates: Vec<&str> = checked.patches[1..].iter().map(|p| p.entry.as_str()).collect();
        assert_eq!(templates, vec!["town_center", "arena#2"], "multiplayer templates are left out");
        let Action::AppendTriggers { triggers } = &checked.patches[1].action else { panic!("{:?}", checked.patches[1]) };
        assert_eq!(triggers[0].head, "0, 0, 0");
        assert_eq!(triggers[0].body[0].args, vec![Value::Ref("script_uw_mission_frame".into())]);
        let text = uw_emit::emit(&checked, false).files.iter().map(|f| f.text.clone()).collect::<String>();
        assert!(text.contains("scripts = _uw.add_entry(scripts, (\"uw_mission_frame\", ["), "{text}");
        assert!(text.contains("from header_triggers import *"), "{text}");
        assert!(text.contains("mission_templates = _uw.append_triggers(mission_templates, \"arena#2\", 5, ["), "{text}");
    }

    fn project(files: &[(&str, &str)]) -> std::path::PathBuf {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "uw_import_{}_{}",
            std::process::id(),
            N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&dir);
        for (path, text) in files {
            let path = dir.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        dir
    }

    fn kept(dir: &Path) -> Result<(Vec<String>, Vec<String>), Vec<String>> {
        let (files, read_warnings) = read_project_with_warnings(dir).map_err(|e| vec![e])?;
        let parsed: Vec<_> = files.iter().map(|(f, p, t)| uw_core::parse(f, p, t).unwrap()).collect();
        let shown = |feature: &str| files.iter().find(|(f, _, _)| f == feature).map(|(_, p, _)| p.clone()).unwrap();
        let (kept, warnings) = imported_files(parsed, &shown)?;
        // These tests check which files are left out; unused-import warnings are covered separately.
        let files_warned = warnings
            .into_iter()
            .filter(|w| !w.message.contains("is never used in this file"))
            .map(|w| w.file)
            .chain(read_warnings.into_iter().map(|w| w.file))
            .collect();
        Ok((kept.into_iter().map(|f| f.feature).collect(), files_warned))
    }

    #[test]
    fn a_file_nobody_imports_names_the_listeners_that_never_run() {
        let dir = project(&[
            ("main.uw", "import used\n"),
            ("features/used.uw", "var a = 1\n"),
            ("features/lonely.uw", "var b = 1\non mission.start {\n    b = 2\n}\nevery 2 seconds {\n    b = 3\n}\n"),
            ("features/quiet.uw", "var c = 1\n"),
        ]);
        let files = read_project(&dir).unwrap();
        let parsed: Vec<_> = files.iter().map(|(f, p, t)| uw_core::parse(f, p, t).unwrap()).collect();
        let shown = |feature: &str| files.iter().find(|(f, _, _)| f == feature).map(|(_, p, _)| p.clone()).unwrap();
        let (_, warnings) = imported_files(parsed, &shown).unwrap();
        let lonely = warnings.iter().find(|w| w.file.ends_with("lonely.uw")).expect("lonely.uw is reported");
        assert!(lonely.message.contains("2 listener(s)") && lonely.message.contains("line 2, 5"), "{}", lonely.message);
        let quiet = warnings.iter().find(|w| w.file.ends_with("quiet.uw")).expect("quiet.uw is reported");
        assert!(!quiet.message.contains("listener"), "{}", quiet.message);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_unused_import_in_a_non_main_file_warns() {
        let dir = project(&[
            (
                "main.uw",
                "import used\nimport alias_used\nimport unused_holder\nimport alias_unused\n",
            ),
            ("features/used.uw", "import lib.helpers\nvar n = helpers.ONE\n"),
            ("features/alias_used.uw", "import lib.helpers as h\nvar n = h.ONE\n"),
            ("features/unused_holder.uw", "import lib.helpers\nvar n = 1\n"),
            (
                "features/alias_unused.uw",
                "import lib.helpers as h\n// h.ONE in a comment\nvar label: text = \"h.ONE\"\n",
            ),
            ("lib/helpers.uw", "const ONE = 1\n"),
        ]);
        let files = read_project(&dir).unwrap();
        let parsed: Vec<_> = files.iter().map(|(f, p, t)| uw_core::parse(f, p, t).unwrap()).collect();
        let shown = |feature: &str| files.iter().find(|(f, _, _)| f == feature).map(|(_, p, _)| p.clone()).unwrap();
        let (_, warnings) = imported_files(parsed, &shown).unwrap();
        let texts: Vec<String> = warnings.iter().map(|w| w.to_string()).collect();
        assert_eq!(texts.len(), 2, "{texts:?}");
        assert!(
            texts.contains(&"features/unused_holder.uw:1: import lib.helpers: `helpers` is never used in this file; remove the line, or keep it only if you want its listeners to run".to_owned()),
            "{texts:?}"
        );
        assert!(
            texts.contains(&"features/alias_unused.uw:1: import lib.helpers as h: `h` is never used in this file; remove the line, or keep it only if you want its listeners to run".to_owned()),
            "{texts:?}"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_lowering_error_is_drawn_with_column_caret_and_help_lines() {
        let text = "on mission.start {
    player.sped = 2
}
";
        let start = text.find("player.sped").unwrap();
        let error = uw_core::Error { code: "",
            file: "sprint".into(),
            line: 2,
            message: "unknown place 'player.sped'
  did you mean `agent.speed`?
  did you mean `agent.speed_modifier`?".into(),
            span: Some((start, start + "player.sped".len())),
        };
        let problem = Problem::from_error(&error, "features/sprint.uw".into(), Some(&Arc::from(text)));
        assert_eq!(problem.message, "unknown place 'player.sped'");
        assert_eq!(problem.columns(), (2, 5, 2, 16));
        let drawn = problem.render();
        assert_eq!(
            drawn,
            [
                "error: unknown place 'player.sped'",
                " --> features/sprint.uw:2:5",
                "  |",
                "2 |     player.sped = 2",
                "  |     ^^^^^^^^^^^",
                "  |",
                "  = help: did you mean `agent.speed`?",
                "  = help: did you mean `agent.speed_modifier`?",
            ]
            .join("
")
        );
        assert_eq!(problem.to_string(), "features/sprint.uw:2: unknown place 'player.sped'");
        // a range over two lines keeps its own end column (the editor underlines up to it)
        let over = Problem { span: Some((start, text.len() - 2)), ..problem.clone() };
        assert_eq!(over.columns(), (2, 5, 3, 1));
    }

    #[test]
    fn a_span_that_is_not_on_the_errors_line_is_dropped_but_the_line_is_still_shown() {
        let text = "var a = 1
var b = 2
";
        // The span points into line 1 while the error says line 2: no caret rather than a wrong one.
        let error = uw_core::Error { code: "", file: "x".into(), line: 2, message: "bad".into(), span: Some((0, 3)) };
        let problem = Problem::from_error(&error, "features/x.uw".into(), Some(&Arc::from(text)));
        assert_eq!(problem.span, None);
        assert_eq!(problem.columns(), (2, 1, 2, 1000));
        assert_eq!(problem.render(), "error: bad
 --> features/x.uw:2
  |
2 | var b = 2");
        // A standard library file has no text here: place only.
        let std_error = uw_core::Error { code: "", file: "ui".into(), line: 4, message: "bad".into(), span: Some((0, 1)) };
        assert_eq!(Problem::from_error(&std_error, "ui".into(), None).render(), "error: bad
 --> ui:4");
    }

    #[test]
    fn a_parse_error_of_a_project_points_at_its_file_and_column() {
        let dir = project(&[("main.uw", "import features.a
"), ("features/a.uw", "var x = 1
var = 2
")]);
        let errors = lower_project(&dir, kit_atlas(), &SlotLock::new(), false).unwrap_err();
        let _ = fs::remove_dir_all(&dir);
        let first = &errors[0];
        assert_eq!(first.path.as_deref(), Some("features/a.uw"));
        assert_eq!(first.line, 2);
        assert!(first.span.is_some(), "{first:?}");
        let drawn = first.render();
        assert!(drawn.starts_with("error: "), "{drawn}");
        assert!(drawn.contains(" --> features/a.uw:2:"), "{drawn}");
        assert!(drawn.contains("2 | var = 2"), "{drawn}");
        assert!(drawn.contains('^'), "{drawn}");
    }

    #[test]
    fn imports_chain_through_subfolders_and_leave_the_rest_out() {
        let dir = project(&[
            ("main.uw", "import ozellikler.sprint
"),
            ("features/ozellikler/sprint.uw", "import sistemler.stamina
var fast = 0
"),
            ("features/sistemler/stamina.uw", "var left = 0
"),
            ("features/extra.uw", "var x = 0
"),
        ]);
        let (kept, left_out) = kept(&dir).unwrap();
        assert_eq!(kept, ["main", "sprint", "stamina"], "main -> sprint -> stamina");
        assert_eq!(left_out, ["features/extra.uw"]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn folders_are_free_any_name_any_depth_or_the_root() {
        // sahibi, 2026-12-18: a general-purpose language imposes no folder name
        let dir = project(&[
            ("main.uw", "import oyun.sistemler.sprint\nimport a.b.c.d.stamina\nimport kok\n"),
            ("oyun/sistemler/sprint.uw", "var fast = 0\n"),
            ("a/b/c/d/stamina.uw", "var left = 0\n"),
            ("kok.uw", "var root = 0\n"),
            ("baska/extra.uw", "var x = 0\n"),
            (".uw-studio/gizli.uw", "this is not uw at all\n"),
            ("alt_proje/main.uw", "var other_project = 0\n"),
            ("alt_proje/y.uw", "var y = 0\n"),
        ]);
        let (kept, left_out) = kept(&dir).unwrap();
        assert_eq!(kept, ["main", "sprint", "stamina", "kok"], "dotted paths from the root, at any depth");
        assert_eq!(
            left_out,
            ["baska/extra.uw", "main.uw"],
            "hidden folders and nested projects are not part of this one"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_name_that_is_not_a_uw_name_is_refused_with_a_rename() {
        for (file, wanted) in [
            ("benim dosyam.uw", "benim_dosyam.uw"),
            ("1x.uw", "f_1x.uw"),
            ("a-b.uw", "a_b.uw"),
            ("features/kotu ad.uw", "features/kotu_ad.uw"),
        ] {
            let dir = project(&[("main.uw", ""), (file, "var x = 0\n")]);
            let error = read_project(&dir).unwrap_err();
            assert!(
                error.contains(file) && error.contains("not a valid UW name") && error.contains(wanted),
                "{error}"
            );
            let _ = fs::remove_dir_all(&dir);
        }
        // hidden, build-output and nested-project folders are skipped before the name check
        let dir = project(&[
            ("main.uw", ""),
            (".uw-studio/benim dosyam.uw", ""),
            (".hidden/1x.uw", ""),
            ("target/a-b.uw", ""),
            ("node_modules/a-b.uw", ""),
            ("alt/main.uw", ""),
            ("alt/kotu ad.uw", ""),
        ]);
        let files = read_project(&dir).unwrap();
        assert_eq!(files.iter().map(|(_, p, _)| p.as_str()).collect::<Vec<_>>(), ["main.uw"]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_import_with_both_root_and_features_files_warns_which_one_it_reads() {
        let dir = project(&[
            ("main.uw", "import a.b\n"),
            ("a/b.uw", "var direct = 1\n"),
            ("features/a/b.uw", "var legacy = 1\n"),
        ]);
        let files = read_project(&dir).unwrap();
        let parsed: Vec<_> = files.iter().map(|(f, p, t)| uw_core::parse(f, p, t).unwrap()).collect();
        let shown = |feature: &str| files.iter().find(|(f, _, _)| f == feature).map(|(_, p, _)| p.clone()).unwrap();
        let (kept_files, warnings) = imported_files(parsed, &shown).unwrap();
        let warning = warnings
            .iter()
            .find(|w| w.message.contains("has the same path"))
            .unwrap_or_else(|| panic!("a warning naming both files: {:?}", warnings.iter().map(ToString::to_string).collect::<Vec<_>>()));
        assert_eq!(warning.file, "main.uw");
        assert_eq!(warning.line, 1);
        assert_eq!(
            warning.message,
            "import a.b reads a/b.uw; features/a/b.uw has the same path and is not this import"
        );
        let features: Vec<&str> = kept_files.iter().map(|f| f.feature.as_str()).collect();
        assert!(features.contains(&"a_b") && !features.contains(&"a_b_2"), "{features:?}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_nested_project_folder_is_reported_once_as_a_separate_project() {
        let dir = project(&[
            ("main.uw", "var a = 1\n"),
            ("features/x.uw", "var x = 1\n"),
            ("alt/main.uw", "var separate = 1\n"),
            ("alt/yardimci.uw", "var help = 1\n"),
            ("ic/alt2/main.uw", "var other = 1\n"),
        ]);
        let (files, warnings) = read_project_with_warnings(&dir).unwrap();
        let shown: Vec<String> = files.iter().map(|(_, p, _)| p.clone()).collect();
        assert!(!shown.iter().any(|p| p.starts_with("alt/") || p.starts_with("ic/")), "{shown:?}");
        let messages: Vec<&str> = warnings.iter().map(|w| w.message.as_str()).collect();
        assert_eq!(
            messages,
            [
                "alt/ has its own main.uw, so it is a separate project and is not built with this one",
                "ic/alt2/ has its own main.uw, so it is a separate project and is not built with this one",
            ]
        );
        let lowered = lower_project(&dir, kit_atlas(), &SlotLock::new(), false).unwrap();
        let once = lowered
            .warnings
            .iter()
            .filter(|w| w.message == messages[0])
            .count();
        assert_eq!(once, 1, "the nested project info warning is given once: {:?}", lowered.warnings);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn sourcemap_files_keeps_every_project_file_and_drops_std_and_outside_paths() {
        let dir = project(&[("main.uw", "")]);
        let map = dir.join("sourcemap.json");
        fs::write(
            &map,
            r#"{"scripts": [
                {"file": "main.uw"},
                {"file": "kok.uw"},
                {"file": "baska/derin/sey.uw"},
                {"file": "features/x.uw"},
                {"file": "std/math.uw"},
                {"file": "/abs/x.uw"},
                {"file": "C:/abs/x.uw"},
                {"file": "../x.uw"},
                {"file": "a/../b.uw"}
            ]}"#,
        )
        .unwrap();
        let files = sourcemap_files(&map);
        assert_eq!(files, ["baska/derin/sey.uw", "features/x.uw", "kok.uw", "main.uw"]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_import_that_reaches_nothing_says_where_it_looked() {
        let dir = project(&[("main.uw", "import yok.burada\n"), ("ozellikler/var.uw", "var a = 0\n")]);
        let errors = kept(&dir).unwrap_err();
        assert!(errors[0].contains("there is no yok/burada.uw (nor features/yok/burada.uw)"), "{errors:?}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn without_imports_in_main_every_file_is_built() {
        let dir = project(&[("main.uw", "var a = 0
"), ("features/sub/b.uw", "var b = 0
"), ("features/c.uw", "var c = 0
")]);
        let (kept, left_out) = kept(&dir).unwrap();
        assert_eq!(kept, ["main", "c", "b"]);
        // one advice warning on main.uw (`uw fix imports`), no file left out
        assert_eq!(left_out, ["main.uw"]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_lib_file_is_built_only_when_imported() {
        // no import in main: features are built, and the lib file a feature imports; the other lib file is not
        let dir = project(&[
            ("main.uw", "var a = 0
"),
            ("features/c.uw", "import lib.sight
var c = 0
"),
            ("lib/sight.uw", "fn sees() -> number {
  return 1
}
"),
            ("lib/unused.uw", "var u = 0
"),
        ]);
        let (built, left_out) = kept(&dir).unwrap();
        assert_eq!(built, ["main", "c", "sight"]);
        assert!(left_out.contains(&"lib/unused.uw".to_owned()), "{left_out:?}");
        let _ = fs::remove_dir_all(&dir);
        // main imports: the chain decides
        let dir = project(&[("main.uw", "import lib.sight
"), ("lib/sight.uw", "var s = 0
"), ("features/c.uw", "")]);
        let (built, left_out) = kept(&dir).unwrap();
        assert_eq!(built, ["main", "sight"]);
        assert_eq!(left_out, ["features/c.uw"]);
        let _ = fs::remove_dir_all(&dir);
    }

    /// The stripped kit atlas of the core tests (names and op codes of Module System 1.171, no kit text), read once.
    fn kit_atlas() -> &'static Atlas {
        static KIT: std::sync::OnceLock<Atlas> = std::sync::OnceLock::new();
        KIT.get_or_init(|| {
            Atlas::from_path(concat!(env!("CARGO_MANIFEST_DIR"), "/../uw_core/tests/fixtures/atlas_kit.json")).unwrap()
        })
    }

    fn scripts_of(lowered: &Lowered) -> Vec<String> {
        lowered.scripts.iter().map(|(name, _)| name.clone()).collect()
    }

    #[test]
    fn std_import() {
        // C1.5: `import std.math` comes from the files inside uw; only the called function is built
        let dir = project(&[("main.uw", "import std.math
import used
"), ("features/used.uw", "import std.math as m
var top = 0
fn cap(x: number) -> number {
    return m.clamp(x, 0, 10) + math.max(x, 1)
}
")]);
        let (built, _) = kept(&dir).unwrap();
        assert_eq!(built, ["main", "used"], "std is not a project file");
        let lowered = lower_project(&dir, kit_atlas(), &SlotLock::new(), false).unwrap();
        let scripts = scripts_of(&lowered);
        assert!(scripts.contains(&"uw_math_clamp".to_owned()) && scripts.contains(&"uw_math_max".to_owned()), "{scripts:?}");
        assert!(!scripts.contains(&"uw_math_min".to_owned()), "a std function nobody calls is left out: {scripts:?}");
        let _ = fs::remove_dir_all(&dir);
        let dir = project(&[("main.uw", "import std.nope
")]);
        let errors = kept(&dir).unwrap_err();
        assert!(errors[0].contains("no such file") && errors[0].contains("std.math"), "{errors:?}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn std_shadow_error() {
        // a project `std/` folder would hide the standard library: an error naming the file
        let dir = project(&[("main.uw", ""), ("std/math.uw", "fn min(a: number, b: number) -> number {
    return a
}
")]);
        let error = read_project(&dir).unwrap_err();
        assert!(error.contains("std/math.uw") && error.contains("already a standard library file"), "{error}");
        let _ = fs::remove_dir_all(&dir);
        // `import std.math` while the project has its own `math` file: which one would `math.x` be?
        let dir = project(&[("main.uw", "import std.math
"), ("features/math.uw", "var a = 0
")]);
        let errors = kept(&dir).unwrap_err();
        assert!(errors[0].contains("features/math.uw has the same name"), "{errors:?}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn engine_names_follow_the_module_path() {
        // C1.2k: `uw_<module path>_<name>`; code still says `stamina.drain()`
        let dir = project(&[
            ("main.uw", "import sistemler.stamina
import lib.sight
fn tick() {
    stamina.drain()
}
"),
            ("features/sistemler/stamina.uw", "var left = 5
fn drain() {
    left -= 1
}
"),
            ("lib/sight.uw", "fn far() {
}
"),
        ]);
        let lowered = lower_project(&dir, kit_atlas(), &SlotLock::new(), false).unwrap();
        let scripts = scripts_of(&lowered);
        for name in ["uw_sistemler_stamina_drain", "uw_lib_sight_far", "uw_main_tick"] {
            assert!(scripts.contains(&name.to_owned()), "{name}: {scripts:?}");
        }
        let lock = &lowered.slot_lock;
        assert_eq!(lock.module("features/sistemler/stamina.uw"), Some("sistemler_stamina"));
        assert_eq!(lock.module("lib/sight.uw"), Some("lib_sight"));
        // a project built before [modules] keeps the file name (features/core/company.uw stays `uw_company_…`)
        let old = SlotLock::parse("[agent]\n").unwrap();
        let lowered = lower_project(&dir, kit_atlas(), &old, false).unwrap();
        assert!(scripts_of(&lowered).contains(&"uw_stamina_drain".to_owned()), "{:?}", scripts_of(&lowered));
        assert_eq!(lowered.slot_lock.module("features/sistemler/stamina.uw"), Some("stamina"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn module_move_needs_rename() {
        // C1.4: same module path, same names; a moved file must go through `uw rename module`
        let dir = project(&[("main.uw", ""), ("features/x.uw", "var kept = 1
fn f() {
    kept += 1
}
")]);
        let first = lower_project(&dir, kit_atlas(), &SlotLock::new(), false).unwrap();
        assert!(scripts_of(&first).contains(&"uw_x_f".to_owned()));
        fs::write(dir.join(LOCK_FILE), first.slot_lock.to_text()).unwrap();
        let again = lower_project(&dir, kit_atlas(), &first.slot_lock, false).unwrap();
        assert_eq!(scripts_of(&again), scripts_of(&first), "an unmoved file keeps its names");
        // moved by hand: the build stops before anything is written
        fs::create_dir_all(dir.join("features/a")).unwrap();
        fs::rename(dir.join("features/x.uw"), dir.join("features/a/x.uw")).unwrap();
        let lock = SlotLock::parse(&fs::read_to_string(dir.join(LOCK_FILE)).unwrap()).unwrap();
        let errors = lower_project(&dir, kit_atlas(), &lock, false).unwrap_err();
        let shown = errors[0].render();
        assert!(shown.contains("features/a/x.uw") && shown.contains("uw rename module features/x.uw features/a/x.uw"), "{shown}");
        // `uw rename module` records the move; the names stay
        let done = rename_module(&dir, "features/x.uw", "features/a/x.uw").unwrap();
        assert!(done.contains("uw_x_"), "{done}");
        let lock = SlotLock::parse(&fs::read_to_string(dir.join(LOCK_FILE)).unwrap()).unwrap();
        assert_eq!(lock.module("features/a/x.uw"), Some("x"));
        assert_eq!(lock.module("features/x.uw"), None);
        let moved = lower_project(&dir, kit_atlas(), &lock, false).unwrap();
        assert!(scripts_of(&moved).contains(&"uw_x_f".to_owned()), "{:?}", scripts_of(&moved));
        // and it moves the file itself when asked first; never over another file
        let done = rename_module(&dir, "features/a/x.uw", "lib/x.uw").unwrap();
        assert!(done.contains("features/a/x.uw -> lib/x.uw"), "{done}");
        assert!(dir.join("lib/x.uw").is_file() && !dir.join("features/a/x.uw").exists());
        fs::write(dir.join("features/y.uw"), "").unwrap();
        let lock = SlotLock::parse(&fs::read_to_string(dir.join(LOCK_FILE)).unwrap()).unwrap();
        let mut with_y = lock.clone();
        with_y.set_module("features/y.uw", "y");
        fs::write(dir.join(LOCK_FILE), with_y.to_text()).unwrap();
        fs::write(dir.join("features/z.uw"), "").unwrap();
        let refused = rename_module(&dir, "features/y.uw", "features/z.uw").unwrap_err();
        assert!(refused.contains("both"), "{refused}");
        assert!(dir.join("features/y.uw").is_file(), "nothing is overwritten");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rename_module_updates_every_import_and_keeps_layout_and_bound_names() {
        let dir = project(&[
            (
                "main.uw",
                "\u{feff}// main comment\r\nimport a.x\r\nimport a.user\r\nimport b.user2\r\n\r\nvar marker = 1\r\n",
            ),
            ("a/x.uw", "const N = 7\n"),
            (
                "a/user.uw",
                "import a.x // keep this comment\r\nfn doubled() -> number {\r\n    return x.N + x.N\r\n}\r\n",
            ),
            (
                "b/user2.uw",
                "import a.x as h\r\nfn tripled() -> number {\r\n    return h.N + h.N + h.N\r\n}\r\n",
            ),
        ]);
        let first = lower_project(&dir, kit_atlas(), &SlotLock::new(), false).unwrap();
        fs::write(dir.join(LOCK_FILE), first.slot_lock.to_text()).unwrap();
        let done = rename_module(&dir, "a/x.uw", "yeni/y.uw").unwrap();
        assert!(done.contains("updated 3 import line(s)"), "{done}");
        assert!(dir.join("yeni/y.uw").is_file() && !dir.join("a/x.uw").exists());
        assert_eq!(
            fs::read_to_string(dir.join("main.uw")).unwrap(),
            "\u{feff}// main comment\r\nimport yeni.y as x\r\nimport a.user\r\nimport b.user2\r\n\r\nvar marker = 1\r\n",
            "BOM, CRLF, comments, line order kept; the changed bound name gets `as x`"
        );
        assert_eq!(
            fs::read_to_string(dir.join("a/user.uw")).unwrap(),
            "import yeni.y as x // keep this comment\r\nfn doubled() -> number {\r\n    return x.N + x.N\r\n}\r\n"
        );
        assert_eq!(
            fs::read_to_string(dir.join("b/user2.uw")).unwrap(),
            "import yeni.y as h\r\nfn tripled() -> number {\r\n    return h.N + h.N + h.N\r\n}\r\n",
            "an explicit `as` alias stays as it is"
        );
        let lock = SlotLock::parse(&fs::read_to_string(dir.join(LOCK_FILE)).unwrap()).unwrap();
        let after = lower_project(&dir, kit_atlas(), &lock, false).unwrap_or_else(|errs| {
            panic!("after rename the project must build: {}", errs.iter().map(Problem::render).collect::<Vec<_>>().join("\n"))
        });
        let scripts = scripts_of(&after);
        assert!(scripts.contains(&"uw_a_user_doubled".to_owned()), "{scripts:?}");
        assert!(scripts.contains(&"uw_b_user2_tripled".to_owned()), "{scripts:?}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(windows)]
    #[test]
    fn rename_module_rolls_back_every_file_when_an_importing_file_cannot_be_written() {
        let dir = project(&[
            ("main.uw", "import a.x\nvar m = 1\n"),
            ("a/x.uw", "var v = 1\n"),
            ("b/user.uw", "import a.x\nvar u = 1\n"),
        ]);
        let first = lower_project(&dir, kit_atlas(), &SlotLock::new(), false).unwrap();
        fs::write(dir.join(LOCK_FILE), first.slot_lock.to_text()).unwrap();
        let user = dir.join("b/user.uw");
        let mut permissions = fs::metadata(&user).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&user, permissions).unwrap();
        let before_main = fs::read(dir.join("main.uw")).unwrap();
        let before_user = fs::read(&user).unwrap();
        let before_lock = fs::read(dir.join(LOCK_FILE)).unwrap();
        let before_x = fs::read(dir.join("a/x.uw")).unwrap();
        let refused = rename_module(&dir, "a/x.uw", "yeni/alt/y.uw").unwrap_err();
        let mut permissions = fs::metadata(&user).unwrap().permissions();
        permissions.set_readonly(false);
        fs::set_permissions(&user, permissions).unwrap();
        assert!(refused.contains("nothing was changed"), "{refused}");
        assert!(dir.join("a/x.uw").is_file() && !dir.join("yeni").exists(), "{refused}");
        assert_eq!(fs::read(dir.join("main.uw")).unwrap(), before_main);
        assert_eq!(fs::read(&user).unwrap(), before_user);
        assert_eq!(fs::read(dir.join(LOCK_FILE)).unwrap(), before_lock);
        assert_eq!(fs::read(dir.join("a/x.uw")).unwrap(), before_x);
        assert!(!dir.join("main.uw.uw-rename-new").exists(), "no staged file is left behind");
        assert!(!dir.join("b/user.uw.uw-rename-new").exists(), "no staged file is left behind");
        assert!(!dir.join("slots.lock.new").exists(), "no staged lock is left behind");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_renamed_file_and_an_old_lock_keep_their_names() {
        // x.uw renamed by hand to y.uw: maybe the same file, so the build asks
        let dir = project(&[("main.uw", ""), ("features/x.uw", "var a = 1\n")]);
        let first = lower_project(&dir, kit_atlas(), &SlotLock::new(), false).unwrap();
        fs::rename(dir.join("features/x.uw"), dir.join("features/y.uw")).unwrap();
        let errors = lower_project(&dir, kit_atlas(), &first.slot_lock, false).unwrap_err();
        assert!(errors[0].render().contains("uw rename module features/x.uw features/y.uw"), "{}", errors[0].render());
        let _ = fs::remove_dir_all(&dir);
        // a lock from before [modules]: moving one file keeps every other file's (even unbuilt) file name
        let dir = project(&[
            ("main.uw", "import b.y\n"),
            ("features/a/x.uw", "var a = 1\n"),
            ("features/b/y.uw", "var b = 1\n"),
        ]);
        fs::write(dir.join(LOCK_FILE), "[agent]\n").unwrap();
        rename_module(&dir, "features/a/x.uw", "features/c/x.uw").unwrap();
        let lock = SlotLock::parse(&fs::read_to_string(dir.join(LOCK_FILE)).unwrap()).unwrap();
        assert!(!lock.is_legacy());
        assert_eq!(lock.module("features/c/x.uw"), Some("x"));
        assert_eq!(lock.module("features/b/y.uw"), Some("y"), "not `b_y`");
        let built = lower_project(&dir, kit_atlas(), &lock, false).unwrap();
        assert_eq!(built.slot_lock.module("features/b/y.uw"), Some("y"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_legacy_lock_and_a_file_renamed_by_hand_stop_the_build() {
        // a lock from before [modules] whose list was made by features/x.uw; x.uw renamed by hand to y.uw
        let dir = project(&[("main.uw", ""), ("features/y.uw", "var a = 1\n"), ("features/a/z.uw", "")]);
        let legacy = "[troop]\nuwlist_x_items = 90\n";
        let lock = SlotLock::parse(legacy).unwrap();
        let errors = lower_project(&dir, kit_atlas(), &lock, false).unwrap_err();
        let shown: Vec<String> = errors.iter().map(Problem::render).collect();
        assert!(shown.iter().any(|s| s.contains("features/y.uw") && s.contains("uw rename module")), "{shown:?}");
        assert!(shown.iter().all(|s| s.contains("\"features/a/z.uw\" = \"z\"")), "the paste block keeps file names: {shown:?}");
        // the source map of the last build names the old file: the hint gives its exact path
        let mut every = vec!["main.uw".to_owned(), "features/y.uw".to_owned()];
        let errs = legacy_renames(&SlotLock::parse("[agent]\n").unwrap(), &every, &["features/x.uw".to_owned()]);
        assert!(errs.len() == 1 && errs[0].1.contains("uw rename module features/x.uw features/y.uw"), "{errs:?}");
        // two gone files: no guessed pair, the modder picks
        let two = ["features/w.uw".to_owned(), "features/x.uw".to_owned()];
        let errs = legacy_renames(&SlotLock::parse("[agent]\n").unwrap(), &every, &two);
        assert!(errs[0].1.contains("features/w.uw, features/x.uw") && errs[0].1.contains("<the one this file was>"), "{errs:?}");
        // moved to another folder under the same file name: same legacy names, nothing to ask
        every[1] = "features/b/x.uw".to_owned();
        assert!(legacy_renames(&SlotLock::parse("[agent]\n").unwrap(), &every, &["features/x.uw".to_owned()]).is_empty());
        // its own names, a std file's names and a lock with [modules] are no evidence
        let own = SlotLock::parse("[troop]\nuwlist_y_items = 90\nuwlist_math_t = 91\n").unwrap();
        assert!(legacy_renames(&own, &["main.uw".to_owned(), "features/y.uw".to_owned()], &[]).is_empty());
        // the paste block ends the question: the build goes on with every file under its file name
        fs::write(dir.join(LOCK_FILE), format!("{legacy}\n{}\n", legacy_modules_block(&read_project(&dir).unwrap().into_iter().map(|(_, p, _)| p).collect::<Vec<_>>()))).unwrap();
        let lock = SlotLock::parse(&fs::read_to_string(dir.join(LOCK_FILE)).unwrap()).unwrap();
        let built = lower_project(&dir, kit_atlas(), &lock, false).unwrap();
        assert_eq!(built.slot_lock.module("features/a/z.uw"), Some("z"));
        let _ = fs::remove_dir_all(&dir);
        // two files renamed by hand (x -> a, y -> b): one rename must not settle b under its new name
        let dir = project(&[("main.uw", ""), ("features/a.uw", ""), ("features/b.uw", "")]);
        let legacy = "[troop]\nuwlist_x_l = 90\nuwlist_y_l = 91\n";
        fs::write(dir.join(LOCK_FILE), legacy).unwrap();
        let refused = rename_module(&dir, "features/x.uw", "features/a.uw").unwrap_err();
        assert!(refused.contains("features/b.uw") && refused.contains("nothing was changed"), "{refused}");
        assert_eq!(fs::read_to_string(dir.join(LOCK_FILE)).unwrap(), legacy, "the lock is untouched");
        // one renamed file: the rename goes through
        fs::write(dir.join(LOCK_FILE), "[troop]\nuwlist_x_l = 90\nuwlist_b_l = 91\n").unwrap();
        rename_module(&dir, "features/x.uw", "features/a.uw").unwrap();
        let lock = SlotLock::parse(&fs::read_to_string(dir.join(LOCK_FILE)).unwrap()).unwrap();
        assert_eq!((lock.module("features/a.uw"), lock.module("features/b.uw")), (Some("x"), Some("b")));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rename_never_overwrites_and_never_follows_a_stray_temp_file() {
        let dir = project(&[("main.uw", ""), ("features/x.uw", "var a = 1\n"), ("lib/q.uw", "")]);
        let first = lower_project(&dir, kit_atlas(), &SlotLock::new(), false).unwrap();
        let lock_text = first.slot_lock.to_text();
        fs::write(dir.join(LOCK_FILE), &lock_text).unwrap();
        // a file already at the temporary lock path is neither written through nor replaced
        fs::write(dir.join(format!("{LOCK_FILE}.new")), "theirs").unwrap();
        let refused = rename_module(&dir, "features/x.uw", "features/b/x.uw").unwrap_err();
        assert!(refused.contains("nothing was changed"), "{refused}");
        assert_eq!(fs::read_to_string(dir.join(format!("{LOCK_FILE}.new"))).unwrap(), "theirs");
        assert!(dir.join("features/x.uw").is_file() && !dir.join("features/b/x.uw").exists());
        assert_eq!(fs::read_to_string(dir.join(LOCK_FILE)).unwrap(), lock_text);
        fs::remove_file(dir.join(format!("{LOCK_FILE}.new"))).unwrap();
        // a file name another project file has is refused
        let refused = rename_module(&dir, "features/x.uw", "features/q.uw").unwrap_err();
        assert!(refused.contains("lib/q.uw"), "{refused}");
        // "moved already" needs the project file itself, not a folder
        fs::create_dir_all(dir.join("features/d.uw")).unwrap();
        fs::rename(dir.join("features/x.uw"), dir.join("features/gone.txt")).unwrap();
        let refused = rename_module(&dir, "features/x.uw", "features/d.uw").unwrap_err();
        assert!(refused.contains("not a project .uw file"), "{refused}");
        assert_eq!(fs::read_to_string(dir.join(LOCK_FILE)).unwrap(), lock_text);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn move_no_replace_refuses_to_replace_whatever_holds_the_name() {
        // The one-step move is the last line of defence: even a file made at `to` a moment ago is never
        // replaced by it (the checks above can race; the file system's cannot).
        let dir = project(&[("main.uw", "")]);
        let (from, to) = (dir.join("a.txt"), dir.join("b.txt"));
        fs::write(&from, "mine").unwrap();
        // A plain file and an empty file: neither may be replaced.
        for holder in ["made meanwhile", ""] {
            fs::write(&to, holder).unwrap();
            let error = move_no_replace(&from, &to).unwrap_err();
            assert_eq!(error.kind(), std::io::ErrorKind::AlreadyExists, "{holder:?}: {error}");
            assert_eq!(fs::read_to_string(&from).unwrap(), "mine", "the source is never lost");
            assert_eq!(fs::read_to_string(&to).unwrap(), holder, "the holder of the name is untouched");
        }
        // A folder at `to` is not replaced either, and the file stays where it was.
        fs::remove_file(&to).unwrap();
        fs::create_dir_all(&to).unwrap();
        assert!(move_no_replace(&from, &to).is_err());
        assert!(from.is_file() && to.is_dir());
        fs::remove_dir_all(&to).unwrap();
        // Only a free name is taken, and then the move really happened (one file, not a copy).
        move_no_replace(&from, &to).unwrap();
        assert!(!from.exists() && fs::read_to_string(&to).unwrap() == "mine");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_no_replace_move_keeps_a_file_made_at_the_destination() {
        let dir = project(&[("main.uw", "")]);
        let (from, to) = (dir.join("a.txt"), dir.join("b.txt"));
        fs::write(&from, "mine").unwrap();
        fs::write(&to, "made meanwhile").unwrap();
        assert!(move_no_replace(&from, &to).is_err());
        assert_eq!(fs::read_to_string(&from).unwrap(), "mine");
        assert_eq!(fs::read_to_string(&to).unwrap(), "made meanwhile");
        fs::remove_file(&to).unwrap();
        move_no_replace(&from, &to).unwrap();
        assert!(!from.exists() && fs::read_to_string(&to).unwrap() == "mine");
        // a temporary file is made only where nothing is
        assert!(write_new_file(&to, b"x").is_err());
        assert_eq!(fs::read_to_string(&to).unwrap(), "mine");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn import_cycles_are_errors() {
        let dir = project(&[("main.uw", "import lib.a
"), ("lib/a.uw", "import lib.b
"), ("lib/b.uw", "import lib.a
")]);
        let errors = kept(&dir).unwrap_err();
        assert!(errors[0].contains("circle") && errors[0].contains("lib/a.uw"), "{errors:?}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_import_cycle_names_every_file_and_its_import_line() {
        let dir = project(&[
            ("main.uw", "var m = 0\n"),
            ("a/x.uw", "import b.y\n"),
            ("b/y.uw", "var pad = 0\nimport a.x\n"),
        ]);
        let errors = kept(&dir).unwrap_err();
        assert_eq!(
            errors,
            vec!["imports go round in a circle: a/x.uw:1 → b/y.uw:2 → a/x.uw".to_owned()]
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn diamond_imports_are_built_in_dfs_preorder() {
        // main -> a -> b -> d, then c: d keeps its first visit (through b), c's import of d is a duplicate
        let dir = project(&[
            ("main.uw", "import a\n"),
            ("features/a.uw", "import b\nimport c\n"),
            ("features/b.uw", "import d\n"),
            ("features/c.uw", "import d\n"),
            ("features/d.uw", "var d = 0\n"),
            ("features/unused.uw", "var u = 0\n"),
        ]);
        let (built, left_out) = kept(&dir).unwrap();
        assert_eq!(built, ["main", "a", "b", "d", "c"], "DFS preorder from main.uw, first visit wins");
        assert_eq!(left_out, ["features/unused.uw"], "a file nobody imports stays dropped");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn import_written_order_beats_path_order() {
        // read_project hands the files over in path order (a before z); the import lines say z first
        let dir = project(&[
            ("main.uw", "import z\nimport a\n"),
            ("features/a.uw", "var a = 0\n"),
            ("features/z.uw", "var z = 0\n"),
        ]);
        let (first, _) = kept(&dir).unwrap();
        let (second, _) = kept(&dir).unwrap();
        assert_eq!(first, ["main", "z", "a"], "written import order, not path order");
        assert_eq!(first, second, "the same project gives the same order every time");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn dfs_preorder_dedups_a_cycle_without_looping() {
        // a <-> b: a file is marked seen when first reached, so the walk ends with each file once;
        // imported_files still reports the cycle itself as an error (import_cycles_are_errors above)
        let edges = vec![vec![1], vec![0]];
        assert_eq!(dfs_preorder(&[0], &edges), vec![0, 1]);
        // a repeated import of the same file keeps its first place too
        let edges = vec![vec![1, 1, 2], vec![2], Vec::new()];
        assert_eq!(dfs_preorder(&[0], &edges), vec![0, 1, 2]);
    }

    #[test]
    fn a_missing_import_is_an_error_and_shared_file_names_are_allowed() {
        let dir = project(&[("main.uw", "import sistemler.stamna
"), ("features/sistemler/stamina.uw", "var a = 0
")]);
        let errors = kept(&dir).unwrap_err();
        assert!(errors[0].contains("main.uw:1: import sistemler.stamna: there is no sistemler/stamna.uw (nor features/sistemler/stamna.uw)"), "{errors:?}");
        let _ = fs::remove_dir_all(&dir);
        // Same-named files in different folders are allowed: derived feature names keep them apart.
        let dir = project(&[("main.uw", ""), ("features/a/x.uw", ""), ("features/b/x.uw", "")]);
        let (kept, _) = kept(&dir).unwrap();
        assert_eq!(kept, ["main", "a_x", "b_x"], "clashing stems get path-derived feature names");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn same_named_files_in_different_folders_bind_to_their_own_feature() {
        let dir = project(&[
            ("main.uw", "import ozellikler.stamina
import deneme.stamina as dstamina
fn read_a() -> number {
    return stamina.MAX
}
fn read_b() -> number {
    return dstamina.MAX
}
"),
            ("ozellikler/stamina.uw", "const MAX = 5
"),
            ("deneme/stamina.uw", "const MAX = 9
"),
        ]);
        let files = read_project(&dir).unwrap();
        let features: Vec<&str> = files.iter().map(|(feature, _, _)| feature.as_str()).collect();
        assert_eq!(features, ["main", "deneme_stamina", "ozellikler_stamina"], "{features:?}");
        let parsed: Vec<_> = files.iter().map(|(f, p, t)| uw_core::parse(f, p, t).unwrap()).collect();
        let shown = |feature: &str| files.iter().find(|(f, _, _)| f == feature).map(|(_, p, _)| p.clone()).unwrap();
        let (kept_files, _) = imported_files(parsed, &shown).unwrap();
        let main = kept_files.iter().find(|file| file.feature == "main").unwrap();
        assert_eq!(main.bindings.get("stamina").map(String::as_str), Some("ozellikler_stamina"));
        assert_eq!(main.bindings.get("dstamina").map(String::as_str), Some("deneme_stamina"));
        let lowered = lower_project(&dir, kit_atlas(), &SlotLock::new(), false).unwrap();
        let script = |suffix: &str| {
            lowered
                .scripts
                .iter()
                .find(|(name, _)| name.ends_with(suffix))
                .map(|(_, ops)| ops)
                .unwrap_or_else(|| panic!("script ending in {suffix}: {:?}", scripts_of(&lowered)))
        };
        let has_int = |ops: &[uw_core::Op], value: i64| ops.iter().any(|op| op.args.contains(&Arg::Int(value)));
        let read_a = script("_read_a");
        let read_b = script("_read_b");
        assert!(has_int(read_a, 5000) && !has_int(read_a, 9000), "stamina.MAX is 5 (5000): {read_a:?}");
        assert!(has_int(read_b, 9000) && !has_int(read_b, 5000), "dstamina.MAX is 9 (9000): {read_b:?}");
        // The naming is deterministic: reading again gives the same features and same lowered values.
        let again = read_project(&dir).unwrap();
        assert_eq!(again.iter().map(|(f, _, _)| f.as_str()).collect::<Vec<_>>(), features);
        let lowered_again = lower_project(&dir, kit_atlas(), &SlotLock::new(), false).unwrap();
        assert_eq!(scripts_of(&lowered_again), scripts_of(&lowered));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn adding_a_same_named_file_keeps_the_first_files_game_names() {
        // A project built with ozellikler/stamina.uw (its stem is unique, so its feature is `stamina` but its
        // engine-name part is `ozellikler_stamina`, the place-derived module path) and slots.lock written.
        // Adding deneme/stamina.uw later must not change any name ozellikler/stamina.uw puts in the game:
        // scripts, menus/options, slot/module names and variables (globals) all stay as the lock recorded them.
        let dir = project(&[
            ("main.uw", ""),
            (
                "ozellikler/stamina.uw",
                "var left = 5\n\
                 var title: text = \"Stamina\"\n\
                 var nums: list[3]\n\
                 fn drain() {\n  left -= 1\n  title += \"!\"\n  nums[0] = 7\n}\n\
                 menu camp {\n  text = \"Stamina\"\n  option rest \"Rest\" {\n    drain()\n  }\n}\n",
            ),
        ]);
        let first = lower_project(&dir, kit_atlas(), &SlotLock::new(), false).unwrap_or_else(|e| panic!("{e:?}"));
        let lock_text = first.slot_lock.to_text();
        assert!(lock_text.contains("\"ozellikler/stamina.uw\" = \"ozellikler_stamina\""), "{lock_text}");
        assert!(lock_text.contains("uwtext_ozellikler_stamina_title"), "{lock_text}");
        assert!(lock_text.contains("uwlist_ozellikler_stamina_nums"), "{lock_text}");
        fs::write(dir.join(LOCK_FILE), &lock_text).unwrap();
        let first_scripts = scripts_of(&first);
        assert!(first_scripts.contains(&"uw_ozellikler_stamina_drain".to_owned()), "{first_scripts:?}");
        let first_globals: Vec<String> = first
            .scripts
            .iter()
            .flat_map(|(_, ops)| ops)
            .flat_map(|op| op.args.iter())
            .filter_map(|arg| match arg {
                Arg::Global(name) => Some(name.clone()),
                _ => None,
            })
            .collect();
        assert!(first_globals.iter().any(|name| name == "$uw_ozellikler_stamina_left"), "{first_globals:?}");
        assert_eq!(
            first.menus.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(),
            ["uw_ozellikler_stamina_camp"],
            "the menu's kit id uses the module name"
        );
        assert_eq!(first.menus[0].options[0].id, "uw_ozellikler_stamina_rest", "the option id too");

        // Add the same-named file in another folder and rebuild from the written lock.
        fs::create_dir_all(dir.join("deneme")).unwrap();
        fs::write(
            dir.join("deneme/stamina.uw"),
            "var other = 2\nfn rest() {\n  other += 1\n}\n",
        )
        .unwrap();
        let saved = SlotLock::parse(&fs::read_to_string(dir.join(LOCK_FILE)).unwrap()).unwrap();
        let second = lower_project(&dir, kit_atlas(), &saved, false).unwrap_or_else(|e| panic!("{e:?}"));
        let second_scripts = scripts_of(&second);
        for name in &first_scripts {
            assert!(second_scripts.contains(name), "the first file's script {name} changed: {second_scripts:?}");
        }
        assert!(second_scripts.contains(&"uw_deneme_stamina_rest".to_owned()), "{second_scripts:?}");
        let second_globals: Vec<String> = second
            .scripts
            .iter()
            .flat_map(|(_, ops)| ops)
            .flat_map(|op| op.args.iter())
            .filter_map(|arg| match arg {
                Arg::Global(name) => Some(name.clone()),
                _ => None,
            })
            .collect();
        assert!(
            second_globals.iter().any(|name| name == "$uw_ozellikler_stamina_left"),
            "the first file's variable name changed: {second_globals:?}"
        );
        let second_menus: Vec<&str> = second.menus.iter().map(|m| m.name.as_str()).collect();
        assert!(second_menus.contains(&"uw_ozellikler_stamina_camp"), "{second_menus:?}");
        let camp = second.menus.iter().find(|m| m.name == "uw_ozellikler_stamina_camp").unwrap();
        assert_eq!(camp.options[0].id, "uw_ozellikler_stamina_rest");
        let second_lock = second.slot_lock.to_text();
        assert!(
            second_lock.contains("\"ozellikler/stamina.uw\" = \"ozellikler_stamina\""),
            "the first file's slot/module name changed:\n{second_lock}"
        );
        assert!(second_lock.contains("uwtext_ozellikler_stamina_title"), "{second_lock}");
        assert!(second_lock.contains("uwlist_ozellikler_stamina_nums"), "{second_lock}");
        assert!(second_lock.contains("\"deneme/stamina.uw\" = \"deneme_stamina\""), "{second_lock}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn clashing_derived_feature_names_get_a_suffix_in_path_order() {
        let dir = project(&[
            ("main.uw", ""),
            ("ozellikler/stamina.uw", "const MAX = 5\n"),
            ("deneme/stamina.uw", "const MAX = 9\n"),
            ("ozellikler_stamina.uw", "const MAX = 1\n"),
        ]);
        let files = read_project(&dir).unwrap();
        let features: Vec<&str> = files.iter().map(|(feature, _, _)| feature.as_str()).collect();
        assert_eq!(
            features,
            ["main", "deneme_stamina", "ozellikler_stamina_2", "ozellikler_stamina"],
            "the unique stem keeps its name; the colliding path-derived name takes _2"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn duplicate_bound_name_suggests_as() {
        let dir = project(&[
            ("main.uw", "import ozellikler.stamina
import deneme.stamina
"),
            ("ozellikler/stamina.uw", "const MAX = 5
"),
            ("deneme/stamina.uw", "const MAX = 9
"),
        ]);
        let errors = lower_project(&dir, kit_atlas(), &SlotLock::new(), false).unwrap_err();
        let rendered: Vec<String> = errors.iter().map(Problem::render).collect();
        let joined = rendered.join("\n");
        assert!(joined.contains("already names another import") && joined.contains("as <another name>"), "{joined}");
        let _ = fs::remove_dir_all(&dir);
        let parsed = uw_core::parse("main", "main.uw", "import a.x\nimport b.x\n").unwrap_err();
        let joined = parsed.iter().map(|e| e.message.clone()).collect::<Vec<_>>().join("\n");
        assert!(joined.contains("already names another import") && joined.contains("as"), "{joined}");
    }

    #[test]
    fn a_bare_import_does_not_search_other_folders() {
        let dir = project(&[("main.uw", "import stamina
"), ("ozellikler/stamina.uw", "const MAX = 5
")]);
        let errors = kept(&dir).unwrap_err();
        assert!(errors[0].contains("there is no stamina.uw (nor features/stamina.uw)"), "{errors:?}");
        let _ = fs::remove_dir_all(&dir);
        // A file at the project root is found directly.
        let dir = project(&[("main.uw", "import stamina
"), ("stamina.uw", "const MAX = 5
")]);
        let (built, _) = kept(&dir).unwrap();
        assert_eq!(built, ["main", "stamina"]);
        let _ = fs::remove_dir_all(&dir);
        // The older features/ place is still a fallback.
        let dir = project(&[("main.uw", "import stamina
"), ("features/stamina.uw", "const MAX = 5
")]);
        let (built, _) = kept(&dir).unwrap();
        assert_eq!(built, ["main", "stamina"]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_slots_lock_with_prior_staging_is_refused_without_relock_native() {
        let staging = std::env::temp_dir().join(format!("uw-r15-staging-{}", std::process::id()));
        let _ = fs::remove_dir_all(&staging);
        // Brand-new mod with no prior staging is allowed to start without slots.lock.
        assert!(check_missing_lock(false, &staging, false).is_ok());

        fs::create_dir_all(&staging).unwrap();
        let err = check_missing_lock(false, &staging, false).unwrap_err();
        assert!(err.contains("SAVE-BREAKING"), "{err}");
        // Passing `--relock-native` or having slots.lock present allows building.
        assert!(check_missing_lock(false, &staging, true).is_ok());
        assert!(check_missing_lock(true, &staging, false).is_ok());
        let _ = fs::remove_dir_all(&staging);
    }

    #[test]
    fn relock_native_removes_only_conflicting_slots_and_preserves_safe_and_uwstore_lists() {
        let atlas = Atlas::from_str(
            r#"{"schema": 1, "ops": [], "hooks": [],
                "ranges": [{"name": "slot_town_trade_good_productions_begin", "value": 500, "line": 1}],
                "constants": [
                    {"name": "slot_town_trade_good_productions_begin", "value": 500, "module": "module_constants", "line": 1},
                    {"name": "num_trade_goods", "value": 34, "module": "module_constants", "line": 2},
                    {"name": "slot_troop_relations_begin", "value": 0, "module": "module_constants", "line": 3}
                ],
                "tables": {}}"#,
        )
        .unwrap();
        let data = CoreData::builtin().unwrap();
        let mut lock = SlotLock::parse(
            "[party]\nmill = 250\nsafe_party = 540\n\n[troop]\ntrn_drills = 225\nuwlist_calc_keys = 173\n",
        )
        .unwrap();
        let moved = relock_native_conflicts(&mut lock, &atlas, &data);
        assert_eq!(moved.len(), 1, "only party.mill collides on this atlas (no troop range): {moved:?}");
        assert_eq!(moved[0].0, "party");
        assert_eq!(moved[0].1, "mill");
        assert!(lock.get("party", "mill").is_none());
        assert_eq!(lock.get("party", "safe_party"), Some(540));
        assert_eq!(lock.get("troop", "uwlist_calc_keys"), Some(173));
    }

    /// A small atlas with whole records: a menu with its options, three dialog lines and a troop (ROADMAP E11).
    fn edit_atlas() -> Atlas {
        let text = r#"{
          "schema": 1, "kit_hash": "edit",
          "ops": [
            {"name":"eq","code":31,"line":null,"signature":"","lhs":false,"can_fail":true,"global_lhs":false},
            {"name":"try_begin","code":4,"line":null,"signature":"","lhs":false,"can_fail":false,"global_lhs":false},
            {"name":"else_try","code":5,"line":null,"signature":"","lhs":false,"can_fail":false,"global_lhs":false},
            {"name":"try_end","code":3,"line":null,"signature":"","lhs":false,"can_fail":false,"global_lhs":false},
            {"name":"call_script","code":1,"line":null,"signature":"","lhs":false,"can_fail":false,"global_lhs":false},
            {"name":"set_trigger_result","code":2075,"line":null,"signature":"","lhs":false,"can_fail":false,"global_lhs":false},
            {"name":"assign","code":2133,"line":null,"signature":"","lhs":true,"can_fail":false,"global_lhs":true},
            {"name":"val_add","code":2105,"line":null,"signature":"","lhs":true,"can_fail":false,"global_lhs":true},
            {"name":"val_mul","code":2107,"line":null,"signature":"","lhs":true,"can_fail":false,"global_lhs":true},
            {"name":"store_div","code":2123,"line":null,"signature":"","lhs":true,"can_fail":false,"global_lhs":true},
            {"name":"store_script_param","code":23,"line":null,"signature":"","lhs":true,"can_fail":false,"global_lhs":true}
          ],
          "hooks": ["game_start", "game_get_troop_wage"], "ranges": [], "constants": [],
          "tables": {
            "troops": {"module":"module_troops","var":"troops","id_file":"ID_troops","id_prefix":"trp_","ref_tag":"trp",
              "entries": [
                {"index":0,"name":"player","id":"trp_player","dup":null,"line":1,"value":[]},
                {"index":1,"name":"swadian_crossbowman","id":"trp_swadian_crossbowman","dup":null,"line":2,
                "value":{"list":["swadian_crossbowman","Swadian Crossbowman","Swadian Crossbowmen",1041,0,0,15,{"list":[]},107374184469,153,0,"face_a","face_b"]}}]},
            "scripts": {"module":"module_scripts","var":"scripts","id_file":"ID_scripts","id_prefix":"script_","ref_tag":"script",
              "entries": [
                {"index":0,"name":"game_start","id":"script_game_start","dup":null,"line":1,"value":[]},
                {"index":1,"name":"game_get_troop_wage","id":"script_game_get_troop_wage","dup":null,"line":2,"value":[]}]},
            "menus": {"module":"module_game_menus","var":"game_menus","id_file":"ID_menus","id_prefix":"menu_","ref_tag":"mnu",
              "entries": [{"index":0,"name":"camp","id":"menu_camp","dup":null,"line":1,
                "value":["camp",4096,"You set up camp.","none",{"list":[]},{"list":[
                  ["camp_action",{"list":[]},"Take an action.",{"list":[]}],
                  ["camp_wait_here",{"list":[]},"Wait here for some time.",{"list":[]}]]}]}]},
            "dialogs": {"module":"module_dialogs","var":"dialogs","id_file":null,"id_prefix":"dlga_","ref_tag":null,
              "entries": [
                {"index":0,"name":null,"id":"dlga_start:close_window","dup":null,"line":1,"value":{"list":[4095,"start",{"list":[]},"Hello.","close_window",{"list":[]}]}},
                {"index":1,"name":null,"id":"dlga_start:member_chat","dup":null,"line":2,"value":{"list":[4095,"start",{"list":[]},"Yes?","member_chat",{"list":[]}]}}]}
          }
        }"#;
        Atlas::from_str(text).expect("the edit atlas loads")
    }

    /// ROADMAP E11: `override` of a menu, an option, a dialog line and a record becomes patches on the right field of
    /// the right entry, and the Python wrapper names that place.
    #[test]
    fn overrides_of_menus_options_lines_and_records_patch_the_named_field() {
        let dir = project(&[(
            "main.uw",
            "override menu.camp \"A quiet camp.\" {\n  native()\n}\n\
             override menu.camp.camp_wait_here when false\n\
             override dialog.start[1] \"What now?\"\n\
             override troop.swadian_crossbowman { level 22 }\n",
        )]);
        let atlas = edit_atlas();
        let lowered = lower_project(&dir, &atlas, &SlotLock::new(), false).unwrap_or_else(|e| panic!("{e:?}"));
        let _ = fs::remove_dir_all(&dir);
        let schema = uw_decomp::records::Schema::from_path(concat!(env!("CARGO_MANIFEST_DIR"), "/../../kit-meta/records/troops.toml"))
            .expect("the troops schema loads");
        let checked = to_patches_with("t", &lowered, &atlas, &[schema], native_script_count(&atlas)).unwrap();
        let of = |module: &str| -> String {
            let patches: Vec<&Patch> = checked.patches.iter().filter(|p| p.module == module).collect();
            uw_emit::section(module, &patches, false)
        };
        let menus = of("module_game_menus");
        assert!(menus.contains("game_menus = _uw.set_text(game_menus, \"camp\", 2, \"A quiet camp.\")"), "{menus}");
        // camp_wait_here is the kit's 2nd option: its condition block (field 1) becomes (eq, 1, 0)
        assert!(menus.contains("game_menus = _uw.replace_body(game_menus, \"camp\", (5, 1, 1,), ["), "{menus}");
        assert!(menus.contains("(eq, 1, 0)"), "{menus}");
        let dialogs = of("module_dialogs");
        assert!(dialogs.contains("dialogs = _uw.line_text(dialogs, \"start\", 1, 3, \"What now?\")"), "{dialogs}");
        let troops = of("module_troops");
        assert!(troops.contains("troops = _uw.replace_entry(troops, \"swadian_crossbowman\", [\"swadian_crossbowman\""), "{troops}");
        // level 22 is packed into the attributes field (level << 32 | agility 8 << 8 | strength 21), the rest kept
        assert!(troops.contains(&format!(", [], {}, 153,", (22u64 << 32) | (8 << 8) | 21)), "{troops}");
        assert!(troops.contains("# main:6"), "the patch names its source line: {troops}");
    }

    /// Simulates `uw_runtime.replace_body/prepend_ops/append_ops` on a single marker `["NATIVE"]`.
    fn apply_block_patches(patches: &[Patch], module: &str, entry: &str, path: &[usize]) -> Vec<String> {
        let mut ops = vec!["NATIVE".to_owned()];
        for p in patches.iter().filter(|p| p.module == module && p.entry == entry && p.path == path) {
            let names: Vec<String> = p.ops.iter().map(|op| op.name.clone()).collect();
            match p.action {
                Action::ReplaceBody => ops = names,
                Action::Prepend => {
                    let mut next = names;
                    next.extend(ops);
                    ops = next;
                }
                Action::Append => ops.extend(names),
                _ => {}
            }
        }
        ops
    }

    /// G1.1 (#1): `override script.game_start when c` must close its `try_end` right after Native's body so
    /// variable initializers and `on game.start` listeners always run once after whichever branch executed.
    #[test]
    fn conditional_game_start_runs_initializers_and_listeners_after_both_branches() {
        let atlas = edit_atlas();
        let files_a = [
            ("main.uw", "import a\nimport b\nvar x = 5\non game.start {\n  x += 1\n}\n"),
            ("features/a.uw", "var w = 0\noverride script.game_start {\n  w += 1\n  native()\n  w += 2\n}\n"),
            ("features/b.uw", "var c = 0\noverride script.game_start when c == 1 {\n  c = 2\n}\non game.start {\n  c += 3\n}\n"),
        ];
        let files_b = [
            ("main.uw", "import b\nimport a\nvar x = 5\non game.start {\n  x += 1\n}\n"),
            ("features/a.uw", "var w = 0\noverride script.game_start {\n  w += 1\n  native()\n  w += 2\n}\n"),
            ("features/b.uw", "var c = 0\noverride script.game_start when c == 1 {\n  c = 2\n}\non game.start {\n  c += 3\n}\n"),
        ];
        for files in [files_a, files_b] {
            let dir = project(&files);
            let lowered = lower_project(&dir, &atlas, &SlotLock::new(), false).unwrap_or_else(|e| panic!("{e:?}"));
            let _ = fs::remove_dir_all(&dir);
            let checked = to_patches_with("t", &lowered, &atlas, &[], native_script_count(&atlas)).unwrap();
            let seq = apply_block_patches(&checked.patches, "module_scripts", "game_start", &[1]);
            let native_at = seq.iter().position(|n| n == "NATIVE").expect("Native kept");
            assert_eq!(seq.get(native_at.wrapping_sub(1)).map(String::as_str), Some("else_try"), "{seq:?}");
            assert_eq!(
                seq.get(native_at + 1).map(String::as_str),
                Some("try_end"),
                "conditional split must close immediately after NATIVE, before var inits and on game.start: {seq:?}"
            );
            // var inits (`assign` for x/w/c) and both `on game.start` listeners (`val_add`) run AFTER the closing try_end
            let after_split = &seq[native_at + 2..];
            assert!(after_split.iter().any(|n| n == "assign"), "var inits must run after split: {seq:?}");
            assert!(
                after_split.iter().filter(|n| n.as_str() == "val_add").count() >= 3,
                "both `on game.start` listeners + wrap after must run after split: {seq:?}"
            );
            // balanced try_begin / try_end
            let opens = seq.iter().filter(|n| n.as_str() == "try_begin").count();
            let closes = seq.iter().filter(|n| n.as_str() == "try_end").count();
            assert_eq!(opens, closes, "unbalanced try blocks: {seq:?}");
        }
    }

    /// G1.1 (#6): `override menu.camp when c { ... }` must be locked in `native.lock`, unlike a plain `native()` wrap.
    #[test]
    fn conditional_menu_override_is_locked_unlike_a_wrap() {
        let atlas = edit_atlas();
        let dir_cond = project(&[("main.uw", "var n = 0\noverride menu.camp when n == 1 {\n  n += 1\n}\n")]);
        let lowered_cond = lower_project(&dir_cond, &atlas, &SlotLock::new(), false).unwrap_or_else(|e| panic!("{e:?}"));
        let _ = fs::remove_dir_all(&dir_cond);
        let locked_cond: Vec<String> = crate::native_guard::locked_entries(&lowered_cond, &atlas)
            .into_iter()
            .map(|e| format!("{}.{}", e.table, e.id))
            .collect();
        assert!(locked_cond.contains(&"menus.camp".to_owned()), "conditional menu override must lock: {locked_cond:?}");

        let dir_wrap = project(&[("main.uw", "var n = 0\noverride menu.camp {\n  n += 1\n  native()\n}\n")]);
        let lowered_wrap = lower_project(&dir_wrap, &atlas, &SlotLock::new(), false).unwrap_or_else(|e| panic!("{e:?}"));
        let _ = fs::remove_dir_all(&dir_wrap);
        let locked_wrap: Vec<String> = crate::native_guard::locked_entries(&lowered_wrap, &atlas)
            .into_iter()
            .map(|e| format!("{}.{}", e.table, e.id))
            .collect();
        assert!(!locked_wrap.contains(&"menus.camp".to_owned()), "plain menu wrap must not lock: {locked_wrap:?}");
    }

    /// G1.1 combinations: `when` + `-> T` + `native()` wrap + multiple listeners, and menu `when` + wrap +
    /// `on menu.camp.enter`, across different file import orders.
    #[test]
    fn conditional_combinations_preserve_ordering_in_every_file_order() {
        let atlas = edit_atlas();
        for imports in ["import a\nimport b\nimport c\n", "import c\nimport b\nimport a\n", "import b\nimport a\nimport c\n"] {
            let dir = project(&[
                ("main.uw", imports),
                (
                    "features/a.uw",
                    "var w = 0\n\
                     override script.game_get_troop_wage {\n  w += 1\n  native()\n  w += 2\n}\n\
                     override menu.camp {\n  w += 3\n  native()\n  w += 4\n}\n",
                ),
                (
                    "features/b.uw",
                    "var m = 0\n\
                     override script.game_get_troop_wage(troop, party) -> number when troop == troop.player {\n  return 0\n}\n\
                     override menu.camp when m == 1 {\n  m = 2\n}\n",
                ),
                (
                    "features/c.uw",
                    "var l = 0\n\
                     on game.get_troop_wage {\n  l += 1\n}\n\
                     on game.get_troop_wage {\n  l += 2\n}\n\
                     on menu.camp.enter {\n  l += 3\n}\n",
                ),
            ]);
            let lowered = lower_project(&dir, &atlas, &SlotLock::new(), false).unwrap_or_else(|e| panic!("{e:?}"));
            let _ = fs::remove_dir_all(&dir);
            let checked = to_patches_with("t", &lowered, &atlas, &[], native_script_count(&atlas)).unwrap();

            // 1) script hook: wrap before -> conditional (`-> number` vs NATIVE) -> try_end -> wrap after & listeners
            let wage = apply_block_patches(&checked.patches, "module_scripts", "game_get_troop_wage", &[1]);
            let nat = wage.iter().position(|n| n == "NATIVE").expect("NATIVE");
            assert_eq!(wage.get(nat - 1).map(String::as_str), Some("else_try"), "{imports}: {wage:?}");
            assert_eq!(wage.get(nat + 1).map(String::as_str), Some("try_end"), "{imports}: {wage:?}");
            assert!(wage[..nat].contains(&"set_trigger_result".to_owned()), "{imports}: {wage:?}");
            assert!(wage[..nat].starts_with(&["try_begin".to_owned(), "val_add".to_owned(), "try_end".to_owned()]), "{imports}: {wage:?}");
            assert_eq!(
                wage[nat + 2..].iter().filter(|n| n.as_str() == "val_add").count(),
                3,
                "wrap after + 2 listeners must all run after split: {imports}: {wage:?}"
            );
            assert_eq!(
                wage.iter().filter(|n| n.as_str() == "try_begin").count(),
                wage.iter().filter(|n| n.as_str() == "try_end").count(),
                "balanced try blocks: {wage:?}"
            );

            // 2) menu: wrap before -> conditional (m = 2 vs NATIVE) -> try_end -> wrap after -> on menu.camp.enter
            let camp = apply_block_patches(&checked.patches, "module_game_menus", "camp", &[4]);
            let nat = camp.iter().position(|n| n == "NATIVE").expect("NATIVE");
            assert_eq!(camp.get(nat - 1).map(String::as_str), Some("else_try"), "{imports}: {camp:?}");
            assert_eq!(camp.get(nat + 1).map(String::as_str), Some("try_end"), "{imports}: {camp:?}");
            assert!(camp[..nat].starts_with(&["try_begin".to_owned(), "val_add".to_owned(), "try_end".to_owned()]), "{imports}: {camp:?}");
            assert_eq!(
                camp[nat + 2..].iter().filter(|n| n.as_str() == "val_add").count(),
                2,
                "wrap after + on menu.camp.enter must run after split: {imports}: {camp:?}"
            );
            assert_eq!(
                camp.iter().filter(|n| n.as_str() == "try_begin").count(),
                camp.iter().filter(|n| n.as_str() == "try_end").count(),
                "balanced try blocks: {camp:?}"
            );
        }
    }

    /// G1.3 (#3): a pure UW function call in `override script.x when c` writes `reg0`; the emitted conditional
    /// must save `reg0` before `try_begin` and restore it before both the override body and Native's body.
    #[test]
    fn conditional_script_when_with_uw_fn_saves_and_restores_reg0() {
        let atlas = edit_atlas();
        let dir = project(&[(
            "main.uw",
            "var n = 0\n\
             fn is_special(t: troop) -> bool {\n  return t == troop.player\n}\n\
             override script.game_get_troop_wage(troop, party) -> number when is_special(troop) {\n  return 0\n}\n",
        )]);
        let lowered = lower_project(&dir, &atlas, &SlotLock::new(), false).unwrap_or_else(|e| panic!("{e:?}"));
        let _ = fs::remove_dir_all(&dir);
        let checked = to_patches_with("t", &lowered, &atlas, &[], native_script_count(&atlas)).unwrap();
        let patches: Vec<&Patch> = checked
            .patches
            .iter()
            .filter(|p| p.module == "module_scripts" && p.entry == "game_get_troop_wage")
            .collect();
        let text = uw_emit::section("module_scripts", &patches, false);
        assert!(text.contains("(assign, \":_uw_cond_reg0_game_get_troop_wage\", reg0)"), "must save reg0 before cond:\n{text}");
        let else_at = text.find("else_try").expect("else_try");
        let restore = "(assign, reg0, \":_uw_cond_reg0_game_get_troop_wage\")";
        assert!(text[..else_at].contains(restore), "must restore reg0 before new body:\n{text}");
        assert!(text[else_at..].contains(restore), "must restore reg0 before Native body:\n{text}");
    }

    /// A project with one flow (`escort.follow`, started by `go`) for the `flows.lock` tests (D6).
    fn flow_project() -> std::path::PathBuf {
        project(&[
            ("main.uw", "import escort\n"),
            (
                "features/escort.uw",
                "var ticks = 0\nfn follow() {\n    wait 1 second\n    ticks += 1\n}\nfn go() {\n    start follow()\n}\n",
            ),
        ])
    }

    #[test]
    fn flows_lock_is_byte_identical_on_the_second_build() {
        let dir = flow_project();
        let staging = dir.join("no-build-yet");
        let first = lower_project(&dir, kit_atlas(), &SlotLock::new(), false).unwrap();
        assert_eq!(first.flows.len(), 1, "the escort flow lowers");
        assert_eq!((first.flows[0].feature.as_str(), first.flows[0].name.as_str()), ("escort", "follow"));
        let outcome = update_flows_lock(&dir, first.flows_lock.clone(), &first.flows, &[], &staging, true).unwrap();
        assert!(outcome.wrote && outcome.started == 1, "{outcome:?}");
        let text = fs::read_to_string(dir.join(FLOWS_LOCK_FILE)).unwrap();
        assert!(text.contains("follow = { fid = 1, gen = 1, fingerprint = \""), "{text}");
        // second build, same sources: nothing grows, nothing is rewritten, same bytes
        let again = lower_project(&dir, kit_atlas(), &first.slot_lock, false).unwrap();
        let outcome = update_flows_lock(&dir, again.flows_lock.clone(), &again.flows, &[], &staging, false).unwrap();
        assert!(!outcome.wrote, "{outcome:?}");
        assert_eq!(
            (outcome.started, outcome.gen_bumped, outcome.retired, outcome.reused),
            (0, 0, 0, 0),
            "{outcome:?}"
        );
        assert_eq!(fs::read_to_string(dir.join(FLOWS_LOCK_FILE)).unwrap(), text);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn renaming_a_flow_retires_its_fid_and_starts_the_new_name_above_it() {
        let dir = flow_project();
        let staging = dir.join("no-build-yet");
        let first = lower_project(&dir, kit_atlas(), &SlotLock::new(), false).unwrap();
        update_flows_lock(&dir, first.flows_lock.clone(), &first.flows, &[], &staging, true).unwrap();
        fs::write(
            dir.join("features/escort.uw"),
            "var ticks = 0\nfn follow_me() {\n    wait 1 second\n    ticks += 1\n}\nfn go() {\n    start follow_me()\n}\n",
        )
        .unwrap();
        let renamed = lower_project(&dir, kit_atlas(), &first.slot_lock, false).unwrap();
        let outcome = update_flows_lock(&dir, renamed.flows_lock.clone(), &renamed.flows, &[], &staging, false).unwrap();
        assert_eq!((outcome.started, outcome.retired), (1, 1), "{outcome:?}");
        let lock = FlowsLock::parse(&fs::read_to_string(dir.join(FLOWS_LOCK_FILE)).unwrap()).unwrap();
        let old = lock.get("escort", "follow").unwrap();
        assert!(old.retired && old.fid == 1, "{old:?}");
        let new = lock.get("escort", "follow_me").unwrap();
        assert!(!new.retired && new.fid == 2, "{new:?}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_missing_flows_lock_after_a_previous_build_is_refused() {
        let dir = flow_project();
        let staging = dir.join("staging");
        fs::create_dir_all(&staging).unwrap();
        let lowered = lower_project(&dir, kit_atlas(), &SlotLock::new(), false).unwrap();
        let refused = update_flows_lock(&dir, lowered.flows_lock.clone(), &lowered.flows, &[], &staging, false).unwrap_err();
        assert!(
            refused.contains("flows.lock is missing") && refused.contains("SAVE-BREAKING"),
            "{refused}"
        );
        assert!(!dir.join(FLOWS_LOCK_FILE).exists(), "nothing was written");
        // the first build is not refused, and neither is a build without any flow
        assert!(update_flows_lock(&dir, lowered.flows_lock.clone(), &lowered.flows, &[], &staging, true).is_ok());
        let _ = fs::remove_dir_all(&dir);
        let dir = project(&[("main.uw", "var a = 1\n")]);
        fs::create_dir_all(dir.join("staging")).unwrap();
        let outcome = update_flows_lock(&dir, FlowsLock::new(), &[], &[], &dir.join("staging"), false).unwrap();
        assert!(outcome.wrote && outcome.started == 0, "first build writes even an empty lock: {outcome:?}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn relock_paths_split_between_the_flows_and_native_locks() {
        let flow = FlowMeta {
            feature: "escort".to_owned(),
            name: "follow".to_owned(),
            fid: 1,
            fingerprint: 0xaa11,
            states: 2,
            clocks: Default::default(),
        };
        let native_paths: std::collections::BTreeSet<String> = ["scripts.game_start".to_owned()].into_iter().collect();
        let (flows, natives) = split_relock(
            &["escort.follow".to_owned(), "scripts.game_start".to_owned(), "all".to_owned()],
            &[flow],
            &native_paths,
        );
        assert_eq!(flows, ["escort.follow"]);
        assert_eq!(natives, ["scripts.game_start", "all"], "`all` stays Native's");

        // a flows relock through the same update the build runs resets the gen
        let dir = flow_project();
        let staging = dir.join("no-build-yet");
        let lowered = lower_project(&dir, kit_atlas(), &SlotLock::new(), false).unwrap();
        update_flows_lock(&dir, lowered.flows_lock.clone(), &lowered.flows, &[], &staging, true).unwrap();
        let mut lock = FlowsLock::parse(&fs::read_to_string(dir.join(FLOWS_LOCK_FILE)).unwrap()).unwrap();
        lock.grow(&[("escort", "follow", "00000000000000ff")]); // a shape change: gen 2
        fs::write(dir.join(FLOWS_LOCK_FILE), lock.to_text()).unwrap();
        // a fresh lowering reads the gen-2 lock back in (D6 wiring), so the relock below
        // acts on the entry the file actually carries
        let relowered = lower_project(&dir, kit_atlas(), &lowered.slot_lock, false).unwrap();
        let outcome = update_flows_lock(
            &dir,
            relowered.flows_lock.clone(),
            &relowered.flows,
            &["escort.follow".to_owned()],
            &staging,
            false,
        )
        .unwrap();
        assert_eq!(outcome.relocked, ["escort.follow"], "{outcome:?}");
        let lock = FlowsLock::parse(&fs::read_to_string(dir.join(FLOWS_LOCK_FILE)).unwrap()).unwrap();
        let entry = lock.get("escort", "follow").unwrap();
        assert_eq!(entry.r#gen, 1, "relock resets the gen");
        assert_eq!(entry.fingerprint, format!("{:016x}", lowered.flows[0].fingerprint));
        let _ = fs::remove_dir_all(&dir);
    }

    // --- Checker + scale-lock gate inside the gated lowering (W9-16 K1; migrated from
    // `build.rs`, where the gate used to run after both locks were written) ---

    /// The checker findings of a one-file project through the gated lowering: `Ok` carries the
    /// warnings, `Err(Checker)` the findings of a refused build.
    fn gated_checker_problems(dir: &Path) -> Vec<Problem> {
        match lower_project_gated(dir, kit_atlas(), &SlotLock::new(), false) {
            Ok(gated) => gated.checker,
            Err(LowerProjectError::Checker(diags)) => diags,
            Err(LowerProjectError::Problems(problems)) => panic!("lowering problems: {problems:?}"),
            Err(LowerProjectError::ScaleGuard(problem, _)) => panic!("scale guard: {}", problem.render()),
        }
    }

    #[test]
    fn core_checker_surfaces_e2_e3_w2_and_suppresses_w3() {
        // E2: text + number is a type mismatch (error) and refuses the gated lowering.
        let dir = project(&[("main.uw", "const X = \"hi\" + 1\n")]);
        let diags = gated_checker_problems(&dir);
        let e2 = diags.iter().find(|d| d.code == uw_core::error::E0302_TYPE_MISUSE).expect("an E2 finding");
        assert!(e2.is_error());
        assert!(e2.render().starts_with("error[E0302]:") && e2.render().contains("`+` needs numbers, found text and number"), "{}", e2.render());
        assert_eq!(problem_split(&diags).0, 1, "{:?}", diags.iter().map(|d| d.code).collect::<Vec<_>>());
        let _ = fs::remove_dir_all(&dir);

        // E3 (`int` as a type word) is rejected by the core parser before the checker runs in
        // this tree, so a file written that way surfaces the parser's rejection instead.
        let dir = project(&[("main.uw", "fn f(x: int) {\n}\n")]);
        match lower_project_gated(&dir, kit_atlas(), &SlotLock::new(), false) {
            Err(LowerProjectError::Problems(problems)) => {
                let text = problems.iter().map(Problem::render).collect::<Vec<_>>().join("\n");
                assert!(problems[0].code == "E0303", "{problems:?}");
                assert!(text.starts_with("error[E0303]: 'int' is not a UW type; every number is 'number'"), "{text}");
                assert!(text.contains("= help: write 'number' instead of 'int'"), "{text}");
            }
            other => panic!("expected the parser's problems, got {}", if other.is_ok() { "Ok" } else { "a gate refusal" }),
        }
        let _ = fs::remove_dir_all(&dir);

        // W2: a fractional constant into a known whole-number (Raw) setter warns, never errors
        // (the receiver is a declared `agent` var, so the snippet also lowers).
        let dir = project(&[("main.uw", "var hero: agent\nfn f() {\n    hero.speed_modifier = 1.5\n}\n")]);
        let diags = gated_checker_problems(&dir);
        assert!(diags.iter().any(|d| d.code == uw_core::error::W0302_FRACTION_TO_WHOLE && !d.is_error()), "{:?}", diags.iter().map(|d| d.code).collect::<Vec<_>>());
        let (errors, warnings, _) = problem_split(&diags);
        assert_eq!((errors, warnings), (0, 1));
        let _ = fs::remove_dir_all(&dir);

        // W3 (assumed number) is suppressed per finding, like the golden harness.
        let dir = project(&[("main.uw", "const X = gold\n")]);
        let diags = gated_checker_problems(&dir);
        assert!(!diags.is_empty() && diags.iter().all(|d| d.code == uw_core::error::W0303_ASSUMED_NUMBER));
        let (errors, warnings, suppressed) = problem_split(&diags);
        assert_eq!((errors, warnings), (0, 0));
        assert!(suppressed >= 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn checker_problem_json_carries_code_severity_and_columns() {
        let dir = project(&[("main.uw", "const X = \"hi\" + 1\n")]);
        let diags = gated_checker_problems(&dir);
        let d = diags.iter().find(|d| d.code == uw_core::error::E0302_TYPE_MISUSE).expect("an E2 finding");
        let mut notes = crate::anlam::TrapNotes::default();
        let v = crate::build::checker_problem_json(&dir, d, &mut notes);
        assert_eq!(v["event"], "error");
        assert_eq!(v["severity"], "error");
        assert_eq!(v["code"], "E0302");
        assert_eq!(v["line"], 1);
        assert!(v["column"].as_u64().is_some_and(|c| c >= 1), "{v}");
        assert!(v["file"].as_str().is_some_and(|f| f.ends_with("main.uw")), "{v}");
        assert!(v["help"].as_str().is_some_and(|h| h.contains("write a number on each side of `+`")), "{v}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn from_error_keeps_the_catalog_code_and_prints_one_help_prefix() {
        // L13: every core lowering/parser code survives into Problem (not the literal "uw"),
        // and an embedded `help:` line does not become `= help: help:`.
        for short in ["E1", "E4", "E5", "E6", "E7", "E8"] {
            let err = uw_core::Error {
                file: "main.uw".to_owned(),
                line: 0,
                message: "first line\nhelp: second line".to_owned(),
                span: None,
                code: short,
            };
            let p = Problem::from_error(&err, "main.uw".to_owned(), None);
            let long = uw_core::error::canonical_code(short);
            if short == "E7" {
                assert_eq!(p.code, "E0307", "{short}");
                let rendered = p.render();
                assert!(rendered.starts_with("error[E0307]: first line"), "{rendered}");
                assert!(rendered.contains("= help: second line"), "{rendered}");
                assert!(!rendered.contains("help: help:"), "{rendered}");
            } else {
                assert_eq!(p.code, long, "{short}");
                assert_eq!(p.code, uw_core::error::canonical_code(long), "{short}");
            }
            assert_eq!(p.help.as_deref(), Some("second line"), "{short}");
        }
        // An uncatalogued lowering error keeps the historical plain `error:` frame.
        let plain = Problem::from_error(
            &uw_core::Error { file: "main.uw".to_owned(), line: 0, message: "plain".to_owned(), ..Default::default() },
            "main.uw".to_owned(),
            None,
        );
        assert_eq!(plain.code, "uw");
        assert!(plain.render().starts_with("error: plain"), "{}", plain.render());
    }

    #[test]
    fn build_gate_and_uw_check_read_the_same_checker_loop() {
        // SAL-A03: the gated build and `uw check` consume the one loop — same findings, same
        // order, same codes/severities over the same project, whichever entry ran them.
        let dir = project(&[
            ("main.uw", "const X = \"hi\" + 1\nconst Y = gold\n"),
            ("features/a.uw", "fn f() {\n    a.speed_modifier = 1.5\n}\n"),
        ]);
        let gated = gated_checker_problems(&dir);
        let checked = project_checker_problems(&dir);
        let shape = |ps: &[Problem]| {
            ps.iter().map(|p| (p.path.clone(), p.code, p.severity, p.message.clone())).collect::<Vec<_>>()
        };
        assert_eq!(shape(&gated), shape(&checked), "one loop, one finding list");
        assert_eq!(problem_split(&gated), problem_split(&checked));
        assert!(gated.iter().any(|p| p.code == "E0302" && p.is_error()));
        assert!(gated.iter().any(|p| p.code == "W0303"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn lowering_problems_carry_uw_code_and_error_severity() {
        // The new fields must not change the historical lowering frame (`error:`, no code).
        let plain = Problem::plain("boom".into());
        assert_eq!((plain.code, plain.severity), ("uw", uw_diag::Severity::Error));
        let warn = Problem::warning("careful".into());
        assert_eq!((warn.code, warn.severity.word()), ("uw", "warning"));
        assert!(!warn.is_error());
    }

    #[test]
    fn declared_scales_lock_into_slots_lock_once_and_then_bytes_hold() {
        // `1.5` is a fractional literal (Milli), `100` a whole one (Raw). The gated lowering
        // lands them in the in-memory lock; `run` writes that lock once, and a second build
        // (the written lock read back) locks the same scales: not one byte moves.
        let dir = project(&[("main.uw", "var troop.loyalty = 1.5\nvar agent.stamina = 100\n")]);
        let incoming = SlotLock::parse("[troop]\nloyalty = 520\n").unwrap();
        let first = lower_project_gated(&dir, kit_atlas(), &incoming, false).unwrap();
        assert!(first.scale_changed);
        let lock = &first.lowered.slot_lock;
        assert_eq!(lock.scale("troop", "loyalty"), Some(uw_core::ty::Scale::Milli));
        assert_eq!(lock.scale("agent", "stamina"), Some(uw_core::ty::Scale::Raw));
        let text = lock.to_text();
        assert!(text.contains("loyalty = 520"), "the placement is kept:\n{text}");
        let again = lower_project_gated(&dir, kit_atlas(), &SlotLock::parse(&text).unwrap(), false).unwrap();
        assert!(!again.scale_changed, "the same scales again change nothing");
        assert_eq!(again.lowered.slot_lock.to_text(), text);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn no_declared_scales_never_rewrites_slots_lock() {
        // No `var <kind>.<field> = <number>` declaration: the gated lowering locks no scale
        // (the old helper compared equal and left the file's bytes alone; here `run` likewise
        // writes only when a flag says something changed — the legacy `[modules]` upgrade is
        // the lowering's own change, not a scale lock).
        let dir = project(&[("main.uw", "fn f() {\n}\n")]);
        let incoming = SlotLock::parse("[troop]\nloyalty=520\n").unwrap();
        let gated = lower_project_gated(&dir, kit_atlas(), &incoming, false).unwrap();
        assert!(!gated.scale_changed);
        assert!(!gated.placements_changed);
        assert_eq!(gated.lowered.slot_lock.scales().count(), 0, "no scale was locked");
        assert_eq!(gated.lowered.slot_lock.scale("troop", "loyalty"), None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn scale_guard_refusal_aborts_before_lowering() {
        let dir = project(&[("main.uw", "var troop.loyalty = 1.5\n")]);
        let lock = SlotLock::parse("[schema]\nformat = 2\nsave_schema = 0\n\n[scale]\n\"troop.loyalty\" = \"raw\"\n").unwrap();
        match lower_project_gated(&dir, kit_atlas(), &lock, false) {
            Err(LowerProjectError::ScaleGuard(problem, _)) => {
                assert_eq!(problem.code, "E0307");
                let rendered = problem.render();
                assert!(
                    rendered.starts_with("error[E0307]: save break: field 'troop.loyalty' was \"raw\" in slots.lock and is now \"milli\""),
                    "{rendered}"
                );
                assert!(rendered.contains("= help: keep its scale as \"raw\", or give the field a new name"), "{rendered}");
            }
            Err(LowerProjectError::Checker(_)) => panic!("expected the scale guard, got checker findings"),
            Err(LowerProjectError::Problems(problems)) => panic!("expected the scale guard, got {problems:?}"),
            Ok(_) => panic!("expected the scale guard refusal"),
        }
        let _ = fs::remove_dir_all(&dir);
    }

    // --- `run`-level gate tests (W9-16 K1 atomicity): a bogus Python 2.7 stops the build
    // deterministically after the overlay is emitted, so the lock files and the overlay are
    // where the gate's effect (or non-effect) is observed. The fixture plants
    // `target/uw-staging/atlas.json` in the project so `build_work_dir` keeps the whole build
    // inside the temp project (the `build.rs` experiment-fixture pattern). ---

    fn gate_atlas() -> PathBuf {
        // The kit atlas (like `kit_atlas`): the stripped golden fixture lacks ops the lowering
        // emits (`try_for_range`), which the old `build_checked`-level tests never exercised.
        Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../uw_core/tests/fixtures/atlas_kit.json")).to_path_buf()
    }

    fn gate_fixture(name: &str, main: &str) -> (PathBuf, PathBuf) {
        let root = std::env::temp_dir().join(format!("uw-gate-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let proj = root.join("proj");
        let atlas_dir = proj.join("target").join("uw-staging");
        fs::create_dir_all(&atlas_dir).unwrap();
        fs::copy(gate_atlas(), atlas_dir.join("atlas.json")).unwrap();
        fs::write(proj.join("main.uw"), main).unwrap();
        let kit = root.join("kit");
        fs::create_dir_all(&kit).unwrap();
        fs::write(kit.join("module_scripts.py"), "scripts = []\n").unwrap();
        (root, proj)
    }

    fn gate_options(root: &Path, proj: &Path) -> build::Options {
        build::Options {
            dir: proj.to_path_buf(),
            atlas: Some(gate_atlas()),
            kit: Some(root.join("kit")),
            python: Some(root.join("no-python.exe")),
            modules: None,
            install: false,
            debug: false,
            relock_native: false,
            relock: Vec::new(),
            save_break_ok: false,
            json: false,
            verbose: false,
            experiment: None,
        }
    }

    fn gate_overlay(proj: &Path) -> PathBuf {
        crate::setup::build_work_dir(proj, &mod_name(proj)).join("overlay")
    }

    #[test]
    fn checker_error_writes_no_lock_at_all() {
        // The atomicity proof (W9-16 K1): an E-error build that the lowering would have grown
        // both locks (`var agent.stamina` needs a new placement and a scale) leaves the seeded
        // `slots.lock` byte-for-byte and creates no `flows.lock` — the old gate ran after both
        // writes, so it left them behind.
        let (root, proj) = gate_fixture("checker-atomic", "var agent.stamina = 100\nconst X = \"hi\" + 1\n");
        let lock_path = proj.join(LOCK_FILE);
        let original = "[agent]\nloyalty=520\n";
        fs::write(&lock_path, original).unwrap();
        let err = run(gate_options(&root, &proj)).unwrap_err();
        assert!(err.contains("1 error found; nothing was built"), "{err}");
        assert_eq!(fs::read_to_string(&lock_path).unwrap(), original, "slots.lock is untouched");
        assert!(!proj.join(FLOWS_LOCK_FILE).exists(), "flows.lock was not created");
        assert!(!gate_overlay(&proj).join("module_scripts.py").exists(), "nothing was emitted");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn scale_guard_refusal_writes_no_lock_at_all() {
        let (root, proj) = gate_fixture("scale-atomic", "var troop.loyalty = 1.5\nvar agent.stamina = 100\n");
        let lock_path = proj.join(LOCK_FILE);
        let original = "[schema]\nformat = 2\nsave_schema = 0\n\n[scale]\n\"troop.loyalty\" = \"raw\"\n";
        fs::write(&lock_path, original).unwrap();
        let err = run(gate_options(&root, &proj)).unwrap_err();
        assert_eq!(err, "1 error found; nothing was built");
        assert!(!err.contains("Python 2.7 not found"), "{err}");
        assert_eq!(fs::read_to_string(&lock_path).unwrap(), original, "slots.lock is untouched");
        assert!(!proj.join(FLOWS_LOCK_FILE).exists(), "flows.lock was not created");
        assert!(!gate_overlay(&proj).join("module_scripts.py").exists(), "nothing was emitted");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn declared_scale_lands_in_slots_lock_before_the_kit_stop() {
        let (root, proj) = gate_fixture("scale-lands", "var troop.loyalty = 1.5\n");
        // The bogus Python stops the build only after locking and emit: observing the lock here
        // proves the scale landed before the kit run, on a build that then fails.
        let err = run(gate_options(&root, &proj)).unwrap_err();
        assert!(err.contains("Python 2.7 not found"), "{err}");
        let lock_path = proj.join(LOCK_FILE);
        let text = fs::read_to_string(&lock_path).unwrap();
        assert!(text.contains("[scale]") && text.contains("\"troop.loyalty\" = \"milli\""), "{text}");
        assert!(gate_overlay(&proj).join("module_scripts.py").is_file());
        // A second build locks the same scale: the lock bytes are identical.
        let err = run(gate_options(&root, &proj)).unwrap_err();
        assert!(err.contains("Python 2.7 not found"), "{err}");
        assert_eq!(fs::read(&lock_path).unwrap(), text.as_bytes());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn checker_warning_does_not_fail_the_build() {
        // The W2 warning prints but the build proceeds to the fixture's bogus Python, after the
        // overlay was emitted (the experiment tests' deterministic stop).
        let (root, proj) = gate_fixture("checker-warn", "var hero: agent\nfn f() {\n    hero.speed_modifier = 1.5\n}\n");
        let err = run(gate_options(&root, &proj)).unwrap_err();
        assert!(err.contains("Python 2.7 not found"), "{err}");
        assert!(gate_overlay(&proj).join("module_scripts.py").is_file());
        let _ = fs::remove_dir_all(&root);
    }

    /// C5.3: a core `new <kind>.<id> like <native> { field = value }` copies the Native record
    /// and changes the written fields through `patch_new_record` directly (no legacy front-end
    /// parse/check bridge on the `new` path).
    #[test]
    fn new_record_like_copies_the_native_record_and_changes_written_fields() {
        let atlas = edit_atlas();
        let dir = project(&[(
            "main.uw",
            "new troop.river_guard like swadian_crossbowman {\n  name = \"River Guard\"\n  level = 12\n}\n",
        )]);
        let lowered = lower_project(&dir, &atlas, &SlotLock::new(), false)
            .unwrap_or_else(|errors| panic!("lowering failed: {errors:?}"));
        let _ = fs::remove_dir_all(&dir);
        let schema = uw_decomp::records::Schema::from_path(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../kit-meta/records/troops.toml"
        ))
        .expect("the troops schema loads");
        let checked = to_patches_with(
            "t",
            &lowered,
            &atlas,
            &[schema],
            native_script_count(&atlas),
        )
        .unwrap_or_else(|error| panic!("patch failed: {error}"));
        let patch = checked
            .patches
            .iter()
            .find(|patch| patch.module == "module_troops" && patch.entry == "river_guard")
            .expect("the new troop is an appended module_troops record");
        let Action::NewRecord { value } = &patch.action else {
            panic!("expected NewRecord, got {:?}", patch.action);
        };
        assert!(value.starts_with("[\"river_guard\", \"River Guard\""), "{value}");
        assert!(value.contains("\"Swadian Crossbowmen\""), "the uncopied fields keep Native's: {value}");
        assert!(!value.contains("\"Swadian Crossbowman\""), "the written name replaced the copied one: {value}");
        // level 12 is packed into the attributes field (12 << 32 | agility 8 << 8 | strength 21).
        let packed = (12u64 << 32) | (8 << 8) | 21;
        assert!(value.contains(&packed.to_string()), "expected packed attributes {packed}: {value}");
    }
}
