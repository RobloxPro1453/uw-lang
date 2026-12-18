//! Shared project `.uw` scan for Studio.
//!
//! Mirrors the compiler's `collect_project_uw` / `read_project` rules
//! (`crates/uw_cli/src/core_build.rs`): every `.uw` file of the project at
//! the root or under any folders, skipping hidden folders (`.uw-studio`,
//! `.git`), build output (`target`, `node_modules`), the root `std/` folder
//! and any folder with its own `main.uw` (a separate project nested inside
//! this one). Both the slots.lock planner (`commands.rs`) and the Table
//! Editor/sim reader (`table_records.rs`) use this single scan so they can
//! never disagree about which files belong to the project.

use std::path::{Path, PathBuf};

/// Every project `.uw` file under `dir` except the root `main.uw`, as
/// `(shown, absolute path)` pairs. Read errors are ignored (best-effort
/// listing for the editor, same as the two scans this replaced).
fn collect_project_uw(dir: &Path, shown: &str, out: &mut Vec<(String, PathBuf)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let rel = if shown.is_empty() {
            name.clone()
        } else {
            format!("{shown}/{name}")
        };
        if path.is_dir() {
            let skipped = name.starts_with('.')
                || matches!(name.as_str(), "target" | "node_modules")
                || (shown.is_empty() && name == "std")
                || path.join("main.uw").is_file();
            if !skipped {
                collect_project_uw(&path, &rel, out);
            }
        } else if path.extension().and_then(|e| e.to_str()) == Some("uw") && rel != "main.uw" {
            out.push((rel, path));
        }
    }
}

/// Every project `.uw` file of the project at `root` except the root
/// `main.uw`, shown relative to `root` with `/` and sorted by shown path.
pub(crate) fn project_uw_files(root: &Path) -> Vec<(String, PathBuf)> {
    let mut found = Vec::new();
    collect_project_uw(root, "", &mut found);
    found.sort();
    found
}

/// Every project `.uw` path relative to `root` with `/`, including
/// `main.uw`, sorted — the same set the compiler's `read_project` sees.
pub(crate) fn project_uw_paths(root: &Path) -> Vec<String> {
    let mut out = vec!["main.uw".to_string()];
    out.extend(project_uw_files(root).into_iter().map(|(shown, _)| shown));
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::{project_uw_files, project_uw_paths};
    use std::path::PathBuf;

    fn temp_root(tag: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "uw-project-scan-test-{}-{tag}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    fn touch(root: &std::path::Path, rel: &str) {
        let path = root.join(rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(path, "").unwrap();
    }

    #[test]
    fn scan_applies_compiler_skip_rules_and_returns_sorted_paths() {
        let root = temp_root("rules");
        for rel in [
            "main.uw",
            "root_file.uw",
            "features/b.uw",
            "a/b/deep.uw",
            "lib/sight.uw",
            // skipped: hidden folders, build output, root std/, nested project
            ".hidden/secret.uw",
            ".git/hooks.uw",
            "target/gen.uw",
            "node_modules/pkg/mod.uw",
            "std/own.uw",
            "nested/main.uw",
            "nested/inner.uw",
            // non-.uw files are ignored
            "features/notes.txt",
            "a/data.json",
        ] {
            touch(&root, rel);
        }
        let mut expected = vec![
            "main.uw".to_owned(),
            "root_file.uw".to_owned(),
            "features/b.uw".to_owned(),
            "a/b/deep.uw".to_owned(),
            "lib/sight.uw".to_owned(),
        ];
        expected.sort();
        assert_eq!(project_uw_paths(&root), expected);
        let files = project_uw_files(&root);
        let mut shown: Vec<String> = files.iter().map(|(shown, _)| shown.clone()).collect();
        shown.sort();
        let mut expected_files = expected.clone();
        expected_files.retain(|p| p != "main.uw");
        assert_eq!(shown, expected_files);
        assert!(files.iter().all(|(shown, path)| path == &root.join(shown)));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn std_is_only_skipped_at_the_project_root() {
        let root = temp_root("std_deep");
        touch(&root, "main.uw");
        touch(&root, "features/std/library.uw");
        assert_eq!(
            project_uw_paths(&root),
            vec![
                "features/std/library.uw".to_owned(),
                "main.uw".to_owned(),
            ]
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
