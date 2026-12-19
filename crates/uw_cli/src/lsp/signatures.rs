//! Project-wide function signatures for `textDocument/inlayHint`.
//!
//! The inlay walker sees only the open buffer's AST; this module indexes every project `.uw`
//! file so calls into another file (`import lib.helpers as h` → `h.greet(…)`, the legacy
//! `feature.fn(…)` form, and UFCS methods on a typed receiver) get the target function's own
//! parameter names. Resolution mirrors the compiler:
//! - features follow `core_build::read_project` (entry file is `main`; a unique file stem keeps
//!   its stem, same-stem files get the path-derived `module_part` name with `_2`, `_3`, …);
//! - `import a.b` reaches `a/b.uw`, then the older `features/a/b.uw`, and binds the alias (`as x`
//!   or the last path part) to that file's real feature; imports do not search by file name;
//! - `feature.fn` without an import binds the head literally, as lowering's `qualify` does;
//! - UFCS (`t.heal(2)`) selects the current feature's method first, else a single other feature's
//!   `fn` whose first parameter is the receiver's kind; several matches are ambiguous and stay
//!   silent;
//! - names starting with `_` are private to their file and never resolve from another file;
//! - standard-library modules (`std.*`) are not indexed here (their signatures come from the
//!   catalog) and files that fail to parse contribute no guessed signature.
//!
//! The server caches one [`ProjectIndex`] per project folder and drops it on open/change/save/
//! close and watched-file events; the signature text is read from open buffers first.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use uw_core::ast::{File, Item};

use super::path_key;

/// One user function/event signature as the compiler sees its parameters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct FnSig {
    pub params: Vec<String>,
    /// Number of leading required parameters (the rest have written defaults).
    pub required: usize,
    /// Written kind of the first parameter (`t: troop`), used by UFCS method resolution.
    pub first_kind: Option<String>,
}

/// The signatures and imports of one project file.
#[derive(Debug, Clone, Default)]
pub(super) struct FileSigs {
    /// The file's real feature name (`main`, `helpers`, `a_helper`, …).
    pub feature: String,
    pub fns: BTreeMap<String, FnSig>,
    pub events: BTreeMap<String, FnSig>,
    /// Import bound name (`h`, `math`, or the path's last part) → dotted module path.
    pub imports: BTreeMap<String, String>,
    /// Classes declared in this file (their methods are the `Class__method` functions).
    pub classes: BTreeSet<String>,
}

/// Number of leading parameters that must be supplied: trailing parameters with defaults may
/// be left out (the lowering orders arguments and fills defaults the same way).
pub(super) fn required_count(params_len: usize, defaults_present: &[bool]) -> usize {
    let trailing_defaults = defaults_present
        .iter()
        .rev()
        .take_while(|has_default| **has_default)
        .count();
    params_len.saturating_sub(trailing_defaults)
}

/// Extracts one file's function/event signatures and import bindings from its parsed AST.
pub(super) fn file_sigs(file: &File, feature: &str) -> FileSigs {
    let mut fns = BTreeMap::new();
    let mut events = BTreeMap::new();
    let mut classes = BTreeSet::new();
    for item in &file.items {
        match item {
            Item::Class { name, .. } => {
                classes.insert(name.text.clone());
            }
            Item::Fn { name, params, param_kinds, param_defaults, .. } => {
                // Parser-generated anonymous function literals (`__anon0`, …) are never called
                // by a written name; indexing them would only invent hints for invalid calls.
                if name.text.starts_with("__anon") {
                    continue;
                }
                let names: Vec<String> = params.iter().map(|param| param.text.clone()).collect();
                let defaults: Vec<bool> = (0..names.len())
                    .map(|index| param_defaults.get(index).is_some_and(Option::is_some))
                    .collect();
                let first_kind = param_kinds
                    .first()
                    .and_then(|kind| kind.as_ref())
                    .map(|kind| kind.text.clone());
                fns.insert(
                    name.text.clone(),
                    FnSig {
                        required: required_count(names.len(), &defaults),
                        params: names,
                        first_kind,
                    },
                );
            }
            Item::Event { name, params, .. } => {
                let names: Vec<String> = params.iter().map(|param| param.text.clone()).collect();
                events.insert(
                    name.text.clone(),
                    FnSig {
                        required: names.len(),
                        params: names,
                        first_kind: None,
                    },
                );
            }
            _ => {}
        }
    }
    let mut imports = BTreeMap::new();
    for import in &file.imports {
        if let Some(bound) = import.bound_name() {
            let path = import
                .path
                .parts
                .iter()
                .map(|part| part.text.as_str())
                .collect::<Vec<_>>()
                .join(".");
            imports.insert(bound.to_owned(), path);
        }
    }
    FileSigs { feature: feature.to_owned(), fns, events, imports, classes }
}

/// Signatures for every `.uw` file of one project, keyed by shown relative path and feature.
#[derive(Debug, Clone, Default)]
pub(super) struct ProjectIndex {
    /// Shown relative path (`features/a.uw`, `main.uw`) → signatures.
    files: BTreeMap<String, FileSigs>,
    /// Real feature name → shown relative path.
    feature_index: BTreeMap<String, String>,
    /// Normalized absolute path key → shown relative path.
    path_index: BTreeMap<String, String>,
    /// Class name → its declaring file's shown path (`None` when two files declare the same
    /// class, which is ambiguous and stays silent).
    class_index: BTreeMap<String, Option<String>>,
}

fn shown_relative(path: &Path, folder: &Path) -> String {
    match path.strip_prefix(folder) {
        Ok(rel) => rel.to_string_lossy().replace('\\', "/"),
        Err(_) => path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default(),
    }
}

fn file_stem(shown: &str) -> &str {
    let name = shown.rsplit('/').next().unwrap_or(shown);
    name.strip_suffix(".uw").unwrap_or(name)
}

impl ProjectIndex {
    /// Builds the index from the project's `.uw` sources (entry included) under `folder`.
    /// Feature names follow `core_build::read_project` so module aliases and legacy direct
    /// feature access agree with the compiler even when two folders share a file stem.
    pub(super) fn build(folder: &Path, mut sources: Vec<(PathBuf, String)>) -> Self {
        let entry_rel = uw_core::project::entry_file(folder).replace('\\', "/");
        let mut rows: Vec<(PathBuf, String, String)> = sources
            .drain(..)
            .map(|(path, text)| {
                let shown = shown_relative(&path, folder);
                (path, shown, text)
            })
            .collect();
        rows.sort_by(|a, b| a.1.cmp(&b.1));

        let mut stem_counts: BTreeMap<String, usize> = BTreeMap::new();
        for (_, shown, _) in &rows {
            if shown == &entry_rel {
                continue;
            }
            *stem_counts.entry(file_stem(shown).to_owned()).or_insert(0) += 1;
        }
        let mut used: BTreeMap<String, bool> = BTreeMap::new();
        used.insert("main".to_owned(), true);
        for (_, shown, _) in &rows {
            if shown == &entry_rel {
                continue;
            }
            let stem = file_stem(shown);
            if stem_counts.get(stem).copied().unwrap_or(0) == 1 {
                used.insert(stem.to_owned(), true);
            }
        }

        let mut index = ProjectIndex::default();
        for (path, shown, text) in rows {
            let feature = if shown == entry_rel {
                "main".to_owned()
            } else {
                let stem = file_stem(&shown);
                if stem_counts.get(stem).copied().unwrap_or(0) == 1 {
                    stem.to_owned()
                } else {
                    let base = crate::core_build::module_part(&shown);
                    let mut name = base.clone();
                    let mut n = 2u32;
                    while used.contains_key(&name) {
                        name = format!("{base}_{n}");
                        n += 1;
                    }
                    used.insert(name.clone(), true);
                    name
                }
            };
            let sigs = match uw_core::parse(&feature, &shown, &text) {
                Ok(file) => file_sigs(&file, &feature),
                // A file that does not parse contributes no guessed signatures; its feature
                // and module path still exist so calls into it stay silent rather than falling
                // through to an unrelated kit/standard word.
                Err(_) => FileSigs { feature: feature.clone(), ..FileSigs::default() },
            };
            index.path_index.insert(path_key(&path), shown.clone());
            index.feature_index.entry(feature).or_insert_with(|| shown.clone());
            for class in &sigs.classes {
                index
                    .class_index
                    .entry(class.clone())
                    .and_modify(|entry| *entry = None)
                    .or_insert_with(|| Some(shown.clone()));
            }
            index.files.insert(shown, sigs);
        }
        index
    }

    /// Whether this project declares a class named `class`.
    pub(super) fn has_class(&self, class: &str) -> bool {
        self.class_index.contains_key(class)
    }

    /// The method `method` of class `class` from its declaring project file (`Class__method`
    /// in the parser's top-level method desugaring); ambiguous classes stay silent.
    pub(super) fn class_method(&self, class: &str, method: &str) -> Option<(String, &FnSig)> {
        if method.starts_with('_') {
            return None;
        }
        let shown = self.class_index.get(class)?.as_ref()?;
        let file = self.files.get(shown)?;
        let key = format!("{class}__{method}");
        let sig = file.fns.get(&key)?;
        (sig.first_kind.as_deref() == Some(class)).then(|| (file.feature.clone(), sig))
    }

    /// Real feature name of the project file at `path`, when it is part of this index.
    pub(super) fn feature_of_path(&self, path: &Path) -> Option<&str> {
        let shown = self.path_index.get(&path_key(path))?;
        self.files.get(shown).map(|file| file.feature.as_str())
    }

    /// The project file whose real feature is `feature` (legacy direct `feature.fn(…)` calls).
    pub(super) fn file_for_feature(&self, feature: &str) -> Option<&FileSigs> {
        let shown = self.feature_index.get(feature)?;
        self.files.get(shown)
    }

    /// Resolves an `import a.b` dotted path to its project file: `a/b.uw` first, then the older
    /// `features/a/b.uw` (the same lookup as `core_build::resolve_import` and the editor's
    /// import hover). `std.*` imports have no project file.
    pub(super) fn file_for_module(&self, module_path: &str) -> Option<&FileSigs> {
        let parts: Vec<&str> = module_path.split('.').filter(|part| !part.is_empty()).collect();
        if parts.is_empty() || parts[0] == "std" {
            return None;
        }
        let direct = format!("{}.uw", parts.join("/"));
        self.files
            .get(&direct)
            .or_else(|| self.files.get(&format!("features/{direct}")))
    }

    /// The unique method in another project feature for a UFCS call on `kind`: a `fn` named
    /// `name` whose first written parameter kind is `kind`. Current-file/current-feature methods
    /// are checked by the walker first; if several other features define the method the call is
    /// ambiguous and no hint is returned. Private (`_`) names never cross a file boundary.
    pub(super) fn ufcs_method(&self, current_feature: &str, name: &str, kind: &str) -> Option<(String, &FnSig)> {
        if name.starts_with('_') {
            return None;
        }
        let mut found: Option<(String, &FnSig)> = None;
        for file in self.files.values() {
            if file.feature == current_feature {
                continue;
            }
            let Some(sig) = file.fns.get(name) else { continue };
            if sig.first_kind.as_deref() != Some(kind) {
                continue;
            }
            if found.is_some() {
                return None;
            }
            found = Some((file.feature.clone(), sig));
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source(folder: &Path, rel: &str, text: &str) -> (PathBuf, String) {
        (folder.join(rel), text.to_owned())
    }

    #[test]
    fn file_sigs_extracts_parameters_defaults_kinds_and_imports() {
        let text = "import lib.helpers as h\nimport std.math\nfn greet(name, count: number = 1) {}\nfn heal(t: troop, amount: number = 2) {}\nevent quest_done(q: number)\n";
        let file = uw_core::parse("doc", "doc.uw", text).expect("parses");
        let sigs = file_sigs(&file, "doc");
        assert_eq!(sigs.feature, "doc");
        let greet = &sigs.fns["greet"];
        assert_eq!(greet.params, ["name", "count"]);
        assert_eq!(greet.required, 1);
        assert_eq!(greet.first_kind, None);
        let heal = &sigs.fns["heal"];
        assert_eq!(heal.first_kind.as_deref(), Some("troop"));
        assert_eq!(heal.required, 1);
        let event = &sigs.events["quest_done"];
        assert_eq!(event.params, ["q"]);
        assert_eq!(event.required, 1);
        assert_eq!(sigs.imports.get("h").map(String::as_str), Some("lib.helpers"));
        assert_eq!(sigs.imports.get("math").map(String::as_str), Some("std.math"));
    }

    #[test]
    fn project_index_assigns_features_and_resolves_modules_and_features() {
        let folder = Path::new("proj");
        let index = ProjectIndex::build(
            folder,
            vec![
                source(folder, "main.uw", "import a.helper as ha\nfn main() {}\n"),
                source(folder, "a/helper.uw", "fn one(alpha) {}\n"),
                source(folder, "b/helper.uw", "fn one(beta) {}\n"),
                source(folder, "features/old.uw", "fn old_fn(gamma) {}\n"),
                source(folder, "broken.uw", "fn ( {\n"),
            ],
        );
        assert_eq!(index.feature_of_path(&folder.join("main.uw")), Some("main"));
        assert_eq!(index.feature_of_path(&folder.join("a/helper.uw")), Some("a_helper"));
        assert_eq!(index.feature_of_path(&folder.join("b/helper.uw")), Some("b_helper"));
        assert_eq!(index.file_for_module("a.helper").map(|f| f.feature.as_str()), Some("a_helper"));
        assert_eq!(index.file_for_module("b.helper").map(|f| f.feature.as_str()), Some("b_helper"));
        // Legacy `features/` import target and legacy direct feature access both resolve.
        assert_eq!(index.file_for_module("old").map(|f| f.feature.as_str()), Some("old"));
        assert_eq!(index.file_for_feature("a_helper").and_then(|f| f.fns.get("one")).map(|s| s.params.clone()), Some(vec!["alpha".to_owned()]));
        assert_eq!(index.file_for_feature("b_helper").and_then(|f| f.fns.get("one")).map(|s| s.params.clone()), Some(vec!["beta".to_owned()]));
        assert!(index.file_for_module("std.math").is_none());
        assert!(index.file_for_module("missing").is_none());
        assert!(index.file_for_feature("broken").is_some_and(|f| f.fns.is_empty()));
    }

    #[test]
    fn ufcs_method_is_unique_across_other_features_and_skips_private_names() {
        let folder = Path::new("proj");
        let index = ProjectIndex::build(
            folder,
            vec![
                source(folder, "main.uw", "fn main() {}\n"),
                source(folder, "lib/a.uw", "fn heal(t: troop, amount: number = 1) {}\nfn boost(t: troop, a: number) {}\nfn _secret(t: troop, x: number) {}\n"),
                source(folder, "lib/b.uw", "fn boost(t: troop, b: number) {}\n"),
            ],
        );
        let (feature, sig) = index.ufcs_method("main", "heal", "troop").expect("unique method");
        assert_eq!(feature, "a");
        assert_eq!(sig.params, ["t", "amount"]);
        assert!(index.ufcs_method("main", "boost", "troop").is_none(), "two features define boost");
        assert!(index.ufcs_method("main", "_secret", "troop").is_none(), "private methods stay in their file");
        assert!(index.ufcs_method("main", "heal", "agent").is_none(), "receiver kind must match");
        assert!(index.ufcs_method("a", "heal", "troop").is_none(), "own feature is checked by the walker");
    }
}
