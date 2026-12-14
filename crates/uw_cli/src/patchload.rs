//! A6.0 one-off raw experiment patch loader (ROADMAP A6.0): experiments the core
//! language cannot write yet (5, W-wait, 8, 15, I1) are written by hand as a small
//! Python file that calls `uw_runtime`'s `replace_body` / `prepend_ops` /
//! `append_ops` directly. This module loads such a patch without any language
//! support:
//!
//! * [`apply_experiment_text`] (used by [`cmd`]): copies a staging/overlay folder to
//!   a separate copy and appends the patch statements to the matching
//!   `module_*.py` wrapper **in the copy only**. The source staging folder and the
//!   kit folder are never written; overlapping or in-place destinations are refused.
//! * [`append_experiment_to_staging`] (the `uw build --experiment <dosya.py>` hook):
//!   appends the patch in place inside an already-fresh uw staging/overlay folder
//!   (it must carry `.uw-staging` or `.uw-overlay`), i.e. after UW's own wrappers
//!   were emitted and before the kit processes them.
//!
//! A patch is either a snippet of assignments such as
//! `scripts = _uw.append_ops(scripts, "game_start", 1, [(assign, reg0, reg0)])`
//! (appended to the wrapper of every table it names; a single-table patch is
//! appended whole, helpers included) or a complete hand-written wrapper file
//! (recognised by `from native_module_... import *`, installed under its own
//! `module_*.py` name). Op names are read from the patch calls (the first element
//! of each op tuple, or a bare op name in the ops list) and, when an atlas is
//! available, every one must be an operation the kit actually has; an unknown op
//! refuses the patch before anything is copied. The report line starts with
//! `DENEY YAMASI:` (A6.0: "rapora DENEY YAMASI basar") and is also written to
//! `.uw-experiment` in the patched folder.
//!
//! Adversarial inputs refuse loudly and never partially apply (W7-26): a patch
//! path that is a directory, malformed UTF-8 (or a NUL byte), an empty patch, a
//! duplicate assignment to one table (or to one module via two variables), a
//! table/module name that is not a plain file name (`../` traversal from the
//! atlas or the patch label), a destination that is a live UW folder
//! (`.uw-staging`/`.uw-overlay`/`.uw-mod`) or inside `.uw-backup`, and any
//! targeted table that exists neither as a wrapper in the target folder nor as
//! a module in the kit — all checked before anything is copied or written.

use std::collections::BTreeMap;
use std::fs;
use std::io::Read as _;
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;

/// Marker file written into every folder [`apply_experiment_text`] creates; a
/// non-empty folder without it is never deleted or overwritten.
pub const EXPERIMENT_MARKER: &str = ".uw-experiment";

const USAGE: &str = "usage:
  uw patchload --experiment <dosya.py|-> --staging <folder> [--out <copy>] [--atlas <atlas.json>] [--kit <kit folder>]
      one-off raw experiment patch (ROADMAP A6.0): copy --staging to --out (default <staging>-experiment),
      append the patch's uw_runtime calls (replace_body/prepend_ops/append_ops) to the matching
      module wrapper in the COPY and print a DENEY YAMASI report; the staging folder and the kit are never written;
      --experiment - reads the patch from stdin";

/// The `uw_runtime` patch functions an experiment patch may call.
const PATCH_FNS: [&str; 4] = ["replace_body", "prepend_ops", "append_ops", "append_triggers"];

/// Table variable -> module name, used when there is no atlas to read it from
/// (`uw_atlas::Table::{var,module}` wins when an atlas is given).
const FALLBACK_TABLES: [(&str, &str); 13] = [
    ("scripts", "module_scripts"),
    ("game_menus", "module_game_menus"),
    ("mission_templates", "module_mission_templates"),
    ("dialogs", "module_dialogs"),
    ("simple_triggers", "module_simple_triggers"),
    ("triggers", "module_triggers"),
    ("presentations", "module_presentations"),
    ("items", "module_items"),
    ("troops", "module_troops"),
    ("factions", "module_factions"),
    ("parties", "module_parties"),
    ("strings", "module_strings"),
    ("scenes", "module_scenes"),
];

/// What an applied experiment patch did.
#[derive(Debug)]
pub struct Applied {
    /// Folder that now carries the patch (the copy, or the staging folder itself
    /// for [`append_experiment_to_staging`]).
    pub dest: PathBuf,
    /// Op names seen in the patch calls, in first-use order.
    pub ops: Vec<String>,
    /// Wrapper files in `dest` that received the patch.
    pub files: Vec<PathBuf>,
    /// The one-line `DENEY YAMASI: ...` report (also the `.uw-experiment` content).
    pub report: String,
}

/// Command entry point: `uw patchload --experiment <file.py|-> --staging <folder>
/// [--out <copy>] [--atlas <atlas.json>] [--kit <kit folder>]`.
///
/// The integrator wires the A6.0 form (`uw build --experiment <dosya.py>`) to
/// [`append_experiment_to_staging`] on the fresh overlay instead.
pub fn cmd(args: &[String]) -> ExitCode {
    let mut experiment: Option<String> = None;
    let mut staging: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    let mut atlas_path: Option<PathBuf> = None;
    let mut kit: Option<PathBuf> = None;
    let mut positional: Vec<String> = Vec::new();
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--experiment" => match it.next() {
                Some(value) => experiment = Some(value.clone()),
                None => return crate::fail("--experiment needs a file (or - for stdin)"),
            },
            "--staging" => match it.next() {
                Some(value) => staging = Some(PathBuf::from(value)),
                None => return crate::fail("--staging needs a folder"),
            },
            "--out" => match it.next() {
                Some(value) => out = Some(PathBuf::from(value)),
                None => return crate::fail("--out needs a folder"),
            },
            "--atlas" => match it.next() {
                Some(value) => atlas_path = Some(PathBuf::from(value)),
                None => return crate::fail("--atlas needs a path"),
            },
            "--kit" => match it.next() {
                Some(value) => kit = Some(PathBuf::from(value)),
                None => return crate::fail("--kit needs a folder"),
            },
            _ if arg.starts_with('-') && arg != "-" => {
                return crate::fail(&format!("unexpected argument '{arg}'\n{USAGE}"));
            }
            _ => positional.push(arg.clone()),
        }
    }
    // Two positionals read as `--experiment <file> <staging>` for convenience.
    let mut pos = positional.into_iter();
    if experiment.is_none() {
        experiment = pos.next();
    }
    if staging.is_none() {
        pos.next().map(|value| staging = Some(PathBuf::from(value)));
    }
    let Some(experiment) = experiment else {
        return crate::fail(&format!("which experiment patch?\n{USAGE}"));
    };
    let Some(staging) = staging else {
        return crate::fail(&format!(
            "which staging folder should the patch land in?\n{USAGE}"
        ));
    };
    let (source, label) = if experiment == "-" {
        let mut bytes = Vec::new();
        if let Err(err) = std::io::stdin().read_to_end(&mut bytes) {
            return crate::fail(&format!("stdin: {err}"));
        }
        match decode_patch_bytes(&bytes, "-") {
            Ok(text) => (text, experiment),
            Err(message) => return crate::fail(&message),
        }
    } else {
        match read_patch_file(Path::new(&experiment)) {
            Ok(pair) => pair,
            Err(message) => return crate::fail(&message),
        }
    };
    // Op validation happens "where available": an explicit --atlas must load, a
    // missing one only skips validation (and says so in the report).
    let atlas = match &atlas_path {
        Some(path) => match uw_atlas::Atlas::from_path(path) {
            Ok(atlas) => Some(atlas),
            Err(err) => return crate::fail(&format!("{}: {err}", path.display())),
        },
        None => crate::atlas_path(None)
            .ok()
            .and_then(|path| uw_atlas::Atlas::from_path(path).ok()),
    };
    match apply_experiment_text(
        &staging,
        &source,
        &label,
        out.as_deref(),
        atlas.as_ref(),
        kit.as_deref(),
    ) {
        Ok(applied) => {
            println!("{}", applied.report);
            for file in &applied.files {
                println!("patched   {}", file.display());
            }
            println!(
                "done      patched copy in {} (the staging folder is untouched)",
                applied.dest.display()
            );
            ExitCode::SUCCESS
        }
        Err(message) => crate::fail(&message),
    }
}

/// Read a patch file as text, refusing loudly (before anything is copied or
/// written): a directory passed as the patch file, malformed UTF-8, and a NUL
/// byte are all named in the error instead of surfacing as opaque OS errors.
pub(crate) fn read_patch_file(path: &Path) -> Result<(String, String), String> {
    let label = path.display().to_string();
    if path.is_dir() {
        return Err(format!(
            "{label}: is a directory, not a patch file; refusing the experiment patch"
        ));
    }
    let bytes = fs::read(path).map_err(|e| format!("{label}: {e}"))?;
    let text = decode_patch_bytes(&bytes, &label)?;
    Ok((text, label))
}

/// Strictly decode patch bytes: valid UTF-8 only, and no NUL byte (a NUL in a
/// Python source file is malformed text that would otherwise be copied into a
/// wrapper verbatim).
fn decode_patch_bytes(bytes: &[u8], label: &str) -> Result<String, String> {
    let text = std::str::from_utf8(bytes).map_err(|err| {
        format!("{label}: the experiment patch is not valid UTF-8 ({err}); refusing the patch")
    })?;
    if text.contains('\0') {
        return Err(format!(
            "{label}: the experiment patch contains a NUL byte; refusing the patch"
        ));
    }
    Ok(text.to_owned())
}

/// A module name is usable as a file stem only when it is a plain identifier:
/// non-empty, ASCII alphanumerics and `_`, starting with a letter or `_`. This
/// refuses `.`/`..`, path separators, drive or UNC spellings and absolute
/// paths, so a table module coming from an atlas (or a patch label) can never
/// make a write land outside the destination folder.
fn is_plain_module_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .next()
            .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn refuse_plain_module(module: &str, label: &str, var: &str) -> Result<(), String> {
    if is_plain_module_name(module) {
        Ok(())
    } else {
        Err(format!(
            "{label}: patch targets table `{var}` whose module name `{module}` is not a plain \
             module file name (path traversal and separators are refused); refusing the patch, \
             nothing was copied or written"
        ))
    }
}

/// Copy `staging` to `out` (default: `<staging>-experiment` next to it) and apply
/// the experiment patch inside the copy. `staging` is only read. Refuses, before
/// copying anything: an unknown op (when `atlas` is given), a patch that names no
/// known table, a destination that is the staging folder itself / inside it /
/// contains it, and any destination or staging folder overlapping the kit
/// (explicit `kit`, else the kit found from `staging`, else a `Module_system*`
/// folder carrying `build_module.bat`).
pub fn apply_experiment_text(
    staging: &Path,
    source: &str,
    label: &str,
    out: Option<&Path>,
    atlas: Option<&uw_atlas::Atlas>,
    kit: Option<&Path>,
) -> Result<Applied, String> {
    let staging = abs_path(staging);
    if !staging.is_dir() {
        return Err(format!("{} is not a staging folder", staging.display()));
    }
    let patch = parse_patch(source, label, atlas)?;
    let dest = match out {
        Some(out) => abs_path(out),
        None => default_out(&staging),
    };
    let kit = resolve_kit(&staging, kit);
    refuse_overlaps(&dest, &staging, "destination", "staging folder")?;
    refuse_kit_overlap(&[&dest, &staging], kit.as_deref())?;
    refuse_internal_dest(&dest)?;
    // Every targeted table must be resolvable before the destination is reset
    // or anything is copied, so a refused patch leaves no copy behind.
    preflight_targets(&staging, &patch, kit.as_deref(), label)?;

    // Reset only a folder we made (or an empty one); never touch a foreign folder.
    if dest.exists() {
        if !dest.is_dir() {
            return Err(format!(
                "{} exists and is not a folder; refusing to replace it",
                dest.display()
            ));
        }
        let empty = fs::read_dir(&dest)
            .map_err(|e| format!("{}: {e}", dest.display()))?
            .next()
            .is_none();
        if !empty && !dest.join(EXPERIMENT_MARKER).is_file() {
            return Err(format!(
                "{} already exists and was not made by this command; refusing to replace it \
                 (pick --out <new folder>)",
                dest.display()
            ));
        }
        if !empty {
            fs::remove_dir_all(&dest).map_err(|e| format!("{}: {e}", dest.display()))?;
        }
    }
    crate::build::copy_tree(&staging, &dest)?;

    let files = write_patch_into(&dest, &patch, kit.as_deref())?;
    let applied = Applied {
        dest: dest.clone(),
        ops: patch.ops.clone(),
        files,
        report: report_line(label, &dest, &patch, atlas.is_some()),
    };
    write_marker(&dest, &applied.report)?;
    Ok(applied)
}

/// The `uw build --experiment` hook: append the patch inside a fresh uw staging
/// or overlay folder (`.uw-staging` / `.uw-overlay` marker required, the same
/// guard `uw_kitrun::stage` and `uw build` use) so the kit run that follows
/// applies it on top of UW's own output. Refuses kit overlap and unknown ops the
/// same way [`apply_experiment_text`] does. Call this on the overlay folder
/// before the kit runs (appending to a built `out/` is too late).
pub fn append_experiment_to_staging(
    staging: &Path,
    source: &str,
    label: &str,
    atlas: Option<&uw_atlas::Atlas>,
    kit: Option<&Path>,
) -> Result<Applied, String> {
    let staging = abs_path(staging);
    if !staging.is_dir() {
        return Err(format!("{} is not a staging folder", staging.display()));
    }
    if !staging.join(uw_kitrun::STAGING_MARKER).is_file() && !staging.join(".uw-overlay").is_file()
    {
        return Err(format!(
            "{} is not a uw staging/overlay folder (no {} or .uw-overlay); refusing to patch it in place \
             (use apply_experiment_text to patch a copy instead)",
            staging.display(),
            uw_kitrun::STAGING_MARKER
        ));
    }
    let patch = parse_patch(source, label, atlas)?;
    let kit = resolve_kit(&staging, kit);
    refuse_kit_overlap(&[&staging], kit.as_deref())?;
    refuse_inside_backup(&staging, "staging folder")?;
    // All targeted tables are checked before the first file is written, so a
    // multi-table patch never lands half-applied in the staging folder.
    preflight_targets(&staging, &patch, kit.as_deref(), label)?;
    let files = write_patch_into(&staging, &patch, kit.as_deref())?;
    let applied = Applied {
        dest: staging.clone(),
        ops: patch.ops.clone(),
        files,
        report: report_line(label, &staging, &patch, atlas.is_some()),
    };
    write_marker(&staging, &applied.report)?;
    Ok(applied)
}

// --- patch parsing (a tiny token scan; the patch itself is Python and runs in the kit) ---

#[derive(Debug, Clone)]
enum Tok {
    Ident(String),
    Sym(char),
}

#[derive(Debug)]
struct TokSpan {
    tok: Tok,
    start: usize,
    end: usize,
}

#[derive(Debug, Clone)]
struct Call {
    var: String,
    var_start: usize,
    /// Token index of the call's `(`.
    lparen: usize,
    /// The patch function called (`append_ops`, `append_triggers`, …): the ops
    /// list of an `append_triggers` call holds `(head, ops)` trigger tuples, so
    /// its heads must not be read as operation names.
    func: String,
}

#[derive(Debug)]
enum PatchKind {
    /// Snippet assignments, grouped by the table variable they rebind.
    Snippet,
    /// A complete hand-written `module_*.py` wrapper, installed under this file name.
    FullWrapper(String),
}

#[derive(Debug)]
struct Patch {
    kind: PatchKind,
    calls: Vec<Call>,
    ops: Vec<String>,
    /// Table variable -> module name (atlas wins over the fallback list).
    tables: BTreeMap<String, String>,
    /// `source` for a snippet (single target) or a full wrapper; for a
    /// multi-table snippet only the per-call slices are used.
    source: String,
}

/// Tokenises Python source just enough for patchload: identifiers and single
/// punctuation symbols, with string literals and `#` comments dropped (an op
/// name inside a message text must not count as a call). Spans are byte ranges
/// so assignment statements can be sliced back out of the source verbatim.
fn tokenize(source: &str) -> Vec<TokSpan> {
    let bytes = source.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        match b {
            b'#' => {
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
            }
            b'"' | b'\'' => {
                let quote = b;
                // Triple-quoted string?
                let triple = i + 2 < bytes.len() && bytes[i + 1] == quote && bytes[i + 2] == quote;
                let mut j = if triple { i + 3 } else { i + 1 };
                while j < bytes.len() {
                    if bytes[j] == b'\\' {
                        j += 2;
                        continue;
                    }
                    if triple {
                        if j + 2 < bytes.len()
                            && bytes[j] == quote
                            && bytes[j + 1] == quote
                            && bytes[j + 2] == quote
                        {
                            j += 3;
                            break;
                        }
                    } else if bytes[j] == quote {
                        j += 1;
                        break;
                    } else if bytes[j] == b'\n' {
                        break;
                    }
                    j += 1;
                }
                i = j.min(bytes.len());
            }
            b'_' | b'A'..=b'Z' | b'a'..=b'z' => {
                let start = i;
                while i < bytes.len() && (bytes[i] == b'_' || bytes[i].is_ascii_alphanumeric()) {
                    i += 1;
                }
                out.push(TokSpan {
                    tok: Tok::Ident(source[start..i].to_owned()),
                    start,
                    end: i,
                });
            }
            b'0'..=b'9' => {
                while i < bytes.len()
                    && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'.')
                {
                    i += 1;
                }
            }
            b' ' | b'\t' | b'\r' | b'\n' => i += 1,
            _ => {
                out.push(TokSpan {
                    tok: Tok::Sym(b as char),
                    start: i,
                    end: i + 1,
                });
                i += 1;
            }
        }
    }
    out
}

fn is_sym(span: &TokSpan, c: char) -> bool {
    matches!(&span.tok, Tok::Sym(s) if *s == c)
}

fn ident_of(span: &TokSpan) -> Option<&str> {
    match &span.tok {
        Tok::Ident(name) => Some(name),
        Tok::Sym(_) => None,
    }
}

/// `var = alias.<patch_fn>(` call sites, in source order.
fn patch_calls(tokens: &[TokSpan]) -> Vec<Call> {
    let mut calls = Vec::new();
    for i in 1..tokens.len() {
        if !matches!(ident_of(&tokens[i - 1]), Some(name) if PATCH_FNS.contains(&name))
            || !is_sym(&tokens[i], '(')
        {
            continue;
        }
        // var = alias . fn (
        if i >= 5
            && is_sym(&tokens[i - 2], '.')
            && is_sym(&tokens[i - 4], '=')
            && let (Some(var), Some(_alias)) = (ident_of(&tokens[i - 5]), ident_of(&tokens[i - 3]))
        {
            calls.push(Call {
                var: var.to_owned(),
                var_start: tokens[i - 5].start,
                lparen: i,
                func: ident_of(&tokens[i - 1]).unwrap_or_default().to_owned(),
            });
        }
    }
    calls
}

/// Op names of one patch call: the identifier starting each element of the ops
/// list (first tuple element or bare op name). A leading `neg` / `this_or_next`
/// flag names the real op that follows it, so both are taken (both are atlas
/// ops, so validation still works).
///
/// An `append_triggers` call is the exception: its list holds `(head, ops)`
/// trigger tuples, whose head (a symbolic `ti_*` constant or a numeric mission
/// trigger head) is not an operation. There only the identifiers inside the
/// tuples' own op lists count.
fn call_ops(tokens: &[TokSpan], call: &Call) -> Vec<String> {
    // The ops list is the first `[` at the call's own paren depth.
    let mut depth = 1usize; // inside the call's `(`
    let mut start = None;
    for (idx, span) in tokens.iter().enumerate().skip(call.lparen + 1) {
        if is_sym(span, '(') {
            depth += 1;
        } else if is_sym(span, ')') {
            depth -= 1;
            if depth == 0 {
                break;
            }
        } else if depth == 1 && is_sym(span, '[') {
            start = Some(idx);
            break;
        }
    }
    let Some(mut idx) = start else {
        return Vec::new();
    };
    if call.func == "append_triggers" {
        return trigger_ops(tokens, idx);
    }
    let mut ops = Vec::new();
    let (mut list_depth, mut paren_depth, mut expect_first) = (1usize, 0usize, true);
    idx += 1;
    while idx < tokens.len() && list_depth > 0 {
        let span = &tokens[idx];
        match &span.tok {
            Tok::Sym('[') => {
                list_depth += 1;
                expect_first = true;
            }
            Tok::Sym(']') => list_depth -= 1,
            Tok::Sym('(') => {
                paren_depth += 1;
                if list_depth == 1 && paren_depth == 1 {
                    expect_first = true;
                }
            }
            Tok::Sym(')') => paren_depth = paren_depth.saturating_sub(1),
            Tok::Sym(',') if list_depth == 1 && paren_depth == 0 => expect_first = true,
            Tok::Ident(name) if expect_first => {
                ops.push(name.clone());
                expect_first = false;
                // `neg`/`this_or_next` prefix: the next identifier is the op too.
                if (name == "neg" || name == "this_or_next") && paren_depth > 0 {
                    expect_first = true;
                }
            }
            _ => {}
        }
        idx += 1;
    }
    ops
}

/// Op names inside the trigger tuples of one `append_triggers` list (the `[`
/// at `start`): each element is `(head, [conditions], [body])`, so only the
/// identifiers starting an element of a tuple's own op list count — never the
/// head. A leading `neg` / `this_or_next` names the real op that follows it,
/// as in [`call_ops`].
fn trigger_ops(tokens: &[TokSpan], start: usize) -> Vec<String> {
    let mut ops = Vec::new();
    let (mut list_depth, mut paren_depth, mut expect_first) = (1usize, 0usize, false);
    let mut idx = start + 1;
    while idx < tokens.len() && list_depth > 0 {
        let span = &tokens[idx];
        match &span.tok {
            Tok::Sym('[') => {
                list_depth += 1;
                if list_depth == 2 {
                    expect_first = true;
                }
            }
            Tok::Sym(']') => list_depth -= 1,
            Tok::Sym('(') => {
                paren_depth += 1;
                if list_depth == 2 && paren_depth == 1 {
                    expect_first = true;
                }
            }
            Tok::Sym(')') => paren_depth = paren_depth.saturating_sub(1),
            Tok::Sym(',') if list_depth == 2 && paren_depth == 0 => expect_first = true,
            Tok::Ident(name) if list_depth == 2 && expect_first => {
                ops.push(name.clone());
                expect_first = false;
                if (name == "neg" || name == "this_or_next") && paren_depth > 0 {
                    expect_first = true;
                }
            }
            _ => {}
        }
        idx += 1;
    }
    ops
}

/// The assignment statement of a call, sliced verbatim from the source
/// (multi-table patches append only their own statements to each wrapper).
fn call_statement(source: &str, tokens: &[TokSpan], call: &Call) -> String {
    let mut depth = 0i32;
    for span in tokens.iter().skip(call.lparen) {
        match &span.tok {
            Tok::Sym('(' | '[' | '{') => depth += 1,
            Tok::Sym(')' | ']' | '}') => {
                depth -= 1;
                if depth == 0 {
                    return source[call.var_start..span.end].trim().to_owned();
                }
            }
            _ => {}
        }
    }
    source[call.var_start..].trim().to_owned()
}

fn table_map(atlas: Option<&uw_atlas::Atlas>) -> BTreeMap<String, String> {
    let mut map: BTreeMap<String, String> = FALLBACK_TABLES
        .iter()
        .map(|(var, module)| (var.to_string(), module.to_string()))
        .collect();
    if let Some(atlas) = atlas {
        for table in atlas.tables.values() {
            map.insert(table.var.clone(), table.module.clone());
        }
    }
    map
}

/// Parse and validate a patch before anything is copied or written: known table
/// variables only, and (with an atlas) known op names only.
fn parse_patch(
    source: &str,
    label: &str,
    atlas: Option<&uw_atlas::Atlas>,
) -> Result<Patch, String> {
    if source.trim().is_empty() {
        return Err(format!("{label}: the experiment patch is empty"));
    }
    if source.contains('\0') {
        return Err(format!(
            "{label}: the experiment patch contains a NUL byte; refusing the patch"
        ));
    }
    let tokens = tokenize(source);
    let calls = patch_calls(&tokens);
    let tables = table_map(atlas);

    // A complete hand-written wrapper (d4_sonda style) is installed as-is under
    // its module name instead of being appended (its `from native_... import *`
    // would otherwise reset UW's own patches when appended after them).
    let is_full_wrapper = source
        .lines()
        .any(|line| line.trim_start().starts_with("from native_module_"));
    let kind = if is_full_wrapper {
        let base = Path::new(label)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_owned();
        if !base.starts_with("module_") || !base.ends_with(".py") {
            return Err(format!(
                "{label}: a full experiment wrapper must be named module_<table>.py (it is installed under that name)"
            ));
        }
        let module = base.strip_suffix(".py").unwrap_or(&base);
        refuse_plain_module(module, label, module)?;
        if !tables.values().any(|known| known == module) {
            let mut known: Vec<&String> = Vec::new();
            for name in tables.values() {
                if !known.contains(&name) {
                    known.push(name);
                }
            }
            return Err(format!(
                "{label}: full wrapper `{base}` targets module `{module}`, which is not a known \
                 table module (known: {}); refusing the patch, nothing was copied or written",
                known
                    .iter()
                    .map(|name| name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        PatchKind::FullWrapper(base)
    } else {
        if calls.is_empty() {
            return Err(format!(
                "{label}: no uw_runtime patch call found (expected `scripts = _uw.append_ops(...)`, \
                 `game_menus = _uw.replace_body(...)` or `module_*.py` wrapper)"
            ));
        }
        for call in &calls {
            if !tables.contains_key(&call.var) {
                return Err(format!(
                    "{label}: patch targets unknown table variable `{}` (known: {})",
                    call.var,
                    tables.keys().cloned().collect::<Vec<_>>().join(", ")
                ));
            }
        }
        // One assignment per table variable, and one variable per module: a
        // second assignment to the same key would be applied (or dropped)
        // silently depending on the path, so refuse it loudly instead.
        let mut seen_vars: Vec<&str> = Vec::new();
        let mut seen_modules: Vec<(&str, &str)> = Vec::new();
        for call in &calls {
            if seen_vars.contains(&call.var.as_str()) {
                return Err(format!(
                    "{label}: duplicate patch for table `{}`; combine the assignments into a \
                     single uw_runtime call (refusing the patch, nothing was copied or written)",
                    call.var
                ));
            }
            seen_vars.push(&call.var);
            let module = tables.get(&call.var).map(String::as_str).unwrap_or("");
            refuse_plain_module(module, label, &call.var)?;
            if let Some((other_var, _)) = seen_modules.iter().find(|(_, m)| *m == module) {
                return Err(format!(
                    "{label}: duplicate patch for module `{module}` (tables `{other_var}` and \
                     `{}` both resolve to it); refusing the patch, nothing was copied or written",
                    call.var
                ));
            }
            seen_modules.push((&call.var, module));
        }
        PatchKind::Snippet
    };

    let mut ops: Vec<String> = Vec::new();
    for call in &calls {
        for op in call_ops(&tokens, call) {
            if !ops.contains(&op) {
                ops.push(op);
            }
        }
    }
    if let Some(atlas) = atlas {
        let unknown: Vec<&String> = ops.iter().filter(|op| atlas.op(op).is_none()).collect();
        if !unknown.is_empty() {
            return Err(format!(
                "{label}: unknown op{} {} (not in the atlas; refusing the patch, nothing was copied)",
                if unknown.len() == 1 { "" } else { "s" },
                unknown
                    .iter()
                    .map(|op| format!("`{op}`"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
    }
    Ok(Patch {
        kind,
        calls,
        ops,
        tables,
        source: source.to_owned(),
    })
}

// --- preflight: every targeted table must resolve before anything is written ---

/// `(table variable, module)` pairs a patch targets, in first-use order.
fn patch_targets(patch: &Patch) -> Vec<(String, String)> {
    match &patch.kind {
        PatchKind::FullWrapper(name) => {
            let module = name.strip_suffix(".py").unwrap_or(name).to_owned();
            vec![(module.clone(), module)]
        }
        PatchKind::Snippet => {
            let mut targets: Vec<(String, String)> = Vec::new();
            for call in &patch.calls {
                let module = patch
                    .tables
                    .get(&call.var)
                    .cloned()
                    .unwrap_or_else(|| call.var.clone());
                if !targets.iter().any(|(_, m)| *m == module) {
                    targets.push((call.var.clone(), module));
                }
            }
            targets
        }
    }
}

/// Refuse, before any copy or write, a patch whose targeted tables cannot be
/// landed: the wrapper in `check_root` is not a regular readable UTF-8 file, or
/// there is no wrapper and no kit module to wrap one from. `check_root` is the
/// staging folder itself (the copy made from it is identical), so a refused
/// patch leaves neither a half-written copy nor a half-patched staging folder.
fn preflight_targets(
    check_root: &Path,
    patch: &Patch,
    kit: Option<&Path>,
    label: &str,
) -> Result<(), String> {
    for (var, module) in patch_targets(patch) {
        refuse_plain_module(&module, label, &var)?;
        let wrapper = check_root.join(format!("{module}.py"));
        if wrapper.exists() {
            if !wrapper.is_file() {
                return Err(format!(
                    "{label}: {} exists but is not a regular file; refusing the patch \
                     before anything is copied or written",
                    wrapper.display()
                ));
            }
            if matches!(patch.kind, PatchKind::Snippet) {
                let bytes =
                    fs::read(&wrapper).map_err(|e| format!("{}: {e}", wrapper.display()))?;
                std::str::from_utf8(&bytes).map_err(|err| {
                    format!(
                        "{label}: {} is not valid UTF-8 ({err}); refusing the patch \
                         before anything is copied or written",
                        wrapper.display()
                    )
                })?;
            }
            continue;
        }
        let native_copy = check_root.join(format!("native_{module}.py"));
        if native_copy.exists() && !native_copy.is_file() {
            return Err(format!(
                "{label}: {} exists but is not a regular file; refusing the patch \
                 before anything is copied or written",
                native_copy.display()
            ));
        }
        let kit_module = kit.map(|kit| kit.join(format!("{module}.py")));
        if !kit_module.as_deref().is_some_and(|path| path.is_file()) {
            return Err(format!(
                "{label}: patch targets table `{var}` (module {module}.py), but {} does not \
                 exist in the target folder {} and no kit module {} exists to wrap one from; \
                 refusing the patch, nothing was copied or written",
                wrapper.display(),
                check_root.display(),
                kit_module
                    .as_deref()
                    .map(|path| path.display().to_string())
                    .unwrap_or_else(|| "(no kit is known)".to_owned())
            ));
        }
    }
    Ok(())
}

fn refuse_inside_backup(path: &Path, what: &str) -> Result<(), String> {
    let inside = path
        .components()
        .any(|component| matches!(component, Component::Normal(name) if name == ".uw-backup"));
    if inside {
        Err(format!(
            "refusing: the {what} {} is inside UW internal data (.uw-backup); \
             experiment patches never land in or replace internal UW folders",
            path.display()
        ))
    } else {
        Ok(())
    }
}

/// The copy destination must never be a live UW folder (staging, overlay or an
/// installed mod) or inside the `.uw-backup` data folder: those are replaced
/// wholesale by other commands, so deleting one to make room for a copy would
/// destroy UW's working data even when a stale `.uw-experiment` marker is
/// present.
fn refuse_internal_dest(dest: &Path) -> Result<(), String> {
    refuse_inside_backup(dest, "destination")?;
    for marker in [uw_kitrun::STAGING_MARKER, ".uw-overlay", ".uw-mod"] {
        if dest.join(marker).is_file() {
            return Err(format!(
                "refusing: destination {} is a live UW folder (carries {marker}); \
                 refusing to replace it (pick --out <new folder>)",
                dest.display()
            ));
        }
    }
    Ok(())
}

// --- writing the patch into a folder ---

fn write_patch_into(
    root: &Path,
    patch: &Patch,
    kit: Option<&Path>,
) -> Result<Vec<PathBuf>, String> {
    match &patch.kind {
        PatchKind::FullWrapper(name) => {
            // Defence in depth: the installed name is a single plain file name
            // directly inside the destination, never a traversal out of it.
            let module = name.strip_suffix(".py").unwrap_or(name);
            refuse_plain_module(module, name, module)?;
            let file = root.join(name);
            if file.parent() != Some(root) {
                return Err(format!(
                    "{name}: refusing to install a wrapper outside the destination folder"
                ));
            }
            fs::write(&file, &patch.source).map_err(|e| format!("{}: {e}", file.display()))?;
            Ok(vec![file])
        }
        PatchKind::Snippet => {
            let tokens = tokenize(&patch.source);
            // Group calls by target module, keeping source order.
            let tables = &patch.tables;
            let mut order: Vec<String> = Vec::new();
            let mut by_module: BTreeMap<String, Vec<&Call>> = BTreeMap::new();
            for call in &patch.calls {
                let module = tables
                    .get(&call.var)
                    .cloned()
                    .unwrap_or_else(|| call.var.clone());
                if !by_module.contains_key(&module) {
                    order.push(module.clone());
                }
                by_module.entry(module).or_default().push(call);
            }
            let single = order.len() == 1;
            let mut files = Vec::new();
            for module in &order {
                let body = if single {
                    patch.source.trim().to_owned()
                } else {
                    by_module[module]
                        .iter()
                        .map(|call| call_statement(&patch.source, &tokens, call))
                        .collect::<Vec<_>>()
                        .join("\n")
                };
                let file = root.join(format!("{module}.py"));
                append_block(&file, module, &body, kit)?;
                files.push(file);
            }
            Ok(files)
        }
    }
}

/// Append `body` to `root/<module>.py` under a DENEY YAMASI banner, creating the
/// wrapper (plus its `native_<module>.py` copy in `root`) when UW emitted none
/// for this module. Both `_uw` and `uw` aliases are imported in the block so a
/// patch may use either spelling.
fn append_block(file: &Path, module: &str, body: &str, kit: Option<&Path>) -> Result<(), String> {
    let label = file.display().to_string();
    refuse_plain_module(module, &label, module)?;
    let banner = format!(
        "\n# --- DENEY YAMASI: one-off experiment patch (ROADMAP A6.0) ---\nimport uw_runtime as _uw\nimport uw_runtime as uw\n"
    );
    let tail = "\n# --- son DENEY YAMASI ---\n";
    if file.is_file() {
        let mut text = fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
        if !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&banner);
        text.push_str(body);
        if !body.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(tail);
        fs::write(file, text).map_err(|e| format!("{}: {e}", file.display()))?;
        return Ok(());
    }
    let Some(kit) = kit else {
        return Err(format!(
            "{} does not exist in the staging copy and no kit is known to copy Native from; \
             pass --kit <kit folder> or let UW emit that module first",
            file.display()
        ));
    };
    let native = kit.join(format!("{module}.py"));
    if !native.is_file() {
        return Err(format!(
            "{}: no such kit module to wrap for the experiment patch",
            native.display()
        ));
    }
    let native_copy = file.with_file_name(format!("native_{module}.py"));
    fs::copy(&native, &native_copy).map_err(|e| format!("{}: {e}", native.display()))?;
    let text = format!(
        "# -*- coding: utf-8 -*-\n# DENEY YAMASI one-off wrapper for {module} (ROADMAP A6.0); do not ship.\n\
         from native_{module} import *\nfrom header_common import *\nfrom header_operations import *\n{banner}{body}\n{tail}"
    );
    fs::write(file, text).map_err(|e| format!("{}: {e}", file.display()))
}

fn report_line(label: &str, dest: &Path, patch: &Patch, validated: bool) -> String {
    let label = Path::new(label)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(label);
    let ops = if patch.ops.is_empty() {
        "no ops".to_owned()
    } else if validated {
        format!(
            "{} op(s) validated against the atlas: {}",
            patch.ops.len(),
            patch.ops.join(", ")
        )
    } else {
        format!(
            "{} op(s), validation skipped (no atlas): {}",
            patch.ops.len(),
            patch.ops.join(", ")
        )
    };
    match &patch.kind {
        PatchKind::FullWrapper(name) => {
            format!(
                "DENEY YAMASI: {label} installed as {name} in {} ({ops})",
                dest.display()
            )
        }
        PatchKind::Snippet => {
            let targets: Vec<String> = {
                let mut seen: Vec<String> = Vec::new();
                for call in &patch.calls {
                    let module = patch
                        .tables
                        .get(&call.var)
                        .cloned()
                        .unwrap_or_else(|| call.var.clone());
                    if !seen.contains(&module) {
                        seen.push(module);
                    }
                }
                seen
            };
            format!(
                "DENEY YAMASI: {label} applied to {} in {} ({ops})",
                targets
                    .iter()
                    .map(|m| format!("{m}.py"))
                    .collect::<Vec<_>>()
                    .join(", "),
                dest.display()
            )
        }
    }
}

fn write_marker(dir: &Path, report: &str) -> Result<(), String> {
    fs::write(dir.join(EXPERIMENT_MARKER), format!("{report}\n"))
        .map_err(|e| format!("{}: {e}", dir.join(EXPERIMENT_MARKER).display()))
}

// --- safety rails ---

fn default_out(staging: &Path) -> PathBuf {
    let name = staging
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("staging");
    match staging.parent() {
        Some(parent) => parent.join(format!("{name}-experiment")),
        None => PathBuf::from(format!("{name}-experiment")),
    }
}

fn strip_verbatim(path: PathBuf) -> PathBuf {
    let text = path.display().to_string();
    match text.strip_prefix(r"\\?\") {
        Some(plain) => PathBuf::from(plain),
        None => path,
    }
}

/// Absolute path with `.`/`..` folded lexically, canonicalised when it exists
/// (canonicalising resolves symlinks, so overlap checks cannot be ducked). For
/// a path that does not exist yet the nearest existing ancestor is
/// canonicalised and the rest appended, so a destination spelled through a
/// symlinked parent (`link-to-staging/copy`) still resolves inside the staging
/// folder and the overlap refusal fires instead of being ducked.
fn abs_path(path: &Path) -> PathBuf {
    let joined = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir().unwrap_or_default().join(path)
    };
    let mut out = PathBuf::new();
    for component in joined.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    let mut tail: Vec<std::ffi::OsString> = Vec::new();
    let mut current: &Path = &out;
    loop {
        if let Ok(canon) = current.canonicalize() {
            let mut resolved = strip_verbatim(canon);
            for part in tail.iter().rev() {
                resolved.push(part);
            }
            return resolved;
        }
        match (current.file_name(), current.parent()) {
            (Some(name), Some(parent)) => {
                tail.push(name.to_os_string());
                current = parent;
            }
            _ => return out,
        }
    }
}

fn path_key(path: &Path) -> String {
    path.display()
        .to_string()
        .replace('\\', "/")
        .trim_end_matches('/')
        .to_lowercase()
}

fn inside(child: &Path, parent: &Path) -> bool {
    let (child, parent) = (path_key(child), path_key(parent));
    child == parent || child.starts_with(&format!("{parent}/"))
}

fn overlaps(a: &Path, b: &Path) -> bool {
    inside(a, b) || inside(b, a)
}

fn refuse_overlaps(
    dest: &Path,
    staging: &Path,
    dest_name: &str,
    other_name: &str,
) -> Result<(), String> {
    if path_key(dest) == path_key(staging) {
        return Err(format!(
            "refusing to patch the staging folder in place ({dest_name} is the {other_name} itself); \
             pick a separate --out copy"
        ));
    }
    if overlaps(dest, staging) {
        return Err(format!(
            "refusing: {dest_name} {} overlaps the {other_name} {}; the patch must land in a separate copy",
            dest.display(),
            staging.display()
        ));
    }
    Ok(())
}

fn resolve_kit(staging: &Path, explicit: Option<&Path>) -> Option<PathBuf> {
    let explicit = explicit.map(abs_path);
    crate::setup::find_existing_kit(staging, explicit).map(|found| abs_path(&found))
}

/// A folder counts as kit-like when it (or a parent) carries `build_module.bat`
/// under a `Module_system*` name, the same shape `uw build` looks for.
fn looks_like_kit(path: &Path) -> bool {
    path.ancestors().any(|ancestor| {
        ancestor.join("build_module.bat").is_file()
            && ancestor.file_name().is_some_and(|name| {
                name.to_string_lossy()
                    .to_lowercase()
                    .starts_with("module_system")
            })
    })
}

fn refuse_kit_overlap(paths: &[&Path], kit: Option<&Path>) -> Result<(), String> {
    for path in paths {
        if let Some(kit) = kit
            && overlaps(path, kit)
        {
            return Err(format!(
                "refusing: {} overlaps the kit folder {}; the kit is never written",
                path.display(),
                kit.display()
            ));
        }
        if looks_like_kit(path) {
            return Err(format!(
                "refusing: {} is inside the Module System kit folder; the kit is never written",
                path.display()
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("uw-patchload-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn golden_atlas() -> uw_atlas::Atlas {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/atlas_golden.json"
        );
        uw_atlas::Atlas::from_path(path).unwrap()
    }

    const SNIPPET: &str = "scripts = _uw.append_ops(scripts, \"game_start\", 1, [\n    (assign, reg0, reg0),\n    (display_message, \"@deney\"),\n])\n";

    fn staging_with_scripts(root: &Path) -> PathBuf {
        let staging = root.join("staging");
        fs::create_dir_all(&staging).unwrap();
        fs::write(
            staging.join("module_scripts.py"),
            "from native_module_scripts import *\nimport uw_runtime as _uw\nscripts = _uw.append_ops(scripts, \"game_start\", 1, [(assign, \"$g_x\", reg0)])\n",
        )
        .unwrap();
        staging
    }

    #[test]
    fn patchload_roundtrip_lands_in_copy_and_leaves_original_untouched() {
        let root = temp("roundtrip");
        let staging = staging_with_scripts(&root);
        let before = fs::read_to_string(staging.join("module_scripts.py")).unwrap();
        let out = root.join("copy");
        let applied = apply_experiment_text(
            &staging,
            SNIPPET,
            "deney.py",
            Some(&out),
            Some(&golden_atlas()),
            None,
        )
        .unwrap();

        assert!(
            applied.report.starts_with("DENEY YAMASI:"),
            "{}",
            applied.report
        );
        assert_eq!(applied.ops, ["assign", "display_message"]);
        let patched = fs::read_to_string(out.join("module_scripts.py")).unwrap();
        assert!(
            patched.contains("DENEY YAMASI") && patched.contains("(display_message, \"@deney\")"),
            "{patched}"
        );
        assert!(out.join(EXPERIMENT_MARKER).is_file());
        assert!(
            fs::read_to_string(out.join(EXPERIMENT_MARKER))
                .unwrap()
                .contains("DENEY YAMASI")
        );
        // The original staging folder is byte-identical.
        assert_eq!(
            fs::read_to_string(staging.join("module_scripts.py")).unwrap(),
            before
        );
        assert!(!staging.join(EXPERIMENT_MARKER).exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn patchload_unknown_op_is_refused_before_any_copy() {
        let root = temp("unknown-op");
        let staging = staging_with_scripts(&root);
        let before = fs::read_to_string(staging.join("module_scripts.py")).unwrap();
        let out = root.join("copy");
        let bad =
            "scripts = _uw.append_ops(scripts, \"game_start\", 1, [(uw_no_such_op_xyz, reg0)])\n";
        let err = apply_experiment_text(
            &staging,
            bad,
            "bad.py",
            Some(&out),
            Some(&golden_atlas()),
            None,
        )
        .unwrap_err();
        assert!(
            err.contains("unknown op") && err.contains("uw_no_such_op_xyz"),
            "{err}"
        );
        assert!(!out.exists(), "nothing may be copied for a refused patch");
        assert_eq!(
            fs::read_to_string(staging.join("module_scripts.py")).unwrap(),
            before
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn patchload_kit_path_is_refused() {
        let root = temp("kit-refused");
        let staging = staging_with_scripts(&root);
        let kit = root.join("Module_system 1.171");
        fs::create_dir_all(&kit).unwrap();
        fs::write(kit.join("build_module.bat"), "rem fake kit\n").unwrap();
        fs::write(kit.join("module_scripts.py"), "scripts = []\n").unwrap();

        // Destination inside the kit (explicit --kit).
        let out = kit.join("evil-copy");
        let err = apply_experiment_text(
            &staging,
            SNIPPET,
            "deney.py",
            Some(&out),
            Some(&golden_atlas()),
            Some(&kit),
        )
        .unwrap_err();
        assert!(err.contains("kit"), "{err}");
        assert!(!out.exists());
        assert_eq!(
            fs::read_to_string(kit.join("module_scripts.py")).unwrap(),
            "scripts = []\n"
        );

        // Destination inside a kit-shaped folder even without --kit.
        let err = apply_experiment_text(
            &staging,
            SNIPPET,
            "deney.py",
            Some(&kit.join("evil2")),
            None,
            None,
        )
        .unwrap_err();
        assert!(err.contains("kit"), "{err}");
        assert!(!kit.join("evil2").exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn patchload_in_place_destination_is_refused() {
        let root = temp("in-place");
        let staging = staging_with_scripts(&root);
        let before = fs::read_to_string(staging.join("module_scripts.py")).unwrap();
        let err = apply_experiment_text(&staging, SNIPPET, "deney.py", Some(&staging), None, None)
            .unwrap_err();
        assert!(err.contains("in place"), "{err}");
        assert_eq!(
            fs::read_to_string(staging.join("module_scripts.py")).unwrap(),
            before
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn patchload_append_to_staging_needs_a_uw_marker() {
        let root = temp("append-marker");
        let staging = staging_with_scripts(&root);
        // No marker: refused (this could be the owner's installed mod).
        let err = append_experiment_to_staging(
            &staging,
            SNIPPET,
            "deney.py",
            Some(&golden_atlas()),
            None,
        )
        .unwrap_err();
        assert!(err.contains("refusing to patch it in place"), "{err}");
        // With the overlay marker (what `uw build` writes): appends in place.
        fs::write(staging.join(".uw-overlay"), "made by uw\n").unwrap();
        let applied = append_experiment_to_staging(
            &staging,
            SNIPPET,
            "deney.py",
            Some(&golden_atlas()),
            None,
        )
        .unwrap();
        assert!(
            applied.report.starts_with("DENEY YAMASI:"),
            "{}",
            applied.report
        );
        assert!(
            fs::read_to_string(staging.join("module_scripts.py"))
                .unwrap()
                .contains("(display_message, \"@deney\")")
        );
        let _ = fs::remove_dir_all(&root);
    }

    // --- W7-26 adversarial probes: desired behaviour (refuse loudly, no partial apply) ---

    #[test]
    fn patchload_hardened_directory_as_patch_file_is_refused_and_copies_nothing() {
        let root = temp("probe-dir-patch");
        let staging = staging_with_scripts(&root);
        let fake = root.join("deney.py");
        fs::create_dir_all(&fake).unwrap();
        let out = root.join("copy");
        let code = cmd(&[
            "--experiment".to_owned(),
            fake.display().to_string(),
            "--staging".to_owned(),
            staging.display().to_string(),
            "--out".to_owned(),
            out.display().to_string(),
        ]);
        assert_eq!(code, ExitCode::FAILURE);
        assert!(!out.exists(), "nothing may be copied for a refused patch");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn patchload_hardened_malformed_utf8_patch_file_is_refused_and_copies_nothing() {
        let root = temp("probe-utf8");
        let staging = staging_with_scripts(&root);
        let fake = root.join("deney.py");
        fs::write(&fake, [0xff, 0xfe, b'x', 0x80]).unwrap();
        let out = root.join("copy");
        let code = cmd(&[
            "--experiment".to_owned(),
            fake.display().to_string(),
            "--staging".to_owned(),
            staging.display().to_string(),
            "--out".to_owned(),
            out.display().to_string(),
        ]);
        assert_eq!(code, ExitCode::FAILURE);
        assert!(!out.exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn patchload_hardened_duplicate_table_assignment_is_refused_before_any_copy() {
        let root = temp("probe-duplicate");
        let staging = staging_with_scripts(&root);
        let before = fs::read_to_string(staging.join("module_scripts.py")).unwrap();
        let out = root.join("copy");
        let dup = format!("{SNIPPET}{SNIPPET}");
        let err = apply_experiment_text(
            &staging,
            &dup,
            "deney.py",
            Some(&out),
            Some(&golden_atlas()),
            None,
        )
        .unwrap_err();
        assert!(err.contains("duplicate"), "{err}");
        assert!(!out.exists(), "nothing may be copied for a refused patch");
        assert_eq!(
            fs::read_to_string(staging.join("module_scripts.py")).unwrap(),
            before
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn patchload_hardened_module_path_traversal_is_refused_before_any_copy() {
        let root = temp("probe-traversal");
        let staging = staging_with_scripts(&root);
        let mut atlas = golden_atlas();
        atlas.tables.get_mut("scripts").unwrap().module = "../evil".to_owned();
        let out = root.join("copy");
        let err = apply_experiment_text(
            &staging,
            SNIPPET,
            "deney.py",
            Some(&out),
            Some(&atlas),
            None,
        )
        .unwrap_err();
        assert!(
            err.contains("plain") || err.contains("traversal") || err.contains("module"),
            "{err}"
        );
        assert!(!out.exists(), "nothing may be copied for a refused patch");
        assert!(
            !root.join("evil.py").exists(),
            "the patch must never be written outside the destination copy"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn patchload_hardened_live_uw_folder_as_destination_is_never_replaced() {
        let root = temp("probe-internal-dest");
        let staging = staging_with_scripts(&root);
        let dest = root.join("live");
        fs::create_dir_all(&dest).unwrap();
        fs::write(dest.join(".uw-staging"), "live staging\n").unwrap();
        fs::write(dest.join(EXPERIMENT_MARKER), "stale\n").unwrap();
        fs::write(dest.join("precious.txt"), "keep me\n").unwrap();
        let err = apply_experiment_text(
            &staging,
            SNIPPET,
            "deney.py",
            Some(&dest),
            Some(&golden_atlas()),
            None,
        )
        .unwrap_err();
        assert!(err.contains(".uw-staging") || err.contains("live"), "{err}");
        assert_eq!(
            fs::read_to_string(dest.join("precious.txt")).unwrap(),
            "keep me\n"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn patchload_hardened_empty_patch_is_refused_and_touches_nothing() {
        let root = temp("probe-empty");
        let staging = staging_with_scripts(&root);
        let before = fs::read_to_string(staging.join("module_scripts.py")).unwrap();
        let out = root.join("copy");
        for text in ["", "  \n\t \n"] {
            let err = apply_experiment_text(
                &staging,
                text,
                "deney.py",
                Some(&out),
                Some(&golden_atlas()),
                None,
            )
            .unwrap_err();
            assert!(err.contains("empty"), "{err}");
            assert!(!out.exists());
        }
        fs::write(staging.join(".uw-overlay"), "made by uw\n").unwrap();
        let err =
            append_experiment_to_staging(&staging, "", "deney.py", Some(&golden_atlas()), None)
                .unwrap_err();
        assert!(err.contains("empty"), "{err}");
        assert_eq!(
            fs::read_to_string(staging.join("module_scripts.py")).unwrap(),
            before
        );
        assert!(!staging.join(EXPERIMENT_MARKER).exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn patchload_hardened_table_missing_from_target_is_refused_before_any_copy() {
        let root = temp("probe-missing-table");
        let staging = staging_with_scripts(&root);
        let out = root.join("copy");
        // `scenes` is a known kit table, but this target has no
        // module_scenes.py wrapper and the (explicit, empty) kit has no
        // module_scenes.py to wrap one from either.
        let empty_kit = root.join("no-kit");
        fs::create_dir_all(&empty_kit).unwrap();
        let text = "scenes = _uw.append_ops(scenes, \"game_start\", 1, [(assign, reg0, reg0)])\n";
        let err = apply_experiment_text(
            &staging,
            text,
            "deney.py",
            Some(&out),
            Some(&golden_atlas()),
            Some(&empty_kit),
        )
        .unwrap_err();
        assert!(err.contains("scenes"), "{err}");
        assert!(
            !out.exists(),
            "a refused patch must not leave a copy behind"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn patchload_hardened_multi_table_patch_never_partially_applies() {
        let root = temp("probe-partial");
        let staging = staging_with_scripts(&root);
        let before = fs::read_to_string(staging.join("module_scripts.py")).unwrap();
        fs::write(staging.join(".uw-overlay"), "made by uw\n").unwrap();
        // scripts exists in the target; scenes does not (and no kit).
        let text = concat!(
            "scripts = _uw.append_ops(scripts, \"game_start\", 1, [(assign, reg0, reg0)])\n",
            "scenes = _uw.append_ops(scenes, \"game_start\", 1, [(assign, reg0, reg0)])\n",
        );
        let empty_kit = root.join("no-kit");
        fs::create_dir_all(&empty_kit).unwrap();
        let err = append_experiment_to_staging(
            &staging,
            text,
            "deney.py",
            Some(&golden_atlas()),
            Some(&empty_kit),
        )
        .unwrap_err();
        assert!(err.contains("scenes"), "{err}");
        assert_eq!(
            fs::read_to_string(staging.join("module_scripts.py")).unwrap(),
            before,
            "the first table must not be patched when a later one refuses the patch"
        );
        assert!(!staging.join(EXPERIMENT_MARKER).exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn patchload_hardened_full_wrapper_for_unknown_module_is_refused() {
        let root = temp("probe-fullwrapper-unknown");
        let staging = staging_with_scripts(&root);
        let out = root.join("copy");
        let text = "from native_module_no_such_table import *\nscripts = []\n";
        let err = apply_experiment_text(
            &staging,
            text,
            "module_no_such_table.py",
            Some(&out),
            Some(&golden_atlas()),
            None,
        )
        .unwrap_err();
        assert!(err.contains("module_no_such_table"), "{err}");
        assert!(!out.exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn patchload_hardened_nul_byte_in_patch_text_is_refused_before_any_copy() {
        let root = temp("probe-nul");
        let staging = staging_with_scripts(&root);
        let out = root.join("copy");
        let text = format!("{SNIPPET}\u{0}garbage\n");
        let err = apply_experiment_text(
            &staging,
            &text,
            "deney.py",
            Some(&out),
            Some(&golden_atlas()),
            None,
        )
        .unwrap_err();
        assert!(err.contains("NUL"), "{err}");
        assert!(!out.exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn patchload_read_patch_file_names_directory_and_bad_utf8() {
        let root = temp("read-patch-file");
        let dir = root.join("deney.py");
        fs::create_dir_all(&dir).unwrap();
        let err = read_patch_file(&dir).unwrap_err();
        assert!(err.contains("directory"), "{err}");

        let bad = root.join("bad.py");
        fs::write(&bad, [0xff, 0xfe, b'x']).unwrap();
        let err = read_patch_file(&bad).unwrap_err();
        assert!(err.contains("UTF-8"), "{err}");

        let empty = root.join("empty.py");
        fs::write(&empty, "").unwrap();
        let (text, _label) = read_patch_file(&empty).unwrap();
        assert!(text.is_empty());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn patchload_hardened_destination_inside_uw_backup_is_refused() {
        let root = temp("backup-dest");
        let staging = staging_with_scripts(&root);
        let out = root.join(".uw-backup").join("copy");
        let err = apply_experiment_text(
            &staging,
            SNIPPET,
            "deney.py",
            Some(&out),
            Some(&golden_atlas()),
            None,
        )
        .unwrap_err();
        assert!(err.contains(".uw-backup"), "{err}");
        assert!(!out.exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn patchload_hardened_two_variables_for_one_module_is_refused() {
        let root = temp("dup-module");
        let staging = staging_with_scripts(&root);
        let mut atlas = golden_atlas();
        // `items` (atlas) resolves to the same module as `scripts`.
        atlas.tables.get_mut("items").unwrap().module = "module_scripts".to_owned();
        let text = concat!(
            "scripts = _uw.append_ops(scripts, \"game_start\", 1, [(assign, reg0, reg0)])\n",
            "items = _uw.append_ops(items, \"game_start\", 1, [(assign, reg0, reg0)])\n",
        );
        let out = root.join("copy");
        let err = apply_experiment_text(&staging, text, "deney.py", Some(&out), Some(&atlas), None)
            .unwrap_err();
        assert!(err.contains("duplicate"), "{err}");
        assert!(!out.exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn patchload_hardened_wrapper_path_that_is_a_directory_is_refused_first() {
        let root = temp("wrapper-dir");
        let staging = staging_with_scripts(&root);
        fs::create_dir_all(staging.join("module_scenes.py")).unwrap();
        let empty_kit = root.join("no-kit");
        fs::create_dir_all(&empty_kit).unwrap();
        let out = root.join("copy");
        let text = "scenes = _uw.append_ops(scenes, \"game_start\", 1, [(assign, reg0, reg0)])\n";
        let err = apply_experiment_text(
            &staging,
            text,
            "deney.py",
            Some(&out),
            Some(&golden_atlas()),
            Some(&empty_kit),
        )
        .unwrap_err();
        assert!(err.contains("not a regular file"), "{err}");
        assert!(!out.exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn patchload_hardened_valid_full_wrapper_still_installs_in_the_copy() {
        let root = temp("fullwrapper-ok");
        let staging = staging_with_scripts(&root);
        let before = fs::read_to_string(staging.join("module_scripts.py")).unwrap();
        let out = root.join("copy");
        let text = "from native_module_scripts import *\nscripts = []\n";
        let applied = apply_experiment_text(
            &staging,
            text,
            "module_scripts.py",
            Some(&out),
            Some(&golden_atlas()),
            None,
        )
        .unwrap();
        assert!(
            applied.report.starts_with("DENEY YAMASI:"),
            "{}",
            applied.report
        );
        assert_eq!(
            fs::read_to_string(out.join("module_scripts.py")).unwrap(),
            text
        );
        assert_eq!(
            fs::read_to_string(staging.join("module_scripts.py")).unwrap(),
            before
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[cfg(windows)]
    #[test]
    fn patchload_hardened_destination_through_a_junction_into_staging_is_refused() {
        let root = temp("junction-dest");
        let staging = staging_with_scripts(&root);
        let link = root.join("link");
        let made = std::process::Command::new("cmd")
            .args([
                "/C",
                "mklink",
                "/J",
                &link.display().to_string(),
                &staging.display().to_string(),
            ])
            .output()
            .map(|out| out.status.success())
            .unwrap_or(false);
        if !made {
            // Junctions need no privilege, but stay tolerant of odd sandboxes.
            let _ = fs::remove_dir(&link);
            let _ = fs::remove_dir_all(&root);
            return;
        }
        let out = link.join("copy");
        let err = apply_experiment_text(
            &staging,
            SNIPPET,
            "deney.py",
            Some(&out),
            Some(&golden_atlas()),
            None,
        )
        .unwrap_err();
        assert!(err.contains("staging"), "{err}");
        assert!(!staging.join("copy").exists());
        let _ = fs::remove_dir(&link);
        let _ = fs::remove_dir_all(&root);
    }

    /// An `append_triggers` patch's trigger heads are not operations: a symbolic
    /// head (`ti_on_init_item`) must not be validated as an op name, and the ops
    /// inside each trigger tuple (conditions and body alike) still must be.
    #[test]
    fn append_triggers_heads_are_not_operations_but_their_ops_are_validated() {
        let atlas = golden_atlas();
        let text = concat!(
            "items = _uw.append_triggers(items, \"itm_x\", 9, [\n",
            "    (ti_on_init_item, [(assign, reg0, 1)], [(display_message, \"@x\")]),\n",
            "    (5, 0, 0, [(assign, reg0, 2)]),\n",
            "])\n",
        );
        let patch = parse_patch(text, "deney.py", Some(&atlas)).expect("the trigger patch parses");
        assert_eq!(patch.ops, ["assign", "display_message"]);

        let bad = concat!(
            "items = _uw.append_triggers(items, \"itm_x\", 9, [\n",
            "    (ti_on_init_item, [(frobnicate_widget, reg0)]),\n",
            "])\n",
        );
        let err = parse_patch(bad, "deney.py", Some(&atlas)).unwrap_err();
        assert!(err.contains("frobnicate_widget") && err.contains("unknown op"), "{err}");
        assert!(!err.contains("ti_on_init_item (`"), "{err}");
    }
}
