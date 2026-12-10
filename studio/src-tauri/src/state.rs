//! Shared app state (cached decompile mod).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;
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
}

impl Default for AppState {
    fn default() -> Self {
        AppState {
            loaded: Mutex::new(None),
            brf_sibling_materials: BrfMaterialCache::new(),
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
pub(crate) struct BrfMaterialCache {
    entries: Mutex<BTreeMap<BrfSiblingCacheKey, BrfSiblingMaterials>>,
}

impl BrfMaterialCache {
    pub(crate) fn new() -> Self {
        BrfMaterialCache {
            entries: Mutex::new(BTreeMap::new()),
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
