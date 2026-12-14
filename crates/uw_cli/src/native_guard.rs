//! E8: `native.lock` wired into `uw build` of a core project (K7).
//!
//! The Native entries a mod changes the inside of (`override script.x`, a `native()` wrap, a listener put in front
//! of or after a kit script) were written against one exact kit entry. After the kit has run in staging, the kit's
//! own Python takes the fingerprint of each such entry as the kit gives it (`uw_runtime.fingerprint` of the
//! untouched `native_module_x` list) and the build compares them with `native.lock`, before anything is installed:
//!
//! - a new entry is added to the lock (the first build writes the file);
//! - an entry whose kit fingerprint differs from the locked one stops the build with the list of changed entries
//!   and the `uw build --relock <table>.<id>` line that accepts each one (`--relock all` accepts every one);
//! - the file only grows (`uw_core::native_lock`), is written whole beside itself and renamed over the old one, and
//!   a copy is kept in the build folder: a lock that is gone while that copy exists stops the build.
//!
//! Locked are kit scripts the mod overrides or wraps, kit menus whose enter block it replaces or chooses with
//! `when`, and kit records it overrides whole (`override troop.x { … }`, any record table); see
//! [`locked_entries`]. Adding to an entry (a menu option, mission template triggers, dialog lines) does not
//! depend on what the entry holds, so those entries are not locked.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use uw_atlas::Atlas;
use uw_core::native_lock::NativeLock;
use uw_core::{BlockEdit, EditAt, EditChange, Lowered};

/// The lock's file name in the project folder (next to `slots.lock`).
pub const NATIVE_LOCK_FILE: &str = "native.lock";
/// `--relock all`: accept every changed entry at once.
pub const RELOCK_ALL: &str = "all";

/// A menu record is (id, flags, text, mesh, enter operations, options) (module_game_menus.py:20-32).
const MENU_ENTER_FIELD: usize = 4;
const MENU_OPTIONS_FIELD: usize = 5;

/// How the kit's Python locates one locked Native entry inside `native_<module>.<var>`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Selector {
    /// Named entry: `_lst[_uw.find(_lst, ref)]`.
    Entry(String),
    /// One menu option: `_uw.find_option(_lst, menu, option)`.
    /// `index` is where the atlas has it and where the edit goes: the build stops if the kit has another there.
    MenuOption { menu: String, option: String, index: usize },
    /// The `n`-th Native line of dialog state `state`: `_uw.find_line(_lst, state, n)`.
    DialogLine { state: String, n: usize },
    /// Trigger `index` inside a named entry's trigger list (`mission_templates` field 5 or `presentations` field 3).
    SubTrigger { name: String, field: usize, index: usize },
    /// Entry `index` of an unnamed table (`triggers`, `simple_triggers`).
    Indexed(usize),
}

/// One Native entry the build changes the inside of: its atlas table and lock key (`name#n`, `menu.option`,
/// `state[n]`, `index`), where the kit keeps it (the patch module and list variable), and how Python locates it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct LockedEntry {
    pub table: String,
    pub id: String,
    pub module: String,
    pub var: String,
    pub selector: Selector,
}

fn value_list(value: &serde_json::Value) -> Option<&Vec<serde_json::Value>> {
    value.as_array().or_else(|| value.get("list").and_then(serde_json::Value::as_array))
}

fn entry_label(entry: &uw_atlas::Entry) -> Option<&str> {
    entry.name.as_deref().or_else(|| value_list(&entry.value)?.first()?.as_str())
}

/// One Native entry of `table` by the key a mod writes: its name, or `name#n` for the `n`-th record of a
/// name the kit repeats (1-based, in kit order). `Ok(None)` is a key the kit has no entry for; `Err` is a
/// `#` part that is not a whole number from 1. No kit name holds a `#`, so that part is always a mistake in
/// the key: reading it as "no `#`" would quietly show the first record of that name instead.
pub(crate) fn resolve_atlas_entry_checked<'a>(
    table: &'a uw_atlas::Table,
    id: &str,
) -> Result<Option<(String, &'a uw_atlas::Entry)>, String> {
    fn hits<'a>(table: &'a uw_atlas::Table, bare: &str) -> Vec<&'a uw_atlas::Entry> {
        table
            .entries
            .iter()
            .filter(|e| entry_label(e).is_some_and(|n| n.eq_ignore_ascii_case(bare)))
            .collect()
    }
    let (bare, occ) = match id.split_once('#') {
        Some((bare, n)) => {
            let Some(occ) = n.parse::<usize>().ok().filter(|n| *n >= 1) else {
                let found = hits(table, bare).len();
                let hint = match found {
                    0 => format!("the kit has no entry named '{bare}'"),
                    1 => format!("the kit has one entry named '{bare}': it takes no '#'"),
                    count => format!("the kit has {count} entries named '{bare}': write {bare}#1 .. {bare}#{count}"),
                };
                return Err(format!("{id}: the part after '#' must be a whole number from 1 ({hint})"));
            };
            (bare, Some(occ))
        }
        None => (id, None),
    };
    let found = hits(table, bare);
    let Some(entry) = (match occ {
        Some(n) => found.get(n - 1).copied(),
        None => found.first().copied(),
    }) else {
        return Ok(None);
    };
    let Some(canonical) = entry_label(entry) else { return Ok(None) };
    let resolved = match (entry.dup, occ) {
        (Some(n), None) => format!("{canonical}#{n}"),
        (_, Some(n)) => format!("{canonical}#{n}"),
        _ => canonical.to_owned(),
    };
    Ok(Some((resolved, entry)))
}

/// [`resolve_atlas_entry_checked`] for a key that came out of the lowering (or a name the build prints):
/// the lowering refuses a bad `#` part before it reaches the IR, so a bad key here is a uw bug. It reads as
/// "no such entry" rather than a panic; the old fallback, the first record of that name, is what this whole
/// check exists to stop.
pub(crate) fn resolve_atlas_entry<'a>(table: &'a uw_atlas::Table, id: &str) -> Option<(String, &'a uw_atlas::Entry)> {
    resolve_atlas_entry_checked(table, id).ok().flatten()
}

/// Every Native entry this build changes the inside of, sorted, once each. What the mod's result depends on is
/// locked; what only adds to an entry is not (E8 / E8k):
///
/// - `scripts`: a kit script the mod overrides (replaced, conditional, or emptied) or wraps (`native()`, listeners);
/// - `menus`: a kit menu whose enter block is replaced/conditional (`menus.<menu>`), or a kit menu option whose
///   condition, text, or consequence is overridden (`menus."<menu>.<option>"`). Top-level menu text, `native()`
///   wraps, `on menu.x.enter`, and newly added options keep or add to Native: not locked;
/// - `dialogs`: a kit dialog line whose condition, text, or consequence is replaced/conditional (`dialogs."<state>[n]"`).
///   Pure `native()` wraps and newly added `talk`/`reply` lines are not locked;
/// - `triggers`, `simple_triggers`, `mission_templates`, `presentations`: overridden triggers (replaced or
///   conditional); newly added triggers are not locked;
/// - any record table (`troops`, `items`, `parties`, `factions`, `skins`, …): a record overridden whole.
///
/// An entry the mod makes itself is not Native and is left out; so is a table the atlas does not know.
pub fn locked_entries(lowered: &Lowered, atlas: &Atlas) -> Vec<LockedEntry> {
    let mut out: Vec<LockedEntry> = Vec::new();
    let push_named = |out: &mut Vec<LockedEntry>, table: &str, id: &str| {
        let Some(info) = atlas.tables.get(table) else { return };
        let Some((resolved, _)) = resolve_atlas_entry(info, id) else { return };
        out.push(LockedEntry {
            table: table.to_owned(),
            id: resolved.clone(),
            module: info.module.trim_end_matches(".py").to_owned(),
            var: info.var.clone(),
            selector: Selector::Entry(resolved),
        });
    };
    for (table, id, _) in &lowered.overrides {
        if table == "scripts" {
            push_named(&mut out, "scripts", id);
        }
    }
    for (id, _) in lowered.script_prepends.iter().chain(&lowered.script_appends) {
        push_named(&mut out, "scripts", id);
    }
    for edit in &lowered.native_edits {
        match &edit.at {
            EditAt::Entry { table, name } => {
                let Some(info) = atlas.tables.get(table.as_str()) else { continue };
                let Some((resolved, entry)) = resolve_atlas_entry(info, name) else { continue };
                let module = info.module.trim_end_matches(".py").to_owned();
                let var = info.var.clone();
                match &edit.change {
                    EditChange::Record { .. } => {
                        out.push(LockedEntry {
                            table: table.clone(),
                            id: resolved.clone(),
                            module,
                            var,
                            selector: Selector::Entry(resolved),
                        });
                    }
                    EditChange::Conditional { path, .. }
                    | EditChange::Ops { path, how: BlockEdit::Replace, .. } => {
                        if table == "scripts" && matches!(edit.change, EditChange::Conditional { .. }) {
                            out.push(LockedEntry {
                                table: table.clone(),
                                id: resolved.clone(),
                                module,
                                var,
                                selector: Selector::Entry(resolved),
                            });
                        } else if table == "menus" && path.as_slice() == [MENU_ENTER_FIELD] {
                            out.push(LockedEntry {
                                table: table.clone(),
                                id: resolved.clone(),
                                module,
                                var,
                                selector: Selector::Entry(resolved),
                            });
                        } else if table == "menus" && path.len() == 3 && path[0] == MENU_OPTIONS_FIELD {
                            if let Some(opt_id) = value_list(&entry.value)
                                .and_then(|r| r.get(MENU_OPTIONS_FIELD))
                                .and_then(value_list)
                                .and_then(|opts| opts.get(path[1]))
                                .and_then(value_list)
                                .and_then(|o| o.first())
                                .and_then(serde_json::Value::as_str)
                            {
                                out.push(LockedEntry {
                                    table: table.clone(),
                                    id: format!("{resolved}.{opt_id}"),
                                    module,
                                    var,
                                    selector: Selector::MenuOption {
                                        menu: resolved,
                                        option: opt_id.to_owned(),
                                        index: path[1],
                                    },
                                });
                            }
                        } else if table == "mission_templates" && path.len() == 3 && path[0] == 5 {
                            out.push(LockedEntry {
                                table: table.clone(),
                                id: format!("{resolved}[{}]", path[1]),
                                module,
                                var,
                                selector: Selector::SubTrigger {
                                    name: resolved,
                                    field: 5,
                                    index: path[1],
                                },
                            });
                        } else if table == "presentations" && path.len() == 3 && path[0] == 3 {
                            out.push(LockedEntry {
                                table: table.clone(),
                                id: format!("{resolved}[{}]", path[1]),
                                module,
                                var,
                                selector: Selector::SubTrigger {
                                    name: resolved,
                                    field: 3,
                                    index: path[1],
                                },
                            });
                        }
                    }
                    EditChange::Text { path, .. }
                        if table == "menus" && path.len() == 3 && path[0] == MENU_OPTIONS_FIELD =>
                    {
                        if let Some(opt_id) = value_list(&entry.value)
                            .and_then(|r| r.get(MENU_OPTIONS_FIELD))
                            .and_then(value_list)
                            .and_then(|opts| opts.get(path[1]))
                            .and_then(value_list)
                            .and_then(|o| o.first())
                            .and_then(serde_json::Value::as_str)
                        {
                            out.push(LockedEntry {
                                table: table.clone(),
                                id: format!("{resolved}.{opt_id}"),
                                module,
                                var,
                                selector: Selector::MenuOption {
                                    menu: resolved,
                                    option: opt_id.to_owned(),
                                    index: path[1],
                                },
                            });
                        }
                    }
                    _ => {}
                }
            }
            EditAt::Line { state, n } => {
                let locks = matches!(
                    &edit.change,
                    EditChange::Ops { how: BlockEdit::Replace, .. }
                        | EditChange::Conditional { .. }
                        | EditChange::Text { .. }
                );
                if !locks {
                    continue;
                }
                let Some(info) = atlas.tables.get("dialogs") else { continue };
                out.push(LockedEntry {
                    table: "dialogs".into(),
                    id: format!("{state}[{n}]"),
                    module: info.module.trim_end_matches(".py").to_owned(),
                    var: info.var.clone(),
                    selector: Selector::DialogLine { state: state.clone(), n: *n },
                });
            }
            EditAt::Indexed { table, index } => {
                let locks = matches!(
                    &edit.change,
                    EditChange::Ops { how: BlockEdit::Replace, .. } | EditChange::Conditional { .. }
                );
                if !locks {
                    continue;
                }
                let Some(info) = atlas.tables.get(table.as_str()) else { continue };
                if *index >= info.entries.len() {
                    continue;
                }
                out.push(LockedEntry {
                    table: table.clone(),
                    id: index.to_string(),
                    module: info.module.trim_end_matches(".py").to_owned(),
                    var: info.var.clone(),
                    selector: Selector::Indexed(*index),
                });
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

/// Python 2.7 text that prints `table<TAB>id<TAB>sha1` for each entry, from the kit's own list (`native_<module>`, the
/// overlay's untouched copy) in the staging folder it runs in.
pub fn fingerprint_script(entries: &[LockedEntry]) -> Result<String, String> {
    let mut out = String::from(
        "# GENERATED by uw (native.lock, E8): fingerprints of the Native entries the mod changes.\n\
         import os, sys\n\
         sys.path.insert(0, os.getcwd())\n\
         import uw_runtime as _uw\n",
    );
    let word = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    for entry in entries {
        if !word(&entry.module) || !word(&entry.var) {
            return Err(format!("native.lock: table `{}` has no kit module to fingerprint it from", entry.table));
        }
        let lit = |s: &str| serde_json::Value::from(s).to_string();
        let target_expr = match &entry.selector {
            Selector::Entry(r) => format!("_lst[_uw.find(_lst, {})]", lit(r)),
            Selector::MenuOption { menu, option, index } => {
                out.push_str(&format!(
                    "_lst = __import__({native}).{var}\n\
                     if [_o[0] for _o in _lst[_uw.find(_lst, {menu})][5]][{index}:{end}] != [{option}]:\n    \
                     raise _uw.UwRuntimeError('menu option %s.%s is not at place {index} in the kit: the atlas is of another kit, make it again' % ({menu}, {option}))\n",
                    native = lit(&format!("native_{}", entry.module)),
                    var = entry.var,
                    menu = lit(menu),
                    option = lit(option),
                    end = index + 1,
                ));
                format!("_uw.find_option(_lst, {}, {})", lit(menu), lit(option))
            }
            Selector::DialogLine { state, n } => format!("_uw.find_line(_lst, {}, {n})", lit(state)),
            Selector::SubTrigger { name, field, index } => {
                format!("_lst[_uw.find(_lst, {})][{field}][{index}]", lit(name))
            }
            Selector::Indexed(index) => format!("_lst[{index}]"),
        };
        out.push_str(&format!(
            "_lst = __import__({native}).{var}\n\
             print('%s\\t%s\\t%s' % ({table}, {id}, _uw.fingerprint({target_expr})))\n",
            native = lit(&format!("native_{}", entry.module)),
            var = entry.var,
            table = lit(&entry.table),
            id = lit(&entry.id),
        ));
    }
    Ok(out)
}

/// Parses the `table<TAB>id<TAB>sha1` lines [`fingerprint_script`] prints.
pub fn parse_fingerprints(text: &str) -> Result<Vec<(String, String, String)>, String> {
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|line| {
            let mut parts = line.trim_end_matches('\r').splitn(3, '\t');
            match (parts.next(), parts.next(), parts.next()) {
                (Some(t), Some(i), Some(f)) if f.len() == 40 => Ok((t.to_owned(), i.to_owned(), f.to_owned())),
                _ => Err(format!("native.lock: the kit's fingerprint step printed an unexpected line: {line}")),
            }
        })
        .collect()
}

/// Runs [`fingerprint_script`] with the kit's Python (`-B -E -s`) in `staging` (the kit was just run there).
pub fn take_fingerprints(
    work: &Path,
    staging: &Path,
    python: &Path,
    entries: &[LockedEntry],
) -> Result<Vec<(String, String, String)>, String> {
    if entries.is_empty() {
        return Ok(Vec::new());
    }
    let script = work.join("native_fingerprints.py");
    fs::write(&script, fingerprint_script(entries)?).map_err(|e| format!("{}: {e}", script.display()))?;
    let out = Command::new(python)
        .args(["-B", "-E", "-s"])
        .arg(&script)
        .current_dir(staging)
        .output()
        .map_err(|e| format!("{}: {e}", python.display()))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let tail: Vec<&str> = err.lines().rev().take(8).collect();
        return Err(format!(
            "native.lock: the kit could not fingerprint the Native entries the mod changes:\n    {}",
            tail.into_iter().rev().collect::<Vec<_>>().join("\n    ")
        ));
    }
    parse_fingerprints(&String::from_utf8_lossy(&out.stdout))
}

/// The copy of the last written lock in the build folder (`target/uw-build/<mod>/native.lock`).
pub fn backup_path(work: &Path) -> PathBuf {
    work.join(NATIVE_LOCK_FILE)
}

/// What [`apply`] did, for printing.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Applied {
    /// `table.id` of entries added to the lock.
    pub added: Vec<String>,
    /// `table.id` of entries whose new kit fingerprint was accepted (`--relock`).
    pub relocked: Vec<String>,
    /// The file was (re)written.
    pub wrote: bool,
}

/// Checks `current` (`(table, id, fingerprint)` from the kit) against `<dir>/native.lock`, applies `relock`
/// (`table.id` paths or [`RELOCK_ALL`]), grows the lock and writes it when it changed. `work` is the build folder,
/// where a copy of the lock is kept. An `Err` stops the build; the lock is then left as it was.
pub fn apply(
    dir: &Path,
    work: &Path,
    current: &[(String, String, String)],
    relock: &[String],
) -> Result<Applied, String> {
    let path = dir.join(NATIVE_LOCK_FILE);
    let backup = backup_path(work);
    let old_text = match fs::read_to_string(&path) {
        Ok(text) => Some(text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    if old_text.is_none() && backup.is_file() {
        return Err(format!(
            "{NATIVE_LOCK_FILE} is missing, but a previous build wrote one: without it the build cannot tell whether a \
             Native entry the mod changes was changed in the kit. Restore it (e.g. `git checkout {NATIVE_LOCK_FILE}`, or \
             copy {}), or delete that copy to start a new lock on purpose.",
            backup.display()
        ));
    }
    let original = match &old_text {
        Some(text) => NativeLock::parse(text)?,
        None => NativeLock::new(),
    };
    let mut lock = original.clone();
    let mut applied = Applied::default();
    let changed = lock.changed(current.iter().map(|(t, i, f)| (t.as_str(), i.as_str(), f.as_str())));
    for path_arg in relock {
        if path_arg == RELOCK_ALL {
            for c in &changed {
                lock.relock(&c.path(), &c.found)?;
                applied.relocked.push(c.path());
            }
            continue;
        }
        let found = current.iter().find(|(t, i, _)| format!("{t}.{i}") == *path_arg);
        let Some((_, _, fp)) = found else {
            return Err(format!(
                "--relock {path_arg}: this build does not change that Native entry (it changes: {})",
                if current.is_empty() {
                    "none".to_owned()
                } else {
                    current.iter().map(|(t, i, _)| format!("{t}.{i}")).collect::<Vec<_>>().join(", ")
                }
            ));
        };
        lock.relock(path_arg, fp)?;
        if changed.iter().any(|c| c.path() == *path_arg) && !applied.relocked.contains(path_arg) {
            applied.relocked.push(path_arg.clone());
        }
    }
    lock.check(current.iter().map(|(t, i, f)| (t.as_str(), i.as_str(), f.as_str())))?;
    applied.added = lock.grow(current.iter().map(|(t, i, f)| (t.as_str(), i.as_str(), f.as_str())));
    // the first build that changes a Native entry writes the file; a mod that never did keeps no empty lock
    let needed = old_text.is_some() || lock.entries().next().is_some();
    if needed && (lock != original || old_text.is_none()) {
        let text = lock.to_text();
        write_replacing(&path, text.as_bytes())?;
        applied.wrote = true;
    }
    if needed {
        // the copy that tells a later build the lock existed; failing to keep it does not fail the build
        if fs::create_dir_all(work).is_ok() {
            let _ = write_replacing(&backup, lock.to_text().as_bytes());
        }
    }
    Ok(applied)
}

/// Writes `path` whole: a new file beside it (never one found there), synced, then renamed over the old one, so a
/// crash leaves either the old file or the new one, never half of one.
fn write_replacing(path: &Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let tmp = path.with_file_name(format!("{name}.{}.tmp", std::process::id()));
    // a file already there is not this call's: it is left alone, and nothing is written
    let file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)
        .map_err(|e| format!("{}: {}: {e}; {} was not changed", path.display(), tmp.display(), path.display()))?;
    // from here the temporary file is this call's own: a failure removes it
    let result = (|| {
        let mut file = file;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&tmp, path)
    })();
    if let Err(e) = result {
        let _ = fs::remove_file(&tmp);
        return Err(format!("{}: {e}; it was not changed", path.display()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

    fn scratch(name: &str) -> (PathBuf, PathBuf) {
        let root = std::env::temp_dir().join(format!("uw-native-guard-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let dir = root.join("project");
        let work = root.join("work");
        fs::create_dir_all(&dir).unwrap();
        (dir, work)
    }

    fn fp(t: &str, i: &str, f: &str) -> (String, String, String) {
        (t.into(), i.into(), f.into())
    }

    fn lock_text(dir: &Path) -> String {
        fs::read_to_string(dir.join(NATIVE_LOCK_FILE)).unwrap()
    }

    #[test]
    fn first_build_writes_the_lock_and_a_copy() {
        let (dir, work) = scratch("first");
        let done = apply(&dir, &work, &[fp("scripts", "game_start", A)], &[]).unwrap();
        assert_eq!(done.added, ["scripts.game_start"]);
        assert!(done.wrote);
        assert!(lock_text(&dir).contains(&format!("game_start = \"{A}\"")));
        assert_eq!(fs::read_to_string(backup_path(&work)).unwrap(), lock_text(&dir));
        // no leftover temporary file
        let names: Vec<String> = fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        assert_eq!(names, [NATIVE_LOCK_FILE]);
    }

    #[test]
    fn a_mod_without_native_changes_writes_no_lock() {
        let (dir, work) = scratch("none");
        let done = apply(&dir, &work, &[], &[]).unwrap();
        assert_eq!(done, Applied::default());
        assert!(!dir.join(NATIVE_LOCK_FILE).exists());
        assert!(!backup_path(&work).exists());
    }

    #[test]
    fn same_kit_holds_and_leaves_the_file_alone() {
        let (dir, work) = scratch("holds");
        apply(&dir, &work, &[fp("scripts", "game_start", A)], &[]).unwrap();
        let before = lock_text(&dir);
        let done = apply(&dir, &work, &[fp("scripts", "game_start", A)], &[]).unwrap();
        assert!(!done.wrote && done.added.is_empty());
        assert_eq!(lock_text(&dir), before);
    }

    #[test]
    fn changed_kit_entry_stops_the_build_and_keeps_the_lock() {
        let (dir, work) = scratch("changed");
        apply(&dir, &work, &[fp("scripts", "game_start", A)], &[]).unwrap();
        let before = lock_text(&dir);
        let err = apply(&dir, &work, &[fp("scripts", "game_start", B), fp("scripts", "new_one", A)], &[]).unwrap_err();
        assert!(err.contains("scripts.game_start"), "{err}");
        assert!(err.contains("uw build --relock scripts.game_start"), "{err}");
        assert_eq!(lock_text(&dir), before, "a failed check writes nothing");
    }

    #[test]
    fn relock_accepts_the_new_fingerprint() {
        let (dir, work) = scratch("relock");
        apply(&dir, &work, &[fp("scripts", "game_start", A), fp("scripts", "other", A)], &[]).unwrap();
        let now = [fp("scripts", "game_start", B), fp("scripts", "other", B)];
        // one path accepts only that entry: the other still stops the build
        let err = apply(&dir, &work, &now, &["scripts.game_start".into()]).unwrap_err();
        assert!(err.contains("scripts.other") && !err.contains("relock scripts.game_start"), "{err}");
        let done = apply(&dir, &work, &now, &["scripts.game_start".into(), "scripts.other".into()]).unwrap();
        assert_eq!(done.relocked, ["scripts.game_start", "scripts.other"]);
        assert!(done.wrote);
        assert!(lock_text(&dir).contains(&format!("game_start = \"{B}\"")));
        assert!(apply(&dir, &work, &now, &[]).is_ok());
        // `all` takes every change
        let later = [fp("scripts", "game_start", A), fp("scripts", "other", A)];
        let done = apply(&dir, &work, &later, &[RELOCK_ALL.into()]).unwrap();
        assert_eq!(done.relocked.len(), 2);
        // a path the build does not change is refused
        assert!(apply(&dir, &work, &later, &["scripts.missing".into()]).unwrap_err().contains("does not change"));
    }

    #[test]
    fn an_entry_no_longer_changed_keeps_its_line() {
        let (dir, work) = scratch("unused");
        apply(&dir, &work, &[fp("scripts", "game_start", A)], &[]).unwrap();
        let done = apply(&dir, &work, &[], &[]).unwrap();
        assert!(done.wrote);
        assert!(lock_text(&dir).contains("unused = true"), "{}", lock_text(&dir));
    }

    #[test]
    fn a_lost_lock_after_a_build_stops() {
        let (dir, work) = scratch("lost");
        apply(&dir, &work, &[fp("scripts", "game_start", A)], &[]).unwrap();
        fs::remove_file(dir.join(NATIVE_LOCK_FILE)).unwrap();
        let err = apply(&dir, &work, &[fp("scripts", "game_start", B)], &[]).unwrap_err();
        assert!(err.contains("missing"), "{err}");
        assert!(!dir.join(NATIVE_LOCK_FILE).exists());
        // the copy restores it, and the change is then caught
        fs::copy(backup_path(&work), dir.join(NATIVE_LOCK_FILE)).unwrap();
        assert!(apply(&dir, &work, &[fp("scripts", "game_start", B)], &[]).unwrap_err().contains("--relock"));
    }

    fn locked(table: &str, id: &str, module: &str, var: &str) -> LockedEntry {
        LockedEntry {
            table: table.into(),
            id: id.into(),
            module: module.into(),
            var: var.into(),
            selector: Selector::Entry(id.into()),
        }
    }

    #[test]
    fn script_and_output_lines() {
        let text = fingerprint_script(&[locked("scripts", "game_start", "module_scripts", "scripts")]).unwrap();
        assert!(text.contains("__import__(\"native_module_scripts\").scripts"), "{text}");
        assert!(text.contains("_uw.find(_lst, \"game_start\")"), "{text}");
        let text = fingerprint_script(&[locked("troops", "swadian_recruit", "module_troops", "troops")]).unwrap();
        assert!(text.contains("__import__(\"native_module_troops\").troops"), "{text}");
        assert!(text.contains("print('%s\\t%s\\t%s' % (\"troops\", \"swadian_recruit\""), "{text}");
        let opt_text = fingerprint_script(&[LockedEntry {
            table: "menus".into(),
            id: "camp.camp_action".into(),
            module: "module_game_menus".into(),
            var: "game_menus".into(),
            selector: Selector::MenuOption { menu: "camp".into(), option: "camp_action".into(), index: 2 },
        }])
        .unwrap();
        assert!(opt_text.contains("_uw.find_option(_lst, \"camp\", \"camp_action\")"), "{opt_text}");
        // the edit goes by place: another option there (an old atlas) stops the build
        assert!(opt_text.contains("[5]][2:3] != [\"camp_action\"]:\n    raise _uw.UwRuntimeError("), "{opt_text}");
        let dlg_text = fingerprint_script(&[LockedEntry {
            table: "dialogs".into(),
            id: "start[1]".into(),
            module: "module_dialogs".into(),
            var: "dialogs".into(),
            selector: Selector::DialogLine { state: "start".into(), n: 1 },
        }])
        .unwrap();
        assert!(dlg_text.contains("_uw.find_line(_lst, \"start\", 1)"), "{dlg_text}");
        assert!(fingerprint_script(&[locked("x", "y", "", "x")]).is_err());
        assert!(fingerprint_script(&[locked("x", "y", "m", "x; import os")]).is_err());
        assert_eq!(parse_fingerprints(&format!("scripts\tgame_start\t{A}\r\n\n")).unwrap(), [fp("scripts", "game_start", A)]);
        assert!(parse_fingerprints("scripts\tgame_start\tshort\n").is_err());
    }

    fn atlas() -> Atlas {
        Atlas::from_str(
            r#"{"schema":1,"kit_hash":"guard","ops":[],"hooks":[],"ranges":[],"constants":[],"tables":{
            "scripts":{"module":"module_scripts","var":"scripts","id_file":"ID_scripts","id_prefix":"script_","ref_tag":"script",
              "entries":[{"index":0,"name":"game_start","id":"script_game_start","dup":null,"line":1,"value":null}]},
            "menus":{"module":"module_game_menus","var":"game_menus","id_file":"ID_menus","id_prefix":"menu_","ref_tag":"mnu",
              "entries":[{"index":0,"name":"camp","id":"menu_camp","dup":null,"line":1,"value":["camp",0,"T","none",{"list":[]},{"list":[["camp_action",{"list":[]},"Act",{"list":[]}],["camp_wait",{"list":[]},"Wait",{"list":[]}]]}]}]},
            "dialogs":{"module":"module_dialogs","var":"dialogs","id_file":null,"id_prefix":null,"ref_tag":null,
              "entries":[{"index":0,"name":null,"id":null,"dup":null,"line":1,"value":[0,"start",{"list":[]},"Hi","close_window",{"list":[]}]}]},
            "simple_triggers":{"module":"module_simple_triggers","var":"simple_triggers","id_file":null,"id_prefix":null,"ref_tag":null,
              "entries":[{"index":0,"name":null,"id":null,"dup":null,"line":1,"value":[24.0,{"list":[]}]}]},
            "troops":{"module":"module_troops","var":"troops","id_file":"ID_troops","id_prefix":"trp_","ref_tag":"trp",
              "entries":[{"index":0,"name":"swadian_recruit","id":"trp_swadian_recruit","dup":null,"line":1,"value":null},
                         {"index":1,"name":"twin","id":"trp_twin","dup":2,"line":2,"value":null}]}}}"#,
        )
        .expect("test atlas")
    }

    fn edit(table: &str, name: &str, change: EditChange) -> uw_core::NativeEdit {
        uw_core::NativeEdit {
            at: EditAt::Entry { table: table.into(), name: name.into() },
            change,
            origin: "m:1".into(),
        }
    }

    fn ops(path: Vec<usize>, how: BlockEdit) -> EditChange {
        EditChange::Ops { path, how, ops: Vec::new() }
    }

    #[test]
    fn a_hash_part_that_is_not_a_count_is_an_error_not_the_first_record() {
        // `twin` twice, like a kit that names two records the same; `solo` once.
        let table: uw_atlas::Table = serde_json::from_str(
            r#"{"module":"module_troops","var":"troops","id_file":"ID_troops","id_prefix":"trp_","entries":[
                {"index":0,"name":"twin","id":null,"dup":1,"line":1,"value":null},
                {"index":1,"name":"twin","id":"trp_twin","dup":2,"line":2,"value":null},
                {"index":2,"name":"solo","id":"trp_solo","dup":null,"line":3,"value":null}]}"#,
        )
        .unwrap();
        // `#1` and `#2` pick one; a plain repeated name picks the first, and its key gains its `#n`
        assert_eq!(resolve_atlas_entry_checked(&table, "twin#1").unwrap().unwrap().0, "twin#1");
        assert_eq!(resolve_atlas_entry_checked(&table, "twin#2").unwrap().unwrap().0, "twin#2");
        assert_eq!(resolve_atlas_entry_checked(&table, "twin").unwrap().unwrap().0, "twin#1");
        assert_eq!(resolve_atlas_entry_checked(&table, "solo").unwrap().unwrap().0, "solo");
        // a bad `#` part is the key's mistake, never the first record of that name
        for bad in ["twin#x", "twin#0", "twin#", "twin#-1", "twin#1.5"] {
            let err = resolve_atlas_entry_checked(&table, bad).unwrap_err();
            assert!(err.starts_with(bad), "{err}");
            assert!(err.contains("a whole number from 1"), "{err}");
            assert!(err.contains("twin#1 .. twin#2"), "the hint names the occurrences: {err}");
        }
        // an occurrence no record has stays "no such entry", not an error
        assert!(resolve_atlas_entry_checked(&table, "twin#3").unwrap().is_none());
        // a name the kit has once: the hint says a `#` does not apply; `#2` is simply not there
        let err = resolve_atlas_entry_checked(&table, "solo#x").unwrap_err();
        assert!(err.contains("a whole number from 1"), "{err}");
        assert!(err.contains("one entry named 'solo'"), "{err}");
        assert!(resolve_atlas_entry_checked(&table, "solo#2").unwrap().is_none());
        // an unknown name: the hint says so
        let err = resolve_atlas_entry_checked(&table, "nope#x").unwrap_err();
        assert!(err.contains("no entry named 'nope'"), "{err}");
        // the unchecked form is for keys the lowering already checked: it never falls back to a bad key
        assert!(resolve_atlas_entry(&table, "twin#x").is_none());
    }

    #[test]
    fn what_is_locked() {
        let lowered = Lowered {
            overrides: vec![("scripts".into(), "game_start".into(), None), ("scripts".into(), "uw_own".into(), None)],
            native_edits: vec![
                edit("troops", "swadian_recruit", EditChange::Record { kind: "troop".into(), body: " level 22 ".into() }),
                edit("troops", "twin", EditChange::Record { kind: "troop".into(), body: String::new() }),
                // replaced enter block AND replaced menu option are locked; wrap and top-level menu text are not
                edit("menus", "camp", ops(vec![MENU_ENTER_FIELD], BlockEdit::Replace)),
                edit("menus", "camp", ops(vec![MENU_ENTER_FIELD], BlockEdit::Prepend)),
                edit("menus", "camp", EditChange::Text { path: vec![2], text: "T".into() }),
                edit("menus", "camp", ops(vec![5, 1, 1], BlockEdit::Replace)),
                // dialog line replacement and simple trigger replacement are locked; dialog wrap is not
                uw_core::NativeEdit {
                    at: EditAt::Line { state: "start".into(), n: 0 },
                    change: ops(vec![5], BlockEdit::Replace),
                    origin: "m:2".into(),
                },
                uw_core::NativeEdit {
                    at: EditAt::Line { state: "start".into(), n: 1 },
                    change: ops(vec![5], BlockEdit::Append),
                    origin: "m:3".into(),
                },
                uw_core::NativeEdit {
                    at: EditAt::Indexed { table: "simple_triggers".into(), index: 0 },
                    change: EditChange::Conditional { path: vec![1], cond: Vec::new(), body: Vec::new(), keep_reg0: false },
                    origin: "m:4".into(),
                },
                // a record the kit does not have is not Native
                edit("troops", "nobody", EditChange::Record { kind: "troop".into(), body: String::new() }),
            ],
            ..Lowered::default()
        };
        let paths: Vec<String> = locked_entries(&lowered, &atlas()).iter().map(|e| format!("{}.{}", e.table, e.id)).collect();
        assert_eq!(
            paths,
            [
                "dialogs.start[0]",
                "menus.camp",
                "menus.camp.camp_wait",
                "scripts.game_start",
                "simple_triggers.0",
                "troops.swadian_recruit",
                "troops.twin#2",
            ]
        );
        let troop = locked_entries(&lowered, &atlas()).into_iter().find(|e| e.table == "troops").unwrap();
        assert_eq!((troop.module.as_str(), troop.var.as_str()), ("module_troops", "troops"));

        // only additions, wraps, and top-level menu text edits: nothing locked
        let lowered = Lowered {
            menu_appends: vec![("camp".into(), Vec::new())],
            native_edits: vec![
                edit("menus", "camp", ops(vec![MENU_ENTER_FIELD], BlockEdit::Append)),
                edit("menus", "camp", ops(vec![5, 0, 3], BlockEdit::Prepend)),
                edit("menus", "camp", EditChange::Text { path: vec![2], text: "T".into() }),
            ],
            ..Lowered::default()
        };
        assert!(locked_entries(&lowered, &atlas()).is_empty());

        // conditional overrides on scripts, menu enter blocks, options, and dialogs ARE locked
        let lowered = Lowered {
            native_edits: vec![
                edit("menus", "camp", EditChange::Conditional { path: vec![MENU_ENTER_FIELD], cond: Vec::new(), body: Vec::new(), keep_reg0: false }),
                edit("menus", "camp", EditChange::Conditional { path: vec![5, 0, 3], cond: Vec::new(), body: Vec::new(), keep_reg0: false }),
                uw_core::NativeEdit {
                    at: EditAt::Line { state: "start".into(), n: 0 },
                    change: EditChange::Conditional { path: vec![5], cond: Vec::new(), body: Vec::new(), keep_reg0: false },
                    origin: "m:5".into(),
                },
                edit("scripts", "game_start", EditChange::Conditional { path: vec![1], cond: Vec::new(), body: Vec::new(), keep_reg0: false }),
            ],
            ..Lowered::default()
        };
        let paths: Vec<String> = locked_entries(&lowered, &atlas()).iter().map(|e| format!("{}.{}", e.table, e.id)).collect();
        assert_eq!(paths, ["dialogs.start[0]", "menus.camp", "menus.camp.camp_action", "scripts.game_start"]);
    }

    #[test]
    fn a_temporary_file_already_there_is_left_alone() {
        let (dir, _) = scratch("tmp-there");
        let path = dir.join(NATIVE_LOCK_FILE);
        fs::write(&path, "old").unwrap();
        let tmp = dir.join(format!("{NATIVE_LOCK_FILE}.{}.tmp", std::process::id()));
        fs::write(&tmp, "someone else's").unwrap();
        let err = write_replacing(&path, b"new").unwrap_err();
        assert!(err.contains("was not changed"), "{err}");
        assert_eq!(fs::read_to_string(&tmp).unwrap(), "someone else's", "a file this call did not make is kept");
        assert_eq!(fs::read_to_string(&path).unwrap(), "old");
    }

    #[test]
    fn a_temporary_file_made_by_a_failed_write_is_removed() {
        let (dir, _) = scratch("tmp-failed");
        // the target is a folder with a file in it: the new file is made and written, the rename fails
        let path = dir.join(NATIVE_LOCK_FILE);
        fs::create_dir_all(path.join("inside")).unwrap();
        assert!(write_replacing(&path, b"new").is_err());
        let tmp = dir.join(format!("{NATIVE_LOCK_FILE}.{}.tmp", std::process::id()));
        assert!(!tmp.exists(), "the call's own temporary file is removed");
        assert!(path.join("inside").is_dir());
    }
}
