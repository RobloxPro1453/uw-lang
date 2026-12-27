//! The language server for a `uw new <mod>` project, whose files hold Native's records (`crate::readable`)
//! and no `main.uw`. Errors while typing, completion, going to what a name stands for, what a script takes.
//!
//! The project is read once and again on every save, so a record one file defines is known in the others
//! after it was saved.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use serde_json::{json, Value};
use uw_atlas::Atlas;
use uw_core::pascal::{self, camel, snake, Front, Things};
use uw_decomp::project::{extend, extras::Extras, kind_said, moments, source, talk};
use uw_decomp::records::Schema;

use super::code::Code;
use super::complete::{self, World};
use super::index::{kind_meant, Decl, Index};
use super::past::{self, Gone};
use super::{mend, nav};
use super::{fragment_at, path_key, path_to_uri, word_at, Diag};
use crate::readable::{Added, Project};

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
    project: Result<Project<'static>, Vec<String>>,
    /// what is wrong in the files as they were read
    wrong: Vec<String>,
    /// where each record of a project older than Pascal stands
    places: HashMap<String, Vec<Place>>,
    /// what a name alone means, when the project is written in Pascal
    things: Option<Things>,
    /// what the files tell of each other, an open one as it stands in the editor
    front: Front,
    /// the same when the project was read
    first: Front,
    /// what the game itself has, without the mod
    game: Things,
    /// the same with what its names mean
    theirs: source::Theirs<'static>,
    /// what every file says, an open one as it stands in the editor
    index: Index,
    /// the files that say something else by now than when the project was read, and what they named then
    changed: HashMap<String, Vec<Decl>>,
    /// what the project named when it was read; the files that say something else are laid over it
    read: Option<(Things, Added)>,
    /// the files nobody typed in that mean something else by now, for what others tell
    again: BTreeSet<String>,
    /// a file could not be read whole when its names were taken from it
    rough: bool,
    /// constants that have a name or a value they cannot have: the file, the name, the how many-th of that name in the file
    /// (from 0), and why
    refused: Vec<(String, String, usize, String)>,
    /// the constants each of the files laid over it had when the project was read
    had: HashMap<String, BTreeSet<String>>,
    /// the files that say something else by now than on the disk
    typed: BTreeSet<String>,
    /// what is told with a mistake in it, by the file that does
    bad: Vec<(String, Gone)>,
    /// the states of the game's own talks that somebody answers in
    answered: BTreeSet<String>,
}

/// What was said of a piece of the plain text already: most of a file is the same when one line of it is left out.
type Judged = HashMap<(String, String), (Result<(), String>, Vec<String>)>;

/// How long all mistakes of one file are looked for: by who types, and by who asked for them.
const WHILE_TYPING: std::time::Duration = std::time::Duration::from_secs(3);
const PATIENCE: std::time::Duration = std::time::Duration::from_secs(5);

/// All that is wrong in the files the modder wrote, as an editor marks it: the file, the line and what it says, and
/// whether every file was looked at. `known`: what a build has found (`k.uw: line 4: …`); those files come first, for it
/// takes no longer than a person waits.
pub fn mistakes(folder: &Path, atlas: &Atlas, schemas: &[Schema], known: &[(String, usize, String)]) -> (Vec<(PathBuf, usize, String)>, bool) {
    let opening = std::time::Instant::now();
    // asked once, by a command that ends with what it says
    let (atlas, schemas): (&'static Atlas, &'static [Schema]) = (Box::leak(Box::new(atlas.clone())), Vec::leak(schemas.to_vec()));
    let mut opened = Opened::read(folder, atlas, schemas);
    opened.wrong = known.iter().map(|(file, line, message)| format!("{file}: line {line}: {message}")).collect();
    opened.typed_all();
    let begun = std::time::Instant::now();
    let first = |file: &Path| known.iter().any(|(known, ..)| *known == file.display().to_string());
    // what adds to the game's or happens on its own has no name to be known by
    let adds = |text: &str| text.lines().any(|line| ["extend ", "every ", "on ", "remove ", "override "].iter().any(|word| line.starts_with(word)));
    let own: HashSet<&Path> = opened.index.own_files().map(|file| file.path.as_path()).collect();
    let mut files: Vec<(bool, &Path, &str)> = opened.index.files.values().map(|file| (!first(&file.path), file.path.as_path(), file.text.as_str())).collect();
    files.retain(|(later, path, text)| !later || own.contains(path) || adds(text));
    // what is the modder's own before what only stands in a file of the game's
    files.sort_by_key(|(later, path, _)| (*later, !own.contains(path), *path));
    let (mut out, mut whole) = (Vec::new(), true);
    for (later, path, text) in files {
        if begun.elapsed() > PATIENCE || later && !own.contains(path) && opening.elapsed() > PATIENCE {
            whole = false;
            if later {
                break;
            }
            // what the build has found is told in any case
            out.extend(known.iter().filter(|(file, ..)| *file == path.display().to_string()).map(|(_, line, message)| (path.to_path_buf(), *line, message.clone())));
            continue;
        }
        let found = opened.errors(path, text, PATIENCE, &mut || false).unwrap_or_default();
        out.extend(found.into_iter().filter(|diag| diag.severity == 1).map(|diag| (path.to_path_buf(), diag.line, diag.message)));
    }
    (out, whole)
}

/// The projects that were opened in this window.
#[derive(Default)]
pub struct TextProjects {
    open: BTreeMap<String, Result<Opened, String>>,
    /// can the editor fill in a snippet?
    pub snippets: bool,
    /// which reading of a project is the last one asked for
    turn: u64,
}

/// A project that was read again behind the editor's back.
pub struct Again {
    folder: PathBuf,
    turn: u64,
    opened: Result<Opened, String>,
}

/// Is this said of a name that is made for an `after`, a `wait` or an `option for` of the file, which its writer never saw?
fn is_made(code: &Code, diag: &Diag) -> bool {
    let is_row = |name: &str| ["_later", "_step", "_turn", "_each", "_case"].iter().any(|part| name.split(part).nth(1).is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit())));
    let said = diag.message.split('`').nth(1).map(snake).unwrap_or_default();
    if diag.message.starts_with("this line does nothing: a call needs") {
        // `Slowly;` is a line the modder wrote; one with more in it is what stands for it
        let mut here = (0..code.tokens.len()).filter(|n| code.tokens[*n].line + 1 == diag.line);
        return here.nth(2).is_some() && (0..code.tokens.len()).any(|n| matches!(code.word(n).as_str(), "after" | "wait"));
    }
    is_row(&said) && !(0..code.tokens.len()).any(|n| code.word(n) == said)
}

/// The plain text of what a file says, for the names in it; and whether all of it could be read. While somebody is
/// typing, each piece speaks for itself, and of one that is not finished the first line does.
fn readable(text: &str, things: &Things) -> (Vec<String>, bool) {
    if let Ok(plain) = pascal::read(text, things) {
        return (vec![plain], true);
    }
    let code = Code::read(text);
    let first_line = |from: usize, to: usize| {
        let mut depth = 0;
        let end = (from..to).find(|n| {
            depth += i32::from(code.is(*n, "(")) - i32::from(code.is(*n, ")"));
            depth == 0 && code.is(*n, ";")
        })?;
        Some(&text[code.tokens[from].start..code.tokens[end].end])
    };
    let pieces = code.items.iter().filter_map(|item| {
        let whole = &text[code.tokens[item.from].start..code.tokens[item.to - 1].end];
        pascal::read(whole, things).ok().or_else(|| pascal::read(&format!("{}\nbegin\nend;\n", first_line(item.from, item.to)?), things).ok())
    });
    (pieces.collect(), false)
}

impl Opened {
    fn new(folder: &Path) -> Result<Opened, String> {
        let (mut atlas, schemas) = crate::new::atlas_and_schemas(folder, None)?;
        crate::new::install_names(&mut atlas, folder)?;
        // the server lives as long as the editor's window and opens a project once
        let (atlas, schemas): (&'static Atlas, &'static [Schema]) = (Box::leak(Box::new(atlas)), Vec::leak(schemas));
        Ok(Opened::read(folder, atlas, schemas))
    }

    fn read(folder: &Path, atlas: &'static Atlas, schemas: &'static [Schema]) -> Opened {
        let mut files = Vec::new();
        // a folder that cannot be listed is the project's own error
        let _ = crate::readable::uw_files(folder, &mut files);
        let pascal = source::is_pascal(folder);
        let ((project, wrong, sources), index) = std::thread::scope(|scope| {
            let index = scope.spawn(|| {
                pascal.then(|| {
                    let mut things = Things::default();
                    things.add_plain(&std::fs::read_to_string(folder.join(".uw/native.things")).unwrap_or_default(), &str::to_owned);
                    Index::open(&files, source::Theirs::new(folder, &things, Some(atlas)))
                })
            });
            let sources = source::Sources::open(folder, &files, Some(atlas));
            let (project, wrong) = match Project::of(folder, atlas, schemas, &files, &sources) {
                Ok((project, wrong)) => (Ok(project), wrong),
                Err(error) => (Err(vec![error]), Vec::new()),
            };
            ((project, wrong, sources), index.join().unwrap_or_default().unwrap_or_default())
        });
        let mut wrong: Vec<String> = wrong.into_iter().map(|error| sources.extended.said(error)).collect();
        wrong.extend(sources.twice.iter().cloned());
        let mut out = Opened { folder: folder.to_path_buf(), atlas, schemas, project, wrong, places: HashMap::new(), things: pascal.then(|| sources.things.clone()), front: sources.front.clone(), first: sources.front.clone(), game: sources.game.clone(), theirs: source::Theirs::new(folder, &sources.game, Some(atlas)), index, changed: HashMap::new(), read: None, again: BTreeSet::new(), rough: false, refused: Vec::new(), had: HashMap::new(), typed: BTreeSet::new(), bad: Vec::new(), answered: talk::answered(atlas) };
        out.read = out.things.clone().zip(out.project.as_ref().ok().map(|project| project.added()));
        if pascal && !out.wrong.is_empty() {
            out.typed_all();
        }
        out.bad = out.told_wrong();
        for file in files.iter().filter(|_| !pascal) {
            let Ok(text) = std::fs::read_to_string(file) else { continue };
            for head in headers(&text, schemas) {
                out.places.entry(head.name).or_default().push(Place { kind: head.kind, file: file.clone(), line: head.line, column: head.column, length: head.length });
            }
        }
        out
    }

    /// A file is open and says this now. What it names is known everywhere from here on; true when that is news.
    fn typed(&mut self, path: &Path, text: &str) -> bool {
        if self.things.is_none() {
            return false;
        }
        let key = path_key(path);
        let known = self.index.files.get(&key);
        if known.is_some_and(|file| file.text == text) {
            return false;
        }
        self.typed.insert(key.clone());
        self.remember_constants(&key);
        let known = self.index.files.get(&key);
        if !self.changed.contains_key(&key) {
            self.changed.insert(key.clone(), known.map(|file| file.decls.clone()).unwrap_or_default());
        }
        let others: Vec<(&Path, &str)> = self.index.own_files().filter(|file| path_key(&file.path) != key).map(|file| (file.path.as_path(), file.text.as_str())).collect();
        let again = self.front.learn_again(path, text, &others, &self.game, &self.theirs);
        let told = again.is_some();
        for file in again.into_iter().flatten().map(|file| path_key(&file)) {
            self.remember_constants(&file);
            self.again.insert(file);
        }
        // what is again as it was read needs no more care
        let (files, front, first) = (&self.index.files, &self.front, &self.first);
        self.again.retain(|key| files.get(key).is_none_or(|file| !front.same(first, &file.path)));
        let named = self.index.typed(path, text);
        if !told && !named && !self.rough {
            return false;
        }
        let rough = self.rough;
        self.take_names();
        told || named || rough != self.rough
    }

    /// As if somebody had just typed all that is the modder's: what one mistake keeps the build from knowing is known.
    fn typed_all(&mut self) {
        let own: Vec<(String, Vec<Decl>)> = self.index.own_files().map(|file| (path_key(&file.path), file.decls.clone())).collect();
        for (key, decls) in own {
            self.remember_constants(&key);
            self.changed.insert(key, decls);
        }
        self.take_names();
    }

    /// What a file calls its constants on the disk, those its types stand for as well. Asked before it is typed in.
    fn remember_constants(&mut self, key: &str) {
        if self.had.contains_key(key) {
            return;
        }
        let text = self.index.files.get(key).map(|file| self.front.lay_far(&file.path, &file.text).0.text).unwrap_or_default();
        let code = Code::read(&text);
        let names = (1..code.tokens.len()).filter(|n| code.word(n - 1) == "const").map(|n| code.word(n)).collect();
        self.had.insert(key.to_owned(), names);
    }

    /// Takes the names from all files that say something else than when the project was read, the way the build does:
    /// from what they are in the plain language, with what their cards stand for.
    fn take_names(&mut self) {
        let (Some((mut things, added)), Ok(project)) = (self.read.clone(), &mut self.project) else { return };
        project.set_added(added);
        self.rough = false;
        let keys: BTreeSet<&String> = self.changed.keys().chain(&self.again).collect();
        let files: Vec<&super::index::File> = keys.iter().filter_map(|key| self.index.files.get(*key)).collect();
        let front = &self.front;
        // each with the file it comes from
        let mut texts: Vec<(usize, String)> = Vec::new();
        let mut constants: Vec<(usize, String)> = Vec::new();
        let mut unread: Vec<String> = Vec::new();
        let mut asked = pascal::Asked::new();
        for (n, (file, (laid, wrong))) in files.iter().enumerate().zip(pascal::each(files.clone(), &|file| front.lay_far(&file.path, &file.text))).map(|((n, file), laid)| (n, (file, laid))) {
            if wrong.is_some() || !laid.also.is_empty() {
                self.rough = true;
                // a quest or a mission that is not written to its end yet is one all the same
                for decl in file.decls.iter().filter(|decl| !decl.game) {
                    let card = match decl.kind.as_str() {
                        "quest" => format!("quest {0};\nbegin\n  name := '{0}';\n  on start do\n  begin\n  end;\n  on finish do\n  begin\n  end;\n  on fail do\n  begin\n  end;\nend;\n", decl.written),
                        "mission" => format!("mission {0};\nbegin\n  scene := none;\nend;\n", decl.written),
                        // the names of a `type` that is not
                        "const" if !decl.is.is_empty() => {
                            unread.push(format!("{} = {}", decl.name, decl.is));
                            continue;
                        }
                        _ => continue,
                    };
                    texts.extend(front.lay(&file.path, &card).into_iter().flat_map(|laid| laid.made).map(|one| (n, one.text)));
                }
            }
            texts.push((n, laid.text));
            texts.extend(laid.made.into_iter().map(|one| (n, one.text)));
            asked.extend(front.asked_about(&file.path));
        }
        let add = |things: &mut Things, text: &str| things.add_pascal(text, &|kind| kind_meant(kind).to_owned());
        texts.iter().for_each(|(_, text)| add(&mut things, text));
        for answer in front.answers(&asked, &things) {
            add(&mut things, &answer.made.text);
            // it has no constants
            texts.push((usize::MAX, answer.made.text));
        }
        for (n, (plain, whole)) in pascal::each(texts, &|(n, text)| (n, readable(&text, &things))) {
            self.rough |= !whole;
            plain.iter().for_each(|plain| constants.extend(project.adds(self.schemas, plain).into_iter().map(|(_, text)| (n, text))));
        }
        // the mod's fields and variables come after the constants, as in the build
        let native = project.native_mut();
        let before = native.take_fields();
        let mut old: BTreeSet<&str> = self.had.iter().filter(|(key, _)| keys.contains(key)).flat_map(|(_, names)| names).map(String::as_str).collect();
        self.refused.clear();
        let mut times: HashMap<(usize, &str), usize> = HashMap::new();
        for (n, name, value) in constants.iter().filter_map(|(n, text)| text.split_once('=').map(|(name, value)| (*n, name.trim(), value.trim()))) {
            let time = times.entry((n, name)).and_modify(|time| *time += 1).or_default();
            let done = if old.remove(name) { native.change_constant(name, value) } else { native.add_constant(name, value) };
            if let (Err(why), Some(file)) = (done, files.get(n))
                && !front.names.is_twice(name)
            {
                self.refused.push((path_key(&file.path), name.to_owned(), *time, why));
            }
        }
        // most of these are there: what could not be read is told of where it stands
        for (name, value) in unread.iter().filter_map(|text| text.split_once(" = ")) {
            let _ = native.add_constant(name, value);
        }
        native.records = front.records();
        let told = front.told();
        for (n, field) in crate::fields::found(native, &told, &front.names).0.into_iter().enumerate() {
            let same = before.iter().find(|known| uw_core::native::read::Field { slot: known.slot, ..field.clone() } == **known);
            // its place in a saved game is given when the mod is built; here any free one does
            let slot = same.map_or(1_000_000 + 10_001 * (n as i64 + 1), |known| known.slot);
            native.add_field(uw_core::native::read::Field { slot, ..field });
        }
        self.things = Some(things);
        self.bad = self.told_wrong();
    }

    /// What the files of the modder's tell with a mistake in it: nothing is known of these, and what is wrong where they
    /// are used is no mistake of its own.
    fn told_wrong(&self) -> Vec<(String, Gone)> {
        let Ok(project) = &self.project else { return Vec::new() };
        let native = project.native();
        let mut out: Vec<(String, Gone)> = Vec::new();
        let gone = |name: &str, line: usize| Gone { told: Some(line), ..Gone::everywhere(name) };
        for (key, name, time, _) in &self.refused {
            let line = self.index.files.get(key).and_then(|file| file.decls.iter().filter(|decl| decl.kind == "const" && decl.name == *name).nth(*time)).map(|decl| decl.line);
            out.push((key.clone(), Gone { told: line, ..Gone::everywhere(name) }));
        }
        let told = self.front.told();
        out.extend(crate::fields::found(native, &told, &self.front.names).1.iter().map(|(told, _)| (path_key(&told.file), gone(&told.name, told.line.saturating_sub(1)))));
        let mut types: HashSet<&str> = HashSet::new();
        for file in self.index.own_files() {
            types.extend(self.front.types.names(&file.path).map(|(name, _)| name));
        }
        let is_kind = |kind: &str| {
            matches!(kind, "" | "integer" | "number" | "boolean" | "real" | "text" | "string" | "position" | "pos" | "array" | "list" | "procedure" | "function") || types.contains(kind) || native.words().is_head(native::type_meant(kind))
        };
        for file in self.index.own_files() {
            let key = path_key(&file.path);
            for decl in file.decls.iter().filter(|decl| !decl.game) {
                if !self.begins(&decl.kind) {
                    out.push((key.clone(), gone(&decl.name, decl.line)));
                }
                if !decl.is_procedure() {
                    continue;
                }
                for param in decl.params.iter().filter(|param| !is_kind(&snake(&param.is))) {
                    out.push((key.clone(), Gone { of: Some(decl.name.clone()), ..gone(&param.name, decl.line) }));
                }
                if decl.answer.as_ref().is_some_and(|answer| !is_kind(answer)) {
                    out.push((key.clone(), gone(&decl.name, decl.line)));
                }
            }
            // `type Sky = [Dawn, Dusk];`
            for (line, text) in file.text.lines().enumerate().filter(|(_, text)| text.get(..5).is_some_and(|word| word.eq_ignore_ascii_case("type "))) {
                let name = snake(text[5..].trim_start().split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).next().unwrap_or_default());
                if !name.is_empty() && !types.contains(name.as_str()) {
                    out.push((key.clone(), gone(&name, line)));
                }
            }
        }
        out
    }

    /// Nobody knows a name the message is about, and the mod tells it all the same: what keeps it from being known is
    /// told where it stands.
    fn is_told(&self, message: &str) -> bool {
        let Some(name) = message.split('`').nth(1).map(|name| snake(name.trim_matches(['{', '}']))) else { return false };
        let mut called = self.index.called(&name).filter(|(_, decl)| !decl.game);
        match message.strip_prefix("there is no ").and_then(|rest| rest.split_once(" called ")) {
            Some(("script", _)) => called.any(|(_, decl)| decl.is_procedure()),
            Some((kind, _)) => called.any(|(_, decl)| kind_meant(&decl.kind) == kind_meant(&kind.replace(' ', "_"))),
            None if message.contains("` has no `.") => {
                let field = message.split('`').nth(3).map(|name| snake(name.trim_matches('.'))).unwrap_or_default();
                // `troop` has it when a troop does; of what is no kind of record nobody knows more
                let whose = message.strip_prefix('`').and_then(|_| message.split('`').nth(1)).map(|name| uw_core::native::words::type_meant(&snake(name)).to_owned());
                let whose = whose.filter(|kind| self.schemas.iter().any(|schema| schema.kind == *kind));
                self.index.called(&field).any(|(_, decl)| !decl.game && decl.kind == "field" && whose.as_ref().is_none_or(|whose| uw_core::native::words::type_meant(&decl.of) == whose))
            }
            None => message.starts_with("nothing is called") && called.any(|(_, decl)| decl.kind != "field"),
        }
    }

    /// Does the whole project have to be read again now that this file was saved? What a file names anew is known
    /// already; what it names no more, or what is there twice, is not.
    fn is_stale(&self, path: &Path) -> bool {
        let key = path_key(path);
        let Some(before) = self.changed.get(&key) else { return self.things.is_none() };
        let now = self.index.files.get(&key).map(|file| file.decls.as_slice()).unwrap_or(&[]);
        let same = |a: &Decl, b: &Decl| a.shape() == b.shape();
        let twice = |decl: &Decl| self.index.called(&decl.name).filter(|(_, other)| other.kind == decl.kind && other.of == decl.of).count() > 1;
        let here = format!("{}: ", path.display());
        self.wrong.iter().any(|error| error.starts_with(&here))
            // what was wrong in another file may be right by now
            || self.again.iter().filter_map(|key| self.index.files.get(key)).any(|file| self.wrong.iter().any(|error| error.starts_with(&format!("{}: ", file.path.display()))))
            || before.iter().any(|old| !now.iter().any(|new| same(old, new)))
            || now.iter().any(|decl| decl.kind == "card" || self.cards_know(&decl.kind) || twice(decl))
    }

    /// Is this one of the project's own kinds of card?
    fn cards_know(&self, kind: &str) -> bool {
        self.index.called(kind).any(|(_, decl)| decl.kind == "card")
    }

    fn world(&self) -> Option<World<'_>> {
        Some(World { index: &self.index, native: self.project.as_ref().ok()?.native(), atlas: self.atlas, things: self.things.as_ref()? })
    }

    /// The files a thing is written in, for what is added to it elsewhere.
    fn written(&self, kind: &str, name: &str) -> Vec<(&Path, &str)> {
        let is = |decl: &Decl| if decl.is_procedure() { kind == "script" } else { kind_meant(&decl.kind) == kind };
        self.index.called(name).filter(|(_, decl)| is(decl)).map(|(file, _)| (file.path.as_path(), file.text.as_str())).collect()
    }

    /// Everything that is wrong in the file, as far as one mistake lets the next one be seen: each found one is put
    /// right or left out, and the rest is read again.
    /// `None` when `busy` said that something else is waiting.
    fn errors(&self, path: &Path, text: &str, wait: std::time::Duration, busy: &mut dyn FnMut() -> bool) -> Option<Vec<Diag>> {
        if self.things.is_none() {
            return Some(self.check(path, text, &mut Judged::new()).0);
        }
        let begun = std::time::Instant::now();
        let own = Code::read(text);
        let key = path_key(path);
        let (mut rest, mut out) = (text.to_owned(), Vec::<Diag>::new());
        // what nothing is known of, for its own line is wrong, or was left out
        let mut gone: Vec<Gone> = self.bad.iter().map(|(file, one)| Gone { told: one.told.filter(|_| *file == key), ..one.clone() }).collect();
        // the fields a card has lost
        let mut lost: Vec<String> = Vec::new();
        let mut seen: HashSet<(usize, String)> = HashSet::new();
        // the lines something was found in, whatever came of it
        let mut looked: HashSet<usize> = HashSet::new();
        let mut judged = Judged::new();
        for n in 0..200 {
            if n > 0 && busy() {
                return None;
            }
            let (mut found, stopped) = self.check(path, &rest, &mut judged);
            // what is only warned of holds for the text as it is, not for one with lines left out
            let warned: Vec<Diag> = found.extract_if(.., |diag| diag.severity > 1).collect();
            out.extend(warned.into_iter().filter(|_| n == 0));
            let (whole, mut more) = (Code::read(&rest), false);
            for mut diag in found {
                looked.insert(diag.line);
                let changed;
                // the lines are the same, but one of them may have gone by now
                let code = if more { changed = Code::read(&rest); &changed } else { &whole };
                if let Some(missing) = past::unclosed(code, diag.line.saturating_sub(1)).filter(|_| stopped) {
                    diag = self::diag(text, 1, &format!("line {}: {}", missing.line + 1, missing.message));
                    rest = past::ended(&rest, &missing);
                    more = true;
                    if seen.insert((diag.line, diag.message.clone())) {
                        out.push(diag);
                    }
                    continue;
                }
                let mut line = diag.line.saturating_sub(1);
                // `procdure Pay;`: what stands in it can only be read once that is put right
                if stopped && let Some((head, kind)) = past::kind_of(code, line).filter(|(_, kind)| !self.begins(kind)) {
                    line = head;
                    diag = self::diag(text, 1, &format!("line {}: {}", head + 1, self.no_kind(&kind)));
                }
                let again = seen.contains(&(diag.line, diag.message.clone())) || !seen.insert((diag.line, if stopped { String::new() } else { diag.message.clone() }));
                // what a line left out has said is not missing
                let unsaid = diag.message.contains(" still needs ");
                if unsaid {
                    for name in &lost {
                        let said = format!("`{}`", camel(name, false));
                        diag.message = diag.message.replace(&format!("{said}, "), "").replace(&format!(", {said}"), "").replace(&format!("needs {said};"), "needs;");
                    }
                }
                // said at the head of a loop, or in a line of a talk, of a name that stands in another
                let moved = if stopped { None } else { past::line_of(&whole, line, &diag.message) };
                if let Some(moved) = moved {
                    line = moved;
                    looked.insert(line + 1);
                    diag = self::diag(text, 1, &format!("line {}: {}", line + 1, diag.message));
                }
                let bare = |message: &str| message.split("; ").next().unwrap_or(message).to_owned();
                let again = again || out.iter().any(|one| one.severity == 1 && one.line == diag.line && bare(&one.message) == bare(&diag.message));
                let follows = if unsaid { diag.message.contains("needs;") } else { past::follows(&whole, line, &diag.message, stopped, &gone) || self.is_told(&diag.message) };
                // every line stays where it is, so what was found next to it still holds
                let fix = if stopped && !again { mend::fixes(code, line, &diag.message).into_iter().find(|fix| fix.sure) } else { None };
                let new = match fix {
                    Some(fix) => {
                        // with its `;` the line is as it was meant to be: what is wrong in it is another mistake
                        if fix.edit.new == ";" {
                            seen.remove(&(diag.line, String::new()));
                        }
                        seen.insert((diag.line, diag.message.clone()));
                        Some(mend::with(&rest, &mend::in_place(&rest, fix.edit)))
                    }
                    None if unsaid => None,
                    None => {
                        let before = gone.len();
                        let new = past::look(code, line, &diag.message, stopped, &mut gone);
                        // what a line gives to a variable of the mod tells nothing of it
                        let known = |one: &Gone| one.told.is_none() && one.of.is_none() && self.index.called(&one.name).any(|(_, decl)| matches!(decl.kind.as_str(), "var" | "const"));
                        let new_ones: Vec<Gone> = gone.split_off(before);
                        gone.extend(new_ones.into_iter().filter(|one| !known(one)));
                        lost.extend(gone[before..].iter().map(|one| one.name.clone()));
                        new
                    }
                };
                    if let Some(new) = new.filter(|new| *new != rest) {
                    (rest, more) = (new, true);
                }
                if !again && !follows {
                    self.say_more(&own, &mut diag);
                    mend::mark(&own, &mut diag);
                    out.push(diag);
                }
            }
            // a slow file is told of what was found so far
            if !more || begun.elapsed() > wait {
                break;
            }
        }
        // what only shows with all files side by side stays until this one is changed
        if !self.typed.contains(&key) && !self.again.contains(&key) {
            let here = format!("{}: ", path.display());
            let folder = format!("{}{}", self.folder.display(), std::path::MAIN_SEPARATOR);
            for diag in self.wrong.iter().filter_map(|error| error.strip_prefix(&here)).map(|error| diag(text, 1, &error.replace(&folder, ""))) {
                let bare = |message: &str| message.split("; ").next().unwrap_or(message).to_owned();
                let told = looked.contains(&diag.line) || out.iter().any(|one| one.line == diag.line || bare(&one.message) == bare(&diag.message));
                if !told && !past::follows(&own, diag.line.saturating_sub(1), &diag.message, false, &gone) && !self.is_told(&diag.message) {
                    out.push(diag);
                }
            }
        }
        // beside a mistake, what is only odd is often odd because of it
        if out.iter().any(|diag| diag.severity == 1) {
            out.retain(|diag| diag.severity == 1);
        }
        // what an `after` or a `wait` stands for follows from what is wrong in it
        if out.iter().any(|diag| !is_made(&own, diag)) {
            out.retain(|diag| !is_made(&own, diag));
        }
        // a procedure inside one that lacks an `end` is known to nobody
        if out.iter().any(|diag| diag.message.starts_with("`end` is missing for ")) {
            let is_inside = |name: &str| (1..own.tokens.len()).any(|n| matches!(own.word(n - 1).as_str(), "procedure" | "function") && own.word(n) == name);
            out.retain(|diag| !(diag.message.starts_with("nothing is called ") && diag.message.split('`').nth(1).is_some_and(|name| is_inside(&snake(name)))));
        }
        out.sort_by_key(|diag| (diag.line, diag.column));
        // the text took the bracket with it
        let mut open = false;
        // of a name that is told twice nothing more is said there
        let twice: BTreeSet<usize> = out.iter().filter(|diag| diag.message.starts_with("there are two `")).map(|diag| diag.line).collect();
        out.retain(|diag| !twice.contains(&diag.line) || diag.message.starts_with("there are two `"));
        out.retain(|diag| {
            let bracket = open && diag.message.starts_with("a bracket is not closed before ");
            open = diag.message.starts_with("this text has no closing ");
            !bracket
        });
        Some(out)
    }

    /// The names that come near one nobody knows.
    fn say_more(&self, code: &Code, diag: &mut Diag) {
        let line = diag.line.saturating_sub(1);
        if diag.message.starts_with("this line does nothing") {
            let first = code.tokens.iter().position(|token| token.line == line).unwrap_or(usize::MAX);
            let name = code.word(first);
            let known = self.things.as_ref().is_some_and(|things| things.kind(&name).is_some()) || self.index.called(&name).next().is_some();
            if known || !code.said(first).starts_with(char::is_uppercase) {
                return;
            }
            diag.message = format!("nothing is called `{}`", code.said(first));
        }
        let unknown = ["nothing is called", "there is no script called", "has no `."].iter().any(|said| diag.message.contains(said));
        if !unknown || diag.message.contains("did you mean") || diag.message.contains("there is `") {
            return;
        }
        let member = diag.message.contains("has no `.");
        let Some(wrong) = diag.message.split('`').skip(1).step_by(2).nth(usize::from(member)).map(|name| snake(name.trim_matches(['.', '{', '}']))) else { return };
        let things = self.things.iter().flat_map(|things| things.names()).filter(|name| !name.ends_with(pascal::names::OWN)).filter(|_| !member);
        if wrong.len() < 3 {
            return;
        }
        let near: Vec<&str> = uw_atlas::near::near(&wrong, self.index.names().filter(|(_, decl)| !member || decl.kind == "field" || !decl.params.is_empty()).map(|(name, _)| name).chain(things)).into_iter().take(3).collect();
        let near: Vec<String> = near.iter().map(|name| format!("`{}{}`", if member { "." } else { "" }, camel(name, !member && !self.index.called(name).any(|(_, decl)| matches!(decl.kind.as_str(), "var" | "const"))))).collect();
        if !near.is_empty() {
            diag.message = format!("{}; did you mean {}?", diag.message, near.join(" or "));
        }
    }

    /// What the editor can do about the mistakes in these lines.
    fn fixes(&self, path: &Path, text: &str, uri: &str, lines: std::ops::RangeInclusive<usize>) -> Vec<Value> {
        let code = Code::read(text);
        let mut out = Vec::new();
        for diag in self.errors(path, text, WHILE_TYPING, &mut || false).unwrap_or_default().into_iter().filter(|diag| lines.contains(&(diag.line - 1))) {
            let shown = super::diag_to_json(&diag);
            let mut fixes = mend::fixes(&code, diag.line - 1, &diag.message);
            if let Some(world) = self.world() {
                fixes.extend(mend::make(&code, diag.line - 1, &diag.message, &|from, to| complete::kind_of(&world, &code, from, to)));
            }
            out.extend(fixes.iter().map(|fix| mend::action(uri, &code, fix, &shown)));
        }
        out
    }

    /// With the names as this text has them, which the build takes from the disk.
    fn as_written(&self, text: &str, mut diag: Diag) -> Diag {
        if let Some(things) = &self.things {
            let line = text.lines().nth(diag.line.saturating_sub(1)).unwrap_or_default();
            diag.message = pascal::hints::told(&diag.message, line, text, things);
        }
        diag
    }

    /// `file: line 4: …` as a mark in this file: on that line, or on the line `used`, which has to do with it, when it
    /// stands in another one.
    fn place(&self, path: &Path, text: &str, said: &str, used: usize) -> Diag {
        let folder = format!("{}{}", self.folder.display(), std::path::MAIN_SEPARATOR);
        match said.strip_prefix(&format!("{}: ", path.display())) {
            Some(here) => self.as_written(text, diag(text, 1, &here.replace(&folder, ""))),
            None => diag(text, used, &format!("line 1: {}", said.replace(&folder, ""))),
        }
    }

    /// What the compiler finds, and whether it could not read on past that.
    fn check(&self, path: &Path, text: &str, judged: &mut Judged) -> (Vec<Diag>, bool) {
        // the plain text keeps every statement on its line
        let mut others = Vec::new();
        let mut extended = extend::Extended::default();
        // the lines a card of the project's own kind stands for, and the line it is written in
        let mut laid: Vec<(std::ops::Range<usize>, usize)> = Vec::new();
        // what is wrong and keeps nothing else from being read
        let mut out: Vec<Diag> = Vec::new();
        // what stands in another file, too
        let mut twice: Vec<String> = Vec::new();
        let plain = self.things.clone().map(|mut things| {
            let mut front = self.front.clone();
            // lines may be left out of this text, while those who call its procedures know it as it is
            front.inner.keep = true;
            let (read, wrong) = front.read(path, text, &self.game, &self.theirs);
            if let Some(wrong) = wrong {
                return Err(self.place(path, text, &wrong.said(path), wrong.error.line));
            }
            let at = |line: usize, message: &str| self.as_written(text, diag(text, line, &format!("line 1: {message}")));
            out.extend(read.also.iter().map(|error| at(error.line, &error.message)));
            out.extend(read.notes.iter().map(|note| Diag { severity: 2, ..at(note.line, &note.message) }));
            let pascal::Laid { text: rest, made, asked, .. } = read;
            things.add_pascal(&rest, &|kind| kind_meant(kind).to_owned());
            made.iter().for_each(|one| things.add_pascal(&one.text, &|kind| kind_meant(kind).to_owned()));
            for answer in front.answers(&front.asked_about(path), &things) {
                let used = asked.get(&answer.what);
                if let Some(error) = answer.wrong
                    && (answer.file == path || used.is_some())
                {
                    out.push(self.place(path, text, &format!("{}: {error}", answer.file.display()), used.copied().unwrap_or(error.line)));
                }
                if used.is_some() {
                    things.add_pascal(&answer.made.text, &|kind| kind_meant(kind).to_owned());
                }
            }
            if let Ok(project) = &self.project {
                let told = front.told();
                let (_, wrong) = crate::fields::found(project.native(), &told, &front.names);
                out.extend(wrong.iter().filter(|(told, _)| told.file == path).map(|(told, message)| at(told.line, message)));
            }
            pascal::read_lines(&rest, &things).map_err(|error| at(error.line, &error.message)).and_then(|(mut plain, lines)| {
                extended.reads(path, lines);
                for one in &made {
                    let lines = extended.lay(path, &mut plain, one, &things).map_err(|said| self.place(path, text, &said, one.used))?;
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
                if wanted.iter().any(|(kind, name)| self.written(kind, name).is_empty()) {
                    let kind = |decl: &Decl| if decl.is_procedure() { "script".to_owned() } else { kind_meant(&decl.kind).to_owned() };
                    extended.known = self.index.names().map(|(name, decl)| (kind(decl), name.to_owned())).collect();
                }
                // what another file takes out or puts in its place is not there as the game has it
                let mut next: Vec<(&Path, &str)> = self.index.own_files().filter(|file| file.changes_the_game()).map(|file| (file.path.as_path(), file.text.as_str())).collect();
                while !next.is_empty() || !wanted.is_empty() {
                    next.extend(wanted.pop().into_iter().flat_map(|(kind, name)| self.written(&kind, &name)));
                    for (file, text) in std::mem::take(&mut next) {
                        if !seen.insert(path_key(file)) {
                            continue;
                        }
                        let read = || {
                            let laid = front.lay(file, text).ok()?;
                            Some((pascal::read_lines(&laid.text, &things).ok()?, laid.made))
                        };
                        let Some(((mut plain, lines), made)) = read() else { continue };
                        extended.reads(file, lines);
                        // a card that is wrong is told of where it stands
                        if !made.iter().all(|one| extended.lay(file, &mut plain, one, &things).is_ok()) {
                            continue;
                        }
                        wanted.extend(extend::targets(&plain));
                        texts.push((file.to_path_buf(), Ok(plain)));
                    }
                }
                // what a card is `like` is not in it yet, as in a build
                twice = self.told_twice(path, &plain, &extended);
                texts.push((path.to_path_buf(), Ok(plain)));
                extended = extend::put(&mut texts, std::mem::take(&mut extended));
                let own = texts.pop().expect("this file is the last").1;
                others = texts.into_iter().filter_map(|(file, text)| Some((taken(&text.ok()?, &file).ok()?, file))).collect();
                own.map_err(|error| {
                    let said = error.strip_prefix(&format!("{}: line ", path.display())).and_then(|rest| rest.split_once(": ")).map(|(line, message)| (line.parse().unwrap_or(1), message.to_owned()));
                    let (line, message) = said.unwrap_or((1, error));
                    at(line, &message)
                })
                .and_then(|plain| {
                    let mut extras = Extras::default();
                    let taken = extras.take(&plain, path).map_err(|error| at(error.line, &error.message))?;
                    // the pictures and models it names are files of the project
                    if extras != Extras::default() {
                        let wrong = crate::extras::problems(&self.folder, &extras).into_iter().chain(crate::bring::problems(&self.folder, &extras, self.atlas).0);
                        let here = format!("{}: line ", path.display());
                        out.extend(wrong.filter_map(|error| {
                            let said = extended.placed(error);
                            let (line, message) = said.strip_prefix(&here)?.split_once(": ")?;
                            Some(diag(text, line.parse().ok()?, message))
                        }));
                    }
                    Ok(taken)
                })
            })
        });
        let plain = match plain {
            Some(Ok(plain)) => plain,
            // the rest is said when this one is looked past
            Some(Err(error)) => return (vec![error], true),
            None => text.to_owned(),
        };
        let here = format!("{}: ", path.display());
        let said = |errors: &[String]| errors.iter().filter_map(|error| error.strip_prefix(&here)).map(|error| diag(text, 1, error)).collect::<Vec<_>>();
        let project = match &self.project {
            Ok(project) if self.things.is_some() || self.wrong.is_empty() => project,
            // `<file>: line 4: …` of this file; the others show theirs
            Ok(_) => return (said(&self.wrong), false),
            Err(errors) => return (said(errors), false),
        };
        let talks = talk::Talks::open(&self.folder);
        let mut pieces = talk::pieces(&plain, &talks);
        let nameless = pieces.iter_mut().flatten().filter(|piece| moments::is_moment(&piece.text));
        moments::Moments::open(&self.folder).number(&mut nameless.collect::<Vec<_>>());
        let place = |piece: &talk::Piece, said: &str| {
            let line = piece.start;
            match laid.iter().find(|(lines, _)| lines.contains(&line)) {
                Some((_, used)) => self.place(path, text, &extended.said(format!("{here}{}", piece.at_line(said))), *used),
                None => {
                    let said = extended.said(format!("{here}{}", piece.at_line(said)));
                    self.as_written(text, diag(text, 1, said.strip_prefix(&here).unwrap_or(&said)))
                }
            }
        };
        let key = path_key(path);
        for (_, name, time, why) in self.refused.iter().filter(|(file, ..)| *file == key) {
            let tells = |line: &str| line.strip_prefix("const ").and_then(|rest| rest.split_once('=')).is_some_and(|(told, _)| told.trim() == name);
            if let Some((n, _)) = plain.lines().enumerate().filter(|(_, line)| tells(line)).nth(*time) {
                let error = extended.placed(format!("{here}line {}: {why}", n + 1));
                out.push(self.as_written(text, diag(text, 1, error.strip_prefix(&here).unwrap_or(&error))));
            }
        }
        let mut judge = |schema: &Schema, text: String| {
            let known = judged.entry((schema.kind.clone(), text)).or_insert_with_key(|(_, text)| (project.check(schema, text), project.take_warnings()));
            known.clone()
        };
        // the fields of the mod's own that a card gives a value to
        let beyond = |piece: &talk::Piece, schema: &Schema| -> Vec<String> {
            let Some(script) = self.schemas.iter().find(|schema| schema.kind == "script") else { return Vec::new() };
            let wrong = uw_decomp::project::beyond(piece, schema).into_iter().filter_map(|(line, code)| {
                let error = project.check(script, &code).err()?;
                let error = error.split_once(": ").filter(|(at, _)| at.starts_with("line ")).map_or(error.as_str(), |(_, rest)| rest);
                Some(format!("line {line}: {error}"))
            });
            wrong.collect()
        };
        let heads: Vec<talk::Step> = pieces.iter().flatten().filter_map(talk::Step::of).collect();
        // a variable another file tells is no variable of the block, though it is refused there
        let told: BTreeSet<String> = self.front.told().into_iter().filter(|one| one.of.is_none()).map(|one| one.name).collect();
        let elsewhere = |said: &str| said.contains("nothing asks for it") && said.split('`').nth(1).is_some_and(|name| told.contains(&snake(name)));
        let (wrong, gone) = uw_decomp::project::removed::told(self.atlas, self.schemas, &extended);
        out.extend(said(&wrong));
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
            out.extend(uw_decomp::project::removed::used(&gone, record).into_iter().map(|(line, uses)| place(&piece, &format!("line {}: {uses}", line + 1))));
            match self.schemas.iter().find(|schema| schema.kind == kind) {
                Some(schema) => {
                    let (checked, warned) = judge(schema, uw_decomp::project::bare(&piece, schema));
                    beyond(&piece, schema).iter().for_each(|error| out.push(place(&piece, error)));
                    match checked {
                        Err(error) => out.push(place(&piece, &error)),
                        Ok(()) => out.extend(warned.iter().filter(|said| !elsewhere(said)).map(|warning| Diag { severity: 2, ..place(&piece, warning) })),
                    }
                }
                None => {
                    let start = extended.said(format!("{here}line {start}: ")).strip_prefix(&here).and_then(|said| said.strip_prefix("line ")?.split(':').next()?.parse().ok()).unwrap_or(start);
                    out.push(diag(text, start, &format!("line 1: {}", self.no_kind(kind))));
                }
            }
        }
        out.extend(twice.iter().map(|said| self.as_written(text, diag(text, 1, said))));
        for (line, said) in self.lost_talks(&heads) {
            let said = extended.said(format!("{here}line {line}: {said}"));
            out.push(self.as_written(text, diag(text, 1, said.strip_prefix(&here).unwrap_or(&said))));
        }
        for (plain, file) in &others {
            for piece in talk::pieces(plain, &talks).into_iter().flatten() {
                let lines = piece.start..piece.start + piece.text.lines().count();
                let kind = piece.text.split_whitespace().next().unwrap_or("");
                let Some(schema) = self.schemas.iter().find(|schema| schema.kind == kind).filter(|_| extended.stands_in(file, lines, path)) else { continue };
                let (checked, warned) = judge(schema, uw_decomp::project::bare(&piece, schema));
                let warned = warned.into_iter().map(|warning| (2, warning));
                let beyond = beyond(&piece, schema).into_iter().map(|error| (1, error));
                let uses = uw_decomp::project::removed::used(&gone, &piece.text).into_iter().map(|(line, uses)| (1, format!("line {}: {uses}", line + 1)));
                for (severity, said) in checked.err().map(|error| (1, error)).into_iter().chain(beyond).chain(uses).chain(warned) {
                    let said = extended.said(format!("{}: {}", file.display(), piece.at_line(&said)));
                    out.extend(said.strip_prefix(&here).map(|said| Diag { severity, ..diag(text, 1, said) }));
                }
            }
        }
        (out, false)
    }

    /// Can a thing in a file begin with this word?
    fn begins(&self, word: &str) -> bool {
        const PASCAL: [&str; 10] = ["procedure", "function", "const", "var", "record", "field", "type", "card", "game", "message"];
        const ALWAYS: [&str; 6] = ["extend", "override", "remove", "talk", "every", "on"];
        ALWAYS.contains(&word) || self.things.is_some() && PASCAL.contains(&word) || self.schemas.iter().any(|schema| schema.kind == kind_meant(word)) || self.cards_know(word)
    }

    /// What there is in place of a kind nobody knows.
    fn no_kind(&self, word: &str) -> String {
        let of_the_game = self.schemas.iter().map(|schema| schema.kind.as_str()).filter(|kind| !matches!(*kind, "dialog" | "trigger" | "simple_trigger" | "script")).map(kind_said);
        let mut known: Vec<&str> = if self.things.is_some() { vec!["procedure", "function", "const", "var", "record", "type", "message", "extend"] } else { vec!["fn"] };
        known.extend(["talk", "every", "on", "override", "remove"].into_iter().chain(of_the_game));
        let near = known.iter().copied().find(|kind| word.len() > 2 && kind.starts_with(word)).or_else(|| uw_atlas::near::near(word, known.iter().copied()).first().copied());
        // as a file says them: `partyTemplate`
        let shown = |word: &str| if self.things.is_some() { camel(word, false) } else { word.to_owned() };
        let word = shown(word);
        match near.map(shown) {
            Some(near) => format!("`{word}` is no kind of record; did you mean `{near}`?"),
            None => format!("`{word}` is no kind of record; a file holds: {}", known.into_iter().map(shown).collect::<Vec<_>>().join(", ")),
        }
    }

    /// The things of this file that stand in another one, too, as a build says it.
    fn told_twice(&self, path: &Path, plain: &str, extended: &extend::Extended) -> Vec<String> {
        let mut out = Vec::new();
        let here = format!("{}: ", path.display());
        for line in plain.lines().filter(|line| line.starts_with(|c: char| c.is_ascii_lowercase()) && line.ends_with('{')) {
            let mut words = line.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).filter(|word| !word.is_empty());
            let (Some(kind), Some(name)) = (words.next(), words.next()) else { continue };
            if matches!(kind, "extend" | "talk" | "on" | "every") {
                continue;
            }
            for (file, text) in self.written(if kind == "fn" { "script" } else { kind_meant(kind) }, &pascal::names::as_said(name)).into_iter().filter(|(file, _)| *file != path) {
                let Some(other) = self.things.as_ref().and_then(|things| Some(pascal::read(&self.front.lay(file, text).ok()?.text, things).ok()?)) else { continue };
                let mut both = [(path.to_path_buf(), Ok(plain.to_owned())), (file.to_path_buf(), Ok(other))];
                both.sort_by(|(a, _), (b, _)| a.cmp(b));
                let said = format!(" called `{name}`, ");
                let wrong = extend::twice(&both).into_iter().filter(|error| error.starts_with(&here) && error.contains(&said));
                out.extend(wrong.filter_map(|error| extended.said(error).strip_prefix(&here).map(|said| said.replace(&format!("{}{}", self.folder.display(), std::path::MAIN_SEPARATOR), ""))));
            }
        }
        out
    }

    /// The lines of talk in this file that go on where nobody answers, and those nothing leads to.
    fn lost_talks(&self, steps: &[talk::Step]) -> Vec<(usize, String)> {
        if steps.is_empty() {
            return Vec::new();
        }
        let (mut answered, mut led_to): (BTreeSet<String>, BTreeSet<String>) = (BTreeSet::new(), BTreeSet::new());
        for file in self.index.own_files() {
            answered.extend(file.decls.iter().filter(|decl| decl.kind == "talk").map(|decl| decl.name.clone()));
            // a word behind `goto`, wherever it stands
            for (at, word) in file.text.match_indices(|c: char| c.is_ascii_whitespace()).filter_map(|(at, _)| Some((at, file.text.get(at + 1..at + 5)?))) {
                if word.eq_ignore_ascii_case("goto") {
                    let to = file.text[at + 5..].trim_start().split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).next().unwrap_or_default();
                    led_to.insert(snake(to));
                }
            }
        }
        answered.extend(steps.iter().map(|step| step.from.clone()));
        led_to.extend(steps.iter().map(|step| step.to.clone()));
        talk::lost(steps, &answered, &led_to, &self.answered)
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
            let is_head = native.words().is_head(head);
            let kind = if is_head { Some(head) } else { native::kind_of_name(head) };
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
            out.extend(native.own_lists().map(|field| (field.name.clone(), VARIABLE, field.said())));
            out.extend(native.words().all_heads().map(|head| (head.to_owned(), VARIABLE, String::new())));
            out.extend(self.atlas.globals.iter().map(|name| (self.atlas.said_global(name).to_owned(), VARIABLE, "kept in the save".to_owned())));
            out.extend(self.atlas.constants.iter().map(|constant| (self.atlas.said(&constant.name).to_owned(), 21, constant.value.to_string())));
            // what this file calls its own values
            for line in text.lines() {
                if let Some((name, _)) = line.split_once('=') {
                    let name = name.trim().trim_end_matches(':').trim_start_matches("let ").trim_end_matches(['+', '-', '*', '/', '%', ' ']);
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

/// Where a record begins.
struct Head {
    line: usize,
    kind: String,
    name: String,
    /// the name as it is written
    column: usize,
    length: usize,
}

fn headers(text: &str, schemas: &[Schema]) -> Vec<Head> {
    let mut out = Vec::new();
    for (line, body) in text.lines().enumerate() {
        let Some((word, rest)) = body.split_once(' ') else { continue };
        let kind = kind_meant(word);
        if kind != "talk" && !schemas.iter().any(|schema| schema.kind == kind) {
            continue;
        }
        let length = rest.find(|c: char| !c.is_alphanumeric() && c != '_' && c != '&').unwrap_or(rest.len());
        if length > 0 {
            let name = rest[..length].to_owned();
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

    /// A file of it was saved. True when that leaves the whole project to be read again.
    pub fn saved(&mut self, folder: &Path, path: &Path) -> bool {
        match self.open.get(&path_key(folder)) {
            Some(Ok(opened)) => opened.is_stale(path),
            // what stopped it may be gone now
            _ => {
                self.open.remove(&path_key(folder));
                false
            }
        }
    }

    /// Reads the project again on a thread of its own, and hands it over there.
    pub fn read_again(&mut self, folder: &Path, done: impl FnOnce(Again) + Send + 'static) {
        self.turn += 1;
        let (folder, turn) = (folder.to_path_buf(), self.turn);
        let known = self.open.get(&path_key(&folder)).and_then(|opened| opened.as_ref().ok()).map(|opened| (opened.atlas, opened.schemas));
        std::thread::spawn(move || {
            let opened = match known {
                Some((atlas, schemas)) => Ok(Opened::read(&folder, atlas, schemas)),
                None => Opened::new(&folder),
            };
            done(Again { folder, turn, opened });
        });
    }

    /// The project as it was read again; its folder, unless a later reading is on its way.
    pub fn put(&mut self, again: Again) -> Option<PathBuf> {
        (again.turn == self.turn).then(|| {
            let old = self.open.insert(path_key(&again.folder), again.opened);
            // thousands of texts to let go of; the next answer does not wait for that
            std::thread::spawn(move || drop(old));
            again.folder
        })
    }

    /// A file of an opened project has this text now, in the editor or on the disk. True when it names something else
    /// than before, which the other files may have to do with.
    pub fn typed(&mut self, folder: &Path, path: &Path, text: &str) -> bool {
        self.open.get_mut(&path_key(folder)).and_then(|opened| opened.as_mut().ok()).is_some_and(|opened| opened.typed(path, text))
    }

    /// What is wrong in this text; `None` when `busy` said that something else is waiting.
    pub fn errors(&mut self, folder: &Path, path: &Path, text: &str, busy: &mut dyn FnMut() -> bool) -> Option<Vec<Diag>> {
        match self.project(folder) {
            Ok(opened) => {
                opened.typed(path, text);
                opened.errors(path, text, WHILE_TYPING, busy)
            }
            Err(error) => Some(vec![diag(text, 1, &format!("line 1: {error}"))]),
        }
    }

    /// `textDocument/rename` and `textDocument/prepareRename`: the answer, or why there is none.
    pub fn rename(&mut self, folder: &Path, text: &str, params: &Value) -> Result<Value, String> {
        let opened = self.project(folder)?;
        let code = Code::read(text);
        let world = opened.world().ok_or("the project has a mistake that keeps it from being read; put that right first")?;
        let at = |name: &str| params.pointer(&format!("/position/{name}")).and_then(Value::as_u64).unwrap_or(0) as usize;
        let offset = code.offset(at("line"), at("character"));
        let Some(new) = params.get("newName").and_then(Value::as_str) else { return world.may_rename(&code, offset, folder) };
        let path = super::uri_to_path(params.pointer("/textDocument/uri").and_then(Value::as_str).unwrap_or_default());
        let (target, _) = world.target(&code, offset).ok_or("this has no name of its own")?;
        world.rename(&target, new, &path, folder)
    }

    /// The names that have these letters, in the projects under these folders that were opened.
    pub fn symbols(&mut self, folders: &[PathBuf], query: &str) -> Vec<Value> {
        let mut out = Vec::new();
        for folder in folders {
            if let Ok(opened) = self.project(folder)
                && let Some(world) = opened.world()
            {
                out.extend(nav::search(&world, query));
            }
        }
        out
    }

    /// The answer to a request about a place in `text`; `None` when this server has none to give.
    pub fn answer(&mut self, method: &str, folder: &Path, text: &str, params: &Value) -> Option<Value> {
        let snippets = self.snippets;
        let opened = self.project(folder).ok()?;
        let at = |name: &str| params.pointer(&format!("/position/{name}")).and_then(Value::as_u64).unwrap_or(0) as usize;
        let (line, character) = (at("line"), at("character"));
        match method {
            "textDocument/completion" if opened.things.is_some() => {
                let code = Code::read(text);
                let world = opened.world()?;
                let offset = code.offset(line, character);
                let (start, offers) = complete::at(&world, &code, offset);
                let from = code.place(start);
                let to = code.place(offset);
                let range = json!({ "start": { "line": from.0, "character": from.1 }, "end": { "line": to.0, "character": to.1 } });
                let called = code.text[offset..].starts_with('(');
                let items: Vec<Value> = offers
                    .into_iter()
                    .enumerate()
                    .map(|(n, offer)| {
                        let snippet = offer.snippet.filter(|snippet| snippets && !(called && snippet.ends_with("($0)")));
                        let mut item = json!({ "label": offer.label, "kind": offer.kind, "detail": offer.detail, "sortText": format!("{n:04}"), "filterText": offer.label,
                            "labelDetails": { "detail": offer.signature },
                            // an editor sets the indent of the lines itself
                            "insertTextFormat": if snippet.is_some() { 2 } else { 1 },
                            "textEdit": { "range": range, "newText": snippet.unwrap_or(offer.label) } });
                        if !offer.note.is_empty() {
                            item["documentation"] = json!({ "kind": "markdown", "value": offer.note });
                        }
                        item
                    })
                    .collect();
                Some(json!({ "isIncomplete": true, "items": items }))
            }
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
            "textDocument/definition" if opened.things.is_some() => {
                let code = Code::read(text);
                let world = opened.world()?;
                let (target, _) = world.target(&code, code.offset(line, character))?;
                if let nav::Target::Local(from, name) = &target {
                    let var = code.local(*from, name)?;
                    return Some(json!([{ "uri": params.pointer("/textDocument/uri")?, "range": nav::range(&code, code.tokens[var.token]) }]));
                }
                let found = world.defined(&target).into_iter().take(50).map(|(file, decl)| {
                    json!({ "uri": path_to_uri(&file.path), "range": { "start": { "line": decl.line, "character": decl.column }, "end": { "line": decl.line, "character": decl.column + decl.written.encode_utf16().count() } } })
                });
                Some(Value::from(found.collect::<Vec<_>>()))
            }
            "textDocument/references" => {
                let code = Code::read(text);
                let world = opened.world()?;
                let (target, _) = world.target(&code, code.offset(line, character))?;
                let whole = params.pointer("/context/includeDeclaration").and_then(Value::as_bool).unwrap_or(true);
                let given = world.defined(&target);
                let (found, _) = world.used(&target, &super::uri_to_path(params.pointer("/textDocument/uri")?.as_str()?));
                let mut out = Vec::new();
                for (file, tokens) in found {
                    let code = Code::read(&file.text);
                    let own = |token: &super::code::Token| given.iter().any(|(there, decl)| there.path == file.path && code.offset(decl.line, decl.column) == token.start);
                    out.extend(tokens.iter().filter(|token| whole || !own(token)).map(|token| json!({ "uri": path_to_uri(&file.path), "range": nav::range(&code, *token) })));
                }
                Some(Value::from(out))
            }
            "textDocument/hover" if opened.things.is_some() => {
                let code = Code::read(text);
                opened.world()?.hover(&code, code.offset(line, character), folder)
            }
            "textDocument/signatureHelp" => {
                let code = Code::read(text);
                opened.world()?.signature(&code, code.offset(line, character))
            }
            "textDocument/documentSymbol" if opened.things.is_some() => Some(Value::from(nav::symbols(&Code::read(text)))),
            "textDocument/codeAction" => {
                let path = super::uri_to_path(params.pointer("/textDocument/uri")?.as_str()?);
                let line = |name: &str| params.pointer(&format!("/range/{name}/line")).and_then(Value::as_u64).unwrap_or(0) as usize;
                let uri = params.pointer("/textDocument/uri")?.as_str()?;
                Some(Value::from(opened.fixes(&path, text, uri, line("start")..=line("end"))))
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
                let name = word.rsplit('.').next().unwrap_or(&word);
                let params = if place.kind == "script" { format!("({})", project.native().script_params(name).unwrap_or(&[]).join(", ")) } else { String::new() };
                let file = place.file.strip_prefix(folder).unwrap_or(&place.file).display().to_string().replace('\\', "/");
                Some(json!({
                    "contents": { "kind": "markdown", "value": format!("```uw\n{} {}{params}\n```\n{file}:{}", kind_said(&place.kind), name, place.line + 1) },
                    "range": { "start": { "line": line, "character": start }, "end": { "line": line, "character": end } },
                }))
            }
            "textDocument/documentSymbol" => {
                let lines: Vec<&str> = text.lines().collect();
                let found = headers(text, opened.schemas);
                let symbols: Vec<Value> = found
                    .iter()
                    .enumerate()
                    .map(|(n, head)| {
                        let (line, kind) = (&head.line, &head.kind);
                        let next = found.get(n + 1).map_or(lines.len(), |next| next.line);
                        let last = (*line + 1..next).rev().find(|at| !lines[*at].trim().is_empty()).unwrap_or(*line);
                        let shown = lines[*line].trim_end_matches(['{', ';', ' ']);
                        json!({ "name": shown.split_once(' ').map_or(shown, |(_, rest)| rest), "detail": kind_said(kind),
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
