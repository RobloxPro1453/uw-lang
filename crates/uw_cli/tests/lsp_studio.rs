//! End-to-end test of `uw lsp` against the real binary: Studio-parity hover cards (explain
//! docs, kit traps, core vocabulary), record-field completion, signature help, semantic tokens
//! and the `uw fix imports` code action.

use std::collections::BTreeMap;
use std::io::{BufRead, Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::{Value, json};

const FIXTURE_ATLAS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/atlas_refs.json");

fn frame(value: &Value) -> Vec<u8> {
    let body = value.to_string();
    format!("Content-Length: {}\r\n\r\n{}", body.len(), body).into_bytes()
}

fn read_frames(bytes: &[u8]) -> Vec<Value> {
    let mut reader = std::io::BufReader::new(Cursor::new(bytes.to_vec()));
    let mut out = Vec::new();
    loop {
        let mut length: usize = 0;
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line).unwrap_or(0) == 0 {
                return out;
            }
            let trimmed = line.trim();
            if trimmed.is_empty() {
                if length == 0 {
                    continue;
                }
                break;
            }
            if let Some(value) = trimmed.to_lowercase().strip_prefix("content-length:") {
                length = value.trim().parse().expect("content-length number");
            }
        }
        let mut body = vec![0u8; length];
        reader.read_exact(&mut body).expect("complete body");
        out.push(serde_json::from_slice(&body).expect("json body"));
    }
}

fn run_lsp(dir: &Path, script: &[Value]) -> Vec<Value> {
    let mut input = Vec::new();
    for value in script {
        input.extend(frame(value));
    }
    let mut child = Command::new(env!("CARGO_BIN_EXE_uw"))
        .arg("lsp")
        .env("UW_ATLAS", FIXTURE_ATLAS)
        .env("UW_NO_SELF_UPDATE", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("uw lsp starts");
    child.stdin.take().expect("stdin").write_all(&input).expect("write script");
    let output = child.wait_with_output().expect("uw lsp finishes");
    assert!(
        output.status.success(),
        "uw lsp exit {:?}\nstderr: {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stderr)
    );
    let _ = dir;
    read_frames(&output.stdout)
}

fn temp_project(tag: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("uw_lsp_studio_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (name, text) in files {
        let path = dir.join(name);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(&path, text).unwrap();
    }
    dir
}

fn path_to_uri(path: &Path) -> String {
    let raw = path.display().to_string().replace('\\', "/");
    let raw = raw.strip_prefix("//?/").unwrap_or(&raw);
    let mut out = String::from("file:///");
    for byte in raw.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' | b':' => {
                out.push(byte as char)
            }
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}

fn replies(out: &[Value]) -> BTreeMap<i64, &Value> {
    out.iter()
        .filter_map(|m| m.get("id").and_then(Value::as_i64).map(|id| (id, m)))
        .collect()
}

#[test]
fn lsp_serves_studio_parity_features_end_to_end() {
    let main_text = concat!(
        "import std.math as m\n",
        "fn greet(name: text, count: number) -> text {\n",
        "  let total = m.clamp(1, 2, 3)\n",
        "  let r = agent.hit_points\n",
        "  let s = game.character_screen_requested\n",
        "  let x = set_relation\n",
        "  return greet(name, total)\n",
        "}\n",
        "\n",
        "new party.harbor like town_1 {\n",
        "  initial_coordinates = (0.0, 0.0)\n",
        "}\n",
    );
    let dir = temp_project(
        "end_to_end",
        &[
            ("main.uw", main_text),
            ("features/c.uw", "var c = 0\n"),
        ],
    );
    let main_path = dir.join("main.uw");
    let main_uri = path_to_uri(&main_path);
    let line_of = |needle: &str| -> (usize, usize) {
        for (idx, line) in main_text.lines().enumerate() {
            if let Some(col) = line.find(needle) {
                return (idx, line[..col].chars().count());
            }
        }
        panic!("needle {needle:?} not found");
    };
    let (rel_line, rel_col) = line_of("set_relation");
    let (hp_line, hp_col) = line_of("agent.hit_points");
    let (gs_line, gs_col) = line_of("game.character_screen_requested");
    let (rec_line, _) = line_of("initial_coordinates");
    let clamp_call = "m.clamp(1, ";
    let clamp_col = main_text.lines().nth(2).unwrap().find(clamp_call).unwrap() + clamp_call.len();
    let greet_call = "greet(name, ";
    let greet_col = main_text.lines().nth(6).unwrap().find(greet_call).unwrap() + greet_call.len();
    let script = vec![
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"rootUri":path_to_uri(&dir)}}),
        json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":main_uri,"text":main_text}}}),
        // 2: `uw explain` + kit trap callout for `set_relation`.
        json!({"jsonrpc":"2.0","id":2,"method":"textDocument/hover","params":{
            "textDocument":{"uri":main_uri},"position":{"line":rel_line,"character":rel_col + 2}}}),
        // 3: core property through `uw explain`.
        json!({"jsonrpc":"2.0","id":3,"method":"textDocument/hover","params":{
            "textDocument":{"uri":main_uri},"position":{"line":hp_line,"character":hp_col + 6}}}),
        // 4: engine hook through the core vocabulary fallback.
        json!({"jsonrpc":"2.0","id":4,"method":"textDocument/hover","params":{
            "textDocument":{"uri":main_uri},"position":{"line":gs_line,"character":gs_col + 5}}}),
        // 5: record-field completion inside the `new party.…` body (`init` fragment).
        json!({"jsonrpc":"2.0","id":5,"method":"textDocument/completion","params":{
            "textDocument":{"uri":main_uri},"position":{"line":rec_line,"character":6}}}),
        // 6: std signature help through the `as m` alias (second parameter active).
        json!({"jsonrpc":"2.0","id":6,"method":"textDocument/signatureHelp","params":{
            "textDocument":{"uri":main_uri},"position":{"line":2,"character":clamp_col}}}),
        // 7: project fn signature help.
        json!({"jsonrpc":"2.0","id":7,"method":"textDocument/signatureHelp","params":{
            "textDocument":{"uri":main_uri},"position":{"line":6,"character":greet_col}}}),
        // 8: semantic tokens for the whole buffer.
        json!({"jsonrpc":"2.0","id":8,"method":"textDocument/semanticTokens/full","params":{
            "textDocument":{"uri":main_uri}}}),
        // 9: `uw fix imports` source action on the entry file.
        json!({"jsonrpc":"2.0","id":9,"method":"textDocument/codeAction","params":{
            "textDocument":{"uri":main_uri},
            "range":{"start":{"line":0,"character":0},"end":{"line":0,"character":0}},
            "context":{"diagnostics":[]}}}),
        json!({"jsonrpc":"2.0","id":20,"method":"shutdown"}),
        json!({"jsonrpc":"2.0","method":"exit"}),
    ];
    let out = run_lsp(&dir, &script);
    let _ = std::fs::remove_dir_all(&dir);
    let by_id = replies(&out);

    // Capabilities: semantic tokens and signature help are advertised.
    let caps = &by_id[&1]["result"]["capabilities"];
    assert_eq!(caps["semanticTokensProvider"]["full"], true, "{caps}");
    assert_eq!(caps["signatureHelpProvider"]["triggerCharacters"], json!(["(", ","]));

    let trap_hover = by_id[&2]["result"]["contents"]["value"].as_str().unwrap_or("");
    assert!(trap_hover.contains("Motor Tuzağı"), "trap callout: {trap_hover}");
    assert!(trap_hover.contains("```uw"), "formatted explain card: {trap_hover}");

    let hp_hover = by_id[&3]["result"]["contents"]["value"].as_str().unwrap_or("");
    assert!(hp_hover.contains("agent.hit_points"), "core property hover: {hp_hover}");
    assert!(hp_hover.contains("Warband Motoru"), "native ops listed: {hp_hover}");

    let hook_hover = by_id[&4]["result"]["contents"]["value"].as_str().unwrap_or("");
    assert!(
        hook_hover.contains("game.character_screen_requested"),
        "core hook hover: {hook_hover}"
    );
    assert!(hook_hover.contains("uw words --core"), "core catalogue fallback: {hook_hover}");

    let items = by_id[&5]["result"]["items"].as_array().expect("completion items");
    let record = items
        .iter()
        .find(|i| i["label"] == "initial_coordinates")
        .unwrap_or_else(|| panic!("record field completion missing: {items:?}"));
    assert_eq!(record["kind"], 10, "{record}");
    assert!(
        record["detail"].as_str().unwrap().starts_with("party.initial_coordinates:"),
        "{record}"
    );

    let std_sig = &by_id[&6]["result"];
    assert_eq!(std_sig["activeParameter"], 1, "{std_sig}");
    assert_eq!(
        std_sig["signatures"][0]["label"],
        "fn math.clamp(x: number, lo: number, hi: number) -> number"
    );
    let fn_sig = &by_id[&7]["result"];
    assert_eq!(fn_sig["activeParameter"], 1, "{fn_sig}");
    assert_eq!(
        fn_sig["signatures"][0]["label"],
        "fn greet(name: text, count: number) -> text"
    );

    let data = by_id[&8]["result"]["data"].as_array().expect("semantic tokens data");
    assert!(!data.is_empty());
    assert_eq!(data.len() % 5, 0);
    let types: Vec<&str> = caps["semanticTokensProvider"]["legend"]["tokenTypes"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let mut has_engine_property = false;
    let mut has_function = false;
    let mut has_variable = false;
    let mut has_keyword = false;
    for chunk in data.chunks(5) {
        let token_type = types[chunk[3].as_u64().unwrap() as usize];
        let mods = chunk[4].as_u64().unwrap();
        if token_type == "property" && mods & 4 != 0 {
            has_engine_property = true;
        }
        if token_type == "function" {
            has_function = true;
        }
        if token_type == "variable" {
            has_variable = true;
        }
        if token_type == "keyword" {
            has_keyword = true;
        }
    }
    assert!(has_engine_property, "engine word property with defaultLibrary: {data:?}");
    assert!(has_function && has_variable && has_keyword, "token classifications: {data:?}");

    let actions = by_id[&9]["result"].as_array().expect("actions");
    let fix = actions
        .iter()
        .find(|a| a["title"] == "Add missing imports (uw fix imports)")
        .unwrap_or_else(|| panic!("uw fix action missing: {actions:?}"));
    let edit = &fix["edit"]["changes"][main_uri.as_str()][0];
    assert!(
        edit["newText"].as_str().unwrap().contains("import c"),
        "{edit}"
    );
}
