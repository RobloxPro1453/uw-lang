//! Kinds of the modder's own: `type Sky = (Clear, Rain, Storm);`.
//!
//! The game knows only numbers, so before a file is read each name becomes a constant, counted from 0, and what is a
//! `Sky` is an `integer`. `Sky.count`, `Random(Sky)`, `for one in Sky do`, `Sky(2)` and the name as a text,
//! `Sky[sky]`, are written for what they stand for. `type Money = integer;` is another word for a kind.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::cards::{is, pieces, word};
use super::token::{camel, snake, Error, Token};

#[derive(Debug, Clone, PartialEq)]
enum Is {
    One(Vec<String>),
    Same(String),
}

/// The kinds a mod makes, by name, each with the file it stands in.
#[derive(Debug, Clone, Default)]
pub struct Types {
    known: BTreeMap<String, (PathBuf, Is, usize)>,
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
            let end = (n..pieces.len()).find(|n| is(pieces.get(*n), ";")).filter(|_| is(pieces.get(n + 1), "=")).ok_or_else(wrong)?;
            let inside = &pieces[n + 2..end];
            let meant = match (inside.first(), inside.last()) {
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
    let said = snake(name).replace('_', " ");
    said[..1].to_ascii_uppercase() + &said[1..]
}

impl Types {
    /// Remembers what a file tells, in place of what it told before. `taken`: words that mean something already.
    pub fn learn(&mut self, file: &Path, text: &str, taken: &dyn Fn(&str) -> bool) -> Result<(), Error> {
        self.known.retain(|_, (there, ..)| there != file);
        for (name, meant, _, line) in told(text)? {
            if taken(&name) || matches!(name.as_str(), "integer" | "boolean" | "text" | "string") || self.known.contains_key(&name) {
                return Err(Error { line, message: format!("there is already a kind called `{}`", camel(&name, true)) });
            }
            self.known.insert(name, (file.to_path_buf(), meant, line));
        }
        Ok(())
    }

    /// The names a file tells, each with its number.
    pub fn names<'t>(&'t self, file: &'t Path) -> impl Iterator<Item = (&'t str, usize)> + 't {
        self.known.values().filter(move |(there, ..)| there == file).flat_map(|(_, meant, _)| match meant {
            Is::One(names) => names.iter().map(String::as_str).zip(0..).collect(),
            Is::Same(_) => Vec::new(),
        })
    }

    /// Is one of this file's kinds, or a name in it, called like something the game has?
    pub fn clash(&self, file: &Path, things: &super::Things) -> Result<(), Error> {
        for (called, (_, meant, line)) in self.known.iter().filter(|(_, (there, ..))| there == file) {
            let mut names = vec![camel(called, true)];
            if let Is::One(own) = meant {
                names.extend(own.iter().cloned());
            }
            if let Some((name, kind)) = names.iter().find_map(|name| Some((name, things.kind_of(&snake(name))?))) {
                return Err(Error { line: *line, message: format!("`{name}` is a {} of the game's already; pick another name for it", camel(kind, false).to_lowercase()) });
            }
        }
        Ok(())
    }

    /// The text without any of them; every line stays where it is.
    pub fn plain(&self, text: &str) -> String {
        if self.known.is_empty() {
            return text.to_owned();
        }
        let (mut out, mut at) = (String::with_capacity(text.len()), 0);
        for (kind, meant, place, _) in told(text).unwrap_or_default() {
            out.push_str(&self.without(&text[at..place.start]));
            let consts: Vec<String> = match &meant {
                Is::One(names) => {
                    // the names as texts, for `Sky[sky]`
                    let texts: Vec<String> = names.iter().map(|name| format!("'{}'", shown(name))).collect();
                    let list = format!("const {} = [{}];", called(&kind), texts.join(", "));
                    names.iter().enumerate().map(|(n, name)| format!("const {name} = {n};")).chain([list]).collect()
                }
                Is::Same(_) => Vec::new(),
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

    fn without(&self, text: &str) -> String {
        let any = |text: &str| self.known.keys().any(|name| text.contains(&camel(name, true)) || text.contains(&camel(name, false)));
        if !any(text) {
            return text.to_owned();
        }
        let pieces = pieces(text, 0, 1);
        let (mut out, mut at, mut n) = (String::with_capacity(text.len()), 0, 0);
        while n < pieces.len() {
            let piece = &pieces[n];
            let new = match &piece.token {
                Token::Text(said) if said.contains('{') && any(said) => Some((n, self.in_braces(&text[piece.at.clone()]))),
                // a variable may be called like its kind: `sky: Sky`
                Token::Word(name) if name.starts_with(|c: char| c.is_ascii_uppercase()) && !is(n.checked_sub(1).map(|n| &pieces[n]), ".") => self.known.get(&snake(name)).map(|(_, meant, _)| {
                    let before = |back: usize| n.checked_sub(back).and_then(|n| pieces.get(n));
                    match meant {
                        Is::Same(kind) => (n, kind.clone()),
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
    format!("{}Names", camel(&snake(name), true))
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
            types.plain(text),
            "const Clear = 0; const HeavyRain = 1; const Storm = 2; const SkyNames = ['Clear', 'Heavy rain', 'Storm'];\n\nvar\n  sky: integer := Storm; // Sky\nfor s in 0..3 do a(s.Sky, (2), 3, Random(3), '{SkyNames[sky]} Sky 3');\n"
        );
        assert_eq!(types.names(Path::new("a.uw")).collect::<Vec<_>>(), [("Clear", 0), ("HeavyRain", 1), ("Storm", 2)]);
        types.learn(Path::new("a.uw"), "", &|_| false).unwrap();
        assert_eq!(types.plain("x: Sky;"), "x: Sky;");
    }

    #[test]
    fn several_stand_under_one_word_and_wrong_ones_are_told() {
        let mut types = Types::default();
        let text = "type\n  Sky = (Clear, Rain);\n  Money = integer;\n\nvar a: Money;\n";
        types.learn(Path::new("a.uw"), text, &|_| false).unwrap();
        let plain = types.plain(text);
        assert_eq!(plain, "\nconst Clear = 0; const Rain = 1; const SkyNames = ['Clear', 'Rain'];\n\n\nvar a: integer;\n");
        for (wrong, said) in [("type Sky = (A, );\n", "line 1: a kind of your own"), ("type Troop = (A);\n", "already a kind"), ("type Sky;\n", "is told like this")] {
            let error = Types::default().learn(Path::new("a.uw"), wrong, &|word| word == "troop").unwrap_err().to_string();
            assert!(error.contains(said), "{error}");
        }
    }
}
