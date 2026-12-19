#![allow(dead_code)]

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

pub fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates directory")
        .parent()
        .expect("repository root")
        .to_path_buf()
}

struct IgnoreRules {
    names: HashSet<String>,
    prefixes: Vec<String>,
}

impl IgnoreRules {
    fn load(root: &Path) -> Self {
        let mut names: HashSet<String> =
            [".git", "target", "node_modules"].into_iter().map(String::from).collect();
        let mut prefixes = Vec::new();
        if let Ok(text) = fs::read_to_string(root.join(".gitignore")) {
            for raw in text.lines() {
                let line = raw.trim();
                if line.is_empty() || line.starts_with('#') || line.starts_with('!') || line.contains('*') {
                    continue;
                }
                let Some(dir) = line.strip_suffix('/') else { continue };
                let dir = dir.trim_start_matches('/');
                if dir.contains('/') {
                    prefixes.push(dir.to_string());
                } else if !dir.is_empty() {
                    names.insert(dir.to_string());
                }
            }
        }
        Self { names, prefixes }
    }

    fn ignores(&self, rel_dir: &str, name: &str) -> bool {
        self.names.contains(name)
            || self.prefixes.iter().any(|p| rel_dir == p || rel_dir.starts_with(&format!("{p}/")))
    }
}

pub fn collect_uw_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let root = repo_root();
    let rules = IgnoreRules::load(&root);
    collect_rec(dir, "", &rules, out);
}

fn collect_rec(dir: &Path, rel: &str, rules: &IgnoreRules, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("read_dir {}: {e}", dir.display()))
        .map(|e| e.expect("directory entry"))
        .collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let file_type = entry.file_type().expect("file type");
        let child_rel = if rel.is_empty() { name.to_string() } else { format!("{rel}/{name}") };
        if file_type.is_dir() {
            if rules.ignores(&child_rel, &name) {
                continue;
            }
            collect_rec(&path, &child_rel, rules, out);
        } else if file_type.is_file() && path.extension().is_some_and(|e| e == "uw") {
            out.push(path);
        }
    }
}
