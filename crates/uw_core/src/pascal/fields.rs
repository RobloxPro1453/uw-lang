//! What a modder adds to the things of the game, and the lists that are the mod's own:
//!
//! ```pascal
//! record Town;
//!   warehouse: integer;
//!   stock: array[1..5] of integer;
//! end;
//!
//! var
//!   prices: array[1..20] of integer;
//! ```
//!
//! This only reads what is told. The numbers they are saved under come later (`uw_decomp::fields`).

use std::path::{Path, PathBuf};

use super::cards::{blank, is, pieces, word, Piece};
use super::front::{Front, Knows, Laid, Reading, Said, Wrong};
use super::token::{snake, Error, Token};

/// One field, or one variable of the whole mod.
#[derive(Debug, Clone, PartialEq)]
pub struct Told {
    pub file: PathBuf,
    pub line: usize,
    /// whose it is (`town`); `None` for the mod's own
    pub of: Option<String>,
    pub name: String,
    /// `integer`, `troop`, `town` …
    pub is: String,
    /// where a list begins and ends: numbers, or names of constants
    pub bounds: Option<(String, String)>,
    /// `array[1..8, 1..8]`: the same of its other sides
    pub across: Vec<(String, String)>,
    /// `list[50] of …`: how many there are changes as the game goes on
    pub grows: bool,
}

/// So many places a `list of Town` has when nobody says how many.
const MANY: usize = 200;

/// The values a procedure keeps in lists of its own stand here while it runs, one procedure behind the other.
pub const HERE: &str = "uw_here";
/// How much of [`HERE`] is taken.
pub const TOP: &str = "uw_top";
/// How many such values there may be at once.
pub const HERE_MOST: i64 = 2000;

/// The text that stands where none was written yet.
pub const EMPTY: &str = "uw_empty";
/// One that is written where there is no place for it.
pub const ASTRAY: &str = "uw_astray";

/// What a kind of the mod's own holds, if it is a record.
type Holds<'h> = &'h dyn Fn(&str) -> Option<Vec<(String, String)>>;

/// `array[1..8, 1..3] of Troop`, `list[50] of Town`, `list of Town`.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// each side, from where to where
    pub sides: Vec<(String, String)>,
    pub grows: bool,
    pub of: String,
}

impl Row {
    /// Reads one at `n`, where `array` or `list` stands; the piece behind it.
    fn read(pieces: &[Piece], mut n: usize) -> Result<(Row, usize), Error> {
        let line = pieces[n].line;
        let grows = word(&pieces[n]).is_some_and(|word| word.eq_ignore_ascii_case("list"));
        let wrong = || Error {
            line,
            message: if grows { "a list says how many it holds at most: `list[50] of Town`" } else { "a list says where it begins and ends: `array[1..5] of integer`, and one that grows how many it holds at most: `list[50] of integer`" }.into(),
        };
        let bound = |n: usize| match pieces.get(n).map(|piece| &piece.token) {
            Some(Token::Number(number)) => Some(number.clone()),
            Some(Token::Word(name)) => Some(snake(name)),
            _ => None,
        };
        let mut sides = Vec::new();
        n += 1;
        if grows && !is(pieces.get(n), "[") {
            sides.push(("1".to_owned(), MANY.to_string()));
        } else if grows {
            sides.push(("1".to_owned(), bound(n + 1).filter(|_| is(pieces.get(n + 2), "]")).ok_or_else(wrong)?));
            n += 3;
        } else {
            loop {
                let ends = bound(n + 1).zip(bound(n + 3)).filter(|_| is(pieces.get(n + 2), "..") && (is(pieces.get(n), "[") || is(pieces.get(n), ",")));
                sides.push(ends.ok_or_else(wrong)?);
                n += 4;
                if !is(pieces.get(n), ",") {
                    break;
                }
            }
            if !is(pieces.get(n), "]") {
                return Err(wrong());
            }
            n += 1;
        }
        if !pieces.get(n).and_then(word).is_some_and(|of| of.eq_ignore_ascii_case("of")) {
            return Err(wrong());
        }
        let of = pieces.get(n + 1).and_then(word).ok_or_else(wrong)?;
        if of.eq_ignore_ascii_case("array") || of.eq_ignore_ascii_case("list") {
            return Err(Error { line, message: "a list of lists is told with both sides at once: `array[1..8, 1..5] of integer`".into() });
        }
        Ok((Row { sides, grows, of: snake(of) }, n + 2))
    }

    /// One a procedure tells among its variables: `array[1..5] of integer`, as the plain text has it.
    pub fn told(said: &str) -> Option<Result<Row, Error>> {
        let pieces = pieces(said, 0, 1);
        let first = pieces.first().and_then(word)?;
        if !(first.eq_ignore_ascii_case("array") || first.eq_ignore_ascii_case("list") && pieces.len() > 1) {
            return None;
        }
        Some(Row::read(&pieces, 0).and_then(|(row, end)| if end == pieces.len() { Ok(row) } else { Err(Error { line: 1, message: "`;` is missing at the end".into() }) }))
    }
}

impl Told {
    /// A text of the whole mod: it stands in the name of a troop, which one file has for all.
    fn is_kept_text(&self) -> bool {
        self.of.is_none() && self.bounds.is_none() && self.is_text()
    }

    fn is_text(&self) -> bool {
        matches!(self.is.as_str(), "text" | "string")
    }

    /// The troops whose names a list of texts is, or a text that things have: the first of each run of them, and how
    /// many it has.
    fn holders(&self, counts: &super::counts::Counts) -> Vec<(String, i64)> {
        if !self.is_text() || self.is_kept_text() {
            return Vec::new();
        }
        let sides = self.bounds.iter().chain(&self.across);
        // how long it is when nobody knows is said where the list itself is looked at
        let places = sides.map(|(low, high)| Some(counts.number(high)? - counts.number(low)? + 1)).product::<Option<i64>>().unwrap_or(0);
        crate::native::read::text_runs(self.of.as_deref(), &self.name, places + i64::from(self.grows))
    }
}

/// Pascal's `const` with several under it is a `const` for each, every one on its own line.
pub(super) fn const_block(text: &str) -> Option<String> {
    let alone = |line: &str| line.split("//").next().unwrap_or("").trim_end().eq_ignore_ascii_case("const");
    if !text.lines().any(alone) {
        return None;
    }
    let mut inside = false;
    let mut out = String::with_capacity(text.len() + 64);
    for line in text.split_inclusive('\n') {
        if alone(line) {
            inside = true;
            out.push_str(&line["const".len()..]);
            continue;
        }
        let told = line.trim_start();
        let name = told.len() - told.trim_start_matches(|c: char| c.is_ascii_alphanumeric() || c == '_').len();
        if inside && name > 0 && told[name..].trim_start().starts_with('=') {
            out.push_str("const ");
            out.push_str(told);
            continue;
        }
        inside &= told.is_empty() || told.starts_with("//");
        out.push_str(line);
    }
    Some(out)
}

/// The text with blanks for what stands in `(* … *)`.
fn without_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let quoted = if matches!(c, '\'' | '"') { super::token::text_end(rest, true) } else { None };
        let line = if rest.starts_with("//") { Some(rest.find('\n').unwrap_or(rest.len())) } else { None };
        let len = match rest.strip_prefix("(*") {
            Some(inside) => {
                let len = inside.find("*)").map_or(rest.len(), |end| end + 4);
                out.extend(rest[..len].chars().map(|c| if c == '\n' { c } else { ' ' }));
                rest = &rest[len..];
                continue;
            }
            None => quoted.or(line).unwrap_or(c.len_utf8()),
        };
        out.push_str(&rest[..len]);
        rest = &rest[len..];
    }
    out
}

/// `most := 5;` under a `const`, which says it with `=`.
fn const_given(text: &str) -> Option<Error> {
    let mut inside = false;
    let text = without_comments(text);
    for (n, line) in text.lines().enumerate() {
        let told = line.trim_start();
        if told.len() == line.len() && !told.is_empty() && !told.starts_with("//") {
            inside = told.get(..5).is_some_and(|word| word.eq_ignore_ascii_case("const")) && !told[5..].starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_');
        }
        let told = if told.len() == line.len() && inside { told.get(5..).unwrap_or_default().trim_start() } else { told };
        let name = told.len() - told.trim_start_matches(|c: char| c.is_ascii_alphanumeric() || c == '_').len();
        if inside && name > 0 && told[name..].trim_start().starts_with(":=") {
            return Some(Error { line: n + 1, message: format!("a constant is told with `=`: `{} = 5;`", &told[..name]) });
        }
    }
    None
}

/// The step of `front.rs`: the fields and variables a file tells. They stand in the order of the files' paths.
pub(super) fn learn(front: &mut Front, reading: &Reading, laid: &Laid) -> Result<(), Error> {
    let (_, told) = taken_out(reading.file, &laid.text, &|kind| front.types.record(kind))?;
    front.fields.retain(|one| one.file != reading.file);
    let at = front.fields.partition_point(|one| one.file.as_path() < reading.file);
    front.fields.splice(at..at, told);
    Ok(())
}

impl Knows for Vec<Told> {
    fn told_by(&self, file: &Path) -> Vec<Said> {
        let told = |one: &Told| Said { name: one.name.clone(), all: format!("{:?} {} {:?} {:?} {}", one.of, one.is, one.bounds, one.across, one.grows), elsewhere: one.is_text() };
        self.iter().filter(|one| one.file == file).map(told).collect()
    }
}

/// The text without them. A text the mod keeps is the name of a troop of its own, which stands behind the last line of
/// the first file that tells it.
pub(super) fn lay(front: &Front, file: &Path, laid: &mut Laid) -> Result<(), Wrong> {
    let (mut text, told) = taken_out(file, &laid.text, &|kind| front.types.record(kind))?;
    for one in told.iter().filter(|one| one.is_kept_text()) {
        let first = front.fields.iter().find(|known| known.of.is_none() && known.name == one.name);
        if first.is_none_or(|first| first.file == file) {
            let holder = super::camel(&crate::native::read::text_holder(&one.name), true);
            text.push_str(&format!("\n\ntroop {holder};\nbegin\n  name := ' ';\n  pluralName := ' ';\n  flags := [hero, inactive];\n  faction := Commoners;\nend;\n"));
        }
    }
    // a town and a village are both parties: what both have is told once
    let whose = |one: &Told| crate::native::read::texts_taken(one.of.as_deref(), &one.name);
    let first = |one: &&Told| front.fields.iter().find(|known| known.is_text() && !known.is_kept_text() && whose(known) == whose(one)).is_none_or(|first| first.file == file && first.line == one.line);
    for (first, many) in told.iter().filter(first).flat_map(|one| one.holders(&front.counts)) {
        text.push_str("\n\n");
        for n in 0..many {
            text.push_str(&format!("troop {first}_{n}; begin name := ' '; pluralName := ' '; flags := [hero, inactive]; faction := Commoners; end;\n"));
        }
    }
    laid.text = text;
    Ok(())
}

/// Takes every `record …; … end;` and the mod's own `var` out of a file; what follows stays on its line.
fn taken_out(file: &Path, text: &str, holds: Holds) -> Result<(String, Vec<Told>), Error> {
    if let Some(error) = const_given(text) {
        return Err(error);
    }
    let whole = const_block(text);
    let text = whole.as_deref().unwrap_or(text);
    let begins = |line: &str, with: &str| line.get(..with.len()).is_some_and(|start| start.eq_ignore_ascii_case(with)) && !line[with.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_');
    let mut out = text.to_owned();
    // a sorted list on a screen keeps the values it is sorted by
    let mut told: Vec<Told> = super::screens::orders(file, text)
        .into_iter()
        .map(|(name, line)| Told { file: file.to_path_buf(), line, of: None, name: snake(&name), is: "integer".into(), bounds: Some(("0".into(), (super::screens::SORTED - 1).to_string())), across: Vec::new(), grows: false })
        .collect();
    // where a variable begins with a value, and which
    let mut starts: Vec<(std::ops::Range<usize>, String)> = Vec::new();
    // what else is written instead of what
    let mut edits: Vec<(std::ops::Range<usize>, String)> = Vec::new();
    if !text.lines().map(|line| line.trim_start().trim_start_matches('\u{feff}')).any(|line| begins(line, "record") || begins(line, "var")) {
        return Ok((out, told));
    }
    let pieces = pieces(text, 0, 1);
    let at = |n: usize| pieces.get(n).and_then(word).map(str::to_ascii_lowercase);
    let mut n = 0;
    // `procedure Pay;` was just read: a `var` here is the procedure's
    let mut head = false;
    while n < pieces.len() {
        let from = n;
        match at(n).as_deref() {
            Some("record") => {
                let line = pieces[n].line;
                let Some(of) = pieces.get(n + 1).and_then(word).map(snake) else {
                    return Err(Error { line, message: "say what gets the fields: `record Town; warehouse: integer; end;`".into() });
                };
                n += 2;
                n += usize::from(is(pieces.get(n), ";"));
                n += usize::from(at(n).as_deref() == Some("begin"));
                while at(n).as_deref() != Some("end") {
                    if n >= pieces.len() {
                        return Err(Error { line, message: "this `record` has no `end;`".into() });
                    }
                    n = one(&pieces, n, file, Some(&of), &mut told, None, holds)?;
                }
                n += 1;
                n += usize::from(is(pieces.get(n), ";"));
                blank(&mut out, pieces[from].at.start..pieces[n - 1].at.end);
                head = false;
            }
            Some("var") if head => {
                while n < pieces.len() && at(n).as_deref() != Some("begin") {
                    n += 1;
                }
            }
            Some("var") => {
                n += 1;
                if let Some(name) = pieces.get(n).and_then(word).filter(|_| is(pieces.get(n + 1), ";")) {
                    return Err(Error { line: pieces[n].line, message: format!("say what `{name}` is: `{name}: integer;`") });
                }
                if !tells(&pieces, n) {
                    return Err(Error { line: pieces[from].line, message: "a variable of the mod is told like this: `var prices: array[1..20] of integer;`".into() });
                }
                while tells(&pieces, n) {
                    n = one(&pieces, n, file, None, &mut told, Some((text, &mut starts)), holds)?;
                    // one that stands further in is one of them, too
                    let further = pieces.get(n).is_some_and(|piece| text[..piece.at.start].ends_with([' ', '\t']));
                    if let Some(name) = pieces.get(n).and_then(word).filter(|_| further && is(pieces.get(n + 1), ";")) {
                        return Err(Error { line: pieces[n].line, message: format!("say what `{name}` is: `{name}: integer;`") });
                    }
                }
                blank(&mut out, pieces[from].at.start..pieces[n - 1].at.end);
            }
            // what a talk remembers from one line to the next
            first if first == Some("talk") || first == Some("extend") && at(n + 1).as_deref() == Some("talk") => {
                n = item_end(&pieces, n);
                let mut said = Vec::new();
                if at(n).as_deref() == Some("var") {
                    let var = n;
                    n += 1;
                    while tells(&pieces, n) {
                        n = one(&pieces, n, file, None, &mut said, None, holds).map_err(|error| match error.message.contains("GameStart") {
                            true => Error { message: "a variable of a talk gets its value where the talk goes on: `var price: integer := 20;` between its `begin` and `end`".into(), ..error },
                            false => error,
                        })?;
                    }
                    edits.push((pieces[var].at.start..pieces[n - 1].at.end, String::new()));
                }
                let begin = n;
                n = item_end(&pieces, n);
                for var in begin..n {
                    // `var i := 5;` stays with the line it is said in
                    if at(var).as_deref() != Some("var") || at(var - 1).as_deref() == Some("for") || !tells(&pieces, var + 1) {
                        continue;
                    }
                    let end = (var..n).find(|n| is(pieces.get(*n), ";")).unwrap_or(n - 1);
                    let value = (var..end).find(|n| is(pieces.get(*n), ":="));
                    let upto = value.unwrap_or(end);
                    // the names and what they are, as if nothing were given
                    let names: Vec<&str> = pieces[var + 1..upto].iter().take_while(|piece| !is(Some(piece), ":")).filter_map(word).collect();
                    let Some(kind) = pieces.get(upto - 1).and_then(word).filter(|_| upto == var + 2 * names.len() + 2) else {
                        return Err(Error { line: pieces[var].line, message: "a variable of a talk is told like this: `var lord: Troop := KingHarlaus;`".into() });
                    };
                    said.extend(names.iter().map(|name| Told { file: file.to_path_buf(), line: pieces[var].line, of: None, name: snake(name), is: snake(kind), bounds: None, across: Vec::new(), grows: false }));
                    let value = value.map(|value| (pieces[value].at.end..pieces[end].at.start, &text[pieces[value].at.end..pieces[end].at.start]));
                    // the value itself stays where it is, so what it names is renamed like the rest
                    match (value, names.as_slice()) {
                        (Some((_, value)), [_, _, ..]) => {
                            let gives: Vec<String> = names.iter().map(|name| format!("{name} :={value}")).collect();
                            edits.push((pieces[var].at.start..pieces[end].at.start, renamed(&gives.join("; "), &said)));
                        }
                        (Some((value, _)), [name]) => edits.push((pieces[var].at.start..value.start, renamed(&format!("{name} :="), &said))),
                        _ => edits.push((pieces[var].at.start..pieces[end].at.end, String::new())),
                    }
                }
                if !said.is_empty() {
                    for piece in &pieces[from..n] {
                        if edits.iter().any(|(gone, _)| gone.contains(&piece.at.start)) {
                            continue;
                        }
                        let before = text[..piece.at.start].trim_end().ends_with('.');
                        let old = &text[piece.at.clone()];
                        let new = match &piece.token {
                            Token::Word(_) if !before => renamed(old, &said),
                            Token::Text(_) if old.contains('{') => in_braces(old, &said),
                            _ => continue,
                        };
                        if new != old {
                            edits.push((piece.at.clone(), new));
                        }
                    }
                    said.iter_mut().for_each(|one| one.name = in_talk(one));
                    told = once(&[told, said].concat());
                }
                head = false;
            }
            first => {
                let opens = !matches!(first, Some("const" | "begin" | "on" | "every") | None);
                n = item_end(&pieces, n);
                head = opens && !pieces[from..n].iter().any(|piece| is(Some(piece), ":="));
            }
        }
    }
    // a procedure with a list of its own keeps it there while it runs
    let told_from = |piece: &Piece| edits.iter().chain(&starts).any(|(gone, _)| gone.contains(&piece.at.start));
    let own_list = |n: usize| is(pieces.get(n), ":") && pieces.get(n + 1).and_then(word).is_some_and(|word| ["array", "list"].iter().any(|kind| word.eq_ignore_ascii_case(kind))) && !out[pieces[n].at.clone()].trim().is_empty() && !told_from(&pieces[n]);
    if let Some(n) = (0..pieces.len()).find(|n| own_list(*n)) {
        let at = |name: &str, bounds| Told { file: file.to_path_buf(), line: pieces[n].line, of: None, name: name.into(), is: "integer".into(), bounds, across: Vec::new(), grows: false };
        told.extend([at(HERE, Some(("0".into(), (HERE_MOST - 1).to_string()))), at(TOP, None)]);
    }
    // texts of a list, or of things: how many of their troops are taken
    let taken: Vec<Told> = told.iter().filter(|one| one.is_text() && !one.is_kept_text()).map(|one| Told { of: None, name: crate::native::read::texts_taken(one.of.as_deref(), &one.name), is: "integer".into(), bounds: None, across: Vec::new(), grows: false, ..one.clone() }).collect();
    if let Some(first) = taken.first() {
        told.extend([EMPTY, ASTRAY].map(|name| Told { name: name.into(), is: "text".into(), ..first.clone() }));
        told.extend(taken);
    }
    // the game begins with them, said on the same line
    edits.extend(starts);
    edits.sort_by_key(|(at, _)| at.start);
    for (at, new) in edits.into_iter().rev() {
        let lines = text[at.clone()].matches('\n').count().saturating_sub(new.matches('\n').count());
        out.replace_range(at, &(new + &"\n".repeat(lines)));
    }
    Ok((out, told))
}

/// What a variable of a talk is called in the game: the lines of a talk are apart there, so the mod keeps it. Only one
/// talk is held at a time, so talks with the same variable share it.
fn in_talk(one: &Told) -> String {
    format!("{}_{}_in_talk", one.name, one.is)
}

/// All that is told, each once: the talks may tell the same.
pub(super) fn once(told: &[Told]) -> Vec<Told> {
    let mut seen = std::collections::HashSet::new();
    told.iter().filter(|one| one.of.is_some() || seen.insert(&one.name) || !one.name.ends_with("_in_talk") && ![HERE, TOP, EMPTY, ASTRAY].contains(&one.name.as_str()) && !one.name.starts_with("uw_taken_")).cloned().collect()
}

/// `text` with the variables of a talk under the names the mod keeps them by; not `.lord`, a word of something else.
fn renamed(text: &str, said: &[Told]) -> String {
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let (mut out, mut rest) = (String::new(), text);
    while let Some(first) = rest.chars().next() {
        let end = if word(first) { rest.find(|c| !word(c)).unwrap_or(rest.len()) } else { first.len_utf8() };
        match said.iter().find(|one| !out.trim_end().ends_with('.') && one.name == snake(&rest[..end])) {
            Some(one) => out.push_str(&super::camel(&in_talk(one), false)),
            None => out.push_str(&rest[..end]),
        }
        rest = &rest[end..];
    }
    out
}

/// [`renamed`] between the `{` and `}` of a text.
fn in_braces(text: &str, said: &[Told]) -> String {
    let (mut out, mut rest) = (String::new(), text);
    while let Some((before, behind)) = rest.split_once('{') {
        let (inside, behind) = behind.split_at(behind.find('}').unwrap_or(behind.len()));
        out.extend([before, "{", &renamed(inside, said)]);
        rest = behind;
    }
    out + rest
}

/// `a, b: …`
fn tells(pieces: &[Piece], n: usize) -> bool {
    pieces.get(n).and_then(word).is_some() && (is(pieces.get(n + 1), ":") || is(pieces.get(n + 1), ","))
}

/// Reads one line of names and what they are; the piece behind it.
fn one(pieces: &[Piece], mut n: usize, file: &Path, of: Option<&str>, told: &mut Vec<Told>, starts: Option<(&str, &mut Vec<(std::ops::Range<usize>, String)>)>, holds: Holds) -> Result<usize, Error> {
    let first = n;
    let line = pieces[n].line;
    let wrong = || Error { line, message: "a field is told like this: `warehouse: integer;`, `keeper: Troop;` or `stock: array[1..5] of integer;`".into() };
    if !tells(pieces, n) {
        return Err(wrong());
    }
    let mut names = Vec::new();
    loop {
        let name = pieces.get(n).and_then(|piece| Some((snake(word(piece)?), piece.line))).ok_or_else(wrong)?;
        names.push(name);
        n += 2;
        if !is(pieces.get(n - 1), ",") {
            break;
        }
    }
    if !is(pieces.get(n - 1), ":") {
        return Err(wrong());
    }
    let mut kind = pieces.get(n).and_then(word).ok_or_else(wrong)?;
    let mut row = None;
    if kind.eq_ignore_ascii_case("array") || kind.eq_ignore_ascii_case("list") {
        let (read, end) = Row::read(pieces, n)?;
        row = Some(read);
        n = end - 1;
        kind = pieces.get(n).and_then(word).ok_or_else(wrong)?;
    }
    let record = holds(kind);
    n += 1;
    if is(pieces.get(n), ":=") || is(pieces.get(n), "=") {
        let Some((text, starts)) = starts.filter(|_| row.is_none() && record.is_none()) else {
            return Err(Error { line, message: "what a list or a field of a thing begins with is given when the game begins: `extend procedure GameStart; begin for place in towns do place.open := true; end;`".into() });
        };
        let end = (n..pieces.len()).find(|n| is(pieces.get(*n), ";")).ok_or_else(|| Error { line, message: "`;` is missing at the end".into() })?;
        if end == n + 1 || pieces[end].line != line {
            return Err(Error { line, message: "a value it begins with stands on its line: `daysLeft: integer := 10;`".into() });
        }
        let value = &text[pieces[n + 1].at.start..pieces[end].at.start];
        let gives: String = names.iter().map(|(name, _)| format!(" {} := {};", super::camel(name, false), value.trim())).collect();
        starts.push((pieces[first].at.start..pieces[end].at.end, format!("extend procedure GameStart; begin{gives} end;")));
        n = end;
    } else if let Some((_, starts)) = starts.filter(|_| of.is_none() && row.is_none() && ["text", "string"].iter().any(|text| kind.eq_ignore_ascii_case(text)) && is(pieces.get(n), ";")) {
        // the name of a troop is never empty in its file, so the game empties it as it begins
        let gives: String = names.iter().map(|(name, _)| format!(" {} := '';", super::camel(name, false))).collect();
        starts.push((pieces[first].at.start..pieces[n - 1].at.end, format!("extend procedure GameStart; begin{gives} end;")));
    }
    match pieces.get(n) {
        Some(piece) if is(Some(piece), ";") => n += 1,
        Some(piece) if word(piece).is_some_and(|word| word.eq_ignore_ascii_case("end")) => {}
        _ => return Err(Error { line, message: "`;` is missing at the end".into() }),
    }
    let is = snake(kind);
    let (sides, grows) = row.map_or((Vec::new(), false), |row| (row.sides, row.grows));
    let mut sides = sides.into_iter();
    let (bounds, across): (_, Vec<_>) = (sides.next(), sides.collect());
    for (name, line) in names {
        let one = |name: String, is: String| Told { file: file.to_path_buf(), line, of: of.map(str::to_owned), name, is, bounds: bounds.clone(), across: across.clone(), grows };
        match &record {
            // each of its values stands for itself: `lastDeal.price`
            Some(all) => told.extend(all.iter().map(|(under, kind)| one(format!("{name}.{under}"), kind.clone()))),
            None => told.push(one(name.clone(), is.clone())),
        }
        if grows {
            told.push(Told { bounds: None, across: Vec::new(), grows: false, ..one(format!("{name}.count"), "integer".into()) });
        }
    }
    Ok(n)
}

/// The piece behind what begins at `n`: a first line, or a block with all it holds.
fn item_end(pieces: &[Piece], mut n: usize) -> usize {
    let (mut blocks, mut brackets) = (0i32, 0i32);
    while let Some(piece) = pieces.get(n) {
        n += 1;
        match &piece.token {
            Token::Sign("(" | "[") => brackets += 1,
            Token::Sign(")" | "]") => brackets -= 1,
            Token::Sign(";") if blocks <= 0 && brackets <= 0 => return n,
            Token::Word(word) => match word.to_ascii_lowercase().as_str() {
                "begin" | "case" => blocks += 1,
                "end" => {
                    blocks -= 1;
                    let goes_on = is(pieces.get(n), ";") || pieces.get(n).and_then(self::word).is_some_and(|word| word.eq_ignore_ascii_case("else"));
                    if blocks <= 0 && !goes_on {
                        return n;
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Result<(String, Vec<String>), String> {
        let (rest, told) = taken_out(Path::new("own.uw"), text, &|_| None).map_err(|e| e.to_string())?;
        assert_eq!(rest.lines().count(), text.lines().count());
        let said = told.iter().map(|one| {
            let list = one.bounds.as_ref().map_or(String::new(), |(low, high)| format!("[{low}..{high}]"));
            format!("{} {}.{}{list}: {}", one.line, one.of.as_deref().unwrap_or(""), one.name, one.is)
        });
        Ok((rest.split_whitespace().collect::<Vec<_>>().join(" "), said.collect()))
    }

    #[test]
    fn a_constant_is_not_given_a_value() {
        let said = |text: &str| const_given(text).map(|error| error.to_string());
        assert_eq!(said("const\n  least = 1;\n\n// more\n  most := 5;\n").as_deref(), Some("line 5: a constant is told with `=`: `most = 5;`"));
        assert_eq!(said("const\n  most = 5; (* once it was\n  most := 6; *)\n"), None);
        assert_eq!(said("const\n  sign = '(*';\n  most := 6;\n").as_deref(), Some("line 3: a constant is told with `=`: `most = 5;`"));
        assert_eq!(said("const rent := 5;\n").as_deref(), Some("line 1: a constant is told with `=`: `rent = 5;`"));
        assert_eq!(said("const\n  most = 5;\n\nprocedure P;\nbegin\n  x := 5;\nend;\n"), None);
    }

    #[test]
    fn fields_and_the_mods_own_variables_are_taken_out() {
        let text = "const most = 5;\nrecord Town;   // every town\n  warehouse, oldHouse: integer;\n  keeper: Troop;\n  stock: array[1..most] of integer\nend;\n\nvar\n  prices: array[-1..20] of integer;\n  (* var *) rival: Troop;\nprocedure Pay;\nvar\n  a: Town;\nbegin\n  a := 1;\nend;\nvar last: Town;\n";
        let (rest, told) = read(text).unwrap();
        assert_eq!(rest, "const most = 5; procedure Pay; var a: Town; begin a := 1; end;");
        assert_eq!(told, ["3 town.warehouse: integer", "3 town.old_house: integer", "4 town.keeper: troop", "5 town.stock[1..most]: integer", "9 .prices[-1..20]: integer", "10 .rival: troop", "17 .last: town"]);
    }

    #[test]
    fn a_var_behind_any_block_is_the_mods() {
        let text = "every 3 hours do\n  if a = 1 then begin b(); end else c();\nvar x: integer;\nprocedure Q;\nbegin\n  case n of 1: a(); end;\nend;\nvar y: integer;\nrecord Troop; begin z: boolean; end;\n";
        assert_eq!(read(text).unwrap().1, ["3 .x: integer", "8 .y: integer", "9 troop.z: boolean"]);
    }

    #[test]
    fn a_talk_remembers_its_variables() {
        let text = "talk start;\nvar\n  n: integer;\nbegin\n  var lord: Troop := Find;\n  n := lord.lord;\n  for var i := 1 to 2 do Q(i);\n  say 'lord {Lord.name}, {n}';\nend;\nprocedure P;\nbegin\n  var lord: Troop := Find;\nend;\ntalk other;\nbegin\n  var lord: Troop;\n  lord := 1;\nend;\n";
        let (rest, told) = read(text).unwrap();
        assert_eq!(
            rest,
            "talk start; begin lordTroopInTalk := Find; nIntegerInTalk := lordTroopInTalk.lord; for var i := 1 to 2 do Q(i); say 'lord {lordTroopInTalk.name}, {nIntegerInTalk}'; end; procedure P; begin var lord: Troop := Find; end; talk other; begin lordTroopInTalk := 1; end;"
        );
        assert_eq!(told, ["3 .n_integer_in_talk: integer", "5 .lord_troop_in_talk: troop"]);
        assert!(read("talk start;\nvar\n  n: integer := 2;\nbegin\nend;\n").unwrap_err().contains("where the talk goes on"));
    }

    #[test]
    fn a_variable_may_begin_with_a_value() {
        let (rest, told) = read("var\n  a: integer;\n  daysLeft, more: integer := 5 * 2;\n  home: Town := Praven;\n").unwrap();
        assert_eq!(rest, "extend procedure GameStart; begin daysLeft := 5 * 2; more := 5 * 2; end; extend procedure GameStart; begin home := Praven; end;");
        assert_eq!(told.len(), 4);
        assert!(read("record Town;\n  open: boolean := true;\nend;\n").unwrap_err().starts_with("line 2: what a list or a field"));
    }

    #[test]
    fn what_is_wrong_is_said() {
        assert!(read("record Town;\n  stock: array[5] of integer;\nend;\n").unwrap_err().starts_with("line 2: a list says where it begins and ends"));
        assert!(read("record Town;\n  stock integer;\nend;\n").unwrap_err().starts_with("line 2: a field is told like this"));
        assert!(read("\nrecord Town;\n  stock: integer;\n").unwrap_err().starts_with("line 2: this `record` has no `end;`"));
        assert!(read("var\n  a: integer\n  b: integer;\n").unwrap_err().starts_with("line 2: `;` is missing"));
    }
}
