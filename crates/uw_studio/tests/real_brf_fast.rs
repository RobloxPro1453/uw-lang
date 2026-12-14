//! Real-file equivalence sweep: `parse_brf_materials_fast` vs the full
//! `parse_brf` materials map, over every `.brf` the installed game ships.
//!
//! Directory resolution (in priority order):
//! - `UW_BRF_DIR` env var, when set and non-empty: that single directory
//!   (searched recursively).
//! - Otherwise the default Steam install locations of Mount & Blade:
//!   Warband under both `C:\Program Files (x86)\Steam` and
//!   `C:\Program Files\Steam` — `CommonRes`, `Modules\Native\Resource`
//!   and `Modules\Viking Conquest\Resource`. Bases that do not exist are
//!   ignored.
//!
//! Measured on this machine (2026-12-10): CommonRes holds 219 `.brf`
//! files, Viking Conquest's Resource folder 167, and Native's Resource
//! folder ships only a `Readme.txt` (0 `.brf`) — 386 files in total.
//!
//! Cap: at most [`MAX_FILES`] files are compared — the first 400 in
//! sorted-path order. On this machine the whole 386-file corpus fits
//! under the cap, so nothing is truncated.
//!
//! Skip behaviour mirrors `crates/uw_atlas/tests/real_atlas.rs`: when no
//! base directory exists, or no `.brf` file is found under the resolved
//! bases, the test prints `skipped: ...` and returns cleanly.
//!
//! Equality oracle: the full parser's materials, folded into a
//! name → material map with first entry winning on duplicate names — the
//! same fold `BrfFile::material` and the studio sibling-materials cache
//! use. Float fields compare bit-for-bit (`f32::to_bits`).
//!
//! The one documented divergence is expected and reported, not failed:
//! the fast scan never validates vertex `pos_idx` / triangle index
//! ranges, so a file the full parser rejects *solely* for an
//! out-of-range mesh index still yields its materials from the fast scan
//! (see `parse_brf_materials_fast` docs and the synthetic pin
//! `fast_does_not_validate_mesh_indices_documented_gap` in `brf.rs`).
//! Any other divergence — differing maps, a fast-scan error on a file the
//! full parser accepts, or differing error texts — fails the test and is
//! reported by file name.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use uw_studio::brf::{parse_brf, parse_brf_materials_fast, BrfFile, BrfMaterial};

/// Hard cap on compared files: first 400 in sorted-path order.
const MAX_FILES: usize = 400;

/// Default Mount & Blade: Warband install roots (Steam, both Program
/// Files flavours) paired with the resource folders that ship `.brf`.
fn default_bases() -> Vec<PathBuf> {
    let mut bases = Vec::new();
    for root in [
        r"C:\Program Files (x86)\Steam\steamapps\common\MountBlade Warband",
        r"C:\Program Files\Steam\steamapps\common\MountBlade Warband",
    ] {
        for sub in [
            "CommonRes",
            r"Modules\Native\Resource",
            r"Modules\Viking Conquest\Resource",
        ] {
            bases.push(PathBuf::from(root).join(sub));
        }
    }
    bases
}

/// Resolve the directories to sweep. `UW_BRF_DIR` (when set and non-empty)
/// wins and is used alone; otherwise the default locations that exist.
fn resolve_bases() -> Vec<PathBuf> {
    if let Ok(dir) = std::env::var("UW_BRF_DIR") {
        if !dir.trim().is_empty() {
            return vec![PathBuf::from(dir)];
        }
    }
    default_bases()
        .into_iter()
        .filter(|p| p.is_dir())
        .collect()
}

/// Every `.brf` under `base`, recursively (case-insensitive extension).
fn collect_recursive(base: &Path, out: &mut BTreeSet<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(base) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_recursive(&path, out);
        } else if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("brf"))
        {
            out.insert(path);
        }
    }
}

/// The full parser's materials as a first-wins name map — the exact fold
/// sibling resolution uses (`BrfFile::material` finds the first entry).
fn full_materials_map(file: &BrfFile) -> BTreeMap<String, BrfMaterial> {
    let mut map = BTreeMap::new();
    for mat in &file.materials {
        map.entry(mat.name.clone()).or_insert_with(|| mat.clone());
    }
    map
}

/// Bit-exact material equality (floats via `to_bits`, so NaN payloads and
/// signed zeros compare by representation, matching the shared decoder).
fn material_eq(a: &BrfMaterial, b: &BrfMaterial) -> bool {
    a.name == b.name
        && a.flags == b.flags
        && a.shader_name == b.shader_name
        && a.diffuse_a == b.diffuse_a
        && a.diffuse_b == b.diffuse_b
        && a.bump == b.bump
        && a.environ == b.environ
        && a.specular == b.specular
        && a.specular_coeff.to_bits() == b.specular_coeff.to_bits()
        && a.specular_color
            .iter()
            .zip(&b.specular_color)
            .all(|(x, y)| x.to_bits() == y.to_bits())
}

/// Names of the fields on which two same-named materials differ.
fn differing_fields(a: &BrfMaterial, b: &BrfMaterial) -> Vec<&'static str> {
    let mut fields = Vec::new();
    if a.flags != b.flags {
        fields.push("flags");
    }
    if a.shader_name != b.shader_name {
        fields.push("shader_name");
    }
    if a.diffuse_a != b.diffuse_a {
        fields.push("diffuse_a");
    }
    if a.diffuse_b != b.diffuse_b {
        fields.push("diffuse_b");
    }
    if a.bump != b.bump {
        fields.push("bump");
    }
    if a.environ != b.environ {
        fields.push("environ");
    }
    if a.specular != b.specular {
        fields.push("specular");
    }
    if a.specular_coeff.to_bits() != b.specular_coeff.to_bits() {
        fields.push("specular_coeff");
    }
    if a.specular_color
        .iter()
        .zip(&b.specular_color)
        .any(|(x, y)| x.to_bits() != y.to_bits())
    {
        fields.push("specular_color");
    }
    fields
}

/// Human-readable diff between the fast map and the full-parse map:
/// names only on one side, plus same-named materials with differing fields.
fn map_diff(
    fast: &BTreeMap<String, BrfMaterial>,
    full: &BTreeMap<String, BrfMaterial>,
) -> Vec<String> {
    let mut diffs = Vec::new();
    for (name, f) in fast {
        match full.get(name) {
            None => diffs.push(format!("material `{name}` only in fast scan")),
            Some(u) if !material_eq(f, u) => {
                diffs.push(format!(
                    "material `{name}` differs in: {}",
                    differing_fields(f, u).join(", ")
                ));
            }
            _ => {}
        }
    }
    for name in full.keys() {
        if !fast.contains_key(name) {
            diffs.push(format!("material `{name}` only in full parse"));
        }
    }
    diffs
}

#[test]
#[ignore = "heavy: sweeps every .brf on the machine (386 files); run with -- --ignored"]
fn real_brf_fast_matches_full_materials() {
    let bases = resolve_bases();
    if bases.is_empty() {
        eprintln!("skipped: no BRF directory found (UW_BRF_DIR unset and no default Mount & Blade: Warband location exists)");
        return;
    }

    let mut found: BTreeSet<PathBuf> = BTreeSet::new();
    for base in &bases {
        if base.is_dir() {
            collect_recursive(base, &mut found);
        }
    }
    if found.is_empty() {
        eprintln!(
            "skipped: no .brf files under {}",
            bases.iter().map(|b| b.display().to_string()).collect::<Vec<_>>().join(", ")
        );
        return;
    }

    // Sorted-path order (BTreeSet), capped at MAX_FILES.
    let total_found = found.len();
    let files: Vec<PathBuf> = found.into_iter().take(MAX_FILES).collect();
    if total_found > MAX_FILES {
        eprintln!(
            "note: {total_found} .brf files found, comparing first {MAX_FILES} in sorted-path order"
        );
    }

    let mut compared_ok = 0usize; // both parsers Ok, maps identical
    let mut structural_agree = 0usize; // both parsers Err, identical error text
    let mut documented_gap = 0usize; // full Err (index validation only), fast Ok
    let mut mismatches: Vec<String> = Vec::new();

    for path in &files {
        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(e) => {
                mismatches.push(format!("{}: read error: {e}", path.display()));
                continue;
            }
        };
        let display = path.display();
        match (parse_brf(&bytes), parse_brf_materials_fast(&bytes)) {
            (Ok(file), Ok(fast_map)) => {
                let full_map = full_materials_map(&file);
                let diffs = map_diff(&fast_map, &full_map);
                if diffs.is_empty() {
                    compared_ok += 1;
                } else {
                    mismatches.push(format!("{display}: {}", diffs.join("; ")));
                }
            }
            (Err(full_err), Ok(_)) => {
                // The documented intentional gap: only index-range
                // validation is skipped by the fast scan.
                if full_err.contains("pos_idx") || full_err.contains("triangle index") {
                    documented_gap += 1;
                    eprintln!("documented gap (fast skips index validation): {display}: {full_err}");
                } else {
                    mismatches.push(
                        format!("{display}: full parse failed but fast scan ok: {full_err}"),
                    );
                }
            }
            (Ok(_), Err(fast_err)) => {
                mismatches.push(
                    format!("{display}: full parse ok but fast scan failed: {fast_err}"),
                );
            }
            (Err(full_err), Err(fast_err)) => {
                if full_err == fast_err {
                    structural_agree += 1;
                } else {
                    mismatches.push(format!(
                        "{display}: error texts differ\n  full: {full_err}\n  fast: {fast_err}"
                    ));
                }
            }
        }
    }

    eprintln!(
        "real_brf_fast: {total_found} .brf found, {} compared (cap {MAX_FILES}); \
         identical materials: {compared_ok}, identical structural errors: {structural_agree}, \
         documented index-validation gap: {documented_gap}, mismatches: {}",
        files.len(),
        mismatches.len()
    );

    assert!(
        compared_ok + structural_agree > 0,
        "no file could be compared ({} files, {documented_gap} documented-gap, {} mismatches)",
        files.len(),
        mismatches.len()
    );
    assert!(
        mismatches.is_empty(),
        "{} fast-vs-full mismatch(es):\n{}",
        mismatches.len(),
        mismatches.join("\n")
    );
}
