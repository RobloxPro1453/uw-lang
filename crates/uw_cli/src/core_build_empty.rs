//! `base: empty` compile path (SAL-C11, ROADMAP I2): the project's base selection, its lock, the
//! empty-base skeleton and the seed plan the build starts from instead of Native's tables.
//!
//! The selection lives in `uw.toml`, not in the language (DIL_V1 §9): `base = "native"` (the
//! default when the file or the key is absent, and the build report says so) or `base = "empty"`.
//! Once a project has been built its base is locked in `base.lock` (a write-once sibling of
//! `slots.lock`/`flows.lock` in the same lock family, §15) and changing `uw.toml` afterwards is an
//! error: the two bases number records completely differently, so a silent switch would renumber a
//! saved game (ROADMAP I, U13).
//!
//! The seed plan is the seam the neighbouring lanes fill: SAL-C12 supplies the hardwired
//! placeholder records (as whole-record Python values at their positions) and SAL-C13 the empty
//! `game_*` scripts. This module only validates, orders and turns that plan into patches, and
//! checks that no user patch edits an entry the empty base never seeded. Wiring into
//! `core_build::run`, the emit step and `uw new --empty` is the integrator's (exact points in the
//! lane report); nothing here touches `core_build.rs`.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use uw_atlas::Atlas;
use uw_check::{Action, Checked, Op, Patch};

/// The file in the project folder that locks the base (`base = "empty"`), written once by the
/// first successful build path and never rewritten.
pub const BASE_LOCK_FILE: &str = "base.lock";
/// The project settings file (DIL_V1 §9).
pub const UW_TOML_FILE: &str = "uw.toml";
/// The only entry file today (`core_build` reads `main.uw`); a different `entry` is an error,
/// never silently ignored.
pub const DEFAULT_ENTRY: &str = "main.uw";

/// The project's base: Native's tables patched, or a world started from placeholder seeds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Base {
    Native,
    Empty,
}

impl Base {
    /// The `uw.toml` spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            Base::Native => "native",
            Base::Empty => "empty",
        }
    }

    /// One `base` value, with the honest error for anything else. `native-export` is called out
    /// separately: it is the whole-table export folder of `uw new --from native`, which `uw build`
    /// routes to `build-project`, never a compilable core base.
    pub fn parse(value: &str, shown: &str) -> Result<Base, String> {
        match value {
            "native" => Ok(Base::Native),
            "empty" => Ok(Base::Empty),
            "native-export" => Err(format!(
                "{shown}: base = \"native-export\" is a whole-table export (`uw new --from native`), \
                 not a core project base; build it with `uw build-project`, or remove main.uw's folder \
                 mix-up by starting the core mod in its own folder"
            )),
            other => Err(format!(
                "{shown}: unknown base \"{other}\" (base = \"native\" or base = \"empty\")"
            )),
        }
    }
}

/// What `uw.toml` gave the build: the base and whether it was written down at all (the default is
/// reported, DIL_V1 §9).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectSettings {
    pub base: Base,
    pub base_explicit: bool,
    pub entry: String,
}

impl Default for ProjectSettings {
    fn default() -> ProjectSettings {
        ProjectSettings {
            base: Base::Native,
            base_explicit: false,
            entry: DEFAULT_ENTRY.to_owned(),
        }
    }
}

/// The build report's base line: an explicit base names `uw.toml`, the default says it is assumed.
pub fn describe(settings: &ProjectSettings) -> String {
    if settings.base_explicit {
        format!("base {} ({UW_TOML_FILE})", settings.base.as_str())
    } else {
        format!(
            "base {} (default: no base in {UW_TOML_FILE})",
            settings.base.as_str()
        )
    }
}

/// The `#` comment of one `uw.toml` line removed: a `#` inside quotes is text, not a comment.
fn strip_comment(line: &str) -> &str {
    let mut single = false;
    let mut double = false;
    let mut escaped = false;
    for (i, c) in line.char_indices() {
        if double && escaped {
            escaped = false;
            continue;
        }
        match c {
            '\\' if double => escaped = true,
            '"' if !single => double = !double,
            '\'' if !double => single = !single,
            '#' if !single && !double => return line[..i].trim_end(),
            _ => {}
        }
    }
    line.trim_end()
}

/// A quoted TOML string (`"…"` with the two escapes a base/entry ever needs, or `'…'` literal).
fn quoted(value: &str) -> Option<String> {
    let value = value.trim();
    if let Some(inner) = value.strip_prefix('"').and_then(|v| v.strip_suffix('"')) {
        let mut out = String::with_capacity(inner.len());
        let mut chars = inner.chars();
        while let Some(c) = chars.next() {
            match c {
                '\\' => match chars.next() {
                    Some('"') => out.push('"'),
                    Some('\\') => out.push('\\'),
                    Some(other) => {
                        out.push('\\');
                        out.push(other);
                    }
                    None => out.push('\\'),
                },
                c => out.push(c),
            }
        }
        Some(out)
    } else if let Some(inner) = value.strip_prefix('\'').and_then(|v| v.strip_suffix('\'')) {
        Some(inner.to_owned())
    } else {
        None
    }
}

/// Parses the top-level `base`/`entry` keys of one `uw.toml` text. Keys inside a `[section]` are
/// not the project's settings and are ignored (full TOML validation stays with the languages
/// reader in `uw_decomp::project`); a malformed top-level line, a duplicate `base`/`entry`, an
/// unquoted value or a non-`main.uw` entry is an error, never a silent default.
pub fn parse_uw_toml(text: &str, shown: &str) -> Result<ProjectSettings, String> {
    let mut settings = ProjectSettings::default();
    let mut seen_base = false;
    let mut seen_entry = false;
    let mut in_section = false;
    for (n, raw) in text.lines().enumerate() {
        let line_no = n + 1;
        let line = strip_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') {
            in_section = true;
            continue;
        }
        if in_section {
            continue;
        }
        let Some(eq) = line.find('=') else {
            return Err(format!(
                "{shown}:{line_no}: expected `key = \"value\"`, got `{line}` \
                 (project settings are `base` and `entry`, for example `base = \"empty\"`)"
            ));
        };
        let key = line[..eq].trim();
        if key != "base" && key != "entry" {
            continue;
        }
        let value = quoted(&line[eq + 1..]).ok_or_else(|| {
            format!("{shown}:{line_no}: {key} must be a quoted string like `{key} = \"empty\"`")
        })?;
        if key == "base" {
            if seen_base {
                return Err(format!(
                    "{shown}:{line_no}: base is written twice; keep one `base = …` line"
                ));
            }
            seen_base = true;
            settings.base = Base::parse(&value, &format!("{shown}:{line_no}"))?;
            settings.base_explicit = true;
        } else {
            if seen_entry {
                return Err(format!(
                    "{shown}:{line_no}: entry is written twice; keep one `entry = …` line"
                ));
            }
            seen_entry = true;
            if value != DEFAULT_ENTRY {
                return Err(format!(
                    "{shown}:{line_no}: entry = \"{value}\" is not built yet: `uw build` reads {DEFAULT_ENTRY}; \
                     rename the file to {DEFAULT_ENTRY} (or drop the entry line)"
                ));
            }
            settings.entry = value;
        }
    }
    Ok(settings)
}

/// The settings of the project in `dir`: no `uw.toml` is the native default, a present but broken
/// one is an error (a typo must not silently choose a base).
pub fn settings_of(dir: &Path) -> Result<ProjectSettings, String> {
    let path = dir.join(UW_TOML_FILE);
    match fs::read_to_string(&path) {
        Ok(text) => parse_uw_toml(&text, &path.display().to_string()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(ProjectSettings::default()),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

/// The base of the project in `dir` (see [`settings_of`]).
pub fn base_of(dir: &Path) -> Result<Base, String> {
    Ok(settings_of(dir)?.base)
}

/// The base locked by the first build, if `base.lock` exists. A malformed lock is an error: the
/// base is never guessed from a broken file.
pub fn locked_base(dir: &Path) -> Result<Option<Base>, String> {
    let path = dir.join(BASE_LOCK_FILE);
    match fs::read_to_string(&path) {
        Ok(text) => Ok(Some(
            parse_uw_toml(&text, &path.display().to_string())?.base,
        )),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

/// Refuses a base different from the locked one, before anything is lowered or written. With no
/// lock yet (first build) every base passes.
pub fn check_base_unchanged(dir: &Path, current: Base) -> Result<(), String> {
    match locked_base(dir)? {
        Some(locked) if locked != current => Err(format!(
            "the base cannot change after the first build: {BASE_LOCK_FILE} locked base \"{}\" \
             (saved games number the tables that base built), but {UW_TOML_FILE} now says \"{}\"; \
             put `base = \"{}\"` back, or start the other world in a new folder",
            locked.as_str(),
            current.as_str(),
            locked.as_str()
        )),
        _ => Ok(()),
    }
}

/// Writes `base.lock` once (`create_new`: an existing lock is never followed or rewritten).
/// Returns whether this call wrote it. The same base again is `Ok(false)`; a different base is
/// the [`check_base_unchanged`] error.
pub fn record_base(dir: &Path, base: Base) -> Result<bool, String> {
    if let Some(locked) = locked_base(dir)? {
        if locked == base {
            return Ok(false);
        }
        return Err(format!(
            "{BASE_LOCK_FILE} already locks base \"{}\"; refusing to rewrite it to \"{}\"",
            locked.as_str(),
            base.as_str()
        ));
    }
    let path = dir.join(BASE_LOCK_FILE);
    let text = format!(
        "# written by uw build when the project was first built; the base cannot change afterwards\n\
         base = \"{}\"\n",
        base.as_str()
    );
    match fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
    {
        Ok(mut file) => {
            use std::io::Write;
            file.write_all(text.as_bytes())
                .and_then(|()| file.sync_all())
                .map_err(|e| format!("{}: {e}", path.display()))?;
            Ok(true)
        }
        // another build wrote it first: the same-base answer is still an honest Ok(false)
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => match locked_base(dir)? {
            Some(locked) if locked == base => Ok(false),
            other => Err(format!(
                "{} appeared while building and locks base {:?}; refusing to continue with \"{}\"",
                path.display(),
                other.map(|b| b.as_str()),
                base.as_str()
            )),
        },
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

/// One placeholder record of the empty base (SAL-C12 fills these from `kit-meta/hardwired.toml`
/// and the record schemas' `default`s): the whole record as Python source, at the position the
/// engine reads it by (the kit numbers records by list index).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeedRecord {
    /// Atlas table name (`troops`, `menus`, …).
    pub table: String,
    /// The record's kit id (`trp_player`, `menu_start_game_0`, …).
    pub id: String,
    /// List index the engine expects (hardwired position).
    pub position: usize,
    /// Python module and list variable of the table, as the atlas names them.
    pub module: String,
    pub var: String,
    /// The whole record as Python source (a list literal, the shapes `Action::NewRecord` carries).
    pub value: String,
}

/// One placeholder script of the empty base (SAL-C13: every `game_*` hook with an empty body),
/// already in patch operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeedScript {
    /// Bare script name (`game_start`, …).
    pub name: String,
    pub ops: Vec<Op>,
}

/// Everything the empty base starts from instead of Native's lists, in the order the neighbouring
/// lanes supply it (records are re-sorted by position here, scrambles included).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SeedPlan {
    pub records: Vec<SeedRecord>,
    pub scripts: Vec<SeedScript>,
}

impl SeedPlan {
    /// The plan without the seeds the modder defines under the same name: when the project writes
    /// its own `new troop.player { … }`, the placeholder for it is replaced, never added twice
    /// (the user's record then lands at the seed's append place).
    pub fn without(&self, replaced: &BTreeSet<(String, String)>) -> SeedPlan {
        SeedPlan {
            records: self
                .records
                .iter()
                .filter(|r| !replaced.contains(&(r.table.clone(), r.id.clone())))
                .cloned()
                .collect(),
            scripts: self
                .scripts
                .iter()
                .filter(|s| !replaced.contains(&("scripts".to_owned(), s.name.clone())))
                .cloned()
                .collect(),
        }
    }

    /// The seeds by the one module/var their table has in the atlas; a seed naming another
    /// module or an unknown table is an error naming the seed. (Positions are the caller's
    /// evidence — `hardwired_t122` checks them against the kit.)
    pub fn validate_against(&self, atlas: &Atlas) -> Result<(), String> {
        for record in &self.records {
            let Some(table) = atlas.tables.get(&record.table) else {
                return Err(format!(
                    "base empty seed {}.{}: the atlas has no table \"{}\"",
                    record.table, record.id, record.table
                ));
            };
            if table.module != record.module || table.var != record.var {
                return Err(format!(
                    "base empty seed {}.{}: module/var are {}/{} but the atlas says {}/{} for table {}",
                    record.table, record.id, record.module, record.var, table.module, table.var, record.table
                ));
            }
        }
        Ok(())
    }

    /// The seed patches, deterministic whatever order the plan was handed in: records sorted by
    /// (module, var, position), scripts in the supplied order (the hook lane's order is the
    /// script list's order). A duplicate position or id within a table, a duplicate script name
    /// or an empty id/value is an error: the empty base must never guess where a record goes.
    pub fn patches(&self) -> Result<Vec<Patch>, String> {
        let mut by_table: BTreeMap<&str, Vec<&SeedRecord>> = BTreeMap::new();
        for record in &self.records {
            if record.id.trim().is_empty() || record.value.trim().is_empty() {
                return Err(format!(
                    "base empty seed {}@{}: id and the whole record value are both required",
                    record.table, record.position
                ));
            }
            by_table.entry(&record.table).or_default().push(record);
        }
        let mut patches = Vec::new();
        for (table, mut records) in by_table {
            records.sort_by_key(|r| r.position);
            for (prev, next) in records.iter().zip(records.iter().skip(1)) {
                if prev.position == next.position {
                    return Err(format!(
                        "base empty seeds for {table}: {}.{} and {}.{} both claim position {}",
                        table, prev.id, table, next.id, next.position
                    ));
                }
            }
            let mut ids: BTreeSet<&str> = BTreeSet::new();
            for record in records {
                if !ids.insert(&record.id) {
                    return Err(format!(
                        "base empty seeds for {table}: id \"{}\" is seeded twice",
                        record.id
                    ));
                }
                patches.push(Patch {
                    module: record.module.clone(),
                    var: record.var.clone(),
                    entry: record.id.clone(),
                    path: Vec::new(),
                    action: Action::NewRecord {
                        value: record.value.clone(),
                    },
                    ops: Vec::new(),
                    origin: format!("base empty seed {table}.{}", record.id),
                });
            }
        }
        patches.sort_by(|a, b| (&a.module, &a.var).cmp(&(&b.module, &b.var)));
        // stable sort above keeps each table's position order (equal module/var groups stay sorted)
        let mut names: BTreeSet<&str> = BTreeSet::new();
        for script in &self.scripts {
            if script.name.trim().is_empty() {
                return Err("base empty seed script: an empty script name".to_owned());
            }
            if !names.insert(&script.name) {
                return Err(format!(
                    "base empty seed scripts: \"{}\" is seeded twice",
                    script.name
                ));
            }
            patches.push(Patch {
                module: "module_scripts".to_owned(),
                var: "scripts".to_owned(),
                entry: script.name.clone(),
                path: Vec::new(),
                action: Action::NewScript,
                ops: script.ops.clone(),
                origin: format!("base empty seed scripts.{}", script.name),
            });
        }
        Ok(patches)
    }

    /// The (module, var, entry) keys this plan seeds, for [`check_patches`].
    fn seeded_keys(&self) -> BTreeSet<(String, String, String)> {
        let mut keys: BTreeSet<(String, String, String)> = self
            .records
            .iter()
            .map(|r| (r.module.clone(), r.var.clone(), r.id.clone()))
            .collect();
        for script in &self.scripts {
            keys.insert((
                "module_scripts".to_owned(),
                "scripts".to_owned(),
                script.name.clone(),
            ));
        }
        keys
    }
}

/// Puts the seed patches in front of the build's own patches: appended records keep their numbers,
/// so the placeholders must land first, in position order, before any record the mod adds.
pub fn with_seeds(checked: &mut Checked, plan: &SeedPlan) -> Result<(), String> {
    let mut seeds = plan.patches()?;
    seeds.append(&mut checked.patches);
    checked.patches = seeds;
    Ok(())
}

/// The empty-base honesty check: a patch that edits an entry (append, replace, set text, …) is
/// only buildable when that entry was seeded (or created by an earlier patch of this same build).
/// In the native base the kit's own list answers; in the empty base nothing answers, so the first
/// such patch is an error naming the entry and its origin instead of a kit failure minutes later.
/// Creating patches (`NewRecord`/`NewScript`/`NewMenu`/…) always pass; dialog states are the
/// caller's (SAL-C13) — a `NewDialog` state check needs the seeded states, not the entries.
pub fn check_patches(checked: &Checked, plan: &SeedPlan) -> Result<(), String> {
    let mut known = plan.seeded_keys();
    for patch in &checked.patches {
        let creates = matches!(
            patch.action,
            Action::NewRecord { .. }
                | Action::ReplaceRecord { .. }
                | Action::NewScript
                | Action::NewMenu { .. }
                | Action::NewPresentation { .. }
                | Action::NewSimpleTrigger { .. }
        );
        // ReplaceRecord replaces in place: it needs the entry to exist (seeded), like the edits.
        let edits_existing = matches!(
            patch.action,
            Action::ReplaceBody
                | Action::Append
                | Action::Prepend
                | Action::ReplaceText(_)
                | Action::ReplaceRecord { .. }
                | Action::InsertOption { .. }
                | Action::ChangeOption { .. }
                | Action::RemoveOption(_)
                | Action::AppendTriggers { .. }
                | Action::LineOps { .. }
                | Action::LineText { .. }
                | Action::IndexOps { .. }
        );
        let key = (patch.module.clone(), patch.var.clone(), patch.entry.clone());
        if edits_existing && !known.contains(&key) {
            return Err(format!(
                "{}: base empty has no {}.{} to edit (nothing was seeded under that name); \
                 define it with `new …` yourself, or seed it as a placeholder",
                patch.origin, patch.var, patch.entry
            ));
        }
        if creates && !matches!(patch.action, Action::ReplaceRecord { .. }) {
            known.insert(key);
        }
    }
    Ok(())
}

/// `uw new --empty <dir>` (ROADMAP I2): a nothing-written project — `uw.toml` with
/// `base = "empty"`, a comment-only `main.uw` and an empty `features/`. An existing non-empty
/// folder (or a file) is refused untouched; a failure midway removes only what this call made.
/// Returns the one-line summary for printing.
pub fn skeleton(dir: &Path) -> Result<String, String> {
    let mut created_files: Vec<std::path::PathBuf> = Vec::new();
    let mut created_dirs: Vec<std::path::PathBuf> = Vec::new();
    let rollback = |files: &[std::path::PathBuf], dirs: &[std::path::PathBuf]| {
        for file in files.iter().rev() {
            let _ = fs::remove_file(file);
        }
        for d in dirs.iter().rev() {
            let _ = fs::remove_dir(d);
        }
    };
    let make = |path: &Path, dirs: &mut Vec<std::path::PathBuf>| -> Result<(), String> {
        if !path.exists() {
            fs::create_dir(path).map_err(|e| format!("{}: {e}", path.display()))?;
            dirs.push(path.to_path_buf());
        }
        Ok(())
    };
    let write_new = |path: &Path,
                     text: &str,
                     files: &mut Vec<std::path::PathBuf>,
                     dirs: &[std::path::PathBuf]| {
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
        {
            Ok(mut file) => {
                use std::io::Write;
                match file
                    .write_all(text.as_bytes())
                    .and_then(|()| file.sync_all())
                {
                    Ok(()) => files.push(path.to_path_buf()),
                    Err(e) => {
                        drop(file);
                        rollback(files, dirs);
                        return Err(format!("{}: {e}", path.display()));
                    }
                }
                Ok(())
            }
            Err(e) => {
                rollback(files, dirs);
                Err(format!("{}: {e} (nothing was changed)", path.display()))
            }
        }
    };

    if dir.is_file() {
        return Err(format!(
            "{} is a file; pick a folder name for the empty-base project",
            dir.display()
        ));
    }
    if dir.is_dir()
        && fs::read_dir(dir)
            .map(|mut entries| entries.next().is_some())
            .unwrap_or(false)
    {
        return Err(format!(
            "{} already has files in it; refusing to write an empty-base skeleton over them (nothing was changed)",
            dir.display()
        ));
    }
    if let Err(e) = make(dir, &mut created_dirs) {
        rollback(&created_files, &created_dirs);
        return Err(e);
    }
    let features = dir.join("features");
    if let Err(e) = make(&features, &mut created_dirs) {
        rollback(&created_files, &created_dirs);
        return Err(e);
    }
    write_new(
        &dir.join(UW_TOML_FILE),
        "# uw project settings: the base is data, not language (docs/meclis/v2/DIL_V1.md section 9)\n\
         base = \"empty\"\n\
         entry = \"main.uw\"\n",
        &mut created_files,
        &created_dirs,
    )?;
    let name = crate::core_build::mod_name(dir);
    write_new(
        &dir.join(DEFAULT_ENTRY),
        &format!(
            "// {name} - an empty-base project (`uw build`)\n\
             // Nothing is written yet: with base = \"empty\" the build starts from placeholder\n\
             // records instead of Native's tables. Define your world here, for example:\n\
             //   new faction.north {{ name = \"Kingdom of the North\" }}\n\
             //   new troop.river_guard {{ name = \"River Guard\"; level = 12 }}\n"
        ),
        &mut created_files,
        &created_dirs,
    )?;
    // the skeleton reads back as what it claims to be (a guard against a typo in the texts above)
    let read_back = settings_of(dir).map_err(|e| {
        rollback(&created_files, &created_dirs);
        e
    })?;
    if read_back.base != Base::Empty {
        rollback(&created_files, &created_dirs);
        return Err(format!(
            "{}: the skeleton just written does not read back as base = \"empty\"",
            dir.display()
        ));
    }
    Ok(format!(
        "created {} ({} base = \"empty\", {} nothing written yet, features/); next: uw build {}",
        dir.display(),
        UW_TOML_FILE,
        DEFAULT_ENTRY,
        dir.display()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use uw_check::Value;

    fn scratch(name: &str) -> std::path::PathBuf {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "uw-empty-base-{}-{name}-{}",
            std::process::id(),
            N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn an_absent_base_is_the_native_default_and_says_so() {
        let settings = parse_uw_toml("# nothing here\n", "uw.toml").unwrap();
        assert_eq!(settings.base, Base::Native);
        assert!(!settings.base_explicit);
        assert!(
            describe(&settings).contains("default"),
            "{}",
            describe(&settings)
        );
        let dir = scratch("absent");
        assert_eq!(settings_of(&dir).unwrap(), ProjectSettings::default());
        assert_eq!(base_of(&dir).unwrap(), Base::Native);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn base_empty_parses_quoted_commented_and_single_quoted() {
        let settings = parse_uw_toml(
            "base = \"empty\" # my world\nentry = \"main.uw\"\n",
            "uw.toml",
        )
        .unwrap();
        assert_eq!((settings.base, settings.base_explicit), (Base::Empty, true));
        assert!(
            describe(&settings).contains("uw.toml"),
            "{}",
            describe(&settings)
        );
        assert_eq!(
            parse_uw_toml("base='empty'\n", "uw.toml").unwrap().base,
            Base::Empty
        );
        assert_eq!(
            parse_uw_toml("base = \"native\" # patch\n", "uw.toml")
                .unwrap()
                .base,
            Base::Native
        );
        // a `#` inside the value is text, so the unknown-base error names the whole value
        let err = parse_uw_toml("base = \"em#pty\"\n", "uw.toml").unwrap_err();
        assert!(err.contains("\"em#pty\""), "{err}");
    }

    #[test]
    fn a_base_inside_a_section_is_not_the_project_base() {
        let text = "[languages.tr]\nbase = \"empty\"\n";
        assert_eq!(parse_uw_toml(text, "uw.toml").unwrap().base, Base::Native);
        let text = "base = \"native\"\n[languages.tr]\nbase = \"empty\"\n";
        assert_eq!(parse_uw_toml(text, "uw.toml").unwrap().base, Base::Native);
    }

    #[test]
    fn broken_uw_toml_is_an_error_never_a_guess() {
        // duplicate, unknown, native-export, unquoted, wrong entry, malformed line
        for (text, needle) in [
            ("base = \"empty\"\nbase = \"native\"\n", "written twice"),
            ("base = \"bare\"\n", "unknown base \"bare\""),
            ("base = \"native-export\"\n", "build-project"),
            ("base = empty\n", "must be a quoted string"),
            ("base = \"empty\"\nentry = \"start.uw\"\n", "not built yet"),
            ("base \"empty\"\n", "expected `key = \"value\"`"),
            (
                "entry = \"main.uw\"\nentry = \"main.uw\"\n",
                "written twice",
            ),
        ] {
            let err = parse_uw_toml(text, "uw.toml").unwrap_err();
            assert!(err.contains(needle), "{text:?} -> {err}");
        }
    }

    #[test]
    fn the_lock_is_write_once_and_a_base_change_is_refused() {
        let dir = scratch("lock");
        assert_eq!(locked_base(&dir).unwrap(), None);
        check_base_unchanged(&dir, Base::Empty).unwrap();
        assert!(record_base(&dir, Base::Empty).unwrap());
        assert!(
            !record_base(&dir, Base::Empty).unwrap(),
            "same base again writes nothing"
        );
        assert_eq!(locked_base(&dir).unwrap(), Some(Base::Empty));
        let err = check_base_unchanged(&dir, Base::Native).unwrap_err();
        assert!(
            err.contains("cannot change")
                && err.contains("\"empty\"")
                && err.contains("\"native\""),
            "{err}"
        );
        let err = record_base(&dir, Base::Native).unwrap_err();
        assert!(err.contains("refusing to rewrite"), "{err}");
        // the lock file itself was never rewritten by the refusals
        assert_eq!(locked_base(&dir).unwrap(), Some(Base::Empty));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_broken_lock_is_an_error() {
        let dir = scratch("brokenlock");
        fs::write(dir.join(BASE_LOCK_FILE), "base = \"sideways\"\n").unwrap();
        assert!(locked_base(&dir).unwrap_err().contains("unknown base"));
        let _ = fs::remove_dir_all(&dir);
    }

    fn seed(table: &str, id: &str, position: usize) -> SeedRecord {
        SeedRecord {
            table: table.to_owned(),
            id: id.to_owned(),
            position,
            module: format!("module_{table}"),
            var: table.to_owned(),
            value: format!("[\"{id}\"]"),
        }
    }

    #[test]
    fn seeds_are_ordered_by_position_whatever_order_they_arrive_in() {
        let plan = SeedPlan {
            records: vec![
                seed("troops", "trp_temp_troop", 3),
                seed("troops", "trp_player", 0),
                seed("troops", "trp_male", 1),
            ],
            scripts: vec![SeedScript {
                name: "game_start".into(),
                ops: vec![],
            }],
        };
        let patches = plan.patches().unwrap();
        // two builds of the shuffled plan are byte-identical patches, records first by position
        assert_eq!(patches, plan.patches().unwrap());
        let ids: Vec<&str> = patches.iter().map(|p| p.entry.as_str()).collect();
        assert_eq!(
            ids,
            ["trp_player", "trp_male", "trp_temp_troop", "game_start"]
        );
        assert!(matches!(patches[0].action, Action::NewRecord { .. }));
        assert!(matches!(patches[3].action, Action::NewScript));
    }

    #[test]
    fn a_seed_plan_with_a_clash_or_a_gap_in_honesty_is_refused() {
        let dup_pos = SeedPlan {
            records: vec![seed("troops", "a", 0), seed("troops", "b", 0)],
            scripts: vec![],
        };
        assert!(dup_pos
            .patches()
            .unwrap_err()
            .contains("both claim position 0"));
        let dup_id = SeedPlan {
            records: vec![seed("troops", "a", 0), seed("troops", "a", 1)],
            scripts: vec![],
        };
        assert!(dup_id.patches().unwrap_err().contains("seeded twice"));
        let mut empty_value = seed("troops", "a", 0);
        empty_value.value = "  ".into();
        let plan = SeedPlan {
            records: vec![empty_value],
            scripts: vec![],
        };
        assert!(plan.patches().unwrap_err().contains("whole record value"));
        let dup_script = SeedPlan {
            records: vec![],
            scripts: vec![
                SeedScript {
                    name: "game_start".into(),
                    ops: vec![],
                },
                SeedScript {
                    name: "game_start".into(),
                    ops: vec![],
                },
            ],
        };
        assert!(dup_script.patches().unwrap_err().contains("seeded twice"));
    }

    #[test]
    fn seeds_must_match_the_atlas_module_and_var() {
        let atlas = Atlas::from_str(
            r#"{"schema": 1, "ops": [], "hooks": [], "ranges": [], "constants": [],
                "tables": {"troops": {"module": "module_troops", "var": "troops",
                  "id_file": null, "id_prefix": "trp", "entries": []}}}"#,
        )
        .unwrap();
        let good = SeedPlan {
            records: vec![seed("troops", "trp_player", 0)],
            scripts: vec![],
        };
        good.validate_against(&atlas).unwrap();
        let mut wrong_var = seed("troops", "trp_player", 0);
        wrong_var.var = "soldiers".into();
        let plan = SeedPlan {
            records: vec![wrong_var],
            scripts: vec![],
        };
        let err = plan.validate_against(&atlas).unwrap_err();
        assert!(err.contains("module_troops/troops"), "{err}");
        let unknown = SeedPlan {
            records: vec![seed("dragons", "drg_x", 0)],
            scripts: vec![],
        };
        assert!(unknown
            .validate_against(&atlas)
            .unwrap_err()
            .contains("no table \"dragons\""));
    }

    #[test]
    fn a_user_record_replaces_its_placeholder_never_doubles_it() {
        let plan = SeedPlan {
            records: vec![
                seed("troops", "trp_player", 0),
                seed("troops", "trp_temp_troop", 3),
            ],
            scripts: vec![SeedScript {
                name: "game_start".into(),
                ops: vec![],
            }],
        };
        let replaced: BTreeSet<(String, String)> = [("troops".to_owned(), "trp_player".to_owned())]
            .into_iter()
            .collect();
        let kept = plan.without(&replaced);
        let ids: Vec<String> = kept
            .patches()
            .unwrap()
            .iter()
            .map(|p| p.entry.clone())
            .collect();
        assert_eq!(ids, ["trp_temp_troop", "game_start"]);
        assert_eq!(plan.records.len(), 2, "the original plan is untouched");
    }

    fn patch(module: &str, var: &str, entry: &str, action: Action, origin: &str) -> Patch {
        Patch {
            module: module.into(),
            var: var.into(),
            entry: entry.into(),
            path: vec![1],
            action,
            ops: vec![],
            origin: origin.into(),
        }
    }

    #[test]
    fn editing_an_unseeded_entry_in_the_empty_base_is_refused_by_name() {
        let plan = SeedPlan {
            records: vec![seed("menus", "menu_start_game_0", 0)],
            scripts: vec![SeedScript {
                name: "game_start".into(),
                ops: vec![],
            }],
        };
        let op = Op {
            name: "assign".into(),
            args: vec![Value::Int(1)],
            origin: "x.uw:1".into(),
        };
        let checked = Checked {
            name: "m".into(),
            empty_starts: Vec::new(),
            patches: vec![
                // seeded menu: append is fine
                patch(
                    "module_menus",
                    "menus",
                    "menu_start_game_0",
                    Action::Append,
                    "main.uw:2",
                ),
                // a script the mod creates itself: fine
                patch(
                    "module_scripts",
                    "scripts",
                    "uw_helper",
                    Action::NewScript,
                    "main.uw:3",
                ),
                // …and editing that new script afterwards is fine too (op unused, shape only)
                {
                    let mut p = patch(
                        "module_scripts",
                        "scripts",
                        "uw_helper",
                        Action::Append,
                        "main.uw:4",
                    );
                    p.ops = vec![op];
                    p
                },
            ],
        };
        check_patches(&checked, &plan).unwrap();

        let checked = Checked {
            name: "m".into(),
            empty_starts: Vec::new(),
            patches: vec![patch(
                "module_scripts",
                "scripts",
                "game_get_troop_wage",
                Action::Append,
                "features/x.uw:7",
            )],
        };
        let err = check_patches(&checked, &plan).unwrap_err();
        assert!(
            err.contains("features/x.uw:7")
                && err.contains("game_get_troop_wage")
                && err.contains("no scripts.game_get_troop_wage"),
            "{err}"
        );
    }

    #[test]
    fn seeds_go_in_front_of_the_builds_own_patches() {
        let plan = SeedPlan {
            records: vec![seed("troops", "trp_player", 0)],
            scripts: vec![],
        };
        let mut checked = Checked {
            name: "m".into(),
            empty_starts: Vec::new(),
            patches: vec![patch(
                "module_scripts",
                "scripts",
                "uw_x",
                Action::NewScript,
                "main.uw:1",
            )],
        };
        with_seeds(&mut checked, &plan).unwrap();
        assert_eq!(checked.patches[0].entry, "trp_player");
        assert_eq!(checked.patches[1].entry, "uw_x");
        // and the combined list passes the empty-base check
        check_patches(&checked, &plan).unwrap();
    }

    #[test]
    fn the_skeleton_is_a_nothing_written_empty_project() {
        let parent = scratch("skeleton");
        let dir = parent.join("new_world");
        let summary = skeleton(&dir).unwrap();
        assert!(summary.contains("base = \"empty\""), "{summary}");
        assert_eq!(settings_of(&dir).unwrap().base, Base::Empty);
        assert!(dir.join("features").is_dir());
        let main_uw = fs::read_to_string(dir.join("main.uw")).unwrap();
        assert!(
            main_uw
                .lines()
                .filter(|l| !l.trim().is_empty())
                .all(|l| l.trim_start().starts_with("//")),
            "nothing written yet means comments only:\n{main_uw}"
        );
        let _ = fs::remove_dir_all(&parent);
    }

    #[test]
    fn the_skeleton_refuses_a_non_empty_target_and_a_file_untouched() {
        let dir = scratch("occupied");
        fs::write(dir.join("keep.uw"), "var a = 1\n").unwrap();
        assert!(skeleton(&dir).unwrap_err().contains("already has files"));
        assert_eq!(
            fs::read_to_string(dir.join("keep.uw")).unwrap(),
            "var a = 1\n"
        );
        assert!(
            !dir.join(UW_TOML_FILE).exists(),
            "nothing was written over the modder's folder"
        );

        let file = dir.join("keep.uw");
        assert!(skeleton(&file).unwrap_err().contains("is a file"));
        assert_eq!(fs::read_to_string(&file).unwrap(), "var a = 1\n");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_empty_existing_folder_is_filled_not_refused() {
        let dir = scratch("already_there");
        skeleton(&dir).unwrap();
        assert_eq!(base_of(&dir).unwrap(), Base::Empty);
        let _ = fs::remove_dir_all(&dir);
    }
}
