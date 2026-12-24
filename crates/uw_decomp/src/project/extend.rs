//! `extend menu Camp; begin … end;`: what a modder adds to a thing of the game from a file of their own. It is put
//! into that thing's text before anything is read, so it means what it would mean written there.

use std::path::{Path, PathBuf};

use uw_core::native::{answers, says};
use uw_core::pascal::{self, Made, Things};

use crate::records::form::one_name;

use super::change::{self, How};

/// Lines that now stand in another file than the one they were written in.
#[derive(Debug, Clone, PartialEq)]
struct Moved {
    file: PathBuf,
    /// where they stand, from 1, and how many
    at: usize,
    lines: usize,
    /// how many lines of the file's own they took the place of
    instead: usize,
    from: PathBuf,
    from_line: usize,
    /// ``(in `guard RedJack`)``: the card of the modder's own kind they were made for
    of: String,
    /// that card's text: `from_line` is a line of it
    card: Option<usize>,
}

#[derive(Debug, Clone, Default)]
pub struct Extended {
    moved: Vec<Moved>,
    /// for each line of a file's plain text the line the modder wrote it on
    lines: std::collections::HashMap<PathBuf, Vec<usize>>,
    /// the same for the texts of the modder's own cards, with where each begins
    cards: Vec<(usize, Vec<usize>)>,
    /// kind and name of a card that is like another -> that one's name
    likes: std::collections::HashMap<(String, String), String>,
    /// what an `extend` says of a thing (kind, name, which value) -> where it is said, and how
    given: std::collections::HashMap<(String, String, String), (String, String)>,
    /// a thing whose place another one takes, or that is taken out: which (kind, name), where that is said, and whether
    /// nothing is left of it
    placed: std::collections::HashMap<(String, String), (String, bool)>,
    /// two files that `extend` one thing in the same place, each with its file and line
    pub clashes: Vec<String>,
    /// the (kind, name) of what stands in files that are not looked at here: a wrong name may have meant one of them
    pub known: Vec<(String, String)>,
    /// what the project's names mean, to say them as the modder does
    pub(super) things: pascal::Things,
}

/// A line as the modder has it: file, line, for which card, and that card's text.
type Written<'e> = (PathBuf, usize, &'e str, Option<usize>);

/// One entry of a card: its lines, counted from the card's first.
#[derive(Debug)]
pub(super) struct Part {
    pub first: usize,
    pub end: usize,
    pub word: String,
    pub block: bool,
}

/// The entries between a card's first line and its last. Notes and empty lines go with what follows them.
pub(super) fn parts(lines: &[&str]) -> Vec<Part> {
    let mut out: Vec<Part> = Vec::new();
    let mut gap = None;
    for (n, line) in lines.iter().enumerate() {
        let body = line.strip_prefix("    ").unwrap_or("");
        let starts = body.starts_with(|c: char| !c.is_whitespace() && !"}])".contains(c));
        if body.trim().is_empty() || starts && body.starts_with("//") {
            gap.get_or_insert(n);
        } else if starts {
            if let (Some(last), Some(gap)) = (out.last_mut(), gap) {
                last.end = gap;
            }
            let word = body.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
            out.push(Part { first: gap.take().unwrap_or(n), end: n + 1, word, block: body.trim_end().ends_with('{') });
        } else {
            gap = None;
            if let Some(last) = out.last_mut() {
                last.end = n + 1;
            }
        }
    }
    out
}

/// `line` (`level 9`) as the one value in the card's `{strength 7, level 4}` lists that is called that: the line it is in,
/// with the new value.
fn inner(card: &[&str], line: &str) -> Option<(usize, String)> {
    let (word, value) = line.trim().split_once(' ')?;
    let said = format!("{word} ");
    let mut found = card.iter().enumerate().flat_map(|(n, line)| line.match_indices(&said).map(move |(at, _)| (n, at)));
    let ((n, at), None) = (found.next()?, found.next()) else { return None };
    let (before, rest) = card[n].split_at(at);
    if before.trim().is_empty() || !before.trim_end().ends_with(['{', ',']) {
        return None;
    }
    let rest = &rest[said.len()..];
    Some((n, format!("{before}{said}{value}{}", &rest[rest.find([',', '}'])?..])))
}

/// The things a plain text adds to, or makes another one of: kind and name.
pub fn targets(plain: &str) -> Vec<(String, String)> {
    let target = |line: &str| match line.strip_prefix("extend ") {
        Some(rest) => head(rest).map(|(kind, name)| (kind.to_owned(), name)),
        None => like(line).map(|like| (super::kind_meant(like.word).to_owned(), like.other)),
    };
    plain.lines().filter_map(target).collect()
}

/// `troop red_guard like swadian_footman {`
struct Like<'l> {
    /// the kind as it is written
    word: &'l str,
    /// all before ` like `
    start: &'l str,
    name: String,
    other: String,
}

fn like(line: &str) -> Option<Like<'_>> {
    let (_, name) = head(line)?;
    let (start, other) = line.strip_suffix('{')?.trim_end().split_once(" like ")?;
    let one = |text: &str| text.split_whitespace().count() == 1;
    let (word, own) = start.split_once(' ')?;
    (one(own) && one(other)).then(|| Like { word, start, name, other: other.trim_matches('"').to_owned() })
}

/// `(kind, name)` of a card's or a function's first line.
fn head(line: &str) -> Option<(&str, String)> {
    let (kind, rest) = line.split_once(' ')?;
    let name: String = rest.trim_start_matches('"').chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
    (line.starts_with(|c: char| c.is_ascii_lowercase()) && !name.is_empty() && line.trim_end().ends_with('{')).then_some((super::kind_meant(kind), name))
}

fn card_end(lines: &[&str], from: usize) -> Option<usize> {
    lines[from..].iter().position(|line| *line == "}").map(|n| from + n)
}

/// A thing that stands in two files: the shorter one is what a modder wrote to add something.
pub fn twice(texts: &[(PathBuf, Result<String, String>)]) -> Vec<String> {
    let mut seen: std::collections::HashMap<(String, String), (usize, usize, usize)> = Default::default();
    let mut wrong = Vec::new();
    for (at, (file, text)) in texts.iter().enumerate() {
        let Ok(text) = text else { continue };
        // the game itself has things of one name; their files are `tutorial_arrows#1.uw` and `#2`
        if file.file_stem().is_some_and(|stem| stem.to_string_lossy().contains('#')) {
            continue;
        }
        let lines: Vec<&str> = text.split('\n').collect();
        for (n, line) in lines.iter().enumerate() {
            let Some((kind, name)) = head(line).filter(|(kind, _)| !matches!(*kind, "talk" | "dialog" | "on" | "every" | "trigger" | "simple_trigger" | "extend")) else { continue };
            let size = card_end(&lines, n).map_or(0, |end| end - n);
            let here = (at, n + 1, size);
            match seen.get(&(kind.to_owned(), name.clone())).copied() {
                Some(there) if there.0 != at => {
                    let (own, game) = if size <= there.2 { (here, there) } else { (there, here) };
                    wrong.push(format!("{}: line {}: there is already {} called `{name}`, in {}; to add to it write `extend` in front of the first line, to put this one in its place `override`", texts[own.0].0.display(), own.1, a_kind(kind), texts[game.0].0.display()));
                }
                Some(_) => {}
                None => drop(seen.insert((kind.to_owned(), name), here)),
            }
        }
    }
    wrong
}

type Texts = [(PathBuf, Result<String, String>)];

/// What is said of a thing in another place than its own card.
struct Wish {
    file: PathBuf,
    /// where `body` begins, from 1
    line: usize,
    kind: String,
    name: String,
    body: Vec<String>,
    /// said with `extend`, not in the thing's own card
    adds: bool,
    how: How,
}

/// Takes every `extend` out of the texts and puts what it says where it belongs.
pub fn put(texts: &mut Texts, made: Extended) -> Extended {
    let mut wishes = Vec::new();
    for (file, text) in texts.iter_mut() {
        let Ok(plain) = text else { continue };
        if !plain.starts_with("extend ") && !plain.contains("\nextend ") {
            continue;
        }
        let mut lines: Vec<&str> = plain.split('\n').collect();
        let mut n = 0;
        while n < lines.len() {
            let Some(rest) = lines[n].strip_prefix("extend ") else {
                n += 1;
                continue;
            };
            let (Some((kind, name)), Some(end)) = (head(rest), card_end(&lines, n)) else {
                n += 1;
                continue;
            };
            let mut body: Vec<String> = lines[n + 1..end].iter().map(|line| (*line).to_owned()).collect();
            let how = change::how(&mut body, kind == "script");
            wishes.push(Wish { file: file.clone(), line: n + 2, kind: kind.to_owned(), name, body, adds: true, how });
            lines[n..=end].fill("");
            n = end + 1;
        }
        *plain = lines.join("\n");
    }
    // `troop RedGuard like SwadianFootman;` is that card once more, and what is said there added to it
    let mut own = Vec::new();
    for (file, text) in texts.iter_mut() {
        let Some(plain) = text.as_mut().ok().filter(|plain| plain.contains(" like ")) else { continue };
        let mut lines: Vec<&str> = plain.split('\n').collect();
        for n in 0..lines.len() {
            let (Some(like), Some(end)) = (like(lines[n]), card_end(&lines, n)) else { continue };
            let body = lines[n + 1..end].iter().map(|line| (*line).to_owned()).collect();
            own.push(Wish { file: file.clone(), line: n + 2, kind: super::kind_meant(like.word).to_owned(), name: like.name, body, adds: false, how: How::Add });
            lines[n + 1..=end].fill("");
        }
        *plain = lines.join("\n");
    }
    let mut out = made.clone();
    // what goes and what takes another's place first: the rest is added to what stands there then
    let turn = |wish: &Wish| match wish.how {
        How::Instead(_) | How::Gone => 0,
        How::Add => 1,
        How::After | How::Before => 2,
    };
    // the first file is the same one in an editor, which reads the open one last
    wishes.sort_by(|a, b| (turn(a), &a.file, a.line).cmp(&(turn(b), &b.file, b.line)));
    let of_own = |wish: &Wish| own.iter().any(|own| own.kind == wish.kind && own.name == wish.name);
    let (later, first): (Vec<Wish>, Vec<Wish>) = wishes.into_iter().partition(of_own);
    first.into_iter().for_each(|wish| grant(wish, texts, &mut out, &made));
    while let Some(copy) = next_like(texts) {
        match copy.of.and_then(|of| copied(texts, copy.at, copy.line, of, &mut out)) {
            Some((kind, name)) => {
                let said = own.iter().position(|wish| wish.file == texts[copy.at].0 && wish.kind == kind && wish.name == name);
                said.into_iter().for_each(|at| grant(own.swap_remove(at), texts, &mut out, &made));
            }
            None => {
                // `template Raiders like Looters`: that is a `partyTemplate` of the game's
                let wrong = texts[copy.at].1.as_ref().ok().and_then(|text| like(text.lines().nth(copy.line)?).map(|like| like.other.clone())).and_then(|other| {
                    let kinds = texts.iter().filter_map(|(_, text)| text.as_ref().ok()).filter(|text| text.contains(&other)).flat_map(|text| text.lines()).filter_map(head);
                    kinds.filter(|(kind, name)| *name == other && !matches!(*kind, "talk" | "dialog" | "script")).map(|(kind, _)| kind.to_owned()).next()
                });
                let (file, text) = &mut texts[copy.at];
                let line = text.as_ref().ok().and_then(|text| text.lines().nth(copy.line)).unwrap_or_default();
                let what = like(line).map_or(String::new(), |like| match completes_itself(like.word) {
                    _ if wrong.as_ref().is_some_and(|kind| kind != super::kind_meant(like.word)) => {
                        let (kind, big) = (pascal::camel(super::kind_said(wrong.as_deref().unwrap_or_default()), false), |name: &str| pascal::camel(name, true));
                        format!("`{other}` is {}: `{kind} {} like {other};`", a_kind(&kind), big(&like.name), other = big(&like.other))
                    }
                    true => format!("a new {} needs no `like`: what it does not say, UW fills in", like.word),
                    false => format!("there is no {} called `{}` to be like", pascal::camel(like.word, false), like.other),
                });
                *text = Err(out.said(format!("{}: line {}: {what}", file.display(), copy.line + 1)));
            }
        }
    }
    later.into_iter().for_each(|wish| grant(wish, texts, &mut out, &made));
    out
}

/// A card that is to be like another: where it stands, and where that one does.
struct Copy {
    at: usize,
    line: usize,
    of: Option<(usize, usize)>,
}

/// Cards of places and people whose bonds (owner, court, streets) are their own; a copy would share them.
fn completes_itself(word: &str) -> bool {
    matches!(word, "kingdom" | "king" | "lord" | "lady" | "companion" | "town" | "castle" | "village")
}

/// The next one whose other stands there whole; one that waits for itself has none.
fn next_like(texts: &Texts) -> Option<Copy> {
    let mut waits = None;
    for (at, plain) in texts.iter().enumerate().filter_map(|(at, (_, text))| Some((at, text.as_ref().ok()?))) {
        if !plain.contains(" like ") {
            continue;
        }
        for (line, like) in plain.lines().enumerate().filter_map(|(n, line)| Some((n, like(line)?))) {
            let kind = super::kind_meant(like.word);
            let of = texts.iter().enumerate().find_map(|(there, (_, text))| {
                let text = text.as_ref().ok().filter(|text| text.contains(&like.other))?;
                text.lines().position(|line| head(line).is_some_and(|(is, name)| is == kind && name == like.other)).map(|line| (there, line))
            });
            let whole = |(there, line): (usize, usize)| texts[there].1.as_ref().is_ok_and(|text| text.lines().nth(line).is_some_and(|line| self::like(line).is_none()));
            if of.is_none_or(whole) {
                return Some(Copy { at, line, of: of.filter(|_| !completes_itself(like.word)) });
            }
            waits.get_or_insert(Copy { at, line, of: None });
        }
    }
    waits
}

/// Puts the card at `of` once more at the end of the text `at`, called what `line` calls it: its kind and name.
fn copied(texts: &mut Texts, at: usize, line: usize, (there, from): (usize, usize), out: &mut Extended) -> Option<(String, String)> {
    let all: Vec<&str> = texts[there].1.as_ref().ok()?.split('\n').collect();
    let end = card_end(&all, from)?;
    let mut body: Vec<String> = all[from + 1..=end].iter().map(|line| (*line).to_owned()).collect();
    // `troop Bard like Ymira`: what makes her a companion is hers
    if completes_itself(all[from].split(' ').next().unwrap_or_default()) {
        for line in body.iter_mut().filter(|line| line.starts_with("    ") && line[4..].starts_with(|c: char| c.is_ascii_lowercase()) && !line.ends_with('{')) {
            line.push_str(super::cards::OF_THE_OTHER);
        }
    }
    let mut lines: Vec<String> = texts[at].1.as_ref().ok()?.split('\n').map(str::to_owned).collect();
    let this = like(&lines[line])?;
    let (first, kind, name, other) = (format!("{} {{", this.start), super::kind_meant(this.word).to_owned(), this.name.clone(), this.other.clone());
    let place = lines.len();
    let origin = |out: &Extended, file: usize, line: usize| {
        let (file, line, of, card) = out.written(&texts[file].0, line);
        (file, line, of.to_owned(), card)
    };
    let mut origins = vec![origin(out, at, line + 1)];
    origins.extend((0..body.len()).map(|n| origin(out, there, from + 2 + n)));
    lines[line].clear();
    lines.push(first);
    lines.extend(body);
    lines.push(String::new());
    let file = texts[at].0.clone();
    for (n, (from, line, of, card)) in origins.into_iter().enumerate() {
        out.moves(&file, place + n, 1, 0, (from, line, &of, card));
    }
    texts[at].1 = Ok(lines.join("\n"));
    out.likes.insert((kind.clone(), name.clone()), other);
    Some((kind, name))
}

/// `an item`, `a troop`, `a partyTemplate`.
fn a_kind(kind: &str) -> String {
    if matches!(kind, "fn" | "script") {
        return "a procedure".to_owned();
    }
    format!("{} {}", if kind.starts_with(['a', 'e', 'i', 'o', 'u']) { "an" } else { "a" }, pascal::camel(super::kind_said(kind), false))
}

/// What a line answers with: `return a`, or `game.trigger_result = a` and `game.result_string = a`, which hand the
/// answer to the game. `text`: a text is asked for, and the trigger's result only says something of it.
fn answered(line: &str, text: bool) -> Option<&str> {
    let line = line.trim();
    if text {
        return line.strip_prefix("game.result_string = ");
    }
    if line == "return" { Some("") } else { line.strip_prefix("return ").or_else(|| line.strip_prefix("game.trigger_result = ")).or_else(|| line.strip_prefix("game.result_string = ")) }
}

pub(super) fn is_result(word: &str) -> bool {
    matches!(word, "result" | "reg0")
}

/// A line whose `result` is called `given`.
pub(super) fn answering(line: &str, given: &str) -> String {
    let mut out = String::new();
    for word in line.split_inclusive(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '.') {
        let bare = word.trim_end_matches(|c: char| !c.is_ascii_alphanumeric() && c != '_');
        out.push_str(if is_result(bare) { given } else { bare });
        out.push_str(&word[bare.len()..]);
    }
    out
}

/// Puts what is said of a thing where that thing stands.
fn grant(wish: Wish, texts: &mut Texts, out: &mut Extended, made: &Extended) {
    {
        let place = texts.iter().position(|(_, text)| {
            text.as_ref().is_ok_and(|text| text.contains(&wish.name) && text.lines().any(|line| head(line).is_some_and(|(kind, name)| kind == wish.kind && name == wish.name)))
        });
        let Some(place) = place else {
            // `string s7_raiders = "…"` is one line
            let is = |line: &str| line.split_once(' ').is_some_and(|(kind, rest)| super::kind_meant(kind) == wish.kind && rest.split(' ').next() == Some(wish.name.as_str()) && !line.ends_with('{'));
            let one = texts.iter().enumerate().find_map(|(at, (_, text))| Some((at, text.as_ref().ok()?.split('\n').position(is)?)));
            if let (How::Gone, Some((at, n))) = (&wish.how, one)
                && let Ok(text) = &mut texts[at].1
            {
                *text = text.split('\n').enumerate().map(|(line, said)| if line == n { "" } else { said }).collect::<Vec<_>>().join("\n");
                let here = made.said(format!("{}: line {}: ", wish.file.display(), wish.line - 1));
                out.placed.insert((wish.kind, wish.name), (here.trim_end_matches([' ', ':']).to_owned(), true));
                return;
            }
            if let Some((there, true)) = out.placed.get(&(wish.kind.clone(), wish.name.clone())) {
                if wish.how == How::Gone {
                    return;
                }
                let what = change::shown(&wish.kind, &wish.name);
                let error = format!("{}: line {}: {what} is taken out in {}, so nothing can be done with it here", wish.file.display(), wish.line - 1, short(there));
                let own = texts.iter_mut().find(|(file, _)| *file == wish.file).expect("the wish came from it");
                own.1 = Err(made.said(error));
                return;
            }
            let here = texts.iter().filter_map(|(_, text)| text.as_ref().ok()).flat_map(|text| text.lines()).filter_map(head);
            let names: Vec<String> = here.chain(out.known.iter().map(|(kind, name)| (kind.as_str(), name.clone()))).filter(|(kind, _)| *kind == wish.kind).map(|(_, name)| name).collect();
            let shown = |name: &str| format!("`{}`", pascal::camel(name, true));
            let near: Vec<String> = uw_atlas::near::near(&wish.name, names.iter().map(String::as_str)).iter().take(3).map(|name| shown(name)).collect();
            let near = if near.is_empty() { String::new() } else { format!("; did you mean {}?", near.join(" or ")) };
            // `remove menus Camp;`
            let one = |kind: &&str| kind.len() < wish.kind.len() && (wish.kind == format!("{kind}s") || wish.kind.strip_suffix("ies").is_some_and(|start| **kind == format!("{start}y")));
            let kinds = || texts.iter().filter_map(|(_, text)| text.as_ref().ok()).flat_map(|text| text.lines()).filter_map(head).map(|(kind, _)| kind);
            let near = kinds().find(one).map_or(near, |kind| format!("; write `{} {}`", pascal::camel(super::kind_said(kind), false), pascal::camel(&wish.name, true)));
            let kind = pascal::camel(if matches!(wish.kind.as_str(), "fn" | "script") { "procedure" } else { super::kind_said(&wish.kind) }, false);
            let own = texts.iter_mut().find(|(file, _)| *file == wish.file).expect("the wish came from it");
            own.1 = Err(made.said(format!("{}: line {}: there is no {kind} called {} to {}{near}", wish.file.display(), wish.line - 1, shown(&wish.name), wish.verb())));
            return;
        };
        let file = texts[place].0.clone();
        let Ok(text) = &mut texts[place].1 else { return };
        let mut lines: Vec<String> = text.split('\n').map(str::to_owned).collect();
        let code = wish.kind == "script";
        if wish.how != How::Add {
            match change_whole(&wish, &file, &mut lines, out, made) {
                Ok(()) => *text = lines.join("\n"),
                Err(message) => refuse(&wish, 0, &message, texts, made),
            }
            return;
        }
        let body: Vec<&str> = wish.body.iter().map(String::as_str).collect();
        let pieces = if code { vec![Part { first: 0, end: body.len(), word: String::new(), block: true }] } else { parts(&body) };
        // the steps of an animation are one thing: whoever says one says them all
        if wish.kind == "animation" && pieces.iter().any(|piece| piece.word == "step") {
            let all: Vec<&str> = lines.iter().map(String::as_str).collect();
            let from = all.iter().position(|line| head(line).is_some_and(|(kind, name)| kind == wish.kind && name == wish.name)).expect("found above");
            let old: Vec<(usize, usize)> = card_end(&all, from).map_or(Vec::new(), |end| parts(&all[from + 1..end]).iter().filter(|part| part.word == "step").map(|part| (from + 1 + part.first, part.end - part.first)).collect());
            for (at, count) in old.into_iter().rev() {
                lines.drain(at..at + count);
                out.moves(&file, at, 0, count, made.written(&wish.file, wish.line));
            }
        }
        // where the entry stood that the next one takes the place of
        let mut instead_of: Option<usize> = None;
        for piece in pieces {
            let all: Vec<&str> = lines.iter().map(String::as_str).collect();
            let from = all.iter().position(|line| head(line).is_some_and(|(kind, name)| kind == wish.kind && name == wish.name)).expect("found above");
            let Some(end) = card_end(&all, from) else { break };
            let there = parts(&all[from + 1..end]);
            if matches!(piece.word.as_str(), pascal::change::REMOVE | pascal::change::REPLACE) {
                let (line, said) = (piece.first..piece.end).find_map(|n| Some((n, body[n].split_once('"')?.1.trim_end().trim_end_matches('"')))).unwrap_or((piece.first, ""));
                let place = |n: usize| out.placed(format!("{}: line {}: ", file.display(), from + 2 + n)).trim_end_matches([':', ' ']).to_owned();
                let found = change::entry(&all[from + 1..end], &there, said, (&wish.kind, &wish.name), &file.file_name().unwrap_or_default().to_string_lossy(), &place);
                match found {
                    Ok((first, last)) => {
                        let count = last - first;
                        lines.drain(from + 1 + first..from + 1 + last);
                        out.moves(&file, from + 1 + first, 0, count, made.written(&wish.file, wish.line + line));
                        instead_of = (piece.word == pascal::change::REPLACE).then_some(from + 1 + first);
                    }
                    Err(message) => return refuse(&wish, line + 1, &message, texts, made),
                }
                continue;
            }
            let instead_of = instead_of.take();
            // `option camp_action "…" {` where the menu has one of that name
            let option = |lines: &[&str]| lines.iter().find_map(|line| line.trim().strip_prefix("option ")?.split([' ', '(']).next().filter(|name| !name.is_empty() && !name.starts_with('"')).map(str::to_owned));
            if let (None, "option", Some(name)) = (instead_of, piece.word.as_str(), option(&body[piece.first..piece.end]))
                && !out.is_another(&wish, &piece, &name)
                && there.iter().any(|part| part.word == "option" && option(&all[from + 1 + part.first..from + 1 + part.end]).as_ref() == Some(&name))
            {
                let line = (piece.first..piece.end).find(|n| body[*n].trim().starts_with("option ")).unwrap_or(piece.first);
                let here = made.said(format!("{}: line {}: ", wish.file.display(), wish.line + line)).trim_end_matches([' ', ':']).to_owned();
                let name = pascal::camel(&name, false);
                out.clashes.push(format!("{here}: {} has an `option {name}` already and now shows both; to put this one in its place write `replace option {name} …`, or call it something else", change::shown(&wish.kind, &wish.name)));
            }
            let same: Vec<&Part> = there.iter().filter(|part| !piece.word.is_empty() && (part.word == piece.word || one_name(&wish.kind, &part.word) == one_name(&wish.kind, &piece.word))).collect();
            // `level := 9` stands among a troop's attributes
            let said: Vec<usize> = (piece.first..piece.end).filter(|n| !body[*n].trim().is_empty() && !body[*n].trim().starts_with("//")).collect();
            if let (true, [line]) = (same.is_empty() && !code, said.as_slice())
                && let Some((at, new)) = inner(&all[from + 1..end], body[*line])
            {
                lines[from + 1 + at] = new;
                if wish.adds {
                    let word = body[*line].split_whitespace().next().unwrap_or("").to_owned();
                    out.gives(&wish, &Part { first: *line, end: line + 1, word, block: false }, made);
                }
                out.moves(&file, from + 1 + at, 1, 1, made.written(&wish.file, wish.line + line));
                continue;
            }
            if wish.adds && !code && !piece.word.is_empty() {
                out.gives(&wish, &piece, made);
            }
            let mut kept = None;
            let words = code && matches!(answers::of_script(&wish.name), Some(answers::Asked::Text { .. }));
            // where a function answers last, and with what
            let ending = there.last().filter(|_| code).map(|last| (from + 1 + last.first, last));
            let answer = ending.as_ref().and_then(|(first, last)| (*first..from + 1 + last.end).find_map(|at| Some((at, answered(all[at], words)?))));
            let nested = answer.is_some_and(|(at, _)| all[at].starts_with("     "));
            let asked = body.iter().position(|line| code && answering(line, "") != *line);
            // an answer given once more, after all of the game's, is the one that counts
            let given_anew = nested && !answer.is_some_and(|(at, _)| all[at].trim().starts_with("return")) && body.iter().all(|line| answering(line, "") == *line || line.trim().strip_prefix("reg0 = ").is_some_and(|value| answering(value, "") == value));
            if nested && !given_anew && asked.is_some() {
                // the game answers in more than one place: its answer is known when all of its lines are over
                let after = Wish { how: How::After, body: wish.body.clone(), file: wish.file.clone(), kind: wish.kind.clone(), name: wish.name.clone(), ..wish };
                match change_whole(&after, &file, &mut lines, out, made) {
                    Ok(()) => *text = lines.join("\n"),
                    Err(message) => refuse(&after, 0, &message, texts, made),
                }
                return;
            }
            // `result` is the answer, whatever the game's own lines call it
            let given = answer.map(|(_, given)| given.to_owned()).filter(|given| !nested && asked.is_some() && !given.is_empty() && !is_result(given));
            // a name the function itself gives a value; another one is a variable of the whole game, which stays as it is
            let own = |name: &str| says(all[from], name) || all[from + 1..end].iter().any(|line| line.trim_start().strip_prefix(name).is_some_and(|rest| rest.starts_with(" =")));
            let given = match given {
                Some(name) if own(&name) && !name.starts_with(|c: char| c.is_ascii_digit()) && !matches!(name.as_str(), "true" | "false") && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') => Some(name),
                Some(value) => {
                    // `return 0`: the answer is kept first, so that it can be changed
                    let (at, _) = answer.expect("it is given there");
                    // a text is kept in a register for texts
                    let (register, gives) = match all[at].trim() {
                        line if line.starts_with("return") => ("reg0", "    return reg0"),
                        line if line.starts_with("game.result_string") => ("s0", "    game.result_string = s0"),
                        _ => ("reg0", "    game.trigger_result = reg0"),
                    };
                    kept = Some((at, format!("    {register} = {value}"), gives));
                    (register == "s0").then(|| register.to_owned())
                }
                // the text stands in `s0` when the game has said all of its own
                None if words && !nested && asked.is_some() => Some("s0".to_owned()),
                None => None,
            };
            let opens = |line: &str| line.trim() == "on open {";
            let says_open = |lines: &[&str], part: &Part| lines[part.first..part.end].iter().position(|line| opens(line)).map(|n| part.first + n);
            let (mut first, mut last) = (piece.first, piece.end);
            let (at, instead) = if let Some(at) = instead_of {
                (at, 0)
            } else if let (Some(mine), Some(open)) = (says_open(&body, &piece), same.iter().find(|part| says_open(&all[from + 1..end], part).is_some())) {
                // a menu opens once: what is said goes after what the game does there
                (first, last) = (mine + 1, piece.end - 1);
                (from + open.end, 0)
            } else if let ([was], false) = (same.as_slice(), piece.block || matches!(piece.word.as_str(), "spawn" | "step")) {
                // a value said again is the new one
                (from + 1 + was.first, was.end - was.first)
            } else if piece.word == "option" {
                // the way out stays last; behind it the game keeps what only its makers see, marked `{!}`
                let options = || there.iter().filter(|part| part.word == "option");
                let makers = |part: &&Part| all[from + 1 + part.first..from + 1 + part.end].iter().any(|line| line.trim_start().starts_with("option ") && line.contains("\"{!}"));
                let last = options().rfind(|part| !makers(part)).or_else(|| options().next_back());
                (last.map_or(end, |last| from + 1 + last.first), 0)
            } else if let Some((at, _)) = answer.filter(|(at, _)| !nested || all[*at].trim().starts_with("return")) {
                // the answer is the last thing a function says
                (if nested { ending.expect("it is in there").0 } else { at + usize::from(kept.is_some()) }, 0)
            } else {
                (end, 0)
            };
            let new: Vec<String> = body[first..last].iter().map(|line| given.as_ref().map_or_else(|| (*line).to_owned(), |given| answering(line, given))).collect();
            let count = new.len();
            if let Some((at, keeps, gives)) = kept {
                gives.clone_into(&mut lines[at]);
                lines.insert(at, keeps);
                out.moves(&file, at, 1, 0, made.written(&file, at + 1));
            }
            lines.splice(at..at + instead, new);
            out.moves(&file, at, count, instead, made.written(&wish.file, wish.line + first));
        }
        *text = lines.join("\n");
    }
}

/// Says in the file the wish came from why it cannot be granted; `line` is counted from its first one.
fn refuse(wish: &Wish, line: usize, message: &str, texts: &mut Texts, made: &Extended) {
    let own = texts.iter_mut().find(|(file, _)| *file == wish.file).expect("the wish came from it");
    own.1 = Err(made.said(format!("{}: line {}: {message}", wish.file.display(), wish.line - 1 + line)));
}

/// `C:/mods/mine/camp.uw: line 3` inside of a message: `camp.uw line 3`.
pub(super) fn short(at: &str) -> String {
    let (file, line) = at.rsplit_once(": line ").unwrap_or((at, ""));
    format!("{} line {line}", Path::new(file).file_name().map_or(file.into(), |name| name.to_string_lossy()))
}

impl Extended {
    /// Where the modder took a thing out: `mine.uw: line 3`.
    pub(super) fn gone(&self, kind: &str, name: &str) -> Option<String> {
        self.placed.get(&(kind.to_owned(), name.to_owned())).filter(|(_, gone)| *gone).map(|(at, _)| at.clone())
    }

    /// All that is taken out: kind, name and where that is said.
    pub(super) fn all_gone(&self) -> impl Iterator<Item = (&str, &str, &str)> {
        self.placed.iter().filter(|(_, (_, gone))| *gone).map(|((kind, name), (at, _))| (kind.as_str(), name.as_str(), at.as_str()))
    }
}

impl Wish {
    /// What the modder wanted to do with it.
    fn verb(&self) -> &'static str {
        match self.how {
            How::Instead(_) => "override",
            How::Gone => "remove",
            _ => "extend",
        }
    }
}

/// Puts `new` in place of the lines `at..at + instead` of `file`. Each of them stands for a line of `from`, counted from
/// its line `first`.
fn put_in(lines: &mut Vec<String>, out: &mut Extended, file: &Path, (at, instead): (usize, usize), new: Vec<(String, usize)>, origin: &dyn Fn(&Extended, usize) -> (PathBuf, usize, String, Option<usize>)) {
    let origins: Vec<_> = new.iter().map(|(_, n)| origin(out, *n)).collect();
    lines.splice(at..at + instead, new.into_iter().map(|(line, _)| line));
    let mut instead = instead;
    let mut n = 0;
    if origins.is_empty() {
        out.moves(file, at, 0, instead, (file.to_path_buf(), at + 1, "", None));
    }
    while n < origins.len() {
        // lines that stand behind each other there and here go together
        let (from, first, of, card) = &origins[n];
        let count = 1 + origins[n + 1..].iter().zip(1..).take_while(|(one, by)| (&one.0, one.1, &one.2, &one.3) == (from, first + by, of, card)).count();
        out.moves(file, at + n, count, std::mem::take(&mut instead), (from.clone(), *first, of, *card));
        n += count;
    }
}

/// An `extend` that is about the whole of a thing.
fn change_whole(wish: &Wish, file: &Path, lines: &mut Vec<String>, out: &mut Extended, made: &Extended) -> Result<(), String> {
    let all: Vec<&str> = lines.iter().map(String::as_str).collect();
    let from = all.iter().position(|line| head(line).is_some_and(|(kind, name)| kind == wish.kind && name == wish.name)).expect("found above");
    let end = card_end(&all, from).ok_or("its last line is not found")?;
    let own: Vec<String> = lines[from + 1..end].to_vec();
    let theirs = |out: &Extended, n: usize| {
        let (file, line, of, card) = out.written(file, from + 2 + n);
        (file, line, of.to_owned(), card)
    };
    let mine = |_: &Extended, n: usize| {
        let (file, line, of, card) = made.written(&wish.file, wish.line + n);
        (file, line, of.to_owned(), card)
    };
    let here = made.said(format!("{}: line {}: ", wish.file.display(), wish.line - 1)).trim_end_matches([' ', ':']).to_owned();
    let key = (wish.kind.clone(), wish.name.clone());
    match &wish.how {
        How::Gone => {
            if let Some((there, false)) = out.placed.get(&key) {
                return Err(format!("{} is taken out here and gets another one in its place in {}; only one of the two can be", change::shown(&wish.kind, &wish.name), short(there)));
            }
            out.placed.insert(key, (here, true));
            // the lines stay, so that all others are where they were
            lines[from..=end].iter_mut().for_each(String::clear);
        }
        How::Instead(given) => {
            if let Some((there, _)) = out.placed.get(&key) {
                let again = if wish.kind == "script" { format!("; the game can run only one of the two: put both into one, or let one of them only add to it: `extend procedure {} after;`", pascal::camel(&wish.name, true)) } else { "; only one of the two can stand there: put both into one, or let one of them only add to it with `extend`".to_owned() };
                return Err(format!("{} is given another body in {} too{again}", change::shown(&wish.kind, &wish.name), short(there)));
            }
            out.placed.insert(key, (here.clone(), false));
            if wish.kind != "script" {
                let new = wish.body.iter().cloned().zip(0..).collect();
                put_in(lines, out, file, (from + 1, end - from - 1), new, &mine);
                return Ok(());
            }
            let new = change::instead(&wish.name, &lines[from], &own, &wish.body, given)?;
            out.clashes.extend(new.note.map(|note| format!("{here}: {note}")));
            if let Some((first, body)) = new.old {
                // the game's own stand behind all others, so that none of those gets another number
                let at = lines.len();
                let end_line = own.len();
                let old: Vec<(String, usize)> = [(first, 0)].into_iter().chain(body.into_iter().map(|(line, n)| (line, n + 1))).chain([("}".to_owned(), end_line + 1), (String::new(), end_line + 1)]).collect();
                let before = |out: &Extended, n: usize| {
                    let (file, line, of, card) = out.written(file, from + 1 + n);
                    (file, line, of.to_owned(), card)
                };
                put_in(lines, out, file, (at, 0), old, &before);
            }
            put_in(lines, out, file, (from + 1, end - from - 1), new.body, &mine);
            lines[from] = new.head;
        }
        How::After => {
            let (theirs_now, new) = change::after(&wish.name, &own, &wish.body);
            let count = theirs_now.len();
            if theirs_now.iter().map(|(line, _)| line).ne(own.iter()) {
                put_in(lines, out, file, (from + 1, end - from - 1), theirs_now, &theirs);
            }
            put_in(lines, out, file, (from + 1 + count, 0), new, &mine);
        }
        How::Before => {
            // what tells the kinds of what it is given stays ahead
            let told = own.iter().take_while(|line| line.starts_with("    var ") || line.starts_with("    params ") || line.trim().is_empty()).count();
            put_in(lines, out, file, (from + 1 + told, 0), change::before(&wish.body), &mine);
        }
        How::Add => unreachable!("it is added entry by entry"),
    }
    Ok(())
}

/// Added to the number of a line that is said as the modder wrote it.
pub const AS_WRITTEN: usize = 1_000_000;

/// `k.uw: line 16: …`, where that is the line as it is written: [`Extended::said`] is not to look for it in the plain
/// text of a file that could be read.
pub fn as_written(error: String) -> String {
    let Some((file, rest)) = error.split_once(": line ") else { return error };
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    match rest[..digits].parse::<usize>() {
        Ok(line) if line <= AS_WRITTEN => format!("{file}: line {}{}", line + AS_WRITTEN, &rest[digits..]),
        _ => error,
    }
}

/// The lines of a part, without blanks and comments.
fn code_of(wish: &Wish, part: &Part) -> String {
    wish.body[part.first..part.end].iter().map(|line| line.trim()).filter(|line| !line.is_empty() && !line.starts_with("//")).collect::<Vec<_>>().join("\n")
}

impl Extended {
    /// Did another file of the mod add another option of this name? [`Extended::gives`] tells that.
    fn is_another(&self, wish: &Wish, part: &Part, name: &str) -> bool {
        let there = self.given.get(&(wish.kind.clone(), wish.name.clone(), format!("option {name}")));
        there.is_some_and(|(at, was)| *was != code_of(wish, part) && at.split(": line ").next() != Some(&wish.file.display().to_string()))
    }

    /// Keeps where an `extend` gives a value or an option, and tells when another file already did.
    fn gives(&mut self, wish: &Wish, part: &Part, made: &Extended) {
        let said = code_of(wish, part);
        let option = part.word == "option";
        if part.block && !option || matches!(part.word.as_str(), "spawn" | "step") {
            // these stand beside each other
            return;
        }
        let first = wish.body[part.first..part.end].iter().position(|line| !line.trim().is_empty() && !line.trim().starts_with("//")).unwrap_or(0);
        let called = if option { said.split_whitespace().nth(1).unwrap_or("").to_owned() } else { part.word.clone() };
        let here = made.said(format!("{}: line {}: ", wish.file.display(), wish.line + part.first + first)).trim_end_matches([' ', ':']).to_owned();
        let key = (wish.kind.clone(), wish.name.clone(), if option { format!("option {called}") } else { one_name(&wish.kind, &called).to_owned() });
        // the kit's name of a field and the plain one say the same
        let value = |said: &str| said.strip_prefix(if option { "" } else { said.split_whitespace().next().unwrap_or_default() }).unwrap_or(said).to_owned();
        if let Some((there, was)) = self.given.get(&key)
            && value(was) != value(&said)
            && there.split(": line ").next() != here.split(": line ").next()
        {
            let what = if option { "both are in the menu" } else { "this one counts" };
            // as the modder writes them
            let as_said = |name: &str, big| if made.lines.contains_key(&wish.file) { pascal::camel(name, big) } else { name.to_owned() };
            self.clashes.push(format!("{here}: `{}` of `{}` is said in {there} too; {what}", as_said(&called, option), as_said(&wish.name, true)));
        }
        self.given.insert(key, (here, said));
    }

    /// The card of the game this one was made like, if any: what it knows beside its text holds for this one too.
    pub fn first_like(&self, kind: &str, name: &str) -> Option<&str> {
        let mut found = self.likes.get(&(kind.to_owned(), name.to_owned()))?;
        while let Some(next) = self.likes.get(&(kind.to_owned(), found.clone())) {
            found = next;
        }
        Some(found)
    }

    /// Whether something written in `from` now stands in these lines (from 1) of `file`.
    pub fn stands_in(&self, file: &Path, lines: std::ops::Range<usize>, from: &Path) -> bool {
        self.moved.iter().any(|moved| moved.file == file && moved.from == from && moved.at < lines.end && moved.at + moved.lines > lines.start)
    }

    /// Puts what a card of the modder's own kind stands for at the end of the file it is in. The lines it takes.
    pub fn lay(&mut self, file: &Path, text: &mut String, made: &Made, things: &Things) -> Result<std::ops::Range<usize>, String> {
        // a screen says it at its own line
        let here = made.lines.is_some() && made.from == file;
        let of = if here { String::new() } else { format!(" (in `{}`, {} line {})", made.card, file.display(), made.used) };
        let (plain, own) = pascal::read_lines(&made.text, things).map_err(|e| format!("{}: line {}: {}{of}", made.from.display(), made.line(e.line), e.message))?;
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        let (at, lines) = (text.matches('\n').count() + 1, plain.lines().count());
        text.push_str(&plain);
        text.push_str(if plain.ends_with('\n') { "" } else { "\n" });
        self.moved.push(Moved { file: file.to_path_buf(), at, lines, instead: 0, from: made.from.clone(), from_line: 1, of, card: Some(self.cards.len()) });
        self.cards.push((1, own.into_iter().map(|line| made.line(line)).collect()));
        Ok(at..at + lines)
    }

    /// `lines` lines come in front of the line `at` (from 0) of `file`, for the `instead` that stood there.
    fn moves(&mut self, file: &Path, at: usize, lines: usize, instead: usize, (from, from_line, of, card): Written) {
        let (mut inside, mut rest) = (false, Vec::new());
        for moved in self.moved.iter_mut().filter(|moved| moved.file == file) {
            if (at + 1..at + 1 + instead).contains(&moved.at) {
                // it began in what is replaced
                inside = true;
                let cut = (at + 1 + instead - moved.at).min(moved.lines);
                (moved.at, moved.lines, moved.from_line) = (at + 1 + lines, moved.lines - cut, moved.from_line + cut);
            } else if moved.at > at {
                moved.at = moved.at + lines - instead;
            } else if at + 1 < moved.at + moved.lines {
                // these came from elsewhere themselves: one part stays before, one comes behind
                inside = true;
                let before = at + 1 - moved.at;
                let behind = moved.lines.saturating_sub(before + instead);
                rest.push(Moved { at: at + 1 + lines, lines: behind, instead: 0, from_line: moved.from_line + before + instead, ..moved.clone() });
                moved.lines = before;
            }
        }
        self.moved.extend(rest);
        self.moved.push(Moved { file: file.to_path_buf(), at: at + 1, lines, instead: if inside { 0 } else { instead }, from, from_line, of: of.to_owned(), card });
    }

    /// `file` is read, and its plain text has these lines of it.
    pub fn reads(&mut self, file: &Path, lines: Vec<usize>) {
        self.lines.insert(file.to_path_buf(), lines);
    }

    /// Where what stands in `line` of `file` comes from: a line of that file's, or that card's, plain text.
    fn written(&self, file: &Path, line: usize) -> Written<'_> {
        let mut own = line;
        for moved in self.moved.iter().filter(|moved| moved.file == file) {
            if (moved.at..moved.at + moved.lines).contains(&line) {
                return (moved.from.clone(), moved.from_line + line - moved.at, &moved.of, moved.card);
            }
            if line >= moved.at + moved.lines {
                own = own + moved.instead - moved.lines;
            }
        }
        (file.to_path_buf(), own, "", None)
    }

    /// `camp.uw: line 40: …` as the file and line the modder wrote it in.
    /// A line past [`AS_WRITTEN`] is one of the file as it is.
    pub fn said(&self, error: String) -> String {
        let error = self.placed(error);
        // `camp.uw: line 40: …`, with the names as that line has them
        let Some((place, message)) = error.split_once(": line ").and_then(|(file, rest)| {
            let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
            let message = rest[digits..].strip_prefix(": ")?;
            Some(((file, rest[..digits].parse::<usize>().ok()?), message))
        }) else {
            return error;
        };
        let text = std::fs::read_to_string(place.0.trim_start()).unwrap_or_default();
        let line = text.lines().nth(place.1.saturating_sub(1)).unwrap_or_default();
        format!("{}: line {}: {}", place.0, place.1, pascal::hints::told(&change::said(message), line, &text, &self.things))
    }

    /// [`Extended::said`] for a place alone: nothing is read for it.
    pub fn placed(&self, error: String) -> String {
        let Some((file, rest)) = error.split_once(": line ") else { return error };
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        let path = Path::new(file.trim_start());
        match rest[..digits].parse() {
            Ok(line) if line > AS_WRITTEN => format!("{file}: line {}{}", line - AS_WRITTEN, &rest[digits..]),
            Ok(line) if self.lines.contains_key(path) || self.moved.iter().any(|moved| moved.file == path) => {
                let (file, line, of, card) = self.written(path, line);
                let on = |lines: &Vec<usize>| lines.get(line.saturating_sub(1)).copied().unwrap_or(line);
                let line = match card {
                    Some(card) => self.cards[card].0 + on(&self.cards[card].1) - 1,
                    None => self.lines.get(&file).map_or(line, on),
                };
                format!("{}: line {line}{}{of}", file.display(), &rest[digits..])
            }
            _ => error,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(game: &str, own: &str) -> (String, String, Extended) {
        let mut texts = vec![(PathBuf::from("camp.uw"), Ok(game.to_owned())), (PathBuf::from("own.uw"), Ok(own.to_owned()))];
        let extended = put(&mut texts, Extended::default());
        let mut texts = texts.into_iter().map(|(_, text)| text.unwrap_or_else(|error| error));
        (texts.next().unwrap(), texts.next().unwrap(), extended)
    }

    const CAMP: &str = "menu camp {\n    text \"Hi\"\n    on open {\n        a = 1\n    }\n    option go \"Go\" {\n        b = 1\n    }\n\n    option leave \"Leave\" {\n    }\n}\n";

    #[test]
    fn a_card_like_another_says_only_what_is_new() {
        let game = "troop footman {\n    name \"Footman\"\n    attributes {strength 7, level 14}\n    items [spear]\n}\n";
        let own = "troop captain like guard {\n    level 30\n}\n\ntroop guard like footman {\n    name \"Guard\"\n    level 20\n}\n";
        let (same, own, extended) = run(game, own);
        assert_eq!(same, game);
        let cards: Vec<&str> = own.split("\n\n").map(str::trim).filter(|card| !card.is_empty()).collect();
        assert_eq!(
            cards,
            [
                "troop guard {\n    name \"Guard\"\n    attributes {strength 7, level 20}\n    items [spear]\n}",
                "troop captain {\n    name \"Guard\"\n    attributes {strength 7, level 30}\n    items [spear]\n}",
            ]
        );
        let at = |line: &str| own.lines().position(|there| there.contains(line)).unwrap() + 1;
        assert_eq!(extended.said(format!("own.uw: line {}: x", at("name \"Guard\""))), "own.uw: line 6: x");
        assert_eq!(extended.said(format!("own.uw: line {}: x", at("troop guard {"))), "own.uw: line 5: x");
        assert_eq!(extended.said(format!("own.uw: line {}: x", at("items"))), "camp.uw: line 4: x");
    }

    #[test]
    fn what_nothing_can_be_like_is_said() {
        let refused = |own: &str| run("troop footman {\n    name \"Footman\"\n}\n", own).1;
        assert_eq!(refused("\ntroop guard like fotman {\n}\n"), "own.uw: line 2: there is no troop called `fotman` to be like");
        assert!(refused("troop guard like guard {\n}\n").contains("no troop called `guard`"));
        assert_eq!(refused("\ntrop guard like footman {\n}\n"), "own.uw: line 2: `Footman` is a troop: `troop Guard like Footman;`");
        assert!(refused("troop a like b {\n}\n\ntroop b like a {\n}\n").contains("to be like"));
        assert!(refused("town mine like praven {\n}\n").contains("needs no `like`"));
    }

    #[test]
    fn an_option_comes_before_the_way_out_with_the_makers_own_behind_it() {
        let camp = CAMP.replace("    option leave \"Leave\" {\n    }\n", "    option leave \"Leave\" {\n    }\n\n    option cheat \"{!}CHEAT\" {\n    }\n");
        let (game, ..) = run(&camp, "extend menu camp {\n    option tell \"Tell\" {\n        d = 1\n    }\n}\n");
        let at = |word: &str| game.find(&format!("option {word}")).unwrap();
        assert!(at("go") < at("tell") && at("tell") < at("leave") && at("leave") < at("cheat"), "{game}");
    }

    #[test]
    fn an_option_comes_before_the_way_out_and_an_error_names_the_file_it_was_written_in() {
        let (game, own, extended) = run(CAMP, "// mine\nextend menu camp {\n    text \"Ho\"\n    on open {\n        c = 2\n    }\n    option tell \"Tell\" {\n        d = 1\n    }\n}\n");
        assert_eq!(
            game,
            "menu camp {\n    text \"Ho\"\n    on open {\n        a = 1\n        c = 2\n    }\n    option go \"Go\" {\n        b = 1\n    }\n    option tell \"Tell\" {\n        d = 1\n    }\n\n    option leave \"Leave\" {\n    }\n}\n"
        );
        assert!(own.starts_with("// mine\n") && !own.contains("extend"), "{own}");
        assert_eq!(extended.said("camp.uw: line 11: bad".into()), "own.uw: line 8: bad");
        assert_eq!(extended.said("camp.uw: line 5: bad".into()), "own.uw: line 5: bad");
        // the game's own lines are where they were
        assert_eq!(extended.said("camp.uw: line 8: bad".into()), "camp.uw: line 7: bad");
        assert_eq!(extended.said("camp.uw: line 14: bad".into()), "camp.uw: line 10: bad");
        assert_eq!(extended.said("other.uw: line 14: bad".into()), "other.uw: line 14: bad");
    }

    #[test]
    fn a_card_of_an_own_kind_that_is_added_to_keeps_its_lines() {
        let (of, file) = (" (in x)".to_owned(), PathBuf::from("camp.uw"));
        let made = Extended { moved: vec![Moved { file: file.clone(), at: 4, lines: 5, instead: 0, from: "kind.uw".into(), from_line: 10, of, card: None }], ..Extended::default() };
        let own = "a\nextend troop b {\n    x 1\n    y 2\n}\n";
        let mut texts = vec![(file, Ok("\n\n\ntroop b {\n    x 0\n    z 3\n    w 4\n}\nlast\n".to_owned())), (PathBuf::from("own.uw"), Ok(own.to_owned()))];
        let extended = put(&mut texts, made);
        assert_eq!(texts[0].1.as_deref(), Ok("\n\n\ntroop b {\n    x 1\n    z 3\n    w 4\n    y 2\n}\nlast\n"));
        let said = |line: usize| extended.said(format!("camp.uw: line {line}: bad"));
        assert_eq!([said(5), said(6), said(7)], ["own.uw: line 3: bad", "kind.uw: line 12: bad (in x)", "kind.uw: line 13: bad (in x)"]);
        assert_eq!([said(8), said(9), said(10)], ["own.uw: line 4: bad", "kind.uw: line 14: bad (in x)", "camp.uw: line 4: bad"]);
    }

    #[test]
    fn a_thing_written_twice_is_said_where_the_modder_wrote_it() {
        let own = "menu camp {\n    text \"x\"\n}\n";
        let texts = [(PathBuf::from("a.uw"), Ok(own.to_owned())), (PathBuf::from("camp.uw"), Ok(CAMP.to_owned()))];
        assert_eq!(twice(&texts), ["a.uw: line 1: there is already a menu called `camp`, in camp.uw; to add to it write `extend` in front of the first line, to put this one in its place `override`"]);
        let texts = [(PathBuf::from("camp#1.uw"), Ok(CAMP.to_owned())), (PathBuf::from("camp#2.uw"), Ok(CAMP.to_owned()))];
        assert!(twice(&texts).is_empty());
    }

    #[test]
    fn a_value_among_others_is_said_alone() {
        let game = "troop farmer {\n    level = 1\n    attributes {strength 7, agility 5}\n}\n";
        let (game, _, extended) = run(game, "extend troop farmer {\n\n    agility 30\n}\n");
        assert_eq!(game, "troop farmer {\n    level = 1\n    attributes {strength 7, agility 30}\n}\n");
        assert_eq!(extended.said("camp.uw: line 3: bad".into()), "own.uw: line 3: bad");
    }

    #[test]
    fn two_files_that_say_another_thing_of_one_value_are_told() {
        let clashes = |one: &str, two: &str| {
            let mut texts = [("camp.uw", CAMP), ("one.uw", one), ("two.uw", two)].map(|(file, text)| (PathBuf::from(file), Ok(text.to_owned())));
            put(&mut texts, Extended::default()).clashes
        };
        let text = |said: &str| format!("extend menu camp {{\n    text \"{said}\"\n}}\n");
        assert_eq!(clashes(&text("Ho"), &format!("\n{}", text("Hey"))), ["two.uw: line 3: `text` of `camp` is said in one.uw: line 2 too; this one counts"]);
        assert!(clashes(&text("Ho"), &text("Ho")).is_empty());
        // the kit's name of a field and the plain one are one field
        let sound = |field: &str, said: &str| format!("extend sound horn {{\n    {field} [\"{said}\"]\n}}\n");
        let horn = "sound horn {\n    flags = 0\n    files [\"horn.ogg\"]\n}\n";
        let mut texts = [("horn.uw", horn.to_owned()), ("one.uw", sound("files", "a.ogg")), ("two.uw", sound("field_3", "b.ogg"))].map(|(file, text)| (PathBuf::from(file), Ok(text)));
        assert_eq!(put(&mut texts, Extended::default()).clashes.len(), 1);
        let mut texts = [("horn.uw", horn.to_owned()), ("one.uw", sound("files", "a.ogg")), ("two.uw", sound("field_3", "a.ogg"))].map(|(file, text)| (PathBuf::from(file), Ok(text)));
        assert!(put(&mut texts, Extended::default()).clashes.is_empty());
        let option = |name: &str, does: &str| format!("extend menu camp {{\n    option {name} \"Go\" {{\n        {does}\n    }}\n}}\n");
        assert_eq!(clashes(&option("bank", "a = 1"), &option("bank", "b = 1")), ["two.uw: line 2: `bank` of `camp` is said in one.uw: line 2 too; both are in the menu"]);
        assert!(clashes(&option("bank", "a = 1"), &option("inn", "b = 1")).is_empty());
        let opens = "extend menu camp {\n    on open {\n        c = 2\n    }\n}\n";
        assert!(clashes(opens, &opens.replace('2', "3")).is_empty(), "both stand there, one after the other");
    }

    #[test]
    fn a_function_goes_on_and_what_is_not_there_is_said() {
        let (game, ..) = run("fn pay(who) {\n    a = 1\n}\n", "extend fn pay {\n    b = 2\n}\n");
        assert_eq!(game, "fn pay(who) {\n    a = 1\n    b = 2\n}\n");
        let (game, ..) = run("fn pay(who) {\n    a = 1\n    return a\n}\n", "extend fn pay {\n    b = 2\n}\n");
        assert_eq!(game, "fn pay(who) {\n    a = 1\n    b = 2\n    return a\n}\n");
        // the game has the answer once it is handed over: what is added stands before that
        let wage = "fn wage(who) {\n    result = a\n    game.trigger_result = result\n}\n";
        let (game, ..) = run(wage, "extend fn wage {\n    result *= 2\n}\n");
        assert_eq!(game, "fn wage(who) {\n    result = a\n    result *= 2\n    game.trigger_result = result\n}\n");
        let (game, ..) = run(&wage.replace("result = result", "result = shown").replace("  result = a", "  shown = a"), "extend fn wage {\n    result = max(result, who.result)\n}\n");
        assert!(game.contains("    shown = max(shown, who.result)\n    game.trigger_result = shown\n"), "{game}");
        // a variable of the whole game is read for the answer, never changed with it
        let (game, ..) = run("fn cheat() {\n    return cheat_mode\n}\n", "extend fn cheat {\n    reg0 = 1\n}\n");
        assert_eq!(game, "fn cheat() {\n    reg0 = cheat_mode\n    reg0 = 1\n    return reg0\n}\n");
        // a text the game gives in several places is given once more, after them
        let lines = "fn game_get_statistics_line(n) {\n    if n == 0 {\n        game.result_string = \"a\"\n    }\n}\n";
        let (game, ..) = run(lines, "extend fn game_get_statistics_line {\n    reg0 = \"b\"\n}\n");
        assert!(game.ends_with("    }\n    reg0 = \"b\"\n}\n"), "{game}");
        let (game, _, extended) = run(&wage.replace("result = result", "result = 0"), "extend fn wage {\n    result = 5\n}\n");
        assert_eq!(game, "fn wage(who) {\n    result = a\n    reg0 = 0\n    result = 5\n    game.trigger_result = reg0\n}\n");
        assert_eq!(extended.said("camp.uw: line 4: bad".into()), "own.uw: line 2: bad");
        // where it answers in several places the change comes behind all of them
        let two = "fn wage(who) {\n    if who > 1 {\n        return 1\n    }\n}\n";
        assert_eq!(run(two, "extend fn wage {\n    a = 1\n}\n").0, "fn wage(who) {\n    a = 1\n    if who > 1 {\n        return 1\n    }\n}\n");
        let (game, ..) = run(two, "extend fn wage {\n    result = 5\n}\n");
        assert_eq!(game, "fn wage(who) {\n    if who > 1 {\n        reg0 = 1\n    }\n    // uw_after\n    uw__answer = reg0\n    uw__answer = 5\n    // uw_over\n    reg0 = uw__answer\n}\n");
        let (_, own, _) = run("fn pay() {\n}\n", "extend fn pay {\n    uw_remove\n}\n\nextend fn pay {\n    a = 1\n}\n");
        assert_eq!(own, "own.uw: line 5: procedure `Pay` is taken out in own.uw line 1, so nothing can be done with it here");
        let (_, own, _) = run(CAMP, "\nextend menu kamp {\n    text \"x\"\n}\n");
        assert_eq!(own, "own.uw: line 2: there is no menu called `Kamp` to extend; did you mean `Camp`?");
    }
}
