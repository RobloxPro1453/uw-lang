//! What the files of a `uw new <mod>` project say, each read once: its procedures, cards, fields and variables. An
//! open file counts as it stands in the editor, saved or not.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use uw_core::native::words::type_meant;
use uw_core::pascal::snake;

use super::code::{Code, Role};
use super::path_key;

/// One name a file gives to something.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Decl {
    /// `procedure`, `function`, `troop`, `town`, `card`, `const`, `var`, `field`
    pub kind: String,
    pub name: String,
    /// as the modder wrote it
    pub written: String,
    pub line: usize,
    pub column: usize,
    /// `(name as written, its kind)`
    pub params: Vec<(String, String)>,
    pub answer: Option<String>,
    /// whose field it is
    pub of: String,
    /// what a field or variable holds
    pub is: String,
    pub list: bool,
    /// the note above it, or behind it
    pub note: String,
    /// something of the game's is called that
    pub game: bool,
}

/// The kind of record the game has for what a file says: `town` is a `party`, `screen` a `presentation`.
pub(super) fn kind_meant(kind: &str) -> &str {
    if matches!(kind, "screen" | "hud") { "presentation" } else { uw_decomp::project::kind_meant(kind) }
}

impl Decl {
    pub fn is_procedure(&self) -> bool {
        matches!(self.kind.as_str(), "procedure" | "function")
    }

    /// All of it but where it stands and what is noted about it.
    pub fn shape(&self) -> Decl {
        Decl { line: 0, column: 0, note: String::new(), ..self.clone() }
    }

    /// `(who: Troop; much: integer): text`
    pub fn signature(&self) -> String {
        let said = |is: &str| super::complete::kind_word(is);
        let params: Vec<String> = self.params.iter().map(|(name, is)| if is.is_empty() { name.clone() } else { format!("{name}: {}", said(is)) }).collect();
        let params = if params.is_empty() { String::new() } else { format!("({})", params.join("; ")) };
        format!("{params}{}", self.answer.as_ref().map_or(String::new(), |answer| format!(": {}", said(answer))))
    }
}

pub(super) struct File {
    pub path: PathBuf,
    pub text: String,
    pub decls: Vec<Decl>,
    /// kind of card, field, and the words of its value
    said: Vec<(String, String, Vec<String>)>,
}

/// What the game's own cards say in one field: how many do, and the words they give it.
#[derive(Default)]
pub(super) struct Said {
    pub times: usize,
    pub words: HashMap<String, usize>,
}

#[derive(Default)]
pub(super) struct Index {
    pub files: HashMap<String, File>,
    /// name -> the files that give it
    names: HashMap<String, HashSet<String>>,
    /// the files with something of the modder's own
    own: HashSet<String>,
    /// kind of card -> its fields
    pub cards: HashMap<String, HashMap<String, Said>>,
    /// what is the game's: its scripts, and its things
    scripts: HashSet<String>,
    things: HashSet<String>,
}

impl File {
    fn read(path: &Path, text: String, game: &dyn Fn(&str, &str) -> bool, fields: bool) -> File {
        let code = Code::read(&text);
        let (mut decls, mut said) = (Vec::new(), Vec::new());
        for item in &code.items {
            let new = |kind: &str, token: usize| {
                let (line, column) = code.place(code.tokens[token].start);
                let name = code.word(token);
                let game = game(kind, &name);
                Decl { kind: kind.to_owned(), written: code.said(token).to_owned(), name, line, column, params: Vec::new(), answer: None, of: String::new(), is: String::new(), list: false, note: String::new(), game }
            };
            if matches!(item.kind.as_str(), "var" | "record") {
                let of = item.name.map(|of| code.word(of)).unwrap_or_default();
                for var in &item.vars {
                    let one = new(if var.role == Role::Field { "field" } else { "var" }, var.token);
                    decls.push(Decl { note: behind(&code, one.line), is: var.is.clone(), list: var.list, of: of.clone(), ..one });
                }
                continue;
            }
            // the names of `type Sky = (Clear, Storm);` are constants, counted from 0
            if item.kind == "type" {
                let names = (item.from..item.to).filter(|n| !code.word(*n).is_empty() && (code.is(n.wrapping_sub(1), "(") || code.is(n.wrapping_sub(1), ",")));
                decls.extend(names.scan(0, |n, token| {
                    let open = code.is(token.wrapping_sub(1), "(");
                    *n = if open { 0 } else { *n + 1 };
                    Some(Decl { is: n.to_string(), ..new("const", token) })
                }));
                continue;
            }
            if let Some(name) = item.name.filter(|_| !item.extend) {
                let one = new(&item.kind, name);
                let note = Some(above(&code, one.line)).filter(|note| !note.is_empty()).unwrap_or_else(|| behind(&code, one.line));
                let params = item.params().map(|var| (code.said(var.token).to_owned(), var.is.clone())).collect();
                decls.push(Decl { params, answer: item.answer.clone(), note, ..one });
            }
            if fields && !item.is_code() && !matches!(item.kind.as_str(), "const" | "card" | "talk") {
                said_in(&code, item, &mut said);
            }
        }
        File { path: path.to_path_buf(), text, decls, said }
    }
}

/// The fields a card gives a value, with the words of it.
fn said_in(code: &Code, item: &super::code::Item, out: &mut Vec<(String, String, Vec<String>)>) {
    let (mut depth, mut n) = (0, item.from);
    while n < item.to {
        let word = code.word(n);
        match word.as_str() {
            "begin" => depth += 1,
            "end" => depth -= 1,
            _ if depth == 1 && !word.is_empty() && code.is(n + 1, ":=") && (code.is(n - 1, ";") || matches!(code.word(n - 1).as_str(), "begin" | "end")) => {
                let mut words = Vec::new();
                n += 2;
                while n < item.to && !(code.is(n, ";") && code.tokens.get(n + 1).is_none_or(|next| next.line > code.tokens[n].line)) {
                    // `(strength: 7; …)`: the part is a word of it, too
                    words.extend(Some(code.word(n)).filter(|word| !word.is_empty()));
                    n += 1;
                }
                out.push((item.kind.clone(), word, words));
            }
            _ => {}
        }
        n += 1;
    }
}

/// The notes right above a line, as one text.
fn above(code: &Code, line: usize) -> String {
    let mut out = Vec::new();
    for line in (0..line).rev() {
        let Some(note) = code.line(line).trim().strip_prefix("//") else { break };
        out.push(note.trim_start_matches('/').trim().to_owned());
    }
    out.reverse();
    out.join(" ")
}

fn behind(code: &Code, line: usize) -> String {
    let note = code.notes.iter().find(|note| note.line == line);
    note.map(|note| code.text[note.start..note.end].trim_start_matches('/').trim().to_owned()).unwrap_or_default()
}

impl Index {
    /// `things`: the game's own, as `uw new` wrote them down (`kind name` on each line).
    pub fn open(files: &[PathBuf], atlas: &uw_atlas::Atlas, things: &str) -> Index {
        let mut scripts: HashSet<String> = atlas.tables.get("scripts").into_iter().flat_map(|table| &table.entries).filter_map(|entry| entry.name.as_ref()).map(|name| snake(name)).collect();
        // `get_prosperity_text_to_s50` is called `GetProsperityText`
        let short: Vec<String> = scripts.iter().filter_map(|script| uw_core::native::text_answer(script)).map(|(name, _)| name.to_owned()).collect();
        scripts.extend(short);
        let things: HashSet<String> = things.lines().filter_map(|line| line.split_once(' ')).filter(|(kind, _)| *kind != "answers").map(|(_, name)| name.to_owned()).collect();
        let game = |kind: &str, name: &str| is_game(&scripts, &things, kind, name);
        let threads = std::thread::available_parallelism().map_or(4, usize::from);
        let read: Vec<File> = std::thread::scope(|scope| {
            let parts: Vec<_> = files
                .chunks(files.len().div_ceil(threads).max(1))
                .map(|part| scope.spawn(|| part.iter().filter_map(|path| Some(File::read(path, std::fs::read_to_string(path).ok()?, &game, true))).collect::<Vec<_>>()))
                .collect();
            parts.into_iter().flat_map(|part| part.join().unwrap_or_default()).collect()
        });
        let mut out = Index { scripts, things, ..Index::default() };
        for file in read {
            for (kind, field, words) in &file.said {
                let said = out.cards.entry(kind.clone()).or_default().entry(field.clone()).or_default();
                said.times += 1;
                for word in words {
                    *said.words.entry(word.clone()).or_default() += 1;
                }
            }
            out.put(file);
        }
        out
    }

    fn put(&mut self, file: File) {
        let key = path_key(&file.path);
        self.forget(&key);
        for decl in &file.decls {
            self.names.entry(decl.name.clone()).or_default().insert(key.clone());
        }
        if file.decls.iter().any(|decl| !decl.game) {
            self.own.insert(key.clone());
        }
        self.files.insert(key, file);
    }

    fn forget(&mut self, key: &str) {
        self.own.remove(key);
        let Some(old) = self.files.remove(key) else { return };
        for decl in &old.decls {
            if let Some(files) = self.names.get_mut(&decl.name) {
                files.remove(key);
            }
        }
    }

    /// The file as it stands in the editor. True when it gives other names than before.
    pub fn typed(&mut self, path: &Path, text: &str) -> bool {
        let known = self.files.get(&path_key(path));
        if known.is_some_and(|file| file.text == text) {
            return false;
        }
        let file = File::read(path, text.to_owned(), &|kind, name| is_game(&self.scripts, &self.things, kind, name), false);
        let shape = |file: &File| file.decls.iter().map(Decl::shape).collect::<Vec<_>>();
        let changed = known.is_none_or(|known| shape(known) != shape(&file));
        self.put(file);
        changed
    }

    /// Everything called `name`, and the file it is in.
    pub fn called<'i>(&'i self, name: &str) -> impl Iterator<Item = (&'i File, &'i Decl)> {
        let files = self.names.get(name).into_iter().flatten();
        let name = name.to_owned();
        files.filter_map(|key| self.files.get(key)).flat_map(move |file| {
            let name = name.clone();
            file.decls.iter().filter(move |decl| decl.name == name).map(move |decl| (file, decl))
        })
    }

    /// Every name there is, with one thing it stands for.
    pub fn names(&self) -> impl Iterator<Item = (&str, &Decl)> {
        self.names.keys().filter_map(|name| Some((name.as_str(), self.called(name).next()?.1)))
    }

    /// What the modder made.
    pub fn own(&self) -> impl Iterator<Item = (&File, &Decl)> {
        self.own.iter().filter_map(|key| self.files.get(key)).flat_map(|file| file.decls.iter().filter(|decl| !decl.game).map(move |decl| (file, decl)))
    }

    pub fn procedure(&self, name: &str) -> Option<(&File, &Decl)> {
        self.called(name).find(|(_, decl)| decl.is_procedure())
    }

    /// The modder's field `name` of such a thing (`town`; a town, a castle and a village share theirs).
    pub fn field(&self, of: &str, name: &str) -> Option<(&File, &Decl)> {
        self.called(name).find(|(_, decl)| decl.kind == "field" && (of.is_empty() || type_meant(&decl.of) == type_meant(of)))
    }
}

fn is_game(scripts: &HashSet<String>, things: &HashSet<String>, kind: &str, name: &str) -> bool {
    match kind {
        "procedure" | "function" => scripts.contains(name),
        "var" | "field" | "card" | "const" => false,
        _ => things.contains(name),
    }
}
