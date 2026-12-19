//! Translation workshop core and Native Turkish text lookup.
//!
//! `load_dir`/`default_dir` are the original `--tr` helpers: they read
//! `Modules/Native/languages/tr/*.csv` so the tools can show Turkish text
//! next to a Native thing. The strict UTF-8 policy and `;` handling apply
//! here too (invalid files are skipped instead of being lossily decoded).
//!
//! The rest of this module is the shared core of the Studio translation
//! workshop (`uw tr ...`): Warband language CSV parsing/writing that keeps
//! untouched bytes, project metadata under `.uw-studio/ceviri/`, source
//! extraction from `.uw` records and English CSVs, status/check derivation,
//! glossary/TM, backups under `.uw-studio/backups/ceviri/` and import/export
//! between Warband CSV, bilingual CSV and `uw-tr/1` JSON.
#![allow(dead_code)] // `cmd` and helpers are wired in main.rs / Studio backend separately.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::io::Write as _;
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// Known Warband language CSV file names (module layer + interface layer).
pub const KNOWN_FILES: &[&str] = &[
    "dialogs",
    "factions",
    "game_menus",
    "game_strings",
    "info_pages",
    "item_kinds",
    "item_modifiers",
    "parties",
    "party_templates",
    "quests",
    "quick_strings",
    "skills",
    "skins",
    "troops",
    "ui",
    "uimain",
    "hints",
];

/// Studio-only metadata folder inside a project.
pub const META_DIR: &str = ".uw-studio/ceviri";
/// Shared backup folder (approved S12/S13 layout): `.uw-studio/backups/ceviri/`.
pub const BACKUP_TOOL: &str = "ceviri";

// ---------------------------------------------------------------------------
// Native `--tr` lookup (kept compatible, strict UTF-8 + `;` skipped)
// ---------------------------------------------------------------------------

/// Reads every `*.csv` directly in `dir` into one map, files in file-name order.
/// Each line splits at the FIRST `|`; a UTF-8 BOM and a trailing `\r` are dropped, empty lines,
/// lines without `|` and `;` comment/disabled lines are skipped, and a key that repeats keeps its
/// first value. Files that are not valid UTF-8 are skipped (never lossily decoded).
pub fn load_dir(dir: &Path) -> std::io::Result<HashMap<String, String>> {
    let mut paths: Vec<PathBuf> = fs::read_dir(dir)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_file() && p.extension().is_some_and(|x| x == "csv"))
        .collect();
    paths.sort();
    let mut map = HashMap::new();
    for path in paths {
        let bytes = fs::read(&path)?;
        let Ok(text) = String::from_utf8(bytes) else { continue };
        for raw in text.split('\n') {
            let line = raw.strip_prefix('\u{feff}').unwrap_or(raw);
            let line = line.strip_suffix('\r').unwrap_or(line);
            if line.is_empty() || line.starts_with(';') {
                continue;
            }
            let Some((key, value)) = line.split_once('|') else { continue };
            if key.is_empty() {
                continue;
            }
            map.entry(key.to_string()).or_insert_with(|| value.to_string());
        }
    }
    Ok(map)
}

/// `<Warband>/Modules/Native/languages/tr`, if present: found the way `uw build` finds the
/// Modules folder (`UW_MODULES`, Steam libraries, registry, ...), with the default Steam
/// library path as a last fallback — never as the only place looked at.
pub fn default_dir() -> Option<PathBuf> {
    if let Some(modules) = crate::build::find_modules() {
        let path = modules.join("Native").join("languages").join("tr");
        if path.is_dir() {
            return Some(path);
        }
    }
    let path = PathBuf::from(
        r"C:\Program Files (x86)\Steam\steamapps\common\MountBlade Warband\Modules\Native\languages\tr",
    );
    path.is_dir().then_some(path)
}

// ---------------------------------------------------------------------------
// Small utilities: SHA-256, time, paths
// ---------------------------------------------------------------------------

/// SHA-256 of bytes as lowercase hex (std-only; no extra dependency).
pub fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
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
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut out = String::with_capacity(64);
    for word in h {
        out.push_str(&format!("{word:08x}"));
    }
    out
}

/// Source hash: line endings normalized (`\r\n` / `\r` -> `\n`), then SHA-256.
pub fn hash_source(text: &str) -> String {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    format!("sha256:{}", sha256_hex(normalized.as_bytes()))
}

fn now_parts() -> (i64, u32, String, String) {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0) as i64;
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (h, m, s) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    // civil_from_days (Howard Hinnant)
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mth = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if mth <= 2 { y + 1 } else { y };
    let date = format!("{y:04}-{mth:02}-{d:02}");
    let clock = format!("{h:02}:{m:02}:{s:02}");
    let stamp = format!("{y:04}{mth:02}{d:02}-{h:02}{m:02}{s:02}");
    (secs, secs as u32, format!("{date}T{clock}Z"), stamp)
}

/// Current UTC time as ISO-8601 (`YYYY-MM-DDTHH:MM:SSZ`).
pub fn now_iso() -> String {
    now_parts().2
}

fn backup_stamp() -> String {
    now_parts().3
}

fn validate_component(value: &str, what: &str) -> Result<(), String> {
    if value.is_empty()
        || value == "."
        || value == ".."
        || value.contains('/')
        || value.contains('\\')
        || value.contains('\0')
        || value.contains(':')
    {
        return Err(format!("invalid {what}: {value:?}"));
    }
    Ok(())
}

fn validate_csv_file(file: &str) -> Result<String, String> {
    validate_component(file, "file name")?;
    let stem = file
        .strip_suffix(".csv")
        .ok_or_else(|| format!("not a csv file name: {file}"))?;
    if stem.is_empty() {
        return Err(format!("invalid file name: {file:?}"));
    }
    Ok(stem.to_string())
}

fn normalize_rel(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn clean_relative<'a>(path: &'a Path) -> Result<&'a Path, String> {
    for comp in path.components() {
        match comp {
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(format!("path escapes the project: {}", path.display()));
            }
            _ => {}
        }
    }
    Ok(path)
}

// ---------------------------------------------------------------------------
// Atomic write and shared backup layout
// ---------------------------------------------------------------------------

/// Writes `bytes` to `path` atomically: temp file in the same folder, flushed + synced,
/// then renamed over the target. A failed write leaves the previous file intact.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| format!("invalid file name: {}", path.display()))?;
    let pid = std::process::id();
    let mut tmp = parent.join(format!(".{name}.uw-tmp-{pid}"));
    let mut n = 0u32;
    while tmp.exists() {
        n += 1;
        tmp = parent.join(format!(".{name}.uw-tmp-{pid}-{n}"));
    }
    let write_res = (|| -> Result<(), String> {
        let mut f = fs::File::create(&tmp).map_err(|e| format!("{}: {e}", tmp.display()))?;
        f.write_all(bytes).map_err(|e| format!("{}: {e}", tmp.display()))?;
        f.sync_all().map_err(|e| format!("{}: {e}", tmp.display()))?;
        Ok(())
    })();
    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp);
        return Err(err);
    }
    if let Err(e) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("{}: {e}", path.display()));
    }
    Ok(())
}

/// Shared backup layout: `.uw-studio/backups/<tool>/<YYYYMMDD-HHMMSS>/<rel>` plus
/// `manifest.json`. Keeps the last 20 backups per file and trims the whole manifest to
/// 128 entries / 128 MB (oldest first). Returns the backup path, or `None` when the source
/// does not exist or its content equals the latest backup.
pub fn backup_file(project: &Path, file: &Path) -> Result<Option<PathBuf>, String> {
    if !file.is_file() {
        return Ok(None);
    }
    let bytes = fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let hash = sha256_hex(&bytes);
    let rel = file
        .strip_prefix(project)
        .map(normalize_rel)
        .unwrap_or_else(|_| file.file_name().map(|n| normalize_rel(Path::new(n))).unwrap_or_default());
    let dir = project.join(".uw-studio").join("backups").join(BACKUP_TOOL);
    fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let manifest_path = dir.join("manifest.json");
    let mut manifest: Value = match fs::read(&manifest_path) {
        Ok(b) => serde_json::from_slice(&b).unwrap_or_else(|_| json!({"tool": BACKUP_TOOL, "entries": []})),
        Err(_) => json!({"tool": BACKUP_TOOL, "entries": []}),
    };
    let entries = manifest
        .get_mut("entries")
        .and_then(Value::as_array_mut)
        .ok_or_else(|| "backup manifest is malformed".to_string())?;
    if let Some(last) = entries
        .iter()
        .rev()
        .find(|e| e.get("original").and_then(Value::as_str) == Some(rel.as_str()))
    {
        if last.get("sha256").and_then(Value::as_str) == Some(hash.as_str()) {
            return Ok(None);
        }
    }
    let mut stamp = backup_stamp();
    let mut dest = dir.join(&stamp).join(&rel);
    let mut suffix = 0u32;
    while dest.exists() {
        suffix += 1;
        stamp = format!("{}-{suffix}", backup_stamp());
        dest = dir.join(&stamp).join(&rel);
    }
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    fs::write(&dest, &bytes).map_err(|e| format!("{}: {e}", dest.display()))?;
    entries.push(json!({
        "at": now_iso(),
        "original": rel,
        "backup": normalize_rel(dest.strip_prefix(project).unwrap_or(&dest)),
        "sha256": hash,
        "size": bytes.len(),
    }));
    // Per-file cap: keep the last 20 backups.
    let mut seen = 0usize;
    let mut removed: Vec<String> = Vec::new();
    let mut keep_rev: Vec<Value> = Vec::new();
    for entry in entries.iter().rev() {
        let original = entry.get("original").and_then(Value::as_str).unwrap_or("");
        let mut seen_for = 0usize;
        for kept in &keep_rev {
            if kept.get("original").and_then(Value::as_str) == Some(original) {
                seen_for += 1;
            }
        }
        let _ = &mut seen;
        if seen_for >= 20 {
            if let Some(b) = entry.get("backup").and_then(Value::as_str) {
                removed.push(b.to_string());
            }
        } else {
            keep_rev.push(entry.clone());
        }
    }
    keep_rev.reverse();
    // Global cap: 128 entries / 128 MB (shared restore budget; S28 history is separate).
    let mut total_size: u64 = 0;
    let mut kept: Vec<Value> = Vec::new();
    for entry in keep_rev.into_iter().rev() {
        let size = entry.get("size").and_then(Value::as_u64).unwrap_or(0);
        if kept.len() >= 128 || total_size + size > 128 * 1024 * 1024 {
            if let Some(b) = entry.get("backup").and_then(Value::as_str) {
                removed.push(b.to_string());
            }
            continue;
        }
        total_size += size;
        kept.push(entry);
    }
    kept.reverse();
    if let Some(arr) = manifest.get_mut("entries").and_then(Value::as_array_mut) {
        *arr = kept;
    }
    if let Some(obj) = manifest.as_object_mut() {
        obj.insert("tool".into(), json!(BACKUP_TOOL));
        obj.insert("updatedAt".into(), json!(now_iso()));
    }
    write_atomic(&manifest_path, &serde_json::to_vec_pretty(&manifest).unwrap_or_default())?;
    for item in removed {
        let path = project.join(&item);
        if path.starts_with(&dir) {
            let _ = fs::remove_file(&path);
        }
    }
    Ok(Some(dest))
}

// ---------------------------------------------------------------------------
// Warband CSV document
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LineKind {
    Active,
    Disabled,
    Comment,
    Blank,
    Malformed,
}

#[derive(Clone, Debug)]
pub struct CsvLine {
    pub kind: LineKind,
    pub key: Option<String>,
    pub value: Option<String>,
    pub raw: String,
    pub ending: String,
    pub line_no: usize,
}

/// Parsed Warband `<lang>/<file>.csv` document. Valid UTF-8 is reconstructed from the
/// original line text + ending so an unmodified write is byte-for-byte identical (BOM,
/// CRLF/LF, missing final newline, `;` lines, `|` inside values, `|"..."` all preserved).
#[derive(Clone, Debug)]
pub struct CsvDoc {
    pub bom: bool,
    pub utf8_valid: bool,
    pub lines: Vec<CsvLine>,
    original_bytes: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SetOutcome {
    Updated(usize),
    Added(usize),
}

fn parse_line_parts(content: &str) -> (LineKind, Option<String>, Option<String>) {
    if content.is_empty() {
        return (LineKind::Blank, None, None);
    }
    if let Some(rest) = content.strip_prefix(';') {
        let r = rest.strip_prefix(' ').unwrap_or(rest);
        if let Some((k, v)) = r.split_once('|') {
            if !k.is_empty() {
                return (LineKind::Disabled, Some(k.to_string()), Some(v.to_string()));
            }
        }
        return (LineKind::Comment, None, None);
    }
    if let Some((k, v)) = content.split_once('|') {
        if !k.is_empty() && !k.contains('\0') {
            return (LineKind::Active, Some(k.to_string()), Some(v.to_string()));
        }
    }
    (LineKind::Malformed, None, None)
}

impl CsvDoc {
    pub fn parse_bytes(bytes: &[u8]) -> CsvDoc {
        let bom = bytes.starts_with(&[0xEF, 0xBB, 0xBF]);
        let body = if bom { &bytes[3..] } else { bytes };
        let (utf8_valid, text) = match std::str::from_utf8(body) {
            Ok(s) => (true, s.to_string()),
            Err(_) => (false, String::from_utf8_lossy(body).into_owned()),
        };
        let mut lines = Vec::new();
        let mut line_no = 0usize;
        for seg in text.split_inclusive('\n') {
            line_no += 1;
            let (content, ending) = if let Some(stripped) = seg.strip_suffix('\n') {
                if let Some(s2) = stripped.strip_suffix('\r') {
                    (s2, "\r\n")
                } else {
                    (stripped, "\n")
                }
            } else {
                (seg, "")
            };
            let (kind, key, value) = parse_line_parts(content);
            lines.push(CsvLine {
                kind,
                key,
                value,
                raw: content.to_string(),
                ending: ending.to_string(),
                line_no,
            });
        }
        CsvDoc {
            bom,
            utf8_valid,
            lines,
            original_bytes: bytes.to_vec(),
        }
    }

    pub fn empty_with(bom: bool) -> CsvDoc {
        CsvDoc {
            bom,
            utf8_valid: true,
            lines: Vec::new(),
            original_bytes: Vec::new(),
        }
    }

    /// Exact bytes: original for non-UTF-8 (never mutated), otherwise rebuilt from raw lines.
    pub fn to_bytes(&self) -> Vec<u8> {
        if !self.utf8_valid {
            return self.original_bytes.clone();
        }
        let mut out = Vec::new();
        if self.bom {
            out.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
        }
        for line in &self.lines {
            out.extend_from_slice(line.raw.as_bytes());
            out.extend_from_slice(line.ending.as_bytes());
        }
        out
    }

    pub fn has_final_newline(&self) -> bool {
        self.lines.last().is_some_and(|l| !l.ending.is_empty())
    }

    pub fn crlf_count(&self) -> usize {
        self.lines.iter().filter(|l| l.ending == "\r\n").count()
    }

    pub fn lf_count(&self) -> usize {
        self.lines.iter().filter(|l| l.ending == "\n").count()
    }

    pub fn mixed_endings(&self) -> bool {
        self.crlf_count() > 0 && self.lf_count() > 0
    }

    /// Dominant line ending: CRLF when it is the majority, otherwise LF; an empty/new file
    /// defaults to CRLF (design §2.2).
    pub fn dominant_ending(&self) -> &'static str {
        let crlf = self.crlf_count();
        let lf = self.lf_count();
        if crlf > lf {
            "\r\n"
        } else if lf > 0 {
            "\n"
        } else {
            "\r\n"
        }
    }

    pub fn active_value(&self, key: &str) -> Option<&str> {
        self.lines
            .iter()
            .find(|l| l.kind == LineKind::Active && l.key.as_deref() == Some(key))
            .and_then(|l| l.value.as_deref())
    }

    pub fn has_active(&self, key: &str) -> bool {
        self.lines
            .iter()
            .any(|l| l.kind == LineKind::Active && l.key.as_deref() == Some(key))
    }

    pub fn has_disabled(&self, key: &str) -> bool {
        self.lines
            .iter()
            .any(|l| l.kind == LineKind::Disabled && l.key.as_deref() == Some(key))
    }

    pub fn active_count(&self) -> usize {
        self.lines.iter().filter(|l| l.kind == LineKind::Active).count()
    }

    pub fn disabled_count(&self) -> usize {
        self.lines.iter().filter(|l| l.kind == LineKind::Disabled).count()
    }

    pub fn comment_count(&self) -> usize {
        self.lines
            .iter()
            .filter(|l| matches!(l.kind, LineKind::Comment | LineKind::Disabled))
            .count()
    }

    pub fn malformed_count(&self) -> usize {
        self.lines.iter().filter(|l| l.kind == LineKind::Malformed).count()
    }

    /// First active matching key; otherwise append a new active row with the file's dominant
    /// line ending. Refuses when the key only exists as a disabled `;` row (enable it first).
    pub fn set_value(&mut self, key: &str, text: &str) -> Result<SetOutcome, String> {
        if !self.utf8_valid {
            return Err("file is not valid UTF-8; read-only".to_string());
        }
        if key.is_empty() || key.contains('\0') || key.contains('\n') || key.contains('\r') {
            return Err(format!("invalid key: {key:?}"));
        }
        if text.contains('\n') || text.contains('\r') || text.contains('\0') {
            return Err("value cannot contain a newline or NUL byte".to_string());
        }
        if let Some(idx) = self
            .lines
            .iter()
            .position(|l| l.kind == LineKind::Active && l.key.as_deref() == Some(key))
        {
            let line_no = self.lines[idx].line_no;
            self.lines[idx].raw = format!("{key}|{text}");
            self.lines[idx].value = Some(text.to_string());
            return Ok(SetOutcome::Updated(line_no));
        }
        if self.has_disabled(key) {
            return Err(format!("key `{key}` is disabled; enable it first"));
        }
        let ending = self.dominant_ending();
        if let Some(last) = self.lines.last_mut() {
            if last.ending.is_empty() {
                last.ending = ending.to_string();
            }
        }
        let line_no = self.lines.last().map(|l| l.line_no).unwrap_or(0) + 1;
        self.lines.push(CsvLine {
            kind: LineKind::Active,
            key: Some(key.to_string()),
            value: Some(text.to_string()),
            raw: format!("{key}|{text}"),
            ending: ending.to_string(),
            line_no,
        });
        Ok(SetOutcome::Added(line_no))
    }

    /// `;`-prefixes the first active row of `key`; untouched bytes stay intact.
    pub fn disable(&mut self, key: &str) -> Result<bool, String> {
        if !self.utf8_valid {
            return Err("file is not valid UTF-8; read-only".to_string());
        }
        let Some(idx) = self
            .lines
            .iter()
            .position(|l| l.kind == LineKind::Active && l.key.as_deref() == Some(key))
        else {
            return Ok(false);
        };
        let raw = format!(";{}", self.lines[idx].raw);
        self.lines[idx].raw = raw;
        self.lines[idx].kind = LineKind::Disabled;
        Ok(true)
    }

    /// Removes one leading `;` (and one optional space) from the first disabled row of `key`.
    pub fn enable(&mut self, key: &str) -> Result<bool, String> {
        if !self.utf8_valid {
            return Err("file is not valid UTF-8; read-only".to_string());
        }
        let Some(idx) = self
            .lines
            .iter()
            .position(|l| l.kind == LineKind::Disabled && l.key.as_deref() == Some(key))
        else {
            return Ok(false);
        };
        let raw = self.lines[idx]
            .raw
            .strip_prefix(';')
            .unwrap_or(&self.lines[idx].raw);
        let raw = raw.strip_prefix(' ').unwrap_or(raw);
        let (kind, k, v) = parse_line_parts(raw);
        if kind != LineKind::Active {
            return Err(format!("line cannot be enabled as an active row: {raw:?}"));
        }
        self.lines[idx].raw = raw.to_string();
        self.lines[idx].kind = kind;
        self.lines[idx].key = k;
        self.lines[idx].value = v;
        Ok(true)
    }
}

// ---------------------------------------------------------------------------
// Meta: state.json, glossary.toml, tm.jsonl, history.jsonl
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnitMeta {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_hash: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_preview: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LangState {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub baseline_at: Option<String>,
    #[serde(default)]
    pub units: BTreeMap<String, UnitMeta>,
    #[serde(default)]
    pub dialog_order: BTreeMap<String, Vec<String>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrState {
    pub version: u32,
    pub source_language: String,
    #[serde(default)]
    pub languages: BTreeMap<String, LangState>,
}

impl Default for TrState {
    fn default() -> Self {
        TrState {
            version: 1,
            source_language: "en".to_string(),
            languages: BTreeMap::new(),
        }
    }
}

pub fn meta_dir(project: &Path) -> PathBuf {
    project.join(".uw-studio").join("ceviri")
}

pub fn load_state(project: &Path) -> Result<TrState, String> {
    let path = meta_dir(project).join("state.json");
    match fs::read(&path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| {
            format!(
                "meta could not be read ({e}); CSV files are safe, previous backup is kept"
            )
        }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(TrState::default()),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

pub fn save_state(project: &Path, state: &TrState) -> Result<(), String> {
    let dir = meta_dir(project);
    fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let path = dir.join("state.json");
    let bytes = serde_json::to_vec_pretty(state).map_err(|e| e.to_string())?;
    write_atomic(&path, &bytes)
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct GlossaryTerm {
    pub id: String,
    pub source: String,
    pub language: String,
    pub translation: String,
    #[serde(rename = "match", default = "default_match_mode")]
    pub match_mode: String,
    #[serde(default)]
    pub case_sensitive: bool,
    #[serde(default)]
    pub forbidden: Vec<String>,
    #[serde(default)]
    pub do_not_translate: bool,
    #[serde(default)]
    pub note: String,
}

fn default_match_mode() -> String {
    "word".to_string()
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Glossary {
    pub version: u32,
    #[serde(default, rename = "term")]
    pub terms: Vec<GlossaryTerm>,
}

impl Default for Glossary {
    fn default() -> Self {
        Glossary {
            version: 1,
            terms: Vec::new(),
        }
    }
}

fn toml_parse_string(s: &str) -> Result<String, String> {
    let t = s.trim();
    if !t.starts_with('"') || !t.ends_with('"') || t.len() < 2 {
        return Err(format!("expected a quoted string: {s:?}"));
    }
    let inner = &t[1..t.len() - 1];
    let mut out = String::new();
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('r') => out.push('\r'),
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => return Err("unterminated escape".to_string()),
            }
        } else {
            out.push(c);
        }
    }
    Ok(out)
}

fn toml_quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}

fn toml_parse_array(s: &str) -> Result<Vec<String>, String> {
    let t = s.trim();
    if !t.starts_with('[') || !t.ends_with(']') {
        return Err(format!("expected an array: {s:?}"));
    }
    let inner = t[1..t.len() - 1].trim();
    if inner.is_empty() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut in_str = false;
    let mut escape = false;
    for (i, c) in inner.char_indices() {
        if in_str {
            if escape {
                escape = false;
            } else if c == '\\' {
                escape = true;
            } else if c == '"' {
                in_str = false;
            }
        } else if c == '"' {
            in_str = true;
        } else if c == ',' {
            out.push(toml_parse_string(&inner[start..i])?);
            start = i + 1;
        }
    }
    out.push(toml_parse_string(&inner[start..])?);
    Ok(out)
}

fn split_toml_value(rest: &str) -> String {
    let mut in_str = false;
    let mut escape = false;
    for (i, c) in rest.char_indices() {
        if in_str {
            if escape {
                escape = false;
            } else if c == '\\' {
                escape = true;
            } else if c == '"' {
                in_str = false;
            }
        } else if c == '"' {
            in_str = true;
        } else if c == '#' {
            return rest[..i].trim().to_string();
        }
    }
    rest.trim().to_string()
}

fn parse_glossary_toml(text: &str) -> Result<Glossary, String> {
    let mut glossary = Glossary::default();
    let mut current: Option<GlossaryTerm> = None;
    let flush = |cur: &mut Option<GlossaryTerm>, list: &mut Vec<GlossaryTerm>| {
        if let Some(t) = cur.take() {
            list.push(t);
        }
    };
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line == "[[term]]" {
            flush(&mut current, &mut glossary.terms);
            current = Some(GlossaryTerm {
                id: String::new(),
                source: String::new(),
                language: String::new(),
                translation: String::new(),
                match_mode: "word".to_string(),
                case_sensitive: false,
                forbidden: Vec::new(),
                do_not_translate: false,
                note: String::new(),
            });
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            return Err(format!("invalid glossary line: {line}"));
        };
        let k = k.trim();
        let v = split_toml_value(v);
        if let Some(term) = current.as_mut() {
            match k {
                "id" => term.id = toml_parse_string(&v)?,
                "source" => term.source = toml_parse_string(&v)?,
                "language" => term.language = toml_parse_string(&v)?,
                "translation" => term.translation = toml_parse_string(&v)?,
                "match" => term.match_mode = toml_parse_string(&v)?,
                "case_sensitive" => term.case_sensitive = v == "true",
                "forbidden" => term.forbidden = toml_parse_array(&v)?,
                "do_not_translate" => term.do_not_translate = v == "true",
                "note" => term.note = toml_parse_string(&v)?,
                _ => {}
            }
        } else if k == "version" {
            glossary.version = v.parse::<u32>().unwrap_or(1);
        }
    }
    flush(&mut current, &mut glossary.terms);
    Ok(glossary)
}

fn write_glossary_toml(glossary: &Glossary) -> String {
    let mut out = String::new();
    out.push_str(&format!("version = {}\n", glossary.version));
    for term in &glossary.terms {
        out.push_str("\n[[term]]\n");
        out.push_str(&format!("id = {}\n", toml_quote(&term.id)));
        out.push_str(&format!("source = {}\n", toml_quote(&term.source)));
        out.push_str(&format!("language = {}\n", toml_quote(&term.language)));
        out.push_str(&format!("translation = {}\n", toml_quote(&term.translation)));
        out.push_str(&format!("match = {}\n", toml_quote(&term.match_mode)));
        out.push_str(&format!("case_sensitive = {}\n", term.case_sensitive));
        let arr: Vec<String> = term.forbidden.iter().map(|f| toml_quote(f)).collect();
        out.push_str(&format!("forbidden = [{}]\n", arr.join(", ")));
        out.push_str(&format!("do_not_translate = {}\n", term.do_not_translate));
        out.push_str(&format!("note = {}\n", toml_quote(&term.note)));
    }
    out
}

pub fn load_glossary(project: &Path) -> Result<Glossary, String> {
    let path = meta_dir(project).join("glossary.toml");
    match fs::read_to_string(&path) {
        Ok(text) => parse_glossary_toml(&text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Glossary::default()),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

pub fn save_glossary(project: &Path, glossary: &Glossary) -> Result<(), String> {
    let dir = meta_dir(project);
    fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    write_atomic(&dir.join("glossary.toml"), write_glossary_toml(glossary).as_bytes())
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TmEntry {
    pub source: String,
    pub target: String,
    pub language: String,
    pub context: String,
    pub origin: String,
    pub state: String,
    pub at: String,
}

pub fn load_jsonl<T: for<'de> Deserialize<'de>>(path: &Path) -> Vec<T> {
    let Ok(text) = fs::read_to_string(path) else { return Vec::new() };
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Ok(item) = serde_json::from_str::<T>(line) {
            out.push(item);
        }
    }
    out
}

fn append_jsonl<T: Serialize>(path: &Path, item: &T) -> Result<(), String> {
    let mut text = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str(&serde_json::to_string(item).map_err(|e| e.to_string())?);
    text.push('\n');
    write_atomic(path, text.as_bytes())
}

fn record_tm(project: &Path, entry: &TmEntry) -> Result<(), String> {
    let dir = meta_dir(project);
    fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let path = dir.join("tm.jsonl");
    let mut entries: Vec<TmEntry> = load_jsonl(&path);
    if let Some(existing) = entries.iter_mut().find(|e| {
        e.language == entry.language && e.source == entry.source && e.target == entry.target
    }) {
        existing.at = entry.at.clone();
        existing.context = entry.context.clone();
        existing.origin = entry.origin.clone();
        existing.state = entry.state.clone();
    } else {
        entries.push(entry.clone());
    }
    let mut text = String::new();
    for e in entries {
        text.push_str(&serde_json::to_string(&e).map_err(|e| e.to_string())?);
        text.push('\n');
    }
    write_atomic(&path, text.as_bytes())
}

fn record_history(project: &Path, op: &str, unit: &str, from: &str, to: &str) -> Result<(), String> {
    let dir = meta_dir(project);
    fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let entry = json!({
        "at": now_iso(),
        "op": op,
        "unit": unit,
        "from": from,
        "to": to,
        "oldHash": sha256_hex(from.as_bytes()),
        "newHash": sha256_hex(to.as_bytes()),
    });
    append_jsonl(&dir.join("history.jsonl"), &entry)
}

// ---------------------------------------------------------------------------
// Source extraction: `.uw` records + English language CSVs
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceEntry {
    pub source: String,
    pub origin: String,
    pub file: String,
    pub line: usize,
}

#[derive(Clone, Debug, Default)]
pub struct SourceCatalog {
    /// csv file name (e.g. `dialogs.csv`) -> key -> source entry.
    pub by_file: BTreeMap<String, BTreeMap<String, SourceEntry>>,
    /// language -> csv file name -> full kit id -> `name_<lang>` text.
    pub names: BTreeMap<String, BTreeMap<String, BTreeMap<String, String>>>,
}

impl SourceCatalog {
    fn insert(&mut self, file: &str, key: &str, source: &str, origin: &str, rel: &str, line: usize) {
        if key.is_empty() {
            return;
        }
        self.by_file
            .entry(file.to_string())
            .or_default()
            .entry(key.to_string())
            .or_insert_with(|| SourceEntry {
                source: source.to_string(),
                origin: origin.to_string(),
                file: rel.to_string(),
                line,
            });
    }

    pub fn source(&self, file: &str, key: &str) -> Option<&str> {
        self.by_file
            .get(file)
            .and_then(|m| m.get(key))
            .map(|e| e.source.as_str())
    }
}

fn kind_table_prefix(kind: &str) -> Option<(&'static str, &'static str, &'static str)> {
    // (csv file, key prefix, full-id prefix used by `name_<lang>`)
    Some(match kind {
        "troop" | "troops" => ("troops.csv", "trp_", "trp_"),
        "item" | "items" => ("item_kinds.csv", "itm_", "itm_"),
        "party" | "parties" => ("parties.csv", "p_", "p_"),
        "faction" | "factions" => ("factions.csv", "fac_", "fac_"),
        "quest" | "quests" => ("quests.csv", "qst_", "qst_"),
        "skill" | "skills" => ("skills.csv", "skl_", "skl_"),
        "info_page" | "info_pages" => ("info_pages.csv", "ip_", "ip_"),
        "party_template" | "party_templates" => ("party_templates.csv", "pt_", "pt_"),
        "item_modifier" | "item_modifiers" => ("item_modifiers.csv", "imod_", "imod_"),
        "skin" | "skins" => ("skins.csv", "skinkey_", "skinkey_"),
        "string" | "strings" => ("game_strings.csv", "str_", "str_"),
        "quick_string" | "quick_strings" => ("quick_strings.csv", "qstr_", "qstr_"),
        "menu" | "menus" => ("game_menus.csv", "menu_", "menu_"),
        "dialog" | "dialogs" => ("dialogs.csv", "", ""),
        _ => return None,
    })
}

fn brace_delta(line: &str) -> i32 {
    let mut delta = 0i32;
    let mut in_str = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if in_str {
            match c {
                '\\' => {
                    chars.next();
                }
                '"' => in_str = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => in_str = true,
            '/' if chars.peek() == Some(&'/') => break,
            '{' => delta += 1,
            '}' => delta -= 1,
            _ => {}
        }
    }
    delta
}

fn unescape_uw_string(raw: &str) -> String {
    let mut out = String::new();
    let mut chars = raw.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some(other) => out.push(other),
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn parse_quoted_at(s: &str) -> Option<(String, &str)> {
    let mut chars = s.char_indices();
    match chars.next() {
        Some((_, '"')) => {}
        _ => return None,
    }
    let rest = &s[1..];
    let bytes = rest.as_bytes();
    let mut i = 0usize;
    let mut raw = String::new();
    while i < bytes.len() {
        match bytes[i] {
            b'\\' if i + 1 < bytes.len() => {
                raw.push('\\');
                raw.push(bytes[i + 1] as char);
                i += 2;
            }
            b'"' => {
                return Some((unescape_uw_string(&raw), &rest[i + 1..]));
            }
            _ => {
                let ch = rest[i..].chars().next()?;
                raw.push(ch);
                i += ch.len_utf8();
            }
        }
    }
    None
}

fn split_quoted_tokens(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_str = false;
    let mut escape = false;
    for c in s.chars() {
        if in_str {
            cur.push(c);
            if escape {
                escape = false;
            } else if c == '\\' {
                escape = true;
            } else if c == '"' {
                in_str = false;
            }
        } else if c == '"' {
            in_str = true;
            cur.push(c);
        } else if c.is_whitespace() {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push(c);
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn decode_token(tok: &str) -> String {
    if tok.starts_with('"') {
        parse_quoted_at(tok).map(|(s, _)| s).unwrap_or_else(|| tok.to_string())
    } else {
        tok.to_string()
    }
}

fn strip_line_comment(line: &str) -> &str {
    let mut in_str = false;
    let mut escape = false;
    let bytes = line.as_bytes();
    for (i, &b) in bytes.iter().enumerate() {
        let c = b as char;
        if in_str {
            if escape {
                escape = false;
            } else if c == '\\' {
                escape = true;
            } else if c == '"' {
                in_str = false;
            }
        } else if c == '"' {
            in_str = true;
        } else if c == '/' && bytes.get(i + 1) == Some(&b'/') {
            return &line[..i];
        }
    }
    line
}

fn parse_record_header(line: &str) -> Option<(String, String, bool)> {
    let raw = strip_line_comment(line).trim();
    let mut rest = raw;
    let mut prefixed = false;
    for p in ["override ", "new "] {
        if let Some(r) = rest.strip_prefix(p) {
            rest = r.trim_start();
            prefixed = true;
            break;
        }
    }
    let head = rest.strip_suffix('{')?.trim_end();
    let tokens = split_quoted_tokens(head);
    if tokens.len() < 2 {
        return None;
    }
    let kind = tokens[0].to_ascii_lowercase();
    if kind_table_prefix(&kind).is_none() {
        return None;
    }
    // A legacy/core record header is `kind id {` (optionally `new kind id like base {`).
    if tokens.len() > 2 && !(prefixed && tokens[2].eq_ignore_ascii_case("like")) {
        // `override menu ...` / `like` chain or core `dialog troop state {`:
        if tokens[2].eq_ignore_ascii_case("like") {
            // allowed
        } else if kind == "dialog" {
            return None;
        } else {
            return None;
        }
    }
    let id = decode_token(&tokens[1]);
    if kind == "dialog" && !id.starts_with("dlga_") {
        return None;
    }
    Some((kind, id, true))
}

fn parse_field_line(line: &str) -> Option<(String, String, usize)> {
    let t = line.trim();
    if t.is_empty() || t.starts_with("//") {
        return None;
    }
    let end = t
        .char_indices()
        .find(|(_, c)| !(c.is_ascii_alphanumeric() || *c == '_'))
        .map(|(i, _)| i)
        .unwrap_or(t.len());
    if end == 0 {
        return None;
    }
    let field = &t[..end];
    let mut rest = t[end..].trim_start();
    if let Some(r) = rest.strip_prefix('=') {
        rest = r.trim_start();
    }
    if !rest.starts_with('"') {
        return None;
    }
    let (text, after) = parse_quoted_at(rest)?;
    let after = after.trim_start();
    if !after.is_empty() && !after.starts_with("//") && !after.starts_with(',') {
        return None;
    }
    Some((field.to_string(), text, 0))
}

fn split_top_level_commas(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut depth = 0i32;
    let mut in_str = false;
    let mut escape = false;
    for c in s.chars() {
        if in_str {
            cur.push(c);
            if escape {
                escape = false;
            } else if c == '\\' {
                escape = true;
            } else if c == '"' {
                in_str = false;
            }
            continue;
        }
        match c {
            '"' => {
                in_str = true;
                cur.push(c);
            }
            '(' | '[' | '{' => {
                depth += 1;
                cur.push(c);
            }
            ')' | ']' | '}' => {
                depth -= 1;
                cur.push(c);
            }
            ',' if depth == 0 => {
                out.push(std::mem::take(&mut cur));
            }
            _ => cur.push(c),
        }
    }
    out.push(cur);
    out
}

fn matching_close(s: &str, open: char, close: char) -> Option<usize> {
    let mut depth = 0i32;
    let mut in_str = false;
    let mut escape = false;
    for (i, c) in s.char_indices() {
        if in_str {
            if escape {
                escape = false;
            } else if c == '\\' {
                escape = true;
            } else if c == '"' {
                in_str = false;
            }
            continue;
        }
        if c == '"' {
            in_str = true;
        } else if c == open {
            if depth == 0 && open != close {
                // first open starts here; count below
            }
            depth += 1;
        } else if c == close {
            depth -= 1;
            if depth == 0 {
                return Some(i);
            }
        }
    }
    None
}

fn parse_legacy_menu_options(body: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let Some(pos) = body.find("options") else { return out };
    let after = body[pos + "options".len()..].trim_start();
    if !after.starts_with('[') {
        return out;
    }
    let Some(close) = matching_close(after, '[', ']') else { return out };
    let inside = &after[1..close];
    let mut i = 0usize;
    let bytes = inside.as_bytes();
    while i < bytes.len() {
        let Some(rel) = inside[i..].find('(') else { break };
        let start = i + rel;
        let Some(end_rel) = matching_close(&inside[start..], '(', ')') else { break };
        let tuple = &inside[start + 1..start + end_rel];
        let parts = split_top_level_commas(tuple);
        if let Some(first) = parts.first() {
            let opt_id = first.trim().trim_start_matches(':').trim().to_string();
            if !opt_id.is_empty() && !opt_id.contains(char::is_whitespace) {
                for part in parts.iter().skip(1) {
                    let t = part.trim();
                    if t.starts_with('"') {
                        if let Some((text, _)) = parse_quoted_at(t) {
                            out.push((opt_id, text));
                            break;
                        }
                    }
                }
            }
        }
        i = start + end_rel + 1;
    }
    out
}

fn parse_core_menu_options(body: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    for line in body.lines() {
        if depth == 0 {
            let t = strip_line_comment(line).trim();
            if let Some(rest) = t.strip_prefix("option ") {
                let tokens = split_quoted_tokens(rest.trim_end_matches('{').trim());
                if tokens.len() >= 2 {
                    let opt_id = tokens[0].trim_end_matches('.').to_string();
                    if tokens[1].starts_with('"') {
                        if let Some((text, _)) = parse_quoted_at(&tokens[1]) {
                            if !opt_id.is_empty() && !opt_id.contains(char::is_whitespace) {
                                out.push((opt_id, text));
                            }
                        }
                    }
                }
            }
        }
        depth += brace_delta(line);
    }
    out
}

fn process_record(
    kind: &str,
    id: &str,
    body: &str,
    rel: &str,
    header_line: usize,
    catalog: &mut SourceCatalog,
) {
    let mut strings: BTreeMap<String, (String, usize)> = BTreeMap::new();
    let mut depth = 0i32;
    for (idx, line) in body.lines().enumerate() {
        if depth == 0 {
            if let Some((field, text, _)) = parse_field_line(line) {
                strings.entry(field).or_insert((text, header_line + idx + 1));
            }
        }
        depth += brace_delta(line);
        if depth < 0 {
            depth = 0;
        }
    }
    let Some((file, prefix, full_prefix)) = kind_table_prefix(kind) else { return };
    let get = |name: &str| strings.get(name).map(|(t, l)| (t.clone(), *l));
    let mut emit = |key: String, source: String, line: usize| {
        catalog.insert(file, &key, &source, "uw", rel, line);
    };
    match kind {
        "troop" | "troops" => {
            if let Some((t, l)) = get("name") {
                emit(format!("{prefix}{id}"), t, l);
            }
            if let Some((t, l)) = get("plural_name") {
                emit(format!("{prefix}{id}_pl"), t, l);
            }
        }
        "item" | "items" => {
            if let Some((t, l)) = get("name") {
                emit(format!("{prefix}{id}"), t, l);
            }
            if let Some((t, l)) = get("plural_name") {
                emit(format!("{prefix}{id}_pl"), t, l);
            }
        }
        "party" | "parties" | "faction" | "factions" | "party_template" | "party_templates"
        | "item_modifier" | "item_modifiers" => {
            if let Some((t, l)) = get("name") {
                emit(format!("{prefix}{id}"), t, l);
            }
        }
        "quest" | "quests" => {
            if let Some((t, l)) = get("quest_name").or_else(|| get("name")) {
                emit(format!("{prefix}{id}"), t, l);
            }
        }
        "skill" | "skills" => {
            if let Some((t, l)) = get("name") {
                emit(format!("{prefix}{id}"), t, l);
            }
            if let Some((t, l)) = get("description") {
                emit(format!("{prefix}{id}_desc"), t, l);
            }
        }
        "info_page" | "info_pages" => {
            if let Some((t, l)) = get("name") {
                emit(format!("{prefix}{id}"), t, l);
            }
            if let Some((t, l)) = get("field_3") {
                emit(format!("{prefix}{id}_text"), t, l);
            }
        }
        "string" | "strings" => {
            if let Some((t, l)) = get("field_2").or_else(|| get("text")) {
                emit(format!("{prefix}{id}"), t, l);
            }
        }
        "quick_string" | "quick_strings" => {
            if let Some((t, l)) = get("field_2").or_else(|| get("text")) {
                emit(format!("{prefix}{id}"), t, l);
            }
        }
        "menu" | "menus" => {
            if let Some((t, l)) = get("text") {
                emit(format!("{prefix}{id}"), t, l);
            }
            for (opt, text) in parse_legacy_menu_options(body) {
                emit(format!("mno_{opt}"), text, header_line);
            }
            for (opt, text) in parse_core_menu_options(body) {
                emit(format!("mno_{opt}"), text, header_line);
            }
        }
        "dialog" | "dialogs" => {
            if let Some((t, l)) = get("dialog_text").or_else(|| get("text")) {
                emit(id.to_string(), t, l);
            }
        }
        _ => {}
    }
    // `name_<code> "…"` project-only lines: record full id -> language.
    if !full_prefix.is_empty() {
        let full_id = format!("{full_prefix}{id}");
        for (field, (text, _)) in &strings {
            if let Some(lang) = field.strip_prefix("name_") {
                if !lang.is_empty() && lang.chars().all(|c| c.is_ascii_alphabetic()) {
                    catalog
                        .names
                        .entry(lang.to_string())
                        .or_default()
                        .entry(file.to_string())
                        .or_default()
                        .insert(full_id.clone(), text.clone());
                }
            }
        }
        if let Some(lang) = id.strip_prefix("name_") {
            let _ = lang;
        }
    }
}

fn skip_uw_dir(name: &str) -> bool {
    matches!(
        name,
        ".git" | "target" | ".uw-studio" | "records" | "languages" | "node_modules" | "_yerel"
    )
}

fn collect_uw_files(dir: &Path, root: &Path, depth: usize, out: &mut Vec<PathBuf>, total: &mut u64) {
    if depth > 5 || out.len() >= 400 || *total >= 16 * 1024 * 1024 {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else { return };
    let mut paths: Vec<PathBuf> = rd.filter_map(|e| e.ok().map(|e| e.path())).collect();
    paths.sort();
    for path in paths {
        if out.len() >= 400 || *total >= 16 * 1024 * 1024 {
            return;
        }
        if path.is_dir() {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if !skip_uw_dir(name) {
                collect_uw_files(&path, root, depth + 1, out, total);
            }
        } else if path.extension().is_some_and(|e| e == "uw") {
            let size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            if *total + size <= 16 * 1024 * 1024 {
                *total += size;
                out.push(path.clone());
            }
        }
    }
    let _ = root;
}

fn scan_uw_text(text: &str, rel: &str, catalog: &mut SourceCatalog) {
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let mut i = 0usize;
    while i < lines.len() {
        let line = lines[i];
        let trimmed = strip_line_comment(line).trim();
        // `extend menu.<id> { option ... }` adds option texts only.
        if let Some(rest) = trimmed.strip_prefix("extend menu.") {
            if rest.contains('{') && trimmed.ends_with('{') {
                let mut depth = brace_delta(line);
                let mut body = String::new();
                let mut j = i + 1;
                while j < lines.len() && depth > 0 {
                    depth += brace_delta(lines[j]);
                    body.push_str(lines[j]);
                    j += 1;
                }
                for (opt, opt_text) in parse_core_menu_options(&body) {
                    catalog.insert(
                        "game_menus.csv",
                        &format!("mno_{opt}"),
                        &opt_text,
                        "uw",
                        rel,
                        i + 1,
                    );
                }
                i = j;
                continue;
            }
        }
        if let Some((kind, id, _)) = parse_record_header(line) {
            let mut depth = brace_delta(line);
            if depth > 0 {
                let mut body = String::new();
                let mut j = i + 1;
                while j < lines.len() && depth > 0 {
                    depth += brace_delta(lines[j]);
                    body.push_str(lines[j]);
                    j += 1;
                }
                process_record(&kind, &id, &body, rel, i + 1, catalog);
                i = j;
                continue;
            }
            // Header and closing brace on the same line: empty body.
            process_record(&kind, &id, "", rel, i + 1, catalog);
        }
        i += 1;
    }
}

fn load_english_csv_sources(project: &Path, source_lang: &str, catalog: &mut SourceCatalog) -> Result<(), String> {
    validate_component(source_lang, "language code")?;
    let dir = project.join("languages").join(source_lang);
    let Ok(rd) = fs::read_dir(&dir) else { return Ok(()) };
    let mut paths: Vec<PathBuf> = rd
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_file() && p.extension().is_some_and(|x| x == "csv"))
        .collect();
    paths.sort();
    for path in paths {
        let Some(file) = path.file_name().and_then(|n| n.to_str()) else { continue };
        let rel = format!("languages/{source_lang}/{file}");
        let Ok(bytes) = fs::read(&path) else { continue };
        let doc = CsvDoc::parse_bytes(&bytes);
        if !doc.utf8_valid {
            continue;
        }
        for line in &doc.lines {
            if line.kind != LineKind::Active {
                continue;
            }
            let (Some(key), Some(value)) = (line.key.as_ref(), line.value.as_ref()) else { continue };
            let entry = catalog.by_file.get(file).and_then(|m| m.get(key));
            if entry.is_none() {
                catalog
                    .by_file
                    .entry(file.to_string())
                    .or_default()
                    .insert(
                        key.clone(),
                        SourceEntry {
                            source: value.clone(),
                            origin: "csv".to_string(),
                            file: rel.clone(),
                            line: line.line_no,
                        },
                    );
            }
        }
    }
    Ok(())
}

/// Extracts source texts from `.uw` records (and fallback English CSVs) under `project`.
pub fn extract_sources(project: &Path, source_lang: &str) -> Result<SourceCatalog, String> {
    let mut catalog = SourceCatalog::default();
    let mut files = Vec::new();
    let mut total = 0u64;
    collect_uw_files(project, project, 0, &mut files, &mut total);
    files.sort();
    for path in files {
        let Ok(bytes) = fs::read(&path) else { continue };
        let Ok(text) = String::from_utf8(bytes) else { continue };
        let rel = path
            .strip_prefix(project)
            .map(normalize_rel)
            .unwrap_or_else(|_| normalize_rel(&path));
        scan_uw_text(&text, &rel, &mut catalog);
    }
    load_english_csv_sources(project, source_lang, &mut catalog)?;
    Ok(catalog)
}

/// Kit dialog key rule (`process_dialogs.py` `create_auto_id2`): `dlga_<in>:<out>`, repeated
/// with a different text gets `.1`, `.2`, ...; the same text on the same pair reuses the id.
pub struct DialogIdAllocator {
    known: HashMap<String, String>,
}

impl DialogIdAllocator {
    pub fn new() -> Self {
        DialogIdAllocator { known: HashMap::new() }
    }

    pub fn allocate(&mut self, input: &str, output: &str, text: &str) -> String {
        let base = format!("dlga_{input}:{output}");
        if let Some(existing) = self.known.get(&base) {
            if existing == text {
                return base;
            }
        } else {
            self.known.insert(base.clone(), text.to_string());
            return base;
        }
        let mut number = 1u32;
        loop {
            let candidate = format!("{base}.{number}");
            if let Some(existing) = self.known.get(&candidate) {
                if existing == text {
                    return candidate;
                }
                number += 1;
            } else {
                self.known.insert(candidate.clone(), text.to_string());
                return candidate;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Language scan, status derivation, stats, checks
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    pub code: String,
    pub severity: String,
    pub file: String,
    pub line: usize,
    pub key: Option<String>,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub help: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Unit {
    pub lang: String,
    pub file: String,
    pub key: String,
    pub source: Option<String>,
    pub target: Option<String>,
    pub state: String,
    pub outdated: bool,
    pub baseline: bool,
    pub current_hash: Option<String>,
    pub stored_hash: Option<String>,
    pub origin: String,
    pub line: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_file: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_line: Option<usize>,
    pub warnings: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Counts {
    pub total: usize,
    pub translated: usize,
    pub reviewed: usize,
    pub missing: usize,
    pub outdated: usize,
    pub disabled: usize,
    pub orphan: usize,
    pub na: usize,
    pub warnings: usize,
    pub percent: f64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileScan {
    pub file: String,
    pub rel_path: String,
    pub fingerprint: String,
    pub utf8_valid: bool,
    pub bom: bool,
    pub line_ending: String,
    pub has_final_newline: bool,
    pub mixed_endings: bool,
    pub has_source_catalog: bool,
    pub units: Vec<Unit>,
    pub findings: Vec<Finding>,
    pub counts: Counts,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LangScan {
    pub lang: String,
    pub source_language: String,
    pub files: BTreeMap<String, FileScan>,
    pub counts: Counts,
    pub baseline_at: Option<String>,
    pub findings: Vec<Finding>,
}

impl LangScan {
    pub fn all_units(&self) -> impl Iterator<Item = &Unit> {
        self.files.values().flat_map(|f| f.units.iter())
    }

    pub fn find_unit(&self, key: &str) -> Option<&Unit> {
        self.all_units().find(|u| u.key == key)
    }
}

#[derive(Clone, Debug, Default)]
pub struct CheckOptions {
    pub include_info: bool,
    pub include_tr012: bool,
    pub codes: Option<HashSet<String>>,
}

impl CheckOptions {
    pub fn all() -> Self {
        CheckOptions {
            include_info: true,
            include_tr012: false,
            codes: None,
        }
    }
}

fn count_chars(s: &str) -> usize {
    s.chars().count()
}

fn placeholders(text: &str) -> Result<Vec<String>, bool> {
    let mut out = Vec::new();
    let mut brace_depth = 0i32;
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        match c {
            '{' => {
                brace_depth += 1;
                if brace_depth == 1 {
                    if let Some(rel) = text[i + 1..].find('}') {
                        let end = i + 1 + rel;
                        out.push(text[i..=end].to_string());
                    }
                }
            }
            '}' => {
                brace_depth -= 1;
                if brace_depth < 0 {
                    return Err(true);
                }
            }
            '%' => {
                if let Some((_, next)) = chars.peek().copied() {
                    if next == '%' {
                        chars.next();
                        continue;
                    }
                    let rest = &text[i + 1..];
                    let mut len = 0usize;
                    let mut valid = false;
                    for ch in rest.chars() {
                        if ch.is_ascii_digit() || ch == '.' || ch == '-' || ch == '+' || ch == ' ' || ch == '#' {
                            len += ch.len_utf8();
                        } else if matches!(ch, 's' | 'd' | 'i' | 'u' | 'f' | 'x' | 'X' | 'c') {
                            len += ch.len_utf8();
                            valid = true;
                            break;
                        } else {
                            break;
                        }
                    }
                    if !valid {
                        return Err(true);
                    }
                    out.push(text[i..i + 1 + len].to_string());
                } else {
                    return Err(true);
                }
            }
            _ => {}
        }
    }
    if brace_depth != 0 {
        return Err(true);
    }
    out.sort();
    Ok(out)
}

fn term_matches(source: &str, term: &GlossaryTerm) -> bool {
    let (hay, needle) = if term.case_sensitive {
        (source.to_string(), term.source.clone())
    } else {
        (source.to_lowercase(), term.source.to_lowercase())
    };
    if needle.is_empty() {
        return false;
    }
    if term.match_mode == "substring" {
        return hay.contains(&needle);
    }
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let mut start = 0usize;
    while let Some(rel) = hay[start..].find(&needle) {
        let at = start + rel;
        let before_ok = hay[..at].chars().next_back().is_none_or(|c| !is_word(c));
        let after = &hay[at + needle.len()..];
        let after_ok = after.chars().next().is_none_or(|c| !is_word(c));
        if before_ok && after_ok {
            return true;
        }
        start = at + needle.len();
    }
    false
}

fn text_contains(hay: &str, needle: &str, case_sensitive: bool) -> bool {
    if needle.is_empty() {
        return false;
    }
    if case_sensitive {
        hay.contains(needle)
    } else {
        hay.to_lowercase().contains(&needle.to_lowercase())
    }
}

fn leading_ws(s: &str) -> &str {
    let idx = s
        .char_indices()
        .find(|(_, c)| !c.is_whitespace())
        .map(|(i, _)| i)
        .unwrap_or(s.len());
    &s[..idx]
}

fn trailing_ws(s: &str) -> &str {
    let idx = s
        .char_indices()
        .rev()
        .find(|(_, c)| !c.is_whitespace())
        .map(|(i, c)| i + c.len_utf8())
        .unwrap_or(0);
    &s[idx..]
}

fn finding(
    code: &str,
    severity: &str,
    file: &str,
    line: usize,
    key: Option<&str>,
    message: String,
    help: Option<&str>,
) -> Finding {
    Finding {
        code: code.to_string(),
        severity: severity.to_string(),
        file: file.to_string(),
        line,
        key: key.map(str::to_string),
        message,
        help: help.map(str::to_string),
    }
}

fn check_unit_warnings(
    unit: &Unit,
    line: Option<usize>,
    glossary: &Glossary,
    lang: &str,
    options: &CheckOptions,
) -> Vec<Finding> {
    let mut out = Vec::new();
    let file = unit.file.as_str();
    let key = Some(unit.key.as_str());
    let ln = line.unwrap_or(0);
    let source = unit.source.as_deref().unwrap_or("");
    let target = unit.target.as_deref().unwrap_or("");
    let state = unit.state.as_str();
    let mut push = |code: &str, sev: &str, msg: String, help: Option<&str>| {
        if let Some(codes) = &options.codes {
            if !codes.contains(code) {
                return;
            }
        }
        if sev == "info" && !options.include_info {
            return;
        }
        if code == "TR012" && !options.include_tr012 {
            return;
        }
        out.push(finding(code, sev, file, ln, key, msg, help));
    };

    if !source.is_empty() && !target.is_empty() && state != "disabled" {
        match (placeholders(source), placeholders(target)) {
            (Ok(a), Ok(b)) => {
                if a != b {
                    push(
                        "TR001",
                        "error",
                        format!("placeholder set differs: source {a:?}, target {b:?}"),
                        Some("keep {…} and %s/%d placeholders identical"),
                    );
                }
            }
            (Err(_), _) | (_, Err(_)) => {
                push(
                    "TR002",
                    "error",
                    "unbalanced braces or invalid percent token".to_string(),
                    Some("check { } pairs and %s/%d/%.2f tokens"),
                );
            }
        }
        if target == source {
            let exempt = glossary.terms.iter().any(|t| {
                t.language == lang
                    && t.do_not_translate
                    && !t.source.is_empty()
                    && term_matches(source, t)
            });
            if !exempt {
                push(
                    "TR004",
                    "warning",
                    "target equals source (untranslated copy?)".to_string(),
                    Some("translate or escape it from the glossary with do_not_translate"),
                );
            }
        }
        if leading_ws(source) != leading_ws(target) || trailing_ws(source) != trailing_ws(target) {
            push(
                "TR011",
                "info",
                "leading/trailing whitespace differs from source".to_string(),
                None,
            );
        }
    }
    if state == "untranslated" {
        push(
            "TR003",
            "info",
            "missing translation (source is not empty)".to_string(),
            None,
        );
    }
    if state != "disabled" && !target.is_empty() {
        for term in glossary.terms.iter().filter(|t| t.language == lang && !t.source.is_empty()) {
            if !term_matches(source, term) {
                continue;
            }
            if term.do_not_translate {
                if !text_contains(target, &term.source, term.case_sensitive) {
                    push(
                        "TR005",
                        "warning",
                        format!("glossary term `{}` should stay untranslated", term.source),
                        Some(&term.note),
                    );
                }
                continue;
            }
            if !term.translation.is_empty() && !text_contains(target, &term.translation, term.case_sensitive) {
                push(
                    "TR005",
                    "warning",
                    format!(
                        "glossary term `{}` -> `{}` is not applied",
                        term.source, term.translation
                    ),
                    Some(&term.note),
                );
            }
            for bad in &term.forbidden {
                if text_contains(target, bad, term.case_sensitive) {
                    push(
                        "TR005",
                        "warning",
                        format!("forbidden glossary form `{bad}` is present"),
                        Some(&term.note),
                    );
                }
            }
        }
    }
    if unit.outdated {
        push(
            "TR013",
            "info",
            "source changed since baseline (outdated)".to_string(),
            Some("compare with the new source; baseline after review"),
        );
    } else if unit.source.as_deref().is_some_and(|s| !s.is_empty()) && !unit.baseline && state != "n/a" {
        push(
            "TR014",
            "info",
            "no baseline: source could not be verified".to_string(),
            Some("run baseline ('Kaynağı temel al')"),
        );
    }
    if unit.warnings.iter().any(|w| w == "TR015") {
        push(
            "TR015",
            "info",
            "CSV text differs but the .uw name_<code> line wins at build".to_string(),
            Some("edit the record name (.uw) instead of the CSV row"),
        );
    }
    if options.include_tr012 || options.codes.as_ref().is_some_and(|c| c.contains("TR012")) {
        if target.chars().any(|c| c.is_control() && c != '\t' && c != '\n' && c != '\r') {
            push(
                "TR012",
                "warning",
                "control character in target".to_string(),
                None,
            );
        }
    }
    out
}

fn finalize_counts(units: &[&Unit], findings: &[Finding]) -> Counts {
    let mut c = Counts::default();
    c.total = units.len();
    for u in units {
        match u.state.as_str() {
            "translated" => c.translated += 1,
            "reviewed" => {
                c.reviewed += 1;
                c.translated += 1;
            }
            "untranslated" => c.missing += 1,
            "disabled" => c.disabled += 1,
            "n/a" => c.na += 1,
            _ => {}
        }
        if u.outdated {
            c.outdated += 1;
        }
        if u.warnings.iter().any(|w| w == "TR007") {
            c.orphan += 1;
        }
        // Missing/outdated/no-baseline are statuses, not "warned" counts.
        if u.warnings
            .iter()
            .any(|w| !matches!(w.as_str(), "TR003" | "TR013" | "TR014"))
        {
            c.warnings += 1;
        }
    }
    let eligible = c.total.saturating_sub(c.na + c.disabled);
    c.percent = if eligible == 0 {
        0.0
    } else {
        (c.translated as f64 * 100.0 / eligible as f64 * 10.0).round() / 10.0
    };
    let _ = findings;
    c
}

/// Scans one language folder and derives unit states, outdated flags and checks.
pub fn scan_language(
    project: &Path,
    lang: &str,
    source_lang: &str,
    glossary: &Glossary,
    state: &TrState,
    catalog: &SourceCatalog,
    options: &CheckOptions,
) -> Result<LangScan, String> {
    validate_component(lang, "language code")?;
    let dir = project.join("languages").join(lang);
    let mut file_names: Vec<String> = Vec::new();
    if dir.is_dir() {
        let rd = fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        for entry in rd.flatten() {
            let path = entry.path();
            if path.is_file() && path.extension().is_some_and(|e| e == "csv") {
                if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                    file_names.push(name.to_string());
                }
            }
        }
    }
    // Source-catalog files without a CSV yet are still shown (all rows missing; saving creates
    // the file with the template BOM).
    let mut name_set: BTreeSet<String> = file_names.into_iter().collect();
    for file in catalog.by_file.keys() {
        if validate_csv_file(file).is_ok() {
            name_set.insert(file.clone());
        }
    }
    let file_names: Vec<String> = name_set.into_iter().collect();
    let lang_state = state.languages.get(lang).cloned().unwrap_or_default();
    let names_for_lang = catalog.names.get(lang);
    let mut files = BTreeMap::new();
    let mut lang_findings = Vec::new();
    let mut all_counts = Counts::default();

    for file in file_names {
        let stem = validate_csv_file(&file)?;
        let path = dir.join(&file);
        let bytes = match fs::read(&path) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        let fingerprint = sha256_hex(&bytes);
        let doc = CsvDoc::parse_bytes(&bytes);
        let mut file_findings: Vec<Finding> = Vec::new();
        let rel_path = format!("languages/{lang}/{file}");
        if !doc.utf8_valid {
            file_findings.push(finding(
                "TR010",
                "error",
                &file,
                1,
                None,
                "file is not valid UTF-8 (read-only; it is never converted silently)".to_string(),
                Some("convert explicitly with a backup and game test (P1)"),
            ));
        }
        if doc.mixed_endings() {
            file_findings.push(finding(
                "TR010",
                "info",
                &file,
                1,
                None,
                format!("mixed line endings (CRLF: {}, LF: {})", doc.crlf_count(), doc.lf_count()),
                None,
            ));
        }
        if !doc.lines.is_empty() && !doc.has_final_newline() {
            file_findings.push(finding(
                "TR010",
                "info",
                &file,
                doc.lines.last().map(|l| l.line_no).unwrap_or(1),
                None,
                "file has no final newline (preserved)".to_string(),
                None,
            ));
        }
        for (idx, line) in doc.lines.iter().enumerate() {
            if line.raw.contains('\0') {
                file_findings.push(finding(
                    "TR009",
                    "error",
                    &file,
                    line.line_no,
                    line.key.as_deref(),
                    "NUL byte in line".to_string(),
                    None,
                ));
            }
            if line.kind == LineKind::Malformed {
                file_findings.push(finding(
                    "TR009",
                    "error",
                    &file,
                    line.line_no,
                    None,
                    "malformed row: expected key|text".to_string(),
                    Some("disable a bad row with ; or fix its key|text shape"),
                ));
            }
            // Duplicate active keys: flag every occurrence after the first.
            if line.kind == LineKind::Active {
                if let Some(k) = line.key.as_deref() {
                    let first = doc.lines.iter().take(idx).any(|l| l.kind == LineKind::Active && l.key.as_deref() == Some(k));
                    if first {
                        file_findings.push(finding(
                            "TR006",
                            "warning",
                            &file,
                            line.line_no,
                            Some(k),
                            format!("duplicate key `{k}` (first active row wins)"),
                            None,
                        ));
                    }
                }
            }
        }

        let source_map = catalog.by_file.get(&file);
        let has_source_catalog = source_map.is_some_and(|m| !m.is_empty());
        let names_map = names_for_lang.and_then(|m| m.get(&file));

        // Ordered key list: CSV line order first, then source-only keys, then name-only keys.
        let mut keys: Vec<String> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        let mut first_line: HashMap<String, usize> = HashMap::new();
        let mut first_active: HashMap<String, String> = HashMap::new();
        let mut first_disabled: HashMap<String, (String, usize)> = HashMap::new();
        let mut active_dups: HashSet<String> = HashSet::new();
        for line in &doc.lines {
            match line.kind {
                LineKind::Active => {
                    if let Some(k) = &line.key {
                        if first_active.contains_key(k) {
                            active_dups.insert(k.clone());
                        } else {
                            first_active.insert(k.clone(), line.value.clone().unwrap_or_default());
                            first_line.entry(k.clone()).or_insert(line.line_no);
                        }
                        if seen.insert(k.clone()) {
                            keys.push(k.clone());
                        }
                    }
                }
                LineKind::Disabled => {
                    if let Some(k) = &line.key {
                        first_disabled
                            .entry(k.clone())
                            .or_insert((line.value.clone().unwrap_or_default(), line.line_no));
                        if seen.insert(k.clone()) {
                            keys.push(k.clone());
                        }
                    }
                }
                _ => {}
            }
        }
        if let Some(map) = source_map {
            for k in map.keys() {
                if seen.insert(k.clone()) {
                    keys.push(k.clone());
                }
            }
        }
        if let Some(map) = names_map {
            for k in map.keys() {
                if seen.insert(k.clone()) {
                    keys.push(k.clone());
                }
            }
        }

        let mut units: Vec<Unit> = Vec::new();
        let unit_warning_codes: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let _ = unit_warning_codes;
        for key in keys {
            let active = first_active.get(&key).cloned();
            let disabled = first_disabled.get(&key).cloned();
            let name_override = names_map.and_then(|m| m.get(&key)).cloned();
            let src_entry = source_map.and_then(|m| m.get(&key));
            let source = src_entry.map(|e| e.source.clone());
            let source_has_text = source.as_deref().is_some_and(|s| !s.is_empty());
            let meta_key = format!("{file}:{key}");
            let meta = lang_state.units.get(&meta_key).cloned().unwrap_or_default();
            let current_hash = if source_has_text {
                source.as_deref().map(hash_source)
            } else {
                None
            };
            let stored_hash = meta.source_hash.clone();
            let baseline = stored_hash.is_some();
            let outdated = baseline
                && source_has_text
                && stored_hash.as_deref() != current_hash.as_deref();
            let mut origin = "none";
            let target: Option<String>;
            let mut state_str;
            if let Some(n) = &name_override {
                target = Some(n.clone());
                origin = if active.is_some() { "both" } else { "name_line" };
                state_str = if meta.state.as_deref() == Some("reviewed") {
                    "reviewed"
                } else if n.is_empty() {
                    "untranslated"
                } else {
                    "translated"
                };
            } else if let Some(a) = &active {
                target = Some(a.clone());
                origin = "csv";
                state_str = if meta.state.as_deref() == Some("reviewed") {
                    "reviewed"
                } else if a.is_empty() && source_has_text {
                    "untranslated"
                } else if a.is_empty() && !source_has_text {
                    "n/a"
                } else {
                    "translated"
                };
            } else if let Some((d, _)) = &disabled {
                target = Some(d.clone());
                origin = "csv";
                state_str = "disabled";
            } else {
                target = None;
                state_str = if source_has_text { "untranslated" } else { "n/a" };
            }
            // Source empty or absent: a filled row is still a translation; an empty row is N/A.
            if !source_has_text && state_str != "disabled" {
                if target.as_deref().is_some_and(|t| !t.is_empty()) {
                    if state_str != "reviewed" {
                        state_str = "translated";
                    }
                } else {
                    state_str = "n/a";
                }
            }
            let line = first_line
                .get(&key)
                .copied()
                .or_else(|| disabled.as_ref().map(|(_, l)| *l))
                .or_else(|| src_entry.map(|e| if e.origin == "uw" { e.line } else { 0 }));
            let mut warnings: Vec<String> = Vec::new();
            if has_source_catalog
                && src_entry.is_none()
                && (active.is_some() || disabled.is_some() || name_override.is_some())
            {
                warnings.push("TR007".to_string());
                file_findings.push(finding(
                    "TR007",
                    "warning",
                    &file,
                    line.unwrap_or(0),
                    Some(&key),
                    format!("orphan key `{key}`: not in the source catalog"),
                    Some("keep it; optionally disable/archive it"),
                ));
            }
            if let Some(a) = &active {
                if let Some(n) = &name_override {
                    if a != n {
                        warnings.push("TR015".to_string());
                    }
                }
            }
            if active_dups.contains(&key) {
                warnings.push("TR006".to_string());
            }
            let mut unit = Unit {
                lang: lang.to_string(),
                file: file.clone(),
                key: key.clone(),
                source: source.clone(),
                target: target.clone(),
                state: state_str.to_string(),
                outdated,
                baseline,
                current_hash,
                stored_hash,
                origin: origin.to_string(),
                line,
                source_file: src_entry.map(|e| e.file.clone()),
                source_line: src_entry.map(|e| e.line),
                warnings,
                note: meta.note.clone(),
            };
            // TR015 is emitted as a unit finding when active + name override differ.
            let mut unit_findings = check_unit_warnings(&unit, line, glossary, lang, options);
            if let Some(a) = &active {
                if let Some(n) = &name_override {
                    if a != n && options.codes.as_ref().is_none_or(|c| c.contains("TR015")) {
                        unit_findings.push(finding(
                            "TR015",
                            "info",
                            &file,
                            line.unwrap_or(0),
                            Some(&key),
                            "CSV text differs from the .uw name_<code> line, which wins".to_string(),
                            Some("edit the record name in .uw"),
                        ));
                    }
                }
            }
            for f in &unit_findings {
                if !unit.warnings.contains(&f.code) {
                    unit.warnings.push(f.code.clone());
                }
                file_findings.push(f.clone());
            }
            let _ = &mut unit;
            units.push(unit);
            let _ = stem;
        }

        // TR008: `.N` order shift / no-base `.N` detection for dialog files.
        let is_dialog = file == "dialogs.csv";
        if is_dialog {
            let key_list: Vec<String> = units.iter().map(|u| u.key.clone()).collect();
            let key_set: HashSet<&str> = key_list.iter().map(String::as_str).collect();
            if let Some(snapshot) = lang_state.dialog_order.get(&file) {
                let shift = snapshot != &key_list && key_list.iter().any(|k| k.contains(".1"));
                if shift {
                    file_findings.push(finding(
                        "TR008",
                        "warning",
                        &file,
                        1,
                        None,
                        "dialog key order differs from the baseline snapshot (ORDER-SHIFT); nothing is remapped automatically".to_string(),
                        Some("compare .N texts side by side and baseline again"),
                    ));
                }
            }
            for u in units.iter_mut() {
                if let Some((base, _)) = u.key.rsplit_once('.') {
                    if !base.is_empty() && u.key[base.len() + 1..].chars().all(|c| c.is_ascii_digit()) {
                        if !key_set.contains(base) {
                            u.warnings.push("TR008".to_string());
                            let ln = u.line.unwrap_or(0);
                            file_findings.push(finding(
                                "TR008",
                                "warning",
                                &file,
                                ln,
                                Some(&u.key),
                                format!("numbered dialog key `{}` has no base key `{base}`", u.key),
                                None,
                            ));
                        }
                    }
                }
            }
        }

        let unit_refs: Vec<&Unit> = units.iter().collect();
        let counts = finalize_counts(&unit_refs, &file_findings);
        all_counts.total += counts.total;
        all_counts.translated += counts.translated;
        all_counts.reviewed += counts.reviewed;
        all_counts.missing += counts.missing;
        all_counts.outdated += counts.outdated;
        all_counts.disabled += counts.disabled;
        all_counts.orphan += counts.orphan;
        all_counts.na += counts.na;
        all_counts.warnings += counts.warnings;
        lang_findings.extend(file_findings.iter().cloned());
        files.insert(
            file.clone(),
            FileScan {
                file,
                rel_path,
                fingerprint,
                utf8_valid: doc.utf8_valid,
                bom: doc.bom,
                line_ending: doc.dominant_ending().to_string(),
                has_final_newline: doc.has_final_newline(),
                mixed_endings: doc.mixed_endings(),
                has_source_catalog,
                units,
                findings: file_findings,
                counts,
            },
        );
    }
    let eligible = all_counts.total.saturating_sub(all_counts.na + all_counts.disabled);
    all_counts.percent = if eligible == 0 {
        0.0
    } else {
        (all_counts.translated as f64 * 100.0 / eligible as f64 * 10.0).round() / 10.0
    };
    Ok(LangScan {
        lang: lang.to_string(),
        source_language: source_lang.to_string(),
        files,
        counts: all_counts,
        baseline_at: lang_state.baseline_at,
        findings: lang_findings,
    })
}

/// Project stats for every language folder (or only `lang` when given).
pub fn compute_stats(project: &Path, lang: Option<&str>, source_lang: &str) -> Result<Value, String> {
    let state = load_state(project)?;
    let glossary = load_glossary(project)?;
    let catalog = extract_sources(project, source_lang)?;
    let langs = discover_languages(project)?;
    let options = CheckOptions::all();
    let mut out_langs = Vec::new();
    let selected: Vec<String> = match lang {
        Some(l) => vec![l.to_string()],
        None => langs.clone(),
    };
    for l in selected {
        let scan = scan_language(project, &l, source_lang, &glossary, &state, &catalog, &options)?;
        let files: Vec<Value> = scan
            .files
            .values()
            .map(|f| {
                json!({
                    "file": f.file,
                    "counts": f.counts,
                    "utf8Valid": f.utf8_valid,
                    "hasSourceCatalog": f.has_source_catalog,
                })
            })
            .collect();
        out_langs.push(json!({
            "lang": l,
            "counts": scan.counts,
            "baselineAt": scan.baseline_at,
            "files": files,
        }));
    }
    Ok(json!({
        "format": "uw-tr-stats/1",
        "sourceLanguage": source_lang,
        "languages": out_langs,
    }))
}

/// Discovers language folders under `languages/` (ignoring `_base*` template folders and dot dirs)
/// plus explicit `[languages.<code>]` entries in `uw.toml`.
pub fn discover_languages(project: &Path) -> Result<Vec<String>, String> {
    let mut langs = BTreeSet::new();
    let dir = project.join("languages");
    if dir.is_dir() {
        let rd = fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        for entry in rd.flatten() {
            if entry.path().is_dir() {
                if let Some(name) = entry.file_name().to_str() {
                    if !name.starts_with('_') && !name.starts_with('.') {
                        langs.insert(name.to_string());
                    }
                }
            }
        }
    }
    if let Ok(text) = fs::read_to_string(project.join("uw.toml")) {
        for line in text.lines() {
            let t = line.trim();
            if let Some(rest) = t.strip_prefix("[languages.") {
                if let Some(code) = rest.strip_suffix(']') {
                    let code = code.trim().trim_matches('"');
                    if !code.is_empty() {
                        langs.insert(code.to_string());
                    }
                }
            }
        }
    }
    Ok(langs.into_iter().collect())
}

/// Runs checks for one language (or all languages when `lang` is None).
pub fn run_checks(
    project: &Path,
    lang: Option<&str>,
    source_lang: &str,
    options: &CheckOptions,
) -> Result<Value, String> {
    let state = load_state(project)?;
    let glossary = load_glossary(project)?;
    let catalog = extract_sources(project, source_lang)?;
    let langs: Vec<String> = match lang {
        Some(l) => vec![l.to_string()],
        None => discover_languages(project)?,
    };
    let mut findings: Vec<Value> = Vec::new();
    let mut errors = 0usize;
    let mut warnings = 0usize;
    for l in langs {
        let scan = scan_language(project, &l, source_lang, &glossary, &state, &catalog, options)?;
        for f in &scan.findings {
            if let Some(codes) = &options.codes {
                if !codes.contains(&f.code) {
                    continue;
                }
            }
            if f.severity == "info" && !options.include_info {
                continue;
            }
            if f.code == "TR012" && !options.include_tr012 {
                continue;
            }
            match f.severity.as_str() {
                "error" => errors += 1,
                "warning" => warnings += 1,
                _ => {}
            }
            let mut v = serde_json::to_value(f).map_err(|e| e.to_string())?;
            if let Some(obj) = v.as_object_mut() {
                obj.insert("lang".into(), json!(l));
            }
            findings.push(v);
        }
    }
    Ok(json!({
        "format": "uw-tr-check/1",
        "summary": {"errors": errors, "warnings": warnings, "findings": findings.len()},
        "findings": findings,
    }))
}

// ---------------------------------------------------------------------------
// Mutating operations: save unit, state, disable/enable, baseline
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveOutcome {
    pub file: String,
    pub key: String,
    pub outcome: String,
    pub line: usize,
    pub fingerprint: String,
    pub backup: Option<String>,
}

fn csv_path(project: &Path, lang: &str, file: &str) -> Result<PathBuf, String> {
    validate_component(lang, "language code")?;
    validate_csv_file(file)?;
    Ok(project.join("languages").join(lang).join(file))
}

fn ensure_state_lang<'a>(state: &'a mut TrState, lang: &str) -> &'a mut LangState {
    state.languages.entry(lang.to_string()).or_default()
}

fn template_bom(project: &Path, lang: &str, source_lang: &str, file: &str) -> bool {
    for other in [source_lang, lang] {
        let p = project.join("languages").join(other).join(file);
        if let Ok(bytes) = fs::read(&p) {
            if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
                return true;
            }
        }
    }
    let languages = project.join("languages");
    if let Ok(rd) = fs::read_dir(&languages) {
        let mut dirs: Vec<PathBuf> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        dirs.sort();
        for dir in dirs {
            let p = dir.join(file);
            if let Ok(bytes) = fs::read(&p) {
                return bytes.starts_with(&[0xEF, 0xBB, 0xBF]);
            }
        }
    }
    false
}

/// Saves one translation row. Checks the expected old text / fingerprint, backs up the original
/// file under `.uw-studio/backups/ceviri/`, writes the CSV atomically (untouched bytes stay),
/// updates `state.json`, `history.jsonl` and `tm.jsonl`.
pub fn save_unit(
    project: &Path,
    lang: &str,
    file: &str,
    key: &str,
    text: &str,
    expected_old: Option<&str>,
    expected_fingerprint: Option<&str>,
    source_lang: &str,
) -> Result<SaveOutcome, String> {
    let path = csv_path(project, lang, file)?;
    let existing_bytes = match fs::read(&path) {
        Ok(b) => Some(b),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    if let Some(bytes) = &existing_bytes {
        let fp = sha256_hex(bytes);
        if let Some(expected) = expected_fingerprint {
            if expected != fp {
                return Err("file changed externally since it was loaded; reload before saving".to_string());
            }
        }
    } else if expected_fingerprint.is_some() {
        return Err("file no longer exists; reload before saving".to_string());
    }
    let mut doc = match &existing_bytes {
        Some(bytes) => {
            let doc = CsvDoc::parse_bytes(bytes);
            if !doc.utf8_valid {
                return Err(format!("{file} is not valid UTF-8; read-only"));
            }
            doc
        }
        None => CsvDoc::empty_with(template_bom(project, lang, source_lang, file)),
    };
    let current = doc.active_value(key).map(str::to_string);
    let is_active = doc.has_active(key);
    if let Some(old) = expected_old {
        if !is_active || current.as_deref() != Some(old) {
            return Err(format!(
                "conflict for `{key}`: expected old text differs from the file (file changed externally?)"
            ));
        }
    } else if is_active {
        return Err(format!("conflict for `{key}`: row already exists"));
    }
    let backup = if existing_bytes.is_some() {
        backup_file(project, &path)?
    } else {
        None
    };
    let outcome = doc.set_value(key, text)?;
    write_atomic(&path, &doc.to_bytes())?;
    let new_fp = sha256_hex(&doc.to_bytes());
    let mut state = load_state(project)?;
    let ls = ensure_state_lang(&mut state, lang);
    let unit_key = format!("{file}:{key}");
    let meta = ls.units.entry(unit_key.clone()).or_default();
    let now = now_iso();
    meta.state = Some("translated".to_string());
    meta.updated_at = Some(now.clone());
    meta.by = Some("yerel".to_string());
    if text.trim().is_empty() {
        meta.state = Some("translated".to_string());
    }
    save_state(project, &state)?;
    record_history(project, "edit", &format!("{lang}/{unit_key}"), current.as_deref().unwrap_or(""), text)?;
    // TM: store source/target pair with context when the source is known.
    if !text.is_empty() {
        let catalog = extract_sources(project, source_lang).unwrap_or_default();
        if let Some(source) = catalog.source(file, key) {
            if !source.is_empty() {
                let entry = TmEntry {
                    source: source.to_string(),
                    target: text.to_string(),
                    language: lang.to_string(),
                    context: file.to_string(),
                    origin: unit_key.clone(),
                    state: "translated".to_string(),
                    at: now,
                };
                let _ = record_tm(project, &entry);
            }
        }
    }
    Ok(SaveOutcome {
        file: file.to_string(),
        key: key.to_string(),
        outcome: match outcome {
            SetOutcome::Updated(_) => "updated".to_string(),
            SetOutcome::Added(_) => "added".to_string(),
        },
        line: match outcome {
            SetOutcome::Updated(n) | SetOutcome::Added(n) => n,
        },
        fingerprint: new_fp,
        backup: backup.map(|p| normalize_rel(p.strip_prefix(project).unwrap_or(&p))),
    })
}

/// Sets review state (`reviewed` / `translated`) and optional note for one or more units.
pub fn set_unit_state(
    project: &Path,
    lang: &str,
    units: &[(String, String)],
    new_state: &str,
    note: Option<&str>,
    source_lang: &str,
) -> Result<usize, String> {
    if !matches!(new_state, "reviewed" | "translated") {
        return Err(format!("invalid state: {new_state}"));
    }
    let mut state = load_state(project)?;
    let catalog = extract_sources(project, source_lang).unwrap_or_default();
    let glossary = Glossary::default();
    let options = CheckOptions::default();
    let scan = scan_language(project, lang, source_lang, &glossary, &state, &catalog, &options).ok();
    let now = now_iso();
    let mut changed = 0usize;
    for (file, key) in units {
        let unit_key = format!("{file}:{key}");
        let ls = ensure_state_lang(&mut state, lang);
        let meta = ls.units.entry(unit_key.clone()).or_default();
        meta.state = Some(new_state.to_string());
        meta.updated_at = Some(now.clone());
        meta.by = Some("yerel".to_string());
        if let Some(n) = note {
            meta.note = Some(n.to_string());
        }
        if new_state == "reviewed" {
            let current_hash = scan
                .as_ref()
                .and_then(|s| s.files.get(file))
                .and_then(|f| f.units.iter().find(|u| u.key == *key))
                .and_then(|u| u.current_hash.clone());
            if let Some(h) = current_hash {
                meta.source_hash = Some(h.clone());
                meta.source_at = Some(now.clone());
            }
        }
        changed += 1;
    }
    save_state(project, &state)?;
    let unit_list: Vec<String> = units.iter().map(|(f, k)| format!("{lang}/{f}:{k}")).collect();
    record_history(project, &format!("state:{new_state}"), &unit_list.join(","), "", note.unwrap_or(""))?;
    Ok(changed)
}

/// Disables (`;`) or enables (removes one `;`) one unit row, atomically with backup.
pub fn toggle_disabled(
    project: &Path,
    lang: &str,
    file: &str,
    key: &str,
    disable: bool,
) -> Result<bool, String> {
    let path = csv_path(project, lang, file)?;
    let bytes = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut doc = CsvDoc::parse_bytes(&bytes);
    if !doc.utf8_valid {
        return Err(format!("{file} is not valid UTF-8; read-only"));
    }
    let changed = if disable {
        doc.disable(key)?
    } else {
        doc.enable(key)?
    };
    if !changed {
        return Ok(false);
    }
    backup_file(project, &path)?;
    write_atomic(&path, &doc.to_bytes())?;
    let mut state = load_state(project)?;
    let ls = ensure_state_lang(&mut state, lang);
    let meta = ls.units.entry(format!("{file}:{key}")).or_default();
    meta.updated_at = Some(now_iso());
    meta.by = Some("yerel".to_string());
    save_state(project, &state)?;
    record_history(
        project,
        if disable { "disable" } else { "enable" },
        &format!("{lang}/{file}:{key}"),
        "",
        "",
    )?;
    Ok(true)
}

/// "Kaynağı temel al": records current source hashes + dialog order snapshots without touching
/// any CSV. An optional `file` limits the baseline to one file.
pub fn apply_baseline(
    project: &Path,
    lang: &str,
    file: Option<&str>,
    source_lang: &str,
) -> Result<usize, String> {
    let mut state = load_state(project)?;
    let glossary = load_glossary(project)?;
    let catalog = extract_sources(project, source_lang)?;
    let options = CheckOptions::default();
    let scan = scan_language(project, lang, source_lang, &glossary, &state, &catalog, &options)?;
    let now = now_iso();
    let mut count = 0usize;
    let mut order_updates: Vec<(String, Vec<String>)> = Vec::new();
    let ls = ensure_state_lang(&mut state, lang);
    for (fname, fscan) in &scan.files {
        if file.is_some_and(|f| f != fname) {
            continue;
        }
        for unit in &fscan.units {
            let Some(hash) = &unit.current_hash else { continue };
            let meta = ls.units.entry(format!("{fname}:{}", unit.key)).or_default();
            meta.source_hash = Some(hash.clone());
            meta.source_at = Some(now.clone());
            meta.source_preview = unit
                .source
                .as_deref()
                .map(|s| s.chars().take(80).collect::<String>());
            count += 1;
        }
        if fname == "dialogs.csv" {
            order_updates.push((fname.clone(), fscan.units.iter().map(|u| u.key.clone()).collect()));
        }
    }
    for (fname, order) in order_updates {
        ls.dialog_order.insert(fname, order);
    }
    ls.baseline_at = Some(now);
    save_state(project, &state)?;
    Ok(count)
}

// ---------------------------------------------------------------------------
// Import / export formats
// ---------------------------------------------------------------------------

fn csv_escape_field(s: &str, delim: char) -> String {
    if s.contains(delim) || s.contains('"') || s.contains('\n') || s.contains('\r') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn csv_parse_records(text: &str, delim: char) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut in_quote = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if in_quote {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    in_quote = false;
                }
            } else {
                field.push(c);
            }
        } else if c == '"' && field.is_empty() {
            in_quote = true;
        } else if c == delim {
            row.push(std::mem::take(&mut field));
        } else if c == '\n' {
            if field.ends_with('\r') {
                field.pop();
            }
            row.push(std::mem::take(&mut field));
            rows.push(std::mem::take(&mut row));
        } else {
            field.push(c);
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows
}

fn status_for_unit(unit: &Unit) -> String {
    if unit.outdated {
        "outdated".to_string()
    } else {
        unit.state.clone()
    }
}

/// Serializes units to the bilingual CSV/TSV format (`key,source,target,context,status,note`).
pub fn units_to_bilingual(units: &[&Unit], meta: &TrState, lang: &str, delimiter: char) -> String {
    let mut out = String::from("\u{feff}");
    let cols = ["key", "source", "target", "context", "status", "note"];
    out.push_str(&cols.join(&delimiter.to_string()));
    out.push_str("\r\n");
    let ls = meta.languages.get(lang);
    for u in units {
        let note = ls
            .and_then(|l| l.units.get(&format!("{}:{}", u.file, u.key)))
            .and_then(|m| m.note.clone())
            .unwrap_or_default();
        let row = [
            u.key.clone(),
            u.source.clone().unwrap_or_default(),
            u.target.clone().unwrap_or_default(),
            u.file.clone(),
            status_for_unit(u),
            note,
        ];
        let line: Vec<String> = row.iter().map(|f| csv_escape_field(f, delimiter)).collect();
        out.push_str(&line.join(&delimiter.to_string()));
        out.push_str("\r\n");
    }
    out
}

#[derive(Clone, Debug, Default)]
pub struct BilingualRow {
    pub key: String,
    pub source: Option<String>,
    pub target: String,
    pub file: Option<String>,
    pub status: Option<String>,
    pub note: Option<String>,
}

fn parse_bilingual(text: &str, delimiter: char) -> Result<(Vec<BilingualRow>, Vec<String>), String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let rows = csv_parse_records(text, delimiter);
    if rows.is_empty() {
        return Ok((Vec::new(), vec!["empty bilingual file".to_string()]));
    }
    let header: Vec<String> = rows[0].iter().map(|h| h.trim().trim_matches('"').to_lowercase()).collect();
    let idx = |name: &str| header.iter().position(|h| h == name);
    let Some(key_i) = idx("key") else {
        return Err("bilingual CSV header has no `key` column".to_string());
    };
    let mut warnings = Vec::new();
    if header.iter().any(|h| !matches!(h.as_str(), "key" | "source" | "target" | "context" | "status" | "note")) {
        warnings.push("unknown columns were ignored".to_string());
    }
    let mut out = Vec::new();
    for row in rows.into_iter().skip(1) {
        if row.len() == 1 && row[0].trim().is_empty() {
            continue;
        }
        let get = |i: Option<usize>| i.and_then(|i| row.get(i).cloned());
        let key = row.get(key_i).cloned().unwrap_or_default();
        let context = get(idx("context"));
        let file = context.and_then(|c| {
            let t = c.trim();
            if t.ends_with(".csv") && !t.contains('/') && !t.contains('\\') {
                Some(t.to_string())
            } else {
                None
            }
        });
        out.push(BilingualRow {
            key,
            source: get(idx("source")),
            target: get(idx("target")).unwrap_or_default(),
            file,
            status: get(idx("status")),
            note: get(idx("note")),
        });
    }
    Ok((out, warnings))
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JsonUnit {
    pub file: String,
    pub key: String,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub target: String,
    #[serde(default)]
    pub state: Option<String>,
    #[serde(default)]
    pub source_hash: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
}

fn units_to_json(units: &[&Unit], state: &TrState, lang: &str) -> Value {
    let ls = state.languages.get(lang);
    let list: Vec<JsonUnit> = units
        .iter()
        .map(|u| {
            let meta = ls.and_then(|l| l.units.get(&format!("{}:{}", u.file, u.key)));
            JsonUnit {
                file: u.file.clone(),
                key: u.key.clone(),
                source: u.source.clone(),
                target: u.target.clone().unwrap_or_default(),
                state: Some(status_for_unit(u)),
                source_hash: meta.and_then(|m| m.source_hash.clone()).or_else(|| u.stored_hash.clone()),
                note: meta.and_then(|m| m.note.clone()),
            }
        })
        .collect();
    json!({"format": "uw-tr/1", "language": lang, "units": list})
}

fn parse_uw_tr_json(text: &str) -> Result<(String, Vec<JsonUnit>), String> {
    let v: Value = serde_json::from_str(text).map_err(|e| format!("invalid JSON: {e}"))?;
    let format = v.get("format").and_then(Value::as_str).unwrap_or("");
    if format != "uw-tr/1" {
        return Err(format!("unsupported JSON format: {format:?} (expected uw-tr/1)"));
    }
    let language = v.get("language").and_then(Value::as_str).unwrap_or("").to_string();
    let units: Vec<JsonUnit> = v
        .get("units")
        .cloned()
        .map(serde_json::from_value)
        .transpose()
        .map_err(|e| format!("invalid units: {e}"))?
        .unwrap_or_default();
    Ok((language, units))
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ImportCounts {
    pub new: usize,
    pub updated: usize,
    pub same: usize,
    pub skipped: usize,
    pub conflicts: usize,
    pub corrupt: usize,
    pub comments_preserved: usize,
    pub disabled_preserved: usize,
    pub files: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportPreviewItem {
    pub file: String,
    pub key: String,
    pub action: String,
    pub old: Option<String>,
    pub new: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    pub dry_run: bool,
    pub mode: String,
    pub format: String,
    pub language: String,
    pub backup: Option<String>,
    pub counts: ImportCounts,
    pub warnings: Vec<String>,
    pub preview: Vec<ImportPreviewItem>,
}

#[derive(Clone, Debug)]
struct ImportEntry {
    file: String,
    key: String,
    target: String,
    source: Option<String>,
    status: Option<String>,
}

fn detect_format(path: &Path) -> Option<&'static str> {
    if path.is_dir() {
        return Some("warband-csv");
    }
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    match ext.as_str() {
        "json" => Some("json"),
        "csv" | "tsv" => {
            let Ok(bytes) = fs::read(path) else { return None };
            let text = String::from_utf8_lossy(&bytes);
            let first = text.lines().next().unwrap_or("").trim_start_matches('\u{feff}');
            let lower = first.to_lowercase();
            if lower.starts_with("key,") || lower.starts_with("key\t") || lower.starts_with("key;") {
                Some("bilingual-csv")
            } else if lower.contains("|") || !lower.contains("key") {
                Some("warband-csv")
            } else {
                None
            }
        }
        _ => None,
    }
}

fn read_import_entries(
    source: &Path,
    lang: &str,
    format: &str,
    default_file: Option<&str>,
    delimiter: char,
) -> Result<(Vec<ImportEntry>, Vec<String>, usize), String> {
    let mut entries = Vec::new();
    let mut warnings = Vec::new();
    let mut corrupt = 0usize;
    match format {
        "warband-csv" => {
            let mut paths: Vec<(PathBuf, String)> = Vec::new();
            if source.is_dir() {
                let nested = source.join("languages").join(lang);
                let lang_dir = source.join(lang);
                let dir = if nested.is_dir() {
                    nested
                } else if lang_dir.is_dir() {
                    lang_dir
                } else {
                    source.to_path_buf()
                };
                let rd = fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
                for e in rd.flatten() {
                    let p = e.path();
                    if p.is_file() && p.extension().is_some_and(|x| x == "csv") {
                        if let Some(name) = p.file_name().and_then(|n| n.to_str()).map(str::to_string) {
                            paths.push((p, name));
                        }
                    }
                }
            } else {
                let name = source
                    .file_name()
                    .and_then(|n| n.to_str())
                    .map(str::to_string)
                    .unwrap_or_default();
                let file = default_file.map(str::to_string).unwrap_or(name);
                let normalized = if file.ends_with(".csv") { file } else { format!("{file}.csv") };
                paths.push((source.to_path_buf(), normalized));
            }
            paths.sort();
            for (path, file) in paths {
                if let Some(f) = default_file {
                    let fname = if f.ends_with(".csv") { f.to_string() } else { format!("{f}.csv") };
                    if file != fname {
                        continue;
                    }
                }
                let Ok(bytes) = fs::read(&path) else { continue };
                let doc = CsvDoc::parse_bytes(&bytes);
                if !doc.utf8_valid {
                    return Err(format!("import source is not valid UTF-8: {}", path.display()));
                }
                for line in &doc.lines {
                    if line.kind == LineKind::Active {
                        let (Some(k), Some(v)) = (&line.key, &line.value) else { continue };
                        if k.is_empty() || k.contains('\n') || k.contains('\r') || k.contains('\0') || v.contains('\n') || v.contains('\r') || v.contains('\0') {
                            corrupt += 1;
                            continue;
                        }
                        if v.is_empty() {
                            corrupt += 0;
                        }
                        entries.push(ImportEntry {
                            file: file.clone(),
                            key: k.clone(),
                            target: v.clone(),
                            source: None,
                            status: None,
                        });
                    }
                }
            }
        }
        "bilingual-csv" => {
            let bytes = fs::read(source).map_err(|e| format!("{}: {e}", source.display()))?;
            if std::str::from_utf8(&bytes).is_err() {
                return Err("bilingual CSV is not valid UTF-8".to_string());
            }
            let text = String::from_utf8(bytes).map_err(|e| e.to_string())?;
            let (rows, w) = parse_bilingual(&text, delimiter)?;
            warnings.extend(w);
            let fallback_file = default_file.map(|f| if f.ends_with(".csv") { f.to_string() } else { format!("{f}.csv") });
            for row in rows {
                let file = row.file.clone().or_else(|| fallback_file.clone()).ok_or_else(|| {
                    "bilingual CSV has no file in context and no --file was given".to_string()
                })?;
                if row.key.is_empty() || row.key.contains('\n') || row.key.contains('\r') {
                    corrupt += 1;
                    continue;
                }
                entries.push(ImportEntry {
                    file,
                    key: row.key,
                    target: row.target,
                    source: row.source.filter(|s| !s.is_empty()),
                    status: row.status,
                });
            }
        }
        "json" => {
            let text = fs::read_to_string(source).map_err(|e| format!("{}: {e}", source.display()))?;
            let (_, units) = parse_uw_tr_json(&text)?;
            for u in units {
                let file = if u.file.is_empty() {
                    default_file
                        .map(|f| if f.ends_with(".csv") { f.to_string() } else { format!("{f}.csv") })
                        .ok_or_else(|| "JSON unit has no file".to_string())?
                } else {
                    u.file
                };
                if u.key.is_empty() || u.key.contains('\n') || u.key.contains('\r') || u.target.contains('\n') || u.target.contains('\r') {
                    corrupt += 1;
                    continue;
                }
                entries.push(ImportEntry {
                    file,
                    key: u.key,
                    target: u.target,
                    source: u.source,
                    status: u.state,
                });
            }
        }
        other => return Err(format!("unknown import format: {other}")),
    }
    Ok((entries, warnings, corrupt))
}

/// Imports translations in `merge` / `update` / `overwrite` mode; `dry_run` writes nothing.
/// Always backs up each affected existing file before writing.
pub fn import_translations(
    project: &Path,
    source: &Path,
    lang: &str,
    format: &str,
    mode: &str,
    dry_run: bool,
    default_file: Option<&str>,
    delimiter: char,
    clear_empty: bool,
    source_lang: &str,
) -> Result<ImportReport, String> {
    validate_component(lang, "language code")?;
    if !matches!(mode, "merge" | "update" | "overwrite") {
        return Err(format!("unknown import mode: {mode} (merge|update|overwrite)"));
    }
    let format = if format == "auto" {
        detect_format(source).ok_or_else(|| "could not detect the import format".to_string())?
    } else {
        format
    };
    let (entries, mut warnings, corrupt) =
        read_import_entries(source, lang, format, default_file, delimiter)?;
    let mut by_file: BTreeMap<String, Vec<ImportEntry>> = BTreeMap::new();
    for e in entries {
        validate_csv_file(&e.file)?;
        by_file.entry(e.file.clone()).or_default().push(e);
    }
    let mut counts = ImportCounts::default();
    counts.corrupt = corrupt;
    let mut preview = Vec::new();
    let stamp_src = if dry_run { None } else { Some(backup_stamp()) };
    let mut staged: Vec<(PathBuf, Vec<u8>, Vec<ImportPreviewItem>, ImportCounts)> = Vec::new();
    let mut backup_root: Option<PathBuf> = None;
    let state = load_state(project)?;
    let ls = state.languages.get(lang);
    let mut imported_reviews: Vec<(String, String)> = Vec::new();

    for (file, file_entries) in by_file {
        let path = csv_path(project, lang, &file)?;
        let existing = match fs::read(&path) {
            Ok(b) => Some(b),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        let mut doc = match &existing {
            Some(b) => {
                let d = CsvDoc::parse_bytes(b);
                if !d.utf8_valid {
                    warnings.push(format!("{file}: not valid UTF-8; skipped (read-only)"));
                    continue;
                }
                d
            }
            None => CsvDoc::empty_with(template_bom(project, lang, source_lang, &file)),
        };
        let mut file_counts = ImportCounts::default();
        let mut file_preview = Vec::new();
        let mut changed = false;
        for e in file_entries {
            let current = doc.active_value(&e.key).map(str::to_string);
            let is_active = doc.has_active(&e.key);
            let disabled = doc.has_disabled(&e.key);
            if disabled && !is_active {
                file_counts.skipped += 1;
                file_preview.push(ImportPreviewItem {
                    file: file.clone(),
                    key: e.key.clone(),
                    action: "skipped-disabled".to_string(),
                    old: None,
                    new: Some(e.target.clone()),
                });
                continue;
            }
            let old = current.clone();
            let action: &str;
            let mut write: Option<&str> = None;
            if is_active {
                let cur = current.as_deref().unwrap_or("");
                if cur == e.target {
                    action = "same";
                    file_counts.same += 1;
                } else if cur.is_empty() {
                    if e.target.is_empty() && !(mode == "overwrite" && clear_empty) {
                        action = "same";
                        file_counts.same += 1;
                    } else {
                        action = "updated";
                        file_counts.updated += 1;
                        write = Some(e.target.as_str());
                    }
                } else if e.target.is_empty() {
                    if mode == "overwrite" && clear_empty {
                        action = "updated";
                        file_counts.updated += 1;
                        write = Some("");
                    } else {
                        action = "skipped-empty";
                        file_counts.skipped += 1;
                        file_counts.conflicts += 1;
                    }
                } else {
                    file_counts.conflicts += 1;
                    if mode == "merge" {
                        action = "skipped-conflict";
                        file_counts.skipped += 1;
                    } else {
                        action = "updated";
                        file_counts.updated += 1;
                        write = Some(e.target.as_str());
                    }
                }
            } else if e.target.is_empty() {
                action = "skipped-empty";
                file_counts.skipped += 1;
            } else {
                action = "new";
                file_counts.new += 1;
                write = Some(e.target.as_str());
            }
            if let Some(new_text) = write {
                // Apply to a working copy only when not dry-run; dry-run still counts accurately.
                if !dry_run {
                    doc.set_value(&e.key, new_text)?;
                    changed = true;
                }
                if e.status.as_deref() == Some("reviewed") && !new_text.is_empty() {
                    imported_reviews.push((file.clone(), e.key.clone()));
                }
            }
            if action != "same" {
                file_preview.push(ImportPreviewItem {
                    file: file.clone(),
                    key: e.key.clone(),
                    action: action.to_string(),
                    old,
                    new: if e.target.is_empty() { None } else { Some(e.target.clone()) },
                });
            }
            let _ = ls;
        }
        file_counts.comments_preserved = doc.comment_count();
        file_counts.disabled_preserved += doc.disabled_count();
        file_counts.files = 1;
        counts.new += file_counts.new;
        counts.updated += file_counts.updated;
        counts.same += file_counts.same;
        counts.skipped += file_counts.skipped;
        counts.conflicts += file_counts.conflicts;
        counts.comments_preserved += file_counts.comments_preserved;
        counts.disabled_preserved += file_counts.disabled_preserved;
        counts.files += 1;
        if changed || dry_run {
            staged.push((path, doc.to_bytes(), file_preview, file_counts));
        } else if let Some(b) = &existing {
            let _ = b;
        }
        let _ = stamp_src;
    }
    // Remove duplicated disabled count contribution when no rows (keep simple, deterministic).
    if dry_run {
        for (_, _, fp, _) in &staged {
            preview.extend(fp.iter().cloned());
        }
        return Ok(ImportReport {
            dry_run: true,
            mode: mode.to_string(),
            format: format.to_string(),
            language: lang.to_string(),
            backup: None,
            counts,
            warnings,
            preview,
        });
    }
    // Apply: backup affected existing files, then write atomically.
    for (path, bytes, fp, _) in &staged {
        if path.is_file() {
            let _ = backup_file(project, path)?;
        }
        write_atomic(path, bytes)?;
        preview.extend(fp.iter().cloned());
    }
    let project_backup = project.join(".uw-studio").join("backups").join(BACKUP_TOOL);
    if project_backup.is_dir() {
        backup_root = Some(project_backup);
    }
    if let Some(state_ref) = &state.languages.get(lang) {
        let _ = state_ref;
    }
    if !imported_reviews.is_empty() || counts.updated + counts.new > 0 {
        let mut state = load_state(project)?;
        let ls = ensure_state_lang(&mut state, lang);
        let now = now_iso();
        let catalog = extract_sources(project, source_lang).unwrap_or_default();
        let mut listed = HashSet::new();
        for (file, key) in &imported_reviews {
            let meta = ls.units.entry(format!("{file}:{key}")).or_default();
            meta.state = Some("reviewed".to_string());
            meta.updated_at = Some(now.clone());
            meta.by = Some("yerel".to_string());
            if let Some(h) = catalog.source(file, key) {
                meta.source_hash = Some(hash_source(h));
                meta.source_at = Some(now.clone());
            }
            listed.insert((file.clone(), key.clone()));
        }
        for (_, _, fp, _) in &staged {
            for item in fp {
                if item.action != "edited" && matches!(item.action.as_str(), "new" | "updated") {
                    if listed.contains(&(item.file.clone(), item.key.clone())) {
                        continue;
                    }
                    let meta = ls.units.entry(format!("{}:{}", item.file, item.key)).or_default();
                    meta.state = Some("translated".to_string());
                    meta.updated_at = Some(now.clone());
                    meta.by = Some("yerel".to_string());
                }
            }
        }
        save_state(project, &state)?;
    }
    let _ = record_history(
        project,
        "import",
        &format!("{lang}"),
        "",
        &format!("{mode}: {} new, {} updated", counts.new, counts.updated),
    );
    Ok(ImportReport {
        dry_run: false,
        mode: mode.to_string(),
        format: format.to_string(),
        language: lang.to_string(),
        backup: backup_root.map(|p| normalize_rel(p.strip_prefix(project).unwrap_or(&p))),
        counts,
        warnings,
        preview,
    })
}

fn path_inside(child: &Path, parent: &Path) -> bool {
    let norm = |p: &Path| -> PathBuf {
        let abs = if p.is_absolute() {
            p.to_path_buf()
        } else {
            std::env::current_dir().unwrap_or_default().join(p)
        };
        let mut out = PathBuf::new();
        for comp in abs.components() {
            match comp {
                Component::CurDir => {}
                Component::ParentDir => {
                    out.pop();
                }
                other => out.push(other.as_os_str()),
            }
        }
        out
    };
    norm(child).starts_with(norm(parent))
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportReport {
    pub format: String,
    pub language: String,
    pub target: String,
    pub files: Vec<String>,
    pub units: usize,
}

/// Exports a language in `warband-csv`, `bilingual-csv` or `json` format. Refuses any target
/// inside the project's `languages/` folder.
pub fn export_language(
    project: &Path,
    target: &Path,
    lang: &str,
    format: &str,
    file_filter: Option<&str>,
    filter: &str,
    source_lang: &str,
) -> Result<ExportReport, String> {
    validate_component(lang, "language code")?;
    let languages_dir = project.join("languages");
    if path_inside(target, &languages_dir) || target == languages_dir {
        return Err("refusing to export into the project's languages/ folder".to_string());
    }
    let state = load_state(project)?;
    let glossary = load_glossary(project)?;
    let catalog = extract_sources(project, source_lang)?;
    let options = CheckOptions::all();
    let scan = scan_language(project, lang, source_lang, &glossary, &state, &catalog, &options)?;
    let units: Vec<&Unit> = scan
        .all_units()
        .filter(|u| file_filter.is_none_or(|f| u.file == f || u.file == format!("{f}.csv")))
        .filter(|u| match filter {
            "missing" => u.state == "untranslated",
            "outdated" => u.outdated,
            "warned" => !u.warnings.is_empty(),
            _ => true,
        })
        .collect();
    fs::create_dir_all(target).map_err(|e| format!("{}: {e}", target.display()))?;
    let mut files = Vec::new();
    match format {
        "warband-csv" => {
            let dir = target.join("languages").join(lang);
            fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            let mut by_file: BTreeMap<&str, Vec<&Unit>> = BTreeMap::new();
            for u in &units {
                by_file.entry(u.file.as_str()).or_default().push(*u);
            }
            for (file, list) in by_file {
                let mut out = String::from("\u{feff}");
                for u in list {
                    if u.state == "disabled" {
                        out.push_str(&format!(";{}|{}\r\n", u.key, u.target.as_deref().unwrap_or("")));
                    } else if let Some(t) = &u.target {
                        out.push_str(&format!("{}|{}\r\n", u.key, t));
                    }
                }
                let p = dir.join(file);
                write_atomic(&p, out.as_bytes())?;
                files.push(normalize_rel(p.strip_prefix(target).unwrap_or(&p)));
            }
        }
        "bilingual-csv" => {
            let text = units_to_bilingual(&units, &state, lang, ',');
            let p = target.join(format!("{lang}-bilingual.csv"));
            write_atomic(&p, text.as_bytes())?;
            files.push(normalize_rel(p.strip_prefix(target).unwrap_or(&p)));
        }
        "json" => {
            let v = units_to_json(&units, &state, lang);
            let p = target.join(format!("{lang}-uw-tr.json"));
            let mut bytes = serde_json::to_vec_pretty(&v).map_err(|e| e.to_string())?;
            bytes.push(b'\n');
            write_atomic(&p, &bytes)?;
            files.push(normalize_rel(p.strip_prefix(target).unwrap_or(&p)));
        }
        other => return Err(format!("unsupported export format: {other}")),
    }
    Ok(ExportReport {
        format: format.to_string(),
        language: lang.to_string(),
        target: target.to_string_lossy().into_owned(),
        files,
        units: units.len(),
    })
}

// ---------------------------------------------------------------------------
// Context + TM similarity + glossary apply + add language
// ---------------------------------------------------------------------------

fn glossary_matches(source: &str, glossary: &Glossary, lang: &str) -> Vec<GlossaryTerm> {
    glossary
        .terms
        .iter()
        .filter(|t| t.language == lang && term_matches(source, t))
        .cloned()
        .collect()
}

/// Replaces glossary terms in `source` with their suggested translations (word or substring
/// matching, longest source first). Returns the draft text; saving is always the caller's action.
pub fn apply_glossary_text(source: &str, glossary: &Glossary, lang: &str) -> String {
    let mut terms: Vec<&GlossaryTerm> = glossary
        .terms
        .iter()
        .filter(|t| t.language == lang && !t.do_not_translate && !t.translation.is_empty())
        .collect();
    terms.sort_by_key(|t| std::cmp::Reverse(t.source.len()));
    let mut out = source.to_string();
    for term in terms {
        let replacement = term.translation.as_str();
        if term.match_mode == "substring" {
            if term.case_sensitive {
                out = out.replace(&term.source, replacement);
            } else {
                out = replace_case_insensitive(&out, &term.source, replacement);
            }
        } else {
            let mut result = String::new();
            let mut rest = out.as_str();
            let needle = if term.case_sensitive { term.source.clone() } else { term.source.to_lowercase() };
            loop {
                let hay = if term.case_sensitive { rest.to_string() } else { rest.to_lowercase() };
                let Some(pos) = hay.find(&needle) else {
                    result.push_str(rest);
                    break;
                };
                let before = rest[..pos].chars().next_back();
                let after = rest[pos + term.source.len()..].chars().next();
                let is_word = |c: char| c.is_alphanumeric() || c == '_';
                if before.is_none_or(|c| !is_word(c)) && after.is_none_or(|c| !is_word(c)) {
                    result.push_str(&rest[..pos]);
                    result.push_str(replacement);
                    rest = &rest[pos + term.source.len()..];
                } else {
                    let ch = rest[pos..].chars().next().unwrap();
                    result.push_str(&rest[..pos + ch.len_utf8()]);
                    rest = &rest[pos + ch.len_utf8()..];
                }
            }
            out = result;
        }
    }
    out
}

fn replace_case_insensitive(hay: &str, needle: &str, replacement: &str) -> String {
    if needle.is_empty() {
        return hay.to_string();
    }
    let lower_hay = hay.to_lowercase();
    let lower_needle = needle.to_lowercase();
    let mut out = String::new();
    let mut byte_start = 0usize;
    let mut search_from = 0usize;
    while let Some(rel) = lower_hay[search_from..].find(&lower_needle) {
        let at = search_from + rel;
        // Map lowercase byte offset back to original by walking chars (preserves UTF-8).
        let orig_at = map_lower_offset(hay, at);
        let orig_end = map_lower_offset(hay, at + lower_needle.len());
        out.push_str(&hay[byte_start..orig_at]);
        out.push_str(replacement);
        byte_start = orig_end;
        search_from = at + lower_needle.len();
    }
    out.push_str(&hay[byte_start..]);
    out
}

fn map_lower_offset(s: &str, lower_index: usize) -> usize {
    let mut lower_seen = 0usize;
    for (i, c) in s.char_indices() {
        if lower_seen >= lower_index {
            return i;
        }
        lower_seen += c.to_lowercase().map(|l| l.len_utf8()).sum::<usize>();
    }
    s.len()
}

fn normalize_similarity(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_alphanumeric() { c.to_lowercase().next().unwrap_or(c) } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn similarity(a: &str, b: &str) -> f64 {
    let na = normalize_similarity(a);
    let nb = normalize_similarity(b);
    if na.is_empty() || nb.is_empty() {
        return 0.0;
    }
    if na == nb {
        return 1.0;
    }
    // Word overlap (Dice) blended with character bigram Dice.
    let wa: HashSet<&str> = na.split_whitespace().collect();
    let wb: HashSet<&str> = nb.split_whitespace().collect();
    let inter = wa.intersection(&wb).count() as f64;
    let word_score = 2.0 * inter / (wa.len() + wb.len()) as f64;
    let grams = |s: &str| -> HashSet<String> {
        let chars: Vec<char> = s.chars().collect();
        if chars.len() < 2 {
            return HashSet::from([s.to_string()]);
        }
        chars.windows(2).map(|w| w.iter().collect()).collect()
    };
    let ga = grams(&na);
    let gb = grams(&nb);
    let gi = ga.intersection(&gb).count() as f64;
    let gram_score = 2.0 * gi / (ga.len() + gb.len()) as f64;
    (word_score * 0.5 + gram_score * 0.5).clamp(0.0, 1.0)
}

/// TM suggestions ordered by similarity (`source`/`target` similarity, same language).
pub fn tm_search(project: &Path, query: &str, lang: Option<&str>, min_score: f64, limit: usize) -> Result<Vec<Value>, String> {
    let path = meta_dir(project).join("tm.jsonl");
    let entries: Vec<TmEntry> = load_jsonl(&path);
    let mut scored: Vec<(f64, TmEntry)> = entries
        .into_iter()
        .filter(|e| lang.is_none_or(|l| e.language == l))
        .filter_map(|e| {
            let s1 = similarity(query, &e.source);
            let s2 = similarity(query, &e.target);
            let s = s1.max(s2);
            (s >= min_score).then_some((s, e))
        })
        .collect();
    scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    scored.truncate(limit);
    Ok(scored
        .into_iter()
        .map(|(score, e)| {
            json!({
                "score": (score * 1000.0).round() / 1000.0,
                "source": e.source,
                "target": e.target,
                "language": e.language,
                "context": e.context,
                "origin": e.origin,
            })
        })
        .collect())
}

/// Context card for one key: file/key/source/target/status, placeholder check, dialog
/// entry/exit/speaker hints, previous/next key, sibling keys and glossary hits.
pub fn context_for(project: &Path, key: &str, lang: &str, source_lang: &str) -> Result<Value, String> {
    let state = load_state(project)?;
    let glossary = load_glossary(project)?;
    let catalog = extract_sources(project, source_lang)?;
    let options = CheckOptions::all();
    let scan = scan_language(project, lang, source_lang, &glossary, &state, &catalog, &options)?;
    let unit = scan
        .find_unit(key)
        .ok_or_else(|| format!("key `{key}` not found in language `{lang}`"))?;
    let file_scan = scan.files.get(&unit.file);
    let siblings: Vec<String> = if let Some(fs) = file_scan {
        let idx = fs.units.iter().position(|u| u.key == key).unwrap_or(0);
        let mut out = Vec::new();
        if idx > 0 {
            out.push(fs.units[idx - 1].key.clone());
        }
        if idx + 1 < fs.units.len() {
            out.push(fs.units[idx + 1].key.clone());
        }
        out
    } else {
        Vec::new()
    };
    let mut context = json!({
        "lang": lang,
        "file": unit.file,
        "key": unit.key,
        "source": unit.source,
        "target": unit.target,
        "state": unit.state,
        "outdated": unit.outdated,
        "baseline": unit.baseline,
        "origin": unit.origin,
        "line": unit.line,
        "sourceFile": unit.source_file,
        "sourceLine": unit.source_line,
        "siblings": siblings,
        "placeholdersMatch": match (unit.source.as_deref(), unit.target.as_deref()) {
            (Some(s), Some(t)) if !s.is_empty() && !t.is_empty() => match (placeholders(s), placeholders(t)) {
                (Ok(a), Ok(b)) => Some(a == b),
                _ => Some(false),
            },
            _ => None,
        },
        "glossary": unit.source.as_deref().map(|s| glossary_matches(s, &glossary, lang)).unwrap_or_default(),
    });
    if unit.file == "dialogs.csv" {
        if let Some((input, output)) = dialog_states(&unit.key) {
            if let Some(obj) = context.as_object_mut() {
                obj.insert("dialog".into(), json!({"entry": input, "exit": output, "speakerHint": "dlga key only; open the record for actor"}));
            }
        }
    }
    if let Some(fs) = file_scan {
        if let Some(obj) = context.as_object_mut() {
            obj.insert("fileFingerprint".into(), json!(fs.fingerprint));
        }
    }
    Ok(context)
}

fn dialog_states(key: &str) -> Option<(String, String)> {
    let rest = key.strip_prefix("dlga_")?;
    let rest = rest.rsplit_once('.').map(|(a, b)| if b.chars().all(|c| c.is_ascii_digit()) { a } else { rest }).unwrap_or(rest);
    let (input, output) = rest.split_once(':')?;
    Some((input.to_string(), output.to_string()))
}

/// Creates `languages/<code>/` from an empty 14-file skeleton, from another language (values
/// blanked) or from Native template if present. Never overwrites an existing folder.
pub fn add_language(
    project: &Path,
    code: &str,
    mode: &str,
    from_lang: Option<&str>,
    source_lang: &str,
) -> Result<Vec<String>, String> {
    validate_component(code, "language code")?;
    if !code.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err(format!("invalid language code: {code}"));
    }
    let target = project.join("languages").join(code);
    if target.exists() {
        return Err(format!("language folder already exists: {}", target.display()));
    }
    let mut created = Vec::new();
    match mode {
        "copy" => {
            let src_code = from_lang.unwrap_or(source_lang);
            validate_component(src_code, "language code")?;
            let src = project.join("languages").join(src_code);
            if !src.is_dir() {
                return Err(format!("source language folder not found: {}", src.display()));
            }
            let rd = fs::read_dir(&src).map_err(|e| format!("{}: {e}", src.display()))?;
            let mut files: Vec<PathBuf> = rd
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.is_file() && p.extension().is_some_and(|x| x == "csv"))
                .collect();
            files.sort();
            for path in files {
                let bytes = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
                let doc = CsvDoc::parse_bytes(&bytes);
                if !doc.utf8_valid {
                    return Err(format!("source language file is not UTF-8: {}", path.display()));
                }
                let mut out = String::from("\u{feff}");
                for line in &doc.lines {
                    match line.kind {
                        LineKind::Active => {
                            let key = line.key.as_deref().unwrap_or("");
                            let value = line.value.as_deref().unwrap_or("");
                            if value.is_empty() {
                                out.push_str(&format!("{key}|\r\n"));
                            } else {
                                out.push_str(&format!("{key}|\r\n"));
                            }
                        }
                        LineKind::Disabled => out.push_str(&format!("{}\r\n", line.raw)),
                        LineKind::Comment => out.push_str(&format!("{}\r\n", line.raw)),
                        LineKind::Blank => out.push_str("\r\n"),
                        LineKind::Malformed => out.push_str(&format!("{}\r\n", line.raw)),
                    }
                }
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
                fs::create_dir_all(&target).map_err(|e| format!("{}: {e}", target.display()))?;
                let dest = target.join(&name);
                write_atomic(&dest, out.as_bytes())?;
                created.push(name);
            }
        }
        "empty" => {
            fs::create_dir_all(&target).map_err(|e| format!("{}: {e}", target.display()))?;
            for file in KNOWN_FILES.iter().filter(|f| !matches!(**f, "ui" | "uimain" | "hints")) {
                let name = format!("{file}.csv");
                write_atomic(&target.join(&name), b"\xEF\xBB\xBF")?;
                created.push(name);
            }
        }
        other => return Err(format!("unknown add-language mode: {other}")),
    }
    Ok(created)
}

// ---------------------------------------------------------------------------
// CLI `uw tr ...` (main.rs only needs `Some("tr") => tr::cmd(&args[1..])`)
// ---------------------------------------------------------------------------

fn flag_value(args: &[String], name: &str) -> Option<String> {
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == name {
            return it.next().cloned();
        }
        if let Some(rest) = a.strip_prefix(&format!("{name}=")) {
            return Some(rest.to_string());
        }
    }
    None
}

fn has_flag(args: &[String], name: &str) -> bool {
    args.iter().any(|a| a == name)
}

fn positionals(args: &[String], value_flags: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    let mut skip = false;
    for a in args {
        if skip {
            skip = false;
            continue;
        }
        if value_flags.contains(&a.as_str()) {
            skip = true;
            continue;
        }
        if a.starts_with('-') {
            continue;
        }
        out.push(a.clone());
    }
    out
}

const TR_USAGE: &str = "usage:
  uw tr stats [--project <dir>] [--lang <code>] [--source-lang <code>] [--json]
  uw tr check [--project <dir>] [--lang <code>] [--json] [--code TR001,TR002] [--no-info] [--tr012]
  uw tr export <target> --lang <code> --format warband-csv|bilingual-csv|json [--project <dir>] [--file <name>] [--filter all|missing|outdated|warned]
  uw tr import <source> --lang <code> [--format auto|warband-csv|bilingual-csv|json] [--mode merge|update|overwrite]
                    [--dry-run] [--project <dir>] [--file <name>] [--delimiter comma|tab] [--clear-empty] [--json]
  uw tr context <key> --lang <code> [--project <dir>] [--json]
  uw tr baseline --lang <code> [--project <dir>] [--file <name>]
  uw tr add-language <code> --mode empty|copy [--from <code>] [--project <dir>]
  uw tr glossary list|write [--project <dir>]";

/// CLI entry point for the `uw tr` command family.
pub fn cmd(args: &[String]) -> ExitCode {
    if args.is_empty() || has_flag(args, "--help") || has_flag(args, "-h") {
        println!("{TR_USAGE}");
        return ExitCode::SUCCESS;
    }
    let project = PathBuf::from(
        flag_value(args, "--project")
            .or_else(|| std::env::current_dir().ok().map(|p| p.to_string_lossy().into_owned()))
            .unwrap_or_else(|| ".".to_string()),
    );
    let source_lang = flag_value(args, "--source-lang").unwrap_or_else(|| "en".to_string());
    let json_out = has_flag(args, "--json");
    let sub = args[0].as_str();
    let result: Result<(Value, ExitCode), String> = (|| match sub {
        "stats" => {
            let lang = flag_value(args, "--lang");
            let v = compute_stats(&project, lang.as_deref(), &source_lang)?;
            Ok((v, ExitCode::SUCCESS))
        }
        "check" => {
            let lang = flag_value(args, "--lang");
            let codes: Option<HashSet<String>> = flag_value(args, "--code").map(|s| {
                s.split(',').map(|c| c.trim().to_ascii_uppercase()).filter(|c| !c.is_empty()).collect()
            });
            let options = CheckOptions {
                include_info: !has_flag(args, "--no-info"),
                include_tr012: has_flag(args, "--tr012"),
                codes,
            };
            let v = run_checks(&project, lang.as_deref(), &source_lang, &options)?;
            let has_error = v["summary"]["errors"].as_u64().unwrap_or(0) > 0;
            Ok((v, if has_error { ExitCode::FAILURE } else { ExitCode::SUCCESS }))
        }
        "export" => {
            let Some(target) = positionals(&args[1..], &["--project", "--lang", "--format", "--file", "--filter", "--source-lang"]).into_iter().next() else {
                return Err("export needs a target folder".to_string());
            };
            let lang = flag_value(args, "--lang").ok_or("export needs --lang")?;
            let format = flag_value(args, "--format").unwrap_or_else(|| "bilingual-csv".to_string());
            let file = flag_value(args, "--file");
            let filter = flag_value(args, "--filter").unwrap_or_else(|| "all".to_string());
            let report = export_language(&project, Path::new(&target), &lang, &format, file.as_deref(), &filter, &source_lang)?;
            Ok((serde_json::to_value(report).map_err(|e| e.to_string())?, ExitCode::SUCCESS))
        }
        "import" => {
            let Some(source) = positionals(&args[1..], &["--project", "--lang", "--format", "--mode", "--file", "--delimiter", "--source-lang"]).into_iter().next() else {
                return Err("import needs a source file or folder".to_string());
            };
            let lang = flag_value(args, "--lang").ok_or("import needs --lang")?;
            let format = flag_value(args, "--format").unwrap_or_else(|| "auto".to_string());
            let mode = flag_value(args, "--mode").unwrap_or_else(|| "merge".to_string());
            let file = flag_value(args, "--file");
            let delim = match flag_value(args, "--delimiter").as_deref() {
                Some("tab") => '\t',
                _ => ',',
            };
            let report = import_translations(
                &project,
                Path::new(&source),
                &lang,
                &format,
                &mode,
                has_flag(args, "--dry-run"),
                file.as_deref(),
                delim,
                has_flag(args, "--clear-empty"),
                &source_lang,
            )?;
            Ok((serde_json::to_value(report).map_err(|e| e.to_string())?, ExitCode::SUCCESS))
        }
        "context" => {
            let key = positionals(&args[1..], &["--project", "--lang", "--source-lang"]).into_iter().next().ok_or("context needs a key")?;
            let lang = flag_value(args, "--lang").ok_or("context needs --lang")?;
            Ok((context_for(&project, &key, &lang, &source_lang)?, ExitCode::SUCCESS))
        }
        "baseline" => {
            let lang = flag_value(args, "--lang").ok_or("baseline needs --lang")?;
            let file = flag_value(args, "--file");
            let n = apply_baseline(&project, &lang, file.as_deref(), &source_lang)?;
            Ok((json!({"baseline": n, "lang": lang}), ExitCode::SUCCESS))
        }
        "add-language" => {
            let Some(code) = positionals(&args[1..], &["--project", "--mode", "--from", "--source-lang"]).into_iter().next() else {
                return Err("add-language needs a language code".to_string());
            };
            let mode = flag_value(args, "--mode").unwrap_or_else(|| "empty".to_string());
            let from = flag_value(args, "--from");
            let files = add_language(&project, &code, &mode, from.as_deref(), &source_lang)?;
            Ok((json!({"lang": code, "files": files}), ExitCode::SUCCESS))
        }
        "glossary" => {
            let glossary = load_glossary(&project)?;
            Ok((serde_json::to_value(glossary).map_err(|e| e.to_string())?, ExitCode::SUCCESS))
        }
        other => Err(format!("unknown tr command `{other}`\n{TR_USAGE}")),
    })();
    match result {
        Ok((value, code)) => {
            if json_out {
                println!("{}", serde_json::to_string_pretty(&value).unwrap_or_else(|_| value.to_string()));
            } else if let Some(s) = value.get("format").and_then(Value::as_str) {
                if s == "uw-tr-stats/1" {
                    for lang in value["languages"].as_array().cloned().unwrap_or_default() {
                        let c = &lang["counts"];
                        println!(
                            "{}: {} keys, {} translated ({} reviewed), {} missing, {} outdated, {} disabled, {} orphan, {} warnings ({:.1}%)",
                            lang["lang"].as_str().unwrap_or(""),
                            c["total"], c["translated"], c["reviewed"], c["missing"], c["outdated"], c["disabled"], c["orphan"], c["warnings"], c["percent"].as_f64().unwrap_or(0.0)
                        );
                    }
                } else if s == "uw-tr-check/1" {
                    for f in value["findings"].as_array().cloned().unwrap_or_default() {
                        println!(
                            "{} {} {}:{} [{}] {}",
                            f["severity"].as_str().unwrap_or(""),
                            f["code"].as_str().unwrap_or(""),
                            f["file"].as_str().unwrap_or(""),
                            f["line"],
                            f["key"].as_str().unwrap_or("-"),
                            f["message"].as_str().unwrap_or("")
                        );
                    }
                    println!("summary: {}", value["summary"]);
                } else {
                    println!("{}", serde_json::to_string_pretty(&value).unwrap_or_else(|_| value.to_string()));
                }
            } else {
                println!("{}", serde_json::to_string_pretty(&value).unwrap_or_else(|_| value.to_string()));
            }
            code
        }
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("uw-tr-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write(path: &Path, content: impl AsRef<[u8]>) {
        if let Some(p) = path.parent() {
            fs::create_dir_all(p).unwrap();
        }
        fs::write(path, content).unwrap();
    }

    #[test]
    fn load_dir_reads_both_files_in_name_order() {
        let root = temp("load");
        write(
            &root.join("a_dialogs.csv"),
            "\u{feff}dlga_start:one|Merhaba|dünya\r\ndlga_start:two|İki\r\n\r\nno pipe here\r\n",
        );
        write(
            &root.join("b_menus.csv"),
            "menu_start_game_0|Oyuna başla|şimdi\r\ndlga_start:two|ikinci kez\r\nmno_start_male|Erkek\r\n",
        );
        let map = load_dir(&root).unwrap();
        let expected: HashMap<String, String> = [
            ("dlga_start:one", "Merhaba|dünya"),
            ("dlga_start:two", "İki"),
            ("menu_start_game_0", "Oyuna başla|şimdi"),
            ("mno_start_male", "Erkek"),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
        assert_eq!(map, expected);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn load_dir_is_strict_utf8_and_skips_semicolon_lines() {
        let root = temp("load-strict");
        // Invalid UTF-8 file must not be lossily decoded.
        write(&root.join("a_bad.csv"), b"key|ok\xff\xfe\r\n");
        write(&root.join("b_good.csv"), ";disabled|skip\r\nactive|ok\r\n");
        let map = load_dir(&root).unwrap();
        assert_eq!(map.get("active").map(String::as_str), Some("ok"));
        assert!(!map.contains_key("disabled"));
        assert!(!map.contains_key("key"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn default_dir_ends_with_tr() {
        if let Some(dir) = default_dir() {
            assert!(dir.is_dir(), "{}", dir.display());
            assert_eq!(dir.file_name().and_then(|name| name.to_str()), Some("tr"));
        }
    }

    #[test]
    fn tr_sha256_matches_known_vector() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(hash_source("a\r\nb\rc"), hash_source("a\nb\nc"));
    }

    #[test]
    fn tr_csv_roundtrip_preserves_every_byte() {
        let fixtures: &[&[u8]] = &[
            b"\xEF\xBB\xBFkey|value\r\nkey2|two\r\n",
            b"key|value\nno-final-newline",
            b"key|a|b|c\n;comment without pipe\n;disabled|text\n\nempty|\n",
            b"DirectXText|\"Hello \"\"World\"\"\"\r\n",
            b"dup|first\r\ndup|second\r\n.N|1\r\n",
            b"",
        ];
        for bytes in fixtures {
            let doc = CsvDoc::parse_bytes(bytes);
            assert!(doc.utf8_valid);
            assert_eq!(doc.to_bytes(), *bytes, "roundtrip failed for {:?}", String::from_utf8_lossy(bytes));
        }
    }

    #[test]
    fn tr_csv_utf8_invalid_is_read_only_and_exact() {
        let bytes = b"key|\xff\xfe\r\n";
        let mut doc = CsvDoc::parse_bytes(bytes);
        assert!(!doc.utf8_valid);
        assert_eq!(doc.to_bytes(), bytes);
        assert!(doc.set_value("key", "x").is_err());
        assert!(doc.disable("key").is_err());
    }

    #[test]
    fn tr_csv_set_value_only_changes_target_row() {
        let bytes = b"\xEF\xBB\xBFa|one\r\n;b|two\r\nc|three\r\n";
        let mut doc = CsvDoc::parse_bytes(bytes);
        let outcome = doc.set_value("a", "ONE").unwrap();
        assert_eq!(outcome, SetOutcome::Updated(1));
        assert_eq!(doc.to_bytes(), b"\xEF\xBB\xBFa|ONE\r\n;b|two\r\nc|three\r\n");
        // Disabled key is refused (enable it first).
        assert!(doc.set_value("b", "x").is_err());
        // New row: dominant CRLF, final newline added.
        let outcome = doc.set_value("d", "four|five").unwrap();
        assert_eq!(outcome, SetOutcome::Added(4));
        assert_eq!(
            doc.to_bytes(),
            b"\xEF\xBB\xBFa|ONE\r\n;b|two\r\nc|three\r\nd|four|five\r\n"
        );
    }

    #[test]
    fn tr_csv_append_without_final_newline_and_lf_majority() {
        let mut doc = CsvDoc::parse_bytes(b"a|1\nb|2\nc|3");
        assert_eq!(doc.dominant_ending(), "\n");
        doc.set_value("d", "4").unwrap();
        assert_eq!(doc.to_bytes(), b"a|1\nb|2\nc|3\nd|4\n");
        // Empty/new file defaults to BOM-less UTF-8 + CRLF.
        let mut empty = CsvDoc::empty_with(false);
        empty.set_value("k", "v").unwrap();
        assert_eq!(empty.to_bytes(), b"k|v\r\n");
    }

    #[test]
    fn tr_csv_disable_enable_preserves_rest() {
        let mut doc = CsvDoc::parse_bytes(b"a|1\r\nb|2\r\n");
        assert!(doc.disable("b").unwrap());
        assert_eq!(doc.to_bytes(), b"a|1\r\n;b|2\r\n");
        assert!(doc.disable("missing").unwrap() == false);
        assert!(doc.enable("b").unwrap());
        assert_eq!(doc.to_bytes(), b"a|1\r\nb|2\r\n");
        // A disabled row with one space after `;` (comment-style) enables cleanly.
        let mut doc = CsvDoc::parse_bytes("; ui_x|metin\n".as_bytes());
        assert_eq!(doc.lines[0].kind, LineKind::Disabled);
        assert!(doc.enable("ui_x").unwrap());
        assert_eq!(doc.to_bytes(), "ui_x|metin\n".as_bytes());
        // Pure comments stay comments.
        let mut doc = CsvDoc::parse_bytes(b"; just a comment\n");
        assert_eq!(doc.lines[0].kind, LineKind::Comment);
        assert!(!doc.enable("just").unwrap());
    }

    #[test]
    fn tr_atomic_write_and_backup_layout() {
        let root = temp("backup");
        let project = root.join("proj");
        let file = project.join("languages").join("tr").join("dialogs.csv");
        write(&file, b"a|1\r\n");
        let b = backup_file(&project, &file).unwrap().unwrap();
        assert!(b.starts_with(project.join(".uw-studio").join("backups").join("ceviri")));
        assert!(!project.join("languages").join("tr").join("b1").exists());
        // Manifest ignores `languages/` and records the original.
        let manifest: Value = serde_json::from_slice(
            &fs::read(project.join(".uw-studio/backups/ceviri/manifest.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(manifest["entries"][0]["original"], "languages/tr/dialogs.csv");
        // Same content is not backed up twice.
        assert!(backup_file(&project, &file).unwrap().is_none());
        // Atomic write leaves no temp file behind.
        write_atomic(&file, b"a|2\r\n").unwrap();
        assert_eq!(fs::read(&file).unwrap(), b"a|2\r\n");
        let leftovers: Vec<_> = fs::read_dir(file.parent().unwrap())
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().contains(".uw-tmp-"))
            .collect();
        assert!(leftovers.is_empty());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn tr_backup_keeps_last_twenty_per_file() {
        let root = temp("backup20");
        let project = root.join("proj");
        let file = project.join("data.csv");
        for i in 0..23 {
            write(&file, format!("v{i}"));
            backup_file(&project, &file).unwrap();
        }
        let manifest: Value = serde_json::from_slice(
            &fs::read(project.join(".uw-studio/backups/ceviri/manifest.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(manifest["entries"].as_array().unwrap().len(), 20);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn tr_state_derivation_table_and_outdated() {
        let root = temp("state");
        let project = root.join("proj");
        // Source records.
        write(
            &project.join("main.uw"),
            r#"
troop knight {
  id knight
  name "Knight"
  plural_name "Knights"
}
party town_6 {
  id town_6
  name "Praven"
}
"#,
        );
        write(&project.join("languages/tr/troops.csv"), "trp_knight|Şövalye\r\ntrp_knight_pl|\r\ntrp_ghost|Hayalet\r\n;trp_old|Eski\r\n");
        let state = TrState::default();
        let glossary = Glossary::default();
        let catalog = extract_sources(&project, "en").unwrap();
        assert_eq!(catalog.source("troops.csv", "trp_knight"), Some("Knight"));
        assert_eq!(catalog.source("troops.csv", "trp_knight_pl"), Some("Knights"));
        assert_eq!(catalog.source("parties.csv", "p_town_6"), Some("Praven"));
        let options = CheckOptions::all();
        let scan = scan_language(&project, "tr", "en", &glossary, &state, &catalog, &options).unwrap();
        let f = scan.files.get("troops.csv").unwrap();
        let state_of = |k: &str| f.units.iter().find(|u| u.key == k).unwrap().state.clone();
        assert_eq!(state_of("trp_knight"), "translated");
        assert_eq!(state_of("trp_knight_pl"), "untranslated"); // empty target, source nonempty
        assert_eq!(state_of("trp_ghost"), "translated"); // orphan warning but translated
        assert_eq!(state_of("trp_old"), "disabled");
        assert!(f.units.iter().find(|u| u.key == "trp_ghost").unwrap().warnings.contains(&"TR007".to_string()));
        assert!(!f.units.iter().find(|u| u.key == "trp_knight").unwrap().outdated);
        assert!(!f.units.iter().find(|u| u.key == "trp_knight").unwrap().baseline);
        // Missing CSV row for source key exists as untranslated.
        let parties = scan.files.get("parties.csv").unwrap();
        assert_eq!(parties.units[0].state, "untranslated");

        // Baseline: hashes saved, outdated false; source changes -> outdated true.
        let n = apply_baseline(&project, "tr", None, "en").unwrap();
        assert!(n >= 3);
        let state2 = load_state(&project).unwrap();
        let scan2 = scan_language(&project, "tr", "en", &glossary, &state2, &catalog, &options).unwrap();
        assert!(!scan2.find_unit("trp_knight").unwrap().outdated);
        assert!(!scan2.find_unit("trp_knight").unwrap().warnings.contains(&"TR013".to_string()));
        // Change source text in .uw.
        write(
            &project.join("main.uw"),
            r#"
troop knight {
  id knight
  name "Knight Captain"
  plural_name "Knights"
}
"#,
        );
        let catalog2 = extract_sources(&project, "en").unwrap();
        let scan3 = scan_language(&project, "tr", "en", &glossary, &state2, &catalog2, &options).unwrap();
        let k = scan3.find_unit("trp_knight").unwrap();
        assert!(k.outdated);
        assert!(k.warnings.contains(&"TR013".to_string()));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn tr_state_reviewed_na_name_override_and_duplicates() {
        let root = temp("state2");
        let project = root.join("proj");
        write(
            &project.join("main.uw"),
            r#"
party town_6 {
  id town_6
  name "Praven"
  name_tr "Praven Özel"
}
"#,
        );
        write(&project.join("languages/tr/parties.csv"), "p_town_6|Praven Şehri\r\np_town_6|ikinci\r\ndup|a\r\ndup|b\r\n");
        let catalog = extract_sources(&project, "en").unwrap();
        assert_eq!(
            catalog.names.get("tr").and_then(|m| m.get("parties.csv")).and_then(|m| m.get("p_town_6")).map(String::as_str),
            Some("Praven Özel")
        );
        let mut state = TrState::default();
        state.languages.entry("tr".into()).or_default().units.insert(
            "parties.csv:p_town_6".into(),
            UnitMeta { state: Some("reviewed".into()), ..Default::default() },
        );
        let scan = scan_language(&project, "tr", "en", &Glossary::default(), &state, &catalog, &CheckOptions::all()).unwrap();
        let u = scan.find_unit("p_town_6").unwrap();
        assert_eq!(u.state, "reviewed");
        assert_eq!(u.origin, "both");
        assert_eq!(u.target.as_deref(), Some("Praven Özel"));
        assert!(u.warnings.contains(&"TR015".to_string()));
        // Duplicate keys -> TR006.
        assert!(scan.findings.iter().any(|f| f.code == "TR006" && f.key.as_deref() == Some("dup")));
        // Source-less file keys are N/A, not missing.
        write(&project.join("languages/tr/ui.csv"), "ui_ok|Tamam\nui_blank|\n");
        let scan2 = scan_language(&project, "tr", "en", &Glossary::default(), &state, &catalog, &CheckOptions::all()).unwrap();
        let ui = scan2.files.get("ui.csv").unwrap();
        assert_eq!(ui.units.iter().find(|u| u.key == "ui_ok").unwrap().state, "translated");
        assert_eq!(ui.units.iter().find(|u| u.key == "ui_blank").unwrap().state, "n/a");
        assert_eq!(ui.counts.missing, 0);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn tr_dialog_order_shift_warns_without_touching_text() {
        let root = temp("order");
        let project = root.join("proj");
        write(
            &project.join("main.uw"),
            "dialog \"dlga_start:talk\" {\n  dialog_text \"Hello\"\n}\n",
        );
        write(&project.join("languages/tr/dialogs.csv"), "dlga_start:talk|Merhaba\r\ndlga_start:talk.1|Tekrar\r\n");
        let catalog = extract_sources(&project, "en").unwrap();
        let mut state = TrState::default();
        let ls = state.languages.entry("tr".into()).or_default();
        ls.dialog_order.insert(
            "dialogs.csv".into(),
            vec!["dlga_start:talk".into(), "dlga_start:talk.1".into()],
        );
        // Reorder the CSV keys: order snapshot now differs.
        write(&project.join("languages/tr/dialogs.csv"), "dlga_start:talk.1|Tekrar\r\ndlga_start:talk|Merhaba\r\n");
        let scan = scan_language(&project, "tr", "en", &Glossary::default(), &state, &catalog, &CheckOptions::all()).unwrap();
        let f = scan.files.get("dialogs.csv").unwrap();
        assert!(f.findings.iter().any(|x| x.code == "TR008"));
        // No-base `.N` key warns too.
        write(&project.join("languages/tr/dialogs.csv"), "dlga_start:other.1|Yalnız\r\n");
        let scan2 = scan_language(&project, "tr", "en", &Glossary::default(), &state, &catalog, &CheckOptions::all()).unwrap();
        assert!(scan2.findings.iter().any(|x| x.code == "TR008" && x.key.as_deref() == Some("dlga_start:other.1")));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn tr_checks_placeholders_glossary_and_whitespace() {
        let root = temp("checks");
        let project = root.join("proj");
        write(
            &project.join("main.uw"),
            "troop a {\n  id a\n  name \"Hello {s0} %d\"\n}\ntroop b {\n  id b\n  name \"Swadia\"\n}\ntroop c {\n  id c\n  name \"Broken { here\"\n}\n",
        );
        write(&project.join("languages/tr/troops.csv"), "trp_a|Merhaba {s1}\r\ntrp_b|Swadia\r\ntrp_c|Bo\u{15f}uk }\r\n");
        let glossary = Glossary {
            version: 1,
            terms: vec![GlossaryTerm {
                id: "t1".into(),
                source: "Swadia".into(),
                language: "tr".into(),
                translation: "Swadya".into(),
                match_mode: "word".into(),
                case_sensitive: false,
                forbidden: vec!["Svadya".into()],
                do_not_translate: false,
                note: "country".into(),
            }],
        };
        let catalog = extract_sources(&project, "en").unwrap();
        let scan = scan_language(&project, "tr", "en", &glossary, &TrState::default(), &catalog, &CheckOptions::all()).unwrap();
        let codes = |key: &str| scan.find_unit(key).unwrap().warnings.clone();
        assert!(codes("trp_a").contains(&"TR001".to_string()));
        assert!(codes("trp_b").contains(&"TR004".to_string()));
        assert!(codes("trp_b").contains(&"TR005".to_string()));
        assert!(codes("trp_c").contains(&"TR002".to_string()));
        // Apply glossary replaces word.
        assert_eq!(apply_glossary_text("Swadia is great", &glossary, "tr"), "Swadya is great");
        // Glossary redundant match stays inside a word.
        assert_eq!(apply_glossary_text("Swadian", &glossary, "tr"), "Swadian");
    }

    #[test]
    fn tr_glossary_toml_roundtrip_and_meta_paths() {
        let root = temp("glossary");
        let project = root.join("proj");
        fs::create_dir_all(&project).unwrap();
        let g = Glossary {
            version: 1,
            terms: vec![GlossaryTerm {
                id: "terim-1".into(),
                source: "Swadia".into(),
                language: "tr".into(),
                translation: "Swadya".into(),
                match_mode: "word".into(),
                case_sensitive: false,
                forbidden: vec!["Swadia".into(), "Svadya".into()],
                do_not_translate: false,
                note: "Ülke \"adı\"".into(),
            }],
        };
        save_glossary(&project, &g).unwrap();
        assert!(project.join(".uw-studio/ceviri/glossary.toml").is_file());
        let loaded = load_glossary(&project).unwrap();
        assert_eq!(loaded, g);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn tr_import_export_roundtrip_and_modes() {
        let root = temp("import");
        let project = root.join("proj");
        write(
            &project.join("main.uw"),
            "troop a {\n  id a\n  name \"Alpha\"\n}\ntroop b {\n  id b\n  name \"Beta\"\n}\ntroop c {\n  id c\n  name \"Gamma\"\n}\n",
        );
        write(
            &project.join("languages/tr/troops.csv"),
            "\u{feff};keep comment\r\ntrp_a|Alfa\r\ntrp_b|\r\n;trp_disabled|Kapalı\r\n",
        );
        let catalog = extract_sources(&project, "en").unwrap();
        let state = TrState::default();
        let glossary = Glossary::default();
        let scan = scan_language(&project, "tr", "en", &glossary, &state, &catalog, &CheckOptions::all()).unwrap();
        let units: Vec<&Unit> = scan.all_units().collect();
        // Bilingual + JSON export content.
        let bi = units_to_bilingual(&units, &state, "tr", ',');
        assert!(bi.starts_with('\u{feff}'));
        assert!(bi.contains("key,source,target,context,status,note"));
        let (rows, _) = parse_bilingual(&bi, ',').unwrap();
        assert_eq!(rows.len(), 4);
        let json_v = units_to_json(&units, &state, "tr");
        let json_text = serde_json::to_string(&json_v).unwrap();
        let (lang, parsed_units) = parse_uw_tr_json(&json_text).unwrap();
        assert_eq!(lang, "tr");
        assert_eq!(parsed_units.len(), 4);

        // Export: Warband CSV to target; refuses project languages/.
        let target = root.join("out");
        let rep = export_language(&project, &target, "tr", "warband-csv", None, "all", "en").unwrap();
        assert_eq!(rep.units, 4);
        assert!(target.join("languages/tr/troops.csv").is_file());
        assert!(export_language(&project, &project.join("languages/out"), "tr", "json", None, "all", "en").is_err());
        let rep_bi = export_language(&project, &target.join("bi"), "tr", "bilingual-csv", None, "all", "en").unwrap();
        assert_eq!(rep_bi.files, vec!["tr-bilingual.csv"]);
        let rep_json = export_language(&project, &target.join("js"), "tr", "json", None, "all", "en").unwrap();
        assert_eq!(rep_json.files, vec!["tr-uw-tr.json"]);

        // Import from Warband CSV folder in merge mode (dry-run: no writes).
        let src = root.join("incoming");
        write(
            &src.join("languages/tr/troops.csv"),
            "trp_a|Yeni Alfa\r\ntrp_b|Beta TR\r\ntrp_c|Gama\r\ntrp_disabled|X\r\n",
        );
        let before = fs::read(project.join("languages/tr/troops.csv")).unwrap();
        let dry = import_translations(&project, &src, "tr", "warband-csv", "merge", true, None, ',', false, "en").unwrap();
        assert_eq!(dry.counts.new, 1); // c
        assert_eq!(dry.counts.updated, 1); // b (empty -> filled)
        assert_eq!(dry.counts.conflicts, 1); // a existing nonempty differs
        assert_eq!(dry.counts.skipped, 2); // a kept, disabled skipped
        assert_eq!(dry.counts.disabled_preserved, 1);
        assert!(dry.counts.comments_preserved >= 2); // comment + disabled line
        assert_eq!(fs::read(project.join("languages/tr/troops.csv")).unwrap(), before, "dry-run must not write");
        // Update mode applies and backs up.
        let applied = import_translations(&project, &src, "tr", "warband-csv", "update", false, None, ',', false, "en").unwrap();
        assert!(applied.backup.is_some());
        assert_eq!(applied.counts.new, 1);
        assert_eq!(applied.counts.updated, 2); // a + b (c new)
        let after = fs::read_to_string(project.join("languages/tr/troops.csv")).unwrap();
        assert!(after.starts_with("\u{feff};keep comment\r\n"));
        assert!(after.contains("trp_a|Yeni Alfa\r\n"));
        assert!(after.contains("trp_b|Beta TR\r\n"));
        assert!(after.contains("trp_c|Gama\r\n"));
        assert!(after.contains(";trp_disabled|Kapalı\r\n"));
        assert!(after.ends_with("\r\n"));
        assert!(project.join(".uw-studio/backups/ceviri/manifest.json").is_file());
        // Overwrite mode without clear-empty keeps nonempty; with clear-empty clears.
        let empty_src = root.join("empty.json");
        write(
            &empty_src,
            r#"{"format":"uw-tr/1","language":"tr","units":[{"file":"troops.csv","key":"trp_a","target":""}]}"#,
        );
        let ow = import_translations(&project, &empty_src, "tr", "json", "overwrite", false, None, ',', false, "en").unwrap();
        assert_eq!(ow.counts.updated, 0);
        assert!(fs::read_to_string(project.join("languages/tr/troops.csv")).unwrap().contains("trp_a|Yeni Alfa"));
        let ow2 = import_translations(&project, &empty_src, "tr", "json", "overwrite", false, None, ',', true, "en").unwrap();
        assert_eq!(ow2.counts.updated, 1);
        assert!(fs::read_to_string(project.join("languages/tr/troops.csv")).unwrap().contains("trp_a|\r\n"));
        // Invalid UTF-8 target is skipped, not rewritten.
        write(&project.join("languages/tr/bad.csv"), b"k|\xff\r\n");
        let bad_src = root.join("bad_in.csv");
        write(&bad_src, "key,source,target,context,status,note\r\nk,,x,bad.csv,translated,\r\n");
        let bad_rep = import_translations(&project, &bad_src, "tr", "bilingual-csv", "update", false, None, ',', false, "en").unwrap();
        assert!(bad_rep.warnings.iter().any(|w| w.contains("bad.csv")));
        assert_eq!(fs::read(project.join("languages/tr/bad.csv")).unwrap(), b"k|\xff\r\n");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn tr_save_unit_updates_meta_tm_history_and_detects_conflict() {
        let root = temp("save");
        let project = root.join("proj");
        write(&project.join("main.uw"), "troop a {\n  id a\n  name \"Alpha\"\n}\ntroop b {\n  id b\n  name \"Beta\"\n}\n");
        write(&project.join("languages/tr/troops.csv"), "\u{feff}trp_a|Alfa\r\ntrp_b|\r\n;note|keep\r\n");
        let bytes = fs::read(project.join("languages/tr/troops.csv")).unwrap();
        let fp = sha256_hex(&bytes);
        let out = save_unit(&project, "tr", "troops.csv", "trp_b", "Beta TR", Some(""), Some(&fp), "en").unwrap();
        assert_eq!(out.outcome, "updated");
        assert_eq!(out.line, 2);
        assert_ne!(out.fingerprint, fp);
        assert!(out.backup.is_some());
        let text = fs::read_to_string(project.join("languages/tr/troops.csv")).unwrap();
        assert_eq!(text, "\u{feff}trp_a|Alfa\r\ntrp_b|Beta TR\r\n;note|keep\r\n");
        // New row appended with dominant CRLF.
        let out2 = save_unit(&project, "tr", "troops.csv", "trp_c", "Gama", None, Some(&out.fingerprint), "en").unwrap();
        assert_eq!(out2.outcome, "added");
        assert_eq!(
            fs::read_to_string(project.join("languages/tr/troops.csv")).unwrap(),
            "\u{feff}trp_a|Alfa\r\ntrp_b|Beta TR\r\n;note|keep\r\ntrp_c|Gama\r\n"
        );
        // Stale fingerprint / wrong old text are refused and file untouched.
        assert!(save_unit(&project, "tr", "troops.csv", "trp_b", "X", Some("Beta TR"), Some(&fp), "en").is_err());
        assert!(save_unit(&project, "tr", "troops.csv", "trp_b", "X", Some("wrong"), Some(&out2.fingerprint), "en").is_err());
        // Meta, TM and history were written under .uw-studio/ceviri/.
        let state = load_state(&project).unwrap();
        assert_eq!(state.languages["tr"].units["troops.csv:trp_b"].state.as_deref(), Some("translated"));
        let tm: Vec<TmEntry> = load_jsonl(&project.join(".uw-studio/ceviri/tm.jsonl"));
        assert!(tm.iter().any(|e| e.source == "Beta" && e.target == "Beta TR"));
        let hist: Vec<Value> = load_jsonl(&project.join(".uw-studio/ceviri/history.jsonl"));
        assert_eq!(hist.len(), 2);
        // Review state + toggle disabled.
        let n = set_unit_state(&project, "tr", &[("troops.csv".into(), "trp_b".into())], "reviewed", Some("ok"), "en").unwrap();
        assert_eq!(n, 1);
        let state = load_state(&project).unwrap();
        assert_eq!(state.languages["tr"].units["troops.csv:trp_b"].state.as_deref(), Some("reviewed"));
        assert!(state.languages["tr"].units["troops.csv:trp_b"].source_hash.is_some());
        assert!(toggle_disabled(&project, "tr", "troops.csv", "trp_c", true).unwrap());
        assert!(fs::read_to_string(project.join("languages/tr/troops.csv")).unwrap().contains(";trp_c|Gama\r\n"));
        assert!(toggle_disabled(&project, "tr", "troops.csv", "trp_c", false).unwrap());
        assert!(fs::read_to_string(project.join("languages/tr/troops.csv")).unwrap().contains("trp_c|Gama\r\n"));
        // Invalid UTF-8 file is refused for saving.
        write(&project.join("languages/tr/troops.csv"), b"trp_a|\xff\r\n");
        assert!(save_unit(&project, "tr", "troops.csv", "trp_a", "x", Some("x"), None, "en").is_err());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn tr_sources_extract_legacy_and_core_records() {
        let root = temp("sources");
        let project = root.join("proj");
        write(
            &project.join("main.uw"),
            r#"
troop knight {
  id knight
  name "Knight"
  plural_name "Knights"
  name_tr "Şövalye"
}
item sword {
  id sword
  name "Sword"
  plural_name "Swords"
}
skill trade {
  id trade
  name "Trade"
  description "Trade skill"
}
info_page morale {
  id morale
  name "Morale"
  field_3 "Long text"
}
quest q1 {
  id q1
  quest_name "My Quest"
  description "placeholder"
}
faction fac1 {
  id fac1
  name "Fac"
}
string yes {
  id yes
  field_1 yes
  field_2 "Yes."
}
menu arena {
  id arena
  text "Arena"
  options [(continue, ops {
  }, "Continue...", ops {
  })]
}
dialog "dlga_start:talk.1" {
  dialog_text "Hello there"
}
menu pilot_status {
  text = "Status {x}"
  option pilot_close "Close" {
  }
}
extend menu.camp {
  option pilot_open "Open status" {
  }
}
"#,
        );
        let catalog = extract_sources(&project, "en").unwrap();
        let src = |file: &str, key: &str| catalog.source(file, key).map(str::to_string);
        assert_eq!(src("troops.csv", "trp_knight").as_deref(), Some("Knight"));
        assert_eq!(src("troops.csv", "trp_knight_pl").as_deref(), Some("Knights"));
        assert_eq!(src("item_kinds.csv", "itm_sword_pl").as_deref(), Some("Swords"));
        assert_eq!(src("skills.csv", "skl_trade_desc").as_deref(), Some("Trade skill"));
        assert_eq!(src("info_pages.csv", "ip_morale_text").as_deref(), Some("Long text"));
        assert_eq!(src("quests.csv", "qst_q1").as_deref(), Some("My Quest"));
        assert_eq!(src("factions.csv", "fac_fac1").as_deref(), Some("Fac"));
        assert_eq!(src("game_strings.csv", "str_yes").as_deref(), Some("Yes."));
        assert_eq!(src("game_menus.csv", "menu_arena").as_deref(), Some("Arena"));
        assert_eq!(src("game_menus.csv", "mno_continue").as_deref(), Some("Continue..."));
        assert_eq!(src("dialogs.csv", "dlga_start:talk.1").as_deref(), Some("Hello there"));
        assert_eq!(src("game_menus.csv", "menu_pilot_status").as_deref(), Some("Status {x}"));
        assert_eq!(src("game_menus.csv", "mno_pilot_close").as_deref(), Some("Close"));
        assert_eq!(src("game_menus.csv", "mno_pilot_open").as_deref(), Some("Open status"));
        assert_eq!(
            catalog.names["tr"]["troops.csv"]["trp_knight"],
            "Şövalye"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn tr_dialog_allocator_matches_kit_rule() {
        let mut a = DialogIdAllocator::new();
        assert_eq!(a.allocate("start", "talk", "Hello"), "dlga_start:talk");
        assert_eq!(a.allocate("start", "talk", "Hello"), "dlga_start:talk");
        assert_eq!(a.allocate("start", "talk", "Hello again"), "dlga_start:talk.1");
        assert_eq!(a.allocate("start", "talk", "Third"), "dlga_start:talk.2");
        assert_eq!(a.allocate("start", "other", "Other"), "dlga_start:other");
    }

    #[test]
    fn tr_tm_search_and_context_card() {
        let root = temp("tm");
        let project = root.join("proj");
        write(&project.join("main.uw"), "dialog \"dlga_start:talk\" {\n  dialog_text \"Greetings, traveller.\"\n}\n");
        write(&project.join("languages/tr/dialogs.csv"), "dlga_start:talk|Merhaba yolcu\r\n");
        let entry = TmEntry {
            source: "Greetings, traveller.".into(),
            target: "Merhaba yolcu".into(),
            language: "tr".into(),
            context: "dialogs.csv".into(),
            origin: "dialogs.csv:dlga_start:talk".into(),
            state: "translated".into(),
            at: now_iso(),
        };
        record_tm(&project, &entry).unwrap();
        record_tm(&project, &entry).unwrap();
        let tm: Vec<TmEntry> = load_jsonl(&project.join(".uw-studio/ceviri/tm.jsonl"));
        assert_eq!(tm.len(), 1);
        let hits = tm_search(&project, "Greetings traveller", Some("tr"), 0.5, 5).unwrap();
        assert_eq!(hits.len(), 1);
        let ctx = context_for(&project, "dlga_start:talk", "tr", "en").unwrap();
        assert_eq!(ctx["dialog"]["entry"], "start");
        assert_eq!(ctx["dialog"]["exit"], "talk");
        assert_eq!(ctx["placeholdersMatch"], Value::Bool(true));
        assert_eq!(ctx["source"], "Greetings, traveller.");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn tr_add_language_empty_and_copy() {
        let root = temp("addlang");
        let project = root.join("proj");
        write(&project.join("languages/en/troops.csv"), "trp_a|Alpha\r\n;c|comment\r\n");
        let files = add_language(&project, "tr", "copy", Some("en"), "en").unwrap();
        assert_eq!(files, vec!["troops.csv"]);
        let copied = fs::read_to_string(project.join("languages/tr/troops.csv")).unwrap();
        assert!(copied.starts_with('\u{feff}'));
        assert!(copied.contains("trp_a|\r\n"));
        assert!(copied.contains(";c|comment\r\n"));
        // Existing folder is never overwritten.
        assert!(add_language(&project, "tr", "copy", Some("en"), "en").is_err());
        let empty = add_language(&project, "de", "empty", None, "en").unwrap();
        assert_eq!(empty.len(), 14);
        let _ = fs::remove_dir_all(&root);
    }
}
