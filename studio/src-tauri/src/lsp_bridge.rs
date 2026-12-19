//! LSP bridge for UW Studio.
//!
//! Spawns the `uw lsp` language server as a child process and relays its
//! stdio JSON-RPC traffic to the webview over Tauri IPC channels. The webview
//! never opens a socket or a port: each frontend session gets its own child,
//! a channel for framed server messages (`on_message`) and a channel for
//! lifecycle/stderr lines (`on_status`). Frames written to the child's stdin
//! are `Content-Length` framed UTF-8 JSON bodies.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use tauri::ipc::Channel;

use crate::platform::{hide_window, locate_uw_inner};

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
    on_message: Channel<String>,
    on_status: Channel<String>,
) -> Result<LspStartInfo, String> {
    let uw_path = locate_uw_inner().map_err(|err| format!("UW_NOT_FOUND|{err}"))?;
    let root_path = root
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from);
    let session = spawn_backend(
        Path::new(&uw_path),
        root_path.as_deref(),
        on_message,
        on_status,
    )?;
    let session_id = state.insert(session)?;
    Ok(LspStartInfo {
        session_id,
        uw_path,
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
}
