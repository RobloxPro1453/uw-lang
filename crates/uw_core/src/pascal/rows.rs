//! All cards of one of the modder's own kinds as a table: `Trouble.count` is how many there are, `Trouble[n]` the
//! one with that number (from 1, in the order of the files), `Trouble[n].cost` what it says, and `RedJack.number`
//! a card's own number. What is asked by number becomes a function of the kind, made only when it is asked.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::path::{Path, PathBuf};

use super::cards::{is, pieces, word, Cards, Made, Piece};
use super::token::{camel, snake, Token};
use super::Things;

/// One card: its name and what it says.
#[derive(Debug, Clone)]
pub(super) struct Row {
    file: PathBuf,
    kind: String,
    name: String,
    says: BTreeMap<String, String>,
}

/// A list with a name, and what stands in it as it is written.
#[derive(Debug, Clone)]
pub(super) struct List {
    pub(super) file: PathBuf,
    line: usize,
    items: Vec<String>,
}

/// What was asked by number: the kind, and the field unless the card itself was meant.
pub type Asked = BTreeSet<(String, Option<String>)>;

impl Cards {
    /// Remembers the cards of a file, in their order.
    pub fn count(&mut self, file: &Path, made: &[Made]) {
        self.rows.retain(|row| row.file != file);
        self.rows.extend(made.iter().filter(|made| !made.kind.is_empty()).map(|made| Row { file: file.to_path_buf(), kind: made.kind.clone(), name: made.name.clone(), says: made.says.clone() }));
        self.rows.sort_by(|a, b| a.file.cmp(&b.file));
    }

    /// Remembers the lists of a file: `const ports = [Tihr, Praven];`, several under one `const` too.
    pub fn learn_lists(&mut self, file: &Path, text: &str) {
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
                    self.lists.insert(snake(name), List { file: file.to_path_buf(), line, items });
                }
                n = end + 1;
                n += usize::from(pieces.get(n).and_then(word).is_some_and(|word| word.eq_ignore_ascii_case("const")));
            }
        }
    }

    fn rows_of<'c>(&'c self, kind: &'c str) -> impl Iterator<Item = &'c Row> {
        self.rows.iter().filter(move |row| row.kind == kind)
    }

    /// The text with what it asks of all cards of a kind answered; the lines stay.
    pub fn ask(&self, text: &str, asked: &mut Asked) -> Result<String, super::Error> {
        if self.kinds.is_empty() && self.lists.is_empty() {
            return Ok(text.to_owned());
        }
        self.answer(text, 1, asked)
    }

    fn answer(&self, text: &str, first: usize, asked: &mut Asked) -> Result<String, super::Error> {
        // most files say nothing of it
        if !self.kinds.keys().any(|kind| text.contains(&camel(kind, true))) && !text.contains(".number") && !self.lists.keys().any(|list| text.contains(&camel(list, false)) || text.contains(&camel(list, true))) {
            return Ok(text.to_owned());
        }
        let pieces = pieces(text, 0, first);
        let mut out = String::new();
        let (mut at, mut n) = (0, 0);
        while n < pieces.len() {
            let piece = &pieces[n];
            let new = match &piece.token {
                Token::Text(said) if said.contains('{') => Some((n + 1, self.in_text(&text[piece.at.clone()], piece.line, asked)?)),
                Token::Word(name) if !is(n.checked_sub(1).map(|before| &pieces[before]), ".") => self.one(text, &pieces, n, name, asked)?,
                _ => None,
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
        Ok(out)
    }

    /// What stands at `n`, and the first piece behind it, when it asks for something here.
    fn one(&self, text: &str, pieces: &[Piece], n: usize, name: &str, asked: &mut Asked) -> Result<Option<(usize, String)>, super::Error> {
        let field = |n: usize| if is(pieces.get(n), ".") { pieces.get(n + 1).and_then(word).map(snake) } else { None };
        let line = pieces[n].line;
        let wrong = |message: String| Err(super::Error { line, message });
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
            asked.insert((list.clone(), None));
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
            let which = self.answer(&text[pieces[n + 1].at.end..pieces[close].at.start], line, asked)?;
            let last = list.items.len() - 1;
            if which.trim().is_empty() || which.trim().parse::<usize>().is_ok_and(|which| which > last) {
                return wrong(format!("`{name}` goes from `{name}[0]` to `{name}[{last}]`"));
            }
            asked.insert((kind.clone(), None));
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
        let which = self.answer(&text[inside], line, asked)?;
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
        asked.insert((kind, said));
        Ok(Some((next, format!("{function}({})", which.trim()))))
    }

    /// `'{Trouble[n].what}'`
    fn in_text(&self, text: &str, line: usize, asked: &mut Asked) -> Result<String, super::Error> {
        let mut out = String::new();
        let mut rest = text;
        while let Some(from) = rest.find('{') {
            let Some(len) = rest[from..].find('}') else { break };
            let inside = &rest[from + 1..from + len];
            let new = self.answer(inside, line, asked)?;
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
    pub fn answers(&self, asked: &Asked, things: &Things) -> Vec<(PathBuf, Result<Made, String>)> {
        let file = |kind: &str| self.kinds.get(kind).map(|kind| &kind.file).or_else(|| self.lists.get(kind).map(|list| &list.file));
        asked.iter().filter_map(|(kind, field)| Some((file(kind)?.clone(), self.function(kind, field.as_deref(), things)))).collect()
    }

    fn function(&self, kind: &str, field: Option<&str>, things: &Things) -> Result<Made, String> {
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
fn by_number(shown: &str, (file, line): (&Path, usize), name: String, field: &str, own: Option<&str>, rows: &[(&str, &str)], first: usize, things: &Things) -> Result<Made, String> {
    let of_what = if field.is_empty() { shown.to_owned() } else { camel(field, false) };
    let mut types = BTreeMap::new();
    for (name, value) in rows {
        // some things of the game are called by a number: `1` is a skin too
        let word = !value.starts_with(|c: char| c.is_ascii_digit()) && value.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
        let of = match (own, value) {
            (Some(own), _) => camel(own, true),
            (_, value) if value.starts_with(['\'', '"']) => "text".to_owned(),
            (_, value) if value.starts_with('[') => return Err(format!("{}: line {line}: `{shown}[n]{}` is a list, and a list cannot be asked by number", file.display(), if field.is_empty() { String::new() } else { format!(".{of_what}") })),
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
        let (of, other) = (a(&of), a(&other));
        return Err(format!("{}: line {}: `{}` is {of} in `{one}` and {other} in `{two}`; asked by number it must be the same in all", file.display(), line, of_what));
    }
    let start = match of.as_str() {
        "text" => String::new(),
        "integer" | "boolean" => "  result := 0;\n".to_owned(),
        _ => "  result := -1;\n".to_owned(),
    };
    let arms: String = rows.iter().enumerate().map(|(at, (_, value))| format!("    {}: result := {value};\n", at + first)).collect();
    let text = format!("function {name}(which: integer): {of};\nbegin\n{start}  case which of\n{arms}  end;\nend;\n");
    Ok(Made { card: shown.to_owned(), used: line, text, from: file.to_path_buf(), from_line: line, lines: None, kind: String::new(), name, says: BTreeMap::new() })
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
            let (_, made) = cards.lay(Path::new("a.uw"), text).unwrap();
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
        assert_eq!(cards.ask(text, &mut asked).unwrap(), "a := SingersAt(Random(2));\nmessage('{WordsAt(Random(2))}');\nfor s in singers do b(s.singers);\n");
        let mut things = Things::default();
        ["ymira", "rolf"].iter().for_each(|name| things.add("troop", name));
        let answers: Vec<String> = cards.answers(&asked, &things).into_iter().map(|(_, made)| made.unwrap().text).collect();
        assert_eq!(answers[0], "function SingersAt(which: integer): Troop;\nbegin\n  result := -1;\n  case which of\n    0: result := Ymira;\n    1: result := Rolf;\n  end;\nend;\n");
        assert!(answers[1].contains("): text;") && answers[1].contains("0: result := 'a, b';"), "{answers:?}");
        let error = cards.ask("a := singers[2];\n", &mut asked).unwrap_err().to_string();
        assert!(error.contains("`singers[0]` to `singers[1]`"), "{error}");
    }

    #[test]
    fn cards_are_asked_by_number() {
        let cards = cards("  menu Self;");
        let mut asked = Asked::new();
        let text = "a := math.randomInRange(1, Trouble.count);\nx := Trouble[Trouble.count - Toll.number].cost; // Trouble.count\nmessage('{Trouble[a].what} {Rain.number}');\nm := Trouble[a];\ntrouble.count := 1;\n";
        assert_eq!(
            cards.ask(text, &mut asked).unwrap(),
            "a := math.randomInRange(1, 2);\nx := TroubleCost(2 - 1); // Trouble.count\nmessage('{TroubleWhat(a)} 2');\nm := TroubleAt(a);\ntrouble.count := 1;\n"
        );
        let mut things = Things::default();
        things.add("troop", "king_harlaus");
        asked.insert(("trouble".to_owned(), Some("who".to_owned())));
        let answers: Vec<String> = cards.answers(&asked, &things).into_iter().map(|(_, made)| made.unwrap().text).collect();
        assert_eq!(answers[0], "function TroubleAt(which: integer): Menu;\nbegin\n  result := -1;\n  case which of\n    1: result := Toll;\n    2: result := Rain;\n  end;\nend;\n");
        assert!(answers[1].contains("): integer;") && answers[1].contains("1: result := 5;\n    2: result := 100;"), "{answers:?}");
        assert!(answers[2].contains("): text;\nbegin\n  case which of\n    1: result := 'A toll.';"), "{answers:?}");
        assert!(answers[3].contains("): Troop;\nbegin\n  result := -1;"), "{answers:?}");
    }

    #[test]
    fn what_cannot_be_asked_is_said() {
        let cards = cards("");
        let error = |text: &str| cards.ask(text, &mut Asked::new()).unwrap_err().to_string();
        assert_eq!(error("\nx := Trouble[1];"), "line 2: a `Trouble` is no thing of the game; ask for what it says: `Trouble[n].what`, `Trouble[n].cost`, `Trouble[n].who`");
        assert_eq!(error("x := Trouble[].cost;"), "line 1: which `Trouble`? Say its number: `Trouble[1]`");
    }
}
