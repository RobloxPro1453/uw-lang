//! Platform helpers: locating the `uw` binary, window flags, write guards,
//! base64 and shared bounds constants.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[cfg(windows)]
pub(crate) const CREATE_NO_WINDOW: u32 = 0x0800_0000;
pub(crate) const SKIP_DIRS: [&str; 4] = [".git", "target", "node_modules", ".evrim"];
pub(crate) const MAX_LIST_DEPTH: usize = 16;
pub(crate) const MAX_LIST_ENTRIES: usize = 100_000;
pub(crate) fn hide_window(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    {
        let _ = cmd;
    }
}
pub(crate) fn existing_file(path: &Path) -> Option<PathBuf> {
    if path.is_file() {
        Some(path.to_path_buf())
    } else {
        None
    }
}
pub(crate) fn locate_uw_inner() -> Result<String, String> {
    // 1) Explicit override.
    if let Ok(value) = std::env::var("UW_EXE") {
        let trimmed = value.trim();
        if !trimmed.is_empty() {
            if let Some(found) = existing_file(Path::new(trimmed)) {
                return Ok(found.to_string_lossy().into_owned());
            }
        }
    }

    // 2) Next to this app's own executable.
    let exe_names: &[&str] = if cfg!(windows) {
        &["uw.exe", "uw"]
    } else {
        &["uw", "uw.exe"]
    };
    if let Ok(current) = std::env::current_exe() {
        if let Some(dir) = current.parent() {
            for name in exe_names {
                if let Some(found) = existing_file(&dir.join(name)) {
                    return Ok(found.to_string_lossy().into_owned());
                }
            }
        }
    }

    // 3) Dev fallback: <repo>/target/{debug,release}/uw.exe ONLY when Studio itself
    //    is running inside a dev `target/` folder (installed Studio always uses sibling/installed uw).
    let is_dev_studio = std::env::current_exe().ok().is_some_and(|p| {
        p.to_string_lossy()
            .replace('\\', "/")
            .split('/')
            .any(|seg| seg == "target")
    });
    if is_dev_studio {
        let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let profiles: [&str; 2] = if cfg!(debug_assertions) {
            ["debug", "release"]
        } else {
            ["release", "debug"]
        };
        for profile in profiles {
            for name in exe_names {
                let candidate = manifest_dir
                    .join("..")
                    .join("..")
                    .join("target")
                    .join(profile)
                    .join(name);
                if let Some(found) = existing_file(&candidate) {
                    return Ok(found.to_string_lossy().into_owned());
                }
            }
        }
    }

    // 3b) Unified installed ecosystem bin dir (%LOCALAPPDATA%\UW\bin).
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let bin = PathBuf::from(local).join("UW").join("bin");
        for name in exe_names {
            if let Some(found) = existing_file(&bin.join(name)) {
                return Ok(found.to_string_lossy().into_owned());
            }
        }
    }

    // 4) PATH lookup (`where uw` on Windows, `which uw` elsewhere).
    let finder = if cfg!(windows) { "where" } else { "which" };
    let mut cmd = Command::new(finder);
    cmd.arg("uw").stdout(Stdio::piped()).stderr(Stdio::null());
    hide_window(&mut cmd);
    if let Ok(output) = cmd.output() {
        let text = String::from_utf8_lossy(&output.stdout);
        for line in text.lines() {
            let line = line.trim();
            if !line.is_empty() && Path::new(line).is_file() {
                return Ok(line.to_string());
            }
        }
    }

    Err(
        "could not find the `uw` binary. Set the UW_EXE environment variable to its \
         full path, or build it with `cargo build -p uw_cli` (looked next to this app, \
         in ../../target/debug and ../../target/release relative to studio/src-tauri, \
         and on PATH)."
            .to_string(),
    )
}
pub(crate) fn base64_encode(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    for chunk in data.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(TABLE[(n >> 18) as usize & 63] as char);
        out.push(TABLE[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 { TABLE[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[n as usize & 63] as char } else { '=' });
    }
    out
}
/// True when any path segment is the kit folder (case-insensitive, `/` or `\`).
pub(crate) fn path_is_in_kit(path: &str) -> bool {
    path.replace('\\', "/")
        .split('/')
        .any(|seg| seg.eq_ignore_ascii_case(KIT_DIR_NAME))
}
pub(crate) fn ensure_write_allowed(path: &str) -> Result<(), String> {
    if path_is_in_kit(path) {
        return Err(format!(
            "refusing to write inside the Module System kit folder: {path}"
        ));
    }
    // Textual check alone is fooled by a symlink/junction into the kit:
    // when the target (or its nearest existing parent) can be canonicalized,
    // check the resolved path's segments too.
    let p = Path::new(path);
    let resolved = p
        .canonicalize()
        .ok()
        .or_else(|| {
            let mut cur = p.parent();
            while let Some(parent) = cur {
                if let Ok(canon) = parent.canonicalize() {
                    // Re-attach the not-yet-existing tail below the parent.
                    let tail = p.strip_prefix(parent).unwrap_or(p);
                    return Some(canon.join(tail));
                }
                cur = parent.parent();
            }
            None
        });
    if let Some(resolved) = resolved {
        if path_is_in_kit(&resolved.to_string_lossy()) {
            return Err(format!(
                "refusing to write inside the Module System kit folder: {path}"
            ));
        }
    }
    Ok(())
}
pub(crate) fn ensure_text_readable(path: &str, len: u64) -> Result<(), String> {
    if len > MAX_TEXT_BYTES {
        return Err(format!(
            "{path}: {len} bytes exceeds the {MAX_TEXT_BYTES}-byte (32 MB) text-read limit"
        ));
    }
    Ok(())
}
pub(crate) fn write_bytes_with_parents(path: &str, bytes: &[u8]) -> Result<(), String> {
    ensure_write_allowed(path)?;
    let p = Path::new(path);
    if let Some(parent) = p.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
    }
    write_file_atomically(p, bytes)
}

/// Write `bytes` over `path` atomically: a temp file in the same directory
/// (flushed + synced) is renamed over the target, so a crash or power loss
/// mid-write can never leave a truncated file behind — the old content
/// stays intact until the rename lands. The temp file is removed again
/// when any step fails. Parent directories are NOT created here (callers
/// that need that use `write_bytes_with_parents`).
pub(crate) fn write_file_atomically(path: &Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write as _;
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "file".to_string());
    // Exclusive creation: two concurrent saves must never share (and
    // truncate) one staging file — retry on AlreadyExists instead.
    let mut created: Option<(PathBuf, std::fs::File)> = None;
    for n in 0..1000u32 {
        let candidate = dir.join(format!(".{file_name}.uw-studio-{}-{n}.tmp", std::process::id()));
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&candidate) {
            Ok(file) => {
                created = Some((candidate, file));
                break;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("{}: {e}", candidate.display())),
        }
    }
    let (temp, mut file) =
        created.ok_or_else(|| format!("{}: geçici dosya adı bulunamadı", path.display()))?;
    let run = (|| -> Result<(), String> {
        file.write_all(bytes).map_err(|e| format!("{}: {e}", temp.display()))?;
        file.sync_all().map_err(|e| format!("{}: {e}", temp.display()))?;
        drop(file);
        std::fs::rename(&temp, path).map_err(|e| format!("{}: {e}", path.display()))
    })();
    if run.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    run
}

pub(crate) const MAX_TEXT_BYTES: u64 = 32 * 1024 * 1024;
pub(crate) const KIT_DIR_NAME: &str = "Module_system 1.171";

// ---------------------------------------------------------------------------
// Photocraft managed-copy version markers: pure tag parsing/comparison.
// No I/O and no network here; `photocraft_ensure` (commands.rs, another lane)
// owns the curl download, the marker file and the wiring. The curl/GitHub
// path stays untested-by-design (real network is forbidden in tests).
// ---------------------------------------------------------------------------

/// A parsed version tag: numeric core components plus optional prerelease
/// identifiers. Semver 2.0 precedence, tolerating a `v`/`V` prefix, leading
/// zeros, missing trailing core components (`1.2` == `1.2.0`) and build
/// metadata (validated, then ignored for precedence).
struct ParsedVersion {
    core: Vec<u64>,
    prerelease: Option<Vec<PrereleaseId>>,
}

enum PrereleaseId {
    Num(u64),
    Text(String),
}

/// Parse a tag such as `v1.2.3`, `1.2`, `v1.0.0-beta.1` or `1.0.0+build5`.
/// `None` for empty/garbage input: no digits in the core, an empty core or
/// prerelease identifier, a non-numeric or overflowing core component, or
/// characters outside `[0-9A-Za-z-]` in prerelease/build metadata.
fn parse_version_tag(raw: &str) -> Option<ParsedVersion> {
    let trimmed = raw.trim().trim_start_matches('\u{FEFF}').trim();
    let trimmed = if trimmed.starts_with('v') || trimmed.starts_with('V') {
        &trimmed[1..]
    } else {
        trimmed
    };
    if trimmed.is_empty() {
        return None;
    }
    let (head, build) = match trimmed.split_once('+') {
        Some((head, build)) => (head, Some(build)),
        None => (trimmed, None),
    };
    if let Some(build) = build {
        if build.is_empty()
            || build
                .split('.')
                .any(|id| id.is_empty() || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
        {
            return None;
        }
    }
    let (core_str, prerelease_str) = match head.split_once('-') {
        Some((core, pre)) => (core, Some(pre)),
        None => (head, None),
    };
    if core_str.is_empty() {
        return None;
    }
    let mut core = Vec::new();
    for part in core_str.split('.') {
        if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        core.push(part.parse::<u64>().ok()?);
    }
    let prerelease = match prerelease_str {
        None => None,
        Some(pre) => {
            if pre.is_empty() {
                return None;
            }
            let mut ids = Vec::new();
            for id in pre.split('.') {
                if id.is_empty() || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
                    return None;
                }
                // All-digit identifiers compare numerically (semver); one too
                // large for u64 falls back to text so the tag stays parseable.
                let parsed = if id.bytes().all(|b| b.is_ascii_digit()) {
                    id.parse::<u64>().map_or_else(|_| PrereleaseId::Text(id.to_string()), PrereleaseId::Num)
                } else {
                    PrereleaseId::Text(id.to_string())
                };
                ids.push(parsed);
            }
            Some(ids)
        }
    };
    Some(ParsedVersion { core, prerelease })
}

fn cmp_prerelease_id(a: &PrereleaseId, b: &PrereleaseId) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    match (a, b) {
        (PrereleaseId::Num(x), PrereleaseId::Num(y)) => x.cmp(y),
        // Numeric identifiers always have lower precedence than non-numeric.
        (PrereleaseId::Num(_), PrereleaseId::Text(_)) => Ordering::Less,
        (PrereleaseId::Text(_), PrereleaseId::Num(_)) => Ordering::Greater,
        (PrereleaseId::Text(x), PrereleaseId::Text(y)) => x.cmp(y),
    }
}

fn cmp_parsed_versions(a: &ParsedVersion, b: &ParsedVersion) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    for i in 0..a.core.len().max(b.core.len()) {
        let ord = a.core.get(i).copied().unwrap_or(0).cmp(&b.core.get(i).copied().unwrap_or(0));
        if ord != Ordering::Equal {
            return ord;
        }
    }
    match (&a.prerelease, &b.prerelease) {
        (None, None) => Ordering::Equal,
        // A release outranks every prerelease of the same core version.
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some(x), Some(y)) => {
            for (p, q) in x.iter().zip(y.iter()) {
                let ord = cmp_prerelease_id(p, q);
                if ord != Ordering::Equal {
                    return ord;
                }
            }
            x.len().cmp(&y.len())
        }
    }
}

/// Order two version tags (`v1.2.3`, `1.2.0`, `1.0.0-beta.1`, ...).
/// `None` when either side is missing/empty/garbage (see
/// [`parse_version_tag`]); callers must not treat `None` as "different,
/// therefore update" — that is what [`photocraft_update_needed`] is for.
#[cfg(test)]
pub(crate) fn compare_version_tags(a: &str, b: &str) -> Option<std::cmp::Ordering> {
    Some(cmp_parsed_versions(&parse_version_tag(a)?, &parse_version_tag(b)?))
}

/// Whether `photocraft_ensure` should download `latest_tag` over the managed
/// copy described by the raw `version.txt` contents (`""` when the file is
/// missing or unreadable) and whether the exe exists. Policy:
/// - no exe: always update (fresh install has nothing to lose);
/// - latest strictly newer than the marker: update;
/// - latest equal (after normalization) or older: keep — never downgrade,
///   never churn on `v`-prefix/zero padding differences alone;
/// - latest unparseable: keep a working copy;
/// - latest parseable but marker missing/empty/garbage: update once, to
///   establish a trustworthy marker (the managed dir is Studio-owned; a
///   newer binary dropped there by hand without a marker is not protected).
///
/// Wired into `photocraft_ensure` (commands.rs) in place of the old
/// `current != tag || !exe.exists()` string comparison.
/// Note GitHub's `/releases/latest` never returns a prerelease, so the
/// prerelease arms only bite if that endpoint or a hand-written marker
/// ever produces one.
pub(crate) fn photocraft_update_needed(
    current_marker: &str,
    latest_tag: &str,
    exe_exists: bool,
) -> bool {
    if !exe_exists {
        return true;
    }
    match (parse_version_tag(latest_tag), parse_version_tag(current_marker)) {
        (Some(latest), Some(current)) => {
            cmp_parsed_versions(&latest, &current) == std::cmp::Ordering::Greater
        }
        (Some(_), None) => true,
        (None, _) => false,
    }
}

// ---------------------------------------------------------------------------
// SHA-256 (streaming, no extra dependency) — used to verify the Photocraft
// download against the GitHub release asset digest when one is published.
// ---------------------------------------------------------------------------

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

struct Sha256 {
    state: [u32; 8],
    buf: [u8; 64],
    buf_len: usize,
    total_len: u64,
}

impl Sha256 {
    fn new() -> Self {
        Sha256 {
            state: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
                0x5be0cd19,
            ],
            buf: [0u8; 64],
            buf_len: 0,
            total_len: 0,
        }
    }

    fn compress(state: &mut [u32; 8], block: &[u8; 64]) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([block[i * 4], block[i * 4 + 1], block[i * 4 + 2], block[i * 4 + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h) =
            (state[0], state[1], state[2], state[3], state[4], state[5], state[6], state[7]);
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
        state[4] = state[4].wrapping_add(e);
        state[5] = state[5].wrapping_add(f);
        state[6] = state[6].wrapping_add(g);
        state[7] = state[7].wrapping_add(h);
    }

    fn update(&mut self, mut data: &[u8]) {
        self.total_len = self.total_len.wrapping_add(data.len() as u64);
        if self.buf_len > 0 {
            let take = (64 - self.buf_len).min(data.len());
            self.buf[self.buf_len..self.buf_len + take].copy_from_slice(&data[..take]);
            self.buf_len += take;
            data = &data[take..];
            if self.buf_len == 64 {
                let block = self.buf;
                Self::compress(&mut self.state, &block);
                self.buf_len = 0;
            }
        }
        while data.len() >= 64 {
            let mut block = [0u8; 64];
            block.copy_from_slice(&data[..64]);
            Self::compress(&mut self.state, &block);
            data = &data[64..];
        }
        if !data.is_empty() {
            self.buf[..data.len()].copy_from_slice(data);
            self.buf_len = data.len();
        }
    }

    fn finish_hex(mut self) -> String {
        let bit_len = self.total_len.wrapping_mul(8);
        self.update(&[0x80]);
        while self.buf_len != 56 {
            self.update(&[0]);
        }
        // Length block: total_len already includes padding updates above, so
        // append the original bit length directly into the buffer instead.
        self.buf[56..64].copy_from_slice(&bit_len.to_be_bytes());
        let block = self.buf;
        Self::compress(&mut self.state, &block);
        let mut out = String::with_capacity(64);
        for word in self.state {
            out.push_str(&format!("{word:08x}"));
        }
        out
    }
}

/// Lowercase hex SHA-256 of `data` (one-shot over a slice). Test utility:
/// production hashing streams files through `sha256_hex_of_file`.
#[cfg(test)]
pub(crate) fn sha256_hex(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    hasher.finish_hex()
}

/// Lowercase hex SHA-256 of a file, streamed in 64 KiB chunks so a large
/// download is never held whole in memory just to be hashed.
pub(crate) fn sha256_hex_of_file(path: &Path) -> Result<String, String> {
    use std::io::Read as _;
    let mut file = std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finish_hex())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cmp::Ordering;

    #[test]
    fn version_compare_normalizes_prefix_zeros_padding_and_build_metadata() {
        assert_eq!(compare_version_tags("v1.2.3", "1.2.3"), Some(Ordering::Equal));
        assert_eq!(compare_version_tags("V01.02.03", "v1.2.3"), Some(Ordering::Equal));
        assert_eq!(compare_version_tags("v1.2", "1.2.0"), Some(Ordering::Equal));
        assert_eq!(compare_version_tags("1.0.0+build5", "v1.0.0"), Some(Ordering::Equal));
        assert_eq!(compare_version_tags("1.0.0+a", "1.0.0+b"), Some(Ordering::Equal));
        // BOM / surrounding whitespace / CRLF in a hand-edited marker.
        assert_eq!(
            compare_version_tags("\u{FEFF}v1.2.3\r\n", " 1.2.3 "),
            Some(Ordering::Equal)
        );
    }

    #[test]
    fn version_compare_is_numeric_not_lexicographic() {
        assert_eq!(compare_version_tags("1.9.9", "1.10.0"), Some(Ordering::Less));
        assert_eq!(compare_version_tags("2.0.0", "1.999.999"), Some(Ordering::Greater));
        assert_eq!(compare_version_tags("1.0.0", "1.0.1"), Some(Ordering::Less));
        assert_eq!(compare_version_tags("1.0.0.1", "1.0.0"), Some(Ordering::Greater));
    }

    #[test]
    fn version_compare_follows_the_semver_prerelease_chain() {
        let chain = [
            "1.0.0-alpha",
            "1.0.0-alpha.1",
            "1.0.0-alpha.beta",
            "1.0.0-beta",
            "1.0.0-beta.2",
            "1.0.0-beta.11",
            "1.0.0-rc.1",
            "1.0.0",
        ];
        for pair in chain.windows(2) {
            assert_eq!(compare_version_tags(pair[0], pair[1]), Some(Ordering::Less), "{} < {}", pair[0], pair[1]);
            assert_eq!(compare_version_tags(pair[1], pair[0]), Some(Ordering::Greater), "{} > {}", pair[1], pair[0]);
        }
        // Numeric prerelease identifiers rank below alphanumeric ones.
        assert_eq!(compare_version_tags("1.0.0-1", "1.0.0-alpha"), Some(Ordering::Less));
        assert_eq!(compare_version_tags("1.0.0-rc.1", "1.0.0"), Some(Ordering::Less));
    }

    #[test]
    fn version_compare_rejects_garbage_on_either_side() {
        for bad in [
            "",
            "   ",
            "v",
            "garbage",
            "release-1.0",
            "1..2",
            "1.2.",
            ".1",
            "v1.2.x",
            "1.0.0-",
            "1.0.0+",
            "1.0.0-alpha..1",
            "1.0.0-alpha_beta",
            "99999999999999999999999.0.0",
        ] {
            assert_eq!(compare_version_tags(bad, "1.0.0"), None, "left: {bad:?}");
            assert_eq!(compare_version_tags("1.0.0", bad), None, "right: {bad:?}");
        }
    }

    #[test]
    fn update_needed_never_downgrades_an_older_latest_tag() {
        // Installed newer than `latest` (rollback, deleted release, manual
        // newer copy): string inequality would silently downgrade.
        assert!(!photocraft_update_needed("v2.0.0", "v1.0.0", true));
        assert!(!photocraft_update_needed("v1.0.1", "v1.0.0", true));
        assert!(photocraft_update_needed("v1.0.0", "v2.0.0", true));
        assert!(photocraft_update_needed("v1.9.9", "v1.10.0", true));
    }

    #[test]
    fn update_needed_no_churn_when_equal_after_normalization() {
        assert!(!photocraft_update_needed("v1.2.3", "1.2.3", true));
        assert!(!photocraft_update_needed("v1.2", "v1.2.0", true));
        assert!(!photocraft_update_needed("v1.0.0+oldbuild", "v1.0.0", true));
    }

    #[test]
    fn update_needed_prerelease_rules() {
        // Prerelease marker -> stable release of the same core: update.
        assert!(photocraft_update_needed("v1.0.0-beta.1", "v1.0.0", true));
        assert!(photocraft_update_needed("v1.0.0-alpha", "v1.0.0-alpha.1", true));
        // Stable marker -> prerelease tag would be a downgrade: keep.
        assert!(!photocraft_update_needed("v1.0.0", "v1.0.0-beta.1", true));
    }

    #[test]
    fn update_needed_missing_or_garbage_marker_establishes_a_baseline() {
        // Missing/unreadable marker reaches here as "" (commands.rs maps any
        // read error to the default); whitespace-only and garbage behave alike.
        for marker in ["", "  \r\n", "garbage!!", "v"] {
            assert!(photocraft_update_needed(marker, "v1.0.0", true), "marker {marker:?}");
        }
    }

    #[test]
    fn update_needed_unparseable_latest_keeps_a_working_copy() {
        assert!(!photocraft_update_needed("v1.0.0", "garbage", true));
        assert!(!photocraft_update_needed("v1.0.0", "", true));
        assert!(!photocraft_update_needed("", "garbage", true));
    }

    #[test]
    fn update_needed_missing_exe_always_installs() {
        assert!(photocraft_update_needed("v1.0.0", "v1.0.0", false));
        assert!(photocraft_update_needed("v2.0.0", "v1.0.0", false));
        assert!(photocraft_update_needed("", "garbage", false));
        assert!(photocraft_update_needed("", "", false));
    }

    #[test]
    fn sha256_matches_known_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        // 56-byte message: padding spills into a second block (FIPS 180-4 ex. 2).
        assert_eq!(
            sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        // Streaming in awkward chunk sizes must equal the one-shot result.
        let data: Vec<u8> = (0..100_000u32).map(|i| (i % 251) as u8).collect();
        let mut hasher = Sha256::new();
        for chunk in data.chunks(7) {
            hasher.update(chunk);
        }
        assert_eq!(hasher.finish_hex(), sha256_hex(&data));
    }

    #[test]
    fn sha256_of_file_matches_slice_hash() {
        let dir = std::env::temp_dir().join(format!(
            "uw_studio_sha256_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        let file = dir.join("blob.bin");
        let bytes: Vec<u8> = (0..200_000u32).map(|i| (i % 251) as u8).collect();
        std::fs::write(&file, &bytes).expect("write blob");
        assert_eq!(sha256_hex_of_file(&file).expect("hash file"), sha256_hex(&bytes));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn atomic_write_replaces_content_and_leaves_no_temp() {
        let dir = std::env::temp_dir().join(format!(
            "uw_studio_atomic_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        let target = dir.join("main.uw");
        std::fs::write(&target, "old content").expect("seed file");

        write_file_atomically(&target, b"new content").expect("atomic write");
        assert_eq!(std::fs::read_to_string(&target).expect("read back"), "new content");
        // No temp residue next to the target.
        let leftovers: Vec<String> = std::fs::read_dir(&dir)
            .expect("list temp dir")
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.contains(".uw-studio-"))
            .collect();
        assert!(leftovers.is_empty(), "temp files left behind: {leftovers:?}");

        // A failed write (target is an existing directory) must not touch
        // the directory and must clean its temp file up.
        let dir_target = dir.join("a-directory");
        std::fs::create_dir_all(&dir_target).expect("dir target");
        assert!(write_file_atomically(&dir_target, b"nope").is_err());
        assert!(dir_target.is_dir());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn kit_guard_rejects_paths_through_existing_kit_parent() {
        // The segment check is covered by kit_and_size_guards (lib.rs); here
        // the canonicalized-parent arm must refuse a kit path spelled with a
        // not-yet-existing tail under an existing kit folder.
        let dir = std::env::temp_dir().join(format!(
            "uw_studio_kitguard_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let kit = dir.join(KIT_DIR_NAME);
        std::fs::create_dir_all(&kit).expect("kit dir");
        let through = kit.join("not-yet-written.uw");
        assert!(ensure_write_allowed(&through.to_string_lossy()).is_err());
        let plain = dir.join("ok.uw");
        assert!(ensure_write_allowed(&plain.to_string_lossy()).is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
