//! `uw fix imports [folder] [--write]` (ROADMAP C1.1): the `import` lines `main.uw` lacks for every file under
//! `features/` that no import chain reaches. Without `--write` it only prints them; with `--write` it adds them to
//! `main.uw` after its own imports (nothing else in the file changes).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::core_build::{read_project, resolve_import};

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
    for arg in args {
        match arg.as_str() {
            "--write" => write = true,
            other if other.starts_with('-') => return Err(format!("unknown option {other}")),
            other if what.is_none() => what = Some(other.to_owned()),
            other if folder.is_none() => folder = Some(PathBuf::from(other)),
            other => return Err(format!("unexpected argument {other}")),
        }
    }
    match what.as_deref() {
        Some("imports") => {}
        _ => return Err("usage: uw fix imports [folder] [--write]".to_owned()),
    }
    let dir = folder.unwrap_or_else(|| PathBuf::from("."));
    let lines = missing_imports(&dir)?;
    if lines.is_empty() {
        return Ok("main.uw already reaches every file under features/\n".to_owned());
    }
    let mut out = String::new();
    if write {
        add_to_main(&dir, &lines)?;
        out.push_str(&format!("added {} import line(s) to main.uw:\n", lines.len()));
    } else {
        out.push_str("main.uw does not reach these files; add the lines (or run with --write):\n");
    }
    for line in &lines {
        out.push_str(line);
        out.push('\n');
    }
    Ok(out)
}

/// `import a.b` for every project file (`a/b.uw` from the root) that `main.uw`'s import chain does not
/// reach, sorted by path. A duplicate bound name gets `as <feature>`.
/// `lib/` files are libraries: they are built when imported and never added here.
pub fn missing_imports(dir: &Path) -> Result<Vec<String>, String> {
    let files = read_project(dir)?;
    let exists = |path: &str| files.iter().any(|(_, shown, _)| shown == path);
    let mut imports: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut taken_bounds: BTreeSet<String> = BTreeSet::new();
    for (feature, shown, text) in &files {
        let parsed = uw_core::parse(feature, shown, text).map_err(|errors| {
            let first = errors.first().map(|e| format!("{shown}:{}: {}", e.line, e.message)).unwrap_or_default();
            format!("fix the parse errors first: {first}")
        })?;
        if shown == "main.uw" {
            // names main.uw already binds: a new `import a.b` must not bind one of them again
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
    let mut queue = vec!["main.uw".to_owned()];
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

/// Puts `lines` into `main.uw` right after its last `import` line (at the top when it has none), keeping the
/// file's own line ending.
fn add_to_main(dir: &Path, lines: &[String]) -> Result<(), String> {
    let path = dir.join("main.uw");
    let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut out: Vec<String> = text.split_inclusive('\n').map(str::to_owned).collect();
    let after = out.iter().rposition(|line| line.trim_start().starts_with("import ")).map_or(0, |i| i + 1);
    if after > 0 && !out[after - 1].ends_with('\n') {
        out[after - 1].push_str(newline);
    }
    let added: Vec<String> = lines.iter().map(|line| format!("{line}{newline}")).collect();
    out.splice(after..after, added);
    // written beside it first and moved over it, so a failed write never leaves main.uw half written
    let temp = dir.join("main.uw.uw-fix-tmp");
    fs::write(&temp, out.concat()).map_err(|e| {
        let _ = fs::remove_file(&temp);
        format!("{}: {e}", temp.display())
    })?;
    fs::rename(&temp, &path).map_err(|e| {
        let _ = fs::remove_file(&temp);
        format!("{}: {e} (main.uw is unchanged)", path.display())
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
        add_to_main(dir, lines).unwrap();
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
}
