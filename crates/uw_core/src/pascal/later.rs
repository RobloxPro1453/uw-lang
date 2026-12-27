//! What happens later: `after 3 days do …`, `after 2 seconds do …`, and `wait 3 seconds;` between two lines.
//!
//! The game has no such thing: whatever runs, runs to its end at once. So what comes later becomes a procedure of its
//! own, and a row of 32 places remembers when it is due, together with the values it needs, as they are at the moment
//! it is said. The rows are lists of the mod, kept in the save; an event of the map looks at them each hour, one of the
//! fight each frame.
//!
//! `wait` is the same with all that stands behind it, also behind the `if` or around the loop it stands in: each turn
//! of a loop begins the next one (`Steps`).
//!
//! What is made stands behind the last line of the file. `//{at 12}` there says which line the next one comes from
//! ([`origin`]).

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::path::{Path, PathBuf};

use super::cards::{is, past_end, pieces, word, Piece};
use super::front::{Front, Knows, Laid, Reading, Said, Wrong};
use super::quests::{low, one_line, wrong};
use super::token::{camel, snake, Error, Token};

/// So many of one place may wait at the same time.
pub const MOST: usize = 32;
/// The line behind it comes from this line of the file.
const AT: &str = "//{at ";

/// The missions each file tells: what a procedure waits for is looked at in all of them.
#[derive(Debug, Clone, Default)]
pub struct Later {
    /// `true`: a file takes this one out of the game
    missions: BTreeMap<PathBuf, Vec<(String, bool)>>,
}

impl Knows for Later {
    fn told_by(&self, file: &Path) -> Vec<Said> {
        let Some(missions) = self.missions.get(file) else { return Vec::new() };
        // each file that says one of the two words is written with these in it
        let all = format!("{missions:?}");
        ["wait", "after"].map(|word| Said { name: word.to_owned(), all: all.clone(), elsewhere: true }).into()
    }
}

/// For a line of a text with such lines in it the one the modder wrote; the others stay as they are.
pub(super) fn origin(text: &str) -> Option<Vec<usize>> {
    if !text.contains(AT) {
        return None;
    }
    let mut next = 1;
    let lines = text.lines().map(|line| {
        let here = next;
        next = match line.strip_prefix(AT).and_then(|rest| rest.strip_suffix('}')?.parse().ok()) {
            Some(at) => at,
            None => next + 1,
        };
        here
    });
    Some(lines.collect())
}

/// Has the text a statement that begins with one of the two? Most files have none.
fn has_any(text: &str) -> bool {
    text.lines().any(|line| {
        let words = line.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'));
        words.into_iter().any(|word| word.eq_ignore_ascii_case("wait") || word.eq_ignore_ascii_case("after"))
    })
}

pub(super) fn learn(front: &mut Front, reading: &Reading, laid: &Laid) -> Result<(), Error> {
    let told = |line: &str| {
        let mut words = line.split_ascii_whitespace();
        let first = words.next()?.to_ascii_lowercase();
        // `remove mission CameraTest;`, as the step before this one has it
        let gone = first == "extend" && line.contains(&format!("{} := 1", super::change::REMOVE));
        words.next().filter(|_| gone).or(Some(&first)).filter(|word| word.eq_ignore_ascii_case("mission"))?;
        let name = if gone { words.next()? } else { line.split_ascii_whitespace().nth(1)? }.strip_suffix(';')?;
        name.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_').then(|| (name.to_owned(), gone))
    };
    let missions: Vec<(String, bool)> = laid.text.lines().filter_map(told).collect();
    match missions.is_empty() {
        true => drop(front.later.missions.remove(reading.file)),
        false => drop(front.later.missions.insert(reading.file.to_owned(), missions)),
    }
    Ok(())
}

pub(super) fn lay(front: &Front, file: &Path, laid: &mut Laid) -> Result<(), Wrong> {
    if !has_any(&laid.text) {
        return Ok(());
    }
    let missions = || {
        let told = || front.later.missions.values().flatten();
        let gone: BTreeSet<String> = told().filter(|(_, gone)| *gone).map(|(name, _)| snake(name)).collect();
        let theirs = front.cards.of_kind("mission").map(|name| camel(name, true));
        let mine = told().filter(|(_, gone)| !gone).map(|(name, _)| name.clone());
        theirs.chain(mine).filter(|name| !gone.contains(&snake(name))).collect::<BTreeSet<String>>()
    };
    let stem: String = file.file_stem().and_then(|stem| stem.to_str()).unwrap_or_default().chars().filter(char::is_ascii_alphanumeric).collect();
    let pieces = pieces(&laid.text, 0, 1);
    let mut taking = Taking { lists: &front.options, text: &laid.text, pieces: &pieces, stem: camel(&snake(&stem), true), edits: Vec::new(), made: Vec::new(), rows: Vec::new(), known: BTreeMap::new(), unset: BTreeSet::new(), base: String::new(), many: 0, time: Time::Any };
    let error = taking.items().err();
    let Taking { mut edits, made, rows, .. } = taking;
    if !edits.is_empty() {
        let line_of = laid.text.matches('\n').count();
        edits.sort_by_key(|(at, _)| at.start);
        let (mut out, mut at) = (String::with_capacity(laid.text.len() * 2), 0);
        for (range, new) in edits {
            out.push_str(&laid.text[at..range.start]);
            out.push_str(&new);
            // what follows it stays on its line
            let gone = laid.text[range.clone()].matches('\n').count();
            out.push_str(&"\n".repeat(gone.saturating_sub(new.matches('\n').count())));
            at = range.end;
        }
        out.push_str(&laid.text[at..]);
        debug_assert_eq!(out.matches('\n').count(), line_of);
        let wrong = finish(&mut out, &made, &rows, &missions);
        laid.text = out;
        return error.or(wrong).map_or(Ok(()), |error| Err(error.into()));
    }
    error.map_or(Ok(()), |error| Err(error.into()))
}

/// Where the code stands that something is said in.
#[derive(Debug, Clone, PartialEq)]
enum Time {
    /// in this mission
    Fight(String),
    /// on the map, where no seconds pass
    Map,
    /// a procedure, a talk, an item: whoever calls it
    Any,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Unit {
    Seconds,
    Hours,
}

/// A statement; the ranges count pieces.
enum Stmt {
    /// with its `;`
    Plain(Range<usize>),
    Block(Vec<Stmt>, Range<usize>),
    If { cond: Range<usize>, then: Box<Stmt>, other: Option<Box<Stmt>>, all: Range<usize> },
    /// `while … do`, `for … do`
    Loop { head: Range<usize>, body: Box<Stmt>, all: Range<usize> },
    Repeat { body: Vec<Stmt>, until: Range<usize>, all: Range<usize> },
    /// the word of the case and what is looked at; each label with its `:`
    Case { head: Range<usize>, arms: Vec<(Range<usize>, Stmt)>, other: Option<Vec<Stmt>>, all: Range<usize> },
    After { much: Range<usize>, unit: Unit, by: i64, body: Box<Stmt>, all: Range<usize> },
    Wait { much: Range<usize>, unit: Unit, by: i64, all: Range<usize> },
    /// `on … do`, `every … do`, `option … do`: the body runs when something happens
    When { body: Box<Stmt>, all: Range<usize> },
}

impl Stmt {
    fn all(&self) -> Range<usize> {
        match self {
            Stmt::Plain(all) | Stmt::Block(_, all) => all.clone(),
            Stmt::If { all, .. } | Stmt::Loop { all, .. } | Stmt::Repeat { all, .. } | Stmt::Case { all, .. } | Stmt::After { all, .. } | Stmt::Wait { all, .. } | Stmt::When { all, .. } => all.clone(),
        }
    }

    fn inside(&self) -> Vec<&Stmt> {
        match self {
            Stmt::Plain(_) | Stmt::Wait { .. } => Vec::new(),
            Stmt::Block(body, _) | Stmt::Repeat { body, .. } => body.iter().collect(),
            Stmt::If { then, other, .. } => std::iter::once(&**then).chain(other.as_deref()).collect(),
            Stmt::Loop { body, .. } | Stmt::After { body, .. } | Stmt::When { body, .. } => vec![body],
            Stmt::Case { arms, other, .. } => arms.iter().map(|(_, arm)| arm).chain(other.iter().flatten()).collect(),
        }
    }

    /// Does a `wait` stop it on its way?
    fn waits(&self) -> bool {
        matches!(self, Stmt::Wait { .. }) || !matches!(self, Stmt::After { .. } | Stmt::When { .. }) && self.inside().into_iter().any(Stmt::waits)
    }
}

/// A line that is made, and the line it comes from.
type Line = (String, usize);

/// A procedure that is made.
struct Proc {
    name: String,
    body: Vec<Line>,
    /// what is given a value in it before all else, which nobody has to hand over
    own: BTreeSet<String>,
    /// variables nobody gave a value yet
    unset: BTreeSet<String>,
    /// the variables it may use, with what they are
    known: BTreeMap<String, Option<String>>,
}

/// What waits in one place.
struct Row {
    name: String,
    unit: Unit,
    time: Time,
    line: usize,
}

struct Taking<'t> {
    /// the lists other files tell
    lists: &'t super::options::Options,
    text: &'t str,
    pieces: &'t [Piece],
    stem: String,
    edits: Vec<(Range<usize>, String)>,
    made: Vec<Proc>,
    rows: Vec<Row>,
    /// the variables of the code that is read now, by name, as they are in `snake`; `None`: nobody says what it is
    known: BTreeMap<String, Option<String>>,
    /// those of them that have no value yet where the first one waits
    unset: BTreeSet<String>,
    /// what the procedures made of it are called
    base: String,
    many: usize,
    time: Time,
}

/// Where the rest goes when a part of it is done: code that is put there.
#[derive(Clone, Default)]
struct Way {
    then: Vec<Line>,
    /// what `break` and `continue` do in a loop that waits
    out: Option<(Vec<Line>, Vec<Line>)>,
}

/// A call whose values are not known yet.
fn call(name: &str) -> String {
    format!("\u{1}{name}\u{2}")
}

fn times(word: &str) -> Option<(Unit, i64)> {
    Some(match word.strip_suffix('s').unwrap_or(word) {
        "second" => (Unit::Seconds, 1000),
        "minute" => (Unit::Seconds, 60_000),
        "hour" => (Unit::Hours, 1),
        "day" => (Unit::Hours, 24),
        "week" => (Unit::Hours, 24 * 7),
        _ => return None,
    })
}

impl Taking<'_> {
    fn low(&self, n: usize) -> String {
        low(self.pieces.get(n))
    }

    fn line(&self, n: usize) -> usize {
        self.pieces.get(n).or(self.pieces.last()).map_or(1, |piece| piece.line)
    }

    /// Each thing of the file by itself: a mistake in one leaves it as it is and does not keep the others.
    fn items(&mut self) -> Result<(), Error> {
        let mut wrong = None;
        let mut n = 0;
        while n < self.pieces.len() {
            let start = self.pieces[n].at.start;
            let first = start == 0 || self.text[..start].ends_with('\n');
            if !first || word(&self.pieces[n]).is_none() {
                n += 1;
                continue;
            }
            // up to the next thing that begins a line
            let end = (n + 1..self.pieces.len()).find(|n| self.text[..self.pieces[*n].at.start].ends_with('\n') && !matches!(self.low(*n).as_str(), "begin" | "end" | "var") && word(&self.pieces[*n]).is_some()).unwrap_or(self.pieces.len());
            if (n..end).any(|n| self.begins(n).is_some()) {
                let had = (self.edits.len(), self.made.len(), self.rows.len());
                if let Err(error) = self.item(n, end) {
                    self.edits.truncate(had.0);
                    self.made.truncate(had.1);
                    self.rows.truncate(had.2);
                    wrong.get_or_insert(error);
                }
            }
            n = end;
        }
        wrong.map_or(Ok(()), Err)
    }

    /// `after` or `wait` where a statement begins.
    fn begins(&self, n: usize) -> Option<&'static str> {
        let said = match self.low(n).as_str() {
            "after" => "after",
            "wait" => "wait",
            _ => return None,
        };
        let next = self.pieces.get(n + 1)?;
        let before = n.checked_sub(1).and_then(|n| self.pieces.get(n));
        let starts = is(before, ";") || is(before, ":") || matches!(low(before).as_str(), "do" | "then" | "else" | "begin" | "repeat" | "of");
        // `extend procedure X after;`, or a variable of that name
        (starts && !["(", ".", ":=", ";", "[", ":"].iter().any(|sign| is(Some(next), sign))).then_some(said)
    }

    fn item(&mut self, from: usize, end: usize) -> Result<(), Error> {
        let extends = usize::from(matches!(self.low(from).as_str(), "extend"));
        let kind = self.low(from + extends);
        let site = (from..end).find(|n| self.begins(*n).is_some()).unwrap_or(from);
        let named = |n: usize| self.pieces.get(n).and_then(word).map(|name| camel(&snake(name), true));
        let name = named(from + extends + 1).unwrap_or_default();
        self.time = match kind.as_str() {
            "mission" => Time::Fight(name.clone()),
            "every" | "on" | "menu" | "party" | "quest" => Time::Map,
            _ => Time::Any,
        };
        if kind == "card" {
            return wrong(self.line(site), format!("`{}` cannot stand in a kind of card; put it in a procedure and call that", self.low(site)));
        }
        self.known = self.variables(from, end)?;
        self.unset = self.known.keys().filter(|name| self.is_unset(name, from, site)).cloned().collect();
        self.many = 0;
        self.base = match kind.as_str() {
            "every" | "on" => format!("{}Event", self.stem),
            _ => format!("{}{name}", self.stem),
        };
        let mut n = from;
        if matches!(kind.as_str(), "procedure" | "function") {
            return self.procedure(from + extends, end);
        }
        // the event or the card is read like a statement
        if !matches!(kind.as_str(), "every" | "on") {
            n = (from..end).find(|n| self.low(*n) == "begin").unwrap_or(end);
        }
        while n < end {
            let (stmt, next) = self.stmt(n, end);
            self.places(&stmt)?;
            n = next.max(n + 1);
        }
        Ok(())
    }

    /// The code of a procedure, and of those in it.
    fn procedure(&mut self, from: usize, end: usize) -> Result<(), Error> {
        let answers = self.low(from) == "function";
        let mut n = from + 1;
        while n < end && self.low(n) != "begin" {
            if matches!(self.low(n).as_str(), "procedure" | "function") {
                let past = self.past_procedure(n, end);
                self.procedure(n, past)?;
                n = past;
            } else {
                n += 1;
            }
        }
        if n >= end {
            return Ok(());
        }
        let (stmt, _) = self.stmt(n, end);
        if answers && stmt.waits() {
            let at = (n..end).find(|n| self.begins(*n) == Some("wait")).unwrap_or(n);
            return wrong(self.line(at), "a function has to answer at once and cannot `wait`; let a procedure wait, or do the rest with `after 2 seconds do`");
        }
        self.code(&stmt)
    }

    fn past_procedure(&self, from: usize, end: usize) -> usize {
        let mut n = from + 1;
        while n < end && self.low(n) != "begin" {
            n = if matches!(self.low(n).as_str(), "procedure" | "function") { self.past_procedure(n, end) } else { n + 1 };
        }
        past_end(self.pieces, n).map_or(end, |past| (past + usize::from(is(self.pieces.get(past), ";"))).min(end))
    }

    /// Everything that is a variable between the two, and what it is.
    fn variables(&self, from: usize, end: usize) -> Result<BTreeMap<String, Option<String>>, Error> {
        let mut out = BTreeMap::new();
        // `a, b: integer`; where it ends
        let told = |mut n: usize, out: &mut BTreeMap<String, Option<String>>| -> Option<usize> {
            let mut names = Vec::new();
            loop {
                names.push(snake(self.pieces.get(n).and_then(word)?));
                n += 1;
                if !is(self.pieces.get(n), ",") {
                    break;
                }
                n += 1;
            }
            if !is(self.pieces.get(n), ":") {
                return None;
            }
            let kind = self.pieces.get(n + 1).and_then(word).map(str::to_owned);
            names.into_iter().for_each(|name| drop(out.insert(name, kind.clone())));
            Some(n + 2)
        };
        let mut n = from;
        while n < end {
            match self.low(n).as_str() {
                "procedure" | "function" if is(self.pieces.get(n + 2), "(") => {
                    n += 3;
                    while n < end && !is(self.pieces.get(n), ")") {
                        n += usize::from(matches!(self.low(n).as_str(), "var" | "const" | "out"));
                        let past = told(n, &mut out).unwrap_or(n + 1);
                        n = (past..end).find(|n| is(self.pieces.get(*n), ";") || is(self.pieces.get(*n), ")")).unwrap_or(end);
                        n += usize::from(is(self.pieces.get(n), ";"));
                    }
                }
                "var" => {
                    n += 1;
                    while let Some(past) = told(n, &mut out) {
                        n = (past..end).find(|n| is(self.pieces.get(*n), ";")).map_or(end, |n| n + 1);
                    }
                }
                "for" => {
                    let Some(name) = self.pieces.get(n + 1).and_then(word) else { n += 1; continue };
                    if is(self.pieces.get(n + 2), ":=") {
                        out.entry(snake(name)).or_insert(Some("integer".to_owned()));
                    } else {
                        let kind = goes_over(self.pieces, n + 3).or_else(|| self.lists.kind(self.pieces.get(n + 3)?));
                        out.entry(snake(name)).or_insert(kind);
                    }
                    n += 2;
                }
                "on" if is(self.pieces.get(n + 2), "(") => {
                    let kinds = given(&self.low_name(n + 1));
                    let mut nth = 0;
                    n += 3;
                    while n < end && !is(self.pieces.get(n), ")") {
                        if let Some(name) = self.pieces.get(n).and_then(word) {
                            let name = snake(name);
                            let kind = kinds.get(nth).cloned().or_else(|| crate::native::words::kind_of_name(&name).map(str::to_owned));
                            out.insert(name, kind);
                            nth += 1;
                        }
                        n += 1;
                    }
                }
                _ => n += 1,
            }
        }
        Ok(out)
    }

    /// `var answer: integer;`, and nothing more said of it before the first one waits.
    fn is_unset(&self, name: &str, from: usize, site: usize) -> bool {
        let mut said = (from..site).filter(|n| self.low_name(*n) == name && !is(n.checked_sub(1).and_then(|n| self.pieces.get(n)), "."));
        let (Some(first), None) = (said.next(), said.next()) else { return false };
        // not one a procedure is given, a loop goes over or an event hands over
        let Some(head) = (from..first).rev().find(|n| !is(self.pieces.get(*n), ",") && !(word(&self.pieces[*n]).is_some() && self.low(*n) != "var" && (is(self.pieces.get(n + 1), ",") || is(self.pieces.get(n + 1), ":")))) else { return false };
        let colon = self.find(first, site, &[], &[":", ")"]);
        (self.low(head) == "var" || is(self.pieces.get(head), ";")) && !matches!(self.low(from).as_str(), "on") && colon.is_some_and(|colon| is(self.pieces.get(colon + 2), ";")) && (from..first).any(|n| self.low(n) == "var")
    }

    fn low_name(&self, n: usize) -> String {
        self.pieces.get(n).and_then(word).map(snake).unwrap_or_default()
    }

    // ---- reading ----------------------------------------------------------------------------------------

    /// The first of these words from `n` on that stands in no bracket and no block.
    fn find(&self, n: usize, end: usize, words: &[&str], signs: &[&str]) -> Option<usize> {
        let mut depth = 0;
        for n in n..end {
            let piece = self.pieces.get(n);
            if depth == 0 && (words.contains(&low(piece).as_str()) || signs.iter().any(|sign| is(piece, sign))) {
                return Some(n);
            }
            depth += i32::from(is(piece, "(") || is(piece, "[")) - i32::from(is(piece, ")") || is(piece, "]"));
        }
        None
    }

    fn many(&self, mut n: usize, end: usize, stops: &[&str]) -> (Vec<Stmt>, usize) {
        let mut out = Vec::new();
        while n < end && !stops.contains(&self.low(n).as_str()) {
            if is(self.pieces.get(n), ";") {
                n += 1;
                continue;
            }
            let (stmt, next) = self.stmt(n, end);
            n = next.max(n + 1);
            out.push(stmt);
        }
        (out, n)
    }

    /// The statement at `n` and the piece behind it; its `;` is its own.
    fn stmt(&self, n: usize, end: usize) -> (Stmt, usize) {
        let past = |next: usize| if is(self.pieces.get(next), ";") && next < end { next + 1 } else { next };
        let plain = || {
            // nothing stands behind the last word
            if n >= end {
                return (Stmt::Plain(end..end), end);
            }
            let stop = self.find(n, end, &["end", "else", "until"], &[";"]).unwrap_or(end);
            let next = past(stop).max(n + 1);
            (Stmt::Plain(n..next), next)
        };
        match self.low(n).as_str() {
            "begin" => {
                let (body, stop) = self.many(n + 1, end, &["end"]);
                let next = past((stop + 1).min(end));
                (Stmt::Block(body, n..next), next)
            }
            "if" => {
                let Some(then) = self.find(n, end, &["then"], &[]) else { return plain() };
                let (first, mut next) = self.stmt(then + 1, end);
                let mut other = None;
                // `a; else` is what a person types too
                if self.low(next) == "else" && next < end {
                    let (stmt, past) = self.stmt(next + 1, end);
                    other = Some(Box::new(stmt));
                    next = past;
                }
                (Stmt::If { cond: n + 1..then, then: Box::new(first), other, all: n..next }, next)
            }
            "while" | "for" => {
                let Some(does) = self.find(n, end, &["do"], &[";"]).filter(|n| self.low(*n) == "do") else { return plain() };
                let (body, next) = self.stmt(does + 1, end);
                (Stmt::Loop { head: n..does, body: Box::new(body), all: n..next }, next)
            }
            "repeat" => {
                let (body, until) = self.many(n + 1, end, &["until"]);
                let stop = self.find(until, end, &["end", "else"], &[";"]).unwrap_or(end);
                let next = past(stop);
                (Stmt::Repeat { body, until: until + 1..stop, all: n..next }, next)
            }
            "case" => {
                let Some(of) = self.find(n, end, &["of"], &[]) else { return plain() };
                let (mut arms, mut other, mut at) = (Vec::new(), None, of + 1);
                while at < end && self.low(at) != "end" {
                    if self.low(at) == "else" {
                        let (body, stop) = self.many(at + 1, end, &["end"]);
                        other = Some(body);
                        at = stop;
                        break;
                    }
                    if is(self.pieces.get(at), ";") {
                        at += 1;
                        continue;
                    }
                    let Some(colon) = self.find(at, end, &["end"], &[":"]).filter(|n| is(self.pieces.get(*n), ":")) else { return plain() };
                    let (stmt, next) = self.stmt(colon + 1, end);
                    arms.push((at..colon + 1, stmt));
                    at = next;
                }
                let next = past((at + 1).min(end));
                (Stmt::Case { head: n..of + 1, arms, other, all: n..next }, next)
            }
            "after" | "wait" if self.begins(n).is_some() => {
                let unit = self.find(n + 1, end, &["second", "seconds", "minute", "minutes", "hour", "hours", "day", "days", "week", "weeks", "do", "end", "else"], &[";"]);
                let Some((at, (unit, by))) = unit.and_then(|at| Some((at, times(&self.low(at))?))) else { return plain() };
                if self.low(n) == "wait" {
                    let next = past(at + 1);
                    return (Stmt::Wait { much: n + 1..at, unit, by, all: n..next }, next);
                }
                if self.low(at + 1) != "do" {
                    return plain();
                }
                let (body, next) = self.stmt(at + 2, end);
                (Stmt::After { much: n + 1..at, unit, by, body: Box::new(body), all: n..next }, next)
            }
            // `on … do`, `option … do`, `reply … do`
            _ => match self.find(n, end, &["do", "end", "else", "until"], &[";"]).filter(|n| self.low(*n) == "do") {
                Some(does) => {
                    let (body, next) = self.stmt(does + 1, end);
                    (Stmt::When { body: Box::new(body), all: n..next }, next)
                }
                None => plain(),
            },
        }
    }

    // ---- writing ----------------------------------------------------------------------------------------

    /// The places of a card where code stands.
    fn places(&mut self, stmt: &Stmt) -> Result<(), Error> {
        match stmt {
            Stmt::When { body, .. } => self.code(body),
            Stmt::Block(body, _) => body.iter().try_for_each(|one| self.places(one)),
            // a trigger of a card whose head has no `do`
            Stmt::Plain(at) => self.is_whole(at),
            _ => self.code(stmt),
        }
    }

    /// A `wait` or an `after` that could not be read.
    fn is_whole(&self, at: &Range<usize>) -> Result<(), Error> {
        let Some(n) = at.clone().find(|n| self.begins(*n).is_some()) else { return Ok(()) };
        match self.begins(n) {
            Some("wait") => wrong(self.line(n), "say how long: `wait 3 seconds;`"),
            _ => wrong(self.line(n), "say when: `after 2 seconds do …` in a fight, `after 3 days do …` on the map"),
        }
    }

    /// Code that runs as one: a procedure's, or an event's.
    fn code(&mut self, stmt: &Stmt) -> Result<(), Error> {
        let body: Vec<&Stmt> = match stmt {
            Stmt::Block(body, _) => body.iter().collect(),
            one => vec![one],
        };
        for (n, one) in body.iter().enumerate() {
            if !one.waits() {
                self.stays(one)?;
                continue;
            }
            // from here on it goes in steps
            let from = one.all().start;
            let to = body.last().map_or(from, |last| last.all().end);
            let line = self.line(from);
            let name = self.name("Step");
            self.steps_of(&name, &body[n..], &Way::default(), line)?;
            if let Some(first) = self.made.last_mut() {
                first.unset.clone_from(&self.unset);
            }
            let range = self.pieces[from].at.start..self.pieces[to - 1].at.end;
            self.edits.push((range, format!("{};", call(&name))));
            break;
        }
        Ok(())
    }

    /// A statement that stays where it is, with the `after`s in it.
    fn stays(&mut self, stmt: &Stmt) -> Result<(), Error> {
        if let Stmt::Plain(at) = stmt {
            return self.is_whole(at);
        }
        if let Stmt::After { all, .. } = stmt {
            let new = self.after(stmt)?;
            self.edits.push((self.pieces[all.start].at.start..self.pieces[all.end - 1].at.end, new));
            return Ok(());
        }
        stmt.inside().into_iter().try_for_each(|one| self.stays(one))
    }

    fn name(&mut self, what: &str) -> String {
        self.many += 1;
        format!("{}{what}{}", self.base, self.many)
    }

    fn said(&self, at: &Range<usize>) -> String {
        one_line(self.text, &self.pieces[at.clone()])
    }

    /// Puts something in a row; its name.
    fn row(&mut self, unit: Unit, line: usize, what: &str, body: &[&Stmt], way: &Way) -> Result<String, Error> {
        if unit == Unit::Seconds && self.time == Time::Map {
            return wrong(line, format!("time stands still here; write `{}`", if what == "wait" { "after 3 hours do" } else { "after 3 hours do …" }));
        }
        let name = self.name("Later");
        self.steps_of(&name, body, way, line)?;
        self.rows.push(Row { name: name.clone(), unit, time: if unit == Unit::Hours { Time::Map } else { self.time.clone() }, line });
        Ok(name)
    }

    /// `after …` as the line that puts it in its row.
    fn after(&mut self, stmt: &Stmt) -> Result<String, Error> {
        let Stmt::After { much, unit, by, body, all } = stmt else { return Ok(String::new()) };
        let body: Vec<&Stmt> = match &**body {
            Stmt::Block(body, _) => body.iter().collect(),
            one => vec![one],
        };
        let line = self.line(all.start);
        let name = self.row(*unit, line, "after", &body, &Way::default())?;
        self.due(&name, much, *unit, *by, line)
    }

    fn due(&self, name: &str, much: &Range<usize>, unit: Unit, by: i64, line: usize) -> Result<String, Error> {
        if much.is_empty() {
            return wrong(line, "say how long: `wait 3 seconds;`, `after 2 days do …`");
        }
        let much = self.said(much);
        let much = match much.parse::<f64>() {
            Ok(number) if number <= 0.0 => return wrong(line, "that is no time at all; give a number above 0"),
            Ok(number) => format!("{}", ((number * by as f64).round() as i64).max(1)),
            Err(_) if by == 1 => format!("({much})"),
            Err(_) => format!("round(({much}) * {by})"),
        };
        Ok(format!("{};", call(&format!("{name}Add")).replace('\u{2}', &format!("\u{3}{} + {much}\u{2}", clock(unit)))))
    }

    /// Makes a procedure of these statements and what comes behind them.
    fn steps_of(&mut self, name: &str, body: &[&Stmt], way: &Way, line: usize) -> Result<(), Error> {
        let mut steps = Steps { lines: Vec::new(), own: BTreeSet::new() };
        self.steps(body, way, &mut steps)?;
        if steps.lines.is_empty() {
            steps.lines.push((String::new(), line));
        }
        self.made.push(Proc { name: name.to_owned(), body: steps.lines, own: steps.own, unset: BTreeSet::new(), known: self.known.clone() });
        Ok(())
    }

    /// Has it to be taken apart: does it wait, or leave a loop that does?
    fn is_apart(stmt: &Stmt, this: &Taking, way: &Way) -> bool {
        fn leaves(stmt: &Stmt, this: &Taking) -> bool {
            match stmt {
                Stmt::Plain(at) => matches!(this.low(at.start).as_str(), "break" | "continue") && (at.len() == 1 || is(this.pieces.get(at.start + 1), ";")),
                Stmt::Loop { .. } | Stmt::Repeat { .. } | Stmt::After { .. } | Stmt::When { .. } => false,
                one => one.inside().into_iter().any(|one| leaves(one, this)),
            }
        }
        stmt.waits() || way.out.is_some() && leaves(stmt, this)
    }

    fn steps(&mut self, body: &[&Stmt], way: &Way, out: &mut Steps) -> Result<(), Error> {
        for (n, one) in body.iter().enumerate() {
            let line = self.line(one.all().start);
            if !Taking::is_apart(one, self, way) {
                self.copy(one, out)?;
                continue;
            }
            if let (Stmt::Plain(at), Some((leave, again))) = (one, &way.out) {
                out.lines.extend(if self.low(at.start) == "break" { leave.clone() } else { again.clone() });
                return Ok(());
            }
            let rest = &body[n + 1..];
            if let Stmt::Wait { much, unit, by, .. } = one {
                if !rest.is_empty() || !way.then.is_empty() {
                    let name = self.row(*unit, line, "wait", rest, way)?;
                    out.lines.push((self.due(&name, much, *unit, *by, line)?, line));
                }
                return Ok(());
            }
            // what comes behind it is one call, whichever way it goes
            let then = match rest.first() {
                Some(first) => {
                    let (name, at) = (self.name("Step"), self.line(first.all().start));
                    self.steps_of(&name, rest, way, at)?;
                    vec![(format!("{};", call(&name)), at)]
                }
                None => way.then.clone(),
            };
            self.apart(one, &Way { then, out: way.out.clone() }, line, out)?;
            return Ok(());
        }
        out.lines.extend(way.then.clone());
        Ok(())
    }

    fn apart(&mut self, stmt: &Stmt, way: &Way, line: usize, out: &mut Steps) -> Result<(), Error> {
        let one = |this: &mut Self, stmt: Option<&Stmt>, way: &Way, out: &mut Steps| -> Result<(), Error> {
            out.lines.push(("begin".to_owned(), line));
            this.steps(&stmt.into_iter().collect::<Vec<_>>(), way, out)?;
            out.lines.push(("end".to_owned(), line));
            Ok(())
        };
        match stmt {
            Stmt::Block(body, _) => self.steps(&body.iter().collect::<Vec<_>>(), way, out),
            Stmt::If { cond, then, other, .. } => {
                out.lines.push((format!("if {} then", self.said(cond)), self.line(cond.start)));
                one(self, Some(then), way, out)?;
                out.lines.push(("else".to_owned(), line));
                one(self, other.as_deref(), way, out)?;
                out.lines.push((";".to_owned(), line));
                Ok(())
            }
            Stmt::Case { head, arms, other, .. } => {
                out.lines.push((self.said(head), line));
                for (label, arm) in arms {
                    out.lines.push((self.said(label), self.line(label.start)));
                    one(self, Some(arm), way, out)?;
                    out.lines.push((";".to_owned(), line));
                }
                out.lines.push(("else".to_owned(), line));
                self.steps(&other.iter().flatten().collect::<Vec<_>>(), way, out)?;
                out.lines.push(("end;".to_owned(), line));
                Ok(())
            }
            Stmt::Repeat { body, until, .. } => {
                let name = self.name("Turn");
                let at = self.line(until.start);
                let mut again = vec![(format!("if {} then begin", self.said(until)), at)];
                again.extend(way.then.clone());
                again.extend([("end else".to_owned(), at), (format!("{};", call(&name)), at)]);
                let turn = Way { then: again.clone(), out: Some((way.then.clone(), again)) };
                self.steps_of(&name, &body.iter().collect::<Vec<_>>(), &turn, line)?;
                out.lines.push((format!("{};", call(&name)), line));
                Ok(())
            }
            Stmt::Loop { head, body, .. } => self.turns(head, body, way, line, out),
            _ => Ok(()),
        }
    }

    /// `while` and `for`: each turn is a procedure that begins the next one.
    fn turns(&mut self, head: &Range<usize>, body: &Stmt, way: &Way, line: usize, out: &mut Steps) -> Result<(), Error> {
        let name = self.name("Turn");
        let next = (format!("{};", call(&name)), line);
        let (goes, again) = if self.low(head.start) == "while" {
            (self.said(&(head.start + 1..head.end)), vec![next.clone()])
        } else {
            let counts = self.pieces.get(head.start + 1).and_then(word).filter(|_| is(self.pieces.get(head.start + 2), ":="));
            let to = self.find(head.start, head.end, &["to", "downto"], &[]);
            let (Some(count), Some(to)) = (counts, to) else {
                return wrong(line, "what a `for … in …` goes over may be another one after a `wait`: go over a list of yours by its numbers, `for n := 1 to guests.count do`");
            };
            let (down, last) = (self.low(to) == "downto", format!("{name}Last"));
            let (first, until) = (self.said(&(head.start + 3..to)), self.said(&(to + 1..head.end)));
            out.lines.push((format!("{last} := {until};"), line));
            out.lines.push((format!("{count} := {first};"), line));
            out.own.extend([snake(&last), snake(count)]);
            self.known.insert(snake(&last), Some("integer".to_owned()));
            self.known.insert(snake(count), Some("integer".to_owned()));
            let step = format!("{count} := {count} {} 1;", if down { "-" } else { "+" });
            (format!("{count} {} {last}", if down { ">=" } else { "<=" }), vec![(step, line), next.clone()])
        };
        let turn = Way { then: again.clone(), out: Some((way.then.clone(), again)) };
        let mut steps = Steps { lines: vec![(format!("if {goes} then begin"), line)], own: BTreeSet::new() };
        self.steps(&[body], &turn, &mut steps)?;
        steps.lines.push(("end else begin".to_owned(), line));
        steps.lines.extend(way.then.clone());
        steps.lines.push(("end;".to_owned(), line));
        self.made.push(Proc { name, body: steps.lines, own: BTreeSet::new(), unset: BTreeSet::new(), known: self.known.clone() });
        out.lines.push(next);
        Ok(())
    }

    /// A statement as it is written, with the `after`s in it.
    fn copy(&mut self, stmt: &Stmt, out: &mut Steps) -> Result<(), Error> {
        fn afters<'s>(stmt: &'s Stmt, out: &mut Vec<&'s Stmt>) {
            match stmt {
                Stmt::After { .. } => out.push(stmt),
                one => one.inside().into_iter().for_each(|one| afters(one, out)),
            }
        }
        if let Stmt::Plain(at) = stmt {
            self.is_whole(at)?;
        }
        let mut there = Vec::new();
        afters(stmt, &mut there);
        let all = stmt.all();
        // the file ends where it should stand
        if all.is_empty() {
            return Ok(());
        }
        let (mut at, end) = (self.pieces[all.start].at.start, self.pieces[all.end - 1].at.end);
        let mut text = String::new();
        for one in there {
            let part = one.all();
            text.push_str(&self.text[at..self.pieces[part.start].at.start]);
            let new = self.after(one)?;
            text.push_str(&new);
            let past = self.pieces[part.end - 1].at.end;
            text.push_str(&"\n".repeat(self.text[self.pieces[part.start].at.start..past].matches('\n').count()));
            at = past;
        }
        text.push_str(&self.text[at..end]);
        // the last of a block needs none, and here something comes behind it
        if !text.trim_end().ends_with(';') {
            text.push(';');
        }
        let first = self.line(all.start);
        out.lines.extend(text.lines().enumerate().map(|(n, line)| (line.to_owned(), first + n)));
        Ok(())
    }

}

/// A short number that is another one for another text.
fn mark(text: &str) -> u16 {
    text.bytes().fold(0x811c, |sum: u16, byte| (sum ^ u16::from(byte)).wrapping_mul(0x0193))
}

/// What a loop hands over that goes over what stands at `n`: `agents`, `props of Barrel`, `1..3`, `guests`.
pub(super) fn goes_over(pieces: &[Piece], n: usize) -> Option<String> {
    if matches!(pieces.get(n)?.token, Token::Number(_)) {
        return Some("integer".to_owned());
    }
    let snaked = |n: usize| pieces.get(n).and_then(word).map(snake).unwrap_or_default();
    let name = snaked(n);
    // what somebody carries: `Player.inventory`
    if is(pieces.get(n + 1), ".") {
        return (snaked(n + 2) == "inventory").then(|| "Item".to_owned());
    }
    let kind = match name.as_str() {
        "agents" => "Agent",
        "props" => "Prop",
        "players" => "Player",
        "parties" => "Party",
        "towns" | "castles" | "villages" | "centers" | "walled_centers" => "Party",
        "lords" | "heroes" | "companions" | "kings" | "ladies" | "active_npcs" => "Troop",
        "kingdoms" | "factions" => "Faction",
        // a list of the mod's: `guests: list[20] of Troop`
        _ => {
            let told = (0..pieces.len()).find(|n| snaked(*n) == name && is(pieces.get(n + 1), ":") && matches!(low(pieces.get(n + 2)).as_str(), "list" | "array"))?;
            let of = (told..pieces.len()).find(|n| low(pieces.get(*n)) == "of")?;
            return pieces.get(of + 1).and_then(word).map(str::to_owned);
        }
    };
    Some(kind.to_owned())
}

/// The lines of a procedure that is made.
struct Steps {
    lines: Vec<Line>,
    own: BTreeSet<String>,
}

fn clock(unit: Unit) -> &'static str {
    match unit {
        Unit::Seconds => "mission.timerAMsec",
        Unit::Hours => "game.currentHours",
    }
}

/// What an event hands over, as the kit's book has it.
fn given(moment: &str) -> Vec<String> {
    static BOOK: std::sync::OnceLock<serde_json::Value> = std::sync::OnceLock::new();
    let book = BOOK.get_or_init(|| serde_json::from_str(include_str!("../../../../kit-meta/anlam/kancalar/ti.json")).expect("ti.json has a test"));
    let about = ["ti_", "ti_on_"].iter().find_map(|front| book.get(format!("{front}{moment}")));
    let kinds = about.and_then(|about| about["params"].as_array()).into_iter().flatten();
    kinds.map(|one| one["tur"].as_str().unwrap_or_default()).map(|kind| match kind { "number" | "" => "integer", "bool" => "boolean", "scene_prop" => "prop", kind => kind }.to_owned()).collect()
}

/// The variables a text uses, among those that are `known`.
fn used(lines: &[Line], known: &BTreeMap<String, Option<String>>) -> BTreeMap<String, usize> {
    let mut out: BTreeMap<String, usize> = BTreeMap::new();
    let mut spots = Vec::new();
    for (line, at) in lines {
        let pieces = pieces(line, 0, 1);
        spots.clear();
        super::inner::names_in(line, &pieces, &mut spots);
        spots.iter().filter(|name| known.contains_key(*name)).for_each(|name| {
            out.entry(name.clone()).or_insert(*at);
        });
    }
    out
}

/// Behind the last line of the file, each line with the one it comes from.
pub(super) struct Tail<'o> {
    out: &'o mut String,
    /// the line the next one would come from
    next: usize,
    /// the lines of a text that has such a tail already: the numbers `put` is given are those of the text as it is
    from: Option<Vec<usize>>,
}

impl Tail<'_> {
    pub(super) fn behind(out: &mut String) -> Tail<'_> {
        if !out.ends_with('\n') {
            out.push('\n');
        }
        let from = origin(out);
        Tail { next: if from.is_some() { 0 } else { out.lines().count() + 1 }, from, out }
    }

    pub(super) fn put(&mut self, line: &str, at: usize) {
        let at = self.from.as_ref().and_then(|from| from.get(at.wrapping_sub(1)).copied()).unwrap_or(at);
        if at != self.next {
            self.out.push_str(&format!("{AT}{at}}}\n"));
        }
        self.out.push_str(line);
        self.out.push('\n');
        self.next = at + 1;
    }
}

/// `Slowly1` with the values it is called with; what is not one of these is left.
fn filled(text: &str, takes: &BTreeMap<&str, Vec<String>>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(from) = rest.find('\u{1}') {
        let to = rest[from..].find('\u{2}').map_or(rest.len(), |to| from + to);
        out.push_str(&rest[..from]);
        let (name, first) = rest[from + 1..to].split_once('\u{3}').map_or((&rest[from + 1..to], None), |(name, first)| (name, Some(first.to_owned())));
        let of = if first.is_some() { name.strip_suffix("Add").unwrap_or(name) } else { name };
        let given: Vec<String> = first.into_iter().chain(takes.get(of).into_iter().flatten().map(|name| camel(name, false))).collect();
        out.push_str(name);
        if !given.is_empty() {
            out.push_str(&format!("({})", given.join(", ")));
        }
        rest = rest.get(to + 1..).unwrap_or_default();
    }
    out + rest
}

/// The procedures a line calls.
fn calls(line: &str) -> impl Iterator<Item = &str> {
    line.split('\u{1}').skip(1).map(|rest| {
        let name = &rest[..rest.find(['\u{2}', '\u{3}']).unwrap_or(rest.len())];
        if rest[name.len()..].starts_with('\u{3}') { name.strip_suffix("Add").unwrap_or(name) } else { name }
    })
}

/// The variables told among these lines: `var spot: Position;`, `for one in agents`.
fn told_inside(lines: &[Line]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for (line, _) in lines {
        let pieces = pieces(line, 0, 1);
        for n in 0..pieces.len() {
            if matches!(low(pieces.get(n)).as_str(), "var" | "for") {
                let names = pieces[n + 1..].iter().take_while(|piece| word(piece).is_some() || is(Some(piece), ",")).take_while(|piece| low(Some(piece)) != "in");
                out.extend(names.filter_map(word).map(snake));
            }
        }
    }
    out
}

/// Writes the calls with the values they hand over, and behind the last line all that was made. The first mistake.
fn finish(out: &mut String, made: &[Proc], rows: &[Row], missions: &dyn Fn() -> BTreeSet<String>) -> Option<Error> {
    let own: Vec<BTreeSet<String>> = made.iter().map(|one| told_inside(&one.body).into_iter().chain(one.own.iter().chain(&one.unset).cloned()).collect()).collect();
    let uses: Vec<BTreeMap<String, usize>> = made.iter().map(|one| used(&one.body, &one.known)).collect();
    let mut takes: Vec<BTreeSet<String>> = uses.iter().zip(&own).map(|(uses, own)| uses.keys().filter(|name| !own.contains(*name)).cloned().collect()).collect();
    let at = |name: &str| made.iter().position(|one| one.name == name);
    loop {
        let before: usize = takes.iter().map(BTreeSet::len).sum();
        for (n, one) in made.iter().enumerate() {
            let more: Vec<String> = one.body.iter().flat_map(|(line, _)| calls(line)).filter_map(at).flat_map(|other| takes[other].iter().cloned().collect::<Vec<_>>()).filter(|name| !own[n].contains(name)).collect();
            takes[n].extend(more);
        }
        if takes.iter().map(BTreeSet::len).sum::<usize>() == before {
            break;
        }
    }
    let mut wrong: Option<Error> = None;
    let kind = |n: usize, name: &str| made[n].known.get(name).cloned().flatten().unwrap_or_else(|| "integer".to_owned());
    for (n, one) in made.iter().enumerate() {
        for name in &takes[n] {
            let line = uses[n].get(name).copied().or(one.body.first().map(|(_, at)| *at)).unwrap_or(1);
            let shown = camel(name, false);
            let message = match one.known.get(name).cloned().flatten() {
                None => format!("say what `{shown}` is, so that it is still known by then: `var {shown}Then: Agent := {shown};`, and use that one"),
                Some(kind) if matches!(kind.to_ascii_lowercase().as_str(), "array" | "list") => format!("`{shown}` is a list of this procedure and is gone by then; tell it outside, with the variables of the whole mod"),
                Some(_) => continue,
            };
            wrong.get_or_insert(Error { line, message });
        }
    }
    let calls: BTreeMap<&str, Vec<String>> = made.iter().zip(&takes).map(|(one, takes)| (one.name.as_str(), takes.iter().cloned().collect())).collect();
    *out = filled(out, &calls);
    let mut tail = Tail::behind(out);
    for (n, one) in made.iter().enumerate() {
        let line = one.body.first().map_or(1, |(_, at)| *at);
        let given: Vec<String> = takes[n].iter().map(|name| format!("{}: {}", camel(name, false), kind(n, name))).collect();
        let given = if given.is_empty() { String::new() } else { format!("({})", given.join("; ")) };
        let mut head = format!("procedure {}{given};", one.name);
        // what has a value only later begins as nothing
        let needed: BTreeSet<&String> = uses[n].keys().chain(one.body.iter().flat_map(|(line, _)| self::calls(line)).filter_map(at).flat_map(|other| &takes[other])).collect();
        let inside = told_inside(&one.body);
        for name in one.unset.iter().filter(|name| needed.contains(name) && !inside.contains(*name) && !one.own.contains(*name)) {
            let kind = kind(n, name);
            let begins = match kind.to_ascii_lowercase().as_str() {
                "array" | "list" => continue,
                "integer" | "real" => " := 0",
                "boolean" => " := No",
                "text" | "string" => " := ''",
                "position" => "",
                _ => " := none",
            };
            head.push_str(&format!(" var {}: {kind}{begins};", camel(name, false)));
        }
        tail.put(&format!("{head} begin"), line);
        one.body.iter().for_each(|(text, at)| tail.put(&filled(text, &calls), *at));
        tail.put("end;", one.body.last().map_or(line, |(_, at)| *at));
    }
    for row in rows {
        let Some(n) = at(&row.name) else { continue };
        // with other values to hold it is another row: what an older version of the mod put there is not read as these
        let key = match takes[n].is_empty() {
            true => String::new(),
            false => format!("K{:x}", mark(&takes[n].iter().map(|one| format!("{one}:{} ", kind(n, one))).collect::<String>())),
        };
        let (name, clock) = (&row.name, clock(row.unit));
        let when = format!("{name}When{key}");
        let holds: Vec<(String, String, String)> = takes[n].iter().map(|one| (format!("{name}Of{}{key}", camel(one, true)), camel(one, false), kind(n, one))).collect();
        let lists: String = holds.iter().map(|(list, _, kind)| format!(" {list}: list[{MOST}] of {kind};")).collect();
        let last = if row.unit == Unit::Seconds { format!(" {name}Last: integer;") } else { String::new() };
        tail.put(&format!("var {when}: list[{MOST}] of integer;{last}{lists}"), row.line);
        let each = |what: &str| -> String { holds.iter().map(|(list, ..)| format!(" {list}.{what};")).collect() };
        let look = if row.unit == Unit::Seconds {
            // the clock of a fight begins anew with it: what is left of the last one is over
            tail.put(&format!("procedure {name}Look; begin if {clock} < {name}Last then begin {when}.clear;{} end; {name}Last := {clock}; end;", each("clear")), row.line);
            format!(" {name}Look;")
        } else {
            String::new()
        };
        let given: String = holds.iter().map(|(_, one, kind)| format!("; {one}: {kind}")).collect();
        let adds: String = holds.iter().map(|(list, one, _)| format!(" {list}.add({one});")).collect();
        tail.put(&format!("procedure {name}Add({name}Due: integer{given}); begin{look} {when}.add({name}Due);{adds} end;"), row.line);
        let values: Vec<String> = holds.iter().map(|(list, ..)| format!("{list}[{name}Nth]")).collect();
        let values = if values.is_empty() { String::new() } else { format!("({})", values.join(", ")) };
        let gone = each(&format!("removeAt({name}Nth)"));
        tail.put(
            &format!("procedure {name}Run; var {name}Nth, {name}Now: integer; begin if {when}.count > 0 then begin{look} {name}Now := {clock}; {name}Nth := 1; while {name}Nth <= {when}.count do begin if {when}[{name}Nth] <= {name}Now then begin {name}{values}; {when}.removeAt({name}Nth);{gone} end else inc({name}Nth); end; end; end;"),
            row.line,
        );
        match &row.time {
            Time::Fight(mission) => tail.put(&format!("extend mission {mission}; begin every frame do {name}Run; end;"), row.line),
            Time::Map => tail.put(&format!("every 1 hour do {name}Run;"), row.line),
            Time::Any => {}
        }
    }
    let any: Vec<&Row> = rows.iter().filter(|row| row.time == Time::Any).collect();
    if let Some(first) = any.first() {
        let runs: String = any.iter().map(|row| format!(" {}Run;", row.name)).collect();
        for mission in missions() {
            tail.put(&format!("extend mission {mission}; begin every frame do begin{runs} end; end;"), first.line);
        }
    }
    wrong
}

#[cfg(test)]
mod tests {
    use super::*;

    fn laid(text: &str) -> String {
        let mut laid = Laid { text: text.to_owned(), ..Laid::default() };
        match lay(&Front::default(), Path::new("a.uw"), &mut laid) {
            Ok(()) => laid.text,
            Err(wrong) => format!("line {}: {}", wrong.error.line, wrong.error.message),
        }
    }

    #[test]
    fn a_file_without_it_stays_as_it_is() {
        for text in ["var wait: integer;\nprocedure P;\nbegin\n  wait := 3;\n  after.gold := 2;\nend;\n", "extend procedure X after;\nbegin\nend;\n"] {
            assert_eq!(laid(text), text);
        }
    }

    #[test]
    fn what_it_needs_goes_with_it() {
        let text = "procedure P(who: Troop; much: integer);\nvar\n  left: integer;\nbegin\n  left := much * 2;\n  after 3 days do\n    inc(who.gold, left);\n  Q;\nend;\n";
        let laid = laid(text);
        let lines: Vec<&str> = laid.lines().collect();
        // every line stays where it was
        assert_eq!((lines[5], lines[6], lines[7], lines[8]), ("  APLater1Add(game.currentHours + 72, left, who);", "", "  Q;", "end;"));
        assert!(laid.contains("procedure APLater1(left: integer; who: Troop); begin\n"), "{laid}");
        assert!(laid.contains("every 1 hour do APLater1Run;"), "{laid}");
    }

    #[test]
    fn a_line_made_knows_where_it_comes_from() {
        let text = "procedure P;\nbegin\n  wait 1 day;\n\n  Q;\n  R;\nend;\n";
        let laid = laid(text);
        let lines = origin(&laid).expect("some are made");
        let at = |code: &str| lines[laid.lines().position(|line| line.trim() == code).expect(code)];
        assert_eq!((at("Q;"), at("R;"), at("begin")), (5, 6, 2));
        assert_eq!(origin(text), None);
    }

    #[test]
    fn it_ends_with_the_fight_it_was_said_in() {
        let laid = laid("extend mission LeadCharge;\nbegin\n  every frame do\n    after 2 seconds do Q;\nend;\n");
        assert!(laid.contains("if mission.timerAMsec < ALeadChargeLater1Last then begin ALeadChargeLater1When.clear;"), "{laid}");
        assert!(laid.contains("extend mission LeadCharge; begin every frame do ALeadChargeLater1Run; end;"), "{laid}");
    }

    #[test]
    fn what_cannot_wait_is_told() {
        for (text, line, part) in [
            ("every 1 hour do\nbegin\n  wait 2 minutes;\n  Q;\nend;\n", 3, "time stands still here"),
            ("function F: integer;\nbegin\n  wait 1 day;\n  result := 1;\nend;\n", 3, "answer at once"),
            ("procedure P;\nbegin\n  after 0 days do Q;\nend;\n", 3, "no time at all"),
            ("card Guard(level);\nbegin\n  on agentSpawn(who) do\n    after 1 second do Q;\nend;\n", 4, "in a kind of card"),
            ("procedure P;\nvar\n  a: array[1..3] of integer;\nbegin\n  after 1 day do a[1] := 2;\nend;\n", 5, "is a list of this procedure"),
        ] {
            let said = laid(text);
            assert!(said.starts_with(&format!("line {line}: ")) && said.contains(part), "{text}: {said}");
        }
    }
}
