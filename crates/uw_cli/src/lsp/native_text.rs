//! The language server for a `uw new <mod>` project, whose files hold Native's records (`crate::readable`)
//! and no `main.uw`. Errors while typing, completion, going to what a name stands for, what a script takes.
//!
//! The project is read once and again on every save, so a record one file defines is known in the others
//! after it was saved.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use serde_json::{json, Value};
use uw_atlas::Atlas;
use uw_core::pascal::{self, camel, snake, Cards, Things};
use uw_decomp::project::{extend, extras::Extras, kind_meant, kind_said, moments, source, talk};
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
    column: usize,
    length: usize,
}

struct Opened {
    folder: PathBuf,
    atlas: &'static Atlas,
    schemas: &'static [Schema],
    /// `Err`: what keeps the project from being read, such as a bad constant
    project: Result<Project<'static>, Vec<String>>,
    places: HashMap<String, Vec<Place>>,
    /// what a name alone means, in a project written in Pascal
    things: Option<Things>,
    /// the project's own kinds of card
    cards: Cards,
    /// what stands in two files, each with the file and line
    twice: Vec<String>,
}

#[derive(Default)]
pub struct TextProjects {
    open: BTreeMap<String, Result<Opened, String>>,
}

impl Opened {
    fn new(folder: &Path) -> Result<Opened, String> {
        let (mut atlas, schemas) = crate::new::atlas_and_schemas(folder, None)?;
        crate::new::install_names(&mut atlas, folder)?;
        // the server lives as long as the editor's window and opens a project once
        let (atlas, schemas): (&'static Atlas, &'static [Schema]) = (Box::leak(Box::new(atlas)), Vec::leak(schemas));
        let mut out = Opened { folder: folder.to_path_buf(), atlas, schemas, project: Err(Vec::new()), places: HashMap::new(), things: None, cards: Cards::default(), twice: Vec::new() };
        out.read(folder);
        Ok(out)
    }

    fn read(&mut self, folder: &Path) {
        self.places.clear();
        let mut files = Vec::new();
        // a folder that cannot be listed is the project's own error
        let _ = crate::readable::uw_files(folder, &mut files);
        let sources = source::is_pascal(folder).then(|| source::Sources::open(folder, &files));
        self.project = Project::open(folder, self.atlas, self.schemas).map_err(|errors| match &sources {
            Some(sources) => errors.into_iter().map(|error| sources.extended.said(error)).collect(),
            None => errors,
        });
        self.cards = sources.as_ref().map(|sources| sources.cards.clone()).unwrap_or_default();
        self.twice = sources.as_ref().map(|sources| sources.twice.clone()).unwrap_or_default();
        self.things = sources.map(|sources| sources.things.clone());
        for file in files {
            let Ok(text) = std::fs::read_to_string(&file) else { continue };
            for head in headers(&text, self.schemas, self.things.is_some()) {
                self.places.entry(head.name).or_default().push(Place { kind: head.kind, file: file.clone(), line: head.line, column: head.column, length: head.length });
            }
        }
    }

    fn errors(&self, path: &Path, text: &str) -> Vec<Diag> {
        // the plain text keeps every statement on its line
        let mut others = Vec::new();
        let mut extended = extend::Extended::default();
        // the lines a card of the project's own kind stands for, and the line it is written in
        let mut laid: Vec<(std::ops::Range<usize>, usize)> = Vec::new();
        let plain = self.things.clone().map(|mut things| {
            let mut cards = self.cards.clone();
            cards.forget(path);
            let (rest, mut made) = pascal::fields::learn(path, text).and_then(|(text, _)| cards.learn(path, &text, &source::taken)).and_then(|rest| cards.lay(path, &rest))?;
            cards.count(path, &made);
            let mut asked = pascal::Asked::new();
            let rest = cards.ask(&rest, &mut asked)?;
            for one in &mut made {
                one.text = cards.ask(&one.text, &mut asked).map_err(|error| pascal::Error { line: one.used, message: error.message })?;
            }
            things.add_pascal(&rest, &|kind| kind_meant(kind).to_owned());
            made.iter().for_each(|one| things.add_pascal(&one.text, &|kind| kind_meant(kind).to_owned()));
            let answers = cards.answers(&asked, &things).into_iter().filter_map(|(_, answer)| answer.ok());
            answers.for_each(|one| things.add_pascal(&one.text, &|kind| kind_meant(kind).to_owned()));
            pascal::read_lines(&rest, &things).and_then(|(mut plain, lines)| {
                extended.reads(path, lines);
                for one in &made {
                    let lines = extended.lay(path, &mut plain, one, &things).map_err(|message| pascal::Error { line: one.used, message })?;
                    // a screen is written in this file: its lines are found as they are
                    if one.lines.is_none() || one.from != path {
                        laid.push((lines, one.used));
                    }
                }
                // the card of the game and the pictures are no records
                let taken = |plain: &str, path: &Path| Extras::default().take(plain, path);
                // what is added to a thing is read where that thing stands; what that one is like, too
                let mut texts: Vec<(PathBuf, Result<String, String>)> = Vec::new();
                let mut seen = BTreeSet::from([path_key(path)]);
                let mut wanted = extend::targets(&plain);
                while let Some((kind, name)) = wanted.pop() {
                    for place in self.places.get(&name).into_iter().flatten().filter(|place| place.kind == kind) {
                        let file = &place.file;
                        if !seen.insert(path_key(file)) {
                            continue;
                        }
                        let read = || pascal::read_lines(&pascal::fields::learn(file, &std::fs::read_to_string(file).ok()?).ok()?.0, &things).ok();
                        let Some((plain, lines)) = read() else { continue };
                        wanted.extend(extend::targets(&plain));
                        extended.reads(file, lines);
                        texts.push((file.clone(), Ok(plain)));
                    }
                }
                texts.push((path.to_path_buf(), Ok(plain)));
                extended = extend::put(&mut texts, std::mem::take(&mut extended));
                let own = texts.pop().expect("this file is the last").1;
                others = texts.into_iter().filter_map(|(file, text)| Some((taken(&text.ok()?, &file).ok()?, file))).collect();
                own.map_err(|error| {
                    let said = error.strip_prefix(&format!("{}: line ", path.display())).and_then(|rest| rest.split_once(": ")).map(|(line, message)| (line.parse().unwrap_or(1), message.to_owned()));
                    let (line, message) = said.unwrap_or((1, error));
                    pascal::Error { line, message }
                })
                .and_then(|plain| taken(&plain, path))
            })
        });
        let plain = match plain {
            Some(Ok(plain)) => plain,
            Some(Err(error)) => return vec![diag(text, error.line, &format!("line 1: {}", error.message))],
            None => text.to_owned(),
        };
        let project = match &self.project {
            Ok(project) => project,
            // `<file>: line 4: …` of this file; the others show theirs
            Err(errors) => {
                let here = format!("{}: ", path.display());
                return errors.iter().filter_map(|error| error.strip_prefix(&here)).map(|error| diag(text, 1, error)).collect();
            }
        };
        let here = format!("{}: ", path.display());
        let mut out: Vec<Diag> = self.twice.iter().filter_map(|error| error.strip_prefix(&here)).map(|error| diag(text, 1, error)).collect();
        let talks = talk::Talks::open(&self.folder);
        let mut pieces = talk::pieces(&plain, &talks);
        let nameless = pieces.iter_mut().flatten().filter(|piece| moments::is_moment(&piece.text));
        moments::Moments::open(&self.folder).number(&mut nameless.collect::<Vec<_>>());
        for piece in pieces {
            let piece = match piece {
                Ok(piece) => piece,
                Err((line, message)) => {
                    let error = extended.said(format!("{here}line {line}: {message}"));
                    out.push(diag(text, 1, error.strip_prefix(&here).unwrap_or(&error)));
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
                    if let Err(error) = project.check(schema, &uw_decomp::project::bare(&piece, schema)) {
                        let line = piece.start;
                        match laid.iter().find(|(lines, _)| lines.contains(&line)) {
                            Some((_, used)) => out.push(diag(text, *used, &format!("line 1: {}", extended.said(format!("{here}{}", piece.at_line(&error)))))),
                            None => {
                                let error = extended.said(format!("{here}{}", piece.at_line(&error)));
                                out.push(diag(text, 1, error.strip_prefix(&here).unwrap_or(&error)));
                            }
                        }
                    }
                }
                None => {
                    let known: Vec<&str> = self.schemas.iter().map(|schema| schema.kind.as_str()).filter(|kind| !matches!(*kind, "dialog" | "trigger" | "simple_trigger")).map(kind_said).chain(["talk", "every", "on"]).collect();
                    let start = extended.said(format!("{here}line {start}: ")).strip_prefix(&here).and_then(|said| said.strip_prefix("line ")?.split(':').next()?.parse().ok()).unwrap_or(start);
                    out.push(diag(text, start, &format!("line 1: `{kind}` is no kind of record; a file holds: {}", known.join(", "))));
                }
            }
        }
        for (plain, file) in &others {
            for piece in talk::pieces(plain, &talks).into_iter().flatten() {
                let lines = piece.start..piece.start + piece.text.lines().count();
                let kind = piece.text.split_whitespace().next().unwrap_or("");
                let Some(schema) = self.schemas.iter().find(|schema| schema.kind == kind).filter(|_| extended.stands_in(file, lines, path)) else { continue };
                if let Err(error) = project.check(schema, &uw_decomp::project::bare(&piece, schema)) {
                    let error = extended.said(format!("{}: {}", file.display(), piece.at_line(&error)));
                    out.extend(error.strip_prefix(&here).map(|error| diag(text, 1, error)));
                }
            }
        }
        out
    }

    /// What can stand at the end of `fragment` (`troop.arena_m`, `center.lo`, `give_ce`).
    fn complete(&self, fragment: &str, text: &str) -> Vec<(String, u32, String)> {
        let capital = fragment.starts_with(|c: char| c.is_uppercase());
        let fragment = &self.plain(fragment);
        // names written with a capital: `KingHarlaus`, `PayGuard`
        let mut big: HashSet<String> = HashSet::new();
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
                        big.insert(name.clone());
                        out.push((name.clone(), VALUE, head.to_owned()));
                    }
                }
            }
            let thing = self.things.as_ref().and_then(|things| things.kind(head)).filter(|_| !before.contains('.'));
            // `Player` is the hero, `player` somebody in a game of many
            let is_head = native.words().is_head(head) && !(capital && thing.is_some());
            let kind = if is_head { Some(head) } else { thing.or_else(|| native::kind_of_name(head)) };
            for word in native.words().all() {
                let of_this = match kind {
                    Some(kind) => word.subject == kind,
                    None => word.has_object(),
                };
                // `game.current_hours` has nothing before the dot, `center.lord` has
                if of_this && word.has_object() != is_head {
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
            if !is_head {
                if kind == Some("troop") {
                    out.extend(native.abilities().into_iter().map(|name| (name, FIELD, "of the troop".to_owned())));
                }
                out.extend(native.own_fields(kind).map(|field| (field.name.clone(), FIELD, field.said())));
                out.extend(native.words().slot_words(kind).map(|(word, space)| (word.to_owned(), FIELD, format!("kept on the {space}"))));
            }
        } else {
            let talk = ["talk", "say", "reply", "goto", "close", "every", "fn"];
            match &self.things {
                Some(things) => {
                    let known = self.schemas.iter().map(|schema| kind_said(&schema.kind)).filter(|kind| !matches!(*kind, "dialog" | "trigger" | "simple_trigger" | "fn"));
                    let words = PASCAL.iter().chain(&pascal::screens::PARTS).chain(&pascal::screens::SAID).copied().chain(uw_decomp::project::cards::words()).chain(known);
                    out.extend(words.map(|word| (word.to_owned(), KEYWORD, String::new())));
                    // a thing of the game by its name alone
                    for (name, places) in &self.places {
                        if let Some(place) = places.iter().find(|place| things.kind(name) == Some(kind_said(&place.kind))) {
                            big.insert(name.clone());
                            out.push((name.clone(), VALUE, kind_said(&place.kind).to_owned()));
                        }
                    }
                }
                None => out.extend(uw_core::native::syntax::KEYWORDS_IN_USE.iter().chain(&talk).map(|word| ((*word).to_owned(), KEYWORD, String::new()))),
            }
            for (name, places) in &self.places {
                if places.iter().any(|place| place.kind == "script") {
                    let params = native.script_params(name).unwrap_or(&[]).join(", ");
                    big.insert(name.clone());
                    out.push((name.clone(), FUNCTION, format!("{} {}({params})", if self.things.is_some() { "procedure" } else { "fn" }, self.said(name, true))));
                }
                // where `goto` can go
                if places.iter().any(|place| place.kind == "talk") {
                    out.push((name.clone(), VALUE, "talk".to_owned()));
                }
            }
            out.extend(native.own_lists().map(|field| (field.name.clone(), VARIABLE, field.said())));
            out.extend(native.words().all_heads().map(|head| (head.to_owned(), VARIABLE, String::new())));
            out.extend(self.atlas.globals.iter().map(|name| (self.atlas.said_global(name).to_owned(), VARIABLE, "kept in the save".to_owned())));
            out.extend(self.atlas.constants.iter().map(|constant| (self.atlas.said(&constant.name).to_owned(), 21, constant.value.to_string())));
            // what this file calls its own values
            for line in text.lines() {
                if let Some((name, _)) = line.split_once('=') {
                    let name = name.trim().trim_end_matches(':').trim_start_matches("let ").trim_end_matches(['+', '-', '*', '/', '%', ' ']);
                    if !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                        out.push((if self.things.is_some() { snake(name) } else { name.to_owned() }, VARIABLE, String::new()));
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
        if self.things.is_some() {
            out.iter_mut().for_each(|(label, ..)| *label = self.said(label, big.contains(label)));
        }
        out
    }

    /// What is written in the file as the compiler's own words: `KingHarlaus.renown` is `king_harlaus.renown`.
    fn plain(&self, written: &str) -> String {
        match self.things {
            Some(_) => written.split('.').map(snake).collect::<Vec<_>>().join("."),
            None => written.to_owned(),
        }
    }

    /// The word its files begin such a record with.
    fn kind_said<'k>(&self, kind: &'k str) -> &'k str {
        if self.things.is_some() && kind == "script" { "procedure" } else { kind_said(kind) }
    }

    /// The other way round.
    fn said(&self, name: &str, big: bool) -> String {
        match self.things {
            Some(_) => name.split('.').map(|part| camel(part, big)).collect::<Vec<_>>().join("."),
            None => name.to_owned(),
        }
    }

    /// The records `word` may stand for; `troop.praven` leaves only the troop.
    fn places(&self, line: &str, word: &str, start: usize) -> Vec<&Place> {
        let (before, word) = (line.chars().take(start).collect::<String>(), &*self.plain(word));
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
        // `Praven` alone is the town, though a scene is called that too
        let alone = self.things.as_ref().and_then(|things| things.kind(name)).filter(|_| kind.is_none());
        if let Some(alone) = alone.filter(|alone| found.iter().any(|place| kind_said(&place.kind) == *alone)) {
            return found.iter().filter(|place| kind_said(&place.kind) == alone).collect();
        }
        match kind {
            Some(kind) => found.iter().filter(|place| place.kind == kind).collect(),
            // a bare name in code is a script, in a field anything
            None if found.iter().any(|place| place.kind == "script") => found.iter().filter(|place| place.kind == "script").collect(),
            None => found.iter().collect(),
        }
    }
}

use uw_core::native::words as native;

/// Words of a Pascal project that begin or join statements.
const PASCAL: [&str; 45] = [
    "record", "array", "none",
    "begin", "end", "extend", "if", "then", "else", "for", "in", "where", "do", "continue", "require", "backwards", "and", "or", "not", "return", "const", "procedure", "function", "on", "every", "talk", "say", "reply",
    "goto", "close", "while", "repeat", "until", "case", "of", "break", "exit", "to", "downto", "var", "card", "screen", "hud", "list", "open",
];

/// Where a record begins.
struct Head {
    line: usize,
    kind: String,
    name: String,
    /// the name as it is written
    column: usize,
    length: usize,
}

fn headers(text: &str, schemas: &[Schema], pascal: bool) -> Vec<Head> {
    let mut out = Vec::new();
    for (line, body) in text.lines().enumerate() {
        let Some((word, rest)) = body.split_once(' ') else { continue };
        let word = if pascal { snake(word) } else { word.to_owned() };
        let kind = if pascal && matches!(&*word, "procedure" | "function") { "script" } else { kind_meant(&word) };
        if kind != "talk" && !schemas.iter().any(|schema| schema.kind == kind) {
            continue;
        }
        let length = rest.find(|c: char| !c.is_alphanumeric() && c != '_' && c != '&').unwrap_or(rest.len());
        if length > 0 {
            let name = if pascal { snake(&rest[..length]) } else { rest[..length].to_owned() };
            out.push(Head { line, kind: kind.to_owned(), name, column: body.len() - rest.len(), length });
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
                        let from = place.column;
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
                let word = opened.plain(&word);
                let name = word.rsplit('.').next().unwrap_or(&word);
                let params = if place.kind == "script" { format!("({})", project.native().script_params(name).unwrap_or(&[]).join(", ")) } else { String::new() };
                let file = place.file.strip_prefix(folder).unwrap_or(&place.file).display().to_string().replace('\\', "/");
                Some(json!({
                    "contents": { "kind": "markdown", "value": format!("```uw\n{} {}{params}\n```\n{file}:{}", opened.kind_said(&place.kind), opened.said(name, true), place.line + 1) },
                    "range": { "start": { "line": line, "character": start }, "end": { "line": line, "character": end } },
                }))
            }
            "textDocument/documentSymbol" => {
                let lines: Vec<&str> = text.lines().collect();
                let found = headers(text, opened.schemas, opened.things.is_some());
                let symbols: Vec<Value> = found
                    .iter()
                    .enumerate()
                    .map(|(n, head)| {
                        let (line, kind) = (&head.line, &head.kind);
                        let next = found.get(n + 1).map_or(lines.len(), |next| next.line);
                        let last = (*line + 1..next).rev().find(|at| !lines[*at].trim().is_empty()).unwrap_or(*line);
                        let shown = lines[*line].trim_end_matches(['{', ';', ' ']);
                        json!({ "name": shown.split_once(' ').map_or(shown, |(_, rest)| rest), "detail": opened.kind_said(kind),
                                "kind": if *kind == "script" { 12 } else { 23 },
                                "range": { "start": { "line": line, "character": 0 }, "end": { "line": last, "character": lines[last].encode_utf16().count() } },
                                "selectionRange": { "start": { "line": line, "character": head.column }, "end": { "line": line, "character": head.column + head.length } } })
                    })
                    .collect();
                Some(Value::from(symbols))
            }
            _ => None,
        }
    }
}
