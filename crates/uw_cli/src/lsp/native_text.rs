//! The language server for a `uw new <mod>` project, whose files hold Native's records (`crate::readable`)
//! and no `main.uw`. Errors while typing, completion, going to what a name stands for, what a script takes.
//!
//! The project is read once and again on every save, so a record one file defines is known in the others
//! after it was saved.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use serde_json::{json, Value};
use uw_atlas::Atlas;
use uw_decomp::project::{kind_meant, kind_said, moments, talk};
use uw_decomp::records::Schema;

use super::{fragment_at, path_key, path_to_uri, word_at, Diag};
use crate::readable::Project;

/// The folder of the project `path` belongs to, when its code is written as Native's records.
pub fn folder_of(path: &Path) -> Option<PathBuf> {
    let folder = path.ancestors().skip(1).find(|dir| dir.join("uw.toml").is_file())?;
    uw_decomp::project::is_second_text(folder).then(|| folder.to_path_buf())
}

/// Where a record stands: its kind, its file and its line from 0.
#[derive(Clone)]
struct Place {
    kind: String,
    file: PathBuf,
    line: usize,
    length: usize,
}

struct Opened {
    folder: PathBuf,
    atlas: &'static Atlas,
    schemas: &'static [Schema],
    /// `Err`: what keeps the project from being read, such as a bad constant
    project: Result<Project<'static>, Vec<String>>,
    places: HashMap<String, Vec<Place>>,
}

#[derive(Default)]
pub struct TextProjects {
    open: BTreeMap<String, Result<Opened, String>>,
}

impl Opened {
    fn new(folder: &Path) -> Result<Opened, String> {
        let (mut atlas, schemas) = crate::new::atlas_and_schemas(None)?;
        crate::new::install_names(&mut atlas, folder)?;
        // the server lives as long as the editor's window and opens a project once
        let (atlas, schemas): (&'static Atlas, &'static [Schema]) = (Box::leak(Box::new(atlas)), Vec::leak(schemas));
        let mut out = Opened { folder: folder.to_path_buf(), atlas, schemas, project: Err(Vec::new()), places: HashMap::new() };
        out.read(folder);
        Ok(out)
    }

    fn read(&mut self, folder: &Path) {
        self.project = Project::open(folder, self.atlas, self.schemas);
        self.places.clear();
        let mut files = Vec::new();
        // a folder that cannot be listed is the project's own error
        let _ = crate::readable::uw_files(folder, &mut files);
        for file in files {
            let Ok(text) = std::fs::read_to_string(&file) else { continue };
            for (line, kind, name) in headers(&text, self.schemas) {
                self.places.entry(name.to_owned()).or_default().push(Place { kind: kind.to_owned(), file: file.clone(), line, length: name.len() });
            }
        }
    }

    fn errors(&self, path: &Path, text: &str) -> Vec<Diag> {
        let project = match &self.project {
            Ok(project) => project,
            // `<file>: line 4: …` of this file; the others show theirs
            Err(errors) => {
                let here = format!("{}: ", path.display());
                return errors.iter().filter_map(|error| error.strip_prefix(&here)).map(|error| diag(text, 1, error)).collect();
            }
        };
        let mut out = Vec::new();
        let talks = talk::Talks::open(&self.folder);
        let mut pieces = talk::pieces(text, &talks);
        let nameless = pieces.iter_mut().flatten().filter(|piece| moments::is_moment(&piece.text));
        moments::Moments::open(&self.folder).number(&mut nameless.collect::<Vec<_>>());
        for piece in pieces {
            let piece = match piece {
                Ok(piece) => piece,
                Err((line, message)) => {
                    out.push(diag(text, line, &format!("line 1: {message}")));
                    continue;
                }
            };
            let (start, record) = (piece.start, &piece.text);
            let kind = record.split_whitespace().next().unwrap_or("");
            if kind == "const" {
                continue;
            }
            match self.schemas.iter().find(|schema| schema.kind == kind) {
                Some(schema) => {
                    if let Err(error) = project.check(schema, record) {
                        out.push(diag(text, 1, &piece.at_line(&error)));
                    }
                }
                None => {
                    let known: Vec<&str> = self.schemas.iter().map(|schema| schema.kind.as_str()).filter(|kind| !matches!(*kind, "dialog" | "trigger" | "simple_trigger")).map(kind_said).chain(["talk", "every", "on"]).collect();
                    out.push(diag(text, start, &format!("line 1: `{kind}` is no kind of record; a file holds: {}", known.join(", "))));
                }
            }
        }
        out
    }

    /// What can stand at the end of `fragment` (`troop.arena_m`, `center.lo`, `give_ce`).
    fn complete(&self, fragment: &str, text: &str) -> Vec<(String, u32, String)> {
        const FUNCTION: u32 = 3;
        const FIELD: u32 = 5;
        const VARIABLE: u32 = 6;
        const KEYWORD: u32 = 14;
        const VALUE: u32 = 12;
        let Ok(project) = &self.project else { return Vec::new() };
        let native = project.native();
        let mut out: Vec<(String, u32, String)> = Vec::new();
        if let Some((before, _)) = fragment.rsplit_once('.') {
            let head = before.rsplit('.').next().unwrap_or(before);
            if let Some(table) = native.words().heads.get(native::head_meant(head)).filter(|_| !before.contains('.')) {
                // the kind's own records, under the name a person knows them by
                let schema = self.schemas.iter().find(|schema| schema.table == *table);
                for (name, places) in &self.places {
                    if places.iter().any(|place| Some(place.kind.as_str()) == schema.map(|schema| schema.kind.as_str())) {
                        out.push((name.clone(), VALUE, head.to_owned()));
                    }
                }
            }
            let kind = if native.words().is_head(head) { Some(head) } else { native::kind_of_name(head) };
            for word in native.words().all() {
                let of_this = match kind {
                    Some(kind) => word.subject == kind,
                    None => word.has_object(),
                };
                // `game.current_hours` has nothing before the dot, `center.lord` has
                if of_this && word.has_object() == !native.words().is_head(head) {
                    let given: Vec<&str> = word.given().collect();
                    let called = matches!(word.role, native::Role::Run) || !given.is_empty();
                    let detail = if called { format!("{}({})", word.word, given.join(", ")) } else { word.subject.clone() };
                    out.push((word.word.clone(), if called { FUNCTION } else { FIELD }, detail));
                }
            }
            // `occupation.` -> `kingdom_hero`: what the kit numbers
            let list = format!("{head}.");
            for constant in self.atlas.constants.iter().filter(|_| !before.contains('.')) {
                if let Some(word) = self.atlas.said(&constant.name).strip_prefix(&list) {
                    out.push((word.to_owned(), VALUE, constant.value.to_string()));
                }
            }
            if !native.words().is_head(head) {
                out.extend(native.words().slot_words(kind).map(|(word, space)| (word.to_owned(), FIELD, format!("kept on the {space}"))));
            }
        } else {
            let talk = ["talk", "say", "reply", "goto", "close", "every", "fn"];
            out.extend(uw_core::native::syntax::KEYWORDS_IN_USE.iter().chain(&talk).map(|word| ((*word).to_owned(), KEYWORD, String::new())));
            for (name, places) in &self.places {
                if places.iter().any(|place| place.kind == "script") {
                    let params = native.script_params(name).unwrap_or(&[]).join(", ");
                    out.push((name.clone(), FUNCTION, format!("fn {name}({params})")));
                }
                // where `goto` can go
                if places.iter().any(|place| place.kind == "talk") {
                    out.push((name.clone(), VALUE, "talk".to_owned()));
                }
            }
            out.extend(native.words().all_heads().map(|head| (head.to_owned(), VARIABLE, String::new())));
            out.extend(self.atlas.globals.iter().map(|name| (self.atlas.said_global(name).to_owned(), VARIABLE, "kept in the save".to_owned())));
            out.extend(self.atlas.constants.iter().map(|constant| (self.atlas.said(&constant.name).to_owned(), 21, constant.value.to_string())));
            // what this file calls its own values
            for line in text.lines() {
                if let Some((name, _)) = line.split_once('=') {
                    let name = name.trim().trim_start_matches("let ").trim_end_matches(['+', '-', '*', '/', '%', ' ']);
                    if !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                        out.push((name.to_owned(), VARIABLE, String::new()));
                    }
                }
            }
        }
        let typed = fragment.rsplit('.').next().unwrap_or(fragment).to_ascii_lowercase();
        out.retain(|(label, ..)| label.to_ascii_lowercase().contains(&typed));
        // what begins like it first, then the rest
        out.sort_by(|a, b| {
            let starts = |label: &str| !label.to_ascii_lowercase().starts_with(&typed);
            (starts(&a.0), &a.0, a.1).cmp(&(starts(&b.0), &b.0, b.1))
        });
        out.dedup_by(|a, b| a.0 == b.0);
        out.truncate(300);
        out
    }

    /// The records `word` may stand for; `troop.praven` leaves only the troop.
    fn places(&self, line: &str, word: &str, start: usize) -> Vec<&Place> {
        let before: String = line.chars().take(start).collect();
        let name = word.rsplit('.').next().unwrap_or(word);
        let whole = format!("{before}{word}");
        let dotted = whole.strip_suffix(name).and_then(|rest| rest.strip_suffix('.'));
        let head = dotted.map(|rest| rest.rsplit(|c: char| !c.is_ascii_alphanumeric() && c != '_').next().unwrap_or(""));
        let kind = match head {
            Some(head) => {
                let Ok(project) = &self.project else { return Vec::new() };
                let Some(table) = project.native().words().heads.get(native::head_meant(head)) else { return Vec::new() };
                self.schemas.iter().find(|schema| schema.table == *table).map(|schema| schema.kind.as_str())
            }
            None => None,
        };
        let found = self.places.get(name).map(Vec::as_slice).unwrap_or(&[]);
        match kind {
            Some(kind) => found.iter().filter(|place| place.kind == kind).collect(),
            // a bare name in code is a script, in a field anything
            None if found.iter().any(|place| place.kind == "script") => found.iter().filter(|place| place.kind == "script").collect(),
            None => found.iter().collect(),
        }
    }
}

use uw_core::native::words as native;

/// `(line from 0, kind, name)` of every record of a file.
fn headers<'t>(text: &'t str, schemas: &[Schema]) -> Vec<(usize, &'t str, &'t str)> {
    let mut out = Vec::new();
    for (line, body) in text.lines().enumerate() {
        let Some((kind, rest)) = body.split_once(' ') else { continue };
        let kind = kind_meant(kind);
        if kind != "talk" && !schemas.iter().any(|schema| schema.kind == kind) {
            continue;
        }
        let end = rest.find(|c: char| !c.is_alphanumeric() && c != '_').unwrap_or(rest.len());
        if end > 0 {
            out.push((line, kind, &rest[..end]));
        }
    }
    out
}

/// The path under the cursor up to the name the cursor is on: `menu.camp` of `menu.camp.jump()`.
fn name_at(text: &str, line: usize, character: usize) -> Option<(String, usize, usize)> {
    let (word, start, _) = word_at(text, line, character)?;
    let on = character.saturating_sub(start);
    let end = word.chars().enumerate().position(|(at, c)| at >= on && c == '.').unwrap_or(word.chars().count());
    Some((word.chars().take(end).collect(), start, start + end))
}

/// `line 3:7: message` of a record that begins at `start`, as a mark on that line of the file.
fn diag(text: &str, start: usize, error: &str) -> Diag {
    let (line, message) = match error.strip_prefix("line ").and_then(|rest| rest.split_once(':')) {
        Some((line, message)) => (line.parse::<usize>().unwrap_or(1), message),
        None => (1, error),
    };
    let message = match message.split_once(':') {
        Some((column, message)) if !column.is_empty() && column.bytes().all(|b| b.is_ascii_digit()) => message,
        _ => message,
    };
    let line = (start + line).saturating_sub(1).max(1);
    let body = text.lines().nth(line - 1).unwrap_or("");
    let indent = body.chars().take_while(|c| c.is_whitespace()).count();
    Diag {
        line,
        column: indent + 1,
        end_line: line,
        end_column: body.trim_end().chars().map(char::len_utf16).sum::<usize>().max(indent + 1) + 1,
        severity: 1,
        code: "UW".to_owned(),
        message: message.trim().to_owned(),
    }
}

impl TextProjects {
    fn project(&mut self, folder: &Path) -> Result<&mut Opened, String> {
        self.open.entry(path_key(folder)).or_insert_with(|| Opened::new(folder)).as_mut().map_err(|error| error.clone())
    }

    /// Reads the project again: a file of it was saved.
    pub fn saved(&mut self, folder: &Path) {
        match self.open.get_mut(&path_key(folder)) {
            Some(Ok(opened)) => opened.read(folder),
            // what stopped it may be gone now
            _ => drop(self.open.remove(&path_key(folder))),
        }
    }

    pub fn errors(&mut self, folder: &Path, path: &Path, text: &str) -> Vec<Diag> {
        match self.project(folder) {
            Ok(opened) => opened.errors(path, text),
            Err(error) => vec![diag(text, 1, &format!("line 1: {error}"))],
        }
    }

    /// The answer to a request about a place in `text`; `None` when this server has none to give.
    pub fn answer(&mut self, method: &str, folder: &Path, text: &str, params: &Value) -> Option<Value> {
        let opened = self.project(folder).ok()?;
        let at = |name: &str| params.pointer(&format!("/position/{name}")).and_then(Value::as_u64).unwrap_or(0) as usize;
        let (line, character) = (at("line"), at("character"));
        match method {
            "textDocument/completion" => {
                let (fragment, start) = fragment_at(text, line, character);
                let from = start + fragment.rfind('.').map_or(0, |dot| dot + 1);
                let range = json!({ "start": { "line": line, "character": from }, "end": { "line": line, "character": character } });
                let items: Vec<Value> = opened
                    .complete(&fragment, text)
                    .into_iter()
                    .enumerate()
                    .map(|(n, (label, kind, detail))| {
                        json!({ "label": label, "kind": kind, "detail": detail, "sortText": format!("{n:04}"), "filterText": label,
                                "textEdit": { "range": range, "newText": label } })
                    })
                    .collect();
                Some(json!({ "isIncomplete": true, "items": items }))
            }
            "textDocument/definition" => {
                let (word, start, _) = name_at(text, line, character)?;
                let found: Vec<Value> = opened
                    .places(text.lines().nth(line)?, &word, start)
                    .into_iter()
                    .take(50)
                    .map(|place| {
                        let from = kind_said(&place.kind).len() + 1;
                        json!({ "uri": path_to_uri(&place.file), "range": {
                            "start": { "line": place.line, "character": from }, "end": { "line": place.line, "character": from + place.length } } })
                    })
                    .collect();
                Some(Value::from(found))
            }
            "textDocument/hover" => {
                let (word, start, end) = name_at(text, line, character)?;
                let place = opened.places(text.lines().nth(line)?, &word, start).first().map(|place| (*place).clone())?;
                let project = opened.project.as_ref().ok()?;
                let name = word.rsplit('.').next().unwrap_or(&word);
                let params = if place.kind == "script" { format!("({})", project.native().script_params(name).unwrap_or(&[]).join(", ")) } else { String::new() };
                let file = place.file.strip_prefix(folder).unwrap_or(&place.file).display().to_string().replace('\\', "/");
                Some(json!({
                    "contents": { "kind": "markdown", "value": format!("```uw\n{} {name}{params}\n```\n{file}:{}", kind_said(&place.kind), place.line + 1) },
                    "range": { "start": { "line": line, "character": start }, "end": { "line": line, "character": end } },
                }))
            }
            "textDocument/documentSymbol" => {
                let lines: Vec<&str> = text.lines().collect();
                let found = headers(text, opened.schemas);
                let symbols: Vec<Value> = found
                    .iter()
                    .enumerate()
                    .map(|(n, (line, kind, name))| {
                        let next = found.get(n + 1).map_or(lines.len(), |next| next.0);
                        let last = (*line + 1..next).rev().find(|at| !lines[*at].trim().is_empty()).unwrap_or(*line);
                        let head = lines[*line].trim_end_matches(['{', ' ']);
                        let said = kind_said(kind);
                        json!({ "name": head.strip_prefix(&format!("{said} ")).unwrap_or(name), "detail": said,
                                "kind": if *kind == "script" { 12 } else { 23 },
                                "range": { "start": { "line": line, "character": 0 }, "end": { "line": last, "character": lines[last].encode_utf16().count() } },
                                "selectionRange": { "start": { "line": line, "character": said.len() + 1 }, "end": { "line": line, "character": said.len() + 1 + name.len() } } })
                    })
                    .collect();
                Some(Value::from(symbols))
            }
            _ => None,
        }
    }
}
