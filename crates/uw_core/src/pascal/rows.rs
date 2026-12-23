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

/// What was asked by number: the kind, and the field unless the card itself was meant.
pub type Asked = BTreeSet<(String, Option<String>)>;

impl Cards {
    /// Remembers the cards of a file, in their order.
    pub fn count(&mut self, file: &Path, made: &[Made]) {
        self.rows.retain(|row| row.file != file);
        self.rows.extend(made.iter().filter(|made| !made.kind.is_empty()).map(|made| Row { file: file.to_path_buf(), kind: made.kind.clone(), name: made.name.clone(), says: made.says.clone() }));
        self.rows.sort_by(|a, b| a.file.cmp(&b.file));
    }

    fn rows_of<'c>(&'c self, kind: &'c str) -> impl Iterator<Item = &'c Row> {
        self.rows.iter().filter(move |row| row.kind == kind)
    }

    /// The text with what it asks of all cards of a kind answered; the lines stay.
    pub fn ask(&self, text: &str, asked: &mut Asked) -> Result<String, super::Error> {
        if self.kinds.is_empty() {
            return Ok(text.to_owned());
        }
        self.answer(text, 1, asked)
    }

    fn answer(&self, text: &str, first: usize, asked: &mut Asked) -> Result<String, super::Error> {
        // most files say nothing of it
        if !self.kinds.keys().any(|kind| text.contains(&camel(kind, true))) && !text.contains(".number") {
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
        let Some(meant) = self.kinds.get(&kind).filter(|_| name == camel(&kind, true)) else { return Ok(None) };
        if field(n + 1).as_deref() == Some("count") {
            return Ok(Some((n + 3, self.rows_of(&kind).count().to_string())));
        }
        if !is(pieces.get(n + 1), "[") {
            return Ok(None);
        }
        let mut depth = 0;
        let close = pieces.iter().enumerate().skip(n + 1).find_map(|(at, piece)| {
            depth += i32::from(is(Some(piece), "[")) - i32::from(is(Some(piece), "]"));
            (depth == 0).then_some(at)
        });
        let Some(close) = close else { return wrong(format!("`]` is missing after `{name}[`")) };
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
        asked.iter().filter_map(|(kind, field)| Some((self.kinds.get(kind)?.file.clone(), self.function(kind, field.as_deref(), things)))).collect()
    }

    fn function(&self, kind: &str, field: Option<&str>, things: &Things) -> Result<Made, String> {
        let meant = &self.kinds[kind];
        let shown = camel(kind, true);
        let rows: Vec<(&str, &str)> = self.rows_of(kind).filter_map(|row| Some((row.name.as_str(), field.map_or(Some(row.name.as_str()), |field| row.says.get(field).map(String::as_str))?))).collect();
        let mut types = BTreeMap::new();
        for (name, value) in &rows {
            // some things of the game are called by a number: `1` is a skin too
            let word = !value.starts_with(|c: char| c.is_ascii_digit()) && value.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
            let of = match (field, value) {
                (None, _) => camel(meant.own.as_deref().unwrap_or_default(), true),
                (_, value) if value.starts_with(['\'', '"']) => "text".to_owned(),
                (_, value) if value.starts_with('[') => return Err(format!("{}: line {}: `{shown}[n].{}` is a list, and a list cannot be asked by number", meant.file.display(), meant.line, camel(field.unwrap_or_default(), false))),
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
            return Err(format!("{}: line {}: `{}` is {of} in `{one}` and {other} in `{two}`; asked by number it must be the same in all", meant.file.display(), meant.line, camel(field.unwrap_or_default(), false)));
        }
        let name = called(kind, field);
        let start = match of.as_str() {
            "text" => String::new(),
            "integer" | "boolean" => "  result := 0;\n".to_owned(),
            _ => "  result := -1;\n".to_owned(),
        };
        let arms: String = rows.iter().enumerate().map(|(at, (_, value))| format!("    {}: result := {value};\n", at + 1)).collect();
        let text = format!("function {name}(which: integer): {of};\nbegin\n{start}  case which of\n{arms}  end;\nend;\n");
        Ok(Made { card: shown, used: meant.line, text, from: meant.file.clone(), from_line: meant.line, lines: None, kind: String::new(), name, says: BTreeMap::new() })
    }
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
