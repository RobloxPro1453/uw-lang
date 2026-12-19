//! `uw fix imports [folder] [--write] [--remove-unused] [--json]` (ROADMAP C1.1): by default, the `import`
//! lines the entry file (`uw.toml`'s `entry`, else `main.uw`) lacks for every project file that no import
//! chain reaches. Without `--write` it only prints them; with `--write` it adds them to the entry file
//! after its own imports (nothing else in the file changes). With `--remove-unused`, it lists (or, with
//! `--write`, removes) the `import` lines outside the entry file whose bound name is never used, by the
//! compiler's own `never used` rule. `--json` prints the suggestions or removals as a JSON array of
//! `{file, line, text, action}`.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::core_build::{imported_files, read_project, resolve_import};

/// One `import` line outside the entry file whose bound name the compiler reports as never used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnusedImport {
    pub file: String,
    pub line: u32,
    pub text: String,
}

pub fn cmd(args: &[String]) -> ExitCode {
    match run(args) {
        Ok(out) => {
            print!("{out}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[String]) -> Result<String, String> {
    let mut what = None;
    let mut folder: Option<PathBuf> = None;
    let mut write = false;
    let mut remove_unused = false;
    let mut json = false;
    for arg in args {
        match arg.as_str() {
            "--write" => write = true,
            "--remove-unused" => remove_unused = true,
            "--json" => json = true,
            other if other.starts_with('-') => return Err(format!("unknown option {other}")),
            other if what.is_none() => what = Some(other.to_owned()),
            other if folder.is_none() => folder = Some(PathBuf::from(other)),
            other => return Err(format!("unexpected argument {other}")),
        }
    }
    match what.as_deref() {
        Some("imports") => {}
        _ => return Err("usage: uw fix imports [folder] [--write] [--remove-unused] [--json]".to_owned()),
    }
    let dir = folder.unwrap_or_else(|| PathBuf::from("."));
    if remove_unused {
        return remove_unused_mode(&dir, write, json);
    }
    let entry = uw_core::project::entry_file_checked(&dir)?;
    let lines = missing_imports(&dir)?;
    if json {
        let insert_line = main_insert_line(&dir, &entry)?;
        let items: Vec<serde_json::Value> = lines
            .iter()
            .map(|line| json_item(&entry, insert_line, line, "add"))
            .collect();
        if write && !lines.is_empty() {
            add_to_main(&dir, &entry, &lines)?;
        }
        return json_array(&items);
    }
    if lines.is_empty() {
        return Ok(format!("{entry} already reaches every project file\n"));
    }
    let mut out = String::new();
    if write {
        add_to_main(&dir, &entry, &lines)?;
        out.push_str(&format!("added {} import line(s) to {entry}:\n", lines.len()));
    } else {
        out.push_str(&format!(
            "{entry} does not reach these files; add the lines (or run with --write):\n"
        ));
    }
    for line in &lines {
        out.push_str(line);
        out.push('\n');
    }
    Ok(out)
}

fn remove_unused_mode(dir: &Path, write: bool, json: bool) -> Result<String, String> {
    let entry = uw_core::project::entry_file_checked(dir)?;
    let unused = unused_imports(dir)?;
    if json {
        let items: Vec<serde_json::Value> = unused
            .iter()
            .map(|item| json_item(&item.file, item.line, &item.text, "remove"))
            .collect();
        if write && !unused.is_empty() {
            remove_unused_lines(dir, &unused)?;
        }
        return json_array(&items);
    }
    if unused.is_empty() {
        return Ok(format!("no unused imports outside {entry}\n"));
    }
    let mut out = String::new();
    if write {
        let removed = remove_unused_lines(dir, &unused)?;
        out.push_str(&format!("removed {removed} unused import line(s):\n"));
    } else {
        out.push_str("these imports are never used; remove them (or run with --write):\n");
    }
    for item in &unused {
        out.push_str(&format!("{}:{}: {}\n", item.file, item.line, item.text));
    }
    Ok(out)
}

fn json_item(file: &str, line: u32, text: &str, action: &str) -> serde_json::Value {
    serde_json::json!({"file": file, "line": line, "text": text, "action": action})
}

fn json_array(items: &[serde_json::Value]) -> Result<String, String> {
    serde_json::to_string_pretty(&items).map(|text| format!("{text}\n")).map_err(|e| e.to_string())
}

/// The 1-based line where [`add_to_main`] would insert new imports (right after the entry file's last
/// import, or line 1 when it has none).
fn main_insert_line(dir: &Path, entry: &str) -> Result<u32, String> {
    let path = dir.join(entry);
    let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let after = text
        .split_inclusive('\n')
        .collect::<Vec<_>>()
        .into_iter()
        .rposition(|line| line.trim_start().starts_with("import "))
        .map_or(0, |i| i + 1);
    Ok(after as u32 + 1)
}

/// Every `import` outside the entry file whose bound name is never used, using the compiler's own
/// [`imported_files`] `never used` warnings (the same rule `uw build`/`uw check` report), sorted by file
/// and line. The entry file is never included: its imports enable the imported files' listeners.
pub fn unused_imports(dir: &Path) -> Result<Vec<UnusedImport>, String> {
    let files = read_project(dir)?;
    let entry = files
        .first()
        .map(|(_, shown, _)| shown.clone())
        .unwrap_or_else(|| uw_core::project::entry_file(dir));
    let shown = |feature: &str| -> String {
        files
            .iter()
            .find(|(f, _, _)| f == feature)
            .map_or_else(|| feature.to_owned(), |(_, path, _)| path.clone())
    };
    let mut parsed = Vec::new();
    for (feature, path, text) in &files {
        match uw_core::parse(feature, path, text) {
            Ok(file) => parsed.push(file),
            Err(errors) => {
                let first = errors.first().map(|e| format!("{path}:{}: {}", e.line, e.message)).unwrap_or_default();
                return Err(format!("fix the parse errors first: {first}"));
            }
        }
    }
    let (_, warnings) = imported_files(parsed, &shown).map_err(|errors| errors.join("\n"))?;
    let mut unused = Vec::new();
    for warning in warnings {
        if warning.file == entry || !warning.message.contains("is never used in this file") {
            continue;
        }
        let Some((_, _, text)) = files.iter().find(|(_, path, _)| path == &warning.file) else {
            continue;
        };
        let line_text = text.lines().nth((warning.line as usize).saturating_sub(1)).unwrap_or("");
        unused.push(UnusedImport {
            file: warning.file,
            line: warning.line,
            text: line_text.trim().to_owned(),
        });
    }
    unused.sort_by(|a, b| a.file.cmp(&b.file).then(a.line.cmp(&b.line)));
    Ok(unused)
}

/// Removes the given lines from their files (never the entry file), each file written beside itself first
/// and moved over the original, so a failed write never leaves a file half written. Returns the line count removed.
fn remove_unused_lines(dir: &Path, unused: &[UnusedImport]) -> Result<usize, String> {
    let entry = uw_core::project::entry_file(dir);
    let mut by_file: BTreeMap<&str, BTreeSet<u32>> = BTreeMap::new();
    for item in unused {
        if item.file == entry {
            continue;
        }
        by_file.entry(item.file.as_str()).or_default().insert(item.line);
    }
    let mut removed = 0;
    for (shown, lines) in &by_file {
        let path = dir.join(shown);
        let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let kept: String = text
            .split_inclusive('\n')
            .enumerate()
            .filter(|(i, _)| !lines.contains(&((*i + 1) as u32)))
            .map(|(_, line)| line)
            .collect();
        if kept == text {
            continue;
        }
        removed += lines.len();
        let mut temp = path.clone();
        temp.set_extension("uw-fix-tmp");
        fs::write(&temp, kept).map_err(|e| {
            let _ = fs::remove_file(&temp);
            format!("{}: {e}", temp.display())
        })?;
        fs::rename(&temp, &path).map_err(|e| {
            let _ = fs::remove_file(&temp);
            format!("{}: {e} ({shown} is unchanged)", path.display())
        })?;
    }
    Ok(removed)
}

/// `import a.b` for every project file (`a/b.uw` from the root) that the entry file's import chain does
/// not reach, sorted by path. A duplicate bound name gets `as <feature>`.
/// `lib/` files are libraries: they are built when imported and never added here.
pub fn missing_imports(dir: &Path) -> Result<Vec<String>, String> {
    let files = read_project(dir)?;
    let entry = files
        .first()
        .map(|(_, shown, _)| shown.clone())
        .unwrap_or_else(|| uw_core::project::entry_file(dir));
    let exists = |path: &str| files.iter().any(|(_, shown, _)| shown == path);
    let mut imports: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut taken_bounds: BTreeSet<String> = BTreeSet::new();
    for (feature, shown, text) in &files {
        let parsed = uw_core::parse(feature, shown, text).map_err(|errors| {
            let first = errors.first().map(|e| format!("{shown}:{}: {}", e.line, e.message)).unwrap_or_default();
            format!("fix the parse errors first: {first}")
        })?;
        if shown == &entry {
            // names the entry file already binds: a new `import a.b` must not bind one of them again
            taken_bounds.extend(parsed.imports.iter().filter_map(|import| import.bound_name().map(str::to_owned)));
        }
        let targets = parsed
            .imports
            .iter()
            .filter_map(|import| {
                let parts: Vec<&str> = import.path.parts.iter().map(|p| p.text.as_str()).collect();
                resolve_import(&parts, &exists).ok()
            })
            .collect();
        imports.insert(shown.clone(), targets);
    }
    let mut reached = BTreeSet::new();
    let mut queue = vec![entry];
    while let Some(file) = queue.pop() {
        if reached.insert(file.clone()) {
            queue.extend(imports.get(&file).cloned().unwrap_or_default());
        }
    }
    let mut lines = Vec::new();
    for (feature, shown, _) in &files {
        // any folder is fine (folders are free); `lib/` stays a library, imported where it is used
        if shown.starts_with("lib/") || reached.contains(shown) {
            continue;
        }
        let inner = shown.strip_prefix("features/").unwrap_or(shown);
        let dotted = inner.strip_suffix(".uw").unwrap_or(inner).replace('/', ".");
        let bound = inner.rsplit('/').next().unwrap_or(inner).strip_suffix(".uw").unwrap_or(inner).to_owned();
        if taken_bounds.insert(bound) {
            lines.push(format!("import {dotted}"));
        } else {
            // two same-stem files would bind the same name; `as <feature>` keeps them apart
            let mut alias = feature.clone();
            let mut n = 2;
            while !taken_bounds.insert(alias.clone()) {
                alias = format!("{feature}_{n}");
                n += 1;
            }
            lines.push(format!("import {dotted} as {alias}"));
        }
    }
    Ok(lines)
}

/// Puts `lines` into the entry file right after its last `import` line (at the top when it has none),
/// keeping the file's own line ending.
fn add_to_main(dir: &Path, entry: &str, lines: &[String]) -> Result<(), String> {
    let path = dir.join(entry);
    let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut out: Vec<String> = text.split_inclusive('\n').map(str::to_owned).collect();
    let after = out.iter().rposition(|line| line.trim_start().starts_with("import ")).map_or(0, |i| i + 1);
    if after > 0 && !out[after - 1].ends_with('\n') {
        out[after - 1].push_str(newline);
    }
    let added: Vec<String> = lines.iter().map(|line| format!("{line}{newline}")).collect();
    out.splice(after..after, added);
    // written beside it first and moved over it, so a failed write never leaves the entry file half written
    let temp = dir.join(format!("{entry}.uw-fix-tmp"));
    fs::write(&temp, out.concat()).map_err(|e| {
        let _ = fs::remove_file(&temp);
        format!("{}: {e}", temp.display())
    })?;
    fs::rename(&temp, &path).map_err(|e| {
        let _ = fs::remove_file(&temp);
        format!("{}: {e} ({entry} is unchanged)", path.display())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core_build::lower_project;
    use uw_atlas::Atlas;
    use uw_core::slots::SlotLock;

    fn kit_atlas() -> &'static Atlas {
        static KIT: std::sync::OnceLock<Atlas> = std::sync::OnceLock::new();
        KIT.get_or_init(|| {
            Atlas::from_path(concat!(env!("CARGO_MANIFEST_DIR"), "/../uw_core/tests/fixtures/atlas_kit.json")).unwrap()
        })
    }

    /// Applies the suggested lines with the same writer `--write` uses, checks that nothing is left
    /// unreached and that the project lowers without errors.
    fn apply_and_lower(dir: &Path, lines: &[String]) {
        add_to_main(dir, &uw_core::project::entry_file(dir), lines).unwrap();
        assert!(missing_imports(dir).unwrap().is_empty(), "the applied lines reach every project file");
        lower_project(dir, kit_atlas(), &SlotLock::new(), false).unwrap_or_else(|problems| {
            panic!("project lowered with problems after applying {lines:?}: {problems:?}")
        });
    }

    fn project(files: &[(&str, &str)]) -> PathBuf {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "uw_fix_{}_{}",
            std::process::id(),
            N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&dir);
        for (name, text) in files {
            let path = dir.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        dir
    }

    #[test]
    fn lists_unreached_features_and_never_lib_files() {
        let dir = project(&[
            ("main.uw", "import a\nvar x = 0\n"),
            ("features/a.uw", "import sub.b\n"),
            ("features/sub/b.uw", ""),
            ("features/c.uw", ""),
            ("features/sub/d.uw", ""),
            ("lib/l.uw", ""),
        ]);
        assert_eq!(missing_imports(&dir).unwrap(), ["import c", "import sub.d"]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn write_puts_the_lines_after_mains_imports_and_keeps_the_rest() {
        let dir = project(&[
            ("main.uw", "import a\r\nvar x = 0\r\n"),
            ("features/a.uw", ""),
            ("features/c.uw", ""),
        ]);
        run(&["imports".into(), dir.display().to_string(), "--write".into()]).unwrap();
        assert_eq!(fs::read_to_string(dir.join("main.uw")).unwrap(), "import a\r\nimport c\r\nvar x = 0\r\n");
        assert!(missing_imports(&dir).unwrap().is_empty(), "a second run has nothing to add");
        let _ = fs::remove_dir_all(&dir);
        // no import yet: the lines go on top
        let dir = project(&[("main.uw", "var x = 0\n"), ("features/c.uw", "")]);
        run(&["imports".into(), dir.display().to_string(), "--write".into()]).unwrap();
        assert_eq!(fs::read_to_string(dir.join("main.uw")).unwrap(), "import c\nvar x = 0\n");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_features_folder_inside_features_keeps_its_name() {
        let dir = project(&[("main.uw", ""), ("features/features/c.uw", "")]);
        assert_eq!(missing_imports(&dir).unwrap(), ["import features.c"]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn free_folders_and_root_keep_their_import_paths() {
        let dir = project(&[
            ("main.uw", "import mevcut\nvar x = 0\n"),
            ("features/mevcut.uw", "var mevcut = 0\n"),
            ("ozellikler/ic/x.uw", "var ic_x = 0\n"),
            ("y.uw", "var y = 0\n"),
            ("features/a/z.uw", "var z = 0\n"),
            ("lib/l.uw", "var l = 0\n"),
        ]);
        let lines = missing_imports(&dir).unwrap();
        assert_eq!(lines, ["import a.z", "import ozellikler.ic.x", "import y"]);
        assert!(!lines.iter().any(|line| line.contains("lib")), "a lib/ file is never suggested: {lines:?}");
        apply_and_lower(&dir, &lines);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn duplicate_bound_names_get_an_as_alias() {
        let dir = project(&[
            ("main.uw", ""),
            ("ozellikler/stamina.uw", "const MAX = 5\n"),
            ("deneme/stamina.uw", "const MAX = 9\n"),
        ]);
        let lines = missing_imports(&dir).unwrap();
        assert_eq!(
            lines,
            ["import deneme.stamina", "import ozellikler.stamina as ozellikler_stamina"]
        );
        apply_and_lower(&dir, &lines);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_extra_positional_argument_is_an_error_not_a_new_folder() {
        let dir = project(&[("main.uw", ""), ("features/c.uw", "")]);
        // A third word used to silently replace the folder; an unknown dash word used to
        // become the folder. Both are usage errors now.
        assert!(run(&["imports".into(), dir.display().to_string(), "extra".into()]).is_err());
        assert!(run(&["imports".into(), "-bogus".into()]).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn without_write_nothing_changes() {
        let dir = project(&[("main.uw", "var x = 0\n"), ("features/c.uw", "")]);
        let out = run(&["imports".into(), dir.display().to_string()]).unwrap();
        assert!(out.contains("import c"), "{out}");
        assert_eq!(fs::read_to_string(dir.join("main.uw")).unwrap(), "var x = 0\n");
        let _ = fs::remove_dir_all(&dir);
    }

    fn unused_fixture() -> PathBuf {
        project(&[
            ("main.uw", "import used\nimport unused_holder\nimport alias_unused\nimport lib.helpers as m\n"),
            ("features/used.uw", "import lib.helpers\nvar used_value = helpers.ONE\n"),
            ("features/unused_holder.uw", "import lib.helpers\r\nvar holder_value = 1\r\n"),
            ("features/alias_unused.uw", "import lib.helpers as h\n// h.ONE in a comment\nvar alias_value = 2\n"),
            ("lib/helpers.uw", "const ONE = 1\n"),
        ])
    }

    #[test]
    fn lists_unused_imports_outside_main_only() {
        let dir = unused_fixture();
        assert_eq!(
            unused_imports(&dir).unwrap(),
            [
                UnusedImport {
                    file: "features/alias_unused.uw".into(),
                    line: 1,
                    text: "import lib.helpers as h".into(),
                },
                UnusedImport {
                    file: "features/unused_holder.uw".into(),
                    line: 1,
                    text: "import lib.helpers".into(),
                },
            ]
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn removes_unused_imports_with_write_lowers_and_is_idempotent() {
        let dir = unused_fixture();
        let main_before = fs::read_to_string(dir.join("main.uw")).unwrap();
        let used_before = fs::read_to_string(dir.join("features/used.uw")).unwrap();
        let alias_before = fs::read_to_string(dir.join("features/alias_unused.uw")).unwrap();

        // Without --write nothing is removed.
        let preview = run(&["imports".into(), dir.display().to_string(), "--remove-unused".into()]).unwrap();
        assert!(preview.contains("features/alias_unused.uw:1: import lib.helpers as h"), "{preview}");
        assert!(preview.contains("features/unused_holder.uw:1: import lib.helpers"), "{preview}");
        assert_eq!(fs::read_to_string(dir.join("features/alias_unused.uw")).unwrap(), alias_before);

        let out = run(&[
            "imports".into(),
            dir.display().to_string(),
            "--remove-unused".into(),
            "--write".into(),
        ])
        .unwrap();
        assert!(out.contains("removed 2 unused import line(s)"), "{out}");
        // main.uw and the used import stay byte-for-byte; removed files keep their other lines and line endings.
        assert_eq!(fs::read_to_string(dir.join("main.uw")).unwrap(), main_before);
        assert_eq!(fs::read_to_string(dir.join("features/used.uw")).unwrap(), used_before);
        assert_eq!(
            fs::read_to_string(dir.join("features/alias_unused.uw")).unwrap(),
            "// h.ONE in a comment\nvar alias_value = 2\n"
        );
        assert_eq!(
            fs::read_to_string(dir.join("features/unused_holder.uw")).unwrap(),
            "var holder_value = 1\r\n"
        );
        assert!(unused_imports(&dir).unwrap().is_empty());

        lower_project(&dir, kit_atlas(), &SlotLock::new(), false).unwrap_or_else(|problems| {
            panic!("project lowered with problems after removing unused imports: {problems:?}")
        });

        // A second --write finds nothing and changes no byte.
        let after_first: Vec<String> = [
            "main.uw",
            "features/used.uw",
            "features/unused_holder.uw",
            "features/alias_unused.uw",
            "lib/helpers.uw",
        ]
        .iter()
        .map(|name| fs::read_to_string(dir.join(name)).unwrap())
        .collect();
        let again = run(&[
            "imports".into(),
            dir.display().to_string(),
            "--remove-unused".into(),
            "--write".into(),
        ])
        .unwrap();
        assert!(again.contains("no unused imports"), "{again}");
        let after_second: Vec<String> = [
            "main.uw",
            "features/used.uw",
            "features/unused_holder.uw",
            "features/alias_unused.uw",
            "lib/helpers.uw",
        ]
        .iter()
        .map(|name| fs::read_to_string(dir.join(name)).unwrap())
        .collect();
        assert_eq!(after_first, after_second, "a second --write changes nothing");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn json_lists_add_suggestions_and_remove_suggestions() {
        // Missing imports: suggestions go to main.uw, and --write is idempotent.
        let dir = project(&[
            ("main.uw", "import a\nvar x = 0\n"),
            ("features/a.uw", ""),
            ("features/c.uw", ""),
        ]);
        let out = run(&["imports".into(), dir.display().to_string(), "--json".into()]).unwrap();
        let items: Vec<serde_json::Value> = serde_json::from_str(&out).unwrap();
        assert_eq!(
            items,
            vec![serde_json::json!({"file": "main.uw", "line": 2, "text": "import c", "action": "add"})]
        );
        assert_eq!(fs::read_to_string(dir.join("main.uw")).unwrap(), "import a\nvar x = 0\n");
        let out = run(&[
            "imports".into(),
            dir.display().to_string(),
            "--write".into(),
            "--json".into(),
        ])
        .unwrap();
        let items: Vec<serde_json::Value> = serde_json::from_str(&out).unwrap();
        assert_eq!(items.len(), 1, "{out}");
        assert_eq!(items[0]["action"], "add");
        let after_add = fs::read_to_string(dir.join("main.uw")).unwrap();
        assert_eq!(after_add, "import a\nimport c\nvar x = 0\n");
        let out = run(&[
            "imports".into(),
            dir.display().to_string(),
            "--write".into(),
            "--json".into(),
        ])
        .unwrap();
        assert!(serde_json::from_str::<Vec<serde_json::Value>>(&out).unwrap().is_empty(), "{out}");
        assert_eq!(fs::read_to_string(dir.join("main.uw")).unwrap(), after_add);
        let _ = fs::remove_dir_all(&dir);

        // Unused imports: JSON lists them with action "remove"; --write removes them once.
        let dir = project(&[
            ("main.uw", "import holder\nvar x = 0\n"),
            ("features/holder.uw", "import lib.helpers\nvar holder_value = 1\n"),
            ("lib/helpers.uw", "const ONE = 1\n"),
        ]);
        let out = run(&[
            "imports".into(),
            dir.display().to_string(),
            "--remove-unused".into(),
            "--json".into(),
        ])
        .unwrap();
        let items: Vec<serde_json::Value> = serde_json::from_str(&out).unwrap();
        assert_eq!(
            items,
            vec![serde_json::json!({
                "file": "features/holder.uw",
                "line": 1,
                "text": "import lib.helpers",
                "action": "remove"
            })]
        );
        assert_eq!(
            fs::read_to_string(dir.join("features/holder.uw")).unwrap(),
            "import lib.helpers\nvar holder_value = 1\n"
        );
        let out = run(&[
            "imports".into(),
            dir.display().to_string(),
            "--remove-unused".into(),
            "--write".into(),
            "--json".into(),
        ])
        .unwrap();
        let items: Vec<serde_json::Value> = serde_json::from_str(&out).unwrap();
        assert_eq!(items.len(), 1, "{out}");
        assert_eq!(items[0]["action"], "remove");
        let after_remove = fs::read_to_string(dir.join("features/holder.uw")).unwrap();
        assert_eq!(after_remove, "var holder_value = 1\n");
        let out = run(&[
            "imports".into(),
            dir.display().to_string(),
            "--remove-unused".into(),
            "--write".into(),
            "--json".into(),
        ])
        .unwrap();
        assert!(serde_json::from_str::<Vec<serde_json::Value>>(&out).unwrap().is_empty(), "{out}");
        assert_eq!(fs::read_to_string(dir.join("features/holder.uw")).unwrap(), after_remove);
        let _ = fs::remove_dir_all(&dir);
    }
}
