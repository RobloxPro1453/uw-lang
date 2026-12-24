//! What a mod does to the game's own things from a file of its own, beside `extend`:
//!
//! ```text
//! override procedure GiveCenterToFaction;     { takes its place; `inherited` calls the old one }
//! extend procedure GiveCenterToFaction after; { when it is over; `before`: ahead of it }
//! remove menu CampCheat;
//! extend menu Camp;
//! begin
//!   remove option CampAction;
//!   replace option CampRest 'Sleep.' do …;
//! end;
//! ```
//!
//! Each of them is an `extend` with a word in it that no modder writes ([`OVERRIDE`] and the others), so the steps behind
//! this one know them all as that. What the words mean is `uw_decomp::project::change`'s to do, where the game's own
//! text stands beside.

use std::ops::Range;
use std::path::Path;

use super::cards::{is, past_end, pieces, word, Piece};
use super::front::{Front, Laid, Reading, Wrong};
use super::token::{camel, snake, Error};

/// The body stands in place of the game's; between its brackets what the modder calls the values it is given.
pub const OVERRIDE: &str = "uw_override";
/// The body comes when the game's is over.
pub const AFTER: &str = "uw_after";
/// The body comes ahead of the game's.
pub const BEFORE: &str = "uw_before";
/// The whole thing goes, or in a card what is said behind it: `uw_remove "option camp_action"`.
pub const REMOVE: &str = "uw_remove";
/// The next entry of the card takes the place of the one said here.
pub const REPLACE: &str = "uw_replace";

/// The words that may begin one of these, and those a person tries in their place.
const FIRST: &[&str] = &["override", "remove", "extend", "replace", "delete", "before", "after", "hook", "patch", "inherited"];

fn low(piece: Option<&Piece>) -> String {
    piece.and_then(word).unwrap_or_default().to_ascii_lowercase()
}

fn is_code(kind: &str) -> bool {
    matches!(kind, "procedure" | "function")
}

/// Has the text one of these words at all? Most files of a project have none.
fn has_any(text: &str) -> bool {
    let is_word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let bytes = text.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        if !is_word(bytes[at]) {
            at += 1;
            continue;
        }
        let from = at;
        while at < bytes.len() && is_word(bytes[at]) {
            at += 1;
        }
        if FIRST.iter().any(|first| first.len() == at - from && first.as_bytes().eq_ignore_ascii_case(&bytes[from..at])) {
            return true;
        }
    }
    false
}

pub(super) fn learn(_: &mut Front, _: &Reading, _: &Laid) -> Result<(), Error> {
    Ok(())
}

pub(super) fn lay(_: &Front, _: &Path, laid: &mut Laid) -> Result<(), Wrong> {
    if !has_any(&laid.text) {
        return Ok(());
    }
    let all = pieces(&laid.text, 0, 1);
    let mut walk = Walk { text: &laid.text, all: &all, edits: Vec::new(), wrong: Vec::new() };
    walk.items();
    let Walk { mut edits, wrong, .. } = walk;
    laid.also.extend(wrong);
    if edits.is_empty() {
        return Ok(());
    }
    edits.sort_by_key(|(at, _)| (at.start, at.end));
    let (mut out, mut at) = (String::with_capacity(laid.text.len() + 64), 0);
    for (range, new) in edits {
        // two that meet: the first one stands
        if range.start < at {
            continue;
        }
        out.push_str(&laid.text[at..range.start]);
        out.push_str(&new);
        at = range.end;
    }
    out.push_str(&laid.text[at..]);
    laid.text = out;
    Ok(())
}

/// The things of the game this file puts another one in the place of, or takes out: kind and name as they stand there.
pub fn whole(text: &str) -> Vec<(String, String)> {
    let mut laid = Laid { text: text.to_owned(), ..Laid::default() };
    if !has_any(text) || lay(&Front::default(), Path::new(""), &mut laid).is_err() {
        return Vec::new();
    }
    let all = pieces(&laid.text, 0, 1);
    let walk = Walk { text: &laid.text, all: &all, edits: Vec::new(), wrong: Vec::new() };
    let is_whole = |n: &usize| {
        let Some(begin) = Some(*n).filter(|n| walk.low(*n) == "extend").and_then(|n| walk.begin(walk.stop(n))) else { return false };
        let says = |mark: &str| walk.said(begin + 1).trim_start_matches('&') == mark || walk.said(begin + 1) == "&" && walk.said(begin + 2) == mark;
        let one = (begin + 2..begin + 5).any(|n| walk.said(n) == "1");
        says(OVERRIDE) || says(REMOVE) && (one || is_code(&walk.low(n + 1)))
    };
    (0..all.len()).filter(is_whole).map(|n| (walk.low(n + 1), walk.said(n + 2).to_owned())).collect()
}

struct Walk<'w> {
    text: &'w str,
    all: &'w [Piece],
    edits: Vec<(Range<usize>, String)>,
    wrong: Vec<Error>,
}

/// The first line of a procedure or a card.
struct Head {
    /// the pieces of its kind and its name
    kind: usize,
    name: usize,
    /// its `;`
    end: usize,
}

impl Walk<'_> {
    fn low(&self, n: usize) -> String {
        low(self.all.get(n))
    }

    fn sign(&self, n: usize, sign: &str) -> bool {
        is(self.all.get(n), sign)
    }

    fn is_word(&self, n: usize) -> bool {
        self.all.get(n).and_then(word).is_some()
    }

    fn said(&self, n: usize) -> &str {
        self.all.get(n).map_or("", |piece| &self.text[piece.at.clone()])
    }

    fn says(&mut self, n: usize, message: String) {
        let line = self.all.get(n).or(self.all.last()).map_or(1, |piece| piece.line);
        self.wrong.push(Error { line, message });
    }

    /// The piece is written as `new`, and what follows it stays in its column where that is possible.
    fn put(&mut self, n: usize, new: &str) {
        let at = self.all[n].at.clone();
        self.edits.push((at.clone(), format!("{new:<0$}", at.len())));
    }

    /// Nothing stands there any more: what is wrong with it is told.
    fn blank(&mut self, from: usize, to: usize) {
        let range = self.all[from].at.start..self.all[to.min(self.all.len() - 1)].at.end;
        let lines = self.text[range.clone()].matches('\n').count();
        self.edits.push((range, "\n".repeat(lines)));
    }

    fn put_behind(&mut self, n: usize, new: String) {
        let at = self.all[n].at.end;
        self.edits.push((at..at, new));
    }

    /// The next `;` outside of brackets, or the first word that ends a line without one.
    fn stop(&self, from: usize) -> usize {
        let mut open = 0;
        (from..self.all.len())
            .find(|n| {
                open += i32::from(self.sign(*n, "(") || self.sign(*n, "[")) - i32::from(self.sign(*n, ")") || self.sign(*n, "]"));
                open <= 0 && (self.sign(*n, ";") || matches!(self.low(*n).as_str(), "begin" | "end" | "do"))
            })
            .unwrap_or(self.all.len())
    }

    fn head(&self, kind: usize) -> Head {
        Head { kind, name: kind + 1, end: self.stop(kind) }
    }

    /// The `begin` of what has its first line up to `end`: past its variables and the procedures inside it.
    fn begin(&self, end: usize) -> Option<usize> {
        let mut n = end + usize::from(self.sign(end, ";"));
        while n < self.all.len() {
            match self.low(n).as_str() {
                "begin" => return Some(n),
                "procedure" | "function" if n == end + 1 || self.sign(n - 1, ";") => {
                    let inner = self.begin(self.stop(n + 1))?;
                    n = past_end(self.all, inner)?;
                }
                "end" | "override" | "extend" | "remove" => return None,
                _ => n += 1,
            }
        }
        None
    }

    fn items(&mut self) {
        let mut n = 0;
        while n < self.all.len() {
            let first = self.low(n);
            let starts = n == 0 || self.sign(n - 1, ";") || self.low(n - 1) == "end";
            let next = match first.as_str() {
                "begin" => past_end(self.all, n),
                _ if !starts || !self.is_word(n + 1) => None,
                "override" => Some(self.overrides(n, n + 1, n)),
                "extend" => Some(self.extends(n)),
                "remove" => Some(self.removes(n)),
                "procedure" | "function" => {
                    // `procedure Pay; override;`, as Delphi has it
                    let end = self.stop(n);
                    if self.low(end + 1) == "override" && self.sign(end + 2, ";") {
                        self.edits.push((self.all[end + 1].at.start..self.all[end + 2].at.end, String::new()));
                        let at = self.all[n].at.start;
                        self.edits.push((at..at, "extend ".to_owned()));
                        Some(self.overrides(n, n, end + 2))
                    } else {
                        let behind = self.behind(end);
                        self.no_inherited(end, behind);
                        Some(behind)
                    }
                }
                "replace" | "delete" | "before" | "after" | "hook" | "patch" => Some(self.meant(n, &first)),
                _ => None,
            };
            n = next.unwrap_or(n + 1).max(n + 1);
        }
    }

    /// Behind the `end` of what has its first line up to `end`.
    fn behind(&self, end: usize) -> usize {
        self.begin(end).and_then(|begin| past_end(self.all, begin)).unwrap_or(end + 1)
    }

    /// Another word where one of the language's is meant.
    fn meant(&mut self, n: usize, first: &str) -> usize {
        let named = self.is_word(n + 2);
        let (kind, name) = if named { (self.said(n + 1).to_owned(), self.said(n + 2).to_owned()) } else { ("menu".to_owned(), self.said(n + 1).to_owned()) };
        let write = match first {
            "replace" => format!("override {kind} {name};"),
            "delete" => format!("remove {kind} {name};"),
            _ if !is_code(&kind.to_ascii_lowercase()) => format!("extend {kind} {name};"),
            "hook" | "patch" => format!("extend {kind} {name} after;` or `override {kind} {name};"),
            when => format!("extend {kind} {name} {when};"),
        };
        self.says(n, format!("`{first}` does not begin anything here; write `{write}`"));
        let head = self.head(n + 1);
        // said once; what stands in it is read as what it was meant for
        match first {
            "delete" => self.removes(n),
            _ if kind.is_empty() || !named => head.end + 1,
            _ => {
                self.put(n, "extend");
                self.behind(head.end)
            }
        }
    }

    /// `override procedure Pay(who: Troop); begin … end;`: `first` is its first word, the head's last piece is `end` or
    /// behind it.
    fn overrides(&mut self, first: usize, kind: usize, past: usize) -> usize {
        let mut head = self.head(kind);
        head.end = head.end.max(past);
        let (what, name) = (self.low(head.kind), self.said(head.name).to_owned());
        let small = snake(self.said(head.kind));
        if !self.is_word(head.name) {
            // `override GiveCenterToFaction;`
            let name = self.said(head.kind).to_owned();
            self.says(first, format!("say what it is, too: `override procedure {name};`"));
            return self.behind(head.end);
        }
        if matches!(what.as_str(), "on" | "every" | "talk") {
            self.says(first, format!("only a thing with a name has its place taken; in a mission or a menu write `replace {what} …` inside `extend mission …; begin … end;`"));
            return self.behind(head.end);
        }
        if first != kind {
            self.put(first, "extend");
        }
        let Some(begin) = self.begin(head.end) else {
            self.says(first, format!("what takes the place of the game's is written like this: `override {what} {name};`, then `begin … end;`"));
            self.edits.retain(|(at, _)| at.start < self.all[first].at.start);
            self.blank(first, head.end);
            return head.end + 1;
        };
        let end = past_end(self.all, begin).unwrap_or(self.all.len());
        if is_code(&small) {
            let given = self.given(head.name + 1, head.end);
            self.put_behind(begin, format!(" &{OVERRIDE}({});", given.join(", ")));
            for n in begin..end {
                // as other languages have it
                if self.low(n) == "super" && (self.sign(n + 1, "(") || self.sign(n + 1, ";")) {
                    self.says(n, format!("the game's own `{name}` is called `inherited` here: `inherited;`"));
                    self.put(n, "inherited");
                }
                // `inherited GiveCenterToFaction(centerNo, factionNo);`
                if self.low(n) == "inherited" && self.is_word(n + 1) && self.all[n].line == self.all[n + 1].line && !matches!(self.low(n + 1).as_str(), "then" | "do" | "and" | "or" | "div" | "mod" | "else" | "end" | "of" | "to" | "downto" | "until" | "in" | "is" | "xor" | "shl" | "shr") {
                    if snake(self.said(n + 1)) == snake(&name) {
                        let at = self.all[n + 1].at.clone();
                        self.edits.push((at.clone(), " ".repeat(at.len())));
                    } else {
                        let other = self.said(n + 1).to_owned();
                        self.says(n, format!("`inherited` is the game's own `{name}` here; another one is called by its name alone: `{other};`"));
                    }
                }
            }
        } else {
            self.put_behind(begin, format!(" &{OVERRIDE} := 1;"));
            self.no_inherited(begin, end);
        }
        end
    }

    /// The names between the brackets of a first line.
    fn given(&self, from: usize, to: usize) -> Vec<String> {
        let mut out = Vec::new();
        if !self.sign(from, "(") {
            return out;
        }
        let mut n = from + 1;
        while n < to && !self.sign(n, ")") {
            // `var a, b: Town`
            while n < to && !self.sign(n, ":") && !self.sign(n, ";") && !self.sign(n, ")") {
                if self.is_word(n) && !matches!(self.low(n).as_str(), "var" | "const" | "out") {
                    out.push(self.said(n).to_owned());
                }
                n += 1;
            }
            while n < to && !self.sign(n, ";") && !self.sign(n, ")") {
                n += 1;
            }
            n += usize::from(self.sign(n, ";"));
        }
        out
    }

    fn no_inherited(&mut self, from: usize, to: usize) {
        let found = (from..to.min(self.all.len())).find(|n| self.low(*n) == "inherited" && !self.sign(n.wrapping_sub(1), ".") && (self.sign(n + 1, ";") || self.sign(n + 1, "(") || self.low(n + 1) == "end"));
        if let Some(n) = found {
            self.says(n, "`inherited` is the game's own procedure inside `override procedure …;`; what `extend` adds needs no such line, the game's own run by themselves".into());
        }
    }

    fn extends(&mut self, n: usize) -> usize {
        let mut head = self.head(n + 1);
        // `extend after procedure Pay;`
        if matches!(self.low(n + 1).as_str(), "after" | "before") && self.is_word(n + 3) {
            let (when, kind, name) = (self.low(n + 1), self.said(n + 2).to_owned(), self.said(n + 3).to_owned());
            self.says(n, format!("this is written `extend {kind} {name} {when};`"));
            self.blank(n + 1, n + 1);
            return self.behind(head.end);
        }
        let (kind, name) = (self.low(head.kind), self.said(head.name).to_owned());
        let small = snake(self.said(head.kind));
        let last = head.end.saturating_sub(1);
        let when = self.low(last);
        let mut mark = None;
        if last > head.name && matches!(when.as_str(), "after" | "before") {
            let at = self.all[last].at.clone();
            self.edits.push((at.clone(), " ".repeat(at.len())));
            mark = Some(if when == "after" { AFTER } else { BEFORE });
        } else if matches!(self.low(head.end + 1).as_str(), "after" | "before") && self.sign(head.end + 2, ";") {
            // `extend procedure Pay; after;`
            let when = self.low(head.end + 1);
            self.says(n, format!("this is written `extend {kind} {name} {when};`"));
            head.end += 2;
        }
        let Some(begin) = self.begin(head.end) else { return head.end + 1 };
        let end = past_end(self.all, begin).unwrap_or(self.all.len());
        if is_code(&small) {
            if let Some(mark) = mark {
                self.put_behind(begin, format!(" &{mark};"));
            }
            self.no_inherited(begin, end);
            return end;
        }
        if mark.is_some() {
            self.says(n, format!("only a procedure is over at some time; what comes into a {kind} is told by itself: `extend {kind} {name};`"));
        }
        if small == "talk" {
            // what is said has no name to know it by
            let starts = |n: &usize| self.sign(n - 1, ";") || matches!(self.low(n - 1).as_str(), "begin" | "end");
            let one = (begin + 1..end).filter(starts).find(|n| matches!(self.low(*n).as_str(), "remove" | "replace" | "delete"));
            if let Some(n) = one {
                let word = self.low(n);
                self.says(n, format!("`{word}` does not know the lines of a talk; change the line where the game's talk stands, in the folder `talks`"));
            }
            return end;
        }
        self.card(begin + 1, end);
        end
    }

    /// `remove option Rest, Wait;`, `replace option Rest 'Sleep.' do …;` between a card's `begin` and `end`.
    fn card(&mut self, mut n: usize, to: usize) {
        while n < to {
            let first = self.low(n);
            if matches!(first.as_str(), "begin" | "case") {
                n = past_end(self.all, n).unwrap_or(to);
                continue;
            }
            let starts = self.sign(n - 1, ";") || matches!(self.low(n - 1).as_str(), "begin" | "end");
            if !starts || !self.is_word(n + 1) {
                n += 1;
                continue;
            }
            match first.as_str() {
                "delete" | "remove" => {
                    if first == "delete" {
                        let what = self.said(n + 1).to_owned();
                        self.says(n, format!("this is written `remove {what} …;`"));
                    }
                    let end = self.stop(n);
                    let marks: Vec<String> = self.listed(n + 1, end).into_iter().map(|one| format!("&{REMOVE} := '{one}'")).collect();
                    let range = self.all[n].at.start..self.all[end.saturating_sub(1).max(n)].at.end;
                    let lines = self.text[range.clone()].matches('\n').count();
                    self.edits.push((range, marks.join("; ") + &"\n".repeat(lines)));
                    n = end + 1;
                }
                "replace" | "override" => {
                    let what = self.low(n + 1);
                    let mut end = n + 2;
                    if what == "every" {
                        // `every 5 seconds`
                        end += 1 + usize::from(self.is_word(end + 1) && self.low(end + 1) != "do");
                    }
                    let said = self.words(n + 1, end.max(n + 3).min(to));
                    let at = self.all[n].at.clone();
                    self.edits.push((at, format!("&{REPLACE} := '{said}';")));
                    n += 1;
                }
                _ => n += 1,
            }
        }
    }

    /// `option a, b` as `option a` and `option b`.
    fn listed(&self, from: usize, to: usize) -> Vec<String> {
        let mut out = Vec::new();
        let kind = self.said(from).to_owned();
        let mut start = from;
        for n in from..=to {
            if n == to || self.sign(n, ",") {
                let said = self.words(start, n);
                out.push(if start == from { said } else { format!("{kind} {said}") });
                start = n + 1;
            }
        }
        out
    }

    /// The pieces with one space between them, texts without their quotes.
    fn words(&self, from: usize, to: usize) -> String {
        (from..to).map(|n| self.said(n).trim_matches(['\'', '"'])).collect::<Vec<_>>().join(" ")
    }

    /// `remove menu CampCheat, CampAction;`
    fn removes(&mut self, n: usize) -> usize {
        let end = self.stop(n);
        let (kind, small) = (self.said(n + 1).to_owned(), snake(self.said(n + 1)));
        let names: Vec<usize> = (n + 2..end).filter(|n| !self.sign(*n, ",")).collect();
        if matches!(small.as_str(), "option") {
            let name = self.said(n + 2).to_owned();
            self.says(n, format!("an option goes inside its menu: `extend menu …; begin remove option {name}; end;`"));
            return end + 1;
        }
        if matches!(small.as_str(), "on" | "every") {
            let rest = self.words(n + 1, end);
            self.says(n, format!("what happens in a mission or a card goes inside it: `extend mission …; begin remove {rest}; end;`; one of the map's own stands in the project's files, and its lines are taken out there"));
            return end + 1;
        }
        if small == "talk" {
            self.says(n, "the lines of a talk stand in the project's files, and are taken out there".into());
            return end + 1;
        }
        if names.is_empty() {
            self.says(n, format!("say what it is, too: `remove menu {kind};`, with `troop`, `item`, `procedure` … in place of `menu`"));
            return end + 1;
        }
        if let Some(odd) = names.iter().find(|n| !self.is_word(**n)) {
            let odd = self.said(*odd).to_owned();
            self.says(n, format!("`{odd}` is no name; what goes is said by its name: `remove {kind} Camp;`"));
            return end + 1;
        }
        let mark = if is_code(&small) { format!("&{REMOVE};") } else { format!("&{REMOVE} := 1;") };
        let mut line = self.all[n].line;
        let mut out = String::new();
        for name in &names {
            // each on the line it is written on
            out.push_str(&"\n".repeat(self.all[*name].line - line));
            line = self.all[*name].line;
            out.push_str(&format!("extend {kind} {}; begin {mark} end; ", self.said(*name)));
        }
        let until = self.all[end.min(self.all.len() - 1)].line;
        out.push_str(&"\n".repeat(until - line));
        let past = if self.sign(end, ";") { self.all[end].at.end } else { self.all[*names.last().expect("one at least")].at.end };
        self.edits.push((self.all[n].at.start..past, out.trim_end_matches(' ').to_owned()));
        end + 1
    }
}

/// How the thing is said in what is told of it: `procedure GiveGold`.
pub fn shown(kind: &str, name: &str) -> String {
    let kind = if matches!(kind, "fn" | "script") { "procedure" } else { kind };
    format!("{} {}", camel(kind, false), camel(name, true))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_file_takes_the_place_of_is_known() {
        let text = "override procedure Pay(a);\nbegin\nend;\nremove menu Camp, Town;\nremove function Ask;\nextend menu Tavern;\nbegin\n  remove option go;\nend;\nextend procedure Pay after;\nbegin\nend;\n";
        let of = |kind: &str, name: &str| (kind.to_owned(), name.to_owned());
        assert_eq!(whole(text), [of("procedure", "Pay"), of("menu", "Camp"), of("menu", "Town"), of("function", "Ask")]);
    }

    fn lay(text: &str) -> (String, Vec<String>) {
        let mut laid = Laid { text: text.to_owned(), ..Laid::default() };
        super::lay(&Front::default(), Path::new("a.uw"), &mut laid).unwrap();
        assert_eq!(laid.text.matches('\n').count(), text.matches('\n').count(), "{}", laid.text);
        (laid.text, laid.also.into_iter().map(|e| e.to_string()).collect())
    }

    fn becomes(text: &str) -> String {
        let (text, wrong) = lay(text);
        assert!(wrong.is_empty(), "{wrong:?}");
        text
    }

    #[test]
    fn each_is_an_extend_with_a_word_in_it() {
        assert_eq!(becomes("override procedure Pay(a, b: Troop; var c: integer);\nvar x: integer;\nbegin\n  inherited Pay(a);\nend;\n"), "extend   procedure Pay(a, b: Troop; var c: integer);\nvar x: integer;\nbegin &uw_override(a, b, c);\n  inherited    (a);\nend;\n");
        assert_eq!(becomes("procedure Pay; override;\nbegin\nend;\n"), "extend procedure Pay; \nbegin &uw_override();\nend;\n");
        assert_eq!(becomes("extend procedure Pay after;\nbegin\nend;\n"), "extend procedure Pay      ;\nbegin &uw_after;\nend;\n");
        assert_eq!(becomes("remove menu Camp,\n  Town;\nx;"), "extend menu Camp; begin &uw_remove := 1; end; \nextend menu Town; begin &uw_remove := 1; end;\nx;");
        assert_eq!(becomes("extend menu Camp;\nbegin\n  remove option a, b;\n  replace option c 'C' do d;\nend;\n"), "extend menu Camp;\nbegin\n  &uw_remove := 'option a'; &uw_remove := 'option b';\n  &uw_replace := 'option c'; option c 'C' do d;\nend;\n");
    }

    #[test]
    fn a_procedure_inside_another_does_not_take_the_word() {
        let new = becomes("override procedure Pay;\n  procedure In;\n  begin\n  end;\nbegin\n  In;\nend;\n");
        assert!(new.contains("  begin\n  end;\nbegin &uw_override();\n"), "{new}");
    }

    #[test]
    fn a_thing_that_is_called_like_one_of_these_words_is_none() {
        for text in ["procedure After;\nbegin\n  remove := 1;\nend;\n", "var\n  remove: integer;\n  override: Troop;\n", "extend procedure After;\nbegin\nend;\n"] {
            assert_eq!(becomes(text), text);
        }
    }

    #[test]
    fn another_word_is_told_the_right_one() {
        for (text, told) in [
            ("replace procedure Pay;\nbegin\nend;\n", "write `override procedure Pay;`"),
            ("delete menu Camp;\n", "write `remove menu Camp;`"),
            ("after procedure Pay;\nbegin\nend;\n", "write `extend procedure Pay after;`"),
            ("hook procedure Pay;\nbegin\nend;\n", "write `extend procedure Pay after;` or `override procedure Pay;`"),
            ("override procedure Pay;\nbegin\n  super();\nend;\n", "`inherited;`"),
            ("extend after procedure Pay;\nbegin\nend;\n", "`extend procedure Pay after;`"),
            ("override procedure Pay;\n", "then `begin … end;`"),
            ("override Pay;\nbegin\nend;\n", "`override procedure Pay;`"),
            ("remove Camp;\n", "`remove menu Camp;`"),
            ("remove option rest;\n", "begin remove option rest; end;"),
            ("extend procedure Pay;\nbegin\n  inherited;\nend;\n", "inside `override procedure …;`"),
            ("procedure Pay;\nbegin\n  inherited;\nend;\n", "inside `override procedure …;`"),
            ("override procedure Pay;\nbegin\n  inherited Give(1);\nend;\n", "`Give;`"),
        ] {
            let wrong = lay(text).1;
            assert!(wrong.len() == 1 && wrong[0].contains(told), "{text}\n{wrong:?}");
        }
    }
}
