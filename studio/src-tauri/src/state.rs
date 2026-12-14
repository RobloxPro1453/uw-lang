//! Shared app state (cached decompile mod).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use tauri::State;

// ---------------------------------------------------------------------------
// Shared state
// ---------------------------------------------------------------------------

pub(crate) struct AppState {
    pub(crate) loaded: Mutex<Option<uw_studio::storage::LoadedMod>>,
    /// Cross-call cache of materials parsed out of sibling `.brf` files
    /// (lane W7-8; see the BRF section of `commands.rs`). Held here so the
    /// summary and every mesh-detail call in one app session share it
    /// instead of re-parsing the same siblings.
    pub(crate) brf_sibling_materials: BrfMaterialCache,
    /// Cross-call cache of whole parsed origin `.brf` files (lane W8-39;
    /// see the BRF section of `commands.rs`). Held here so a summary and
    /// every mesh-detail call for the same file in one app session share
    /// one parse of the origin itself (the sibling cache above covers
    /// only the *other* files in the folder).
    pub(crate) brf_origin_files: BrfOriginCache,
}

impl Default for AppState {
    fn default() -> Self {
        AppState {
            loaded: Mutex::new(None),
            brf_sibling_materials: BrfMaterialCache::new(),
            brf_origin_files: BrfOriginCache::new(),
        }
    }
}

pub(crate) fn lock_loaded<'a>(
    state: &'a State<'_, AppState>,
) -> Result<std::sync::MutexGuard<'a, Option<uw_studio::storage::LoadedMod>>, String> {
    state
        .loaded
        .lock()
        .map_err(|e| format!("internal state lock poisoned: {e}"))
}

// ---------------------------------------------------------------------------
// BRF sibling-material cache (lane W7-8)
// ---------------------------------------------------------------------------

/// Identity of one cached sibling parse: the folder and file it came from
/// plus the fingerprint observed when the file was parsed. A later call
/// only hits when it stats the sibling and rebuilds this exact key, so a
/// file rewritten in place (new size and/or new mtime) misses and is
/// re-parsed; the stale entry is then replaced by `put`.
/// Known limit: an in-place rewrite that preserves both size and mtime
/// (same-length edit within the filesystem's mtime granularity) is not
/// detected — that is the accepted cost of a stat-only key (no hashing,
/// which would mean reading the file the cache exists to avoid reading).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct BrfSiblingCacheKey {
    pub(crate) dir: PathBuf,
    pub(crate) sibling: PathBuf,
    pub(crate) mtime: SystemTime,
    pub(crate) size: u64,
}

/// Upper bound on cached sibling files. The map holds materials only (no
/// meshes/vertices), so entries are small; the bound exists so a long
/// session browsing many folders cannot grow it without limit. Overflow
/// policy is deliberately crude — clear everything, then insert — because
/// a wrong eviction here only costs a re-parse, never correctness.
pub(crate) const BRF_MATERIAL_CACHE_MAX_ENTRIES: usize = 512;

/// Parsed materials of one sibling `.brf`, by material name (first entry
/// wins on duplicate names, matching `BrfFile::material`). A sibling that
/// parsed successfully but carries no materials is cached as an empty
/// map: "known to have none" is a hit, unlike a parse failure.
pub(crate) type BrfSiblingMaterials = BTreeMap<String, uw_studio::brf::BrfMaterial>;

/// Cross-call sibling-material cache. Failures are never stored (no
/// negative caching, no TTL): a sibling that fails to parse is retried on
/// the next call, exactly as before the cache existed, so a fixed file is
/// picked up immediately and its warning repeats identically. A poisoned
/// lock degrades to always-miss/no-store instead of failing the command.
#[derive(Clone)]
pub(crate) struct BrfMaterialCache {
    entries: Arc<Mutex<BTreeMap<BrfSiblingCacheKey, BrfSiblingMaterials>>>,
}

impl BrfMaterialCache {
    pub(crate) fn new() -> Self {
        BrfMaterialCache {
            entries: Arc::new(Mutex::new(BTreeMap::new())),
        }
    }

    /// Materials cached under exactly `key`, cloned out. `None` on a miss
    /// (unknown file, changed size/mtime, or poisoned lock).
    pub(crate) fn get(&self, key: &BrfSiblingCacheKey) -> Option<BrfSiblingMaterials> {
        let entries = self.entries.lock().ok()?;
        entries.get(key).cloned()
    }

    /// Store `materials` under `key`, dropping any stale entry for the
    /// same (dir, sibling) under a different fingerprint first.
    pub(crate) fn put(&self, key: BrfSiblingCacheKey, materials: BrfSiblingMaterials) {
        let Ok(mut entries) = self.entries.lock() else {
            return;
        };
        entries.retain(|k, _| !(k.dir == key.dir && k.sibling == key.sibling));
        if entries.len() >= BRF_MATERIAL_CACHE_MAX_ENTRIES {
            entries.clear();
        }
        entries.insert(key, materials);
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.entries.lock().map(|e| e.len()).unwrap_or(0)
    }
}

// ---------------------------------------------------------------------------
// BRF origin-file cache (lane W8-39)
// ---------------------------------------------------------------------------

/// Identity of one cached origin parse: the canonical file path plus the
/// fingerprint observed when the file was parsed. Same stat-only contract
/// as [`BrfSiblingCacheKey`]: a later call hits only when it rebuilds this
/// exact key, so an in-place rewrite with a new size and/or mtime misses;
/// a same-size rewrite inside the filesystem's mtime granularity is not
/// detected (accepted cost of not hashing — hashing means reading the
/// file the cache exists to avoid reading).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct BrfOriginCacheKey {
    pub(crate) path: PathBuf,
    pub(crate) mtime: SystemTime,
    pub(crate) size: u64,
}

/// Entry-count bound on cached origin files (see the memory note on
/// [`BrfOriginCache`]). Overflow policy is the sibling cache's crude
/// clear-everything-then-insert: a wrong eviction costs one re-parse,
/// never correctness, so there is deliberately no LRU.
pub(crate) const BRF_ORIGIN_CACHE_MAX_ENTRIES: usize = 4;

/// Total on-disk bytes retained across all cached origin files. This —
/// not the entry count alone — is the real memory bound, because one
/// entry can be a file anywhere up to the 256 MB parse cap.
pub(crate) const BRF_ORIGIN_CACHE_MAX_TOTAL_BYTES: u64 = 128 * 1024 * 1024;

/// Cross-call origin-file cache: whole parsed `BrfFile`s behind `Arc`.
///
/// Choice recorded (lane W8-39): cache the *whole* parsed file rather
/// than a summary-shaped extract (material map + mesh names/counts +
/// warnings with the geometry stripped). A `BrfFile`'s bulk is mesh
/// geometry — positions and triangles cost the same 12 bytes parsed as
/// on disk, vertices expand somewhat (the parsed record is wider than
/// the on-disk one) — so a parsed file is roughly proportional to its
/// on-disk size (estimate: at most ~2× for mesh-heavy files). Keeping
/// the whole `Arc<BrfFile>` lets the summary *and* every mesh-detail
/// call share one parse with zero DTO-shape duplication: a stripped
/// summary copy would still leave mesh detail re-parsing the origin,
/// and every future field the summary DTO gains would have to be
/// mirrored into the extract or silently go stale.
///
/// Memory bound: at most [`BRF_ORIGIN_CACHE_MAX_ENTRIES`] entries AND at
/// most [`BRF_ORIGIN_CACHE_MAX_TOTAL_BYTES`] of on-disk size retained —
/// whichever overflows first clears everything, then inserts (same
/// no-LRU policy as the sibling cache). Estimated worst-case retained
/// parsed memory is therefore on the order of 2 × 128 MiB, not
/// 4 × 256 MiB. A single origin larger than the total cap (still under
/// the 256 MiB parse cap) is parsed and served normally but never
/// retained. Entries live until an overflow clear or app exit (no
/// TTL); an `Arc` handed to an in-flight call may briefly outlive a
/// clear, bounded by that call's duration.
///
/// Failures are never stored (no negative caching): a file that fails
/// to parse is retried on the next call, exactly as before the cache
/// existed. A poisoned lock degrades to always-miss/no-store instead
/// of failing the command.
#[derive(Clone)]
pub(crate) struct BrfOriginCache {
    entries: Arc<Mutex<BTreeMap<BrfOriginCacheKey, Arc<uw_studio::brf::BrfFile>>>>,
}

impl BrfOriginCache {
    pub(crate) fn new() -> Self {
        BrfOriginCache {
            entries: Arc::new(Mutex::new(BTreeMap::new())),
        }
    }

    /// Parsed origin cached under exactly `key`. `None` on a miss
    /// (unknown file, changed size/mtime, or poisoned lock).
    pub(crate) fn get(&self, key: &BrfOriginCacheKey) -> Option<Arc<uw_studio::brf::BrfFile>> {
        let entries = self.entries.lock().ok()?;
        entries.get(key).cloned()
    }

    /// Store `file` under `key`, dropping any stale entry for the same
    /// path under a different fingerprint first. A file whose on-disk
    /// size alone exceeds the total cap is not retained (checked before
    /// the running total, so the total addition cannot overflow: every
    /// stored entry passed the same guard). Overflow of either bound
    /// clears all entries, then inserts.
    pub(crate) fn put(&self, key: BrfOriginCacheKey, file: Arc<uw_studio::brf::BrfFile>) {
        let Ok(mut entries) = self.entries.lock() else {
            return;
        };
        entries.retain(|k, _| k.path != key.path);
        if key.size > BRF_ORIGIN_CACHE_MAX_TOTAL_BYTES {
            return;
        }
        let total: u64 = entries.keys().map(|k| k.size).sum();
        if entries.len() >= BRF_ORIGIN_CACHE_MAX_ENTRIES
            || total + key.size > BRF_ORIGIN_CACHE_MAX_TOTAL_BYTES
        {
            entries.clear();
        }
        entries.insert(key, file);
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.entries.lock().map(|e| e.len()).unwrap_or(0)
    }
}

#[cfg(test)]
mod brf_material_cache_tests {
    use super::*;
    use std::time::Duration;

    fn key(size: u64, mtime_secs: u64, file: &str) -> BrfSiblingCacheKey {
        BrfSiblingCacheKey {
            dir: PathBuf::from(r"C:\game\Resource"),
            sibling: PathBuf::from(r"C:\game\Resource").join(file),
            mtime: SystemTime::UNIX_EPOCH + Duration::from_secs(mtime_secs),
            size,
        }
    }

    fn material(name: &str) -> uw_studio::brf::BrfMaterial {
        uw_studio::brf::BrfMaterial {
            name: name.to_string(),
            flags: 0,
            shader_name: "uw_test_shader".to_string(),
            diffuse_a: "uw_test_diffuse".to_string(),
            diffuse_b: String::new(),
            bump: String::new(),
            environ: String::new(),
            specular: String::new(),
            specular_coeff: 1.0,
            specular_color: [0.0, 0.0, 0.0],
        }
    }

    fn one(name: &str) -> BrfSiblingMaterials {
        BTreeMap::from([(name.to_string(), material(name))])
    }

    #[test]
    fn hit_only_on_exact_key_size_or_mtime_change_misses() {
        let cache = BrfMaterialCache::new();
        let k = key(100, 10, "materials.brf");
        cache.put(k.clone(), one("mat_a"));

        assert!(cache.get(&k).is_some(), "exact key must hit");
        assert_eq!(cache.get(&k).unwrap()["mat_a"].name, "mat_a");
        // Size changed (the guaranteed-detectable rewrite) -> miss.
        assert!(cache.get(&key(101, 10, "materials.brf")).is_none());
        // Only mtime changed -> miss.
        assert!(cache.get(&key(100, 11, "materials.brf")).is_none());
        // Different file or folder -> miss, never a cross-file hit.
        assert!(cache.get(&key(100, 10, "other.brf")).is_none());
        let mut other_dir = key(100, 10, "materials.brf");
        other_dir.dir = PathBuf::from(r"D:\elsewhere\Resource");
        assert!(cache.get(&other_dir).is_none());
    }

    #[test]
    fn empty_materials_are_a_hit_not_a_miss() {
        // A valid sibling with no material section caches as an empty map;
        // `get` must distinguish that from "never parsed".
        let cache = BrfMaterialCache::new();
        let k = key(42, 7, "meshes.brf");
        cache.put(k.clone(), BTreeMap::new());
        let got = cache.get(&k).expect("empty-but-parsed must hit");
        assert!(got.is_empty());
    }

    #[test]
    fn put_replaces_stale_entry_for_same_file() {
        let cache = BrfMaterialCache::new();
        let old = key(100, 10, "materials.brf");
        let new = key(120, 20, "materials.brf");
        cache.put(old.clone(), one("mat_old"));
        cache.put(new.clone(), one("mat_new"));
        assert!(cache.get(&old).is_none(), "stale fingerprint must be gone");
        assert!(cache.get(&new).is_some());
        assert_eq!(
            cache.len(),
            1,
            "one entry per sibling file, not per fingerprint"
        );
    }

    #[test]
    fn overflow_clears_instead_of_growing_past_the_cap() {
        let cache = BrfMaterialCache::new();
        for i in 0..BRF_MATERIAL_CACHE_MAX_ENTRIES {
            cache.put(key(100, 10, &format!("f{i}.brf")), one("m"));
        }
        assert_eq!(cache.len(), BRF_MATERIAL_CACHE_MAX_ENTRIES);
        let extra = key(100, 10, "extra.brf");
        cache.put(extra.clone(), one("m"));
        assert_eq!(cache.len(), 1, "overflow clears all, then inserts");
        assert!(cache.get(&key(100, 10, "f0.brf")).is_none());
        assert!(cache.get(&extra).is_some());
    }
}

#[cfg(test)]
mod brf_origin_cache_tests {
    use super::*;
    use std::time::Duration;

    fn key(size: u64, mtime_secs: u64, file: &str) -> BrfOriginCacheKey {
        BrfOriginCacheKey {
            path: PathBuf::from(r"C:\game\Resource").join(file),
            mtime: SystemTime::UNIX_EPOCH + Duration::from_secs(mtime_secs),
            size,
        }
    }

    /// Distinct `rfver` markers let a test tell cached files apart
    /// without allocating any geometry (keys carry synthetic sizes).
    fn file(rfver: u32) -> Arc<uw_studio::brf::BrfFile> {
        Arc::new(uw_studio::brf::BrfFile {
            rfver: Some(rfver),
            ..Default::default()
        })
    }

    #[test]
    fn hit_only_on_exact_key_size_or_mtime_change_misses() {
        let cache = BrfOriginCache::new();
        let k = key(100, 10, "meshes.brf");
        cache.put(k.clone(), file(1));

        assert_eq!(cache.get(&k).expect("exact key must hit").rfver, Some(1));
        assert!(cache.get(&key(101, 10, "meshes.brf")).is_none());
        assert!(cache.get(&key(100, 11, "meshes.brf")).is_none());
        assert!(cache.get(&key(100, 10, "other.brf")).is_none());
    }

    #[test]
    fn put_replaces_stale_entry_for_same_file() {
        let cache = BrfOriginCache::new();
        let old = key(100, 10, "meshes.brf");
        let new = key(120, 20, "meshes.brf");
        cache.put(old.clone(), file(1));
        cache.put(new.clone(), file(2));
        assert!(cache.get(&old).is_none(), "stale fingerprint must be gone");
        assert_eq!(cache.get(&new).expect("new key hits").rfver, Some(2));
        assert_eq!(cache.len(), 1, "one entry per origin file, not per fingerprint");
    }

    #[test]
    fn entry_count_overflow_clears_instead_of_growing_past_the_cap() {
        let cache = BrfOriginCache::new();
        for i in 0..BRF_ORIGIN_CACHE_MAX_ENTRIES {
            cache.put(key(100, 10, &format!("f{i}.brf")), file(1));
        }
        assert_eq!(cache.len(), BRF_ORIGIN_CACHE_MAX_ENTRIES);
        let extra = key(100, 10, "extra.brf");
        cache.put(extra.clone(), file(9));
        assert_eq!(cache.len(), 1, "overflow clears all, then inserts");
        assert!(cache.get(&key(100, 10, "f0.brf")).is_none());
        assert_eq!(cache.get(&extra).expect("extra hits").rfver, Some(9));
    }

    #[test]
    fn total_bytes_overflow_clears_even_under_the_entry_cap() {
        // Two 80 MiB files fit the entry cap but not the total cap.
        let cache = BrfOriginCache::new();
        let mib = 1024 * 1024;
        let a = key(80 * mib, 10, "a.brf");
        let b = key(80 * mib, 10, "b.brf");
        cache.put(a.clone(), file(1));
        cache.put(b.clone(), file(2));
        assert_eq!(cache.len(), 1, "total-bytes overflow clears all, then inserts");
        assert!(cache.get(&a).is_none());
        assert_eq!(cache.get(&b).expect("b hits").rfver, Some(2));
    }

    #[test]
    fn single_file_over_the_total_cap_is_never_retained() {
        let cache = BrfOriginCache::new();
        let huge = key(BRF_ORIGIN_CACHE_MAX_TOTAL_BYTES + 1, 10, "huge.brf");
        cache.put(huge.clone(), file(1));
        assert_eq!(cache.len(), 0, "over-cap origin must not be retained");
        assert!(cache.get(&huge).is_none());

        // Exactly at the cap is retained (bound is inclusive).
        let at_cap = key(BRF_ORIGIN_CACHE_MAX_TOTAL_BYTES, 10, "atcap.brf");
        cache.put(at_cap.clone(), file(3));
        assert_eq!(cache.len(), 1);
        assert_eq!(cache.get(&at_cap).expect("at-cap hits").rfver, Some(3));
    }
}
