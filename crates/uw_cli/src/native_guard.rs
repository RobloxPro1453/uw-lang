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
//! Locked are kit scripts the mod overrides or wraps, kit menus whose enter block it replaces, and kit records it
//! overrides whole (`override troop.x { … }`, any record table); see [`locked_entries`]. Adding to an entry (a menu
//! option, mission template triggers, dialog lines) does not depend on what the entry holds, so those entries are not
//! locked.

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

/// One Native entry the build changes the inside of: its atlas table and name (`name#n` when the kit repeats it), and
/// where the kit keeps it (the patch module and the list variable in it, from the atlas).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct LockedEntry {
    pub table: String,
    pub id: String,
    pub module: String,
    pub var: String,
}

/// Every Native entry this build changes the inside of, sorted, once each. What the mod's result depends on is
/// locked; what only adds to an entry is not (E8):
///
/// - `scripts`: a kit script the mod overrides (its body replaced or emptied) or wraps (`native()`, listeners);
/// - `menus`: a kit menu whose enter block the mod replaces (`override menu.x { … }` without `native()`, or `when
///   false`): the kit's block is thrown away, so a kit change to it would be lost silently. A menu's text, its
///   options, a `native()` wrap of its enter block and `on menu.x.enter` keep or add to what the kit has: not locked;
/// - any record table (`troops`, `items`, `parties`, `factions`, …): a record the mod overrides whole
///   (`override troop.x { … }`): the record is copied from the kit's and written back, so every field the mod did not
///   write comes from the kit version it was written against.
///
/// Dialog line edits, new options, lines and records are not locked. An entry the mod makes itself is not Native and
/// is left out; so is a table the atlas does not know.
pub fn locked_entries(lowered: &Lowered, atlas: &Atlas) -> Vec<LockedEntry> {
    let mut wanted: Vec<(&str, &str)> = Vec::new();
    for (table, id, _) in &lowered.overrides {
        if table == "scripts" {
            wanted.push(("scripts", id));
        }
    }
    wanted.extend(lowered.script_prepends.iter().map(|(id, _)| ("scripts", id.as_str())));
    wanted.extend(lowered.script_appends.iter().map(|(id, _)| ("scripts", id.as_str())));
    for edit in &lowered.native_edits {
        let EditAt::Entry { table, name } = &edit.at else { continue };
        let locks = match &edit.change {
            EditChange::Record { .. } => true,
            EditChange::Conditional { path, .. } => {
                table == "scripts" || (table == "menus" && path.as_slice() == [MENU_ENTER_FIELD])
            }
            EditChange::Ops { path, how: BlockEdit::Replace, .. } => table == "menus" && path.as_slice() == [MENU_ENTER_FIELD],
            _ => false,
        };
        if locks {
            wanted.push((table, name));
        }
    }
    let mut out: Vec<LockedEntry> = wanted
        .into_iter()
        .filter_map(|(table, id)| {
            let info = atlas.tables.get(table)?;
            // the name as the kit's list is searched by (`uw_runtime.find`): `name#n` when the kit repeats it
            let (bare, _) = id.split_once('#').unwrap_or((id, ""));
            let entry = info.entries.iter().find(|e| e.name.as_deref() == Some(id) || e.name.as_deref() == Some(bare))?;
            let id = match entry.dup {
                Some(n) if !id.contains('#') => format!("{id}#{n}"),
                _ => id.to_owned(),
            };
            Some(LockedEntry { table: table.to_owned(), id, module: info.module.clone(), var: info.var.clone() })
        })
        .collect();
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
        out.push_str(&format!(
            "_lst = __import__({native}).{var}\n\
             print('%s\\t%s\\t%s' % ({table}, {id}, _uw.fingerprint(_lst[_uw.find(_lst, {id})])))\n",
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
        LockedEntry { table: table.into(), id: id.into(), module: module.into(), var: var.into() }
    }

    #[test]
    fn script_and_output_lines() {
        let text = fingerprint_script(&[locked("scripts", "game_start", "module_scripts", "scripts")]).unwrap();
        assert!(text.contains("__import__(\"native_module_scripts\").scripts"), "{text}");
        assert!(text.contains("_uw.find(_lst, \"game_start\")"), "{text}");
        let text = fingerprint_script(&[locked("troops", "swadian_recruit", "module_troops", "troops")]).unwrap();
        assert!(text.contains("__import__(\"native_module_troops\").troops"), "{text}");
        assert!(text.contains("print('%s\\t%s\\t%s' % (\"troops\", \"swadian_recruit\""), "{text}");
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
              "entries":[{"index":0,"name":"camp","id":"menu_camp","dup":null,"line":1,"value":null}]},
            "troops":{"module":"module_troops","var":"troops","id_file":"ID_troops","id_prefix":"trp_","ref_tag":"trp",
              "entries":[{"index":0,"name":"swadian_recruit","id":"trp_swadian_recruit","dup":null,"line":1,"value":null},
                         {"index":1,"name":"twin","id":"trp_twin","dup":2,"line":2,"value":null}]}}}"#,
        )
        .expect("test atlas")
    }

    fn edit(table: &str, name: &str, change: EditChange) -> uw_core::NativeEdit {
        uw_core::NativeEdit { at: EditAt::Entry { table: table.into(), name: name.into() }, change, origin: "m:1".into() }
    }

    fn ops(path: Vec<usize>, how: BlockEdit) -> EditChange {
        EditChange::Ops { path, how, ops: Vec::new() }
    }

    #[test]
    fn what_is_locked() {
        let lowered = Lowered {
            overrides: vec![("scripts".into(), "game_start".into(), None), ("scripts".into(), "uw_own".into(), None)],
            native_edits: vec![
                edit("troops", "swadian_recruit", EditChange::Record { kind: "troop".into(), body: " level 22 ".into() }),
                edit("troops", "twin", EditChange::Record { kind: "troop".into(), body: String::new() }),
                // a replaced enter block is locked; a wrap, the text and an option are not
                edit("menus", "camp", ops(vec![MENU_ENTER_FIELD], BlockEdit::Replace)),
                edit("menus", "camp", ops(vec![MENU_ENTER_FIELD], BlockEdit::Prepend)),
                edit("menus", "camp", EditChange::Text { path: vec![2], text: "T".into() }),
                edit("menus", "camp", ops(vec![5, 1, 1], BlockEdit::Replace)),
                // a record the kit does not have is not Native
                edit("troops", "nobody", EditChange::Record { kind: "troop".into(), body: String::new() }),
            ],
            ..Lowered::default()
        };
        let paths: Vec<String> = locked_entries(&lowered, &atlas()).iter().map(|e| format!("{}.{}", e.table, e.id)).collect();
        assert_eq!(paths, ["menus.camp", "scripts.game_start", "troops.swadian_recruit", "troops.twin#2"]);
        let troop = locked_entries(&lowered, &atlas()).into_iter().find(|e| e.table == "troops").unwrap();
        assert_eq!((troop.module.as_str(), troop.var.as_str()), ("module_troops", "troops"));

        // only additions and option / text edits: nothing locked
        let lowered = Lowered {
            menu_appends: vec![("camp".into(), Vec::new())],
            native_edits: vec![
                edit("menus", "camp", ops(vec![MENU_ENTER_FIELD], BlockEdit::Append)),
                edit("menus", "camp", EditChange::Text { path: vec![2], text: "T".into() }),
            ],
            ..Lowered::default()
        };
        assert!(locked_entries(&lowered, &atlas()).is_empty());

        // conditional overrides on scripts and menu enter blocks ARE locked
        let lowered = Lowered {
            native_edits: vec![
                edit("menus", "camp", EditChange::Conditional { path: vec![MENU_ENTER_FIELD], cond: Vec::new(), body: Vec::new(), keep_reg0: false }),
                edit("scripts", "game_start", EditChange::Conditional { path: vec![1], cond: Vec::new(), body: Vec::new(), keep_reg0: false }),
            ],
            ..Lowered::default()
        };
        let paths: Vec<String> = locked_entries(&lowered, &atlas()).iter().map(|e| format!("{}.{}", e.table, e.id)).collect();
        assert_eq!(paths, ["menus.camp", "scripts.game_start"]);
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
