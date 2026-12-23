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
use uw_decomp::project::{extend, extras::Extras, kind_said, moments, source, talk};
use uw_decomp::records::Schema;
use uw_core::native::Added;

use super::code::Code;
use super::complete::{self, World};
use super::index::{kind_meant, Decl, Index};
use super::{mend, nav};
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
    project: Result<Project<'static>, Vec<String>>,
    /// what is wrong in the files as they were read
    wrong: Vec<String>,
    /// where each record of a project older than Pascal stands
    places: HashMap<String, Vec<Place>>,
    /// what a name alone means, when the project is written in Pascal
    things: Option<Things>,
    /// the kinds of card the project has of its own
    cards: Cards,
    /// the kinds of the mod's own
    types: pascal::types::Types,
    /// what every file says, an open one as it stands in the editor
    index: Index,
    /// the files that say something else by now than when the project was read, and what they named then
    changed: HashMap<String, Vec<Decl>>,
    /// what the project named when it was read; the files that say something else are laid over it
    read: Option<(Things, Added)>,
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
            let index = scope.spawn(|| pascal.then(|| Index::open(&files, atlas, &std::fs::read_to_string(folder.join(".uw/native.things")).unwrap_or_default())));
            let sources = source::Sources::open(folder, &files);
            let (project, wrong) = match Project::of(folder, atlas, schemas, &files, &sources) {
                Ok((project, wrong)) => (Ok(project), wrong),
                Err(error) => (Err(vec![error]), Vec::new()),
            };
            ((project, wrong, sources), index.join().unwrap_or_default().unwrap_or_default())
        });
        let mut wrong: Vec<String> = wrong.into_iter().map(|error| sources.extended.said(error)).collect();
        wrong.extend(sources.twice.iter().cloned());
        let mut out = Opened { folder: folder.to_path_buf(), atlas, schemas, project, wrong, places: HashMap::new(), things: pascal.then(|| sources.things.clone()), cards: sources.cards.clone(), types: sources.types.clone(), index, changed: HashMap::new(), read: None };
        out.read = out.things.clone().zip(out.project.as_ref().ok().map(|project| project.native().added()));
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
        if !self.changed.contains_key(&key) {
            self.changed.insert(key.clone(), known.map(|file| file.decls.clone()).unwrap_or_default());
        }
        // one that is wrong is told of by the check
        let _ = self.types.learn(path, text, &source::taken);
        self.cards.learn_lists(path, &self.types.plain(text));
        if !self.index.typed(path, text) {
            return false;
        }
        let (Some((things, added)), Ok(project)) = (self.read.clone(), &mut self.project) else { return true };
        let native = project.native_mut();
        native.set_added(added);
        self.things = Some(things);
        let (Some(things), mut spare) = (&mut self.things, 1_000_000) else { return true };
        for file in self.changed.keys().filter_map(|key| self.index.files.get(key)) {
            things.add_pascal(&file.text, &|kind| kind_meant(kind).to_owned());
            for one in pascal::fields::learn(&file.path, &self.types.plain(&file.text)).map(|(_, told)| told).unwrap_or_default() {
                // its place in a saved game is given when the mod is built; here any free one does
                if let Ok(field) = native.field_told(&one)
                    && !native.own_fields(None).chain(native.own_lists()).any(|known| known.name == field.name && known.of == field.of)
                {
                    spare += 10_001;
                    native.add_field(uw_core::native::read::Field { slot: spare, ..field });
                }
            }
            // a text the save keeps is the name of a troop of its own
            for decl in file.decls.iter().filter(|decl| decl.kind == "var" && !decl.list && matches!(decl.is.as_str(), "text" | "string")) {
                let holder = uw_core::native::read::text_holder(&decl.name);
                things.add("troop", &holder);
                native.add_record(&format!("trp_{holder}"));
            }
            for decl in &file.decls {
                if decl.is_procedure() {
                    let script = things.text_script(&decl.name).unwrap_or(&decl.name).to_owned();
                    native.set_script(&script, decl.params.iter().map(|(name, _)| snake(name)).collect());
                    let told = decl.params.iter().filter(|(_, is)| !is.is_empty()).map(|(name, is)| (snake(name), is.clone()));
                    let answer = decl.answer.iter().filter(|is| !matches!(is.as_str(), "integer" | "number" | "boolean" | "text" | "string")).map(|is| ("result".to_owned(), is.clone()));
                    native.set_script_kinds(&script, &told.chain(answer).collect::<Vec<_>>());
                } else if decl.kind == "const" && !decl.is.is_empty() {
                    // a name of `type Sky = (Clear, Storm);`
                    let _ = native.add_constant(&decl.name, &decl.is);
                } else if decl.kind == "const" {
                    let value = file.text.lines().nth(decl.line).and_then(|line| line.split("//").next()?.split_once('=')).map(|(_, value)| value.trim().trim_end_matches(';'));
                    // one that is wrong is told of where it stands
                    let _ = value.map(|value| native.add_constant(&decl.name, value));
                } else if let Some(schema) = self.schemas.iter().find(|schema| !decl.game && schema.kind == kind_meant(&decl.kind))
                    && let Some(tag) = self.atlas.tables.get(&schema.table).and_then(|table| table.ref_tag.as_deref())
                {
                    native.add_record(&format!("{tag}_{}", decl.name));
                }
            }
            // a quest, a screen or a card of the project's own kind is more than its name
            for text in Opened::stands_for(&self.cards, &self.types, file, things) {
                things.add_pascal(&text, &|kind| kind_meant(kind).to_owned());
                let code = Code::read(&text);
                for item in code.items.iter().filter(|item| !item.extend) {
                    let Some(name) = item.name.map(|name| code.word(name)) else { continue };
                    if item.is_procedure() {
                        let script = things.text_script(&name).unwrap_or(&name).to_owned();
                        native.set_script(&script, item.params().map(|var| var.name.clone()).collect());
                    } else if let Some(tag) = self.schemas.iter().find(|schema| schema.kind == kind_meant(&item.kind)).and_then(|schema| self.atlas.tables.get(&schema.table)?.ref_tag.as_deref()) {
                        native.add_record(&format!("{tag}_{name}"));
                    }
                }
            }
        }
        true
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
    fn errors(&self, path: &Path, text: &str, busy: &mut dyn FnMut() -> bool) -> Option<Vec<Diag>> {
        if self.things.is_none() {
            return Some(self.check(path, text).0);
        }
        let begun = std::time::Instant::now();
        let own = Code::read(text);
        let (mut rest, mut out) = (text.to_owned(), Vec::<Diag>::new());
        // what the lines left out would have given a value
        let mut gone: Vec<String> = Vec::new();
        let mut seen: HashSet<(usize, String)> = HashSet::new();
        for n in 0..40 {
            if n > 0 && busy() {
                return None;
            }
            let (mut found, stopped) = self.check(path, &rest);
            // what is only warned of holds for the text as it is, not for one with lines left out
            let warned: Vec<Diag> = found.extract_if(.., |diag| diag.severity > 1).collect();
            out.extend(warned.into_iter().filter(|_| n == 0));
            let code = Code::read(&rest);
            let mut more = false;
            for mut diag in found {
                if let Some((line, message)) = mend::unclosed(&code, diag.line.saturating_sub(1), &diag.message) {
                    diag = self::diag(text, 1, &format!("line {}: {message}", line + 1));
                }
                let line = diag.line.saturating_sub(1);
                let again = !seen.insert((diag.line, if stopped { String::new() } else { diag.message.clone() }));
                let follows = gone.iter().any(|name| diag.message.split('`').skip(1).step_by(2).any(|said| snake(said.trim_matches(['{', '}'])) == *name));
                // every line stays where it is, so what was found next to it still holds
                let fix = if stopped && !again { mend::fixes(&code, line, &diag.message).into_iter().find(|fix| fix.sure) } else { None };
                let new = match (fix, mend::statement(&code, line).filter(|_| !again)) {
                    (Some(fix), _) => mend::with(&rest, &mend::in_place(&rest, fix.edit)),
                    (None, Some((from, to, names))) => {
                        gone.extend(names);
                        mend::without(&rest, from, to)
                    }
                    (None, None) => match mend::item_around(&code, line).filter(|_| stopped) {
                        Some((from, to)) => mend::without(&rest, from, to),
                        None => rest.clone(),
                    },
                };
                more |= new != rest;
                rest = new;
                if !again && !follows {
                    self.say_more(&own, &mut diag);
                    mend::mark(&own, &mut diag);
                    out.push(diag);
                }
            }
            // a slow file is told of what was found so far
            if !more || begun.elapsed() > std::time::Duration::from_millis(800) {
                break;
            }
        }
        // what only shows with all files side by side stays until this one is changed
        if !self.changed.contains_key(&path_key(path)) {
            let here = format!("{}: ", path.display());
            let whole: Vec<Diag> = self.wrong.iter().filter_map(|error| error.strip_prefix(&here)).map(|error| diag(text, 1, error)).collect();
            out.extend(whole.into_iter().filter(|diag| !out.iter().any(|one: &Diag| one.line == diag.line)).collect::<Vec<_>>());
        }
        out.sort_by_key(|diag| (diag.line, diag.column));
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
        let things = self.things.iter().flat_map(|things| things.names()).filter(|_| !member);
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
        for diag in self.errors(path, text, &mut || false).unwrap_or_default().into_iter().filter(|diag| lines.contains(&(diag.line - 1))) {
            let shown = super::diag_to_json(&diag);
            let mut fixes = mend::fixes(&code, diag.line - 1, &diag.message);
            if let Some(world) = self.world() {
                fixes.extend(mend::make(&code, diag.line - 1, &diag.message, &|from, to| complete::kind_of(&world, &code, from, to)));
            }
            out.extend(fixes.iter().map(|fix| mend::action(uri, &code, fix, &shown)));
        }
        out
    }

    /// What the cards of a file stand for, as far as they can be read. A quest or a mission that is not written to its
    /// end yet is one all the same.
    fn stands_for(cards: &Cards, types: &pascal::types::Types, file: &super::index::File, things: &Things) -> Vec<String> {
        let mut cards = cards.clone();
        cards.forget(&file.path);
        let mut lay = |text: &str| {
            let rest = cards.learn(&file.path, text, &source::taken)?;
            let (rest, made) = cards.lay(&file.path, &rest)?;
            cards.count(&file.path, &made);
            let mut texts: Vec<String> = made.into_iter().map(|one| one.text).collect();
            // `Random(songs)` asks a function that stands nowhere
            let mut asked = pascal::Asked::new();
            for text in std::iter::once(&rest).chain(&texts) {
                cards.ask(text, &mut asked)?;
            }
            texts.extend(cards.answers(&asked, things).into_iter().filter_map(|(_, answer)| Some(answer.ok()?.text)));
            Ok::<_, pascal::Error>(texts)
        };
        lay(&types.plain(&file.text)).unwrap_or_else(|_| {
            let own = file.decls.iter().filter(|decl| !decl.game).filter_map(|decl| match decl.kind.as_str() {
                "quest" => Some(format!("quest {0};\nbegin\n  name := '{0}';\nend;\n", decl.written)),
                "mission" => Some(format!("mission {0};\nbegin\n  scene := none;\nend;\n", decl.written)),
                _ => None,
            });
            own.filter_map(|card| lay(&card).ok()).flatten().collect()
        })
    }

    /// What the compiler finds, and whether it could not read on past that.
    fn check(&self, path: &Path, text: &str) -> (Vec<Diag>, bool) {
        // the plain text keeps every statement on its line
        let mut others = Vec::new();
        let mut extended = extend::Extended::default();
        // the lines a card of the project's own kind stands for, and the line it is written in
        let mut laid: Vec<(std::ops::Range<usize>, usize)> = Vec::new();
        let plain = self.things.clone().map(|mut things| {
            let mut types = self.types.clone();
            types.learn(path, text, &source::taken)?;
            types.clash(path, &things)?;
            let mut cards = self.cards.clone();
            cards.forget(path);
            let (rest, mut made) = pascal::fields::learn(path, &self.types.plain(text)).and_then(|(text, _)| cards.learn(path, &text, &source::taken)).and_then(|rest| cards.lay(path, &rest))?;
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
                    for (file, text) in self.written(&kind, &name) {
                        if !seen.insert(path_key(file)) {
                            continue;
                        }
                        let read = || pascal::read_lines(&pascal::fields::learn(file, &self.types.plain(text)).ok()?.0, &things).ok();
                        let Some((plain, lines)) = read() else { continue };
                        wanted.extend(extend::targets(&plain));
                        extended.reads(file, lines);
                        texts.push((file.to_path_buf(), Ok(plain)));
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
            Some(Err(error)) => return (vec![diag(text, error.line, &format!("line 1: {}", error.message))], true),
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
        let mut out: Vec<Diag> = Vec::new();
        let talks = talk::Talks::open(&self.folder);
        let mut pieces = talk::pieces(&plain, &talks);
        let nameless = pieces.iter_mut().flatten().filter(|piece| moments::is_moment(&piece.text));
        moments::Moments::open(&self.folder).number(&mut nameless.collect::<Vec<_>>());
        let place = |piece: &talk::Piece, said: &str| {
            let line = piece.start;
            match laid.iter().find(|(lines, _)| lines.contains(&line)) {
                Some((_, used)) => diag(text, *used, &format!("line 1: {}", extended.said(format!("{here}{}", piece.at_line(said))))),
                None => {
                    let said = extended.said(format!("{here}{}", piece.at_line(said)));
                    diag(text, 1, said.strip_prefix(&here).unwrap_or(&said))
                }
            }
        };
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
                    let checked = project.check(schema, &uw_decomp::project::bare(&piece, schema));
                    let warned = project.take_warnings();
                    match checked {
                        Err(error) => out.push(place(&piece, &error)),
                        Ok(()) => out.extend(warned.iter().map(|warning| Diag { severity: 2, ..place(&piece, warning) })),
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
                let checked = project.check(schema, &uw_decomp::project::bare(&piece, schema));
                let warned = project.take_warnings().into_iter().map(|warning| (2, warning));
                for (severity, said) in checked.err().map(|error| (1, error)).into_iter().chain(warned) {
                    let said = extended.said(format!("{}: {}", file.display(), piece.at_line(&said)));
                    out.extend(said.strip_prefix(&here).map(|said| Diag { severity, ..diag(text, 1, said) }));
                }
            }
        }
        (out, false)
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
                opened.errors(path, text, busy)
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
                    let item = code.items.iter().find(|item| code.tokens[item.from].start == *from)?;
                    let var = item.vars.iter().find(|var| var.name == *name)?;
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
