//! From a name in a Pascal file to what it stands for, and back to every place it is used: definition, references,
//! rename, hover, the values of a call. A name whose meaning is not certain is never renamed.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Mutex, OnceLock, PoisonError};

use serde_json::{json, Value};
use uw_core::native::words::{self as native, type_meant, Role as Does};
use uw_core::pascal::names::Game;
use uw_core::pascal::{camel, snake, RESERVED};

use super::code::{Code, Kind, Role, Token};
use super::complete::{kind_word, World};
use super::index::{kind_meant, Decl, File};
use super::{path_key, path_to_uri};

/// What a name stands for.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Target {
    /// a variable or parameter: of the item that begins at this byte
    /// where it is known from, and its name
    Local(usize, String),
    Procedure(String),
    /// a kind of record, and its name
    Card(String, String),
    Var(String),
    Const(String),
    /// the kind of thing it is kept on
    Field(String, String),
    /// a word of the game's behind a dot
    Word(Option<String>, String),
    /// a name of a kind of card of the modder's own
    Kind(String),
    Talk(String),
    /// one of several, and nobody can say which
    Unsure(String),
}

impl Target {
    pub fn name(&self) -> &str {
        match self {
            Target::Local(_, name) | Target::Card(_, name) | Target::Field(_, name) | Target::Word(_, name) => name,
            Target::Procedure(name) | Target::Var(name) | Target::Const(name) | Target::Kind(name) | Target::Talk(name) | Target::Unsure(name) => name,
        }
    }
}

/// Every word of a file with the words that stand before it: in a text those between the same braces.
struct Name {
    before: Vec<Token>,
    token: Token,
    /// where it stands among the file's own words; `None` in a text
    at: Option<usize>,
}

fn names<'c>(code: &'c Code, wanted: impl Fn(&str) -> bool + 'c) -> impl Iterator<Item = Name> + 'c {
    code.tokens.iter().enumerate().flat_map(move |(n, token)| {
        let said = &code.text[token.start..token.end];
        match token.kind {
            Kind::Word if wanted(&snake(said)) => vec![Name { before: Vec::new(), token: *token, at: Some(n) }],
            Kind::Text if said.contains('{') => {
                let mut out = Vec::new();
                for (open, _) in said.match_indices('{') {
                    let len = said[open..].find(['}', '?']).unwrap_or(said.len() - open);
                    let inside = super::code::tokens(&code.text[..token.start + open + len], token.start + open + 1, token.line);
                    // `{sir/madam}` and `{He}` are the game's own
                    for (n, word) in inside.iter().enumerate().filter(|(_, word)| word.kind == Kind::Word) {
                        if wanted(&snake(&code.text[word.start..word.end])) {
                            out.push(Name { before: inside[..n].to_vec(), token: *word, at: None });
                        }
                    }
                }
                out
            }
            _ => Vec::new(),
        }
    })
}

impl World<'_> {
    fn means(&self, code: &Code, name: &Name, path: Option<&Path>) -> Option<Target> {
        let said = &code.text[name.token.start..name.token.end];
        let word = snake(said);
        let before: &[Token] = name.at.map_or(&name.before, |n| &code.tokens[..n]);
        let sign = |back: usize| before.len().checked_sub(back).map_or("", |n| &code.text[before[n].start..before[n].end]);
        let item = code.item_at(name.token.end);
        if sign(1) == "." {
            return self.behind_dot(code, before, name, &word);
        }
        // the game's own files and blocks do not know what the mod calls the same
        let theirs = item.zip(path).is_some_and(|(item, path)| self.index.reads_theirs(path, code, item)) && self.index.is_the_games(said);
        let own = |kind: &str| !theirs && self.index.called(&word).any(|(_, decl)| decl.kind == kind && self.index.is_told_so(&decl.written, said));
        if let (Some(at), Some(item)) = (name.at, item) {
            let decl = item.from + usize::from(item.extend);
            if at == decl {
                let own = self.index.called(&word).any(|(_, decl)| decl.kind == "card");
                return own.then_some(Target::Kind(word));
            }
            if item.kind == "record" && at == decl + 1 {
                return None;
            }
            if let Some(var) = item.vars.iter().find(|var| var.token == at) {
                match var.role {
                    Role::Field => return Some(Target::Field(item.name.map(|of| type_meant(&code.word(of)).to_owned()).unwrap_or_default(), word)),
                    Role::Own => return Some(Target::Var(word)),
                    Role::Loop if var.value.is_some() && own("var") => return Some(Target::Var(word)),
                    _ => return Some(Target::Local(var.scope.0, word)),
                }
            }
            if item.name == Some(at) {
                return match item.kind.as_str() {
                    "procedure" | "function" => Some(Target::Procedure(word)),
                    "const" => Some(Target::Const(word)),
                    "card" => Some(Target::Kind(word)),
                    "talk" => Some(Target::Talk(word)),
                    kind => Some(Target::Card(kind_meant(kind).to_owned(), word)),
                };
            }
            if sign(1).eq_ignore_ascii_case("goto") {
                if item.vars.iter().any(|var| var.role == Role::Point && var.name == word) {
                    return Some(Target::Local(code.tokens[item.from].start, word));
                }
                return Some(Target::Talk(word));
            }
            // the name of a field of a card, and of a part of a value: `level := 5`, `(strength: 7)`
            if !item.is_code() && code.is(at + 1, ":=") && item.vars.iter().all(|var| var.name != word) || code.is(at + 1, ":") && matches!(sign(1), "(" | ";") && !item.is_code() {
                return None;
            }
            // `Spend(amount := 2)`
            if code.is(at + 1, ":=") && matches!(sign(1), "(" | ",") {
                return Some(Target::Unsure(word));
            }
        }
        if let Some(item) = item
            && let Some(var) = item.known(name.token.start).into_iter().find(|var| var.name == word && matches!(var.role, Role::Param | Role::Local | Role::Loop | Role::Inner))
            && !(var.value.is_some() && own("var"))
            && self.index.is_told_so(code.said(var.token), said)
        {
            return Some(Target::Local(var.scope.0, word));
        }
        let called = name.at.is_some_and(|at| code.is(at + 1, "(")) || name.at.is_none() && code.text[name.token.end..].starts_with('(');
        if called && self.index.procedure(&word).is_some() {
            return Some(Target::Procedure(word));
        }
        if own("var") {
            return Some(Target::Var(word));
        }
        if own("const") {
            return Some(Target::Const(word));
        }
        // a thing of the mod's comes before one of the game's
        let mine = |decl: &Decl| !decl.game && !decl.is_procedure() && !matches!(decl.kind.as_str(), "field" | "var" | "const" | "talk" | "card");
        let mine = self.index.called(&word).find(|(_, decl)| mine(decl)).map(|(_, decl)| kind_meant(&decl.kind).to_owned());
        if let Some(kind) = mine.filter(|_| !theirs && said.starts_with(char::is_uppercase)) {
            return Some(Target::Card(kind, word));
        }
        // `Praven` is the thing though a function may be called that, too
        if let Some(kind) = self.things.kind(&word).filter(|_| said.starts_with(|c: char| c.is_uppercase() || c == '&')) {
            return Some(Target::Card(kind_meant(kind).to_owned(), word));
        }
        if self.index.procedure(&word).is_some() {
            return Some(Target::Procedure(word));
        }
        let mut cards = self.index.called(&word).filter(|(_, decl)| !matches!(decl.kind.as_str(), "field" | "var" | "const" | "talk" | "card"));
        let kind = kind_meant(&cards.next()?.1.kind).to_owned();
        drop(cards);
        // `none` and a small first letter mean something else in a card's value
        said.starts_with(char::is_uppercase).then(|| Target::Card(kind, word))
    }

    fn behind_dot(&self, code: &Code, before: &[Token], name: &Name, word: &str) -> Option<Target> {
        let path = Code::path(before, &code.text, before.len() - 1);
        let head = path.as_ref().filter(|path| path.len() == 1).map(|path| &path[0]);
        if let Some(head) = head.filter(|head| !head.big && !head.called)
            && let Some(table) = self.native.words().heads.get(native::head_meant(&head.name))
        {
            let kind = uw_core::lower::singular(table);
            if self.index.called(word).any(|(_, decl)| kind_meant(&decl.kind) == kind) {
                return Some(Target::Card(kind, word.to_owned()));
            }
        }
        if head.is_some_and(|head| head.name == "script") {
            return Some(Target::Procedure(word.to_owned()));
        }
        let kind = path.and_then(|path| self.kind_at(code, name.token.end, &path)).map(|kind| type_meant(&kind).to_owned());
        let fields: Vec<&Decl> = self.index.called(word).map(|(_, decl)| decl).filter(|decl| decl.kind == "field").collect();
        let words = self.native.words();
        let game = |kind: Option<&str>| words.all().any(|one| one.word == word && kind.is_none_or(|kind| one.subject == kind)) || words.slot_words(kind).any(|(slot, _)| slot == word);
        let procedure = self.index.procedure(word);
        match &kind {
            Some(kind) if self.index.field(kind, word).is_some() => return Some(Target::Field(kind.clone(), word.to_owned())),
            Some(kind) if game(Some(kind)) => return Some(Target::Word(Some(kind.clone()), word.to_owned())),
            Some(_) if procedure.is_some() => return Some(Target::Procedure(word.to_owned())),
            Some(_) if fields.is_empty() => return Some(Target::Word(kind, word.to_owned())),
            Some(_) => return Some(Target::Unsure(word.to_owned())),
            None => {}
        }
        // the compiler takes the only one there is
        match (fields.as_slice(), procedure, game(None)) {
            ([], None, _) => Some(Target::Word(None, word.to_owned())),
            ([], Some(_), false) => Some(Target::Procedure(word.to_owned())),
            ([one, rest @ ..], None, false) if rest.iter().all(|other| type_meant(&other.of) == type_meant(&one.of)) => Some(Target::Field(type_meant(&one.of).to_owned(), word.to_owned())),
            _ => Some(Target::Unsure(word.to_owned())),
        }
    }

    /// What stands at a byte of the file: its meaning and its two ends.
    pub fn target(&self, code: &Code, offset: usize) -> Option<(Target, Token)> {
        let name = names(code, |_| true).find(|name| name.token.start <= offset && offset <= name.token.end)?;
        Some((self.means(code, &name, self.index.path_of(&code.text))?, name.token))
    }

    /// Where it is given its name.
    pub fn defined<'w>(&'w self, target: &Target) -> Vec<(&'w File, &'w Decl)> {
        let is = |decl: &Decl| match target {
            Target::Procedure(_) => decl.is_procedure(),
            Target::Card(kind, _) => kind_meant(&decl.kind) == kind,
            Target::Var(_) => decl.kind == "var",
            Target::Const(_) => decl.kind == "const",
            Target::Field(of, _) => decl.kind == "field" && type_meant(&decl.of) == of,
            Target::Kind(_) => decl.kind == "card",
            Target::Talk(_) => decl.kind == "talk",
            _ => false,
        };
        let mut found: Vec<_> = self.index.called(target.name()).filter(|(_, decl)| is(decl)).collect();
        // the mod's own first
        found.sort_by_key(|(_, decl)| decl.game);
        found
    }

    /// Every place that means it: the file, and the word's two ends. And the places nobody can be sure of.
    pub fn used(&self, target: &Target, here: &Path) -> (Vec<(&File, Vec<Token>)>, usize) {
        let wanted = target.name();
        let local = matches!(target, Target::Local(..));
        let files: Vec<&File> = self.index.files.iter().filter(|(key, _)| !local || **key == path_key(here)).map(|(_, file)| file).collect();
        // a name has one form without its capitals and `_`
        let flat = wanted.replace('_', "");
        let threads = std::thread::available_parallelism().map_or(4, usize::from);
        let mut found: Vec<(&File, Vec<Token>, usize)> = std::thread::scope(|scope| {
            let parts: Vec<_> = files
                .chunks(files.len().div_ceil(threads).max(1))
                .map(|part| {
                    let flat = &flat;
                    scope.spawn(move || {
                        let mut out = Vec::new();
                        for file in part {
                            if !holds(&file.text, flat) {
                                continue;
                            }
                            let code = Code::read(&file.text);
                            let (mut tokens, mut unsure) = (Vec::new(), 0);
                            for name in names(&code, |word| word == wanted) {
                                match self.means(&code, &name, Some(&file.path)) {
                                    Some(means) if means == *target => tokens.push(name.token),
                                    Some(Target::Unsure(_)) => unsure += 1,
                                    _ => {}
                                }
                            }
                            if !tokens.is_empty() || unsure > 0 {
                                out.push((*file, tokens, unsure));
                            }
                        }
                        out
                    })
                })
                .collect();
            parts.into_iter().flat_map(|part| part.join().unwrap_or_default()).collect()
        });
        found.sort_by(|a, b| a.0.path.cmp(&b.0.path));
        let unsure = found.iter().map(|(.., unsure)| unsure).sum();
        (found.into_iter().filter(|(_, tokens, _)| !tokens.is_empty()).map(|(file, tokens, _)| (file, tokens)).collect(), unsure)
    }

    /// Why this cannot be renamed; `None` when it can.
    fn keeps_its_name(&self, target: &Target, folder: &Path) -> Option<String> {
        let shown = camel(target.name(), matches!(target, Target::Card(..) | Target::Procedure(_) | Target::Kind(_)));
        match target {
            Target::Unsure(_) => return Some(format!("nobody can be sure whose `{shown}` this is; say what stands before the dot: `var x: Town;`")),
            Target::Word(..) => return Some(format!("`{shown}` is a word of the game")),
            Target::Local(..) => return None,
            _ => {}
        }
        let found = self.defined(target);
        if found.is_empty() || found.iter().any(|(_, decl)| decl.game) || matches!(target, Target::Card(kind, name) if self.index.theirs.as_ref().is_some_and(|theirs| theirs.has(kind, name))) {
            return Some(format!("`{shown}` belongs to the game; its own code and files use this name"));
        }
        if matches!(target, Target::Field(..) | Target::Var(_)) {
            let lock = std::fs::read_to_string(folder.join(uw_decomp::fields::LOCK)).unwrap_or_default();
            if lock.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).any(|word| word == target.name()) {
                return Some(format!("a saved game keeps `{shown}` under this name (fields.lock): with another one its value would be lost"));
            }
        }
        None
    }

    /// The changes that give it another name, or why there are none.
    pub fn rename(&self, target: &Target, new: &str, here: &Path, folder: &Path) -> Result<Value, String> {
        if let Some(why) = self.keeps_its_name(target, folder) {
            return Err(why);
        }
        let word = snake(new);
        if new.is_empty() || !new.starts_with(|c: char| c.is_ascii_alphabetic()) || !new.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return Err(format!("`{new}` is no name: letters and numbers in one word, a letter first"));
        }
        let taken = RESERVED.contains(&word.as_str()) || uw_core::native::syntax::KEYWORDS.contains(&word.as_str()) || matches!(word.as_str(), "result" | "case" | "repeat" | "until" | "exit" | "array" | "record" | "extend" | "talk" | "say" | "reply" | "close" | "goto");
        if taken || !matches!(target, Target::Field(..)) && uw_core::pascal::names::is_language(&word) {
            return Err(format!("`{new}` is a word of the language"));
        }
        if new.to_ascii_lowercase().contains(uw_core::pascal::names::OWN) {
            return Err(format!("`{new}` has the compiler's mark for a name the game has too in it, two underscores and then `own`"));
        }
        if word != target.name() {
            let member = matches!(target, Target::Field(..));
            let known = self.index.called(&word).any(|(_, decl)| member == (decl.kind == "field"))
                // what the mod has a name for may be called like something of the game's; a procedure of the game's is called by all
                || matches!(target, Target::Procedure(_)) && (self.things.kind(&word).is_some() || self.native.words().is_head(&word))
                || matches!(target, Target::Card(kind, _) if self.index.theirs.as_ref().is_some_and(|theirs| theirs.has(kind, &word)))
                || matches!(target, Target::Field(..) | Target::Procedure(_)) && self.native.words().all().any(|one| one.word == word);
            if known {
                return Err(format!("`{new}` means something else already"));
            }
        }
        let (found, unsure) = self.used(target, here);
        if unsure > 0 {
            return Err(format!("{unsure} place{} may or may not mean this `{}`; nothing was changed", if unsure == 1 { "" } else { "s" }, camel(target.name(), false)));
        }
        if word != target.name() && matches!(target, Target::Local(..) | Target::Var(_) | Target::Const(_)) && self.index.is_the_games(new) {
            self.leaves_the_games(target, new, &word, here, folder)?;
        }
        let mut changes = serde_json::Map::new();
        for (file, tokens) in found {
            let code = Code::read(&file.text);
            let mut edits = Vec::new();
            for token in tokens {
                // a name of its own there would hide the new one, or be hidden
                let item = code.item_at(token.end);
                if word != target.name() && item.is_some_and(|item| item.vars.iter().any(|var| var.name == word)) {
                    let (line, _) = code.place(token.start);
                    return Err(format!("`{new}` is something else in {} line {}", file.path.strip_prefix(folder).unwrap_or(&file.path).display().to_string().replace('\\', "/"), line + 1));
                }
                if word != target.name() && self.index.is_the_games(new) && item.is_some_and(|item| self.index.reads_theirs(&file.path, &code, item)) {
                    let (line, _) = code.place(token.start);
                    return Err(format!("`{new}` means the game's in {} line {}, which is the game's own code", file.path.strip_prefix(folder).unwrap_or(&file.path).display().to_string().replace('\\', "/"), line + 1));
                }
                let said = &code.text[token.start..token.end];
                // `Player.reward` stays small where `Reward` is big
                let written = if new.contains('_') { new.to_owned() } else if said.starts_with(char::is_uppercase) { upper(new) } else if matches!(target, Target::Procedure(_) | Target::Card(..)) { lower(new) } else { new.to_owned() };
                edits.push(json!({ "range": range(&code, token), "newText": written }));
            }
            changes.insert(path_to_uri(&file.path), Value::from(edits));
        }
        Ok(json!({ "changes": changes }))
    }

    /// Does no place that means the game's `new` mean the renamed one from then on?
    fn leaves_the_games(&self, target: &Target, new: &str, word: &str, here: &Path, folder: &Path) -> Result<(), String> {
        let big = |name: &str| name.starts_with(char::is_uppercase);
        let flat = word.replace('_', "");
        for (key, file) in self.index.files.iter().filter(|(_, file)| holds(&file.text, &flat)) {
            let code = Code::read(&file.text);
            // where a variable of a block is known
            let reach = match target {
                Target::Local(..) if *key != path_key(here) => continue,
                Target::Local(from, name) => code.local(*from, name).map(|var| var.scope),
                _ => None,
            };
            for name in names(&code, |other| other == word) {
                let before: &[Token] = name.at.map_or(&name.before, |n| &code.tokens[..n]);
                let member = before.last().is_some_and(|last| &code.text[last.start..last.end] == ".");
                let given = name.at.is_some_and(|at| code.is(at + 1, ":=") && !code.begins(at));
                let far = reach.is_some_and(|(from, to)| name.token.start < from || name.token.start > to);
                let theirs = || code.item_at(name.token.end).is_some_and(|item| self.index.reads_theirs(&file.path, &code, item));
                // a variable there has the name already
                let known = code.item_at(name.token.end).is_some_and(|item| item.known(name.token.start).iter().any(|var| var.name == word));
                if member || given || far || known || big(&code.text[name.token.start..name.token.end]) != big(new) || theirs() {
                    continue;
                }
                let (line, _) = code.place(name.token.start);
                return Err(format!("`{new}` is the game's in {} line {}, and would mean this one from then on", file.path.strip_prefix(folder).unwrap_or(&file.path).display().to_string().replace('\\', "/"), line + 1));
            }
        }
        Ok(())
    }

    /// Can it be renamed? Its range and name, or why not.
    pub fn may_rename(&self, code: &Code, offset: usize, folder: &Path) -> Result<Value, String> {
        let (target, token) = self.target(code, offset).ok_or("this has no name of its own")?;
        match self.keeps_its_name(&target, folder) {
            Some(why) => Err(why),
            None => Ok(json!({ "range": range(code, token), "placeholder": &code.text[token.start..token.end] })),
        }
    }

    /// What stands here; a word of the language is told as `uw explain` tells it.
    pub fn hover(&self, code: &Code, offset: usize, folder: &Path) -> Option<Value> {
        let name = names(code, |_| true).find(|name| name.token.start <= offset && offset <= name.token.end)?;
        let before: &[Token] = name.at.map_or(&name.before, |n| &code.tokens[..n]);
        let said = |back: usize| before.len().checked_sub(back).map_or("", |n| &code.text[before[n].start..before[n].end]);
        // `place: Town;`, `array[1..5] of Town;`, `record Town;`: the kind, not the menu or whatever is called that
        let head = code.item_at(name.token.end).is_some_and(|item| matches!(item.kind.as_str(), "var" | "record") || item.is_code());
        let kind = head && (said(1) == ":" || said(1).eq_ignore_ascii_case("record") || said(1).eq_ignore_ascii_case("of") && said(2) == "]");
        let word = || {
            if said(1) == "." {
                return None;
            }
            let text = language(&code.text[name.token.start..name.token.end])?;
            Some(json!({ "contents": { "kind": "markdown", "value": text }, "range": range(code, name.token) }))
        };
        if kind { word().or_else(|| self.named(code, offset, folder)) } else { self.named(code, offset, folder).or_else(word) }
    }

    fn named(&self, code: &Code, offset: usize, folder: &Path) -> Option<Value> {
        let (target, token) = self.target(code, offset)?;
        let shown = |head: String, more: Vec<String>| {
            let text = std::iter::once(format!("```uw\n{head}\n```")).chain(more.into_iter().filter(|line| !line.is_empty())).collect::<Vec<_>>().join("\n\n");
            Some(json!({ "contents": { "kind": "markdown", "value": text }, "range": range(code, token) }))
        };
        let place = |file: &File, decl: &Decl| format!("{}:{}", file.path.strip_prefix(folder).unwrap_or(&file.path).display().to_string().replace('\\', "/"), decl.line + 1);
        match &target {
            Target::Local(from, name) => {
                let var = code.local(*from, name)?;
                let path = Code::path(&code.tokens[..=var.token], &code.text, var.token + 1)?;
                let is = self.kind_at(code, code.tokens[var.token].end, &path).unwrap_or_default();
                let what = match var.role {
                    Role::Param => "given to this procedure",
                    Role::Point => "a place in this talk; `goto` comes back to it",
                    Role::Inner => return shown(format!("{} {}", var.is, code.said(var.token)), vec!["stands inside this procedure and is known only here".into()]),
                    _ => "known only here",
                };
                let list = if var.list { "list of " } else { "" };
                shown(format!("{}{}", code.said(var.token), if is.is_empty() { String::new() } else { format!(": {list}{}", kind_word(&is)) }), vec![what.into()])
            }
            Target::Word(kind, name) => {
                let kind = kind.as_deref();
                if let Some((card, (word, what, _))) = self.behind_own(code, token).and_then(|(card, does)| Some((card, does.iter().find(|(word, ..)| snake(word) == *name)?))) {
                    return shown(format!("{card}.{word}"), vec![(*what).to_owned()]);
                }
                let words: Vec<_> = self.native.words().all().filter(|word| word.word == *name && kind.is_none_or(|kind| word.subject == kind)).collect();
                if let Some(run) = words.iter().find(|word| word.role == Does::Run).or(words.first()) {
                    let given: Vec<String> = run.given().map(|name| camel(name, false)).collect();
                    let given = if given.is_empty() { String::new() } else { format!("({})", given.join("; ")) };
                    let role = |role: Does, what: &str| words.iter().find(|word| word.role == role).map_or(String::new(), |word| format!("{what} (`{}`)", word.op));
                    return shown(format!("{}.{}{given}", kind_word(&run.subject), camel(name, false)), vec![role(Does::Get, "can be read"), role(Does::Set, "can be given a value"), role(Does::Test, "asks: yes or no"), role(Does::Run, "does something")]);
                }
                let (_, space) = self.native.words().slot_words(kind).find(|(slot, _)| slot == name)?;
                shown(format!("{}.{}", kind_word(space), camel(name, false)), vec![format!("the game keeps it on each {}", kind_word(space))])
            }
            Target::Unsure(_) => None,
            _ => {
                let found = self.defined(&target);
                let (file, decl) = found.first()?;
                let is = |decl: &Decl| if decl.is.is_empty() { String::new() } else { format!(": {}{}", if decl.list { "list of " } else { "" }, kind_word(&decl.is)) };
                let head = match &target {
                    Target::Field(..) => format!("{}.{}{}", kind_word(&decl.of), decl.written, is(decl)),
                    Target::Var(_) => format!("var {}{}", decl.written, is(decl)),
                    Target::Const(_) => file.text.lines().nth(decl.line).unwrap_or_default().split("//").next().unwrap_or_default().trim().to_owned(),
                    _ => format!("{} {}{}", camel(&decl.kind, false).trim_start_matches('&'), decl.written, decl.signature()),
                };
                shown(head, vec![decl.note.clone(), place(file, decl)])
            }
        }
    }

    /// The words of the quest or the mission of the modder's own that this word stands behind.
    fn behind_own(&self, code: &Code, word: Token) -> Option<(&'static str, &'static [(&'static str, &'static str, &'static str)])> {
        let before: Vec<Token> = names(code, |_| true).find(|name| name.token == word).map(|name| name.at.map_or(name.before, |n| code.tokens[..n].to_vec())).unwrap_or_default();
        let path = Code::path(&before, &code.text, before.len().checked_sub(1)?)?;
        let does = self.own_words(&path.last()?.name)?;
        Some((if does.len() == uw_core::pascal::missions::DOES.len() { "Mission" } else { "Quest" }, does))
    }

    /// What stands behind the dot of a quest or a mission of the modder's own.
    pub(super) fn own_words(&self, name: &str) -> Option<&'static [(&'static str, &'static str, &'static str)]> {
        self.index.called(name).filter(|(_, decl)| !decl.game).find_map(|(_, decl)| match decl.kind.as_str() {
            "quest" => Some(&uw_core::pascal::quests::DOES[..]),
            "mission" => Some(&uw_core::pascal::missions::DOES[..]),
            _ => None,
        })
    }

    /// The call around the cursor, and which of its values is being written.
    pub fn signature(&self, code: &Code, offset: usize) -> Option<Value> {
        // in a text the call may stand between its braces
        let braces = code.tokens.iter().find(|token| token.kind == Kind::Text && token.start < offset && offset < token.end).and_then(|token| Some(token.start + 1 + code.text[token.start + 1..offset].rfind('{').filter(|open| !code.text[token.start + 1 + open..offset].contains('}'))? + 1));
        let before: Vec<Token> = match braces {
            Some(from) => super::code::tokens(&code.text[..offset], from, 0),
            None => code.tokens.iter().copied().take_while(|token| token.end <= offset).collect(),
        };
        let (mut n, mut depth, mut nth) = (before.len(), 0, 0);
        let open = loop {
            n = n.checked_sub(1)?;
            if before[n].kind == Kind::Sign {
                match &code.text[before[n].start..before[n].end] {
                    ")" | "]" => depth += 1,
                    "(" if depth == 0 => break n,
                    "(" | "[" => depth -= 1,
                    "," if depth == 0 => nth += 1,
                    ";" => return None,
                    _ => {}
                }
            }
        };
        let path = Code::path(&before[..open], &code.text, open)?;
        let name = path.last()?.name.clone();
        let dotted = path.len() > 1;
        let (label, params, note): (String, Vec<String>, String) = match name.as_str() {
            "message" if !dotted => ("message(text, color)".into(), vec!["text".into(), "color".into()], "Shows a line at the bottom left. The colour may be left out: `red`, `gold` …".into()),
            "inc" | "dec" if !dotted => (format!("{name}(place, much)"), vec!["place".into(), "much".into()], if name == "inc" { "Makes it more; by 1 when nothing is said." } else { "Makes it less; by 1 when nothing is said." }.into()),
            _ => {
                let kind = dotted.then(|| self.kind_at(code, offset, &path[..path.len() - 1])).flatten();
                let of = kind.as_deref().map(type_meant).or(Some(path[0].name.as_str()).filter(|_| dotted));
                let word = self.native.words().all().filter(|word| dotted && word.word == name && of.is_none_or(|of| of == word.subject)).max_by_key(|word| word.given().count());
                if let Some(word) = word {
                    let params: Vec<String> = word.given().map(|name| camel(name, false)).collect();
                    (format!("{}({})", camel(&name, false), params.join("; ")), params, String::new())
                } else {
                    let (_, decl) = self.index.procedure(&name)?;
                    let shown = Decl { params: decl.params.iter().skip(usize::from(dotted)).cloned().collect(), ..decl.clone() };
                    let params = shown.params.iter().map(super::index::Param::shown).collect();
                    (format!("{}{}", camel(&name, !dotted), shown.signature()), params, decl.note.clone())
                }
            }
        };
        let params: Vec<Value> = params.into_iter().map(|label| json!({ "label": label })).collect();
        let mut signature = json!({ "label": label, "parameters": params });
        if !note.is_empty() {
            signature["documentation"] = json!({ "kind": "markdown", "value": note });
        }
        Some(json!({ "signatures": [signature], "activeSignature": 0, "activeParameter": nth }))
    }
}

/// What a word of UW itself is, with an example. An editor asks for the same few again and again.
pub(super) fn language(word: &str) -> Option<String> {
    static KNOWN: OnceLock<Mutex<HashMap<String, Option<String>>>> = OnceLock::new();
    let mut known = KNOWN.get_or_init(Mutex::default).lock().unwrap_or_else(PoisonError::into_inner);
    let told = known.entry(word.to_owned()).or_insert_with(|| {
        let told = crate::examples::language(word)?;
        let (names, rest) = told.split_once("\n  ")?;
        let (what, example) = rest.split_once('\n').unwrap_or((rest, ""));
        let example = example.trim();
        let example = if example.is_empty() { String::new() } else { format!("\n\n```uw\n{example}\n```") };
        Some(format!("```uw\n{names}\n```\n\n{what}{example}"))
    });
    told.clone()
}

/// Does the text hold these letters, whatever its capitals and `_`?
pub(super) fn holds(text: &str, flat: &str) -> bool {
    let wanted = flat.as_bytes();
    let bytes = text.as_bytes();
    let Some(first) = wanted.first() else { return false };
    (0..bytes.len()).any(|start| {
        if bytes[start].to_ascii_lowercase() != *first {
            return false;
        }
        let mut at = start;
        wanted.iter().all(|byte| {
            while bytes.get(at) == Some(&b'_') {
                at += 1;
            }
            let hit = bytes.get(at).is_some_and(|b| b.to_ascii_lowercase() == *byte);
            at += 1;
            hit
        })
    })
}

fn upper(name: &str) -> String {
    name[..1].to_ascii_uppercase() + &name[1..]
}

fn lower(name: &str) -> String {
    name[..1].to_ascii_lowercase() + &name[1..]
}

pub(super) fn range(code: &Code, token: Token) -> Value {
    let at = |offset: usize| {
        let (line, character) = code.place(offset);
        json!({ "line": line, "character": character })
    };
    json!({ "start": at(token.start), "end": at(token.end) })
}

/// What a file holds, for the editor's outline.
pub(super) fn symbols(code: &Code) -> Vec<Value> {
    let mut out = Vec::new();
    for item in &code.items {
        let Some(last) = item.to.checked_sub(1).and_then(|last| code.tokens.get(last)) else { continue };
        let whole = range(code, Token { end: last.end, ..code.tokens[item.from] });
        let child = |var: &super::code::Var| json!({ "name": code.said(var.token), "detail": kind_word(&var.is), "kind": if var.role == Role::Field { 8 } else { 13 }, "range": range(code, code.tokens[var.token]), "selectionRange": range(code, code.tokens[var.token]) });
        if item.kind == "var" {
            out.extend(item.vars.iter().map(child));
            continue;
        }
        let line = code.line(code.tokens[item.from].line);
        let shown = line.trim_end_matches([';', ' ']);
        let (name, chosen) = match item.name {
            // `Pay(who: Troop)`
            Some(name) => (shown[(code.tokens[name].start - code.tokens[item.from].start).min(shown.len())..].to_owned(), code.tokens[name]),
            None => (shown.trim_end_matches(" do").to_owned(), code.tokens[item.from]),
        };
        if name.is_empty() {
            continue;
        }
        let children: Vec<Value> = match item.kind.as_str() {
            "record" => item.vars.iter().map(child).collect(),
            // the choices of a menu, the answers of a talk
            "menu" | "talk" => (item.from..item.to)
                .filter(|n| code.begins(*n) && matches!(code.word(*n).as_str(), "option" | "reply"))
                .filter_map(|n| (n + 1..item.to.min(n + 3)).find(|n| code.tokens[*n].kind == Kind::Text))
                .map(|n| json!({ "name": code.said(n).trim_matches('\''), "kind": 24, "range": range(code, code.tokens[n]), "selectionRange": range(code, code.tokens[n]) }))
                .filter(|child| child["name"] != "")
                .collect(),
            _ => Vec::new(),
        };
        let detail = format!("{}{}", if item.extend { "extend " } else { "" }, camel(&item.kind, false).trim_start_matches('&'));
        let kind = if item.is_procedure() { 12 } else if item.is_code() { 24 } else if item.kind == "const" { 14 } else { 23 };
        out.push(json!({ "name": name, "detail": detail, "kind": kind, "range": whole, "selectionRange": range(code, chosen), "children": children }));
    }
    out
}

/// The names of the project that have these letters: the modder's first.
pub(super) fn search(world: &World, query: &str) -> Vec<Value> {
    let wanted = query.to_ascii_lowercase().replace([' ', '_'], "");
    let mut found: Vec<(bool, bool, &str, &File, &Decl)> = Vec::new();
    for file in world.index.files.values() {
        for decl in file.decls.iter().filter(|decl| !(wanted.is_empty() && decl.game)) {
            let flat = decl.written.to_ascii_lowercase().replace(['_', '&'], "");
            if flat.contains(&wanted) {
                found.push((decl.game, !flat.starts_with(&wanted), &decl.written, file, decl));
            }
        }
    }
    found.sort_by(|a, b| (a.0, a.1, a.2, &a.3.path).cmp(&(b.0, b.1, b.2, &b.3.path)));
    let symbol = |(.., file, decl): (bool, bool, &str, &File, &Decl)| {
        let width = decl.written.encode_utf16().count();
        let kind = match decl.kind.as_str() {
            "procedure" | "function" => 12,
            "field" => 8,
            "var" => 13,
            "const" => 14,
            _ => 23,
        };
        json!({ "name": decl.written, "kind": kind, "containerName": if decl.kind == "field" { kind_word(&decl.of) } else { camel(&decl.kind, false).trim_start_matches('&').to_owned() },
            "location": { "uri": path_to_uri(&file.path), "range": { "start": { "line": decl.line, "character": decl.column }, "end": { "line": decl.line, "character": decl.column + width } } } })
    };
    found.into_iter().take(200).map(symbol).collect()
}
