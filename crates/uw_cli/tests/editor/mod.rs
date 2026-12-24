//! `uw lsp` asked as an editor asks it, for the tests of the language: [`Editor::as_the_build`] holds what the editor says
//! of some files against what `uw check` says of them.
#![allow(dead_code)]

use std::collections::BTreeSet;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{json, Value};

pub struct Editor {
    server: Child,
    to: ChildStdin,
    from: BufReader<ChildStdout>,
    pub dir: PathBuf,
    atlas: PathBuf,
    asked: i64,
    pub version: i64,
    open: BTreeSet<String>,
}

impl Drop for Editor {
    fn drop(&mut self) {
        let _ = self.server.kill();
        let _ = self.server.wait();
        let _ = self.dir.parent().map(std::fs::remove_dir_all);
    }
}

pub fn uri(path: &Path) -> String {
    format!("file:///{}", path.display().to_string().replace('\\', "/").trim_start_matches('/'))
}

impl Editor {
    pub fn open(dir: &Path, atlas: &Path) -> Editor {
        let mut server = Command::new(env!("CARGO_BIN_EXE_uw")).arg("lsp").env("UW_ATLAS", atlas).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().expect("uw lsp runs");
        let to = server.stdin.take().expect("stdin");
        let from = BufReader::new(server.stdout.take().expect("stdout"));
        let mut editor = Editor { server, to, from, dir: dir.to_path_buf(), atlas: atlas.to_path_buf(), asked: 0, version: 0, open: BTreeSet::new() };
        let can = json!({ "textDocument": { "completion": { "completionItem": { "snippetSupport": true } }, "rename": { "prepareSupport": true } } });
        editor.ask("initialize", json!({ "capabilities": can, "rootUri": uri(dir) }));
        editor
    }

    pub fn send(&mut self, message: &Value) {
        let body = message.to_string();
        write!(self.to, "Content-Length: {}\r\n\r\n{body}", body.len()).and_then(|()| self.to.flush()).expect("write");
    }

    pub fn wait(&mut self, wanted: &dyn Fn(&Value) -> bool) -> Value {
        loop {
            let mut length = 0;
            loop {
                let mut line = String::new();
                assert!(self.from.read_line(&mut line).expect("read") > 0, "the server stopped");
                match line.trim() {
                    "" => break,
                    header => length = header.strip_prefix("Content-Length: ").map_or(length, |n| n.parse().expect("length")),
                }
            }
            let mut body = vec![0; length];
            self.from.read_exact(&mut body).expect("body");
            let message: Value = serde_json::from_slice(&body).expect("json");
            if wanted(&message) {
                return message;
            }
        }
    }

    pub fn ask(&mut self, method: &str, params: Value) -> Value {
        self.asked += 1;
        let id = self.asked;
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        self.wait(&|message| message["id"] == id && message.get("method").is_none())
    }

    /// Opens or changes a file without saving it; what is wrong in it as `(line from 1, message)`.
    pub fn write(&mut self, file: &str, text: &str) -> Vec<(u64, String)> {
        self.type_in(file, text);
        let version = self.version;
        let told = self.wait(&|message| message["method"] == "textDocument/publishDiagnostics" && message["params"]["version"] == version);
        let told = told["params"]["diagnostics"].as_array().expect("diagnostics").clone();
        told.iter().map(|one| (one["range"]["start"]["line"].as_u64().expect("line") + 1, one["message"].as_str().expect("message").to_owned())).collect()
    }

    pub fn type_in(&mut self, file: &str, text: &str) {
        self.version += 1;
        let (uri, version) = (uri(&self.dir.join(file)), self.version);
        let message = if self.open.insert(uri.clone()) {
            json!({ "jsonrpc": "2.0", "method": "textDocument/didOpen", "params": { "textDocument": { "uri": uri, "languageId": "uw", "version": version, "text": text } } })
        } else {
            json!({ "jsonrpc": "2.0", "method": "textDocument/didChange", "params": { "textDocument": { "uri": uri, "version": version }, "contentChanges": [{ "text": text }] } })
        };
        self.send(&message);
    }

    /// Asks about the place of `|` in `mark`.
    pub fn at(&mut self, method: &str, file: &str, text: &str, mark: &str, more: Value) -> Value {
        let bare = mark.replace('|', "");
        let at = text.find(&bare).unwrap_or_else(|| panic!("no `{bare}`")) + mark.find('|').expect("a mark");
        self.at_byte(method, file, text, at, more)
    }

    pub fn at_byte(&mut self, method: &str, file: &str, text: &str, at: usize, more: Value) -> Value {
        let (line, character) = (text[..at].matches('\n').count(), at - text[..at].rfind('\n').map_or(0, |n| n + 1));
        let mut params = json!({ "textDocument": { "uri": uri(&self.dir.join(file)) }, "position": { "line": line, "character": character } });
        params.as_object_mut().expect("params").extend(more.as_object().cloned().unwrap_or_default());
        self.ask(&format!("textDocument/{method}"), params)
    }

    /// What is offered where `|` stands in `typed`, which takes the place of `// here`.
    pub fn offered(&mut self, text: &str, typed: &str) -> Vec<Value> {
        let at = text.find("// here").expect("a place") + typed.find('|').expect("a mark");
        let text = text.replacen("// here", &typed.replace('|', ""), 1);
        self.type_in("mine.uw", &text);
        self.at_byte("completion", "mine.uw", &text, at, json!({}))["result"]["items"].as_array().expect("items").clone()
    }

    pub fn offers(&mut self, text: &str, typed: &str, wanted: &[&str]) {
        let items = self.offered(text, typed);
        let labels: Vec<&str> = items.iter().filter_map(|item| item["label"].as_str()).collect();
        for word in wanted {
            assert!(labels.iter().take(12).any(|label| label == word), "`{typed}` has no `{word}` among the first: {labels:?}");
        }
    }
    /// A new project in a folder of its own, open in an editor; `None` where the game's atlas is not.
    pub fn on_new_project(name: &str) -> Option<(Editor, PathBuf)> {
        let atlas = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/uw-staging/atlas.json");
        if !atlas.is_file() {
            eprintln!("skipped: no atlas at {}", atlas.display());
            return None;
        }
        let atlas = PathBuf::from(std::fs::canonicalize(atlas).expect("atlas").display().to_string().trim_start_matches(r"\\?\"));
        let root = std::env::temp_dir().join(format!("uw_lsp_pascal_{}_{name}", std::process::id()));
        std::fs::create_dir_all(&root).expect("folder");
        let made = Command::new(env!("CARGO_BIN_EXE_uw")).args(["new", name]).env("UW_ATLAS", &atlas).current_dir(&root).output().expect("uw runs");
        assert!(made.status.success(), "{}", String::from_utf8_lossy(&made.stderr));
        let dir = root.join(name);
        Some((Editor::open(&dir, &atlas), dir))
    }

    pub fn save(&mut self, file: &str) {
        let uri = uri(&self.dir.join(file));
        self.send(&json!({ "jsonrpc": "2.0", "method": "textDocument/didSave", "params": { "textDocument": { "uri": uri } } }));
    }

    pub fn end(mut self) {
        self.ask("shutdown", json!({}));
        self.send(&json!({ "jsonrpc": "2.0", "method": "exit" }));
        self.server.wait().expect("the server ends");
    }

    /// What is wrong with these files (`file: line 4: …`, sorted), which the editor and `uw check` have to say alike:
    /// typed one behind the other and never saved, in this order and the other way round, and written to the disk. The
    /// project is as before when this comes back.
    ///
    /// The editor may say more to a name nobody knows (`did you mean`). What is wrong in a file that is not the one it
    /// checks stands there as `other.uw: line 4: …`, and counts for that file.
    pub fn as_the_build(&mut self, files: &[(&str, &str)]) -> Vec<String> {
        let bare = |said: &str| said.split("; did you mean").next().unwrap_or(said).to_owned();
        let mut sides: Vec<(&str, BTreeSet<String>)> = Vec::new();
        for (way, order) in [("typed in this order", files.to_vec()), ("typed the other way round", files.iter().rev().copied().collect())] {
            for (file, text) in &order {
                self.write(file, text);
            }
            // each once more, now that all are there
            let mut said = BTreeSet::new();
            for (file, text) in &order {
                for (line, message) in self.write(file, &format!("{text}\n")) {
                    let elsewhere = files.iter().any(|(other, _)| message.starts_with(&format!("{other}: line ")));
                    said.insert(bare(&if elsewhere { message } else { format!("{file}: line {line}: {message}") }));
                }
            }
            for (file, _) in &order {
                self.write(file, "");
            }
            sides.push((way, said));
        }
        for (file, text) in files {
            std::fs::write(self.dir.join(file), text).expect("write");
        }
        let run = Command::new(env!("CARGO_BIN_EXE_uw")).arg("check").arg(&self.dir).env("UW_ATLAS", &self.atlas).output().expect("uw runs");
        for (file, _) in files {
            std::fs::remove_file(self.dir.join(file)).expect("remove");
        }
        let told = format!("{}{}", String::from_utf8_lossy(&run.stdout), String::from_utf8_lossy(&run.stderr)).replace(&format!("{}{}", self.dir.display(), std::path::MAIN_SEPARATOR), "");
        let build: BTreeSet<String> = told.lines().map(str::trim).filter(|line| line.contains(".uw: line ")).map(bare).collect();
        assert_eq!(run.status.success(), build.is_empty(), "{told}");
        for (way, said) in sides {
            assert_eq!(said, build, "the editor (left, {way}) and the build (right) say something else of {files:#?}");
        }
        build.into_iter().collect()
    }

    /// [`Editor::as_the_build`], and the same again from an editor that is opened when the files are on the disk already.
    pub fn as_the_build_and_the_disk(&mut self, files: &[(&str, &str)]) -> Vec<String> {
        let build = self.as_the_build(files);
        for (file, text) in files {
            std::fs::write(self.dir.join(file), text).expect("write");
        }
        let mut opened = Editor::open(&self.dir, &self.atlas);
        let mut said = BTreeSet::new();
        for (file, text) in files {
            let told = opened.write(file, text).into_iter().map(|(line, message)| format!("{file}: line {line}: {message}"));
            said.extend(told.map(|said| said.split("; did you mean").next().unwrap_or(&said).to_owned()));
        }
        // the folder belongs to this one
        opened.dir = PathBuf::from("none/none");
        drop(opened);
        for (file, _) in files {
            std::fs::remove_file(self.dir.join(file)).expect("remove");
        }
        assert_eq!(said.into_iter().collect::<Vec<_>>(), build, "opened with the files on the disk (left) and the build (right): {files:#?}");
        build
    }
}
