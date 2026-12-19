//! LSP bridge for UW Studio.
//!
//! Spawns the `uw lsp` language server as a child process and relays its
//! stdio JSON-RPC traffic to the webview over Tauri IPC channels. The webview
//! never opens a socket or a port: each frontend session gets its own child,
//! a channel for framed server messages (`on_message`) and a channel for
//! lifecycle/stderr lines (`on_status`). Frames written to the child's stdin
//! are `Content-Length` framed UTF-8 JSON bodies.

use std::collections::HashMap;
use std::ffi::OsStr;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use tauri::ipc::Channel;

use crate::platform::hide_window;

/// Resolved `uw` executable plus the origin that won the lookup, so the
/// frontend can explain which binary a session is actually using.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct UwResolution {
    pub(crate) path: PathBuf,
    pub(crate) source: &'static str,
}

fn uw_exe_names() -> &'static [&'static str] {
    if cfg!(windows) {
        &["uw.exe", "uw"]
    } else {
        &["uw", "uw.exe"]
    }
}

fn existing_binary_in_dir(dir: &Path) -> Option<PathBuf> {
    uw_exe_names()
        .iter()
        .map(|name| dir.join(name))
        .find(|candidate| candidate.is_file())
}

/// Expands `%VAR%` segments and a leading `~` in a configured `uw.path`
/// value. Unknown variables are left untouched so the error message can show
/// exactly what was looked for. The lookup is injected for testing.
fn expand_uw_path_with(
    raw: &str,
    lookup: &dyn Fn(&str) -> Option<String>,
    home: Option<&Path>,
) -> String {
    let chars: Vec<char> = raw.trim().chars().collect();
    let mut expanded = String::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '%' {
            if let Some(offset) = chars[i + 1..].iter().position(|c| *c == '%') {
                let end = i + 1 + offset;
                let name: String = chars[i + 1..end].iter().collect();
                if !name.is_empty() && !name.contains(['%', '/', '\\']) {
                    if let Some(value) = lookup(&name) {
                        expanded.push_str(&value);
                        i = end + 1;
                        continue;
                    }
                }
            }
        }
        expanded.push(chars[i]);
        i += 1;
    }
    if expanded == "~" || expanded.starts_with("~/") || expanded.starts_with("~\\") {
        if let Some(home) = home {
            let rest = expanded
                .trim_start_matches('~')
                .trim_start_matches(['/', '\\']);
            return if rest.is_empty() {
                home.to_string_lossy().into_owned()
            } else {
                home.join(rest).to_string_lossy().into_owned()
            };
        }
    }
    expanded
}

fn expand_uw_path(raw: &str) -> String {
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .map(PathBuf::from);
    expand_uw_path_with(raw, &|name| std::env::var(name).ok(), home.as_deref())
}

fn looks_like_path(value: &str) -> bool {
    value.contains('/') || value.contains('\\') || value.as_bytes().get(1) == Some(&b':')
}

fn find_named_in_path(name: &str, path_var: Option<&OsStr>) -> Option<PathBuf> {
    let paths = path_var?;
    for dir in std::env::split_paths(paths) {
        if dir.as_os_str().is_empty() {
            continue;
        }
        let direct = dir.join(name);
        if direct.is_file() {
            return Some(direct);
        }
        if cfg!(windows) && !name.to_ascii_lowercase().ends_with(".exe") {
            let with_exe = dir.join(format!("{name}.exe"));
            if with_exe.is_file() {
                return Some(with_exe);
            }
        }
    }
    None
}

fn find_default_in_path(path_var: Option<&OsStr>) -> Option<PathBuf> {
    for name in uw_exe_names() {
        if let Some(found) = find_named_in_path(name, path_var) {
            return Some(found);
        }
    }
    None
}

/// Binary resolution order for Studio:
/// 1. an explicit `uw.path` setting (must exist; a bad explicit path is an
///    error, never a silent fallback to a stale PATH copy),
/// 2. `UW_EXE` (legacy override, ignored when missing),
/// 3. a sibling of the Studio executable,
/// 4. the repository `target/{debug,release}` builds when Studio itself runs
///    from a dev `target/` tree,
/// 5. `%LOCALAPPDATA%/UW/bin`,
/// 6. `uw` on `PATH` (last, so stale PATH copies never beat a bundled binary).
fn resolve_uw_inner_with(
    preferred: Option<&str>,
    root: Option<&Path>,
    env_lookup: &dyn Fn(&str) -> Option<String>,
    current_exe: Option<&Path>,
    manifest_dir: &Path,
    local_app_data: Option<&Path>,
    path_var: Option<&OsStr>,
) -> Result<UwResolution, String> {
    let home = env_lookup("USERPROFILE")
        .or_else(|| env_lookup("HOME"))
        .filter(|value| !value.trim().is_empty())
        .map(PathBuf::from);

    if let Some(raw) = preferred.map(str::trim).filter(|value| !value.is_empty()) {
        let expanded = expand_uw_path_with(raw, env_lookup, home.as_deref());
        if !looks_like_path(&expanded) {
            return match find_named_in_path(&expanded, path_var) {
                Some(found) => Ok(UwResolution {
                    path: found,
                    source: "setting",
                }),
                None => Err(format!(
                    "UW_PATH_INVALID|uw.path setting names `{expanded}`, which was not found on PATH"
                )),
            };
        }
        let mut candidate = PathBuf::from(&expanded);
        if candidate.is_relative() {
            if let Some(root) = root {
                candidate = root.join(candidate);
            }
        }
        if candidate.is_dir() {
            candidate = existing_binary_in_dir(&candidate)
                .unwrap_or_else(|| candidate.join(uw_exe_names()[0]));
        }
        if candidate.is_file() {
            return Ok(UwResolution {
                path: candidate,
                source: "setting",
            });
        }
        return Err(format!(
            "UW_PATH_INVALID|uw.path setting points to a missing binary: {} (expanded from `{raw}`)",
            candidate.display()
        ));
    }

    if let Some(value) = env_lookup("UW_EXE") {
        let trimmed = value.trim();
        if !trimmed.is_empty() {
            let expanded = expand_uw_path_with(trimmed, env_lookup, home.as_deref());
            let candidate = PathBuf::from(&expanded);
            if candidate.is_file() {
                return Ok(UwResolution {
                    path: candidate,
                    source: "env",
                });
            }
        }
    }

    if let Some(exe) = current_exe {
        if let Some(dir) = exe.parent() {
            if let Some(found) = existing_binary_in_dir(dir) {
                return Ok(UwResolution {
                    path: found,
                    source: "sibling",
                });
            }
        }
        let is_dev_studio = exe
            .to_string_lossy()
            .replace('\\', "/")
            .split('/')
            .any(|segment| segment == "target");
        if is_dev_studio {
            let profiles: [&str; 2] = if cfg!(debug_assertions) {
                ["debug", "release"]
            } else {
                ["release", "debug"]
            };
            for profile in profiles {
                let dir = manifest_dir
                    .join("..")
                    .join("..")
                    .join("target")
                    .join(profile);
                if let Some(found) = existing_binary_in_dir(&dir) {
                    return Ok(UwResolution {
                        path: found,
                        source: "dev-target",
                    });
                }
            }
        }
    }

    if let Some(local) = local_app_data {
        if let Some(found) = existing_binary_in_dir(&local.join("UW").join("bin")) {
            return Ok(UwResolution {
                path: found,
                source: "local-bin",
            });
        }
    }

    if let Some(found) = find_default_in_path(path_var) {
        return Ok(UwResolution {
            path: found,
            source: "path",
        });
    }

    Err(
        "UW_NOT_FOUND|could not find the `uw` binary. Set the `uw.path` setting (or the \
         UW_EXE environment variable) to its full path, place it next to UW Studio, or build \
         it with `cargo build -p uw_cli` (looked next to this app, in \
         ../../target/debug and ../../target/release relative to studio/src-tauri, in \
         %LOCALAPPDATA%/UW/bin, and on PATH)."
            .to_string(),
    )
}

fn resolve_uw_binary(preferred: Option<&str>, root: Option<&Path>) -> Result<UwResolution, String> {
    let env_lookup = |name: &str| std::env::var(name).ok();
    let current_exe = std::env::current_exe().ok();
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let local_app_data = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let path_var = std::env::var_os("PATH");
    resolve_uw_inner_with(
        preferred,
        root,
        &env_lookup,
        current_exe.as_deref(),
        manifest_dir,
        local_app_data.as_deref(),
        path_var.as_deref(),
    )
}

/// Upper bound for one server frame; a runaway or corrupt child must never
/// make the bridge allocate without limit.
const MAX_FRAME_BYTES: usize = 64 * 1024 * 1024;

/// Managed Tauri state holding the live `uw lsp` children keyed by session id.
#[derive(Default)]
pub(crate) struct LspState {
    sessions: Mutex<HashMap<u64, LspSession>>,
    next_id: AtomicU64,
}

struct LspSession {
    child: Child,
    stdin: Arc<Mutex<ChildStdin>>,
}

impl Drop for LspState {
    fn drop(&mut self) {
        let drained: Vec<LspSession> = match self.sessions.lock() {
            Ok(mut map) => map.drain().map(|(_, session)| session).collect(),
            Err(_) => Vec::new(),
        };
        for mut session in drained {
            let _ = session.child.kill();
            let _ = session.child.wait();
        }
    }
}

impl LspState {
    fn insert(&self, session: LspSession) -> Result<u64, String> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed) + 1;
        let mut sessions = self.lock()?;
        sessions.insert(id, session);
        Ok(id)
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, HashMap<u64, LspSession>>, String> {
        self.sessions
            .lock()
            .map_err(|_| "LSP state lock poisoned".to_string())
    }

    fn stdin_for(&self, session_id: u64) -> Result<Arc<Mutex<ChildStdin>>, String> {
        let sessions = self.lock()?;
        let session = sessions
            .get(&session_id)
            .ok_or_else(|| "LSP session is not running".to_string())?;
        Ok(Arc::clone(&session.stdin))
    }

    /// Removes a session and terminates its child. Dropping the last stdin
    /// handle signals EOF to a well-behaved server; kill+wait guarantees the
    /// process never outlives its Studio session.
    fn remove(&self, session_id: u64) {
        let session = self
            .lock()
            .ok()
            .and_then(|mut sessions| sessions.remove(&session_id));
        if let Some(LspSession { mut child, stdin }) = session {
            drop(stdin);
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LspStartInfo {
    session_id: u64,
    uw_path: String,
    uw_source: String,
}

/// Encodes one LSP JSON-RPC message as a `Content-Length` framed frame. The
/// length is the UTF-8 byte count of `body`, not its character count.
pub(crate) fn encode_frame(body: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(body.len() + 32);
    out.extend_from_slice(format!("Content-Length: {}\r\n\r\n", body.len()).as_bytes());
    out.extend_from_slice(body.as_bytes());
    out
}

/// Reads one framed LSP message. Header names are matched case-insensitively,
/// extra headers are ignored, and `Ok(None)` means clean EOF before a frame.
pub(crate) fn read_frame<R: BufRead>(reader: &mut R) -> std::io::Result<Option<String>> {
    let mut content_length: Option<usize> = None;
    loop {
        let mut line = String::new();
        let read = reader.read_line(&mut line)?;
        if read == 0 {
            return Ok(None);
        }
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty() {
            if content_length.is_some() {
                break;
            }
            continue;
        }
        let Some((name, value)) = trimmed.split_once(':') else {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "invalid LSP header line",
            ));
        };
        if name.trim().eq_ignore_ascii_case("Content-Length") {
            content_length = Some(value.trim().parse::<usize>().map_err(|_| {
                std::io::Error::new(std::io::ErrorKind::InvalidData, "invalid Content-Length header")
            })?);
        }
    }
    let Some(len) = content_length else {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "missing Content-Length header",
        ));
    };
    if len > MAX_FRAME_BYTES {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "LSP frame exceeds bridge size limit",
        ));
    }
    let mut buf = vec![0u8; len];
    reader.read_exact(&mut buf)?;
    Ok(Some(String::from_utf8_lossy(&buf).into_owned()))
}

fn status_json(kind: &str, detail: &str) -> String {
    serde_json::json!({ "kind": kind, "detail": detail }).to_string()
}

fn pump_stdout<R: Read>(stream: R, on_message: Channel<String>, on_status: Channel<String>) {
    let mut reader = BufReader::new(stream);
    loop {
        match read_frame(&mut reader) {
            Ok(Some(message)) => {
                if on_message.send(message).is_err() {
                    break;
                }
            }
            Ok(None) => {
                let _ = on_status.send(status_json("eof", ""));
                break;
            }
            Err(err) => {
                let _ = on_status.send(status_json("error", &err.to_string()));
                break;
            }
        }
    }
}

fn pump_stderr<R: Read>(stream: R, on_status: Channel<String>) {
    for line in BufReader::new(stream).lines() {
        match line {
            Ok(line) => {
                if on_status.send(status_json("stderr", &line)).is_err() {
                    break;
                }
            }
            Err(_) => break,
        }
    }
}

/// Spawns `uw lsp` and starts the stdout/stderr pump threads. Errors use a
/// `CODE|detail` prefix so the frontend can tell a missing `uw` binary apart
/// from a failed spawn without parsing English text.
fn spawn_backend(
    exe: &Path,
    root: Option<&Path>,
    on_message: Channel<String>,
    on_status: Channel<String>,
) -> Result<LspSession, String> {
    let mut cmd = Command::new(exe);
    cmd.arg("lsp")
        .env("UW_NO_SELF_UPDATE", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(dir) = root {
        if dir.is_dir() {
            cmd.current_dir(dir);
        }
    }
    hide_window(&mut cmd);
    let mut child = cmd.spawn().map_err(|err| {
        if err.kind() == std::io::ErrorKind::NotFound {
            format!("UW_NOT_FOUND|{err}")
        } else {
            format!("SPAWN_FAILED|{err}")
        }
    })?;
    let stdin = child
        .stdin
        .take()
        .ok_or_else(|| "SPAWN_FAILED|child stdin was not piped".to_string())?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "SPAWN_FAILED|child stdout was not piped".to_string())?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| "SPAWN_FAILED|child stderr was not piped".to_string())?;

    let stdout_message = on_message.clone();
    let stdout_status = on_status.clone();
    if let Err(err) = std::thread::Builder::new()
        .name("uw-lsp-stdout".to_string())
        .spawn(move || pump_stdout(stdout, stdout_message, stdout_status))
    {
        let _ = child.kill();
        let _ = child.wait();
        return Err(format!("SPAWN_FAILED|stdout reader thread: {err}"));
    }
    if let Err(err) = std::thread::Builder::new()
        .name("uw-lsp-stderr".to_string())
        .spawn(move || pump_stderr(stderr, on_status))
    {
        let _ = child.kill();
        let _ = child.wait();
        return Err(format!("SPAWN_FAILED|stderr reader thread: {err}"));
    }
    Ok(LspSession {
        child,
        stdin: Arc::new(Mutex::new(stdin)),
    })
}

#[tauri::command]
pub(crate) fn lsp_start(
    state: tauri::State<'_, LspState>,
    root: Option<String>,
    uw_path: Option<String>,
    on_message: Channel<String>,
    on_status: Channel<String>,
) -> Result<LspStartInfo, String> {
    let root_path = root
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from);
    let resolved = resolve_uw_binary(
        uw_path.as_deref().map(str::trim).filter(|value| !value.is_empty()),
        root_path.as_deref(),
    )?;
    let session = spawn_backend(
        &resolved.path,
        root_path.as_deref(),
        on_message,
        on_status,
    )?;
    let session_id = state.insert(session)?;
    Ok(LspStartInfo {
        session_id,
        uw_path: resolved.path.to_string_lossy().into_owned(),
        uw_source: resolved.source.to_string(),
    })
}

#[tauri::command]
pub(crate) fn lsp_send(
    state: tauri::State<'_, LspState>,
    session_id: u64,
    message: String,
) -> Result<(), String> {
    let stdin = state.stdin_for(session_id)?;
    let frame = encode_frame(&message);
    let write_result = {
        let mut guard = stdin
            .lock()
            .map_err(|_| "LSP stdin lock poisoned".to_string())?;
        guard
            .write_all(&frame)
            .and_then(|_| guard.flush())
    };
    match write_result {
        Ok(()) => Ok(()),
        Err(err) => {
            state.remove(session_id);
            Err(format!("LSP write failed: {err}"))
        }
    }
}

#[tauri::command]
pub(crate) fn lsp_stop(state: tauri::State<'_, LspState>, session_id: u64) -> Result<(), String> {
    state.remove(session_id);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn encode_frame_uses_utf8_byte_length() {
        let body = r#"{"jsonrpc":"2.0","method":"x","params":{"s":"ğüş"}}"#;
        let frame = encode_frame(body);
        let prefix = format!("Content-Length: {}\r\n\r\n", body.len());
        assert!(frame.starts_with(prefix.as_bytes()));
        assert_eq!(&frame[prefix.len()..], body.as_bytes());
        assert!(body.len() > body.chars().count());
    }

    #[test]
    fn read_frame_roundtrips_multiple_frames_and_extra_headers() {
        let first = r#"{"jsonrpc":"2.0","id":1,"result":{"ok":true}}"#;
        let second = r#"{"jsonrpc":"2.0","method":"textDocument/publishDiagnostics","params":{"uri":"file:///C:/a.uw","diagnostics":[]}}"#;
        let mut bytes = Vec::new();
        bytes.extend_from_slice(
            format!(
                "content-length: {}\r\nContent-Type: application/vscode-jsonrpc; charset=utf-8\r\n\r\n",
                first.len()
            )
            .as_bytes(),
        );
        bytes.extend_from_slice(first.as_bytes());
        bytes.extend_from_slice(&encode_frame(second));

        let mut cursor = Cursor::new(bytes);
        assert_eq!(read_frame(&mut cursor).unwrap().as_deref(), Some(first));
        assert_eq!(read_frame(&mut cursor).unwrap().as_deref(), Some(second));
        assert!(read_frame(&mut cursor).unwrap().is_none());
    }

    #[test]
    fn read_frame_rejects_bad_headers_and_truncated_bodies() {
        let mut bad_header = Cursor::new(b"not-a-header\r\n\r\n".to_vec());
        assert!(read_frame(&mut bad_header).is_err());

        let mut missing_length = Cursor::new(b"Content-Type: x\r\n\r\n{}".to_vec());
        assert!(read_frame(&mut missing_length).is_err());

        let mut bad_length = Cursor::new(b"Content-Length: nope\r\n\r\n{}".to_vec());
        assert!(read_frame(&mut bad_length).is_err());

        let mut truncated = Cursor::new(b"Content-Length: 10\r\n\r\n{}".to_vec());
        assert!(read_frame(&mut truncated).is_err());
    }

    #[test]
    fn missing_binary_reports_not_found_code() {
        let channel: Channel<String> = Channel::new(|_| Ok(()));
        let err = match spawn_backend(
            Path::new("uw_definitely_missing_binary_xyz"),
            None,
            channel.clone(),
            channel,
        ) {
            Ok(_) => panic!("missing binary must fail"),
            Err(err) => err,
        };
        assert!(err.starts_with("UW_NOT_FOUND|"), "unexpected error: {err}");
    }

    #[test]
    fn removing_unknown_session_is_a_noop() {
        let state = LspState::default();
        state.remove(4242);
        assert!(!state.lock().unwrap().contains_key(&4242));
        assert!(state.stdin_for(4242).is_err());
    }

    fn decode_body(body: tauri::ipc::InvokeResponseBody) -> String {
        let raw = match body {
            tauri::ipc::InvokeResponseBody::Json(json) => json,
            tauri::ipc::InvokeResponseBody::Raw(bytes) => {
                String::from_utf8_lossy(&bytes).into_owned()
            }
        };
        // `Channel<String>` serializes the string as a JSON string on the wire;
        // undo that quoting so assertions see the payload the webview receives.
        serde_json::from_str::<String>(&raw).unwrap_or(raw)
    }

    #[test]
    fn pump_stdout_forwards_frames_and_reports_eof() {
        let messages = Arc::new(Mutex::new(Vec::<String>::new()));
        let statuses = Arc::new(Mutex::new(Vec::<String>::new()));
        let m = Arc::clone(&messages);
        let s = Arc::clone(&statuses);
        let on_message: Channel<String> = Channel::new(move |body| {
            m.lock().unwrap().push(decode_body(body));
            Ok(())
        });
        let st = Arc::clone(&statuses);
        let on_status: Channel<String> = Channel::new(move |body| {
            st.lock().unwrap().push(decode_body(body));
            Ok(())
        });
        let mut input = Vec::new();
        input.extend_from_slice(&encode_frame(r#"{"jsonrpc":"2.0","id":1,"result":null}"#));
        input.extend_from_slice(&encode_frame(r#"{"jsonrpc":"2.0","method":"x"}"#));
        pump_stdout(Cursor::new(input), on_message, on_status);

        let got = messages.lock().unwrap();
        assert_eq!(got.len(), 2);
        assert!(got[0].contains(r#""id":1"#));
        assert!(got[1].contains(r#""method":"x""#));
        let status = statuses.lock().unwrap();
        assert_eq!(status.len(), 1);
        assert!(status[0].contains(r#""kind":"eof""#), "{}", status[0]);
        let _ = s;
    }

    #[test]
    fn pump_stderr_sends_each_line_as_status() {
        let statuses = Arc::new(Mutex::new(Vec::<String>::new()));
        let st = Arc::clone(&statuses);
        let on_status: Channel<String> = Channel::new(move |body| {
            st.lock().unwrap().push(decode_body(body));
            Ok(())
        });
        pump_stderr(Cursor::new(b"first line\nsecond line\n".to_vec()), on_status);
        let status = statuses.lock().unwrap();
        assert_eq!(status.len(), 2);
        assert!(status[0].contains("first line"));
        assert!(status[1].contains("second line"));
    }

    fn temp_dir(name: &str) -> PathBuf {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let base = std::env::temp_dir().join(format!(
            "uw-lsp-bridge-{}-{}-{}",
            name,
            std::process::id(),
            id
        ));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        base
    }

    fn place_binary(dir: &Path) -> PathBuf {
        std::fs::create_dir_all(dir).unwrap();
        let exe = dir.join(uw_exe_names()[0]);
        std::fs::write(&exe, b"stub").unwrap();
        exe
    }

    fn no_env(_name: &str) -> Option<String> {
        None
    }

    #[test]
    fn expand_uw_path_expands_percent_vars_and_tilde() {
        let lookup = |name: &str| match name {
            "MYUW" => Some("C:\\tools\\uw".to_string()),
            _ => None,
        };
        let home = Path::new("/home/tester");
        assert_eq!(
            expand_uw_path_with("  %MYUW%\\bin\\uw.exe ", &lookup, Some(home)),
            "C:\\tools\\uw\\bin\\uw.exe"
        );
        assert_eq!(
            expand_uw_path_with("~/tools/uw", &lookup, Some(home)),
            home.join("tools/uw").to_string_lossy()
        );
        assert_eq!(expand_uw_path_with("%UNKNOWN%\\uw", &lookup, Some(home)), "%UNKNOWN%\\uw");
    }

    #[test]
    fn resolve_prefers_explicit_setting_over_sibling_and_path() {
        let base = temp_dir("prefer-setting");
        let setting = place_binary(&base.join("setting"));
        let sibling = place_binary(&base.join("sibling"));
        let path_bin = place_binary(&base.join("pathbin"));
        let exe = sibling.with_file_name("uw-studio.exe");
        let path_var = std::env::join_paths([&path_bin]).unwrap();
        let got = resolve_uw_inner_with(
            Some(setting.to_str().unwrap()),
            None,
            &no_env,
            Some(&exe),
            &base.join("manifest"),
            None,
            Some(path_var.as_os_str()),
        )
        .expect("explicit setting resolves");
        assert_eq!(got.source, "setting");
        assert_eq!(got.path, setting);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn resolve_prefers_sibling_and_local_bin_before_path() {
        let base = temp_dir("prefer-order");
        let sibling = place_binary(&base.join("sibling"));
        let local = base.join("local");
        place_binary(&local.join("UW").join("bin"));
        let path_bin = place_binary(&base.join("pathbin"));
        let exe = sibling.with_file_name("uw-studio.exe");
        let path_var = std::env::join_paths([&path_bin]).unwrap();
        let got = resolve_uw_inner_with(
            None,
            None,
            &no_env,
            Some(&exe),
            &base.join("manifest"),
            Some(&local),
            Some(path_var.as_os_str()),
        )
        .expect("sibling resolves");
        assert_eq!(got.source, "sibling");
        assert_eq!(got.path, sibling);

        // Without a sibling, the installed ecosystem bin beats a PATH copy.
        std::fs::remove_dir_all(base.join("sibling")).unwrap();
        let got = resolve_uw_inner_with(
            None,
            None,
            &no_env,
            Some(&exe),
            &base.join("manifest"),
            Some(&local),
            Some(path_var.as_os_str()),
        )
        .expect("local bin resolves");
        assert_eq!(got.source, "local-bin");
        assert!(got.path.starts_with(local.join("UW").join("bin")));

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn resolve_relative_setting_uses_workspace_root_and_rejects_missing() {
        let base = temp_dir("relative-setting");
        let root = base.join("root");
        let binary = place_binary(&root.join("tools"));
        let relative = format!("tools/{}", uw_exe_names()[0]);
        let got = resolve_uw_inner_with(
            Some(&relative),
            Some(&root),
            &no_env,
            None,
            &base.join("manifest"),
            None,
            None,
        )
        .expect("relative path resolves");
        assert_eq!(got.path, binary);

        let err = resolve_uw_inner_with(
            Some("tools/missing-uw.exe"),
            Some(&root),
            &no_env,
            None,
            &base.join("manifest"),
            None,
            None,
        )
        .unwrap_err();
        assert!(err.starts_with("UW_PATH_INVALID|"), "{err}");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn resolve_bare_setting_name_searches_path_and_falls_through_uw_exe() {
        let base = temp_dir("bare-setting");
        let path_dir = base.join("pathbin");
        place_binary(&path_dir);
        let path_var = std::env::join_paths([&path_dir]).unwrap();
        let named = if cfg!(windows) { "uw.exe" } else { "uw" };
        let got = resolve_uw_inner_with(
            Some(named),
            None,
            &no_env,
            None,
            &base.join("manifest"),
            None,
            Some(path_var.as_os_str()),
        )
        .expect("bare name resolves on PATH");
        assert_eq!(got.source, "setting");
        assert_eq!(got.path, path_dir.join(named));

        // A missing UW_EXE is ignored (legacy override contract), then PATH is tried.
        let env_lookup = |name: &str| match name {
            "UW_EXE" => Some(base.join("gone").to_string_lossy().into_owned()),
            _ => None,
        };
        let got = resolve_uw_inner_with(
            None,
            None,
            &env_lookup,
            None,
            &base.join("manifest"),
            None,
            Some(path_var.as_os_str()),
        )
        .expect("PATH fallback resolves");
        assert_eq!(got.source, "path");
        assert_eq!(got.path, path_dir.join(uw_exe_names()[0]));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn resolve_uses_uw_exe_env_before_sibling() {
        let base = temp_dir("uw-exe-env");
        let env_binary = place_binary(&base.join("explicit"));
        let sibling_dir = base.join("sibling");
        place_binary(&sibling_dir);
        let env_lookup = |name: &str| match name {
            "UW_EXE" => Some(env_binary.to_string_lossy().into_owned()),
            _ => None,
        };
        let got = resolve_uw_inner_with(
            None,
            None,
            &env_lookup,
            Some(&sibling_dir.join("uw-studio.exe")),
            &base.join("manifest"),
            None,
            None,
        )
        .expect("UW_EXE resolves");
        assert_eq!(got.source, "env");
        assert_eq!(got.path, env_binary);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn resolve_dev_target_when_studio_runs_from_target_tree() {
        let base = temp_dir("dev-target");
        let repo = base.join("repo");
        let target_binary = place_binary(&repo.join("target").join("debug"));
        let manifest_dir = repo.join("studio").join("src-tauri");
        // The Studio binary lives in studio/src-tauri/target/debug (no sibling
        // uw there); the dev fallback points at <repo>/target/debug/uw.
        let studio_exe = manifest_dir
            .join("target")
            .join("debug")
            .join("uw-studio.exe");
        let got = resolve_uw_inner_with(
            None,
            None,
            &no_env,
            Some(&studio_exe),
            &manifest_dir,
            None,
            None,
        )
        .expect("dev target resolves");
        assert_eq!(got.source, "dev-target");
        assert_eq!(
            std::fs::canonicalize(&got.path).unwrap(),
            std::fs::canonicalize(&target_binary).unwrap()
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn resolve_missing_everywhere_reports_not_found_code() {
        let base = temp_dir("missing-all");
        let empty_path = base.join("empty-path");
        std::fs::create_dir_all(&empty_path).unwrap();
        let path_var = std::env::join_paths([&empty_path]).unwrap();
        let err = resolve_uw_inner_with(
            None,
            None,
            &no_env,
            Some(&base.join("sibling").join("uw-studio.exe")),
            &base.join("manifest"),
            Some(&base.join("local")),
            Some(path_var.as_os_str()),
        )
        .unwrap_err();
        assert!(err.starts_with("UW_NOT_FOUND|"), "{err}");
        let _ = std::fs::remove_dir_all(&base);
    }
}
