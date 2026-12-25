//! Shared project `.uw` scan for Studio.
//!
//! Mirrors the compiler's `read_project` rules by delegating to the single
//! scan in `uw_core::project`, so Studio and `uw build`/`uw check` can never
//! disagree about which files belong to a project or which file is its
//! entry: `uw.toml`'s top-level `entry` when present, otherwise `main.uw`.
//! Skipped: hidden folders (`.uw-studio`, `.git`), build output (`target`,
//! `node_modules`), the root `std/` folder and any folder with its own entry
//! file (a separate project nested inside this one). Both the slots.lock
//! planner (`commands.rs`) and the Table Editor/sim reader (`table_records.rs`)
//! use this single scan.

use std::path::{Path, PathBuf};

/// Every project `.uw` file of the project at `root` except its root entry
/// file (`uw.toml`'s `entry`, else `main.uw`), as `(shown, absolute path)`
/// pairs sorted by shown path. Delegates to the compiler's own scan so the
/// entry, nested-project and skip rules match `uw_core::project` exactly.
pub(crate) fn project_uw_files(root: &Path) -> Vec<(String, PathBuf)> {
    uw_core::project::project_uw_files(root)
}

/// Every project `.uw` path relative to `root` with `/`, including the root
/// entry file (`uw.toml`'s `entry`, else `main.uw`), sorted — the same set
/// the compiler's `read_project` sees.
pub(crate) fn project_uw_paths(root: &Path) -> Vec<String> {
    let mut out = vec![uw_core::project::entry_file(root)];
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

    #[test]
    fn configured_uw_toml_entry_is_the_root_entry_and_nested_projects_respect_theirs() {
        let root = temp_root("entry");
        std::fs::write(root.join("uw.toml"), "base = \"native\"\nentry = \"giris.uw\"\n").unwrap();
        for rel in [
            "giris.uw",
            "main.uw", // no longer the entry: an ordinary project file now
            "features/a.uw",
            "alt/basla.uw",
            "alt/y.uw",
            "alt/main.uw",
            "inner/main.uw",
            "inner/z.uw",
        ] {
            touch(&root, rel);
        }
        // A nested project whose entry comes from its own uw.toml is separate too.
        std::fs::write(root.join("alt/uw.toml"), "entry = \"basla.uw\"\n").unwrap();
        assert_eq!(
            project_uw_paths(&root),
            vec![
                "features/a.uw".to_owned(),
                "giris.uw".to_owned(),
                "main.uw".to_owned(),
            ]
        );
        let files = project_uw_files(&root);
        let shown: Vec<String> = files.iter().map(|(shown, _)| shown.clone()).collect();
        assert_eq!(shown, ["features/a.uw", "main.uw"]);
        assert!(files.iter().all(|(shown, path)| path == &root.join(shown)));
        let _ = std::fs::remove_dir_all(&root);
    }
}
