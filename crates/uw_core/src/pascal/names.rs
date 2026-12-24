//! A mod calls its things what it likes: `var home: Town;`, `type Stance = (Hold, Charge);`, `postfxParam Night like
//! Sunset;`, though the game has a `home`, a `Charge` and a `Night` too. In what the modder writes the mod's own come
//! first; the game's is `game.home`, or said by its kind: `String.Charge`. The game's own files, and a block of the
//! game that was changed where it stands, go on reading the game's.
//!
//! All text comes together later (what an `extend` adds stands among the game's own lines), so here a name that
//! means two things gets another one for the mod's: `home` becomes `home__own` ([`OWN`]). Only those do; whatever is
//! the mod's alone stays as it is. [`as_said`] takes it off again, for everything a person reads and for what is kept
//! on the disk.

use std::collections::{BTreeMap, HashMap};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::cards::{is, pieces, word, Piece};
use super::front::{Front, Knows, Laid, Reading, Said, Wrong};
use super::token::{camel, snake, Error, Token};

/// What the mod's own of two gets behind its name.
pub const OWN: &str = "__own";

/// Names as the modder wrote them.
pub fn as_said(text: &str) -> std::borrow::Cow<'_, str> {
    if text.contains(OWN) { text.replace(OWN, "").into() } else { text.into() }
}

/// Without the mark of a name that is one though it is a word, too: `&Procedure`.
pub(super) fn unmarked(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text.chars().peekable();
    while let Some(c) = rest.next() {
        if c != '&' || !rest.peek().is_some_and(char::is_ascii_alphabetic) || out.ends_with(|c: char| c.is_ascii_alphanumeric() || c == '&') {
            out.push(c);
        }
    }
    out
}

/// What a name means in the game's own code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Means {
    /// `reg5`, `s1`, `pos1`
    Register,
    Variable,
    Other,
}

/// The game, as far as a name has to do with it. A function that only knows which words begin something is one, too.
pub trait Game {
    /// A word that begins something already, so no kind of card can be called that.
    fn begins(&self, word: &str) -> bool;
    fn means(&self, _name: &str) -> Option<Means> {
        None
    }
    /// Does the game's code call a variable of a block this?
    fn calls(&self, _name: &str) -> bool {
        false
    }
    /// Is it a word that stands before a dot, or says what a variable is: `troop`, `mission`?
    fn is_head(&self, _word: &str) -> bool {
        false
    }
    /// `game.<word>` is something in itself.
    fn has_word(&self, _word: &str) -> bool {
        false
    }
    /// Does the game have such a thing: a `menu` called `camp`, a `procedure`?
    fn has(&self, _kind: &str, _name: &str) -> bool {
        false
    }
    /// The record a word stands for: `town` is a `party`.
    fn kind(&self, word: &str) -> String {
        word.to_owned()
    }
    /// Is it one of the files the game's own things were written into?
    fn wrote(&self, _file: &Path) -> bool {
        false
    }
    /// The same for what has no name: talks, and what happens on the map.
    fn wrote_nameless(&self, _file: &Path) -> bool {
        false
    }
}

impl<F: Fn(&str) -> bool> Game for F {
    fn begins(&self, word: &str) -> bool {
        self(word)
    }
}

/// The words the language is made of; nothing can be called that.
const LANGUAGE: &[&str] = &[
    "begin", "end", "if", "then", "else", "for", "do", "in", "while", "repeat", "until", "case", "and", "or", "not", "div", "mod", "var", "const", "type",
    "procedure", "function", "record", "extend", "card", "array", "return", "break", "continue", "exit", "where", "when", "integer", "real", "boolean",
    "true", "false", "none", "game", "global",
];

pub fn is_language(word: &str) -> bool {
    LANGUAGE.contains(&word)
}

/// One of the names the whole mod knows.
#[derive(Debug, Clone, PartialEq)]
struct Own {
    file: PathBuf,
    line: usize,
    /// as it is written
    written: String,
    sort: Sort,
    /// the `type` it is a name in; of a thing, whether it stands there whole and not `like` another one
    of: String,
    /// it has to be told from something of the game's
    apart: bool,
    also: Also,
}

/// What the game has under a name, by its first letter: `troop` is one thing and `Troop` another.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Also {
    big: bool,
    small: bool,
}

impl Also {
    /// Does the word mean the game's by the way it is written, though the mod has one, told with a big letter or not?
    fn is_meant(self, written: &str, told_big: bool) -> bool {
        is_big(written) != told_big && if is_big(written) { self.big } else { self.small }
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Sort {
    /// a variable, a constant, or a name in a `type`
    Value,
    Type,
    /// a thing of this kind (`town`), and the kind of record that is (`party`); the game may have one of that kind and
    /// name, too ([`sum`])
    Thing { kind: String, is: String, theirs: Option<u64> },
}

/// What one file has to do with names.
#[derive(Debug, Clone, Default)]
struct Known {
    /// all in it is the game's
    theirs: bool,
    /// what has no name in it is the game's
    wrote: bool,
    /// the blocks of the game in it: the word they begin with, and their name
    blocks: Vec<(String, String)>,
    /// the names its blocks give their own variables that mean something in the game
    means: BTreeMap<String, (Means, Also)>,
    /// behind `game.` these are not what the bare name is there
    words: Vec<String>,
    /// behind `game.` these are nothing at all
    nothing: Vec<String>,
    /// does it add to a procedure of the game's?
    adds: bool,
}

/// The names of the mod, each with the file it stands in.
#[derive(Debug, Clone, Default)]
pub struct Names {
    own: BTreeMap<String, Vec<Own>>,
    files: BTreeMap<PathBuf, Known>,
    /// the blocks of the game that stand in the files it was written into
    stand: Arc<HashMap<PathBuf, Vec<u64>>>,
    /// what the procedures of the game are given, by the file they stand in
    given: Arc<HashMap<PathBuf, Vec<(String, Vec<String>)>>>,
    /// the mod's own kinds of card, by file: `guard` makes a `troop`
    makes: BTreeMap<PathBuf, Vec<(String, String)>>,
}

fn sum(kind: &str, name: &str) -> u64 {
    let mut out = std::hash::DefaultHasher::new();
    (kind, name).hash(&mut out);
    out.finish()
}

/// The word a thing of this kind is said with before a dot: `party` for a `town`.
fn record(game: &dyn Game, kind: &str) -> String {
    match kind {
        "" => String::new(),
        "screen" | "hud" => "presentation".to_owned(),
        kind => game.kind(kind),
    }
}

/// The first two words of each line that begins at the left edge.
fn heads(text: &str) -> impl Iterator<Item = (&str, &str)> {
    text.lines().filter(|line| line.starts_with(|c: char| c.is_ascii_alphabetic())).filter_map(|line| {
        let mut words = line.split(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '&'))).filter(|word| !word.is_empty());
        let first = words.next()?;
        (!["begin", "end", "else"].iter().any(|word| first.eq_ignore_ascii_case(word))).then(|| (first, words.next().unwrap_or(&line[line.len()..])))
    })
}

/// The names in the brackets behind the name of a procedure, which is a part of `text`.
fn given(text: &str, name: &str) -> Vec<String> {
    // a line that breaks off names nothing
    if name.is_empty() {
        return Vec::new();
    }
    let behind = text[name.as_ptr() as usize - text.as_ptr() as usize + name.len()..].trim_start();
    let Some(inside) = behind.strip_prefix('(').and_then(|behind| behind.split(')').next()) else { return Vec::new() };
    // `var left: integer` gives back
    let named = |one: &str| one.split(':').next().unwrap_or_default().split_whitespace().last().map(snake).unwrap_or_default();
    inside.split([',', ';']).map(named).filter(|name| !name.is_empty()).collect()
}

fn has_name(kind: &str) -> bool {
    !matches!(kind, "talk" | "on" | "every" | "game" | "begin" | "end")
}

/// What only the modder writes at the left edge.
fn is_told(kind: &str) -> bool {
    matches!(kind, "var" | "const" | "type" | "record" | "card" | "extend")
}

/// The step of `front.rs`: what a file gives a name to.
pub(super) fn learn(front: &mut Front, reading: &Reading, laid: &Laid) -> Result<(), Error> {
    let (file, text, game) = (reading.file, &laid.text, reading.game);
    let names = &mut front.names;
    let wrote = game.wrote(file);
    let mut known = Known { wrote: game.wrote_nameless(file), ..Known::default() };
    let mut all = true;
    let mut gives = Vec::new();
    for (kind, written) in heads(text) {
        let (kind, name) = (snake(kind), snake(written));
        if is_told(&kind) {
            all = false;
            known.adds |= kind == "extend" && matches!(name.as_str(), "procedure" | "function");
        } else if !has_name(&kind) {
            all &= known.wrote;
        } else if name.is_empty() || game.has(&kind, &name) {
            if matches!(kind.as_str(), "procedure" | "function") {
                gives.push((name.clone(), given(text, written)));
            }
            known.blocks.push((kind, name));
        } else {
            all = false;
        }
    }
    gives.retain(|(_, given)| !given.is_empty());
    if names.given.get(file).map_or(&[][..], Vec::as_slice) != gives {
        Arc::make_mut(&mut names.given).insert(file.to_path_buf(), gives);
    }
    if wrote {
        let sums: Vec<u64> = known.blocks.iter().map(|(kind, name)| sum(&game.kind(kind), name)).collect();
        if names.stand.get(file) != Some(&sums) {
            Arc::make_mut(&mut names.stand).insert(file.to_path_buf(), sums);
        }
    }
    names.own.retain(|_, all| {
        all.retain(|one| one.file != file);
        !all.is_empty()
    });
    if all && wrote {
        // most files of a project are of this sort, and nothing is kept of them
        names.files.remove(file);
        if known.blocks.len() > 0 || heads(text).next().is_some() {
            names.files.insert(file.to_path_buf(), Known { theirs: true, ..Known::default() });
        }
        return Ok(());
    }
    let pieces = pieces(text, 0, 1);
    let mut walk = Walk::new(text, &pieces, &known, None);
    walk.items(0, pieces.len());
    let Walk { told, locals, words, wrong, makes, .. } = walk;
    names.makes.insert(file.to_path_buf(), makes.into_iter().map(|(card, made)| (card, record(game, &made))).collect());
    let things = reading.things;
    for one in told {
        let (name, capital) = (snake(&one.written), is_big(&one.written));
        let thing = things.kind_of(&name).is_some();
        let sort = match one.sort {
            Sort::Thing { kind, .. } => {
                let theirs = game.has(&kind, &name).then(|| sum(&game.kind(&kind), &name));
                if wrote && theirs.is_some() {
                    continue;
                }
                Sort::Thing { is: record(game, &kind), kind, theirs }
            }
            sort => sort,
        };
        let also = Also { big: thing || game.is_head(&name), small: game.means(&name).is_some() };
        let apart = match &sort {
            Sort::Value => capital && thing || also.small || game.calls(&name),
            Sort::Type | Sort::Thing { .. } => thing,
        };
        let all = names.own.entry(name).or_default();
        let at = all.partition_point(|one| one.file.as_path() <= file);
        all.insert(at, Own { file: file.to_path_buf(), line: one.line, written: one.written, sort, of: one.of, apart, also });
    }
    known.nothing = words.iter().filter(|word| !game.has_word(word) && game.means(word).is_none()).cloned().collect();
    known.words = words.into_iter().filter(|word| game.has_word(word) || game.means(word).is_none()).collect();
    known.means = locals.into_iter().filter_map(|name| game.means(&name).map(|means| {
        let also = Also { big: things.kind_of(&name).is_some() || game.is_head(&name), small: true };
        (name, (means, also))
    })).collect();
    names.files.insert(file.to_path_buf(), known);
    wrong.map_or(Ok(()), Err)
}

/// The text with the mod's own names where they are not the game's.
pub(super) fn lay(front: &Front, file: &Path, laid: &mut Laid) -> Result<(), Wrong> {
    let names = &front.names;
    let nothing = Known::default();
    let known = names.files.get(file).unwrap_or(&nothing);
    if known.theirs {
        return Ok(());
    }
    if laid.text.to_ascii_lowercase().contains(OWN) {
        let marked = |piece: &&Piece| word(piece).is_some_and(|word| word.to_ascii_lowercase().contains(OWN));
        if let Some(piece) = pieces(&laid.text, 0, 1).iter().find(marked) {
            // [`as_said`] would take the mark out of what is told
            return Err(Error { line: piece.line, message: "a name cannot have two underscores and then `own` in it, the compiler's mark for a name the game has too; call it something else".into() }.into());
        }
    }
    for (name, all) in &names.own {
        let values: Vec<&Own> = all.iter().filter(|one| one.sort == Sort::Value).collect();
        for (n, one) in values.iter().enumerate().skip(1).filter(|(_, one)| one.file == file) {
            // a type told twice says so itself
            if let Some(first) = values[..n].iter().rfind(|first| one.of.is_empty() || first.of != one.of || first.file == one.file) {
                let place = if first.file == file { format!("line {}", first.line) } else { format!("{}, line {}", first.file.file_name().unwrap_or_default().to_string_lossy(), first.line) };
                laid.also.push(Error { line: one.line, message: format!("there are two `{}`: the first stands in {place}; give one of them another name", camel(name, is_big(&one.written))) });
            }
        }
        for one in all.iter().filter(|one| one.file == file) {
            if let Sort::Thing { kind, .. } = &one.sort
                && !one.of.is_empty()
                && names.is_beside(one)
            {
                let (kind, name) = (camel(kind, false), camel(name, true));
                laid.notes.push(Error { line: one.line, message: format!("this `{name}` is a new {kind} of your own beside the game's, which stays as it is; to change the game's write `extend {kind} {name};`") });
            }
        }
    }
    if !known.means.is_empty() || known.adds && !known.nothing.is_empty() || names.own.values().flatten().any(|one| one.apart) {
        let hidden;
        (laid.text, hidden) = names.written(&laid.text, known, false);
        for one in hidden {
            let given = format!("what `{}` is given is `local.{}`", one.of, one.name);
            if one.behind_game {
                laid.also.push(Error { line: one.line, message: format!("`game` has no `{}` that can stand here; {given}", one.name) });
            } else {
                laid.notes.push(Error { line: one.line, message: format!("`{}` here is your own; {given}", one.name) });
            }
        }
    }
    Ok(())
}

/// The last step: a thing of the mod's own that has the name of another kind of thing the game has is said with its
/// kind, `troop.Night`, in what its cards stand for as well.
pub(super) fn lay_things(front: &Front, file: &Path, laid: &mut Laid) {
    let names = &front.names;
    if !names.own.values().flatten().any(|one| one.apart && matches!(one.sort, Sort::Thing { theirs: None, .. })) {
        return;
    }
    let nothing = Known::default();
    let known = names.files.get(file).unwrap_or(&nothing);
    if !known.theirs {
        laid.text = names.written(&laid.text, known, true).0;
    }
    laid.made.iter_mut().for_each(|one| one.text = names.written(&one.text, &nothing, true).0);
}

impl Knows for Names {
    fn told_by(&self, file: &Path) -> Vec<Said> {
        // what is the mod's alone is told by the other steps
        let told = |(name, all): (&String, &Vec<Own>)| {
            let one = all.iter().find(|one| one.file == file && (one.apart || all.len() > 1))?;
            Some(Said { name: name.clone(), all: format!("{:?} {} {}", one.sort, one.apart, is_big(&one.written)), elsewhere: true })
        };
        self.own.iter().filter_map(told).collect()
    }
}

impl Names {
    /// The text with the mod's own names in it, and what they hide; `things`: only those that are said with their kind.
    fn written(&self, text: &str, known: &Known, things: bool) -> (String, Vec<Hidden>) {
        let pieces = pieces(text, 0, 1);
        let mut walk = Walk { things, ..Walk::new(text, &pieces, known, Some(self)) };
        walk.items(0, pieces.len());
        let (mut edits, hidden) = (walk.edits, walk.hidden);
        edits.sort_by_key(|(at, _)| at.start);
        let mut out = text.to_owned();
        for (at, new) in edits.into_iter().rev() {
            out.replace_range(at, &new);
        }
        (out, hidden)
    }

    /// What a card of the mod's own kind `kind` makes.
    fn made_by(&self, kind: &str) -> Option<&str> {
        self.makes.values().flatten().find(|(card, _)| card == kind).map(|(_, made)| made.as_str())
    }

    /// What kind of thing the mod has under this name, `None` in it for a value; `None` when it has nothing.
    pub(super) fn is(&self, name: &str) -> Option<Option<String>> {
        let one = self.own.get(&snake(name))?.first()?;
        Some(match &one.sort {
            // `guard RedJack;` is the troop it makes
            Sort::Thing { kind, is, .. } => Some(self.made_by(kind).unwrap_or(is).to_owned()),
            _ => None,
        })
    }

    /// Is it said already that the mod has two of this name?
    pub fn is_twice(&self, name: &str) -> bool {
        self.own.get(&snake(&as_said(name))).is_some_and(|all| all.iter().filter(|one| one.sort == Sort::Value).count() > 1)
    }

    /// Has the game one of this kind and name, which still stands where it stood? Else it is that one, moved here.
    fn is_beside(&self, one: &Own) -> bool {
        matches!(one.sort, Sort::Thing { theirs: Some(theirs), .. } if self.stand.values().flatten().any(|there| *there == theirs))
    }

    /// Is this first line of a block one of the mod's own beside the game's?
    fn beside(&self, kind: &str, name: &str) -> bool {
        self.own(name, &|one| matches!(&one.sort, Sort::Thing { kind: own, .. } if own == kind) && self.is_beside(one)).is_some()
    }

    /// The things a file tells that the game has only of another kind.
    pub(super) fn apart_in(&self, file: &Path) -> std::collections::BTreeSet<&str> {
        let told = |one: &Own| one.file == file && one.apart && matches!(one.sort, Sort::Thing { theirs: None, .. });
        self.own.iter().filter(|(_, all)| all.iter().any(told)).map(|(name, _)| name.as_str()).collect()
    }

    fn own(&self, name: &str, fits: &dyn Fn(&Own) -> bool) -> Option<&Own> {
        self.own.get(name)?.iter().find(|one| fits(one))
    }
}

fn is_big(word: &str) -> bool {
    word.starts_with(|c: char| c.is_ascii_uppercase())
}

/// A name as [`Walk`] meets it where it is told.
struct Told {
    line: usize,
    written: String,
    sort: Sort,
    of: String,
}

/// A name in an `extend` of a procedure of the game's that the procedure is given something by, too.
#[derive(Debug, Clone, PartialEq)]
struct Hidden {
    line: usize,
    name: String,
    /// the procedure
    of: String,
    /// `game.center`, which there is not
    behind_game: bool,
}

/// What a word between a part of a screen or a mission and its value says.
fn is_mark(word: &str) -> bool {
    let words = |all: &[(&str, &str, &str)]| all.iter().any(|(said, ..)| *said == word);
    words(&super::screens::SAYS) || words(&super::screens::LISTS) || matches!(word, "of" | "in" | "with" | "count" | "team" | "items" | "outfit" | "ai" | "like" | "seconds" | "hours" | "days" | "second" | "hour" | "day" | "frame")
}

/// Goes through a file once: to learn which names it tells, or to write the mod's own for what they stand for.
struct Walk<'w> {
    text: &'w str,
    pieces: &'w [Piece],
    known: &'w Known,
    names: Option<&'w Names>,
    /// see [`lay_things`]
    things: bool,
    /// what the blocks around give a name to: the word instead, `None` when it stays
    scopes: Vec<HashMap<String, (Option<String>, bool)>>,
    makes: Vec<(String, String)>,
    told: Vec<Told>,
    locals: Vec<String>,
    words: Vec<String>,
    wrong: Option<Error>,
    edits: Vec<(std::ops::Range<usize>, String)>,
    /// the procedure of the game's that is added to, and what it is given
    given: Option<(&'w str, &'w [String])>,
    hidden: Vec<Hidden>,
    /// how many of those stand in what comes before this `extend`
    hidden_before: usize,
}

impl<'w> Walk<'w> {
    fn new(text: &'w str, pieces: &'w [Piece], known: &'w Known, names: Option<&'w Names>) -> Walk<'w> {
        Walk { text, pieces, known, names, things: false, scopes: Vec::new(), makes: Vec::new(), told: Vec::new(), locals: Vec::new(), words: Vec::new(), wrong: None, edits: Vec::new(), given: None, hidden: Vec::new(), hidden_before: 0 }
    }

    fn low(&self, n: usize) -> String {
        self.pieces.get(n).and_then(word).map(str::to_ascii_lowercase).unwrap_or_default()
    }

    fn said(&self, n: usize) -> &'w str {
        self.pieces.get(n).and_then(word).unwrap_or_default()
    }

    fn sign(&self, n: usize, sign: &str) -> bool {
        is(self.pieces.get(n), sign)
    }

    /// The `;`, `do` or `begin` the words from `n` on end at.
    fn head_end(&self, mut n: usize, to: usize) -> usize {
        let mut open = 0;
        while n < to {
            match &self.pieces[n].token {
                Token::Sign("(" | "[") => open += 1,
                Token::Sign(")" | "]") => open -= 1,
                Token::Sign(";") if open <= 0 => return n,
                Token::Word(_) if open <= 0 && matches!(self.low(n).as_str(), "do" | "begin" | "end") => return n,
                _ => {}
            }
            n += 1;
        }
        to
    }

    /// Behind the `end` of the `begin` at `n`, and its `;`.
    fn block_end(&self, mut n: usize, to: usize) -> usize {
        let mut depth = 0;
        while n < to {
            match self.low(n).as_str() {
                "begin" | "case" => depth += 1,
                "end" => depth -= 1,
                _ => {}
            }
            n += 1;
            if depth <= 0 {
                break;
            }
        }
        n + usize::from(n < to && self.sign(n, ";"))
    }

    /// `do var n: integer; begin … end;`: the `begin`.
    fn behind_vars(&self, n: usize, to: usize) -> usize {
        if self.low(n) == "var" { (n..to).find(|n| self.low(*n) == "begin").unwrap_or(to) } else { n }
    }

    /// Behind one statement of code.
    fn statement_end(&self, mut n: usize, to: usize) -> usize {
        let mut depth = 0;
        while n < to {
            match self.low(n).as_str() {
                "begin" | "case" | "repeat" => depth += 1,
                "end" | "until" => depth -= 1,
                _ => {}
            }
            if depth < 0 {
                return n;
            }
            n += 1;
            if depth == 0 && self.sign(n - 1, ";") {
                return n;
            }
        }
        to
    }

    fn put(&mut self, n: usize, new: String) {
        self.edits.push((self.pieces[n].at.clone(), new));
    }

    /// What is to stand for a word, when that is something else.
    fn meant(&self, written: &str) -> Option<String> {
        let names = self.names?;
        let name = snake(written);
        // `Trade` is the type and `trade` the parameter, whatever the game has
        let is_named = |one: &Own| is_big(written) && one.sort != Sort::Value;
        for scope in self.scopes.iter().rev() {
            if let Some((new, big)) = scope.get(&name)
                && (*big || names.own(&name, &is_named).is_none())
                && !self.known.means.get(&name).is_some_and(|(_, also)| also.is_meant(written, *big))
            {
                return new.clone();
            }
        }
        if self.is_type(written) {
            return Some(format!("{written}{OWN}"));
        }
        let own = names.own(&name, &|one| match &one.sort {
            _ if self.things != matches!(one.sort, Sort::Thing { theirs: None, .. }) => false,
            Sort::Value => !one.also.is_meant(written, is_big(&one.written)),
            Sort::Type => false,
            Sort::Thing { theirs, .. } => is_big(written) && (theirs.is_none() || names.is_beside(one)),
        })?;
        match &own.sort {
            _ if !own.apart => None,
            Sort::Thing { kind, is, theirs: None } => {
                // `guard RedJack;` is the troop it makes
                let is = names.made_by(kind).unwrap_or(is);
                (!is.is_empty()).then(|| format!("{}.{written}", camel(is, false)))
            }
            _ => Some(format!("{written}{OWN}")),
        }
    }

    /// Is it a kind of the mod's own that is told from something of the game's?
    fn is_type(&self, written: &str) -> bool {
        !self.things && is_big(written) && self.names.is_some_and(|names| names.own(&snake(written), &|one| one.sort == Sort::Type && one.apart).is_some())
    }

    /// `Trade(1)`: a word before a bracket.
    fn before_bracket(&mut self, n: usize) {
        if !self.sign(n.wrapping_sub(1), ".") && self.is_type(self.said(n)) {
            self.put(n, format!("{}{OWN}", self.said(n)));
        }
    }

    /// Keeps that the procedure which is added to is given something of this name; once for each.
    fn hides(&mut self, n: usize, behind_game: bool) -> bool {
        let name = snake(self.said(n));
        let Some((of, _)) = self.given.filter(|(_, given)| given.contains(&name)) else { return false };
        let one = Hidden { line: self.pieces[n].line, name: camel(&name, false), of: of.to_owned(), behind_game };
        // where it is used first in this `extend`; each `game.center` is a mistake of its own
        if !self.hidden[self.hidden_before..].iter().any(|before| if behind_game { *before == one } else { !before.behind_game && before.name == one.name }) {
            self.hidden.push(one);
        }
        true
    }

    /// A word that is a value.
    fn value(&mut self, n: usize) {
        if self.low(n) == "game" && self.sign(n + 1, ".") && !self.sign(n.wrapping_sub(1), ".") {
            let name = snake(self.said(n + 2));
            if name.is_empty() {
                return;
            }
            let shadowed = self.names.is_some_and(|names| names.own(&name, &|one| one.apart && one.sort == Sort::Value).is_some()) && !self.known.words.contains(&name);
            if self.known.nothing.contains(&name) && self.hides(n + 2, true) {
                self.put(n, "local".to_owned());
            } else if shadowed && !self.things {
                // the bare name is the game's in the plain text
                self.edits.push((self.pieces[n].at.start..self.pieces[n + 2].at.start, String::new()));
            }
            self.words.push(name);
            return;
        }
        if n > 0 && self.sign(n - 1, ".") {
            return;
        }
        if let Some(new) = self.meant(self.said(n)) {
            self.put(n, new);
            // one that is told in the block itself is meant there
            if !self.scopes.iter().any(|scope| scope.contains_key(&snake(self.said(n)))) {
                self.hides(n, false);
            }
        }
    }

    /// The values between the braces of a text.
    fn braces(&mut self, n: usize) {
        let at = self.pieces[n].at.clone();
        let (text, mut from) = (self.text, at.start);
        while let Some(open) = text[from..at.end].find('{') {
            let start = from + open + 1;
            let end = text[start..at.end].find('}').map_or(at.end, |len| start + len);
            let inside = &text[start..end];
            // `{won?at {home.name}:none}`: there are values in what is chosen, too
            let (inside, choice) = inside.split_once('?').map_or((inside, false), |(value, _)| (value, true));
            from = if choice { start + inside.len() + 1 } else { end };
            // `{sir/madam}` is the game's
            if inside.contains('/') && !inside.contains(" / ") || inside.contains('\'') {
                continue;
            }
            let pieces = pieces(inside, 0, self.pieces[n].line);
            let mut walk = Walk { hidden_before: self.hidden_before, things: self.things, scopes: std::mem::take(&mut self.scopes), given: self.given, hidden: std::mem::take(&mut self.hidden), ..Walk::new(inside, &pieces, self.known, self.names) };
            for n in (0..pieces.len()).filter(|n| word(&pieces[*n]).is_some()) {
                if walk.sign(n + 1, "(") { walk.before_bracket(n) } else { walk.value(n) }
            }
            self.hidden = walk.hidden;
            self.scopes = walk.scopes;
            self.words.extend(walk.words);
            self.edits.extend(walk.edits.into_iter().map(|(at, new)| (start + at.start..start + at.end, new)));
        }
    }

    /// Words that are values, and the texts between them; `marks`: other words stand between those.
    fn values(&mut self, from: usize, to: usize, marks: bool) {
        let mut open = 0;
        for n in from..to {
            match &self.pieces[n].token {
                Token::Sign("(" | "[") => open += 1,
                Token::Sign(")" | "]") => open -= 1,
                Token::Text(said) if said.contains('{') => self.braces(n),
                Token::Word(_) => {
                    // `Pay(much := 5)`, `(strength: 7)`, `Pay(5)`
                    if open > 0 && (self.sign(n + 1, ":=") || self.sign(n + 1, ":")) {
                        continue;
                    }
                    if self.sign(n + 1, "(") && self.low(n) != "game" {
                        self.before_bracket(n);
                        continue;
                    }
                    let before = self.low(n.wrapping_sub(1));
                    // `size 20`, `color gold`
                    let mark = marks && open == 0 && (before == "color" && super::screens::COLORS.iter().any(|(color, _)| *color == self.low(n)) || is_mark(&self.low(n)) && self.pieces.get(n + 1).is_some_and(|next| !matches!(&next.token, Token::Sign(sign) if *sign != "(")));
                    if !mark {
                        self.value(n);
                    }
                }
                _ => {}
            }
        }
    }

    fn refuse(&mut self, n: usize) -> bool {
        let said = self.said(n);
        let word = said.to_ascii_lowercase();
        if !is_language(&word) || said.starts_with('&') {
            return false;
        }
        let big: String = word[..1].to_ascii_uppercase() + &word[1..];
        self.wrong.get_or_insert(Error { line: self.pieces[n].line, message: format!("`{said}` is a word of the language, which nothing can be called; pick another name: `{}{big}`", if is_big(said) { "My" } else { "my" }) });
        true
    }

    /// A block's own variable is told at `n`.
    fn local(&mut self, n: usize, told: bool) {
        let written = self.said(n);
        if written.is_empty() || told && self.refuse(n) {
            return;
        }
        let name = snake(written);
        self.locals.push(name.clone());
        let Some(names) = self.names else { return };
        if self.things {
            self.scopes.last_mut().expect("a block is open").insert(name, (None, is_big(written)));
            return;
        }
        let whole = names.own(&name, &|one| one.sort == Sort::Value && !is_big(&one.written) && one.of.is_empty());
        let apart = match (whole, self.known.means.get(&name)) {
            // both are of the mod's own, which is said where it is read
            (Some(own), _) => own.apart,
            // `for reg5 := 1 to 3` means the register
            (None, Some((Means::Register, _))) => false,
            (None, Some((Means::Variable, _))) => told,
            (None, Some((Means::Other, _))) => true,
            (None, None) => false,
        };
        let new = apart.then(|| format!("{written}{OWN}"));
        if let Some(new) = &new {
            self.put(n, new.clone());
        }
        // however it is written later on
        let new = new.map(|_| format!("{name}{OWN}"));
        self.scopes.last_mut().expect("a block is open").insert(name, (new, is_big(written)));
    }

    /// `a, b: Town := Praven;`, one after another; the piece behind them. `kept`: the mod keeps them (a talk's).
    fn variables(&mut self, mut n: usize, to: usize, kept: bool) -> usize {
        while n < to && !self.said(n).is_empty() && (self.sign(n + 1, ":") || self.sign(n + 1, ",")) {
            n = self.variable(n, to, kept);
        }
        n
    }

    fn variable(&mut self, mut n: usize, to: usize, kept: bool) -> usize {
        let from = n;
        while n < to && !self.said(n).is_empty() && self.sign(n + 1, ",") {
            n += 2;
        }
        let names: Vec<usize> = (from..=n.min(to - 1)).step_by(2).collect();
        n += 1;
        let end = (n..to).scan(0, |open, n| {
            *open += i32::from(self.sign(n, "(") || self.sign(n, "[")) - i32::from(self.sign(n, ")") || self.sign(n, "]"));
            Some((n, *open))
        }).find(|(n, open)| *open < 0 || *open == 0 && self.sign(*n, ";") || matches!(self.low(*n).as_str(), "begin" | "end")).map_or(to, |(n, _)| n);
        let value = (n..end).find(|n| self.sign(*n, ":=") || self.sign(*n, "=")).unwrap_or(end);
        self.type_words(n, value);
        // the value is read before the name is there
        self.values(value, end, false);
        for name in names {
            if self.scopes.is_empty() {
                let written = self.said(name);
                if !self.refuse(name) {
                    self.told.push(Told { line: self.pieces[name].line, written: written.to_owned(), sort: Sort::Value, of: String::new() });
                    self.value(name);
                }
            } else if kept {
                let name = self.said(name);
                self.scopes.last_mut().expect("a block is open").insert(snake(name), (None, is_big(name)));
            } else {
                self.local(name, true);
            }
        }
        end + usize::from(end < to && self.sign(end, ";"))
    }

    /// `: array[1..most] of Town`
    fn type_words(&mut self, from: usize, to: usize) {
        let mut open = 0;
        for n in from..to {
            open += i32::from(self.sign(n, "[")) - i32::from(self.sign(n, "]"));
            let written = self.said(n);
            if open > 0 && !written.is_empty() {
                self.value(n);
            } else if !self.things && is_big(written) && self.names.is_some_and(|names| names.own(&snake(written), &|one| one.sort == Sort::Type && one.apart).is_some()) {
                self.put(n, format!("{written}{OWN}"));
            }
        }
    }

    /// `(who: Troop; much: integer)`: the piece behind it.
    fn params(&mut self, n: usize, to: usize) -> usize {
        if !self.sign(n, "(") {
            return n;
        }
        let end = (n..to).scan(0, |open, n| {
            *open += i32::from(self.sign(n, "(")) - i32::from(self.sign(n, ")"));
            Some((n, *open))
        }).find(|(_, open)| *open == 0).map_or(to, |(n, _)| n);
        let mut at = n + 1;
        while at < end {
            // `var left: integer` gives back
            at += usize::from(matches!(self.low(at).as_str(), "var" | "out" | "const") && at + 1 < end && !self.sign(at + 1, ":") && !self.sign(at + 1, ","));
            if self.sign(at + 1, ":") || self.sign(at + 1, ",") && (at + 1..end).any(|n| self.sign(n, ":")) && (at + 1..end).find(|n| self.sign(*n, ":") || self.sign(*n, ";")).is_some_and(|n| self.sign(n, ":")) {
                at = self.variable(at, end, false);
            } else {
                self.local(at, true);
                at += 1;
            }
            at += usize::from(at < end && (self.sign(at, ",") || self.sign(at, ";")));
        }
        (end + 1).min(to)
    }

    /// Where a list of variables, constants or types is over at the latest: at the next one, or at a block, at the left
    /// edge. One that is not written to its end yet takes nothing of what stands behind it.
    fn section_end(&self, from: usize, to: usize) -> usize {
        let edge = |n: usize| self.pieces[n].at.start == 0 || self.text.as_bytes()[self.pieces[n].at.start - 1] == b'\n';
        (from..to).find(|n| edge(*n) && !self.said(*n).is_empty() && !self.said(n + 1).is_empty() && self.low(*n) != "of").unwrap_or(to)
    }

    /// The things a file holds, one after another.
    fn items(&mut self, mut n: usize, to: usize) {
        while n < to {
            let first = self.low(n);
            let extend = first == "extend";
            let head = n + usize::from(extend);
            let kind = snake(self.said(head));
            let next = match first.as_str() {
                "" | "end" => n + 1,
                "begin" => self.block_end(n, to),
                "var" => {
                    let scopes = std::mem::take(&mut self.scopes);
                    let end = self.variables(n + 1, self.section_end(n + 1, to), false);
                    self.scopes = scopes;
                    end
                }
                "const" => self.constants(n + 1, self.section_end(n + 1, to)),
                "type" => self.types(n + 1, self.section_end(n + 1, to)),
                "record" => {
                    let end = (n..to).find(|n| self.low(*n) == "end").unwrap_or(to);
                    let mut at = n + 1;
                    self.type_words(at, at + 1);
                    while at < end {
                        let line = (at..end).find(|n| self.sign(*n, ";")).unwrap_or(end);
                        if let Some(is) = (at..line).find(|n| self.sign(*n, ":")) {
                            self.type_words(is, line);
                        }
                        at = line + 1;
                    }
                    end + 1 + usize::from(self.sign(end + 1, ";"))
                }
                _ => self.item(n, head, &kind, to),
            };
            n = next.max(n + 1);
        }
    }

    fn constants(&mut self, mut n: usize, to: usize) -> usize {
        while n < to && !self.said(n).is_empty() && (self.sign(n + 1, "=") || self.sign(n + 1, ":=")) {
            let end = self.head_end(n, to);
            self.values(n + 2, end, false);
            if !self.refuse(n) {
                self.told.push(Told { line: self.pieces[n].line, written: self.said(n).to_owned(), sort: Sort::Value, of: String::new() });
                self.value(n);
            }
            n = end + 1;
        }
        n
    }

    fn types(&mut self, mut n: usize, to: usize) -> usize {
        while n < to && !self.said(n).is_empty() && self.sign(n + 1, "=") {
            // `(Dawn, Dusk, ;`: somebody is typing in it
            let end = (n..to).find(|n| self.sign(*n, ";")).unwrap_or(to);
            let name = self.said(n).to_owned();
            if !self.refuse(n) {
                self.told.push(Told { line: self.pieces[n].line, written: name.clone(), sort: Sort::Type, of: String::new() });
            }
            self.type_words(n, n + 1);
            if self.sign(n + 2, "(") {
                for n in n + 3..end {
                    if !self.said(n).is_empty() && !self.refuse(n) {
                        self.told.push(Told { line: self.pieces[n].line, written: self.said(n).to_owned(), sort: Sort::Value, of: name.clone() });
                        self.value(n);
                    }
                }
            } else {
                self.type_words(n + 2, end);
            }
            n = end + 1;
        }
        n
    }

    /// `procedure Pay; … end;`, `menu Camp; … end;`, `every 1 hour do …`
    fn item(&mut self, from: usize, head: usize, kind: &str, to: usize) -> usize {
        let extend = head > from;
        let name = snake(self.said(head + 1));
        let nameless = !has_name(kind);
        let code = matches!(kind, "procedure" | "function");
        // what stands in the game's own files under no name is the game's, and so is a block of the game
        let theirs = if nameless { self.known.wrote } else { !extend && self.known.blocks.iter().any(|(word, block)| word == kind && *block == name) && !self.names.is_some_and(|names| names.beside(kind, &name)) };
        let end = self.item_end(from, head, kind, to);
        if !extend && !nameless && !code && kind != "card" && !name.is_empty() {
            let like = self.low(head + 2) == "like";
            self.told.push(Told { line: self.pieces[head + 1].line, written: self.said(head + 1).to_owned(), sort: Sort::Thing { kind: kind.to_owned(), is: String::new(), theirs: None }, of: if like { String::new() } else { "whole".to_owned() } });
        }
        if theirs {
            return end;
        }
        if !extend && !self.things && self.names.is_some_and(|names| names.beside(kind, &name)) {
            self.put(head + 1, format!("{}{OWN}", self.said(head + 1)));
        }
        self.scopes.push(HashMap::new());
        self.hidden_before = self.hidden.len();
        self.given = self.names.filter(|_| extend && code && !self.things).and_then(|names| names.given.values().flatten().find(|(of, _)| *of == name)).map(|(_, given)| (self.said(head + 1), given.as_slice()));
        match kind {
            "on" | "every" => _ = self.happens(head, end),
            "card" => {
                // what it is made of are things by themselves
                let begin = (head..end).find(|n| self.low(*n) == "begin").unwrap_or(end);
                let made = (begin + 1..end).find(|n| self.low(*n) == "self" && (self.sign(n + 1, ";") || self.low(n + 1) == "like") && !self.said(n - 1).is_empty());
                self.makes.push((name, made.map_or(String::new(), |n| snake(self.said(n - 1)))));
                self.items(begin + 1, end);
            }
            _ if code => {
                let mut at = self.params(head + 2, end);
                let head_end = self.head_end(at, end);
                self.type_words(at, head_end);
                at = head_end + 1;
                if self.low(at) == "var" {
                    at = self.variables(at + 1, end, false);
                }
                self.code(at, end);
            }
            "talk" => {
                let mut at = self.head_end(head + 2, end);
                self.values(head + 2, at, true);
                at += 1;
                if self.low(at) == "var" {
                    at = self.variables(at + 1, end, true);
                }
                self.code(at, end);
            }
            _ => {
                let at = self.head_end(head + 2, end);
                // `troop Guard like SwadianFootman;`, `string Hello := 'Hello';`
                if self.low(head + 2) == "like" {
                    if !self.things && snake(self.said(head + 3)) != name && self.names.is_some_and(|names| names.beside(kind, &snake(self.said(head + 3)))) {
                        self.put(head + 3, format!("{}{OWN}", self.said(head + 3)));
                    }
                } else {
                    self.values(head + 2, at, false);
                }
                self.card((at + 1).min(end), end);
            }
        }
        self.scopes.pop();
        self.given = None;
        end
    }

    /// Behind all that belongs to what begins at `from`.
    fn item_end(&self, from: usize, head: usize, kind: &str, to: usize) -> usize {
        let mut n = self.head_end(from, to);
        if matches!(kind, "on" | "every") {
            return if self.low(n) == "do" { self.statement_end(self.behind_vars(n + 1, to), to) } else { (n + 1).min(to) };
        }
        if self.sign(n, ";") {
            // `string Hello := 'Hello.';`
            if self.sign(head + 2, ":=") {
                return n + 1;
            }
            n += 1;
        }
        if self.low(n) == "var" && matches!(kind, "procedure" | "function" | "talk") {
            n = (n..to).find(|n| self.low(*n) == "begin").unwrap_or(to);
        }
        if self.low(n) == "begin" { self.block_end(n, to) } else { n }
    }

    /// `on agentHit(victim, damage) do …`, `every 3 seconds when … do …`: the piece behind it.
    fn happens(&mut self, n: usize, to: usize) -> usize {
        self.scopes.push(HashMap::new());
        let on = self.low(n) == "on";
        let mut at = n + 1 + usize::from(on);
        if on {
            at = self.params(at, to);
        }
        let end = self.head_end(at, to);
        self.values(at, end, true);
        let behind = if self.low(end) == "do" { self.statement_end(self.behind_vars(end + 1, to), to) } else { end + 1 };
        self.code((end + 1).min(behind), behind);
        self.scopes.pop();
        behind
    }

    fn begins(&self, n: usize) -> bool {
        n == 0 || self.sign(n - 1, ";") || self.sign(n - 1, ":") || matches!(self.low(n - 1).as_str(), "begin" | "do" | "then" | "else" | "repeat" | "end")
    }

    /// Lines of code, and what a talk or a menu has between them.
    fn code(&mut self, mut n: usize, to: usize) {
        let mut open = 0;
        // is it a `case` whose lines these are?
        let mut cases: Vec<bool> = Vec::new();
        while n < to {
            match &self.pieces[n].token {
                Token::Sign("(" | "[") => open += 1,
                Token::Sign(")" | "]") => open -= 1,
                Token::Text(said) if said.contains('{') => self.braces(n),
                Token::Word(said) => match self.low(n).as_str() {
                    "begin" => cases.push(false),
                    "case" => cases.push(true),
                    "end" => _ = cases.pop(),
                    "var" => {
                        if !self.said(n + 1).is_empty() && self.sign(n + 2, ":=") {
                            self.local(n + 1, true);
                            n += 2;
                            continue;
                        }
                        n = self.variables(n + 1, to, false).max(n + 1);
                        continue;
                    }
                    "for" | "list" if !self.said(n + 1).is_empty() && (self.sign(n + 2, ":=") || self.low(n + 2) == "in") => {
                        self.local(n + 1, false);
                        n += 2;
                        continue;
                    }
                    "goto" => n += 1,
                    // `questions:`, where a talk goes on
                    _ if self.sign(n + 1, ":") && self.begins(n) && cases.last() != Some(&true) => {}
                    _ if open > 0 && self.sign(n + 1, ":=") => {}
                    _ if self.sign(n + 1, "(") => self.before_bracket(n),
                    _ if said.starts_with('&') => {}
                    // `say 'Hello.';`
                    _ if self.begins(n) && self.pieces.get(n + 1).is_some_and(|next| matches!(next.token, Token::Text(_) | Token::Number(_) | Token::Word(_)) && !matches!(self.low(n + 1).as_str(), "end" | "else" | "until")) => {}
                    _ => self.value(n),
                },
                _ => {}
            }
            n += 1;
        }
    }

    /// What a card says, line by line: `level := 5;`, `option rest 'Rest.' do …;`, `button 'Go' at (5, 5) do …;`
    fn card(&mut self, mut n: usize, to: usize) {
        while n < to {
            let first = self.low(n);
            if matches!(first.as_str(), "" | "begin" | "end") {
                n += 1;
                continue;
            }
            if matches!(first.as_str(), "on" | "every") {
                n = self.happens(n, to).max(n + 1);
                continue;
            }
            if first == "var" {
                n = self.variables(n + 1, to, false).max(n + 1);
                continue;
            }
            let end = self.head_end(n, to);
            let given = (n..end).find(|n| [":=", "+=", "-="].iter().any(|sign| self.sign(*n, sign))).filter(|given| *given == n + 1 || self.sign(n + 1, "["));
            if let Some(given) = given {
                self.values(given + 1, end, false);
                n = end + 1;
                continue;
            }
            let mut at = n + 1;
            if matches!(first.as_str(), "option" | "step") && !self.said(at).is_empty() {
                at += 1;
            }
            let list = first == "list" && self.low(n + 2) == "in";
            if list {
                self.scopes.push(HashMap::new());
                self.values(n + 3, end, true);
                self.local(n + 1, false);
            } else {
                self.values(at.min(end), end, true);
            }
            n = match self.low(end).as_str() {
                "do" if list => {
                    let behind = self.statement_end(end + 1, to);
                    self.card(end + 1, behind);
                    behind
                }
                "do" => {
                    let behind = self.statement_end(end + 1, to);
                    self.code(end + 1, behind);
                    behind
                }
                "begin" => {
                    let behind = self.block_end(end, to);
                    self.card(end + 1, behind);
                    behind
                }
                _ => end + 1,
            };
            if list {
                self.scopes.pop();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pascal::Things;

    /// `home` and `reg1` are in the game's code, `prop` and `troop` are words of it, and it has three things.
    struct Small;

    impl Game for Small {
        fn begins(&self, word: &str) -> bool {
            matches!(word, "troop" | "menu" | "string" | "postfx_param" | "mission" | "begin")
        }
        fn means(&self, name: &str) -> Option<Means> {
            match name {
                "reg1" => Some(Means::Register),
                "home" => Some(Means::Variable),
                "names" | "prop" | "troop" | "order" => Some(Means::Other),
                _ => None,
            }
        }
        fn calls(&self, name: &str) -> bool {
            matches!(name, "weather" | "much")
        }
        fn is_head(&self, word: &str) -> bool {
            matches!(word, "troop" | "prop" | "string")
        }
        fn has_word(&self, word: &str) -> bool {
            word == "weather"
        }
        fn has(&self, kind: &str, name: &str) -> bool {
            matches!((kind, name), ("string", "hold") | ("postfx_param", "night" | "sunset") | ("troop", "borcha") | ("procedure", "pay" | "walk"))
        }
        fn wrote(&self, file: &Path) -> bool {
            !file.starts_with("mine")
        }
        fn wrote_nameless(&self, file: &Path) -> bool {
            file.starts_with("talks")
        }
    }

    fn things() -> Things {
        let mut things = Things::default();
        for (kind, name) in [("string", "hold"), ("postfx_param", "night"), ("postfx_param", "sunset"), ("troop", "borcha")] {
            things.add(kind, name);
        }
        things
    }

    const GAMES: &str = "postfxParam Night;\nbegin\n  bloom := 1;\nend;\n\nprocedure Pay(prop);\nbegin\n  home := prop;\n  Message(Hold);\nend;\n";

    fn lay(files: &[(&str, &str)]) -> Vec<Result<Laid, String>> {
        let files: Vec<(&Path, &str)> = files.iter().map(|(file, text)| (Path::new(*file), *text)).collect();
        let (_, read) = Front::read_all(&files, &things(), &Small);
        read.into_iter().zip(&files).map(|(laid, (file, _))| laid.map_err(|wrong| wrong.said(file))).collect()
    }

    /// What becomes of the mod's file when the game's stand beside it.
    fn mine(text: &str) -> String {
        lay(&[("functions/pay.uw", GAMES), ("mine/a.uw", text)]).remove(1).unwrap().text
    }

    #[test]
    fn a_mod_may_call_its_things_what_it_likes() {
        let text = mine("var\n  names: array[1..5] of Troop;\n  weather: integer;\n  coins: integer;\n\ntype\n  Orders = (Hold, Charge);\n\npostfxParam Night like Sunset;\nbegin\nend;\n\nprocedure Give(prop: Orders; troop: Troop);\nbegin\n  names[1] := troop;\n  coins := prop;\n  weather := Hold;\n  if prop = Charge then Message('{names[1]} {troop} {prop?a:b}');\nend;\n");
        for line in [
            "const Hold__own = 0; const Charge = 1;",
            "postfxParam Night__own like Sunset;",
            "procedure Give(prop__own: integer; troop__own: Troop);",
            "  names__own[1] := troop__own;",
            "  coins := prop__own;",
            "  weather__own := Hold__own;",
            "  if prop__own = Charge then Message('{names__own[1]} {troop__own} {prop__own?a:b}');",
        ] {
            assert!(text.contains(line), "{line}\n{text}");
        }
    }

    #[test]
    fn the_games_own_is_still_reached() {
        let text = mine("var\n  home: Town;\n  weather: integer;\n\ntype\n  Orders = (Hold, Charge);\n\nprocedure Go;\nbegin\n  home := game.home;\n  weather := game.weather;\n  Message(String.Hold);\n  Message('{home} {game.home}');\n  Pay(home := 5, prop := 2);\n  Borcha.home := reg1;\nend;\n");
        for line in ["  home__own := home;", "  weather__own := game.weather;", "  Message(String.Hold);", "  Message('{home__own} {home}');", "  Pay(home := 5, prop := 2);", "  Borcha.home := reg1;"] {
            assert!(text.contains(line), "{line}\n{text}");
        }
    }

    #[test]
    fn what_the_games_files_mean_does_not_change() {
        let own = "var\n  home: Town;\n\ntype\n  Orders = (Hold, Charge);\n\nextend procedure Pay;\nbegin\n  home := none;\nend;\n\ntroop Sunset;\nbegin\n  level := Hold;\nend;\n";
        let talk = "talk start;\nbegin\n  when home = 1;\nend;\n";
        let mixed = "every 1 hour do\n  home := none;\n\nprocedure Walk(home);\nbegin\n  Pay(home, Hold);\nend;\n";
        let read = lay(&[("functions/pay.uw", GAMES), ("talks/a.uw", talk), ("functions/walk.uw", mixed), ("mine/a.uw", own)]);
        assert_eq!((read[0].as_ref().unwrap().text.as_str(), read[1].as_ref().unwrap().text.as_str()), (GAMES, talk));
        // the modder's own event in a file of the game, and the block of the game behind it
        assert_eq!(read[2].as_ref().unwrap().text, mixed.replacen("home", "home__own", 1));
        assert!(read[3].as_ref().unwrap().text.contains("extend procedure Pay;\nbegin\n  home__own := none;"));
    }

    #[test]
    fn two_of_the_mods_own_still_clash() {
        let also = |files: &[(&str, &str)]| -> Vec<String> { lay(files).into_iter().flat_map(|laid| laid.unwrap().also).map(|error| error.to_string()).collect() };
        let two = also(&[("mine/a.uw", "var\n  home: Town;\n"), ("mine/b.uw", "\nconst home = 5;\n")]);
        assert_eq!(two, ["line 2: there are two `home`: the first stands in a.uw, line 2; give one of them another name"]);
        let one = also(&[("mine/a.uw", "type\n  Bill = (Free, Paid);\n  Seat = (Taken, Free);\n")]);
        assert_eq!(one, ["line 3: there are two `Free`: the first stands in line 2; give one of them another name"]);
    }

    #[test]
    fn a_value_inside_a_choice_of_a_text_is_the_mods_too() {
        let text = mine("var\n  home: Town;\n  prop: integer;\n\nprocedure Go;\nbegin\n  Message('{home?at {home.name}:no {prop}} {prop?{sir/madam}:{home}}');\nend;\n");
        assert!(text.contains("'{home__own?at {home__own.name}:no {prop__own}} {prop__own?{sir/madam}:{home__own}}'"), "{text}");
    }

    #[test]
    fn a_procedure_called_like_a_record_of_the_games_is_the_mods() {
        let text = mine("var\n  home: Town;\n\npostfxParam Night like Sunset;\nbegin\nend;\n\nprocedure Night;\nbegin\n  home := none;\nend;\n");
        assert!(text.contains("  home__own := none;"), "{text}");
        // the game's own is that also beside it, where it was moved to
        let moved = lay(&[("mine/a.uw", "var\n  home: Town;\n\npostfxParam Night;\nbegin\n  bloom := home;\nend;\n\nprocedure Night;\nbegin\n  home := none;\nend;\n")]).remove(0).unwrap().text;
        assert!(moved.contains("  bloom := home;") && moved.contains("  home__own := none;"), "{moved}");
    }

    #[test]
    fn a_big_letter_tells_a_kind_and_a_thing_from_a_parameter() {
        let text = mine("type\n  Hold = (Poor, Good);\n\nprocedure Tell(hold: Hold);\nbegin\n  Message('{Hold[hold]} {hold}');\n  hold := Hold(1);\n  Tell(Hold(hold));\n  for each in Hold do Tell(each);\nend;\n");
        for line in ["Tell(hold: integer);", "  Message('{HoldNames__ownAt(hold)} {hold}');", "  hold := (1);", "  Tell((hold));", "  for each in 0..2 do"] {
            assert!(text.contains(line), "{line}\n{text}");
        }
        let text = mine("troop Night like Borcha;\nbegin\nend;\n\nprocedure Tell(night: Troop);\nbegin\n  Message('{Night.name} {night.name}');\n  Meet(Night, night);\nend;\n");
        assert!(text.contains("'{troop.Night.name} {night.name}'") && text.contains("Meet(troop.Night, night);"), "{text}");
    }

    #[test]
    fn what_a_procedure_of_the_games_is_given_is_not_hidden_silently() {
        let games = "procedure Walk(much, prop);\nbegin\n  home := much;\nend;\n";
        let own = "var\n  much: integer;\n  prop: integer;\n\nextend procedure Walk;\nbegin\n  Message('a {much}');\n  much := local.much;\nend;\n\nextend procedure Walk;\nbegin\n  much := game.much;\nend;\n\nextend procedure Walk;\nvar\n  prop: integer;\nbegin\n  prop := 1;\nend;\n\nprocedure Go;\nbegin\n  much := 2;\nend;\n";
        let laid = lay(&[("functions/walk.uw", games), ("mine/a.uw", own)]).remove(1).unwrap();
        let said = |all: &[Error]| all.iter().map(Error::to_string).collect::<Vec<_>>();
        let note = "`much` here is your own; what `Walk` is given is `local.much`";
        assert_eq!(said(&laid.notes), [format!("line 7: {note}"), format!("line 13: {note}")]);
        assert_eq!(said(&laid.also), ["line 13: `game` has no `much` that can stand here; what `Walk` is given is `local.much`"]);
        // the same where nothing of the mod's hides it
        let laid = lay(&[("functions/walk.uw", games), ("mine/a.uw", "extend procedure Walk;\nbegin\n  Message(game.much, game.weather, much);\nend;\n")]).remove(1).unwrap();
        assert_eq!((said(&laid.notes), laid.also.len()), (vec![], 1));
        assert!(laid.text.contains("game.weather, much"), "{laid:?}");
    }

    #[test]
    fn what_is_half_written_gives_no_names_away() {
        for half in ["type Sky = (Dawn, ;\n", "const least = [1, \n", "var most: array[1..\n"] {
            let read = lay(&[("mine/a.uw", &format!("{half}const helpers = [Borcha, Borcha];\nvar home: Town;\n"))]).remove(0);
            assert!(!format!("{read:?}").contains("Borcha__own"), "{read:?}");
        }
    }

    #[test]
    fn a_quest_that_is_called_like_a_text_is_a_new_one() {
        let laid = lay(&[("mine/a.uw", "quest Hold;\nbegin\n  name := 'Hold on';\n  days := 5;\nend;\n\nprocedure Go;\nbegin\n  Hold.start;\nend;\n")]).remove(0).unwrap();
        assert!(laid.text.contains("  quest.Hold.start;") && laid.made[0].text.contains("if not quest.Hold.active then"), "{laid:?}");
    }

    #[test]
    fn what_comes_back_from_a_procedure_is_no_name() {
        let text = "procedure Halves(all: integer; var a, b: integer);\nbegin\n  a := all div 2;\nend;\n";
        assert!(lay(&[("mine/a.uw", text)]).remove(0).is_ok());
    }

    #[test]
    fn a_word_of_the_language_is_no_name() {
        let wrong = |text: &str| lay(&[("mine/a.uw", text)]).remove(0).unwrap_err();
        assert!(wrong("var\n  begin: integer;\n").contains("line 2: `begin` is a word of the language, which nothing can be called; pick another name: `myBegin`"));
        assert!(wrong("type\n  Sky = (Clear, End);\n").contains("`MyEnd`"));
        assert!(wrong("procedure Go(if: integer);\nbegin\nend;\n").contains("`myIf`"));
    }

    #[test]
    fn a_thing_of_another_kind_is_said_with_it() {
        let text = mine("troop Night;\nbegin\n  level := 5;\nend;\n\nprocedure Go;\nbegin\n  Meet(Night);\n  Look(PostfxParam.Night);\nend;\n");
        assert!(text.contains("troop Night;") && text.contains("  Meet(troop.Night);\n  Look(PostfxParam.Night);"), "{text}");
        // the game's was taken out of its place: this one stands for it
        let moved = lay(&[("mine/a.uw", "postfxParam Night;\nbegin\n  bloom := 2;\nend;\n")]).remove(0).unwrap();
        assert!(moved.text.starts_with("postfxParam Night;") && moved.notes.is_empty());
        let beside = lay(&[("functions/pay.uw", GAMES), ("mine/a.uw", "postfxParam Night;\nbegin\n  bloom := 2;\nend;\n")]).remove(1).unwrap();
        assert!(beside.text.starts_with("postfxParam Night__own;") && beside.notes[0].message.contains("write `extend postfxParam Night;`"), "{beside:?}");
    }

    #[test]
    fn a_kind_of_card_may_say_what_it_has_when_nothing_is_said() {
        let text = mine("card Post(order := 3);\nbegin\n  troop Self like Borcha;\n  begin\n    level := Self.order;\n  end;\nend;\n\npost Night;\nbegin\nend;\n\nprocedure Go;\nbegin\n  Meet(Night);\nend;\n\nscreen Sunset;\nbegin\n  label 'x' at (1, 1);\nend;\n\nprocedure Show;\nbegin\n  Sunset.start;\nend;\n");
        assert!(text.contains("  Meet(troop.Night);") && text.contains("  presentation.Sunset.start;"), "{text}");
    }

    #[test]
    fn nothing_else_gets_another_name() {
        let text = "var\n  coins: integer;\n\ncard Guard(level, gold := 2);\nbegin\n  troop Self;\n  begin\n    level := Self.level;\n  end;\nend;\n\nguard RedJack;\nbegin\n  level := 3;\n  gold := 2;\nend;\n\nprocedure Go(town: Town);\nbegin\n  for i := 1 to 3 do coins += i;\nend;\n";
        let (with, without) = (mine(text), mine(&text.replace("coins", "other")));
        assert!(!with.contains(OWN) && with.replace("coins", "other") == without, "{with}");
    }

    #[test]
    fn what_is_typed_later_is_known_in_the_other_files() {
        let (a, b) = (Path::new("mine/a.uw"), Path::new("mine/b.uw"));
        let uses = "procedure Go;\nbegin\n  home := none;\nend;\n";
        let (mut front, _) = Front::read_all(&[(a, "\n"), (b, uses)], &things(), &Small);
        assert_eq!(front.lay(b, uses).unwrap().text, uses);
        let own = "var\n  home: Town;\n";
        front.learn_again(a, own, &[(b, uses)], &things(), &Small);
        assert_eq!(front.lay(b, uses).unwrap().text, uses.replace("home", "home__own"));
        front.learn_again(a, "\n", &[(b, uses)], &things(), &Small);
        assert_eq!(front.lay(b, uses).unwrap().text, uses);
    }
}
