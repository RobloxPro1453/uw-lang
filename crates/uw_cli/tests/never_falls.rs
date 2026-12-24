//! An editor sends what is typed at every key. Whatever that is, `uw lsp` answers and goes on. Runs where the game's
//! atlas is.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use serde_json::{Value, json};

#[path = "../../uw_core/tests/broken/mod.rs"]
mod broken;

fn send(to: &mut ChildStdin, message: &Value) {
    let body = message.to_string();
    write!(to, "Content-Length: {}\r\n\r\n{body}", body.len()).and_then(|()| to.flush()).expect("the editor still runs");
}

/// What the server says, until it stops.
fn hear(out: impl Read + Send + 'static) -> Receiver<Value> {
    let (say, hear) = channel();
    std::thread::spawn(move || {
        let mut from = BufReader::new(out);
        loop {
            let mut length = 0;
            loop {
                let mut line = String::new();
                if from.read_line(&mut line).unwrap_or(0) == 0 {
                    return;
                }
                match line.trim() {
                    "" => break,
                    header => length = header.strip_prefix("Content-Length: ").map_or(length, |n| n.parse().expect("length")),
                }
            }
            let mut body = vec![0; length];
            if from.read_exact(&mut body).is_err() || say.send(serde_json::from_slice(&body).expect("json")).is_err() {
                return;
            }
        }
    });
    hear
}

#[test]
fn what_is_typed_badly_never_stops_the_editor() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/uw-staging/atlas.json");
    let Some(atlas) = std::env::var_os("UW_ATLAS").map(PathBuf::from).into_iter().chain([here]).find(|path| path.is_file()) else { return };
    let dir = std::env::temp_dir().join(format!("uw-never-falls-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let made = Command::new(env!("CARGO_BIN_EXE_uw")).args(["new", dir.to_str().expect("path"), "--atlas", atlas.to_str().expect("path")]).output().expect("uw runs");
    assert!(made.status.success(), "{}", String::from_utf8_lossy(&made.stderr));
    let mut server = Command::new(env!("CARGO_BIN_EXE_uw")).arg("lsp").env("UW_ATLAS", &atlas).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().expect("uw lsp runs");
    let mut to = server.stdin.take().expect("stdin");
    let said = hear(server.stdout.take().expect("stdout"));
    let mut errors = BufReader::new(server.stderr.take().expect("stderr"));
    let grumbles = std::thread::spawn(move || {
        let mut all = Vec::new();
        let _ = errors.read_to_end(&mut all);
        String::from_utf8_lossy(&all).into_owned()
    });
    let uri = |path: PathBuf| format!("file:///{}", path.display().to_string().replace('\\', "/").trim_start_matches('/'));
    let file = uri(dir.join("mine/typed.uw"));
    let answer = |id: i64| {
        loop {
            match said.recv_timeout(Duration::from_secs(120)) {
                Ok(message) if message["id"] == id && message.get("method").is_none() => return Some(message),
                Ok(_) => {}
                Err(_) => return None,
            }
        }
    };
    send(&mut to, &json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": { "capabilities": {}, "rootUri": uri(dir.clone()) } }));
    assert!(answer(0).is_some(), "no answer to the first message");
    let pieces = broken::pieces();
    let mut fallen = None;
    for seed in 0..300u64 {
        let text = broken::broken(&pieces, seed);
        let (method, id) = (if seed == 0 { "didOpen" } else { "didChange" }, seed as i64 + 1);
        let what = match seed {
            0 => json!({ "textDocument": { "uri": file, "languageId": "uw", "version": id, "text": text } }),
            _ => json!({ "textDocument": { "uri": file, "version": id }, "contentChanges": [{ "text": text }] }),
        };
        send(&mut to, &json!({ "jsonrpc": "2.0", "method": format!("textDocument/{method}"), "params": what }));
        // somewhere in it, somebody asks something
        let line = seed as usize % text.lines().count().max(1);
        let asked = ["completion", "hover", "definition", "documentSymbol", "signatureHelp"][seed as usize % 5];
        let place = json!({ "textDocument": { "uri": file }, "position": { "line": line, "character": seed % 9 } });
        send(&mut to, &json!({ "jsonrpc": "2.0", "id": id, "method": format!("textDocument/{asked}"), "params": place }));
        if answer(id).is_none() {
            fallen = Some(format!("seed {seed}, {asked}:\n{text}"));
            break;
        }
    }
    let _ = server.kill();
    let _ = server.wait();
    let _ = std::fs::remove_dir_all(&dir);
    let grumbles = grumbles.join().expect("stderr");
    assert!(fallen.is_none() && !grumbles.contains("panicked"), "{}\n{grumbles}", fallen.unwrap_or_default());
}
