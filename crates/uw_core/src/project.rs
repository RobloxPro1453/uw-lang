//! Project-level conventions shared by every UW front end (CLI, checks, LSP, Studio):
//! where the project settings live (`uw.toml`), which file is the entry, and which `.uw`
//! files belong to the project.
//!
//! `uw.toml` is data, not a language feature (DIL_V1 §9): its top-level `entry` key names
//! the entry file (default `main.uw`). The entry is a relative `.uw` path inside the project;
//! absolute paths, `..` components and non-`.uw` names are errors, never silently ignored.

use std::fs;
use std::path::{Path, PathBuf};

/// The project settings file at the root of a core UW project.
pub const UW_TOML_FILE: &str = "uw.toml";
/// The entry file when `uw.toml` has no `entry` key (or there is no `uw.toml`).
pub const DEFAULT_ENTRY: &str = "main.uw";

/// Validates an `entry` value from `uw.toml`: a relative `.uw` path inside the project with
/// no `..`, no absolute/drive prefix and a `.uw` file name.
pub fn validate_entry(value: &str) -> Result<(), String> {
    if value.trim().is_empty() {
        return Err("entry is empty; write a `.uw` file name like `entry = \"main.uw\"`".to_owned());
    }
    let normalized = value.replace('\\', "/");
    let bytes = normalized.as_bytes();
    let absolute = normalized.starts_with('/')
        || normalized.starts_with("//")
        || (bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':')
        || Path::new(value).is_absolute();
    if absolute {
        return Err(format!(
            "entry = \"{value}\" must be a relative path inside the project, not an absolute path"
        ));
    }
    if normalized.split('/').any(|part| part == "..") {
        return Err(format!(
            "entry = \"{value}\" must not contain `..`; name a file inside the project"
        ));
    }
    if normalized.split('/').any(|part| part.is_empty() || part == ".") {
        return Err(format!(
            "entry = \"{value}\" must name a file directly, like `entry = \"main.uw\"`"
        ));
    }
    if !normalized.ends_with(".uw") || normalized == ".uw" {
        return Err(format!(
            "entry = \"{value}\" must name a `.uw` file (for example `entry = \"main.uw\"`)"
        ));
    }
    Ok(())
}

/// The normalized spelling of a validated entry path (forward slashes, as messages show it).
fn normalized_entry(value: &str) -> String {
    value.replace('\\', "/")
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

/// A quoted TOML string (`"…"` with the two escapes an entry ever needs, or `'…'` literal).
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

/// The top-level `entry` key of one `uw.toml` text, validated. Keys inside a `[section]` are
/// ignored; a duplicate `entry`, an unquoted value or an invalid entry is an error.
pub fn entry_of_toml(text: &str, shown: &str) -> Result<Option<String>, String> {
    let mut entry: Option<String> = None;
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
                 (project settings are `base` and `entry`, for example `entry = \"main.uw\"`)"
            ));
        };
        let key = line[..eq].trim();
        if key != "entry" {
            continue;
        }
        if entry.is_some() {
            return Err(format!(
                "{shown}:{line_no}: entry is written twice; keep one `entry = …` line"
            ));
        }
        let value = quoted(&line[eq + 1..]).ok_or_else(|| {
            format!("{shown}:{line_no}: entry must be a quoted string like `entry = \"main.uw\"`")
        })?;
        validate_entry(&value).map_err(|message| format!("{shown}:{line_no}: {message}"))?;
        entry = Some(normalized_entry(&value));
    }
    Ok(entry)
}

/// The entry file of the project in `root`, with `uw.toml` errors reported (invalid entry,
/// unreadable settings file). A missing `uw.toml` or missing `entry` key is `main.uw`.
pub fn entry_file_checked(root: &Path) -> Result<String, String> {
    let path = root.join(UW_TOML_FILE);
    match fs::read_to_string(&path) {
        Ok(text) => Ok(entry_of_toml(&text, &path.display().to_string())?
            .unwrap_or_else(|| DEFAULT_ENTRY.to_owned())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(DEFAULT_ENTRY.to_owned()),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

/// The entry file of the project in `root`: `uw.toml`'s top-level `entry` when present,
/// otherwise `main.uw`. A malformed or invalid `uw.toml` falls back to `main.uw` here; callers
/// that must report the error use [`entry_file_checked`].
pub fn entry_file(root: &Path) -> String {
    entry_file_checked(root).unwrap_or_else(|_| DEFAULT_ENTRY.to_owned())
}

/// True when `root` holds its own entry file (from its `uw.toml` or `main.uw`): a folder
/// inside a project with one is a separate nested project, never part of the outer scan.
pub fn has_entry_file(root: &Path) -> bool {
    match entry_file_checked(root) {
        Ok(entry) => root.join(entry).is_file(),
        Err(_) => false,
    }
}

/// Every project `.uw` file below `root` except the root entry, as `(shown path, path)` sorted
/// by shown path. Skipped: hidden folders (`.git`, `.uw-studio`, …), `target`, `node_modules`,
/// the root `std/` folder and any subfolder that has its own entry file (a nested project).
pub fn project_uw_files(root: &Path) -> Vec<(String, PathBuf)> {
    scan_project(root).0
}

/// The nested project folders `project_uw_files` skipped, as `(shown folder, entry file name)`.
pub fn project_uw_nested(root: &Path) -> Vec<(String, String)> {
    scan_project(root).1
}

fn scan_project(root: &Path) -> (Vec<(String, PathBuf)>, Vec<(String, String)>) {
    fn walk(
        dir: &Path,
        shown: &str,
        entry_name: &str,
        out: &mut Vec<(String, PathBuf)>,
        nested: &mut Vec<(String, String)>,
    ) {
        let Ok(entries) = fs::read_dir(dir) else { return };
        for dirent in entries.flatten() {
            let path = dirent.path();
            let name = dirent.file_name().to_string_lossy().into_owned();
            let rel = if shown.is_empty() { name.clone() } else { format!("{shown}/{name}") };
            if path.is_dir() {
                let ignored = name.starts_with('.')
                    || matches!(name.as_str(), "target" | "node_modules")
                    || (shown.is_empty() && name == "std");
                if ignored {
                    continue;
                }
                if has_entry_file(&path) {
                    nested.push((rel, entry_file(&path)));
                    continue;
                }
                walk(&path, &rel, entry_name, out, nested);
            } else if path.extension().is_some_and(|ext| ext == "uw") && rel != entry_name {
                out.push((rel, path));
            }
        }
    }
    let entry = entry_file(root);
    let mut out = Vec::new();
    let mut nested = Vec::new();
    walk(root, "", &entry, &mut out, &mut nested);
    out.sort_by(|a, b| a.0.cmp(&b.0));
    nested.sort_by(|a, b| a.0.cmp(&b.0));
    nested.dedup_by(|a, b| a.0 == b.0);
    (out, nested)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "uw-project-{}-{name}-{}",
            std::process::id(),
            N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn entry_defaults_to_main_and_reads_uw_toml() {
        let dir = scratch("entry");
        assert_eq!(entry_file(&dir), "main.uw");
        fs::write(dir.join("uw.toml"), "base = \"native\"\nentry = \"giris.uw\" # my entry\n").unwrap();
        assert_eq!(entry_file(&dir), "giris.uw");
        assert_eq!(entry_file_checked(&dir).unwrap(), "giris.uw");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn invalid_entries_are_refused() {
        for bad in ["", "../x.uw", "/abs/x.uw", "C:/x.uw", "main.txt", "a/../b.uw"] {
            assert!(validate_entry(bad).is_err(), "{bad:?} must be refused");
        }
        for good in ["main.uw", "giris.uw", "src/giris.uw"] {
            validate_entry(good).unwrap_or_else(|e| panic!("{good:?}: {e}"));
        }
        let dir = scratch("badentry");
        fs::write(dir.join("uw.toml"), "entry = \"main.txt\"\n").unwrap();
        let err = entry_file_checked(&dir).unwrap_err();
        assert!(err.contains(".uw"), "{err}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn scan_skips_hidden_build_output_std_entry_and_nested_projects() {
        let dir = scratch("scan");
        fs::write(dir.join("uw.toml"), "entry = \"giris.uw\"\n").unwrap();
        for rel in [
            "giris.uw",
            "kok.uw",
            "features/a.uw",
            ".git/x.uw",
            "target/x.uw",
            "node_modules/x.uw",
            "std/x.uw",
        ] {
            let path = dir.join(rel);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "").unwrap();
        }
        for rel in ["alt/main.uw", "alt/y.uw", "ic/alt2/uw.toml", "ic/alt2/giris.uw", "ic/alt2/z.uw"] {
            let path = dir.join(rel);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, if rel.ends_with("uw.toml") { "entry = \"giris.uw\"\n" } else { "" }).unwrap();
        }
        let found: Vec<String> = project_uw_files(&dir).into_iter().map(|(shown, _)| shown).collect();
        assert_eq!(found, ["features/a.uw", "kok.uw"]);
        assert_eq!(
            project_uw_nested(&dir),
            [
                ("alt".to_owned(), "main.uw".to_owned()),
                ("ic/alt2".to_owned(), "giris.uw".to_owned())
            ]
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
