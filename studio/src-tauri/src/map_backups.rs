//! Shared backup store for Map Atelier writes.
//!
//! Layout (approved S14 rule): `<root>/.uw-studio/backups/<tool>/` holds
//! byte-identical copies and a `manifest.json` with SHA-256 checksums. Each
//! original file keeps the last 20 backups. Every write is atomic and verified
//! by reading the file back before the caller is allowed to touch the target.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// Monotonic per-process sequence so backup ids are never reused even when
/// several backups happen in the same UTC second and old ones are pruned.
static BACKUP_SEQ: AtomicU64 = AtomicU64::new(1);

use serde::{Deserialize, Serialize};

pub(crate) const BACKUP_TOOL_MAP: &str = "map";
pub(crate) const MAX_BACKUPS_PER_FILE: usize = 20;
const MANIFEST_NAME: &str = "manifest.json";

/// Lowercase hex SHA-256 of a byte slice (FIPS 180-4, self-contained so the
/// Map Atelier does not depend on test-gated helpers or extra crates).
pub(crate) fn sha256_hex_bytes(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
        0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = Vec::with_capacity(((data.len() + 9 + 63) / 64) * 64);
    msg.extend_from_slice(data);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for (i, slot) in w.iter_mut().take(16).enumerate() {
            *slot = u32::from_be_bytes([
                chunk[4 * i],
                chunk[4 * i + 1],
                chunk[4 * i + 2],
                chunk[4 * i + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        let add = [a, b, c, d, e, f, g, hh];
        for (slot, v) in h.iter_mut().zip(add.iter()) {
            *slot = slot.wrapping_add(*v);
        }
    }
    let mut out = String::with_capacity(64);
    for word in h {
        out.push_str(&format!("{word:08x}"));
    }
    out
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BackupEntry {
    /// File name inside the tool backup folder (also the manifest id).
    pub(crate) id: String,
    /// Project-relative path of the original file, `/` separated.
    pub(crate) original_rel: String,
    /// Logical kind: `map_txt`, `uw`, `map_zones_json`, ...
    pub(crate) kind: String,
    /// UTC timestamp `YYYYMMDD-HHMMSS`.
    pub(crate) created_at: String,
    pub(crate) sha256: String,
    pub(crate) bytes: usize,
    /// `save`, `pre_delete`, `pre_restore`, `zones_corrupt_reset`, ...
    pub(crate) reason: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) vertices: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) faces: Option<usize>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RestoreOut {
    pub(crate) original_rel: String,
    pub(crate) bytes: usize,
    pub(crate) sha256: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) pre_restore_id: Option<String>,
}

fn is_safe_tool(tool: &str) -> bool {
    !tool.is_empty()
        && tool.len() <= 32
        && tool.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

fn is_safe_backup_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 160
        && id != "."
        && id != ".."
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

fn normalize_rel(rel: &str) -> Result<String, String> {
    let norm = rel.trim().replace('\\', "/");
    let norm = norm.trim_start_matches("./");
    if norm.is_empty() {
        return Err("Yedeklenecek dosya yolu boş olamaz.".to_owned());
    }
    if norm.starts_with('/') || norm.contains(':') {
        return Err(format!("Yedeklenecek dosya yolu göreli olmalı: {rel}"));
    }
    for seg in norm.split('/') {
        if seg.is_empty() || seg == "." || seg == ".." {
            return Err(format!("Güvensiz dosya yolu reddedildi: {rel}"));
        }
        if seg.eq_ignore_ascii_case("Module_system 1.171") {
            return Err(format!("Kit klasörü yedek hedefi olarak kullanılamaz: {rel}"));
        }
    }
    Ok(norm.to_owned())
}

/// Resolves `rel` strictly inside the canonical workspace root, rejecting
/// traversal and symlink/junction escapes.
fn resolve_rel_under_root(root: &Path, rel: &str) -> Result<PathBuf, String> {
    if !root.is_dir() {
        return Err(format!("Çalışma alanı klasörü bulunamadı: {}", root.display()));
    }
    let norm = normalize_rel(rel)?;
    let canon_root = fs::canonicalize(root)
        .map_err(|e| format!("Çalışma alanı yolu çözülemedi ({}): {e}", root.display()))?;
    let mut cur = canon_root.clone();
    for seg in norm.split('/') {
        cur.push(seg);
        if let Ok(meta) = fs::symlink_metadata(&cur) {
            if meta.file_type().is_symlink() {
                return Err(format!("Sembolik bağ üzerinden erişim reddedildi: {rel}"));
            }
            let resolved = fs::canonicalize(&cur)
                .map_err(|e| format!("Yol çözülemedi ({rel}): {e}"))?;
            if !resolved.starts_with(&canon_root) {
                return Err(format!("Çalışma alanı dışına çıkan yol reddedildi: {rel}"));
            }
        }
    }
    let mut anc = cur.as_path();
    while !anc.exists() {
        let Some(parent) = anc.parent() else { break };
        anc = parent;
    }
    let canon_anc = fs::canonicalize(anc)
        .map_err(|e| format!("Üst klasör çözülemedi ({rel}): {e}"))?;
    if !canon_anc.starts_with(&canon_root) {
        return Err(format!("Çalışma alanı dışına çıkan yol reddedildi: {rel}"));
    }
    Ok(cur)
}

fn tool_dir(root: &Path, tool: &str, create: bool) -> Result<PathBuf, String> {
    if !is_safe_tool(tool) {
        return Err(format!("Geçersiz yedek aracı adı: '{tool}'."));
    }
    if !root.is_dir() {
        return Err(format!("Çalışma alanı klasörü bulunamadı: {}", root.display()));
    }
    let canon_root = fs::canonicalize(root)
        .map_err(|e| format!("Çalışma alanı yolu çözülemedi ({}): {e}", root.display()))?;
    let dir = canon_root.join(".uw-studio").join("backups").join(tool);
    if create {
        fs::create_dir_all(&dir).map_err(|e| format!("Yedek klasörü oluşturulamadı: {e}"))?;
    }
    if dir.exists() {
        let meta = fs::symlink_metadata(&dir)
            .map_err(|e| format!("Yedek klasörü okunamadı: {e}"))?;
        if meta.file_type().is_symlink() {
            return Err("Yedek klasörü sembolik bağ olamaz.".to_owned());
        }
        let canon = fs::canonicalize(&dir)
            .map_err(|e| format!("Yedek klasörü çözülemedi: {e}"))?;
        if !canon.starts_with(&canon_root) {
            return Err("Yedek klasörü çalışma alanı dışına çıkıyor.".to_owned());
        }
    }
    Ok(dir)
}

fn read_manifest(dir: &Path) -> Result<Vec<BackupEntry>, String> {
    let path = dir.join(MANIFEST_NAME);
    if !path.is_file() {
        return Ok(Vec::new());
    }
    let raw = fs::read_to_string(&path)
        .map_err(|e| format!("Yedek kaydı okunamadı ({}): {e}", path.display()))?;
    let entries: Vec<BackupEntry> = serde_json::from_str(&raw)
        .map_err(|e| format!("Yedek kaydı bozuk ({}): {e}", path.display()))?;
    Ok(entries)
}

fn write_manifest(dir: &Path, entries: &[BackupEntry]) -> Result<(), String> {
    let json = serde_json::to_string_pretty(entries)
        .map_err(|e| format!("Yedek kaydı serileştirilemedi: {e}"))?;
    let path = dir.join(MANIFEST_NAME);
    crate::platform::write_file_atomically(&path, format!("{json}\n").as_bytes())?;
    let back = fs::read_to_string(&path)
        .map_err(|e| format!("Yedek kaydı doğrulanamadı ({}): {e}", path.display()))?;
    if back != format!("{json}\n") {
        return Err("Yedek kaydı yazıldıktan sonra doğrulanamadı.".to_owned());
    }
    Ok(())
}

/// UTC timestamp `YYYYMMDD-HHMMSS` without external dependencies.
pub(crate) fn utc_stamp() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (h, m, s) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y0 = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mth = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if mth <= 2 { y0 + 1 } else { y0 };
    format!("{y:04}{mth:02}{d:02}-{h:02}{m:02}{s:02}")
}

fn sanitize_file_name(original_rel: &str) -> String {
    let base = original_rel.rsplit('/').next().unwrap_or(original_rel);
    let cleaned: String = base
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
                c
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() {
        "file".to_owned()
    } else {
        cleaned
    }
}

/// Stores `data` as a new backup of `original_rel` inside the tool folder,
/// verifies the copy byte-for-byte, updates the manifest and prunes older
/// backups of the same original file beyond the last 20.
pub(crate) fn backup_bytes_inner(
    root: &Path,
    tool: &str,
    original_rel: &str,
    data: &[u8],
    kind: &str,
    reason: &str,
    vertices: Option<usize>,
    faces: Option<usize>,
) -> Result<BackupEntry, String> {
    let rel = normalize_rel(original_rel)?;
    if kind.trim().is_empty() || reason.trim().is_empty() {
        return Err("Yedek türü ve nedeni boş olamaz.".to_owned());
    }
    let dir = tool_dir(root, tool, true)?;
    let mut entries = read_manifest(&dir)?;

    let stamp = utc_stamp();
    let seq = BACKUP_SEQ.fetch_add(1, Ordering::Relaxed);
    let stem = format!("{stamp}-{seq:03}-{}", sanitize_file_name(&rel));
    let mut id = stem.clone();
    let mut n = 1u32;
    while entries.iter().any(|e| e.id == id) || dir.join(&id).exists() {
        id = format!("{stem}-{n}");
        n += 1;
        if n > 10_000 {
            return Err("Yedek dosya adı üretilemedi.".to_owned());
        }
    }

    let sha = sha256_hex_bytes(data);
    let path = dir.join(&id);
    crate::platform::write_file_atomically(&path, data)?;
    // Verify the copy byte-for-byte before recording it.
    let back = fs::read(&path).map_err(|e| format!("Yedek doğrulanamadı ({}): {e}", path.display()))?;
    if back != data || sha256_hex_bytes(&back) != sha {
        let _ = fs::remove_file(&path);
        return Err("Yedek yazıldıktan sonra içerik doğrulanamadı; yazma iptal edildi.".to_owned());
    }

    let entry = BackupEntry {
        id: id.clone(),
        original_rel: rel.clone(),
        kind: kind.to_owned(),
        created_at: stamp,
        sha256: sha,
        bytes: data.len(),
        reason: reason.to_owned(),
        vertices,
        faces,
    };
    entries.push(entry.clone());

    // Keep only the newest MAX_BACKUPS_PER_FILE backups of this original file.
    let mut indices: Vec<usize> = entries
        .iter()
        .enumerate()
        .filter(|(_, e)| e.original_rel == rel)
        .map(|(i, _)| i)
        .collect();
    let drop_indices: Vec<usize> = if indices.len() > MAX_BACKUPS_PER_FILE {
        let remove_count = indices.len() - MAX_BACKUPS_PER_FILE;
        indices.drain(..remove_count).collect()
    } else {
        Vec::new()
    };
    let mut removed_ids = Vec::new();
    for idx in &drop_indices {
        removed_ids.push(entries[*idx].id.clone());
    }
    // Remove oldest entries (from the back so indices stay valid) then delete files.
    for idx in drop_indices.into_iter().rev() {
        entries.remove(idx);
    }
    if let Err(e) = write_manifest(&dir, &entries) {
        // Never leave an unrecorded file behind; the caller aborts its write.
        let _ = fs::remove_file(&path);
        return Err(format!("Yedek kaydı yazılamadı; yazma iptal edildi: {e}"));
    }
    for old_id in removed_ids {
        if old_id != id {
            let _ = fs::remove_file(dir.join(&old_id));
        }
    }
    Ok(entry)
}

/// Backs up the current bytes of an existing file (no-op when absent).
pub(crate) fn backup_existing_file_inner(
    root: &Path,
    tool: &str,
    original_rel: &str,
    kind: &str,
    reason: &str,
) -> Result<Option<BackupEntry>, String> {
    let path = resolve_rel_under_root(root, original_rel)?;
    if !path.is_file() {
        return Ok(None);
    }
    let data = fs::read(&path)
        .map_err(|e| format!("Yedeklenecek dosya okunamadı ({}): {e}", path.display()))?;
    backup_bytes_inner(root, tool, original_rel, &data, kind, reason, None, None).map(Some)
}

/// Newest-first list of recorded backups for a tool.
pub(crate) fn list_backups_inner(root: &Path, tool: &str) -> Result<Vec<BackupEntry>, String> {
    let dir = tool_dir(root, tool, false)?;
    let mut entries = read_manifest(&dir)?;
    entries.reverse();
    Ok(entries)
}

/// Restores a recorded backup over its original project file. The current
/// content is backed up first (`pre_restore`), the backup checksum is verified,
/// the write is atomic and read back, and a failed verification rolls back.
pub(crate) fn restore_backup_inner(root: &Path, tool: &str, id: &str) -> Result<RestoreOut, String> {
    if !is_safe_backup_id(id) {
        return Err(format!("Geçersiz yedek kimliği: '{id}'."));
    }
    let dir = tool_dir(root, tool, false)?;
    let entries = read_manifest(&dir)?;
    let entry = entries
        .iter()
        .find(|e| e.id == id)
        .cloned()
        .ok_or_else(|| format!("Yedek kaydı bulunamadı: {id}"))?;
    let backup_path = dir.join(&entry.id);
    let data = fs::read(&backup_path)
        .map_err(|e| format!("Yedek dosyası okunamadı ({}): {e}", backup_path.display()))?;
    if data.len() != entry.bytes || sha256_hex_bytes(&data) != entry.sha256 {
        return Err(format!(
            "Yedek bozuk: '{}' için SHA-256/boyut kayıtla uyuşmuyor; geri yükleme iptal edildi.",
            entry.id
        ));
    }
    let target = resolve_rel_under_root(root, &entry.original_rel)?;
    if target.exists() && fs::symlink_metadata(&target).map(|m| m.file_type().is_symlink()).unwrap_or(false) {
        return Err(format!("Hedef sembolik bağ, geri yükleme reddedildi: {}", entry.original_rel));
    }
    let previous = if target.is_file() {
        Some(
            fs::read(&target)
                .map_err(|e| format!("Mevcut dosya okunamadı ({}): {e}", target.display()))?,
        )
    } else {
        None
    };
    let pre_restore_id = if let Some(prev) = previous.as_deref() {
        let pre = backup_bytes_inner(
            root,
            tool,
            &entry.original_rel,
            prev,
            &entry.kind,
            "pre_restore",
            entry.vertices,
            entry.faces,
        )?;
        Some(pre.id.clone())
    } else {
        None
    };
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Hedef klasör oluşturulamadı ({}): {e}", parent.display()))?;
        // Re-check the parent stays inside the workspace after creation.
        resolve_rel_under_root(root, &entry.original_rel)?;
    }
    if let Err(e) = crate::platform::write_file_atomically(&target, &data) {
        if let Some(prev) = previous.as_deref() {
            let _ = crate::platform::write_file_atomically(&target, prev);
        }
        return Err(format!("Yedek geri yüklenemedi: {e}"));
    }
    let back = match fs::read(&target) {
        Ok(b) => b,
        Err(e) => return Err(format!("Geri yüklenen dosya doğrulanamadı: {e}")),
    };
    if back != data || sha256_hex_bytes(&back) != entry.sha256 {
        if let Some(prev) = previous.as_deref() {
            let _ = crate::platform::write_file_atomically(&target, prev);
        }
        return Err("Geri yüklenen dosya yedekle byte-eşit değil; önceki hâle dönüldü.".to_owned());
    }
    Ok(RestoreOut {
        original_rel: entry.original_rel,
        bytes: data.len(),
        sha256: entry.sha256,
        pre_restore_id,
    })
}

// ---------------------------------------------------------------------------
// Tauri commands (registration in lib.rs is a shared-file integration step).
// ---------------------------------------------------------------------------

#[tauri::command]
pub(crate) async fn map_backups_list(
    root: String,
    tool: Option<String>,
) -> Result<Vec<BackupEntry>, String> {
    let tool = tool.unwrap_or_else(|| BACKUP_TOOL_MAP.to_owned());
    tauri::async_runtime::spawn_blocking(move || list_backups_inner(Path::new(&root), &tool))
        .await
        .map_err(|e| format!("Yedek listesi görevi başarısız: {e}"))?
}

#[tauri::command]
pub(crate) async fn map_backups_restore(
    root: String,
    id: String,
    tool: Option<String>,
) -> Result<RestoreOut, String> {
    let tool = tool.unwrap_or_else(|| BACKUP_TOOL_MAP.to_owned());
    tauri::async_runtime::spawn_blocking(move || restore_backup_inner(Path::new(&root), &tool, &id))
        .await
        .map_err(|e| format!("Yedek geri yükleme görevi başarısız: {e}"))?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("uw-map-backups-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        root
    }

    #[test]
    fn sha256_matches_standard_vectors() {
        assert_eq!(
            sha256_hex_bytes(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex_bytes(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex_bytes(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
    }

    #[test]
    fn backup_is_byte_identical_checksummed_and_listed_newest_first() {
        let root = scratch("basic");
        fs::write(root.join("map_parties.uw"), "old bytes\n").unwrap();
        let entry = backup_existing_file_inner(&root, BACKUP_TOOL_MAP, "map_parties.uw", "uw", "save")
            .unwrap()
            .expect("entry");
        assert_eq!(entry.reason, "save");
        assert_eq!(entry.original_rel, "map_parties.uw");
        assert!(entry.id.ends_with("-map_parties.uw"), "{}", entry.id);
        let stored = fs::read(
            root.join(".uw-studio/backups/map").join(&entry.id),
        )
        .unwrap();
        assert_eq!(stored, b"old bytes\n");
        assert_eq!(entry.sha256, sha256_hex_bytes(&stored));
        assert_eq!(entry.bytes, stored.len());

        backup_bytes_inner(&root, BACKUP_TOOL_MAP, "map_parties.uw", b"second", "uw", "pre_delete", None, None)
            .unwrap();
        let list = list_backups_inner(&root, BACKUP_TOOL_MAP).unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].reason, "pre_delete", "newest first");
        assert_eq!(list[1].id, entry.id);

        // Manifest really lives inside the tool folder and is valid JSON.
        let manifest = fs::read_to_string(root.join(".uw-studio/backups/map/manifest.json")).unwrap();
        let parsed: Vec<BackupEntry> = serde_json::from_str(&manifest).unwrap();
        assert_eq!(parsed.len(), 2);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn missing_file_backup_is_noop() {
        let root = scratch("missing");
        let out = backup_existing_file_inner(&root, BACKUP_TOOL_MAP, "yok.uw", "uw", "save").unwrap();
        assert!(out.is_none());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn prune_keeps_last_twenty_per_file_and_leaves_other_files_alone() {
        let root = scratch("prune");
        let mut first_of_other = String::new();
        for i in 0..3 {
            let e = backup_bytes_inner(
                &root,
                BACKUP_TOOL_MAP,
                "features/map_other.uw",
                format!("other-{i}").as_bytes(),
                "uw",
                "save",
                None,
                None,
            )
            .unwrap();
            if i == 0 {
                first_of_other = e.id;
            }
        }
        let mut ids = Vec::new();
        for i in 0..25 {
            let e = backup_bytes_inner(
                &root,
                BACKUP_TOOL_MAP,
                "features/map_parties.uw",
                format!("v{i}").as_bytes(),
                "uw",
                "save",
                None,
                None,
            )
            .unwrap();
            ids.push(e.id);
        }
        let manifest: Vec<BackupEntry> = serde_json::from_str(
            &fs::read_to_string(root.join(".uw-studio/backups/map/manifest.json")).unwrap(),
        )
        .unwrap();
        let mine: Vec<&BackupEntry> = manifest
            .iter()
            .filter(|e| e.original_rel == "features/map_parties.uw")
            .collect();
        assert_eq!(mine.len(), MAX_BACKUPS_PER_FILE);
        assert!(mine.iter().all(|e| !ids[..5].contains(&e.id)), "oldest 5 pruned");
        assert!(mine.iter().any(|e| e.id == ids[24]));
        let dir = root.join(".uw-studio/backups/map");
        for old in &ids[..5] {
            assert!(!dir.join(old).exists(), "pruned file removed from disk: {old}");
        }
        assert!(dir.join(&ids[24]).exists());
        assert!(manifest.iter().any(|e| e.id == first_of_other), "other file kept");
        assert!(dir.join(&first_of_other).exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn restore_backs_up_current_content_and_writes_bytes_atomically() {
        let root = scratch("restore");
        fs::write(root.join("map_overrides.uw"), "original v1\n").unwrap();
        let b1 = backup_existing_file_inner(&root, BACKUP_TOOL_MAP, "map_overrides.uw", "uw", "save")
            .unwrap()
            .unwrap();
        fs::write(root.join("map_overrides.uw"), "changed v2\n").unwrap();

        let out = restore_backup_inner(&root, BACKUP_TOOL_MAP, &b1.id).unwrap();
        assert_eq!(out.original_rel, "map_overrides.uw");
        assert_eq!(fs::read(root.join("map_overrides.uw")).unwrap(), b"original v1\n");
        let pre = out.pre_restore_id.expect("pre_restore backup");
        let list = list_backups_inner(&root, BACKUP_TOOL_MAP).unwrap();
        let pre_entry = list.iter().find(|e| e.id == pre).expect("pre_restore listed");
        assert_eq!(pre_entry.reason, "pre_restore");
        assert_eq!(
            fs::read(root.join(".uw-studio/backups/map").join(pre)).unwrap(),
            b"changed v2\n"
        );

        // Corrupt backup file -> refused, target untouched.
        fs::write(root.join("map_overrides.uw"), "keep v3\n").unwrap();
        fs::write(root.join(".uw-studio/backups/map").join(&b1.id), b"tampered").unwrap();
        let err = restore_backup_inner(&root, BACKUP_TOOL_MAP, &b1.id).unwrap_err();
        assert!(err.contains("SHA-256") || err.contains("bozuk"), "{err}");
        assert_eq!(fs::read(root.join("map_overrides.uw")).unwrap(), b"keep v3\n");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn restore_rejects_unknown_id_and_traversal_rel() {
        let root = scratch("reject");
        fs::write(root.join("x.uw"), "x").unwrap();
        assert!(restore_backup_inner(&root, BACKUP_TOOL_MAP, "../x").is_err());
        assert!(restore_backup_inner(&root, BACKUP_TOOL_MAP, "yok").is_err());
        assert!(backup_bytes_inner(&root, BACKUP_TOOL_MAP, "../escape.uw", b"x", "uw", "save", None, None).is_err());
        assert!(backup_bytes_inner(
            &root,
            BACKUP_TOOL_MAP,
            "Module_system 1.171/process_parties.py",
            b"x",
            "uw",
            "save",
            None,
            None
        )
        .is_err());
        let _ = fs::remove_dir_all(&root);
    }
}
