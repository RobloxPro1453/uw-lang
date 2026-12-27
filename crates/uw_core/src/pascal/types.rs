//! Kinds of the modder's own: `type Sky = (Clear, Rain, Storm);`.
//!
//! The game knows only numbers, so before a file is read each name becomes a constant, counted from 0, and what is a
//! `Sky` is an `integer`. `Sky.count`, `Random(Sky)`, `for one in Sky do`, `Sky(2)` and the name as a text,
//! `Sky[sky]`, are written for what they stand for. `type Money = integer;` is another word for a kind.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::cards::{also_in, is, pieces, word};
use super::front::{Front, Knows, Said, Laid, Reading, Wrong};
use super::token::{camel, snake, Error, Token};

#[derive(Debug, Clone, PartialEq)]
enum Is {
    One(Vec<String>),
    Same(String),
    /// `function(who: Troop): integer`: what it takes and answers with
    Runs(Vec<String>, Option<String>),
    /// `record price: integer; place: Town; end`: each name with what it is
    Record(Vec<(String, String)>),
}

/// A kind of several values: its name, and each of them with what it is. One that stands in another is `inner.name`.
pub type Record = (String, Vec<(String, String)>);

/// `record price, rent: integer; place: Town; end` from `n` on; the piece behind its `end`.
fn record(pieces: &[super::cards::Piece], mut n: usize, name: &str) -> Result<(Is, usize), Error> {
    let line = pieces[n].line;
    let wrong = |line: usize| Error { line, message: format!("a record of your own is told like this: `type {} = record price: integer; place: Town; end;`", camel(&snake(name), true)) };
    let at = |n: usize| pieces.get(n).and_then(word);
    let mut all: Vec<(String, String)> = Vec::new();
    n += 1;
    while !at(n).is_some_and(|word| word.eq_ignore_ascii_case("end")) {
        let first = all.len();
        let line = pieces.get(n).map_or(line, |piece| piece.line);
        loop {
            let said = snake(at(n).ok_or_else(|| wrong(line))?);
            if all.iter().any(|(other, _)| *other == said) {
                return Err(Error { line, message: format!("`{}` stands in this record twice", camel(&said, false)) });
            }
            if said == "count" {
                return Err(Error { line, message: "`count` says how many a list has; give this one another name".into() });
            }
            all.push((said, String::new()));
            n += 2;
            if !is(pieces.get(n - 1), ",") {
                break;
            }
        }
        let kind = at(n).filter(|_| is(pieces.get(n - 1), ":")).ok_or_else(|| wrong(line))?;
        if kind.eq_ignore_ascii_case("array") || kind.eq_ignore_ascii_case("list") {
            return Err(Error { line, message: "a record holds single values; keep the list beside it, or make a list of such records: `var deals: list[20] of Deal;`".into() });
        }
        all[first..].iter_mut().for_each(|(_, is)| *is = kind.to_owned());
        n += 1;
        if is(pieces.get(n), ";") {
            n += 1;
        } else if !at(n).is_some_and(|word| word.eq_ignore_ascii_case("end")) {
            return Err(Error { line, message: "`;` is missing at the end".into() });
        }
    }
    if all.is_empty() {
        return Err(wrong(line));
    }
    Ok((Is::Record(all), n + 1))
}

/// `(who, other: Troop; much: integer): integer`, as the kinds alone.
fn runs(inside: &[super::cards::Piece]) -> Option<Is> {
    let answers = word(&inside[0])?.eq_ignore_ascii_case("function");
    let (mut takes, mut n) = (Vec::new(), 1);
    if is(inside.get(1), "(") {
        n = 2;
        while !is(inside.get(n), ")") {
            let mut names = 0;
            loop {
                word(inside.get(n)?)?;
                (names, n) = (names + 1, n + 2);
                if !is(inside.get(n - 1), ",") {
                    break;
                }
            }
            if !is(inside.get(n - 1), ":") {
                return None;
            }
            let kind = word(inside.get(n)?)?;
            takes.extend(std::iter::repeat_n(kind.to_owned(), names));
            n += 1;
            if is(inside.get(n), ";") {
                n += 1;
            }
        }
        n += 1;
    }
    let answer = if answers { Some(word(inside.get(n + 1).filter(|_| is(inside.get(n), ":"))?)?.to_owned()) } else { None };
    (inside.len() == n + if answers { 2 } else { 0 }).then_some(Is::Runs(takes, answer))
}

/// The kinds a mod makes, by name, each with the file it stands in. When several tell one, the first by path counts.
#[derive(Debug, Clone, Default)]
pub struct Types {
    known: BTreeMap<String, Vec<(PathBuf, Is, usize)>>,
}

/// Where a file tells one: the name, what it is, and the text it takes.
type Told = (String, Is, std::ops::Range<usize>, usize);

fn told(text: &str) -> Result<Vec<Told>, Error> {
    let mut out = Vec::new();
    let mut at = 0;
    for (n, line) in text.split_inclusive('\n').enumerate() {
        let start = at;
        at += line.len();
        if !line.get(..4).is_some_and(|word| word.eq_ignore_ascii_case("type")) || !line[4..].starts_with(char::is_whitespace) {
            continue;
        }
        let pieces = pieces(text, start, n + 1);
        let mut n = 1;
        let mut from = start;
        // several may stand under one `type`
        while let Some(name) = pieces.get(n).and_then(word).filter(|_| n == 1 || is(pieces.get(n + 1), "=")) {
            let line = pieces[n].line;
            let wrong = || Error { line, message: format!("a kind of your own is told like this: `type {} = (Clear, Rain, Storm);`", camel(&snake(name), true)) };
            if is(pieces.get(n + 1), "=") && pieces.get(n + 2).and_then(word).is_some_and(|word| word.eq_ignore_ascii_case("record")) {
                let (meant, end) = record(&pieces, n + 2, name)?;
                if !is(pieces.get(end), ";") {
                    return Err(Error { line: pieces[end - 1].line, message: "`;` is missing at the end".into() });
                }
                out.push((snake(name), meant, from..pieces[end].at.end, line));
                n = end + 1;
                from = pieces[end].at.end;
                continue;
            }
            let mut open = 0;
            let closes = |piece: &super::cards::Piece| {
                open += i32::from(is(Some(piece), "(")) - i32::from(is(Some(piece), ")"));
                open <= 0 && is(Some(piece), ";")
            };
            let end = pieces[n..].iter().position(closes).map(|at| n + at).filter(|_| is(pieces.get(n + 1), "=")).ok_or_else(wrong)?;
            let inside = &pieces[n + 2..end];
            let meant = match (inside.first(), inside.last()) {
                (Some(first), _) if word(first).is_some_and(|word| ["function", "procedure"].iter().any(|kind| word.eq_ignore_ascii_case(kind))) => {
                    let wrong = || Error { line, message: format!("a kind of procedures is told like this: `type {} = function(who: Troop): integer;`", camel(&snake(name), true)) };
                    let meant = runs(inside).ok_or_else(wrong)?;
                    if matches!(&meant, Is::Runs(_, Some(answer)) if matches!(snake(answer).as_str(), "text" | "string" | "position")) {
                        return Err(Error { line, message: "one that is kept or handed on cannot answer with a text or a position; let it leave that in a variable of the mod".into() });
                    }
                    meant
                }
                (Some(kind), _) if inside.len() == 1 => Is::Same(word(kind).ok_or_else(wrong)?.to_owned()),
                (Some(first), Some(last)) if is(Some(first), "(") && is(Some(last), ")") => {
                    let names = &inside[1..inside.len() - 1];
                    let fits = names.len() % 2 == 1 && names.iter().enumerate().all(|(n, piece)| if n % 2 == 0 { word(piece).is_some() } else { is(Some(piece), ",") });
                    if !fits {
                        return Err(wrong());
                    }
                    Is::One(names.iter().filter_map(word).map(str::to_owned).collect())
                }
                _ => return Err(wrong()),
            };
            out.push((snake(name), meant, from..pieces[end].at.end, line));
            n = end + 1;
            from = pieces[end].at.end;
        }
    }
    Ok(out)
}

/// `HeavyRain` as it is said: `Heavy rain`.
fn shown(name: &str) -> String {
    let said = snake(&super::names::as_said(name)).replace('_', " ");
    let mut rest = said.chars();
    rest.next().map_or(String::new(), |first| first.to_uppercase().chain(rest).collect())
}

/// The step of `front.rs`: the kinds a file tells.
pub(super) fn learn(front: &mut Front, reading: &Reading, laid: &Laid) -> Result<(), Error> {
    front.types.learn(reading.file, &laid.text, &|word| reading.game.begins(word))
}

impl Knows for Types {
    fn told_by(&self, file: &Path) -> Vec<Said> {
        self.of(file).map(|(name, (_, meant, _))| Said { name: name.clone(), all: format!("{meant:?}"), elsewhere: true }).collect()
    }
}

/// The text without any of them.
pub(super) fn lay(front: &Front, file: &Path, laid: &mut Laid) -> Result<(), Wrong> {
    let known = &front.types.known;
    if known.is_empty() {
        return Ok(());
    }
    // one that cannot be read stays in the text; the rest of the file can be read all the same
    let all = told(&laid.text).unwrap_or_else(|wrong| {
        laid.also.push(wrong);
        Vec::new()
    });
    for (name, _, _, line) in all {
        if let Some((other, ..)) = known.get(&name).into_iter().flatten().find(|(there, ..)| there != file) {
            laid.also.push(Error { line, message: format!("there is already a kind called `{}`{}", camel(&name, true), also_in(file, Some(other))) });
        }
    }
    laid.text = front.types.plain(file, &laid.text);
    Ok(())
}

impl Types {
    /// Remembers what a file tells, in place of what it told before. `taken`: words that mean something already.
    fn learn(&mut self, file: &Path, text: &str, taken: &dyn Fn(&str) -> bool) -> Result<(), Error> {
        let told = told(text)?;
        self.known.retain(|_, all| {
            all.retain(|(there, ..)| there != file);
            !all.is_empty()
        });
        let mut wrong = None;
        for (name, meant, _, line) in told {
            let all = self.known.get(&name).map_or(&[][..], Vec::as_slice);
            if taken(&name) || matches!(name.as_str(), "integer" | "real" | "boolean" | "text" | "string") {
                let name = camel(&name, true);
                wrong.get_or_insert(Error { line, message: format!("there is already a kind called `{name}`: it is a word of the language; call yours `My{name}`") });
                continue;
            }
            if all.iter().any(|(there, ..)| there == file) {
                wrong.get_or_insert(Error { line, message: format!("there is already a kind called `{}`", camel(&name, true)) });
                continue;
            }
            let at = all.partition_point(|(there, ..)| there.as_path() < file);
            self.known.entry(name).or_default().insert(at, (file.to_path_buf(), meant, line));
        }
        wrong.map_or(Ok(()), Err)
    }

    fn of<'t>(&'t self, file: &'t Path) -> impl Iterator<Item = (&'t String, &'t (PathBuf, Is, usize))> + 't {
        self.known.iter().filter_map(move |(name, all)| Some((name, all.iter().find(|(there, ..)| there == file)?)))
    }

    /// The names a file tells, each with its number.
    pub fn names<'t>(&'t self, file: &'t Path) -> impl Iterator<Item = (&'t str, usize)> + 't {
        self.of(file).flat_map(|(_, (_, meant, _))| match meant {
            Is::One(names) => names.iter().map(String::as_str).zip(0..).collect(),
            Is::Same(_) | Is::Runs(..) | Is::Record(_) => Vec::new(),
        })
    }

    /// The text without any of them; every line stays where it is.
    fn plain(&self, file: &Path, text: &str) -> String {
        if self.known.is_empty() {
            return text.to_owned();
        }
        let (mut out, mut at) = (String::with_capacity(text.len()), 0);
        for (kind, meant, place, _) in told(text).unwrap_or_default() {
            out.push_str(&self.without(&text[at..place.start]));
            // when another file tells it as well, only what that one does not have
            let other = self.known.get(&kind).map(|all| &all[0]).filter(|(there, ..)| there != file);
            let theirs = match other {
                Some((_, Is::One(names), _)) => names.as_slice(),
                _ => &[],
            };
            let consts: Vec<String> = match &meant {
                Is::One(names) => {
                    // the names as texts, for `Sky[sky]`
                    let texts: Vec<String> = names.iter().map(|name| format!("'{}'", shown(name))).collect();
                    let list = format!("const {} = [{}];", called(&kind), texts.join(", "));
                    let own = names.iter().enumerate().filter(|(_, name)| !theirs.iter().any(|known| known.eq_ignore_ascii_case(name)));
                    own.map(|(n, name)| format!("const {name} = {n};")).chain(theirs.is_empty().then_some(list)).collect()
                }
                Is::Same(_) | Is::Runs(..) | Is::Record(_) => Vec::new(),
            };
            // a constant begins its line: those of a second kind stand behind the `;` of the first
            let lines = text[place.clone()].matches('\n').count();
            let first = text[place.clone()].find(|c: char| c == '\n').filter(|n| matches!(text[place.start..place.start + n].trim().to_ascii_lowercase().as_str(), "" | "type"));
            if first.is_some() {
                out.push('\n');
            }
            out.push_str(&consts.join(" "));
            out.push_str(&"\n".repeat(lines - usize::from(first.is_some())));
            at = place.end;
        }
        out + &self.without(&text[at..])
    }

    /// What a kind is to the game, as the plain language says it. `inside`: a procedure takes it, or answers with it.
    fn meant(&self, kind: &str, inside: bool, depth: usize) -> String {
        match self.known.get(&snake(kind)).map(|all| &all[0].1).filter(|_| depth < 8) {
            Some(Is::Same(other)) => self.meant(other, inside, depth + 1),
            Some(Is::Runs(takes, answers)) if !inside => {
                let takes: Vec<String> = takes.iter().map(|kind| snake(&self.meant(kind, true, 0))).collect();
                let answers = answers.as_ref().map(|kind| snake(&self.meant(kind, true, 0)));
                camel(&crate::native::read::called(&takes, answers.as_deref()), true)
            }
            Some(Is::One(_) | Is::Runs(..)) => "integer".to_owned(),
            Some(Is::Record(_)) | None => kind.to_owned(),
        }
    }

    /// What a record of the mod's own holds, those in it opened too; `None` when it is none.
    pub fn record(&self, kind: &str) -> Option<Vec<(String, String)>> {
        self.opened(kind, 0)
    }

    fn opened(&self, kind: &str, depth: usize) -> Option<Vec<(String, String)>> {
        match self.known.get(&snake(kind)).map(|all| &all[0].1).filter(|_| depth < 8)? {
            Is::Same(other) => self.opened(other, depth + 1),
            Is::Record(all) => Some(
                all.iter()
                    .flat_map(|(name, kind)| match self.opened(kind, depth + 1) {
                        Some(inner) => inner.into_iter().map(|(under, kind)| (format!("{name}.{under}"), kind)).collect(),
                        None => vec![(name.clone(), snake(&self.meant(kind, false, 0)))],
                    })
                    .collect(),
            ),
            _ => None,
        }
    }

    /// All records of the mod's own.
    pub fn records(&self) -> Vec<Record> {
        self.known.keys().filter_map(|name| Some((name.clone(), self.record(name)?))).collect()
    }

    fn without(&self, text: &str) -> String {
        let any = |text: &str| self.known.keys().any(|name| text.contains(&camel(name, true)) || text.contains(&camel(name, false)));
        if !any(text) {
            return text.to_owned();
        }
        let pieces = pieces(text, 0, 1);
        // where something is told or done no kind can stand: there it is a procedure called like one
        let does = |n: usize| {
            let before = n.checked_sub(1).map(|n| &pieces[n]);
            is(before, ";") || before.and_then(word).is_some_and(|word| ["procedure", "function", "begin", "do", "then", "else", "repeat"].iter().any(|one| word.eq_ignore_ascii_case(one)))
        };
        let (mut out, mut at, mut n) = (String::with_capacity(text.len()), 0, 0);
        while n < pieces.len() {
            let piece = &pieces[n];
            let new = match &piece.token {
                Token::Text(said) if said.contains('{') && any(said) => Some((n, self.in_braces(&text[piece.at.clone()]))),
                // a variable may be called like its kind: `sky: Sky`
                Token::Word(name) if name.starts_with(|c: char| c.is_ascii_uppercase()) && !is(n.checked_sub(1).map(|n| &pieces[n]), ".") && !does(n) => self.known.get(&snake(name)).map(|all| &all[0]).map(|(_, meant, _)| {
                    let before = |back: usize| n.checked_sub(back).and_then(|n| pieces.get(n));
                    match meant {
                        Is::Record(_) => (n, name.clone()),
                        Is::Same(_) | Is::Runs(..) => (n, self.meant(name, false, 0)),
                        Is::One(names) => {
                            let next = |sign: &str| is(pieces.get(n + 1), sign);
                            let random = is(before(1), "(") && before(2).and_then(word).is_some_and(|word| word.eq_ignore_ascii_case("random"));
                            if next(".") && pieces.get(n + 2).and_then(word).is_some_and(|word| word.eq_ignore_ascii_case("count")) {
                                (n + 2, names.len().to_string())
                            } else if before(1).and_then(word).is_some_and(|word| word.eq_ignore_ascii_case("in")) {
                                (n, format!("0..{}", names.len()))
                            } else if random {
                                (n, names.len().to_string())
                            } else if next("[") {
                                (n, called(name))
                            } else if next("(") {
                                (n, String::new())
                            } else {
                                (n, "integer".to_owned())
                            }
                        }
                    }
                }),
                _ => None,
            };
            if let Some((last, new)) = new {
                out.push_str(&text[at..piece.at.start]);
                out.push_str(&new);
                at = pieces[last].at.end;
                n = last;
            }
            n += 1;
        }
        out + &text[at..]
    }

    fn in_braces(&self, text: &str) -> String {
        let (mut out, mut rest) = (String::new(), text);
        while let Some((before, behind)) = rest.split_once('{') {
            let (inside, behind) = behind.split_at(behind.find('}').unwrap_or(behind.len()));
            let new = self.without(inside);
            // `{Sky.count}` is a plain number, which needs no braces
            match new != inside && new.bytes().all(|b| b.is_ascii_digit()) {
                true => {
                    out.extend([before, &new]);
                    rest = behind.strip_prefix('}').unwrap_or(behind);
                }
                false => {
                    out.extend([before, "{", &new]);
                    rest = behind;
                }
            }
        }
        out + rest
    }
}

/// What the list of its names is called: `SkyNames`.
fn called(name: &str) -> String {
    let said = snake(&super::names::as_said(name));
    format!("{}Names{}", camel(&said, true), if name.ends_with(super::names::OWN) { super::names::OWN } else { "" })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kind_of_ones_own_is_a_row_of_numbers() {
        let mut types = Types::default();
        let text = "type Sky = (Clear, HeavyRain,\n  Storm);\nvar\n  sky: Sky := Storm; // Sky\nfor s in Sky do a(s.Sky, Sky(2), Sky.count, Random(Sky), '{Sky[sky]} Sky {Sky.count}');\n";
        types.learn(Path::new("a.uw"), text, &|_| false).unwrap();
        assert_eq!(
            types.plain(Path::new("a.uw"), text),
            "const Clear = 0; const HeavyRain = 1; const Storm = 2; const SkyNames = ['Clear', 'Heavy rain', 'Storm'];\n\nvar\n  sky: integer := Storm; // Sky\nfor s in 0..3 do a(s.Sky, (2), 3, Random(3), '{SkyNames[sky]} Sky 3');\n"
        );
        assert_eq!(types.names(Path::new("a.uw")).collect::<Vec<_>>(), [("Clear", 0), ("HeavyRain", 1), ("Storm", 2)]);
        types.learn(Path::new("a.uw"), "", &|_| false).unwrap();
        assert_eq!(types.plain(Path::new("a.uw"), "x: Sky;"), "x: Sky;");
    }

    #[test]
    fn several_stand_under_one_word_and_wrong_ones_are_told() {
        let mut types = Types::default();
        let text = "type\n  Sky = (Clear, Rain);\n  Money = integer;\n\nvar a: Money;\n";
        types.learn(Path::new("a.uw"), text, &|_| false).unwrap();
        let plain = types.plain(Path::new("a.uw"), text);
        assert_eq!(plain, "\nconst Clear = 0; const Rain = 1; const SkyNames = ['Clear', 'Rain'];\n\n\nvar a: integer;\n");
        for (wrong, said) in [("type Sky = (A, );\n", "line 1: a kind of your own"), ("type Troop = (A);\n", "already a kind"), ("type Sky;\n", "is told like this")] {
            let error = Types::default().learn(Path::new("a.uw"), wrong, &|word| word == "troop").unwrap_err().to_string();
            assert!(error.contains(said), "{error}");
        }
    }
}
