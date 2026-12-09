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
