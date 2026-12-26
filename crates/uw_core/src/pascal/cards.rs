//! The modder's own kinds of card: `card Guard(level, wage := 10); begin … end;` says once what a guard is made of (a
//! troop, his talk, what happens each day), and `guard RedJack; begin level := 20; end;` makes one. In the first,
//! `Self` is the card that is made (`Self.number` its number among them, see `rows.rs`), `Self.level` what it says, and `SelfShop` a name of its own: `RedJackShop`.

use std::collections::BTreeMap;
use std::ops::Range;
use std::path::{Path, PathBuf};

use super::front::{Front, Knows, Said, Laid, Reading, Wrong};
use super::token::{camel, next, snake, text_end, Error, Token};

#[derive(Debug, Clone)]
pub(super) struct Kind {
    pub(super) file: PathBuf,
    /// what a card of it says, and what stands when it does not
    pub(super) says: Vec<(String, Option<String>)>,
    body: String,
    /// the file's line the body begins in
    pub(super) line: usize,
    /// `troop`, when a `troop Self;` stands in it: all else a card says goes there
    pub(super) own: Option<String>,
}

/// The kinds of card a project has made.
#[derive(Debug, Clone, Default)]
pub struct Cards {
    /// by name; when several files tell one, the first by path counts
    pub(super) kinds: BTreeMap<String, Kind>,
    /// the kinds that do not count
    more: Vec<(String, Kind)>,
    /// the names of the game's own things: a quest not among them is the modder's
    theirs: std::sync::Arc<std::collections::HashSet<String>>,
    /// and what each of them is
    are: std::sync::Arc<std::collections::HashMap<String, String>>,
    /// the cards of those kinds, by file
    pub(super) rows: Vec<super::rows::Row>,
    /// `const ports = [Tihr, Praven];`: the lists a mod has under a name, asked like the cards of a kind (`rows.rs`)
    pub(super) lists: BTreeMap<String, super::rows::List>,
}

/// What one card stands for.
#[derive(Debug, Clone, PartialEq)]
pub struct Made {
    /// `guard RedJack`
    pub card: String,
    /// the line it stands in
    pub used: usize,
    pub text: String,
    /// where the text's first line comes from
    pub from: PathBuf,
    pub from_line: usize,
    /// the file's line of each line of the text, when they do not simply follow one another
    pub lines: Option<Vec<usize>>,
    /// `guard`, `RedJack` and what it says
    pub kind: String,
    pub name: String,
    pub says: BTreeMap<String, String>,
}

impl Made {
    /// The line of its file that a line of its text (from 1) comes from.
    pub fn line(&self, line: usize) -> usize {
        match &self.lines {
            Some(lines) => lines.get(line.saturating_sub(1)).or(lines.last()).copied().unwrap_or(self.from_line),
            None => self.from_line + line - 1,
        }
    }
}

pub(super) struct Piece {
    pub(super) token: Token,
    pub(super) at: Range<usize>,
    pub(super) line: usize,
}

/// The words and signs of a text; notes are left out.
pub(super) fn pieces(text: &str, from: usize, first: usize) -> Vec<Piece> {
    let (mut at, mut line) = (from, first);
    let mut out = Vec::new();
    while let Some(c) = text[at..].chars().next() {
        let rest = &text[at..];
        if c == '\n' {
            line += 1;
            at += 1;
        } else if rest.starts_with("//") {
            at += rest.find('\n').unwrap_or(rest.len());
        } else if rest.starts_with("(*") {
            let len = rest.find("*)").map_or(rest.len(), |end| end + 2);
            line += rest[..len].matches('\n').count();
            at += len;
        } else if c == '\'' || c == '"' {
            // one that is still being written goes to the end of its line
            let (len, inside) = text_end(rest, true).map_or_else(|| rest.find('\n').map_or((rest.len(), rest.len()), |n| (n, n)), |len| (len, len - 1));
            out.push(Piece { token: Token::Text(rest[1..inside].to_owned()), at: at..at + len, line });
            at += len;
        } else if let Some((token, len)) = next(rest, text[..at].chars().next_back()).filter(|_| !c.is_whitespace()) {
            out.push(Piece { token, at: at..at + len, line });
            at += len;
        } else {
            at += c.len_utf8();
        }
    }
    out
}

pub(super) fn word(piece: &Piece) -> Option<&str> {
    match &piece.token {
        Token::Word(word) => Some(word),
        _ => None,
    }
}

pub(super) fn is(piece: Option<&Piece>, sign: &str) -> bool {
    piece.is_some_and(|piece| matches!(&piece.token, Token::Sign(said) if *said == sign))
}

/// The first piece behind the `end` of the `begin` at `from`.
pub(super) fn past_end(pieces: &[Piece], from: usize) -> Option<usize> {
    let mut depth = 0;
    for (n, piece) in pieces.iter().enumerate().skip(from) {
        match word(piece).map(str::to_ascii_lowercase).as_deref() {
            Some("begin" | "case") => depth += 1,
            Some("end") => {
                depth -= 1;
                if depth == 0 {
                    return Some(n + 1);
                }
            }
            _ => {}
        }
    }
    None
}

/// Where the piece ends, with the `;` behind it.
pub(super) fn behind(pieces: &[Piece], last: usize) -> usize {
    pieces.get(last + 1).filter(|next| is(Some(next), ";")).unwrap_or(&pieces[last]).at.end
}

/// Takes a part out of a text; what follows it stays on its line.
pub(super) fn blank(text: &mut String, part: Range<usize>) {
    // as many bytes as there were, so the places of the others stay
    let lines: String = text[part.clone()].bytes().map(|b| if b == b'\n' { '\n' } else { ' ' }).collect();
    text.replace_range(part, &lines);
}

/// The lines whose first word is `word`: where they start, and which they are.
fn lines_of<'t>(text: &'t str, meant: &'t dyn Fn(&str) -> bool) -> impl Iterator<Item = (usize, usize)> + 't {
    let mut at = 0;
    text.split_inclusive('\n').enumerate().filter_map(move |(n, line)| {
        let start = at;
        at += line.len();
        let end = line.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).unwrap_or(line.len());
        (line[end..].starts_with(' ') && line.starts_with(|c: char| c.is_ascii_alphabetic()) && meant(&line[..end])).then_some((start, n + 1))
    })
}

/// The step of `front.rs`: the kinds of card a file tells, and its lists.
pub(super) fn learn(front: &mut Front, reading: &Reading, laid: &Laid) -> Result<(), Error> {
    front.cards.learn(reading.file, &laid.text, &|word| reading.game.begins(word))
}

impl Knows for Cards {
    fn told_by(&self, file: &Path) -> Vec<Said> {
        let told = |name: &str, all: String| Said { name: name.to_owned(), all, elsewhere: true };
        let kinds = self.kinds.iter().chain(self.more.iter().map(|(name, kind)| (name, kind))).filter(|(_, kind)| kind.file == file);
        let mut out: Vec<Said> = kinds.map(|(name, kind)| told(name, format!("{:?} {:?} {}", kind.says, kind.own, kind.body))).collect();
        out.extend(self.lists.iter().filter(|(_, list)| list.file == file).map(|(name, list)| told(name, format!("{:?}", list.items))));
        // who asks for a card asks by its kind, or by its own name
        for (n, row) in self.rows.iter().enumerate().filter(|(_, row)| row.file == file) {
            out.extend([row.kind.as_str(), &snake(&row.name)].map(|name| told(name, format!("{n} {} {:?}", row.name, row.says))));
        }
        out
    }
}

/// The text without the kinds and without the cards, and what those stand for.
pub(super) fn lay(front: &Front, file: &Path, laid: &mut Laid) -> Result<(), Wrong> {
    let cards = &front.cards;
    let rest = kinds_in(file, &laid.text, &mut |name, line, _| {
        let more = cards.more.iter().filter(|(more, _)| *more == name).map(|(_, kind)| kind);
        if let Some(other) = cards.kinds.get(&name).into_iter().chain(more).find(|kind| kind.file != file) {
            laid.also.push(Error { line, message: format!("there is already a kind of card called `{}`{}", camel(&name, false), also_in(file, Some(&other.file))) });
        }
        Ok(())
    })?;
    // a quest that has the name of a troop of the game's is new all the same
    let own = front.names.apart_in(file);
    let is = |name: &str| front.names.is(name).unwrap_or_else(|| cards.are.get(name).cloned());
    (laid.text, laid.made) = if own.is_empty() {
        cards.lay(file, &rest, &is)?
    } else {
        let mut cards = cards.clone();
        std::sync::Arc::make_mut(&mut cards.theirs).retain(|name| !own.contains(name.as_str()));
        cards.lay(file, &rest, &is)?
    };
    Ok(())
}

/// `, in workshop.uw`: the other file that tells the same.
pub(super) fn also_in(file: &Path, other: Option<&PathBuf>) -> String {
    let name = other.filter(|other| *other != file).and_then(|other| other.file_name());
    name.map_or(String::new(), |name| format!(", in {}", name.to_string_lossy()))
}

/// Tells of every `card …` in a file, its name and the line it begins in, and gives the text without them.
fn kinds_in(file: &Path, text: &str, found: &mut dyn FnMut(String, usize, Kind) -> Result<(), Error>) -> Result<String, Error> {
    let mut out = text.to_owned();
    for (start, first) in lines_of(text, &|word| word.eq_ignore_ascii_case("card")) {
        let wrong = |line: usize, message: String| Err(Error { line, message });
        let pieces = pieces(text, start, first);
        let Some(name) = pieces.get(1).and_then(word).map(snake) else {
            return wrong(first, "a kind of card needs a name: `card Guard(level);`".into());
        };
        let mut says = Vec::new();
        let mut n = 2;
        if is(pieces.get(n), "(") {
            n += 1;
            while let Some(one) = pieces.get(n).and_then(word) {
                let from = n + 2;
                n += 1;
                let mut usual = None;
                if is(pieces.get(n), ":=") {
                    n = value_end(&pieces, from);
                    usual = Some(said(text, &pieces[from..n]));
                }
                says.push((snake(one), usual));
                if !is(pieces.get(n), ",") {
                    break;
                }
                n += 1;
            }
            if !is(pieces.get(n), ")") {
                return wrong(pieces.get(n).map_or(first, |piece| piece.line), "what a card says is told like this: `card Guard(level, wage := 10);`".into());
            }
            n += 1;
        }
        if is(pieces.get(n), ";") {
            n += 1;
        }
        // `card Prey(what, meat);` alone: a table of the modder's, asked with `Prey[n].what`
        if !pieces.get(n).and_then(word).is_some_and(|word| word.eq_ignore_ascii_case("begin")) && is(pieces.get(n - 1), ";") {
            blank(&mut out, start..pieces[n - 1].at.end);
            found(name, first, Kind { file: file.to_path_buf(), says, body: String::new(), line: pieces[n - 1].line, own: None })?;
            continue;
        }
        let end = pieces.get(n).and_then(word).filter(|word| word.eq_ignore_ascii_case("begin")).and_then(|_| past_end(&pieces, n));
        let Some(end) = end else {
            return wrong(first, format!("what a `{}` is made of stands between `begin` and `end;` below this", camel(&name, false)));
        };
        let inside = &pieces[n + 1..end - 1];
        let own = inside.windows(2).find_map(|two| match (word(&two[0]), word(&two[1])) {
            (Some(kind), Some("Self")) if !matches!(kind, "with" | "do" | "if" | "in" | "then" | "not" | "and" | "or") => Some(snake(kind)),
            _ => None,
        });
        // whole lines, so what is wrong in one is found again
        let (from, line) = (pieces[n].at.end, pieces[n].line);
        let body = text[from..pieces[end - 1].at.start].to_owned();
        blank(&mut out, start..behind(&pieces, end - 1));
        found(name, first, Kind { file: file.to_path_buf(), says, body, line, own })?;
    }
    Ok(out)
}

impl Cards {
    /// `things`: everything the game itself has.
    pub fn of_game(things: &super::Things) -> Cards {
        Cards { theirs: std::sync::Arc::new(things.names().map(str::to_owned).collect()), are: std::sync::Arc::new(things.kinds.clone()), ..Cards::default() }
    }

    /// The names of the game's own things of a kind.
    pub(super) fn of_kind<'k>(&'k self, kind: &'k str) -> impl Iterator<Item = &'k str> {
        self.are.iter().filter(move |(_, is)| *is == kind).map(|(name, _)| name.as_str())
    }

    /// Remembers the `card …` and the lists of a file, in place of what it told before. `taken`: words that begin
    /// something already.
    pub(super) fn learn(&mut self, file: &Path, text: &str, taken: &dyn Fn(&str) -> bool) -> Result<(), Error> {
        self.learn_lists(file, text);
        let mut before: Vec<(String, Kind)> = self.kinds.extract_if(.., |_, kind| kind.file == file).collect();
        before.extend(self.more.extract_if(.., |(_, kind)| kind.file == file));
        let (mut now, mut wrong) = (Vec::<(String, Kind)>::new(), None);
        let read = kinds_in(file, text, &mut |name, line, kind| {
            if taken(&name) || now.iter().any(|(there, _)| *there == name) {
                wrong.get_or_insert(Error { line, message: format!("there is already a kind of card called `{}`", camel(&name, false)) });
            } else {
                now.push((name, kind));
            }
            Ok(())
        });
        if read.is_err() {
            // somebody is typing in it; its cards are still there
            before.retain(|(name, _)| !now.iter().any(|(there, _)| there == name));
            now.append(&mut before);
        }
        self.more.extend(now);
        self.more.sort_by(|(_, a), (_, b)| a.file.cmp(&b.file));
        // the first by path counts
        for (name, kind) in std::mem::take(&mut self.more).into_iter().chain(std::mem::take(&mut self.kinds)) {
            match self.kinds.get_mut(&name) {
                Some(first) if kind.file < first.file => self.more.push((name, std::mem::replace(first, kind))),
                Some(_) => self.more.push((name, kind)),
                None => drop(self.kinds.insert(name, kind)),
            }
        }
        if let Some(wrong) = wrong {
            return Err(wrong);
        }
        read.map(drop)
    }

    /// The text without the cards of these kinds and without its screens, and what each stands for. `is`: what kind of
    /// thing a name is.
    pub(super) fn lay(&self, file: &Path, text: &str, is: &dyn Fn(&str) -> Option<String>) -> Result<(String, Vec<Made>), Error> {
        let (rest, mut screens) = super::screens::lay(file, text)?;
        let (rest, own) = self.lay_own(file, &rest, is)?;
        screens.extend(own);
        let (rest, mut made) = self.lay_cards(&rest)?;
        // a kind of card may have a screen of its own
        for one in &mut made {
            let (text, own) = super::screens::lay(&one.from, &one.text).map_err(|e| Error { line: one.used, message: format!("{} (in `{}`, line {} of its kind)", e.message, one.card, e.line) })?;
            let (text, more) = self.lay_own(&one.from, &text, is).map_err(|e| Error { line: one.used, message: format!("{} (in `{}`, line {} of its kind)", e.message, one.card, e.line) })?;
            one.text = text;
            screens.extend(own.into_iter().chain(more).map(|mut screen| {
                let lines = screen.lines.iter_mut().flatten();
                lines.for_each(|line| *line = one.line(*line));
                (screen.used, screen.card) = (one.used, one.card.clone());
                screen
            }));
        }
        made.extend(screens);
        Ok((rest, made))
    }

    /// The quests and missions of the modder's own that say what happens in them.
    fn lay_own(&self, file: &Path, text: &str, is: &dyn Fn(&str) -> Option<String>) -> Result<(String, Vec<Made>), Error> {
        let (rest, mut made) = super::quests::lay(file, text, &self.theirs, is)?;
        let (rest, missions) = super::missions::lay(file, &rest, &self.theirs)?;
        made.extend(missions);
        Ok((rest, made))
    }

    fn lay_cards(&self, text: &str) -> Result<(String, Vec<Made>), Error> {
        let mut out = text.to_owned();
        let mut made = Vec::new();
        if self.kinds.is_empty() {
            return Ok((out, made));
        }
        let mut heads = Vec::new();
        for (start, first) in lines_of(text, &|word| self.kinds.contains_key(&snake(word))) {
            let pieces = pieces(text, start, first);
            let kind_word = snake(word(&pieces[0]).unwrap_or_default());
            let kind = &self.kinds[&kind_word];
            let shown = camel(&kind_word, false);
            let wrong = |line: usize, message: String| Err(Error { line, message });
            let Some(name) = pieces.get(1).and_then(word) else {
                return wrong(first, format!("a `{shown}` needs a name: `{shown} RedJack;`"));
            };
            let mut n = 2 + usize::from(is(pieces.get(2), ";"));
            let mut given: BTreeMap<String, String> = BTreeMap::new();
            let mut more = None;
            let head = start..pieces[n - 1].at.end;
            let mut end = head.end;
            if pieces.get(n).and_then(word).is_some_and(|word| word.eq_ignore_ascii_case("begin")) {
                let Some(past) = past_end(&pieces, n) else { return wrong(first, format!("`end;` is missing for `{shown} {name}`")) };
                let last = past - 1;
                n += 1;
                let mut parts = Vec::new();
                while n < last {
                    let one = word(&pieces[n]).map(snake).filter(|one| is(pieces.get(n + 1), ":=") && kind.says.iter().any(|(said, _)| said == one));
                    let from = n;
                    if let Some(one) = one {
                        n = value_end(&pieces[..last], n + 2);
                        given.insert(one, said(text, &pieces[from + 2..n]));
                        n += usize::from(is(pieces.get(n), ";"));
                        parts.push(pieces[from].at.start..pieces[n - 1].at.end);
                        continue;
                    }
                    if !is(pieces.get(n), ";") {
                        more.get_or_insert((pieces[n].line, word(&pieces[n]).unwrap_or_default().to_owned()));
                    }
                    // all of it, whatever it holds
                    let mut depth = 0;
                    while n < last && (depth > 0 || !is(pieces.get(n), ";")) {
                        depth += match word(&pieces[n]).map(str::to_ascii_lowercase).as_deref() {
                            Some("begin") => 1,
                            Some("end") => -1,
                            _ => 0,
                        };
                        n += 1;
                    }
                    n += 1;
                }
                end = behind(&pieces, last);
                if more.is_some() {
                    parts.into_iter().for_each(|part| blank(&mut out, part));
                }
            }
            match (&more, &kind.own) {
                (None, _) => blank(&mut out, start..end),
                // the rest is said of the card itself, as if it stood there
                (Some(_), Some(own)) => heads.push((head, format!("extend {own} {name};"))),
                (Some((line, what)), None) => {
                    let there: Vec<String> = kind.says.iter().map(|(said, _)| format!("`{}`", camel(said, false))).collect();
                    let there = if there.is_empty() { String::new() } else { format!("; it has {}", there.join(", ")) };
                    return wrong(*line, format!("a `{shown}` has no `{what}`{there}"));
                }
            }
            let mut says = BTreeMap::new();
            for (one, usual) in &kind.says {
                let Some(value) = given.remove(one).or_else(|| usual.clone()) else {
                    return wrong(first, format!("`{shown} {name}` still needs `{}`", camel(one, false)));
                };
                says.insert(one.clone(), value);
            }
            made.push(Made { card: format!("{shown} {name}"), used: first, text: fill(&kind.body, name, &says), from: kind.file.clone(), from_line: kind.line, lines: None, kind: kind_word, name: name.to_owned(), says });
        }
        // from the last, so the places before stay
        heads.into_iter().rev().for_each(|(at, head)| out.replace_range(at, &head));
        Ok((out, made))
    }
}

/// The first piece behind a value: a `,` `;` or `)` that is not inside it.
fn value_end(pieces: &[Piece], from: usize) -> usize {
    let mut depth = 0;
    for (n, piece) in pieces.iter().enumerate().skip(from) {
        if let Token::Sign(sign) = &piece.token {
            match *sign {
                "(" | "[" => depth += 1,
                ")" | "]" if depth > 0 => depth -= 1,
                ")" | "]" | "," | ";" if depth == 0 => return n,
                _ => {}
            }
        }
    }
    pieces.len()
}

/// A value as it is written, on one line.
fn said(text: &str, pieces: &[Piece]) -> String {
    let mut out = String::new();
    let mut before: Option<usize> = None;
    for piece in pieces {
        if before.is_some_and(|before| before < piece.at.start) {
            out.push(' ');
        }
        out.push_str(&text[piece.at.clone()]);
        before = Some(piece.at.end);
    }
    out
}

/// What a kind is made of, for one card. Its cards stand at the start of their lines.
fn fill(body: &str, name: &str, says: &BTreeMap<String, String>) -> String {
    let pieces = pieces(body, 0, 1);
    let mut out = String::new();
    let mut at = 0;
    let mut n = 0;
    while let Some(piece) = pieces.get(n) {
        let mut end = piece.at.end;
        let new = match &piece.token {
            Token::Word(word) => {
                let one = match word == "Self" && is(pieces.get(n + 1), ".") {
                    true => pieces.get(n + 2).and_then(self::word).and_then(|one| says.get(&snake(one))),
                    false => None,
                };
                if let Some(value) = one {
                    n += 2;
                    end = pieces[n].at.end;
                    let sum = !value.starts_with(['(', '[', '\'', '"']) && [" + ", " - ", " * ", " / ", " div ", " mod "].iter().any(|sign| value.contains(sign));
                    Some(if sum { format!("({value})") } else { value.clone() })
                } else {
                    own_name(word, name)
                }
            }
            Token::Text(_) => Some(in_text(&body[piece.at.clone()], name, says)),
            _ => None,
        };
        out.push_str(&body[at..piece.at.start]);
        out.push_str(new.as_deref().unwrap_or(&body[piece.at.start..end]));
        at = end;
        n += 1;
    }
    out.push_str(&body[at..]);
    let indent = out.lines().skip(1).filter(|line| !line.trim().is_empty()).map(|line| line.len() - line.trim_start().len()).min().unwrap_or(0);
    out.lines().map(|line| line.get(indent..).filter(|_| line[..indent].trim().is_empty()).unwrap_or(line.trim_start())).collect::<Vec<_>>().join("\n")
}

/// `Self` is `RedJack`, `SelfShop` is `RedJackShop` and `selfGold` is `redJackGold`.
fn own_name(word: &str, name: &str) -> Option<String> {
    if word == "Self" {
        return Some(name.to_owned());
    }
    let rest = word.strip_prefix("Self").or(word.strip_prefix("self"))?;
    rest.starts_with(|c: char| c.is_ascii_uppercase() || c == '_').then(|| format!("{}{rest}", camel(&snake(name), word.starts_with('S'))))
}

/// `'{Self.trade} of Praven'`
fn in_text(text: &str, name: &str, says: &BTreeMap<String, String>) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(from) = rest.find('{') {
        let Some(len) = rest[from..].find('}') else { break };
        let inside = &rest[from + 1..from + len];
        out.push_str(&rest[..from]);
        let value = inside.trim().strip_prefix("Self.").and_then(|one| says.get(&snake(one)));
        match value {
            Some(value) if value.starts_with(['\'', '"']) => {
                // it may stand between quotes of the other kind
                let (theirs, ours) = (&value[..1], &text[..1]);
                let inside = value[1..value.len() - 1].replace(&theirs.repeat(2), theirs);
                out.push_str(&inside.replace(ours, &ours.repeat(2)));
            }
            Some(value) if value.starts_with(|c: char| c.is_ascii_digit() || c == '-') => out.push_str(value),
            Some(value) => out.push_str(&format!("{{{value}}}")),
            None if inside.contains(['S', 's']) => out.push_str(&format!("{{{}}}", fill(inside, name, says))),
            None => out.push_str(&rest[from..=from + len]),
        }
        rest = &rest[from + len + 1..];
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    const GUARD: &str = "// who watches\ncard Guard(level, wage := 5 + 5, title := 'guard');\nbegin\n  troop Self;\n  begin\n    name := '{Self.title} {Self.level}';\n    level := Self.level;\n  end;\n\n  every 24 hours do\n    global.selfGold += Self.wage * 2;\n\n  procedure PaySelfBack(who);\n  begin\n    message('{Self.name} {global.selfGold}');\n    who.x := SelfShop;\n  end;\nend;\n\nconst after = 1;\n";

    fn cards() -> (Cards, String) {
        let mut cards = Cards::default();
        cards.learn(Path::new("guard.uw"), GUARD, &|word| word == "troop").unwrap();
        let rest = kinds_in(Path::new("guard.uw"), GUARD, &mut |_, _, _| Ok(())).unwrap();
        (cards, rest)
    }

    #[test]
    fn a_text_of_a_card_may_hold_the_other_quote() {
        let mut cards = Cards::default();
        let kind = "card Note(words);\nbegin\n  procedure SelfShow;\n  begin\n    message('{Self.words}');\n    message(\"{Self.words}\");\n  end;\nend;\n";
        cards.learn(Path::new("note.uw"), kind, &|word| word == "troop").unwrap();
        let (_, made) = cards.lay_cards("note First;\nbegin\n  words := \"Jack's (1; 2)\";\nend;\n").unwrap();
        assert!(made[0].text.contains("message('Jack''s (1; 2)');") && made[0].text.contains("message(\"Jack's (1; 2)\");"), "{}", made[0].text);
    }

    #[test]
    fn a_kind_is_said_once_and_a_card_makes_all_of_it() {
        let (cards, rest) = cards();
        assert_eq!(rest.lines().count(), GUARD.lines().count());
        assert_eq!(rest.split_whitespace().collect::<Vec<_>>().join(" "), "// who watches const after = 1;");
        let (left, made) = cards.lay_cards("const a = 1;\nguard RedJack;\nbegin\n  level := 20;\nend;\nconst b = 2;\n").unwrap();
        assert_eq!(left.split_whitespace().collect::<Vec<_>>().join(" "), "const a = 1; const b = 2;");
        assert_eq!(left.lines().nth(5), Some("const b = 2;"));
        let [made] = made.as_slice() else { panic!("{made:?}") };
        assert_eq!((made.card.as_str(), made.used, made.from_line), ("guard RedJack", 2, 3));
        assert_eq!(
            made.text.trim(),
            "troop RedJack;\nbegin\n  name := 'guard 20';\n  level := 20;\nend;\n\nevery 24 hours do\n  global.redJackGold += (5 + 5) * 2;\n\nprocedure PaySelfBack(who);\nbegin\n  message('{RedJack.name} {global.redJackGold}');\n  who.x := RedJackShop;\nend;"
        );
        // each line is where the kind has it
        assert_eq!(made.text.lines().position(|line| line.contains("every")).unwrap() + made.from_line, 10);
    }

    #[test]
    fn a_kind_may_have_a_screen_of_its_own() {
        let mut cards = Cards::default();
        let kind = "card Shop(cost);\nbegin\n  screen SelfBook;\n  begin\n    label 'It costs {Self.cost}';\n  end;\nend;\n";
        cards.learn(Path::new("shop.uw"), kind, &|_| false).unwrap();
        let (_, made) = cards.lay(Path::new("a.uw"), "shop Inn;\nbegin\n  cost := 5;\nend;\n", &|_| None).unwrap();
        let book = &made[1];
        assert!(book.text.starts_with("presentation InnBook;") && book.text.contains("'It costs 5'"), "{}", book.text);
        // said where the kind says it
        assert_eq!((book.from.as_path(), book.line(book.text.lines().position(|line| line.contains("It costs")).unwrap() + 1)), (Path::new("shop.uw"), 5));
    }

    #[test]
    fn what_a_kind_does_not_ask_goes_to_the_card_itself() {
        let (cards, _) = cards();
        let (left, made) = cards.lay_cards("guard RedJack;\nbegin\n  level := 20;\n  faction := Swadia;\nend;\n").unwrap();
        let lines: Vec<&str> = left.lines().map(str::trim).collect();
        assert_eq!(lines, ["extend troop RedJack;", "begin", "", "faction := Swadia;", "end;"]);
        assert_eq!(made.len(), 1);
    }

    #[test]
    fn what_is_wrong_is_said() {
        let (cards, _) = cards();
        let error = |text: &str| cards.lay_cards(text).unwrap_err().to_string();
        assert_eq!(error("\nguard RedJack;\n"), "line 2: `guard RedJack` still needs `level`");
        let mut cards = Cards::default();
        cards.learn(Path::new("a.uw"), "card Rest(hours);\nbegin\n  every 5 hours do\n    x();\nend;\n", &|_| false).unwrap();
        assert_eq!(cards.lay_cards("rest Long;\nbegin\n  days := 2;\nend;\n").unwrap_err().to_string(), "line 3: a `rest` has no `days`; it has `hours`");
        assert_eq!(cards.learn(Path::new("b.uw"), "card Troop();\nbegin\nend;\n", &|word| word == "troop").unwrap_err().to_string(), "line 1: there is already a kind of card called `troop`");
    }
}
