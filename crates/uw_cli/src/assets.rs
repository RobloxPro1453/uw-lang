//! Project `assets/` scanner (flagship L2 "J-lite", module half, lane W9-7):
//! a deterministic, read-only listing of a UW project's asset files, with
//! mesh/material *names* read from `.brf` files when the BRF dependency is
//! wired (see the dependency verdict below).
//!
//! Contract (v1):
//! - [`scan_assets`] takes a project root and scans its `assets/` folder
//!   (recursively). Passing the `assets/` folder itself as `root` also works.
//!   A missing folder is an empty report, never an error.
//! - Entries are classified by file extension (case-insensitive):
//!   `.brf` → [`AssetKind::Brf`]; `.dds`/`.png`/`.jpg`/`.jpeg`/`.tga` →
//!   [`AssetKind::Texture`]; `.ogg`/`.wav`/`.mp3` → [`AssetKind::Audio`];
//!   everything else (including `.milkshape`, `.sco`, unknown and extensionless
//!   files) → [`AssetKind::Other`], listed as-is and counted, never parsed.
//! - `rel` is the path relative to the assets folder with `/` separators;
//!   entries are sorted by `rel`, so repeated scans are byte-identical.
//! - [`render`] produces a plain-text summary (header totals, per-kind
//!   counts, one line per entry) with relative paths only — no absolute
//!   paths, no timestamps — ready to embed in `uw report` later.
//!
//! BRF dependency verdict (lane W9-7): `crates/uw_cli/Cargo.toml` does **not**
//! depend on `uw_studio` today, and this lane must not edit Cargo.toml. BRF
//! name reading is therefore isolated in the single seam [`read_brf_names`],
//! currently a stub that reports "not wired" per `.brf` entry. Integrator
//! wiring (wave 10 / lane W9-8), exactly:
//! 1. `crates/uw_cli/Cargo.toml`, `[dependencies]`:
//!    `uw_studio = { path = "../uw_studio" }`
//! 2. Replace the body of [`read_brf_names`] with the `uw_studio::brf::parse_brf`
//!    mapping shown in its doc comment (names only; the parser's own geometry
//!    decode is the only decode involved, per the lane spec).
//! 3. Flip `brf_fixture_entry_pending_dep` in the tests below: the fixture
//!    entry then carries `meshes = ["uw_assets_mesh"]` and
//!    `materials = ["uw_assets_mat"]` with no error.
//! 4. Command wiring (`uw report` section or a future `uw assets`) is the
//!    integrator's job; this lane registers only `mod assets;` in `main.rs`.
//!
//! SAL-D01 (J1) asset lock (see the `sal_d01_*` section below): `assets.lock`
//! pins one stable id per `(kind, file-stem)` identity, only grows, and
//! asset-name validation (lowercase `a-z0-9_`, first char `[a-z_]`) rejects
//! invalid names and name collisions as errors — nothing is lowercased,
//! clamped or silently skipped. Not yet wired into `uw build`; the
//! integrator wire point is listed in that section.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// How an asset entry is classified, by file extension (see module doc).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AssetKind {
    /// `.brf` — mesh/material names are read when the BRF seam is wired.
    Brf,
    /// `.dds`, `.png`, `.jpg`, `.jpeg`, `.tga`.
    Texture,
    /// `.ogg`, `.wav`, `.mp3`.
    Audio,
    /// Everything else (`.milkshape`, `.sco`, unknown, extensionless):
    /// listed as-is and counted, never parsed.
    Other,
}

impl AssetKind {
    /// Stable lowercase label used in [`render`] output and counts.
    pub fn as_str(self) -> &'static str {
        match self {
            AssetKind::Brf => "brf",
            AssetKind::Texture => "texture",
            AssetKind::Audio => "audio",
            AssetKind::Other => "other",
        }
    }
}

/// One scanned asset file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetEntry {
    /// Path relative to the assets folder, `/`-separated
    /// (e.g. `textures/wood.dds`).
    pub rel: String,
    /// Extension classification.
    pub kind: AssetKind,
    /// File size in bytes (from metadata; 0 when metadata is unreadable).
    pub size: u64,
    /// Mesh names, for a `.brf` whose names were read; `None` otherwise
    /// (non-BRF entries, unreadable files, or the not-yet-wired BRF seam).
    pub meshes: Option<Vec<String>>,
    /// Material names, same conditions as [`AssetEntry::meshes`].
    pub materials: Option<Vec<String>>,
    /// Why BRF names are unavailable for this entry (no personal paths);
    /// `None` for non-BRF entries and successfully read BRF files.
    pub error: Option<String>,
}

/// The result of scanning one project's assets folder.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AssetsReport {
    /// Every entry, sorted by `rel` (deterministic across scans).
    pub entries: Vec<AssetEntry>,
    /// Entry count per kind (only kinds that occur).
    pub counts: BTreeMap<AssetKind, usize>,
    /// Sum of entry sizes, in bytes.
    pub total_bytes: u64,
}

impl AssetsReport {
    /// Total number of entries.
    pub fn total(&self) -> usize {
        self.entries.len()
    }

    /// Plain-text summary; see the free [`render`] function.
    #[allow(dead_code)] // wired into a command by the integrator (wave 10)
    pub fn render(&self) -> String {
        render(self)
    }
}

/// Scan the `assets/` folder under `root` (or `root` itself when it is the
/// assets folder). A missing folder yields an empty report, not an error.
/// Never panics on unreadable entries: they are skipped or reported with a
/// size of 0 / a generic error note (no absolute paths anywhere).
#[allow(dead_code)] // wired into a command by the integrator (wave 10)
pub fn scan_assets(root: &Path) -> AssetsReport {
    let assets_dir = assets_dir(root);
    let mut entries = Vec::new();
    if assets_dir.is_dir() {
        collect(&assets_dir, &assets_dir, &mut entries);
    }
    entries.sort_by(|a, b| a.rel.cmp(&b.rel));
    let mut counts: BTreeMap<AssetKind, usize> = BTreeMap::new();
    let mut total_bytes = 0u64;
    for entry in &entries {
        *counts.entry(entry.kind).or_insert(0) += 1;
        total_bytes += entry.size;
    }
    AssetsReport {
        entries,
        counts,
        total_bytes,
    }
}

/// The folder to scan: `root/assets` when that exists, else `root` itself
/// when it is named `assets`, else `root/assets` (missing → empty report).
fn assets_dir(root: &Path) -> PathBuf {
    let nested = root.join("assets");
    if nested.is_dir() {
        return nested;
    }
    let is_assets = root
        .file_name()
        .map(|name| name == "assets")
        .unwrap_or(false);
    if is_assets {
        root.to_path_buf()
    } else {
        nested
    }
}

/// Recursively collect file entries under `dir` (real directories only;
/// symlinked directories are not descended into, so cycles cannot form).
fn collect(dir: &Path, base: &Path, out: &mut Vec<AssetEntry>) {
    let Ok(read_dir) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = read_dir
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .collect();
    paths.sort();
    for path in paths {
        let Ok(metadata) = fs::symlink_metadata(&path) else {
            continue;
        };
        if metadata.file_type().is_dir() {
            collect(&path, base, out);
            continue;
        }
        // Regular files and symlink entries alike; metadata follows links
        // for the size, and a dangling link simply reports 0.
        let size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        let kind = classify(&path);
        let (meshes, materials, error) = match kind {
            AssetKind::Brf => match read_brf_names_from(&path) {
                Ok(names) => (Some(names.meshes), Some(names.materials), None),
                Err(message) => (None, None, Some(message)),
            },
            _ => (None, None, None),
        };
        out.push(AssetEntry {
            rel: rel_string(base, &path),
            kind,
            size,
            meshes,
            materials,
            error,
        });
    }
}

/// `path` relative to `base`, with `/` separators on every platform.
fn rel_string(base: &Path, path: &Path) -> String {
    let rel = path.strip_prefix(base).unwrap_or(path);
    rel.components()
        .filter_map(|component| match component {
            std::path::Component::Normal(part) => Some(part.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("/")
}

/// Classify by file extension (case-insensitive; see [`AssetKind`]).
fn classify(path: &Path) -> AssetKind {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    classify_ext(ext)
}

fn classify_ext(ext: &str) -> AssetKind {
    match ext.to_ascii_lowercase().as_str() {
        "brf" => AssetKind::Brf,
        "dds" | "png" | "jpg" | "jpeg" | "tga" => AssetKind::Texture,
        "ogg" | "wav" | "mp3" => AssetKind::Audio,
        _ => AssetKind::Other,
    }
}

/// Mesh/material names read from one `.brf` file.
struct BrfNames {
    meshes: Vec<String>,
    materials: Vec<String>,
}

/// Read a `.brf` file's bytes and extract its mesh/material names.
///
/// Integrator replacement once `uw_studio` is a dependency (wave 10):
///
/// ```text
/// let file = uw_studio::brf::parse_brf(bytes)?;
/// Ok(BrfNames {
///     meshes: file.meshes.iter().map(|m| m.name.clone()).collect(),
///     materials: file.materials.iter().map(|m| m.name.clone()).collect(),
/// })
/// ```
///
/// `parse_brf` also enforces the parser's 256 MB ceiling, so dropping the
/// byte read here onto it keeps oversized files an error, not an allocation.
fn read_brf_names(bytes: &[u8]) -> Result<BrfNames, String> {
    let file = uw_studio::brf::parse_brf(bytes)?;
    Ok(BrfNames {
        meshes: file.meshes.iter().map(|m| m.name.clone()).collect(),
        materials: file.materials.iter().map(|m| m.name.clone()).collect(),
    })
}

fn read_brf_names_from(path: &Path) -> Result<BrfNames, String> {
    // Generic message on purpose: an io::Error display would carry the
    // absolute path, which must never reach a report.
    let bytes = fs::read(path).map_err(|_| "cannot read brf file".to_string())?;
    read_brf_names(&bytes)
}

/// Render a deterministic plain-text summary: totals, per-kind counts, then
/// one line per entry in report (sorted) order. Relative paths only.
#[allow(dead_code)] // wired into a command by the integrator (wave 10)
pub fn render(report: &AssetsReport) -> String {
    let mut out = format!(
        "assets: {} file(s), {} byte(s)\n",
        report.entries.len(),
        report.total_bytes
    );
    for (kind, count) in &report.counts {
        out.push_str(&format!("  {}: {}\n", kind.as_str(), count));
    }
    if !report.entries.is_empty() {
        out.push('\n');
        for entry in &report.entries {
            out.push_str(&format!(
                "{} ({} bytes) [{}]",
                entry.rel,
                entry.size,
                entry.kind.as_str()
            ));
            if let (Some(meshes), Some(materials)) = (&entry.meshes, &entry.materials) {
                out.push_str(&format!(
                    " meshes={} materials={}",
                    name_list(meshes),
                    name_list(materials)
                ));
            } else if let Some(error) = &entry.error {
                out.push_str(&format!(" brf names unavailable: {error}"));
            }
            out.push('\n');
        }
    }
    out
}

fn name_list(names: &[String]) -> String {
    if names.is_empty() {
        "[]".to_string()
    } else {
        format!("[{}]", names.join(", "))
    }
}

// ---------------------------------------------------------------------------
// SAL-D01 (J1): `assets.lock` + asset-name validation.
//
// An asset identity is `(kind, name)`: the scanned file's kind label
// (`AssetKind::as_str`) and its file stem (`textures/wood.dds` ->
// `texture.wood`). Ids start at 1 and are handed out in sorted
// `(kind, name)` order, so scan order and later reordering never renumber
// anything. The lock only grows: an identity missing from the current scan
// keeps its line with `retired = true` (the caller surfaces it as a warning)
// and its id is never reused; a retired identity that comes back keeps its
// id. Moving a file to another folder with the same stem updates the stored
// path (reported, never silent); renaming the stem retires the old identity
// and starts the new one at a fresh id — the save-break the ROADMAP warns
// about is visible in the returned changes, not hidden.
//
// Validation is an error, never a fix-up: no lowercasing, no truncation and
// no dropping of the offending entry. `sal_d01_grow_lock` validates the
// whole report and checks the prospective lock before committing anything,
// so a refused grow leaves the lock byte-for-byte identical (data-loss
// class). The same guard covers the lock file itself: `sal_d01_parse`
// refuses duplicate keys, duplicate ids, duplicate paths, unknown sections
// and keys, and invalid names instead of reading past them.
//
// Lock text — TOML, one section per kind, one inline table per asset:
//
// ```toml
// [brf]
// kendi_kilicim = { id = 1, path = "meshes/kendi_kilicim.brf" }
//
// [texture]
// wood = { id = 2, path = "textures/wood.dds", retired = true }
// ```
//
// `uw_cli` has no `toml` dependency and this lane may not edit its
// `Cargo.toml`, so the parser below is a strict hand reader for exactly
// this subset; every byte it cannot account for is an error, and the text
// it writes is byte-stable under a parse round trip. If the integrator
// prefers the `toml`-crate reader (as in `uw_core`'s locks), only
// `sal_d01_parse`/`sal_d01_to_text` change — the format above stays.
//
// Integrator wire point (not done here): in the asset-shipping build step,
// after `scan_assets`, call `sal_d01_load_lock(root)`, then
// `sal_d01_grow_lock(&mut lock, &report)?` (print `warnings`, surface
// `changes`), then `sal_d01_store_lock(root, &lock)?`. Refusing a missing
// lock after a prior build (the `check_missing_lock` policy) stays the
// caller's job; `sal_d01_load_lock` returns an empty lock for a missing
// file. Inner `.brf` mesh/material names are validated (and their
// collisions refused) but not numbered here — whether they also need ids
// pinned in this file is for J2/J3 with J-D1.

/// The lock's file name in the project folder (next to `slots.lock`).
#[allow(dead_code)] // SAL-D01: wired by the integrator into the build
pub const SAL_D01_ASSETS_LOCK_FILE: &str = "assets.lock";

const SAL_D01_LOCK_HEADER: &str = "# GENERATED by uw: the identity number of every asset file name. Commit this file and never\n\
                                  # renumber it: saved games may count on these numbers. A deleted asset keeps its line\n\
                                  # (retired = true) so its number is never given to another asset.\n";

/// One locked asset identity: its number for ever, the path it had at the
/// last grow, and whether it is currently missing from `assets/`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(dead_code)] // SAL-D01: wired by the integrator into the build
pub struct SalD01LockEntry {
    /// The identity's number (never reused, never renumbered; starts at 1).
    pub id: i64,
    /// `rel` path of the file at the last grow (`/` separators).
    pub path: String,
    /// The file is no longer in `assets/`; the line stays so the id is
    /// never given away.
    pub retired: bool,
}

/// The ids locked so far, keyed by `(kind, name)`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[allow(dead_code)] // SAL-D01: wired by the integrator into the build
pub struct SalD01AssetsLock {
    entries: BTreeMap<(String, String), SalD01LockEntry>,
}

/// One validated asset identity derived from a report entry.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(dead_code)] // SAL-D01: wired by the integrator into the build
pub struct SalD01AssetIdentity {
    /// Classification of the file the identity came from.
    pub kind: AssetKind,
    /// Validated file stem (`a-z0-9_`, first char `[a-z_]`).
    pub name: String,
    /// `rel` path of the file (`/` separators).
    pub path: String,
}

impl SalD01AssetIdentity {
    /// `<kind>.<name>`, the qualified form reports and errors use.
    pub fn sal_d01_qualified(&self) -> String {
        sal_d01_qualified(self.kind.as_str(), &self.name)
    }
}

/// What one [`sal_d01_grow_lock`] did to one identity.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(dead_code)] // SAL-D01: wired by the integrator into the build
pub enum SalD01LockChange {
    /// A name seen for the first time got the next id.
    Started {
        kind: String,
        name: String,
        id: i64,
        path: String,
    },
    /// The same `(kind, name)` now lives at a different path (folder move):
    /// the id is kept, the new path is recorded.
    PathUpdated {
        kind: String,
        name: String,
        id: i64,
        old_path: String,
        new_path: String,
    },
    /// The identity is no longer in `assets/`; its id stays locked.
    Retired {
        kind: String,
        name: String,
        id: i64,
        path: String,
    },
    /// A retired identity is in `assets/` again and kept its id.
    Restored {
        kind: String,
        name: String,
        id: i64,
        path: String,
    },
}

impl SalD01LockChange {
    /// The qualified `<kind>.<name>` this change is about.
    pub fn sal_d01_qualified(&self) -> String {
        let (kind, name) = match self {
            SalD01LockChange::Started { kind, name, .. }
            | SalD01LockChange::PathUpdated { kind, name, .. }
            | SalD01LockChange::Retired { kind, name, .. }
            | SalD01LockChange::Restored { kind, name, .. } => (kind, name),
        };
        sal_d01_qualified(kind, name)
    }
}

/// The result of a successful [`sal_d01_grow_lock`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[allow(dead_code)] // SAL-D01: wired by the integrator into the build
pub struct SalD01GrowOutcome {
    /// Every change, sorted by qualified name.
    pub changes: Vec<SalD01LockChange>,
    /// One line per retired identity (newly or already retired): the file
    /// is gone from `assets/` but stays in the lock. Printed by the caller.
    pub warnings: Vec<String>,
}

fn sal_d01_qualified(kind: &str, name: &str) -> String {
    format!("{kind}.{name}")
}

/// Validates one asset name: non-empty, first char `[a-z_]`, the rest
/// `[a-z0-9_]`. Anything else — uppercase, `-`, `.`, a leading digit, a
/// non-ASCII char — is an error naming the offender; the name is never
/// lowercased or trimmed into validity.
#[allow(dead_code)] // SAL-D01: wired by the integrator into the build
pub fn sal_d01_validate_asset_name(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err(
            "assets: asset name is empty (a file stem is its identity; rename the file)"
                .to_string(),
        );
    }
    let mut chars = name.chars();
    let first = chars.next().expect("non-empty name has a first char");
    if !(first.is_ascii_lowercase() || first == '_') {
        return Err(format!(
            "assets: asset name `{name}` must start with a lowercase letter or `_` \
             (asset names use only a-z0-9_); rename the file"
        ));
    }
    if let Some(bad) = chars.find(|c| !(c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '_'))
    {
        return Err(format!(
            "assets: asset name `{name}` contains `{bad}` (asset names use only a-z0-9_); \
             rename the file"
        ));
    }
    Ok(())
}

/// The file stem of a `rel` path: everything after the last `/` and before
/// the last `.` (`archive.tar.brf` -> `archive.tar`, which validation then
/// refuses for its dot). A leading-dot or empty file name has no stem.
fn sal_d01_stem_of_rel(rel: &str) -> Result<String, String> {
    let base = rel.rsplit('/').next().unwrap_or(rel);
    if base.is_empty() {
        return Err(format!("assets: asset path `{rel}` has no file name"));
    }
    match base.rfind('.') {
        Some(0) => Err(format!(
            "assets: asset path `{rel}` has no name before its extension"
        )),
        Some(at) => Ok(base[..at].to_string()),
        None => Ok(base.to_string()),
    }
}

/// A stored `rel` path must stay a plain relative path: no absolute path,
/// no `\`, no empty/`.`/`..` segment and no control characters (the lock
/// text escapes only `\` and `"` — a control char would corrupt it).
fn sal_d01_check_rel(rel: &str) -> Result<(), String> {
    let bad = rel.is_empty()
        || rel.starts_with('/')
        || rel.contains('\\')
        || rel.chars().any(|c| c.is_control())
        || rel
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..");
    if bad {
        return Err(format!(
            "assets: asset path `{rel}` is not a plain relative path under assets/"
        ));
    }
    Ok(())
}

/// Validates a whole scan report and derives its identities, sorted by
/// `(kind, name)`. Refuses (collecting every problem, sorted):
/// - a bad `rel` path or a file stem that is not a valid asset name;
/// - two files of one kind with the same stem (a name collision — picking
///   one would silently lose the other);
/// - a `.brf` mesh/material name that is not a valid asset name, or the
///   same mesh (resp. material) name in two places (namespaces are
///   separate: a mesh and a material may share a name).
///
/// Inner names are checked only where the scan read them; an unreadable
/// `.brf` already carries `entry.error`, which this does not duplicate.
#[allow(dead_code)] // SAL-D01: wired by the integrator into the build
pub fn sal_d01_validate_report(report: &AssetsReport) -> Result<Vec<SalD01AssetIdentity>, String> {
    let mut problems: Vec<String> = Vec::new();
    let mut identities: Vec<SalD01AssetIdentity> = Vec::new();
    let mut by_identity: BTreeMap<(String, String), String> = BTreeMap::new();
    let mut by_mesh: BTreeMap<String, String> = BTreeMap::new();
    let mut by_material: BTreeMap<String, String> = BTreeMap::new();
    for entry in &report.entries {
        if let Err(error) = sal_d01_check_rel(&entry.rel) {
            problems.push(error);
            continue;
        }
        let actual = classify(Path::new(&entry.rel));
        if actual != entry.kind {
            problems.push(format!(
                "assets: `{}` is classified {} by its extension but the entry says {}; \
                 the entry does not match the file it claims to be",
                entry.rel,
                actual.as_str(),
                entry.kind.as_str()
            ));
            continue;
        }
        let stem = match sal_d01_stem_of_rel(&entry.rel) {
            Ok(stem) => stem,
            Err(error) => {
                problems.push(error);
                continue;
            }
        };
        if let Err(error) = sal_d01_validate_asset_name(&stem) {
            problems.push(format!("{}: {error}", entry.rel));
            continue;
        }
        let kind = entry.kind.as_str().to_string();
        let key = (kind.clone(), stem.clone());
        if let Some(first) = by_identity.get(&key) {
            problems.push(format!(
                "assets: asset name `{}` collides: `{first}` and `{}` (one identity, \
                 two files; rename one — the lock never picks one silently)",
                sal_d01_qualified(&kind, &stem),
                entry.rel
            ));
        } else {
            by_identity.insert(key, entry.rel.clone());
            identities.push(SalD01AssetIdentity {
                kind: entry.kind,
                name: stem,
                path: entry.rel.clone(),
            });
        }
        if let Some(meshes) = &entry.meshes {
            sal_d01_check_inner_names(meshes, "mesh", &entry.rel, &mut by_mesh, &mut problems);
        }
        if let Some(materials) = &entry.materials {
            sal_d01_check_inner_names(
                materials,
                "material",
                &entry.rel,
                &mut by_material,
                &mut problems,
            );
        }
    }
    if !problems.is_empty() {
        problems.sort();
        let mut out = String::from("assets: asset name validation failed:\n");
        for problem in &problems {
            out.push_str(&format!("  {problem}\n"));
        }
        return Err(out);
    }
    identities.sort_by(|a, b| {
        (a.kind.as_str(), a.name.as_str(), a.path.as_str()).cmp(&(
            b.kind.as_str(),
            b.name.as_str(),
            b.path.as_str(),
        ))
    });
    Ok(identities)
}

fn sal_d01_check_inner_names(
    names: &[String],
    what: &str,
    rel: &str,
    seen: &mut BTreeMap<String, String>,
    problems: &mut Vec<String>,
) {
    for name in names {
        if let Err(error) = sal_d01_validate_asset_name(name) {
            problems.push(format!("{rel}: {what} name: {error}"));
            continue;
        }
        match seen.get(name) {
            None => {
                seen.insert(name.clone(), rel.to_string());
            }
            Some(first) if first == rel => {
                problems.push(format!(
                    "assets: {what} name `{name}` appears twice in `{rel}` \
                     (duplicate names keep no safe identity; rename one)"
                ));
            }
            Some(first) => {
                problems.push(format!(
                    "assets: {what} name `{name}` collides: `{first}` and `{rel}` \
                     (one {what} identity, two files; rename one)"
                ));
            }
        }
    }
}

/// Grows `lock` to the identities in `report` and returns what changed plus
/// the retired-identity warnings. On any error — an invalid or colliding
/// name (see [`sal_d01_validate_report`]), a prospective lock sharing one
/// path between two identities, or an id overflow — `lock` is left
/// untouched: the new state is built beside it and committed only when
/// whole.
#[allow(dead_code)] // SAL-D01: wired by the integrator into the build
pub fn sal_d01_grow_lock(
    lock: &mut SalD01AssetsLock,
    report: &AssetsReport,
) -> Result<SalD01GrowOutcome, String> {
    let identities = sal_d01_validate_report(report)?;
    let mut next = lock.entries.clone();
    let mut changes: Vec<SalD01LockChange> = Vec::new();
    let mut next_id = next.values().map(|entry| entry.id).max().unwrap_or(0);
    let present: std::collections::BTreeSet<(String, String)> = identities
        .iter()
        .map(|identity| (identity.kind.as_str().to_string(), identity.name.clone()))
        .collect();
    for identity in &identities {
        let kind = identity.kind.as_str().to_string();
        let name = identity.name.clone();
        match next.get_mut(&(kind.clone(), name.clone())) {
            None => {
                next_id = next_id.checked_add(1).ok_or_else(|| {
                    "assets.lock: identity numbers are exhausted; the lock was not changed"
                        .to_string()
                })?;
                next.insert(
                    (kind.clone(), name.clone()),
                    SalD01LockEntry {
                        id: next_id,
                        path: identity.path.clone(),
                        retired: false,
                    },
                );
                changes.push(SalD01LockChange::Started {
                    kind,
                    name,
                    id: next_id,
                    path: identity.path.clone(),
                });
            }
            Some(entry) => {
                if entry.path != identity.path {
                    changes.push(SalD01LockChange::PathUpdated {
                        kind: kind.clone(),
                        name: name.clone(),
                        id: entry.id,
                        old_path: entry.path.clone(),
                        new_path: identity.path.clone(),
                    });
                    entry.path.clone_from(&identity.path);
                }
                if entry.retired {
                    entry.retired = false;
                    changes.push(SalD01LockChange::Restored {
                        kind,
                        name,
                        id: entry.id,
                        path: identity.path.clone(),
                    });
                }
            }
        }
    }
    for (key, entry) in &mut next {
        if !present.contains(key) && !entry.retired {
            entry.retired = true;
            changes.push(SalD01LockChange::Retired {
                kind: key.0.clone(),
                name: key.1.clone(),
                id: entry.id,
                path: entry.path.clone(),
            });
        }
    }
    // One path, one identity: e.g. `wood.dds` retires as a texture while a
    // new `wood.txt` claims the same path — the prospective lock would
    // carry the path twice, which the parser refuses too. Refuse here,
    // with the old lock untouched, instead of writing an unreadable lock.
    let mut by_path: BTreeMap<&str, String> = BTreeMap::new();
    for ((kind, name), entry) in &next {
        let qualified = sal_d01_qualified(kind, name);
        if let Some(other) = by_path.insert(entry.path.as_str(), qualified.clone()) {
            return Err(format!(
                "assets.lock: `{other}` and `{qualified}` would both hold path `{}`; \
                 the lock was not changed (remove or rename one of the files)",
                entry.path
            ));
        }
    }
    lock.entries = next;
    changes.sort_by_key(|change| change.sal_d01_qualified());
    let warnings = lock
        .entries
        .iter()
        .filter(|(_, entry)| entry.retired)
        .map(|((kind, name), entry)| {
            format!(
                "assets.lock: `{}` ({}) is retired: it is no longer in assets/ but stays \
                 in the lock, so id {} is never given to another asset",
                sal_d01_qualified(kind, name),
                entry.path,
                entry.id
            )
        })
        .collect();
    Ok(SalD01GrowOutcome { changes, warnings })
}

impl SalD01AssetsLock {
    /// An empty lock (a project that has never locked an asset).
    pub fn sal_d01_new() -> SalD01AssetsLock {
        SalD01AssetsLock::default()
    }

    /// Reads `assets.lock` text lines in the format documented above.
    /// Refuses (never skips past): a line outside a section, an unknown or
    /// repeated section (only `brf`/`texture`/`audio`/`other`), a malformed
    /// line or inline table, an unknown or repeated key, a missing or
    /// non-number `id`, an `id` below 1, a missing/bad `path`, a `retired`
    /// that is not true/false, an invalid asset name, two identities
    /// sharing an id or a path. Blank lines and `#` comments are the only
    /// lines passed over, as in TOML.
    #[allow(dead_code)] // SAL-D01: wired by the integrator into the build
    pub fn sal_d01_parse(text: &str) -> Result<SalD01AssetsLock, String> {
        let mut lock = SalD01AssetsLock::default();
        let mut seen_ids: BTreeMap<i64, String> = BTreeMap::new();
        let mut seen_paths: BTreeMap<String, String> = BTreeMap::new();
        let mut seen_sections: std::collections::BTreeSet<String> =
            std::collections::BTreeSet::new();
        let mut section: Option<String> = None;
        for (index, raw) in text.lines().enumerate() {
            let at = format!("assets.lock:{}: ", index + 1);
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some(rest) = line.strip_prefix('[') {
                let Some(name) = rest.strip_suffix(']') else {
                    return Err(format!("{at}malformed section header `{line}`"));
                };
                let name = name.trim();
                if !matches!(name, "audio" | "brf" | "other" | "texture") {
                    return Err(format!(
                        "{at}unknown section `[{name}]` (expected [audio], [brf], [other] or [texture])"
                    ));
                }
                if !seen_sections.insert(name.to_string()) {
                    return Err(format!("{at}section `[{name}]` appears twice"));
                }
                section = Some(name.to_string());
                continue;
            }
            let Some(kind) = &section else {
                return Err(format!(
                    "{at}line `{line}` is outside any section (expected a [kind] header first)"
                ));
            };
            let Some(eq) = line.find('=') else {
                return Err(format!(
                    "{at}malformed line `{line}` (expected `name = {{ … }}`)"
                ));
            };
            let name = line[..eq].trim();
            sal_d01_validate_asset_name(name).map_err(|error| format!("{at}{error}"))?;
            let entry = sal_d01_parse_lock_entry(line[eq + 1..].trim(), &at)?;
            let qualified = sal_d01_qualified(kind, name);
            sal_d01_check_rel(&entry.path).map_err(|error| format!("{at}{error}"))?;
            let actual = classify(Path::new(&entry.path)).as_str();
            if actual != kind {
                return Err(format!(
                    "{at}`{qualified}` sits under [{kind}] but path `{}` is a {actual} file",
                    entry.path
                ));
            }
            if let Some(other) = seen_ids.insert(entry.id, qualified.clone()) {
                return Err(format!(
                    "{at}`{other}` and `{qualified}` both have id {}",
                    entry.id
                ));
            }
            if let Some(other) = seen_paths.insert(entry.path.clone(), qualified.clone()) {
                return Err(format!(
                    "{at}`{other}` and `{qualified}` both hold path `{}`",
                    entry.path
                ));
            }
            let key = (kind.clone(), name.to_string());
            if lock.entries.contains_key(&key) {
                return Err(format!("{at}`{qualified}` appears twice"));
            }
            lock.entries.insert(key, entry);
        }
        Ok(lock)
    }

    /// The text to write back: a header, then one sorted section per kind.
    /// `retired = false` is unwritten (the `flows.lock` shorthand), so the
    /// text is a byte-stable fixed point of [`SalD01AssetsLock::sal_d01_parse`].
    #[allow(dead_code)] // SAL-D01: wired by the integrator into the build
    pub fn sal_d01_to_text(&self) -> String {
        let mut out = String::from(SAL_D01_LOCK_HEADER);
        let mut current: Option<&str> = None;
        for ((kind, name), entry) in &self.entries {
            if current != Some(kind.as_str()) {
                out.push_str(&format!("\n[{kind}]\n"));
                current = Some(kind.as_str());
            }
            let retired = if entry.retired {
                ", retired = true"
            } else {
                ""
            };
            out.push_str(&format!(
                "{name} = {{ id = {}, path = \"{}\"{retired} }}\n",
                entry.id,
                sal_d01_escape_path(&entry.path)
            ));
        }
        out
    }

    /// The locked entry of `kind.name`, if it was ever locked.
    #[allow(dead_code)] // SAL-D01: wired by the integrator into the build
    pub fn sal_d01_get(&self, kind: &str, name: &str) -> Option<&SalD01LockEntry> {
        self.entries.get(&(kind.to_string(), name.to_string()))
    }

    /// The id of `kind.name`, if it was ever locked (retired included).
    #[allow(dead_code)] // SAL-D01: wired by the integrator into the build
    pub fn sal_d01_id_of(&self, kind: &str, name: &str) -> Option<i64> {
        self.sal_d01_get(kind, name).map(|entry| entry.id)
    }

    /// Every `((kind, name), entry)`, sorted by kind then name.
    pub fn sal_d01_entries(&self) -> impl Iterator<Item = ((&str, &str), &SalD01LockEntry)> + '_ {
        self.entries
            .iter()
            .map(|((kind, name), entry)| ((kind.as_str(), name.as_str()), entry))
    }
}

/// Escapes a path for the lock text. Only `\` and `"` need it; control
/// characters never reach here (validation refuses them).
fn sal_d01_escape_path(path: &str) -> String {
    path.replace('\\', "\\\\").replace('"', "\\\"")
}

/// Parses one inline lock entry (`{ id = …, path = "…", retired = true }`).
/// Fields may not repeat or be unknown; a quoted path may contain commas
/// and `=` signs, and only the escapes the writer emits (`\"`, `\\`) are
/// accepted — anything else is refused, never guessed at.
fn sal_d01_parse_lock_entry(text: &str, at: &str) -> Result<SalD01LockEntry, String> {
    let Some(inner) = text
        .strip_prefix('{')
        .and_then(|rest| rest.strip_suffix('}'))
    else {
        return Err(format!(
            "{at}expected an inline table like `{{ id = 1, path = \"…\" }}`, found `{text}`"
        ));
    };
    let mut id: Option<i64> = None;
    let mut path: Option<String> = None;
    let mut retired: Option<bool> = None;
    for field in sal_d01_split_fields(inner, at)? {
        let Some(eq) = field.find('=') else {
            return Err(format!(
                "{at}malformed field `{field}` (expected `key = value`)"
            ));
        };
        let key = field[..eq].trim();
        let value = field[eq + 1..].trim();
        match key {
            "id" => {
                if id.is_some() {
                    return Err(format!("{at}`id` appears twice in one entry"));
                }
                if value.is_empty() || !value.bytes().all(|b| b.is_ascii_digit()) {
                    return Err(format!("{at}`id` must be a whole number, found `{value}`"));
                }
                let parsed = value
                    .parse::<i64>()
                    .map_err(|_| format!("{at}`id` value `{value}` is out of range"))?;
                if parsed < 1 {
                    return Err(format!("{at}`id` is {parsed}, but asset ids start at 1"));
                }
                id = Some(parsed);
            }
            "path" => {
                if path.is_some() {
                    return Err(format!("{at}`path` appears twice in one entry"));
                }
                path = Some(sal_d01_parse_quoted(value, at)?);
            }
            "retired" => {
                if retired.is_some() {
                    return Err(format!("{at}`retired` appears twice in one entry"));
                }
                retired = Some(match value {
                    "true" => true,
                    "false" => false,
                    _ => {
                        return Err(format!(
                            "{at}`retired` must be true or false, found `{value}`"
                        ));
                    }
                });
            }
            other => {
                return Err(format!(
                    "{at}unknown key `{other}` in an entry (expected id, path or retired)"
                ));
            }
        }
    }
    Ok(SalD01LockEntry {
        id: id.ok_or_else(|| format!("{at}entry has no `id = …`"))?,
        path: path.ok_or_else(|| format!("{at}entry has no `path = \"…\"`"))?,
        retired: retired.unwrap_or(false),
    })
}

/// Splits an inline table body on commas that are not inside a quoted path.
fn sal_d01_split_fields<'a>(inner: &'a str, at: &str) -> Result<Vec<&'a str>, String> {
    let mut fields = Vec::new();
    let mut start = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    for (index, ch) in inner.char_indices() {
        if in_string {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }
        match ch {
            '"' => in_string = true,
            ',' => {
                fields.push(inner[start..index].trim());
                start = index + 1;
            }
            _ => {}
        }
    }
    if in_string {
        return Err(format!("{at}unterminated quoted path"));
    }
    let tail = inner[start..].trim();
    if !tail.is_empty() {
        fields.push(tail);
    }
    Ok(fields)
}

/// Unquotes a lock `path` value: a `"`-quoted string whose only escapes
/// are `\"` and `\\`, with nothing after the closing quote.
fn sal_d01_parse_quoted(value: &str, at: &str) -> Result<String, String> {
    let chars: Vec<(usize, char)> = value.char_indices().collect();
    let Some((_, '"')) = chars.first() else {
        return Err(format!(
            "{at}`path` must be a quoted path like `\"meshes/x.brf\"`, found `{value}`"
        ));
    };
    let mut out = String::new();
    let mut index = 1usize;
    while index < chars.len() {
        let (byte_at, ch) = chars[index];
        match ch {
            '\\' => {
                let Some((_, next)) = chars.get(index + 1) else {
                    return Err(format!("{at}unterminated quoted path `{value}`"));
                };
                match next {
                    '"' => out.push('"'),
                    '\\' => out.push('\\'),
                    other => {
                        return Err(format!(
                            "{at}unsupported escape `\\{other}` in path `{value}`"
                        ));
                    }
                }
                index += 2;
            }
            '"' => {
                if value[byte_at + 1..].trim().is_empty() {
                    return Ok(out);
                }
                return Err(format!("{at}trailing characters after path `{value}`"));
            }
            c if c.is_control() => {
                return Err(format!("{at}control character in path `{value}`"));
            }
            c => {
                out.push(c);
                index += 1;
            }
        }
    }
    Err(format!("{at}unterminated quoted path `{value}`"))
}

/// Loads `<root>/assets.lock`: a missing file is an empty lock (the
/// missing-after-a-prior-build refusal is the caller's policy, as with
/// `slots.lock`); unreadable or malformed text is an error — never a
/// fresh lock that would renumber every asset.
#[allow(dead_code)] // SAL-D01: wired by the integrator into the build
pub fn sal_d01_load_lock(root: &Path) -> Result<SalD01AssetsLock, String> {
    match fs::read_to_string(root.join(SAL_D01_ASSETS_LOCK_FILE)) {
        Ok(text) => SalD01AssetsLock::sal_d01_parse(&text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            Ok(SalD01AssetsLock::default())
        }
        Err(_) => Err(format!(
            "assets.lock: cannot read {SAL_D01_ASSETS_LOCK_FILE} (no absolute path kept)"
        )),
    }
}

/// Writes `<root>/assets.lock` beside the file, then renames it into
/// place, so a failed write never leaves a half-written lock. Refuses
/// (changing nothing) when the beside file `assets.lock.new` already
/// exists — it may be another run's pending lock.
#[allow(dead_code)] // SAL-D01: wired by the integrator into the build
pub fn sal_d01_store_lock(root: &Path, lock: &SalD01AssetsLock) -> Result<(), String> {
    let target = root.join(SAL_D01_ASSETS_LOCK_FILE);
    let beside = root.join(format!("{SAL_D01_ASSETS_LOCK_FILE}.new"));
    if beside.exists() {
        return Err(format!(
            "assets.lock: {SAL_D01_ASSETS_LOCK_FILE}.new already exists; refusing to \
             overwrite it (another run may be writing) — the lock was not changed"
        ));
    }
    fs::write(&beside, lock.sal_d01_to_text()).map_err(|_| {
        format!("assets.lock: cannot write {SAL_D01_ASSETS_LOCK_FILE}.new beside the lock")
    })?;
    if let Err(error) = fs::rename(&beside, &target) {
        let _ = fs::remove_file(&beside);
        return Err(format!("assets.lock: cannot install the new lock: {error}"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    fn temp_project(name: &str) -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let root =
            std::env::temp_dir().join(format!("uw-assets-test-{name}-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("assets")).unwrap();
        root
    }

    fn write(root: &Path, rel: &str, bytes: &[u8]) {
        let path = root.join("assets").join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, bytes).unwrap();
    }

    fn rels(report: &AssetsReport) -> Vec<&str> {
        report.entries.iter().map(|e| e.rel.as_str()).collect()
    }

    // -- minimal BRF writer (own fixture, pattern from the `uw_studio` brf
    //    tests read-only: tag/u32-prefixed sections, one-triangle Warband
    //    mesh) --

    struct W(Vec<u8>);

    impl W {
        fn new() -> Self {
            W(Vec::new())
        }
        fn tag(&mut self, s: &str) {
            self.u32(s.len() as u32);
            self.0.extend_from_slice(s.as_bytes());
        }
        fn u32(&mut self, v: u32) {
            self.0.extend_from_slice(&v.to_le_bytes());
        }
        fn i32(&mut self, v: i32) {
            self.0.extend_from_slice(&v.to_le_bytes());
        }
        fn f32(&mut self, v: f32) {
            self.0.extend_from_slice(&v.to_le_bytes());
        }
        fn vec3(&mut self, v: [f32; 3]) {
            for c in v {
                self.f32(c);
            }
        }
        fn done(self) -> Vec<u8> {
            self.0
        }
    }

    /// Smallest valid Warband BRF: rfver 1, one material (`uw_assets_mat`),
    /// one one-triangle mesh (`uw_assets_mesh`). Valid for
    /// `uw_studio::brf::parse_brf` once the dependency is wired.
    fn mini_brf() -> Vec<u8> {
        const WARBAND_FORMAT: u32 = 0x2_0000; // uw_studio::brf::MESH_FLAG_WARBAND_FORMAT
        let mut w = W::new();
        w.tag("rfver");
        w.u32(1);
        w.tag("material");
        w.u32(1);
        w.tag("uw_assets_mat");
        w.u32(0); // flags
        w.tag("uw_assets_shader");
        w.tag("uw_assets_diffuse");
        w.tag("");
        w.tag("");
        w.tag("");
        w.tag("");
        w.f32(12.5); // specular coeff
        w.f32(0.25);
        w.f32(0.5);
        w.f32(0.75); // specular color
        w.tag("mesh");
        w.u32(1);
        w.tag("uw_assets_mesh");
        w.u32(WARBAND_FORMAT);
        w.tag("uw_assets_mat");
        w.u32(3); // positions
        w.vec3([0.0, 0.0, 0.0]);
        w.vec3([2.0, 0.0, 0.0]);
        w.vec3([0.0, 3.0, 0.0]);
        w.u32(0); // bone groups
        w.u32(0); // extra frames
        w.u32(3); // vertices
        for i in 0..3 {
            w.i32(i);
            w.u32(0xFFFF_FFFF);
            w.vec3([0.0, 0.0, 1.0]);
            w.f32(0.0);
            w.f32(0.0);
        }
        w.i32(1); // triangles
        w.i32(0);
        w.i32(1);
        w.i32(2);
        w.tag("end");
        w.done()
    }

    #[test]
    fn classify_by_extension_case_insensitive() {
        let cases = [
            ("x.brf", AssetKind::Brf),
            ("X.BRF", AssetKind::Brf),
            ("x.dds", AssetKind::Texture),
            ("x.png", AssetKind::Texture),
            ("x.jpg", AssetKind::Texture),
            ("x.jpeg", AssetKind::Texture),
            ("x.tga", AssetKind::Texture),
            ("x.DDS", AssetKind::Texture),
            ("x.ogg", AssetKind::Audio),
            ("x.wav", AssetKind::Audio),
            ("x.mp3", AssetKind::Audio),
            ("x.MP3", AssetKind::Audio),
            ("x.milkshape", AssetKind::Other),
            ("x.sco", AssetKind::Other),
            ("x.xyz", AssetKind::Other),
            ("noext", AssetKind::Other),
        ];
        for (name, want) in cases {
            assert_eq!(classify(Path::new(name)), want, "{name}");
        }
    }

    #[test]
    fn missing_assets_folder_is_empty_report_not_error() {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let root =
            std::env::temp_dir().join(format!("uw-assets-missing-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();

        let report = scan_assets(&root);
        assert!(report.entries.is_empty());
        assert!(report.counts.is_empty());
        assert_eq!(report.total_bytes, 0);
        assert_eq!(report.total(), 0);
        assert!(render(&report).contains("assets: 0 file(s), 0 byte(s)"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn classification_counts_sizes_and_render() {
        let root = temp_project("classify");
        write(&root, "tex/wood.dds", b"dds!");
        write(&root, "tex/icon.PNG", b"pngdata");
        write(&root, "photo.jpg", b"jpg");
        write(&root, "alpha.tga", b"tga!");
        write(&root, "snd/clack.ogg", b"ogg");
        write(&root, "snd/horn.wav", b"wavwav");
        write(&root, "snd/theme.mp3", b"mp3");
        write(&root, "model.milkshape", b"milk");
        write(&root, "scene.sco", b"sco!");
        write(&root, "notes.txt", b"hi");
        write(&root, "noext", b"!");

        let report = scan_assets(&root);
        assert_eq!(report.total(), 11);
        assert_eq!(report.counts[&AssetKind::Texture], 4);
        assert_eq!(report.counts[&AssetKind::Audio], 3);
        assert_eq!(report.counts[&AssetKind::Other], 4);
        assert!(!report.counts.contains_key(&AssetKind::Brf));
        let want_bytes: u64 = [4, 7, 3, 4, 3, 6, 3, 4, 4, 2, 1].iter().sum();
        assert_eq!(report.total_bytes, want_bytes);

        let by_rel: BTreeMap<&str, (AssetKind, u64)> = report
            .entries
            .iter()
            .map(|e| (e.rel.as_str(), (e.kind, e.size)))
            .collect();
        assert_eq!(by_rel["tex/wood.dds"], (AssetKind::Texture, 4));
        assert_eq!(by_rel["tex/icon.PNG"], (AssetKind::Texture, 7));
        assert_eq!(by_rel["photo.jpg"], (AssetKind::Texture, 3));
        assert_eq!(by_rel["alpha.tga"], (AssetKind::Texture, 4));
        assert_eq!(by_rel["snd/clack.ogg"], (AssetKind::Audio, 3));
        assert_eq!(by_rel["snd/horn.wav"], (AssetKind::Audio, 6));
        assert_eq!(by_rel["snd/theme.mp3"], (AssetKind::Audio, 3));
        assert_eq!(by_rel["model.milkshape"], (AssetKind::Other, 4));
        assert_eq!(by_rel["scene.sco"], (AssetKind::Other, 4));
        assert_eq!(by_rel["notes.txt"], (AssetKind::Other, 2));
        assert_eq!(by_rel["noext"], (AssetKind::Other, 1));
        for entry in &report.entries {
            assert!(entry.meshes.is_none() && entry.materials.is_none() && entry.error.is_none());
        }

        let text = render(&report);
        assert!(text.contains("assets: 11 file(s)"), "{text}");
        assert!(text.contains("texture: 4"), "{text}");
        assert!(text.contains("audio: 3"), "{text}");
        assert!(text.contains("other: 4"), "{text}");
        assert!(text.contains("model.milkshape (4 bytes) [other]"), "{text}");
        assert!(!text.contains(&root.display().to_string()), "{text}");
        assert_eq!(report.render(), text);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn deterministic_sorted_order_and_sizes() {
        let root = temp_project("order");
        // Created out of order on purpose; the listing must still be sorted.
        write(&root, "z/last.txt", b"zz");
        write(&root, "a/first.dds", b"a");
        write(&root, "middle.ogg", b"mmm");
        write(&root, "a/second.png", b"pp");

        let first = scan_assets(&root);
        let second = scan_assets(&root);
        assert_eq!(first, second);
        assert_eq!(
            rels(&first),
            ["a/first.dds", "a/second.png", "middle.ogg", "z/last.txt"]
        );
        let sizes: Vec<u64> = first.entries.iter().map(|e| e.size).collect();
        assert_eq!(sizes, [1, 2, 3, 2]);

        // Passing the assets folder itself scans the same listing.
        let direct = scan_assets(&root.join("assets"));
        assert_eq!(direct, first);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn brf_fixture_entry_pending_dep() {
        // Until the integrator wires `uw_studio` (wave 10; see module doc),
        // a .brf entry is classified and sized, with the names seam reporting
        // not-wired. After wiring, flip the assertions below: meshes must be
        // Some(["uw_assets_mesh"]) and materials Some(["uw_assets_mat"]).
        let root = temp_project("brf");
        let bytes = mini_brf();
        write(&root, "props/thing.brf", &bytes);

        let report = scan_assets(&root);
        assert_eq!(report.total(), 1);
        assert_eq!(report.counts[&AssetKind::Brf], 1);
        let entry = &report.entries[0];
        assert_eq!(entry.rel, "props/thing.brf");
        assert_eq!(entry.kind, AssetKind::Brf);
        assert_eq!(entry.size, bytes.len() as u64);
        assert_eq!(
            entry.meshes,
            Some(vec!["uw_assets_mesh".to_string()]),
            "{entry:?}"
        );
        assert_eq!(
            entry.materials,
            Some(vec!["uw_assets_mat".to_string()]),
            "{entry:?}"
        );
        assert!(entry.error.is_none(), "{entry:?}");

        let text = render(&report);
        assert!(text.contains("props/thing.brf"), "{text}");
        assert!(text.contains("[brf]"), "{text}");
        assert!(!text.contains(&root.display().to_string()), "{text}");
        let _ = fs::remove_dir_all(&root);
    }

    // -- SAL-D01: assets.lock + name validation --

    fn sal_d01_entry(
        rel: &str,
        kind: AssetKind,
        meshes: Option<Vec<String>>,
        materials: Option<Vec<String>>,
    ) -> AssetEntry {
        AssetEntry {
            rel: rel.to_string(),
            kind,
            size: 1,
            meshes,
            materials,
            error: None,
        }
    }

    fn sal_d01_report(entries: Vec<AssetEntry>) -> AssetsReport {
        let mut counts: BTreeMap<AssetKind, usize> = BTreeMap::new();
        for entry in &entries {
            *counts.entry(entry.kind).or_insert(0) += 1;
        }
        AssetsReport {
            entries,
            counts,
            total_bytes: 1,
        }
    }

    #[test]
    fn sal_d01_name_validation_is_exact_no_lowercasing_or_clamp() {
        for good in ["kendi_kilicim", "a", "_kilic", "kilic2", "a0_", "x"] {
            assert!(sal_d01_validate_asset_name(good).is_ok(), "{good}");
        }
        for bad in [
            "", "Kilic", "kiliC", "kili-c", "kili.c", "kili c", "2kilic", "-x", "kılıç", "a/b",
        ] {
            let err = sal_d01_validate_asset_name(bad).expect_err(bad);
            assert!(err.starts_with("assets: "), "{err} <- {bad}");
            if !bad.is_empty() {
                assert!(err.contains(bad), "{err} <- {bad}");
            }
        }
        // Nothing is "fixed" into validity: the uppercase name is refused,
        // not accepted in a lowercased form.
        assert!(sal_d01_validate_asset_name("KILIC").is_err());
    }

    #[test]
    fn sal_d01_in_memory_report_numbers_are_stable_under_shuffle() {
        // Independent of the filesystem/scan: a hand-built report. Ids are
        // allocated in sorted (kind, name) order, so input order never
        // renumbers anything, and a second identical grow changes nothing.
        let entries = vec![
            sal_d01_entry("textures/wood.dds", AssetKind::Texture, None, None),
            sal_d01_entry(
                "meshes/kendi_kilicim.brf",
                AssetKind::Brf,
                Some(vec!["uw_assets_mesh".to_string()]),
                Some(vec!["uw_assets_mat".to_string()]),
            ),
            sal_d01_entry("snd/horn.ogg", AssetKind::Audio, None, None),
            sal_d01_entry("notes.txt", AssetKind::Other, None, None),
        ];
        let mut lock = SalD01AssetsLock::sal_d01_new();
        let outcome = sal_d01_grow_lock(&mut lock, &sal_d01_report(entries.clone())).unwrap();
        assert_eq!(outcome.changes.len(), 4, "{:?}", outcome.changes);
        assert!(outcome.warnings.is_empty());
        assert_eq!(lock.sal_d01_id_of("audio", "horn"), Some(1));
        assert_eq!(lock.sal_d01_id_of("brf", "kendi_kilicim"), Some(2));
        assert_eq!(lock.sal_d01_id_of("other", "notes"), Some(3));
        assert_eq!(lock.sal_d01_id_of("texture", "wood"), Some(4));

        let text = lock.sal_d01_to_text();
        assert!(
            text.find("[audio]").unwrap() < text.find("[brf]").unwrap(),
            "{text}"
        );
        assert!(
            text.find("[brf]").unwrap() < text.find("[other]").unwrap(),
            "{text}"
        );
        assert!(
            text.find("[other]").unwrap() < text.find("[texture]").unwrap(),
            "{text}"
        );
        assert!(
            text.contains("kendi_kilicim = { id = 2, path = \"meshes/kendi_kilicim.brf\" }"),
            "{text}"
        );
        let again = SalD01AssetsLock::sal_d01_parse(&text).unwrap();
        assert_eq!(again, lock);
        assert_eq!(again.sal_d01_to_text(), text, "lock text is a fixed point");

        let mut shuffled = entries;
        shuffled.reverse();
        let outcome = sal_d01_grow_lock(&mut lock, &sal_d01_report(shuffled)).unwrap();
        assert!(outcome.changes.is_empty(), "{:?}", outcome.changes);
        assert!(outcome.warnings.is_empty());
        assert_eq!(lock.sal_d01_to_text(), text);

        // One new asset tops up; every locked number stays.
        let mut grown = sal_d01_report(vec![
            sal_d01_entry("meshes/yeni.brf", AssetKind::Brf, None, None),
            sal_d01_entry("textures/wood.dds", AssetKind::Texture, None, None),
        ]);
        grown.entries.extend(
            sal_d01_report(vec![
                sal_d01_entry(
                    "meshes/kendi_kilicim.brf",
                    AssetKind::Brf,
                    Some(vec!["uw_assets_mesh".to_string()]),
                    Some(vec!["uw_assets_mat".to_string()]),
                ),
                sal_d01_entry("snd/horn.ogg", AssetKind::Audio, None, None),
                sal_d01_entry("notes.txt", AssetKind::Other, None, None),
            ])
            .entries,
        );
        let outcome = sal_d01_grow_lock(&mut lock, &grown).unwrap();
        assert_eq!(outcome.changes.len(), 1, "{:?}", outcome.changes);
        assert_eq!(lock.sal_d01_id_of("brf", "yeni"), Some(5));
        assert_eq!(lock.sal_d01_id_of("brf", "kendi_kilicim"), Some(2));
    }

    #[test]
    fn sal_d01_collision_and_invalid_names_leave_lock_byte_identical() {
        // Data-loss class: a refused grow must not renumber, retire,
        // drop or partly apply anything.
        let mut lock = SalD01AssetsLock::default();
        sal_d01_grow_lock(
            &mut lock,
            &sal_d01_report(vec![sal_d01_entry(
                "textures/wood.dds",
                AssetKind::Texture,
                None,
                None,
            )]),
        )
        .unwrap();
        let before = lock.sal_d01_to_text();

        let colliding = sal_d01_report(vec![
            sal_d01_entry("textures/wood.dds", AssetKind::Texture, None, None),
            sal_d01_entry("icons/wood.png", AssetKind::Texture, None, None),
        ]);
        let err = sal_d01_grow_lock(&mut lock, &colliding).unwrap_err();
        assert!(err.contains("texture.wood"), "{err}");
        assert!(err.contains("textures/wood.dds"), "{err}");
        assert!(err.contains("icons/wood.png"), "{err}");
        assert_eq!(lock.sal_d01_to_text(), before);

        let invalid = sal_d01_report(vec![sal_d01_entry(
            "meshes/Kopek.brf",
            AssetKind::Brf,
            None,
            None,
        )]);
        let err = sal_d01_grow_lock(&mut lock, &invalid).unwrap_err();
        assert!(err.contains("Kopek"), "{err}");
        assert_eq!(lock.sal_d01_to_text(), before);

        let inner_collision = sal_d01_report(vec![
            sal_d01_entry(
                "a/one.brf",
                AssetKind::Brf,
                Some(vec!["ayni_mesh".to_string()]),
                Some(vec!["mat_a".to_string()]),
            ),
            sal_d01_entry(
                "b/two.brf",
                AssetKind::Brf,
                Some(vec!["ayni_mesh".to_string()]),
                Some(vec!["mat_b".to_string()]),
            ),
        ]);
        let err = sal_d01_grow_lock(&mut lock, &inner_collision).unwrap_err();
        assert!(err.contains("mesh name `ayni_mesh` collides"), "{err}");
        assert!(
            err.contains("a/one.brf") && err.contains("b/two.brf"),
            "{err}"
        );
        assert_eq!(lock.sal_d01_to_text(), before);

        // The lock is not poisoned by the refusals: a good grow still works
        // and tops up above the one locked id.
        sal_d01_grow_lock(
            &mut lock,
            &sal_d01_report(vec![
                sal_d01_entry("textures/wood.dds", AssetKind::Texture, None, None),
                sal_d01_entry("textures/stone.dds", AssetKind::Texture, None, None),
            ]),
        )
        .unwrap();
        assert_eq!(lock.sal_d01_id_of("texture", "wood"), Some(1));
        assert_eq!(lock.sal_d01_id_of("texture", "stone"), Some(2));
    }

    #[test]
    fn sal_d01_deleted_asset_retires_never_reuses_id_and_restores() {
        let mut lock = SalD01AssetsLock::default();
        let both = sal_d01_report(vec![
            sal_d01_entry("meshes/eski.brf", AssetKind::Brf, None, None),
            sal_d01_entry("meshes/kilic.brf", AssetKind::Brf, None, None),
        ]);
        sal_d01_grow_lock(&mut lock, &both).unwrap();
        assert_eq!(lock.sal_d01_id_of("brf", "eski"), Some(1));
        assert_eq!(lock.sal_d01_id_of("brf", "kilic"), Some(2));

        let only_kilic = sal_d01_report(vec![sal_d01_entry(
            "meshes/kilic.brf",
            AssetKind::Brf,
            None,
            None,
        )]);
        let outcome = sal_d01_grow_lock(&mut lock, &only_kilic).unwrap();
        assert_eq!(outcome.changes.len(), 1, "{:?}", outcome.changes);
        let eski = lock.sal_d01_get("brf", "eski").unwrap();
        assert!(eski.retired);
        assert_eq!(eski.id, 1);
        assert_eq!(outcome.warnings.len(), 1, "{:?}", outcome.warnings);
        assert!(
            outcome.warnings[0].contains("`brf.eski`"),
            "{}",
            outcome.warnings[0]
        );
        assert!(
            outcome.warnings[0].contains("stays in the lock"),
            "{}",
            outcome.warnings[0]
        );
        assert!(
            lock.sal_d01_to_text()
                .contains("eski = { id = 1, path = \"meshes/eski.brf\", retired = true }"),
            "{}",
            lock.sal_d01_to_text()
        );

        // Already retired: no second change, but the warning repeats.
        let outcome = sal_d01_grow_lock(&mut lock, &only_kilic).unwrap();
        assert!(outcome.changes.is_empty(), "{:?}", outcome.changes);
        assert_eq!(outcome.warnings.len(), 1);

        // A new asset tops up instead of taking the retired id.
        let with_yeni = sal_d01_report(vec![
            sal_d01_entry("meshes/kilic.brf", AssetKind::Brf, None, None),
            sal_d01_entry("meshes/yeni.brf", AssetKind::Brf, None, None),
        ]);
        sal_d01_grow_lock(&mut lock, &with_yeni).unwrap();
        assert_eq!(lock.sal_d01_id_of("brf", "yeni"), Some(3));
        assert_eq!(lock.sal_d01_id_of("brf", "eski"), Some(1));

        // It comes back (from a new folder): same id, path updated, unretired.
        let restored = sal_d01_report(vec![
            sal_d01_entry("props/eski.brf", AssetKind::Brf, None, None),
            sal_d01_entry("meshes/kilic.brf", AssetKind::Brf, None, None),
        ]);
        let outcome = sal_d01_grow_lock(&mut lock, &restored).unwrap();
        let eski = lock.sal_d01_get("brf", "eski").unwrap();
        assert_eq!(eski.id, 1);
        assert_eq!(eski.path, "props/eski.brf");
        assert!(!eski.retired);
        assert!(
            outcome.changes.iter().any(|c| matches!(
                c,
                SalD01LockChange::PathUpdated { name, .. } if name == "eski"
            )),
            "{:?}",
            outcome.changes
        );
        assert!(
            outcome.changes.iter().any(|c| matches!(
                c,
                SalD01LockChange::Restored { name, .. } if name == "eski"
            )),
            "{:?}",
            outcome.changes
        );
        // `yeni` is gone now, so it is the one warning.
        assert_eq!(outcome.warnings.len(), 1, "{:?}", outcome.warnings);
        assert!(
            outcome.warnings[0].contains("`brf.yeni`"),
            "{}",
            outcome.warnings[0]
        );
        assert_eq!(
            SalD01AssetsLock::sal_d01_parse(&lock.sal_d01_to_text()).unwrap(),
            lock
        );
    }

    #[test]
    fn sal_d01_folder_move_keeps_id_and_stem_rename_retires_old_name() {
        let mut lock = SalD01AssetsLock::default();
        sal_d01_grow_lock(
            &mut lock,
            &sal_d01_report(vec![sal_d01_entry(
                "meshes/kilic.brf",
                AssetKind::Brf,
                None,
                None,
            )]),
        )
        .unwrap();

        let outcome = sal_d01_grow_lock(
            &mut lock,
            &sal_d01_report(vec![sal_d01_entry(
                "props/kilic.brf",
                AssetKind::Brf,
                None,
                None,
            )]),
        )
        .unwrap();
        assert_eq!(
            outcome.changes,
            [SalD01LockChange::PathUpdated {
                kind: "brf".to_string(),
                name: "kilic".to_string(),
                id: 1,
                old_path: "meshes/kilic.brf".to_string(),
                new_path: "props/kilic.brf".to_string(),
            }]
        );

        // Renaming the stem retires the old name at its id and starts the
        // new one above it — the save-break is a visible change + warning.
        let outcome = sal_d01_grow_lock(
            &mut lock,
            &sal_d01_report(vec![sal_d01_entry(
                "props/yeni_kilic.brf",
                AssetKind::Brf,
                None,
                None,
            )]),
        )
        .unwrap();
        assert_eq!(outcome.changes.len(), 2, "{:?}", outcome.changes);
        assert_eq!(lock.sal_d01_id_of("brf", "kilic"), Some(1));
        assert!(lock.sal_d01_get("brf", "kilic").unwrap().retired);
        assert_eq!(lock.sal_d01_id_of("brf", "yeni_kilic"), Some(2));
        assert_eq!(outcome.warnings.len(), 1, "{:?}", outcome.warnings);
    }

    #[test]
    fn sal_d01_kind_path_mismatch_is_refused_and_extension_change_grows_cleanly() {
        // A lock line whose section disagrees with its path's extension is
        // refused, and so is a hand-built entry claiming the wrong kind —
        // neither is silently reinterpreted.
        let err = SalD01AssetsLock::sal_d01_parse(
            "[texture]\nwood = { id = 1, path = \"textures/wood.txt\" }\n",
        )
        .unwrap_err();
        assert!(
            err.contains("but path `textures/wood.txt` is a other file"),
            "{err}"
        );

        let mut lock = SalD01AssetsLock::default();
        let before = lock.sal_d01_to_text();
        let err = sal_d01_grow_lock(
            &mut lock,
            &sal_d01_report(vec![sal_d01_entry(
                "textures/wood.txt",
                AssetKind::Texture,
                None,
                None,
            )]),
        )
        .unwrap_err();
        assert!(err.contains("classified other"), "{err}");
        assert_eq!(lock.sal_d01_to_text(), before);

        // But a real extension change (wood.dds -> wood.txt on disk) grows
        // cleanly: the texture identity retires at its path and the new
        // `other` identity starts above it at its own path.
        sal_d01_grow_lock(
            &mut lock,
            &sal_d01_report(vec![sal_d01_entry(
                "textures/wood.dds",
                AssetKind::Texture,
                None,
                None,
            )]),
        )
        .unwrap();
        let outcome = sal_d01_grow_lock(
            &mut lock,
            &sal_d01_report(vec![sal_d01_entry(
                "textures/wood.txt",
                AssetKind::Other,
                None,
                None,
            )]),
        )
        .unwrap();
        assert_eq!(lock.sal_d01_id_of("texture", "wood"), Some(1));
        assert!(lock.sal_d01_get("texture", "wood").unwrap().retired);
        assert_eq!(lock.sal_d01_id_of("other", "wood"), Some(2));
        assert_eq!(outcome.warnings.len(), 1, "{:?}", outcome.warnings);
        assert_eq!(
            SalD01AssetsLock::sal_d01_parse(&lock.sal_d01_to_text()).unwrap(),
            lock
        );
    }

    #[test]
    fn sal_d01_bad_lock_text_is_refused() {
        let cases = [
            // duplicate id
            "[brf]\naaa = { id = 1, path = \"a/aaa.brf\" }\nbbb = { id = 1, path = \"b/bbb.brf\" }\n",
            // duplicate key
            "[brf]\naaa = { id = 1, path = \"a/aaa.brf\" }\naaa = { id = 2, path = \"b/aaa.brf\" }\n",
            // duplicate path under two names
            "[brf]\naaa = { id = 1, path = \"a/x.brf\" }\nbbb = { id = 2, path = \"a/x.brf\" }\n",
            // invalid (uppercase) locked name
            "[texture]\nWood = { id = 1, path = \"textures/Wood.dds\" }\n",
            // id below 1, non-number id, missing id / path, unknown key
            "[brf]\naaa = { id = 0, path = \"a/aaa.brf\" }\n",
            "[brf]\naaa = { id = \"1\", path = \"a/aaa.brf\" }\n",
            "[brf]\naaa = { path = \"a/aaa.brf\" }\n",
            "[brf]\naaa = { id = 1 }\n",
            "[brf]\naaa = { id = 1, path = \"a/aaa.brf\", extra = 1 }\n",
            "[brf]\naaa = { id = 1, id = 2, path = \"a/aaa.brf\" }\n",
            "[brf]\naaa = { id = 1, path = \"a/aaa.brf\", retired = 1 }\n",
            // unterminated / badly escaped path
            "[brf]\naaa = { id = 1, path = \"a/aaa.brf }\n",
            "[brf]\naaa = { id = 1, path = \"a\\naaa.brf\" }\n",
            // unknown and repeated sections, line outside a section, junk
            "[mesh]\naaa = { id = 1, path = \"a/aaa.brf\" }\n",
            "[brf]\naaa = { id = 1, path = \"a/aaa.brf\" }\n[brf]\nbbb = { id = 2, path = \"b/bbb.brf\" }\n",
            "aaa = { id = 1, path = \"a/aaa.brf\" }\n",
            "[brf]\nnot a lock line\n",
        ];
        for text in cases {
            let err = SalD01AssetsLock::sal_d01_parse(text).expect_err(text);
            assert!(err.starts_with("assets.lock"), "{err} <- {text}");
        }
        assert_eq!(
            SalD01AssetsLock::sal_d01_parse("").unwrap(),
            SalD01AssetsLock::default()
        );
        assert_eq!(
            SalD01AssetsLock::sal_d01_parse(SAL_D01_LOCK_HEADER).unwrap(),
            SalD01AssetsLock::default()
        );
    }

    #[test]
    fn sal_d01_fs_scan_grow_store_load_round_trip_and_retire() {
        let root = temp_project("sal_d01");
        write(&root, "meshes/kilic.brf", &mini_brf());
        write(&root, "textures/wood.dds", b"dds!");
        write(&root, "notes.txt", b"hi");

        // A missing lock file loads as empty (no renumbering risk taken yet:
        // the caller decides the missing-after-build policy).
        let mut lock = sal_d01_load_lock(&root).unwrap();
        assert_eq!(lock, SalD01AssetsLock::default());

        let report = scan_assets(&root);
        let outcome = sal_d01_grow_lock(&mut lock, &report).unwrap();
        assert_eq!(outcome.changes.len(), 3, "{:?}", outcome.changes);
        assert_eq!(lock.sal_d01_id_of("brf", "kilic"), Some(1));
        assert_eq!(lock.sal_d01_id_of("other", "notes"), Some(2));
        assert_eq!(lock.sal_d01_id_of("texture", "wood"), Some(3));

        sal_d01_store_lock(&root, &lock).unwrap();
        let on_disk = fs::read_to_string(root.join(SAL_D01_ASSETS_LOCK_FILE)).unwrap();
        assert_eq!(on_disk, lock.sal_d01_to_text());
        assert_eq!(sal_d01_load_lock(&root).unwrap(), lock);

        // Deleting a file retires it in the lock (with a warning), never
        // removes its line or frees its id.
        fs::remove_file(root.join("assets/textures/wood.dds")).unwrap();
        let report = scan_assets(&root);
        let outcome = sal_d01_grow_lock(&mut lock, &report).unwrap();
        assert_eq!(outcome.warnings.len(), 1, "{:?}", outcome.warnings);
        assert!(
            outcome.warnings[0].contains("`texture.wood`"),
            "{}",
            outcome.warnings[0]
        );
        sal_d01_store_lock(&root, &lock).unwrap();
        let reloaded = sal_d01_load_lock(&root).unwrap();
        assert_eq!(reloaded, lock);
        assert!(reloaded.sal_d01_get("texture", "wood").unwrap().retired);
        assert_eq!(reloaded.sal_d01_id_of("texture", "wood"), Some(3));

        // A pending beside-file is never overwritten, and the installed
        // lock stays byte-identical.
        let installed = fs::read_to_string(root.join(SAL_D01_ASSETS_LOCK_FILE)).unwrap();
        fs::write(root.join("assets.lock.new"), "pending").unwrap();
        let err = sal_d01_store_lock(&root, &lock).unwrap_err();
        assert!(err.contains("already exists"), "{err}");
        assert_eq!(
            fs::read_to_string(root.join(SAL_D01_ASSETS_LOCK_FILE)).unwrap(),
            installed
        );
        assert_eq!(
            fs::read_to_string(root.join("assets.lock.new")).unwrap(),
            "pending"
        );
        let _ = fs::remove_dir_all(&root);
    }
}
