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

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    fn temp_project(name: &str) -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir()
            .join(format!("uw-assets-test-{name}-{}-{n}", std::process::id()));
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
        let root = std::env::temp_dir()
            .join(format!("uw-assets-missing-{}-{n}", std::process::id()));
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
}
