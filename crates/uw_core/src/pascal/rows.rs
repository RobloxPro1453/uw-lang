//! All cards of one of the modder's own kinds as a table: `Trouble.count` is how many there are, `Trouble[n]` the
//! one with that number (from 1, in the order of the files), `Trouble[n].cost` what it says, and `RedJack.number`
//! a card's own number. What is asked by number becomes a function of the kind, made only when it is asked.

use std::collections::BTreeMap;
use std::ops::Range;
use std::path::{Path, PathBuf};

use super::cards::{is, pieces, word, Cards, Made, Piece};
use super::front::{Front, Laid, Reading, Wrong};
use super::token::{camel, snake, Error, Token};
use super::Things;

/// One card: its name and what it says.
#[derive(Debug, Clone)]
pub(super) struct Row {
    pub(super) file: PathBuf,
    pub(super) kind: String,
    pub(super) name: String,
    pub(super) says: BTreeMap<String, String>,
}

/// A list with a name, and what stands in it as it is written.
#[derive(Debug, Clone)]
pub(super) struct List {
    pub(super) file: PathBuf,
    line: usize,
    pub(super) items: Vec<String>,
}

/// What was asked by number: the kind, and the field unless the card itself was meant; and the first line that asks.
pub type Asked = BTreeMap<(String, Option<String>), usize>;

/// The function for something that is asked by number.
#[derive(Debug, Clone)]
pub struct Answer {
    pub what: (String, Option<String>),
    /// the file the kind or the list stands in
    pub file: PathBuf,
    /// answers nothing when it cannot be asked so, but everybody may call it: the mistake shows once
    pub made: Made,
    /// why not, on a line of `file`
    pub wrong: Option<Error>,
}

/// The step of `front.rs`: the cards a file has, by their kinds.
pub(super) fn learn(front: &mut Front, reading: &Reading, laid: &Laid) -> Result<(), Error> {
    front.cards.count(reading.file, &laid.made);
    Ok(())
}

/// What is asked of all cards of a kind is answered, now that each is known.
pub(super) fn lay(front: &Front, file: &Path, laid: &mut Laid) -> Result<(), Wrong> {
    let mut asked = std::mem::take(&mut laid.asked);
    let done = laid.change(&mut |text, card| {
        let mut here = Asked::new();
        let new = front.cards.ask(text, &mut here);
        for (what, line) in here {
            let line = card.map_or(line, |card| if card.from == file { card.line(line) } else { card.used });
            asked.entry(what).or_insert(line);
        }
        new
    });
    laid.asked = asked;
    done
}

fn whole((text, wrong): (String, Option<Error>)) -> Result<String, Error> {
    wrong.map_or(Ok(text), Err)
}

impl Cards {
    /// Remembers the cards of a file, in their order.
    pub(super) fn count(&mut self, file: &Path, made: &[Made]) {
        self.rows.retain(|row| row.file != file);
        self.rows.extend(made.iter().filter(|made| !made.kind.is_empty()).map(|made| Row { file: file.to_path_buf(), kind: made.kind.clone(), name: made.name.clone(), says: made.says.clone() }));
        self.rows.sort_by(|a, b| a.file.cmp(&b.file));
    }

    /// Remembers the lists of a file: `const ports = [Tihr, Praven];`, several under one `const` too.
    pub(super) fn learn_lists(&mut self, file: &Path, text: &str) {
        self.lists.retain(|_, list| list.file != file);
        let mut at = 0;
        for (n, line) in text.split_inclusive('\n').enumerate() {
            let start = at;
            at += line.len();
            if !line.get(..5).is_some_and(|word| word.eq_ignore_ascii_case("const")) || !line[5..].starts_with(char::is_whitespace) {
                continue;
            }
            let pieces = pieces(text, start, n + 1);
            let mut n = 1;
            while let Some(name) = pieces.get(n).and_then(word).filter(|_| is(pieces.get(n + 1), "=") || is(pieces.get(n + 1), ":=")) {
                let line = pieces[n].line;
                let end = (n..pieces.len()).find(|at| is(pieces.get(*at), ";")).unwrap_or(pieces.len());
                if is(pieces.get(n + 2), "[") && end > n + 3 && is(pieces.get(end - 1), "]") {
                    let mut items = Vec::new();
                    let (mut from, mut depth) = (n + 3, 0);
                    for at in n + 3..end {
                        depth += i32::from(is(pieces.get(at), "(")) - i32::from(is(pieces.get(at), ")"));
                        if depth == 0 && is(pieces.get(at), ",") || at + 1 == end {
                            if at > from {
                                items.push(text[pieces[from].at.start..pieces[at - 1].at.end].to_owned());
                            }
                            from = at + 1;
                        }
                    }
                    // two of one name are told by who reads the constants; the last by path counts
                    if self.lists.get(&snake(name)).is_none_or(|there| there.file.as_path() <= file) {
                        self.lists.insert(snake(name), List { file: file.to_path_buf(), line, items });
                    }
                }
                n = end + 1;
                n += usize::from(pieces.get(n).and_then(word).is_some_and(|word| word.eq_ignore_ascii_case("const")));
            }
        }
    }

    fn rows_of<'c>(&'c self, kind: &'c str) -> impl Iterator<Item = &'c Row> {
        self.rows.iter().filter(move |row| row.kind == kind)
    }

    /// Does this list, this kind or a card of it stand in the file?
    pub(super) fn stands_in(&self, kind: &str, file: &Path) -> bool {
        self.kinds.get(kind).is_some_and(|kind| kind.file == file) || self.lists.get(kind).is_some_and(|list| list.file == file) || self.rows_of(kind).any(|row| row.file == file)
    }

    /// The text with what it asks of all cards of a kind answered; the lines stay.
    /// What is wrong is left as it is written, and the first of it told.
    pub(super) fn ask(&self, text: &str, asked: &mut Asked) -> (String, Option<Error>) {
        if self.kinds.is_empty() && self.lists.is_empty() {
            return (text.to_owned(), None);
        }
        self.answer(text, 1, asked)
    }

    fn answer(&self, text: &str, first: usize, asked: &mut Asked) -> (String, Option<Error>) {
        // most files say nothing of it
        if !self.kinds.keys().any(|kind| text.contains(&camel(kind, true))) && !text.contains(".number") && !self.lists.keys().any(|list| text.contains(&camel(list, false)) || text.contains(&camel(list, true))) {
            return (text.to_owned(), None);
        }
        let pieces = pieces(text, 0, first);
        let (mut out, mut wrong) = (String::new(), None);
        let (mut at, mut n) = (0, 0);
        while n < pieces.len() {
            let piece = &pieces[n];
            let new = match &piece.token {
                Token::Text(said) if said.contains('{') => self.in_text(&text[piece.at.clone()], piece.line, asked).map(|new| Some((n + 1, new))),
                Token::Word(name) if !is(n.checked_sub(1).map(|before| &pieces[before]), ".") => self.one(text, &pieces, n, name, asked),
                _ => Ok(None),
            };
            let new = match new {
                Ok(new) => new,
                Err(error) => {
                    wrong.get_or_insert(error);
                    // what stands between its brackets was read already
                    let mut open = 0;
                    let close = is(pieces.get(n + 1), "[").then(|| {
                        pieces.iter().enumerate().skip(n + 1).find_map(|(at, piece)| {
                            open += i32::from(is(Some(piece), "[")) - i32::from(is(Some(piece), "]"));
                            (open == 0).then_some(at)
                        })
                    });
                    n = close.flatten().unwrap_or(n) + 1;
                    continue;
                }
            };
            let Some((next, new)) = new else {
                n += 1;
                continue;
            };
            out.push_str(&text[at..piece.at.start]);
            out.push_str(&new);
            // a number between brackets may stand on several lines
            let gone = &text[piece.at.start..pieces[next - 1].at.end];
            out.push_str(&"\n".repeat(gone.matches('\n').count().saturating_sub(new.matches('\n').count())));
            at = pieces[next - 1].at.end;
            n = next;
        }
        out.push_str(&text[at..]);
        (out, wrong)
    }

    /// What stands at `n`, and the first piece behind it, when it asks for something here.
    fn one(&self, text: &str, pieces: &[Piece], n: usize, name: &str, asked: &mut Asked) -> Result<Option<(usize, String)>, Error> {
        let field = |n: usize| if is(pieces.get(n), ".") { pieces.get(n + 1).and_then(word).map(snake) } else { None };
        let line = pieces[n].line;
        let wrong = |message: String| Err(Error { line, message });
        if field(n + 1).as_deref() == Some("number")
            && let Some(row) = self.rows.iter().find(|row| row.name == name && !row.says.contains_key("number"))
        {
            let number = self.rows_of(&row.kind).position(|one| one.name == name).unwrap_or_default() + 1;
            return Ok(Some((n + 3, number.to_string())));
        }
        let kind = snake(name);
        let close = |from: usize, open: &str, shut: &str| {
            let mut depth = 0;
            pieces.iter().enumerate().skip(from).find_map(|(at, piece)| {
                depth += i32::from(is(Some(piece), open)) - i32::from(is(Some(piece), shut));
                (depth == 0).then_some(at)
            })
        };
        // `Random(ports)`: one of them
        if kind == "random"
            && is(pieces.get(n + 1), "(")
            && is(pieces.get(n + 3), ")")
            && let Some(list) = pieces.get(n + 2).and_then(word).map(snake)
            && let Some(there) = self.lists.get(&list)
        {
            asked.entry((list.clone(), None)).or_insert(line);
            return Ok(Some((n + 4, format!("{}({name}({}))", called(&list, None), there.items.len()))));
        }
        if let Some(list) = self.lists.get(&kind).filter(|_| !self.kinds.contains_key(&kind)) {
            if field(n + 1).as_deref() == Some("count") {
                return Ok(Some((n + 3, list.items.len().to_string())));
            }
            if !is(pieces.get(n + 1), "[") {
                return Ok(None);
            }
            let Some(close) = close(n + 1, "[", "]") else { return wrong(format!("`]` is missing after `{name}[`")) };
            let which = whole(self.answer(&text[pieces[n + 1].at.end..pieces[close].at.start], line, asked))?;
            let last = list.items.len() - 1;
            if which.trim().is_empty() || which.trim().parse::<usize>().is_ok_and(|which| which > last) {
                return wrong(format!("`{name}` goes from `{name}[0]` to `{name}[{last}]`"));
            }
            asked.entry((kind.clone(), None)).or_insert(line);
            return Ok(Some((close + 1, format!("{}({})", called(&kind, None), which.trim()))));
        }
        let Some(meant) = self.kinds.get(&kind).filter(|_| name == camel(&kind, true)) else { return Ok(None) };
        if field(n + 1).as_deref() == Some("count") {
            return Ok(Some((n + 3, self.rows_of(&kind).count().to_string())));
        }
        if !is(pieces.get(n + 1), "[") {
            return Ok(None);
        }
        let Some(close) = close(n + 1, "[", "]") else { return wrong(format!("`]` is missing after `{name}[`")) };
        let inside: Range<usize> = pieces[n + 1].at.end..pieces[close].at.start;
        let which = whole(self.answer(&text[inside], line, asked))?;
        if which.trim().is_empty() {
            return wrong(format!("which `{name}`? Say its number: `{name}[1]`"));
        }
        if self.rows_of(&kind).next().is_none() {
            return wrong(format!("there is no `{name}` yet to ask by number"));
        }
        let said = field(close + 1).filter(|field| meant.says.iter().any(|(said, _)| said == field));
        if said.is_none() && meant.own.is_none() {
            let there: Vec<String> = meant.says.iter().map(|(said, _)| format!("`{name}[n].{}`", camel(said, false))).collect();
            return wrong(format!("a `{name}` is no thing of the game; ask for what it says: {}", there.join(", ")));
        }
        let next = close + 1 + if said.is_some() { 2 } else { 0 };
        let function = called(&kind, said.as_deref());
        asked.entry((kind, said)).or_insert(line);
        Ok(Some((next, format!("{function}({})", which.trim()))))
    }

    /// `'{Trouble[n].what}'`
    fn in_text(&self, text: &str, line: usize, asked: &mut Asked) -> Result<String, Error> {
        let mut out = String::new();
        let mut rest = text;
        while let Some(from) = rest.find('{') {
            let Some(len) = rest[from..].find('}') else { break };
            let inside = &rest[from + 1..from + len];
            let new = whole(self.answer(inside, line, asked))?;
            out.push_str(&rest[..from]);
            // a number that is known now is the text itself
            if new != inside && new.bytes().all(|b| b.is_ascii_digit()) {
                out.push_str(&new);
            } else {
                out.push_str(&format!("{{{new}}}"));
            }
            rest = &rest[from + len + 1..];
        }
        Ok(out + rest)
    }

    /// The functions that answer what was asked, each with the file its kind stands in.
    pub(super) fn answers(&self, asked: &Asked, things: &Things) -> Vec<Answer> {
        let file = |kind: &str| self.kinds.get(kind).map(|kind| &kind.file).or_else(|| self.lists.get(kind).map(|list| &list.file));
        let one = |what: &(String, Option<String>)| {
            let file = file(&what.0)?.clone();
            let (made, wrong) = self.function(&what.0, what.1.as_deref(), things);
            Some(Answer { what: what.clone(), file, made, wrong })
        };
        asked.keys().filter_map(one).collect()
    }

    fn function(&self, kind: &str, field: Option<&str>, things: &Things) -> (Made, Option<Error>) {
        if let Some(list) = self.lists.get(kind).filter(|_| !self.kinds.contains_key(kind)) {
            let rows: Vec<(&str, &str)> = list.items.iter().map(|item| (item.as_str(), item.as_str())).collect();
            return by_number(&camel(kind, false), (&list.file, list.line), called(kind, None), "", None, &rows, 0, things);
        }
        let meant = &self.kinds[kind];
        let shown = camel(kind, true);
        let rows: Vec<(&str, &str)> = self.rows_of(kind).filter_map(|row| Some((row.name.as_str(), field.map_or(Some(row.name.as_str()), |field| row.says.get(field).map(String::as_str))?))).collect();
        by_number(&shown, (&meant.file, meant.line), called(kind, field), field.unwrap_or_default(), field.is_none().then(|| meant.own.as_deref().unwrap_or_default()), &rows, 1, things)
    }
}

/// `function PortsAt(which: integer): Party;` over the `rows`, each a name and its value, counted from `first`.
/// `own`: what they all are, when that is known.
#[allow(clippy::too_many_arguments)]
fn by_number(shown: &str, (file, line): (&Path, usize), name: String, field: &str, own: Option<&str>, rows: &[(&str, &str)], first: usize, things: &Things) -> (Made, Option<Error>) {
    let of_what = if field.is_empty() { shown.to_owned() } else { camel(field, false) };
    let mut types = BTreeMap::new();
    let mut wrong = None;
    for (name, value) in rows {
        // some things of the game are called by a number: `1` is a skin too
        let word = !value.starts_with(|c: char| c.is_ascii_digit()) && value.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
        let of = match (own, value) {
            (Some(own), _) => camel(own, true),
            (_, value) if value.starts_with(['\'', '"']) => "text".to_owned(),
            (_, value) if value.starts_with('[') => {
                wrong.get_or_insert(format!("`{shown}[n]{}` is a list, and a list cannot be asked by number", if field.is_empty() { String::new() } else { format!(".{of_what}") }));
                continue;
            }
            (_, value) if matches!(value.to_ascii_lowercase().as_str(), "true" | "false") => "boolean".to_owned(),
            // nobody
            (_, value) if matches!(*value, "-1" | "none") => continue,
            (_, value) if word => things.kind(&snake(value)).map_or_else(|| "integer".to_owned(), |kind| camel(kind, true)),
            _ => "integer".to_owned(),
        };
        types.entry(of).or_insert(*name);
    }
    let mut types = types.into_iter();
    let (of, one) = types.next().unwrap_or_else(|| ("integer".to_owned(), ""));
    if let Some((other, two)) = types.next() {
        let a = |of: &str| format!("{} {of}", if of.starts_with(['a', 'e', 'i', 'o', 'u', 'A', 'E', 'I', 'O', 'U']) { "an" } else { "a" });
        wrong.get_or_insert(format!("`{of_what}` is {} in `{one}` and {} in `{two}`; asked by number it must be the same in all", a(&of), a(&other)));
    }
    let start = match of.as_str() {
        "text" if wrong.is_some() => "  result := '';\n".to_owned(),
        "text" => String::new(),
        "integer" | "boolean" => "  result := 0;\n".to_owned(),
        _ => "  result := -1;\n".to_owned(),
    };
    let arms: String = rows.iter().enumerate().map(|(at, (_, value))| format!("    {}: result := {value};\n", at + first)).collect();
    let cases = if wrong.is_some() { String::new() } else { format!("  case which of\n{arms}  end;\n") };
    let text = format!("function {name}(which: integer): {of};\nbegin\n{start}{cases}end;\n");
    let made = Made { card: shown.to_owned(), used: line, text, from: file.to_path_buf(), from_line: line, lines: None, kind: String::new(), name, says: BTreeMap::new() };
    (made, wrong.map(|message| Error { line, message }))
}

/// `TroubleCost`, `TroubleAt`
fn called(kind: &str, field: Option<&str>) -> String {
    format!("{}{}", camel(kind, true), camel(field.unwrap_or("at"), true))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cards(own: &str) -> Cards {
        let mut cards = Cards::default();
        let kind = format!("card Trouble(what, cost := 100, who := -1);\nbegin\n{own}\n  procedure SelfTell;\n  begin\n    message('{{Self.number}}');\n  end;\nend;\n");
        cards.learn(Path::new("trouble.uw"), &kind, &|_| false).unwrap();
        // the second file is read first
        for (file, text) in [("b.uw", "trouble Rain;\nbegin\n  what := 'It rains.';\n  who := KingHarlaus;\nend;\n"), ("a.uw", "trouble Toll;\nbegin\n  what := 'A toll.';\n  cost := 5;\nend;\n")] {
            let (_, made) = cards.lay(Path::new("a.uw"), text, &|_| None).unwrap();
            cards.count(Path::new(file), &made);
        }
        cards
    }

    #[test]
    fn a_list_with_a_name_is_asked_like_them() {
        let mut cards = Cards::default();
        cards.learn(Path::new("a.uw"), "const\n  singers = [Ymira, Rolf];\n  most = 5;\nconst words = ['a, b', 'c'];\n", &|_| false).unwrap();
        let mut asked = Asked::new();
        let text = "a := singers[Random(singers.count)];\nmessage('{Random(words)}');\nfor s in singers do b(s.singers);\n";
        assert_eq!(super::whole(cards.ask(text, &mut asked)).unwrap(), "a := SingersAt(Random(2));\nmessage('{WordsAt(Random(2))}');\nfor s in singers do b(s.singers);\n");
        let mut things = Things::default();
        ["ymira", "rolf"].iter().for_each(|name| things.add("troop", name));
        let answers: Vec<String> = cards.answers(&asked, &things).into_iter().map(|answer| answer.made.text).collect();
        assert_eq!(answers[0], "function SingersAt(which: integer): Troop;\nbegin\n  result := -1;\n  case which of\n    0: result := Ymira;\n    1: result := Rolf;\n  end;\nend;\n");
        assert!(answers[1].contains("): text;") && answers[1].contains("0: result := 'a, b';"), "{answers:?}");
        let error = super::whole(cards.ask("a := singers[2];\n", &mut asked)).unwrap_err().to_string();
        assert!(error.contains("`singers[0]` to `singers[1]`"), "{error}");
    }

    #[test]
    fn cards_are_asked_by_number() {
        let cards = cards("  menu Self;");
        let mut asked = Asked::new();
        let text = "a := math.randomInRange(1, Trouble.count);\nx := Trouble[Trouble.count - Toll.number].cost; // Trouble.count\nmessage('{Trouble[a].what} {Rain.number}');\nm := Trouble[a];\ntrouble.count := 1;\n";
        assert_eq!(
            super::whole(cards.ask(text, &mut asked)).unwrap(),
            "a := math.randomInRange(1, 2);\nx := TroubleCost(2 - 1); // Trouble.count\nmessage('{TroubleWhat(a)} 2');\nm := TroubleAt(a);\ntrouble.count := 1;\n"
        );
        let mut things = Things::default();
        things.add("troop", "king_harlaus");
        asked.insert(("trouble".to_owned(), Some("who".to_owned())), 1);
        let answers: Vec<String> = cards.answers(&asked, &things).into_iter().map(|answer| answer.made.text).collect();
        assert_eq!(answers[0], "function TroubleAt(which: integer): Menu;\nbegin\n  result := -1;\n  case which of\n    1: result := Toll;\n    2: result := Rain;\n  end;\nend;\n");
        assert!(answers[1].contains("): integer;") && answers[1].contains("1: result := 5;\n    2: result := 100;"), "{answers:?}");
        assert!(answers[2].contains("): text;\nbegin\n  case which of\n    1: result := 'A toll.';"), "{answers:?}");
        assert!(answers[3].contains("): Troop;\nbegin\n  result := -1;"), "{answers:?}");
    }

    #[test]
    fn what_cannot_be_asked_is_said() {
        let cards = cards("");
        let error = |text: &str| super::whole(cards.ask(text, &mut Asked::new())).unwrap_err().to_string();
        assert_eq!(error("\nx := Trouble[1];"), "line 2: a `Trouble` is no thing of the game; ask for what it says: `Trouble[n].what`, `Trouble[n].cost`, `Trouble[n].who`");
        assert_eq!(error("x := Trouble[].cost;"), "line 1: which `Trouble`? Say its number: `Trouble[1]`");
    }
}
