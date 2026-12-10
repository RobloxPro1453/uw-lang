//! Platform helpers: locating the `uw` binary, window flags, write guards,
//! base64 and shared bounds constants.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[cfg(windows)]
pub(crate) const CREATE_NO_WINDOW: u32 = 0x0800_0000;
pub(crate) const SKIP_DIRS: [&str; 4] = [".git", "target", "node_modules", ".evrim"];
pub(crate) const MAX_LIST_DEPTH: usize = 6;
pub(crate) const MAX_LIST_ENTRIES: usize = 4000;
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

    // 3) Dev fallback: <repo>/target/{debug,release}/uw.exe, relative to this
    //    crate's manifest dir (studio/src-tauri).
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    for profile in ["debug", "release"] {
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
    std::fs::write(p, bytes).map_err(|e| format!("{path}: {e}"))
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
}
