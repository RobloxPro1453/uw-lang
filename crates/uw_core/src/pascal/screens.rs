//! A screen of the modder's own, said as what is on it: `screen BankBook; begin label '{Player.gold}'; button 'Take'
//! do …; end;`. It becomes a `presentation` (or, for a `hud`, one that lies over the game), with the overlays, their
//! places, the clicks and the refreshing written out. Each made line keeps the line it comes from.
//!
//! What the made text relies on: overlays are numbered one after another in the order they are made (Native counts on
//! it: `banner_selection`, `multiplayer_show_maps_list`), and a presentation may start itself again from its run
//! trigger (`multiplayer_stats_chart`). The offsets of the kinds were measured in the game (`UI_KALIBRASYON.md`).

use std::collections::BTreeMap;
use std::path::Path;

use super::cards::{blank, is, pieces, word, Made, Piece};
use super::token::{camel, snake, Error, Token};

/// The words a screen begins with.
pub(super) const HEADS: [&str; 2] = ["screen", "hud"];
/// What can be on one, for the editor and for what is said when a word is not one of them.
pub const PARTS: [&str; 11] = ["label", "button", "link", "image", "portrait", "slider", "number", "bar", "checkbox", "choice", "edit"];
/// What can be said behind a part.
pub const SAID: [&str; 10] = ["at", "size", "color", "tip", "left", "width", "height", "when", "from", "to"];
pub const COLORS: [(&str, u32); 14] = [
    ("black", 0x00_0000),
    ("white", 0xFF_FFFF),
    ("gray", 0x80_8080),
    ("silver", 0xC0_C0C0),
    ("red", 0xC0_1010),
    ("green", 0x10_8020),
    ("blue", 0x20_40C0),
    ("yellow", 0xFF_E040),
    ("gold", 0xD0_A020),
    ("orange", 0xE0_7010),
    ("brown", 0x6A_4020),
    ("purple", 0x80_2090),
    ("pink", 0xF0_80B0),
    ("cyan", 0x20_B0C0),
];
/// How often what a screen shows is looked at again, in thousandths of a second.
const FRESH: u32 = 250;
/// The first line of a screen, and the middle of it.
const TOP: i64 = 660;
const MIDDLE: i64 = 500;

#[derive(Debug, Clone, Default)]
struct Part {
    kind: String,
    line: usize,
    /// what stands behind the word: the text, the variable, the picture
    what: String,
    also: Vec<String>,
    at: Option<(Option<String>, Option<String>)>,
    size: Option<(String, String)>,
    color: Option<String>,
    tip: Option<String>,
    from: Option<String>,
    to: Option<String>,
    width: Option<String>,
    height: Option<String>,
    left: bool,
    when: Option<String>,
    does: Option<Text>,
    /// `list town in towns`: the parts of one row
    row: Option<(String, Vec<Part>)>,
}

/// A piece of the modder's text and the line it begins in.
type Text = (String, usize);

#[derive(Default)]
struct Screen {
    name: String,
    line: usize,
    over: bool,
    fields: Vec<(String, String, usize)>,
    parts: Vec<Part>,
    opens: Vec<Text>,
    every: Vec<(String, Text)>,
    stays: bool,
}

struct Out {
    text: String,
    lines: Vec<usize>,
    at: usize,
}

impl Out {
    fn put(&mut self, line: impl AsRef<str>) {
        self.text.push_str(line.as_ref());
        self.text.push('\n');
        self.lines.push(self.at);
    }

    /// What the modder wrote, each line of it from its own line.
    fn says(&mut self, (text, line): &Text) {
        let at = self.at;
        let count = text.lines().count();
        for (n, one) in text.lines().enumerate() {
            self.at = line + n;
            self.put(if n + 1 == count && !one.ends_with(';') { format!("{one};") } else { one.to_owned() });
        }
        self.at = at;
    }
}

struct Reader<'t> {
    text: &'t str,
    pieces: &'t [Piece],
    n: usize,
    end: usize,
}

fn low(piece: Option<&Piece>) -> String {
    piece.and_then(word).map(str::to_ascii_lowercase).unwrap_or_default()
}

/// Where the block that begins at `from` ends: the piece behind its `end`.
fn past(pieces: &[Piece], from: usize) -> Option<usize> {
    let mut depth = 0;
    for (n, piece) in pieces.iter().enumerate().skip(from) {
        match low(Some(piece)).as_str() {
            "begin" | "case" => depth += 1,
            "end" => {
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

impl Reader<'_> {
    fn wrong<T>(&self, message: impl Into<String>) -> Result<T, Error> {
        let line = self.pieces.get(self.n.min(self.end.saturating_sub(1))).map_or(1, |piece| piece.line);
        Err(Error { line, message: message.into() })
    }

    fn word(&self) -> String {
        if self.n < self.end { low(self.pieces.get(self.n)) } else { String::new() }
    }

    fn sign(&mut self, sign: &str) -> bool {
        let there = self.n < self.end && is(self.pieces.get(self.n), sign);
        self.n += usize::from(there);
        there
    }

    fn slice(&self, from: usize, to: usize) -> String {
        if from >= to { String::new() } else { self.text[self.pieces[from].at.start..self.pieces[to - 1].at.end].to_owned() }
    }

    /// Up to a `,` `;` `)` or one of the words that can stand behind a part.
    fn value(&mut self, after: &str) -> Result<String, Error> {
        let (from, mut depth) = (self.n, 0);
        while self.n < self.end {
            let piece = &self.pieces[self.n];
            if let Token::Sign(sign) = &piece.token {
                match *sign {
                    "(" | "[" => depth += 1,
                    ")" | "]" if depth > 0 => depth -= 1,
                    ")" | "]" | "," | ";" if depth == 0 => break,
                    _ => {}
                }
            }
            // `checkbox open 'The gate is open'`: the text is no part of the value
            let behind = self.n > from && matches!(self.pieces[self.n - 1].token, Token::Word(_));
            if depth == 0 && behind && matches!(piece.token, Token::Text(_)) {
                break;
            }
            let told = low(Some(piece));
            let dotted = self.n > from && is(self.pieces.get(self.n - 1), ".");
            if depth == 0 && !dotted && (SAID.contains(&told.as_str()) || matches!(told.as_str(), "do" | "of")) {
                break;
            }
            self.n += 1;
        }
        if from == self.n {
            return self.wrong(format!("something is missing after `{after}`"));
        }
        Ok(self.slice(from, self.n).split_whitespace().collect::<Vec<_>>().join(" "))
    }

    /// `(a, b)` or `a`
    fn pair(&mut self, after: &str) -> Result<(String, Option<String>), Error> {
        let from = self.n;
        if self.sign("(") {
            let first = if is(self.pieces.get(self.n), ",") { String::new() } else { self.value(after)? };
            if self.sign(",") {
                let second = self.value(after)?;
                if self.sign(")") {
                    return Ok((first, Some(second)));
                }
                return self.wrong(format!("`)` is missing after `{after} (…, …`"));
            }
            // it only began with one: `at (a + b) * 2`
            self.n = from;
        }
        Ok((self.value(after)?, None))
    }

    /// One statement, and its `;` if there is one.
    fn does(&mut self) -> Result<Text, Error> {
        let (from, mut depth) = (self.n, 0);
        while self.n < self.end {
            match self.word().as_str() {
                "begin" | "case" | "repeat" => depth += 1,
                "end" | "until" => depth -= 1,
                _ => {}
            }
            if depth == 0 && is(self.pieces.get(self.n), ";") && low(self.pieces.get(self.n + 1)) != "else" {
                break;
            }
            self.n += 1;
        }
        if from == self.n {
            return self.wrong("what it does is missing after `do`");
        }
        // the block it stands in is written for it
        let (from, to) = if low(self.pieces.get(from)) == "begin" { (from + 1, self.n - 1) } else { (from, self.n) };
        let line = self.pieces[from].line;
        let mut text = String::new();
        for n in from..to {
            if n > from {
                text.push_str(&self.text[self.pieces[n - 1].at.end..self.pieces[n].at.start]);
            }
            let alone = low(self.pieces.get(n)) == "close"
                && !(n > from && is(self.pieces.get(n - 1), "."))
                && (n + 1 >= self.n || is(self.pieces.get(n + 1), ";") || matches!(low(self.pieces.get(n + 1)).as_str(), "end" | "else"));
            text.push_str(if alone { "presentation.duration := 0" } else { &self.text[self.pieces[n].at.clone()] });
        }
        self.sign(";");
        Ok((text, line))
    }

    fn part(&mut self, rows: bool) -> Result<Part, Error> {
        let kind = self.word();
        let mut part = Part { line: self.pieces[self.n].line, kind: kind.clone(), ..Part::default() };
        self.n += 1;
        if kind == "list" {
            if rows {
                self.n -= 1;
                return self.wrong("a list cannot stand in the row of another list");
            }
            let from = self.n;
            while self.n < self.end && !matches!(self.word().as_str(), "at" | "size" | "when" | "do" | "height") {
                self.n += 1;
            }
            part.what = self.slice(from, self.n);
            if !part.what.to_ascii_lowercase().contains(" in ") {
                return self.wrong("a list says what is in it like this: `list town in towns do`");
            }
        } else {
            part.what = self.value(&kind)?;
            if kind == "checkbox" {
                part.also.push(self.text_of("checkbox open 'The gate is open'")?);
            }
        }
        while self.n < self.end && !self.sign(";") {
            let said = self.word();
            self.n += 1;
            match said.as_str() {
                "at" => {
                    part.at = Some(match self.pair("at")? {
                        (x, Some(y)) => (Some(x).filter(|x| !x.is_empty()), Some(y)),
                        (x, None) if rows => (Some(x), None),
                        _ => return self.wrong("a place has two numbers, from the left and from the bottom: `at (500, 400)`"),
                    });
                }
                "size" => {
                    let (x, y) = self.pair("size")?;
                    part.size = Some((x.clone(), y.unwrap_or(x)));
                }
                "color" => part.color = Some(self.value("color")?),
                "tip" => part.tip = Some(self.value("tip")?),
                "from" => part.from = Some(self.value("from")?),
                "to" => part.to = Some(self.value("to")?),
                "width" => part.width = Some(self.value("width")?),
                "height" => part.height = Some(self.value("height")?),
                "left" => part.left = true,
                "when" => part.when = Some(self.value("when")?),
                "of" if kind == "choice" => {
                    part.also.push(self.text_of("choice speed of 'Slow', 'Fast'")?);
                    while self.sign(",") {
                        part.also.push(self.text_of("choice speed of 'Slow', 'Fast'")?);
                    }
                }
                "do" if kind == "list" => {
                    let begin = self.n;
                    let Some(past) = Some(begin).filter(|_| self.word() == "begin").and_then(|_| past(self.pieces, begin)) else {
                        return self.wrong("what one row of the list shows stands between `begin` and `end;`");
                    };
                    let end = std::mem::replace(&mut self.end, past - 1);
                    self.n += 1;
                    let mut row = Vec::new();
                    while self.n < self.end {
                        if self.sign(";") {
                            continue;
                        }
                        if !PARTS.contains(&self.word().as_str()) {
                            return self.wrong(format!("a row can hold {}", parts_there()));
                        }
                        row.push(self.part(true)?);
                    }
                    (self.end, self.n) = (end, past);
                    if row.is_empty() {
                        return self.wrong("a row of the list shows nothing yet: `label '{town.name}';`");
                    }
                    part.row = Some((std::mem::take(&mut part.what), row));
                    self.sign(";");
                    break;
                }
                "do" => {
                    part.does = Some(self.does()?);
                    break;
                }
                _ => {
                    self.n -= 1;
                    let there = self.slice(self.n, self.n + 1);
                    return self.wrong(format!("`{there}` is not something a `{kind}` says; it can say {}", said_there()));
                }
            }
        }
        self.whole(part)
    }

    fn text_of(&mut self, like: &str) -> Result<String, Error> {
        match self.pieces.get(self.n).map(|piece| &piece.token) {
            Some(Token::Text(_)) if self.n < self.end => {
                self.n += 1;
                Ok(self.slice(self.n - 1, self.n))
            }
            _ => self.wrong(format!("a text is missing here: `{like}`")),
        }
    }

    fn whole(&self, part: Part) -> Result<Part, Error> {
        let missing = |message: String| Err(Error { line: part.line, message });
        match part.kind.as_str() {
            "button" | "link" if part.does.is_none() => missing(format!("what happens when the {} is clicked is missing: `{} {} do …;`", part.kind, part.kind, part.what)),
            "slider" | "number" | "bar" if part.to.is_none() => missing(format!("how far it goes is missing: `{} {} from 0 to 100;`", part.kind, part.what)),
            "choice" if part.also.is_empty() => missing(format!("what there is to choose is missing: `choice {} of 'Slow', 'Fast';`", part.what)),
            "list" if part.row.is_none() => missing(format!("what a row shows is missing: `list {} do begin … end;`", part.what)),
            "label" | "bar" if part.does.is_some() => missing(format!("a `{}` cannot be clicked; use `link` or `button`", part.kind)),
            "edit" if !part.what.ends_with(".name") => missing(format!("the game keeps a written text only as the name of something: `edit Player.name;`, not `{}`", part.what)),
            _ => Ok(part),
        }
    }

    fn screen(&mut self, name: String, line: usize, over: bool) -> Result<Screen, Error> {
        let mut out = Screen { name, line, over, ..Screen::default() };
        while self.n < self.end {
            if self.sign(";") {
                continue;
            }
            let said = self.word();
            let line = self.pieces[self.n].line;
            if PARTS.contains(&said.as_str()) || said == "list" {
                let part = self.part(false)?;
                if part.kind == "list" && out.parts.iter().any(|part| part.kind == "list") {
                    return Err(Error { line, message: "a screen can hold one `list`: several made the game crash when it was tried".into() });
                }
                out.parts.push(part);
            } else if said == "on" && low(self.pieces.get(self.n + 1)) == "open" && low(self.pieces.get(self.n + 2)) == "do" {
                self.n += 3;
                out.opens.push(self.does()?);
            } else if said == "every" {
                self.n += 1;
                let from = self.n;
                while self.n < self.end && !matches!(self.word().as_str(), "second" | "seconds" | "do") {
                    self.n += 1;
                }
                let many = if from == self.n { "1".to_owned() } else { self.slice(from, self.n) };
                if !self.word().starts_with("second") || low(self.pieces.get(self.n + 1)) != "do" {
                    return self.wrong("on a screen time goes in seconds: `every 2 seconds do`");
                }
                self.n += 2;
                out.every.push((many, self.does()?));
            } else if is(self.pieces.get(self.n + 1), ":=") {
                let field = self.word();
                self.n += 2;
                let value = self.value(":=")?;
                self.sign(";");
                match (field.as_str(), value.to_ascii_lowercase().as_str()) {
                    ("escape", "true") => {}
                    ("escape", "false") => out.stays = true,
                    ("escape", _) => return Err(Error { line, message: "`escape` is `true` (the Escape key closes the screen) or `false`".into() }),
                    ("background", _) => out.fields.push(("backgroundMesh".into(), value, line)),
                    _ => return Err(Error { line, message: format!("a screen has no `{field}`; it has `background` and `escape`, and on it stand {}", parts_there()) }),
                }
            } else {
                let there = self.slice(self.n, self.n + 1);
                return self.wrong(format!("`{there}` cannot stand on a screen; there can be {}, `list`, `on open do` and `every 2 seconds do`", parts_there()));
            }
        }
        if out.parts.is_empty() {
            return Err(Error { line: out.line, message: format!("there is nothing on `{}` yet: `label 'Hello, {{Player.name}}';`", out.name) });
        }
        out.fits()?;
        Ok(out)
    }
}

impl Screen {
    /// Refuses what nobody could see: a part off the screen, and a text exactly on another one. Only places that are
    /// plain numbers are known here; they go as in [`Screen::load`].
    fn fits(&self) -> Result<(), Error> {
        let number = |text: &str| text.trim().parse::<i64>().ok();
        let (mut x, mut y) = (Some(if self.over { 20 } else { MIDDLE }), Some(TOP));
        let mut under: Option<i64> = None;
        let mut taken: Vec<(i64, i64, usize)> = Vec::new();
        for part in &self.parts {
            let own = part.at.is_some();
            if let Some((across, up)) = &part.at {
                x = across.as_deref().map_or(x, number);
                y = up.as_deref().map_or(y, number);
            } else if let Some(under) = under {
                y = y.map(|y| y - under.max(part.tall()));
            }
            under = Some(part.tall());
            let (kind, line) = (&part.kind, part.line);
            if let Some(y) = y.filter(|y| !(0..=750).contains(y)) {
                return Err(Error { line, message: if own { format!("this `{kind}` stands at a height of {y}, off the screen, which goes from 0 (bottom) to 750 (top)") } else { format!("there is no room left for this `{kind}`: it would stand below the screen; begin a second column before it with `at (750, {TOP})`, or put the rows in a `list`") } });
            }
            if let Some(x) = x.filter(|x| !(0..=1000).contains(x)) {
                return Err(Error { line, message: format!("this `{kind}` stands at {x}, off the screen, which goes from 0 (left) to 1000 (right)") });
            }
            if let (Some(x), Some(y), "label" | "button" | "link", None) = (x, y, kind.as_str(), &part.when) {
                if let Some((.., other)) = taken.iter().find(|(a, b, _)| (*a, *b) == (x, y)) {
                    return Err(Error { line, message: format!("this `{kind}` stands exactly on the one in line {other}, at ({x}, {y})") });
                }
                taken.push((x, y, line));
            }
        }
        Ok(())
    }
}

fn parts_there() -> String {
    PARTS.iter().map(|part| format!("`{part}`")).collect::<Vec<_>>().join(", ")
}

fn said_there() -> String {
    SAID.iter().map(|said| format!("`{said}`")).collect::<Vec<_>>().join(", ")
}

/// A number the game counts in thousandths: `0.5` is `500`.
fn milli(value: &str) -> String {
    match value.parse::<f64>() {
        Ok(number) => format!("{}", (number * 1000.0).round() as i64),
        Err(_) => format!("({value}) * 1000"),
    }
}

fn plus(value: &str, more: i64) -> String {
    match (value.parse::<i64>(), more) {
        (_, 0) => value.to_owned(),
        (Ok(number), _) => (number + more).to_string(),
        (_, 1..) => format!("{value} + {more}"),
        _ => format!("{value} - {}", -more),
    }
}

fn color(value: &str) -> String {
    COLORS.iter().find(|(name, _)| name.eq_ignore_ascii_case(value)).map_or_else(|| value.to_owned(), |(_, color)| format!("0x{color:06X}"))
}

impl Part {
    /// How many overlays it takes.
    fn takes(&self) -> usize {
        1 + usize::from(self.kind == "checkbox")
    }

    /// How much of the column it fills.
    fn tall(&self) -> i64 {
        let size = self.size.as_ref().and_then(|(_, size)| size.parse::<f64>().ok()).unwrap_or(1.0);
        match self.kind.as_str() {
            "button" => 50,
            "label" | "link" => (32.0 * size).round() as i64,
            "image" | "portrait" => 150,
            _ => 45,
        }
    }

    fn lives(&self) -> bool {
        self.when.is_some()
            || match self.kind.as_str() {
                "label" | "button" | "link" => self.what.contains('{'),
                "slider" | "number" | "bar" | "choice" | "checkbox" => true,
                _ => false,
            }
    }

    /// Makes it: `uiThing` is its number afterwards, also when it takes two.
    fn make(&self, out: &mut Out, x: &str, y: &str, left: bool) {
        out.at = self.line;
        let style = if left { "" } else { ", textStyle.centerJustify" };
        let (from, to) = (self.from.as_deref().unwrap_or("0"), self.to.as_deref().unwrap_or("0"));
        // the game sets these to the left of the place it is told; what is in the middle needs no more
        let (made, mut shift) = match self.kind.as_str() {
            "label" => (format!("ui.text({}{style})", self.what), 0),
            "link" => (format!("ui.button({}{style})", self.what), 0),
            "button" => (format!("ui.gameButton({})", self.what), if left { 74 } else { 0 }),
            "image" if self.does.is_some() => (format!("ui.imageButton({0}, {0})", self.what), 0),
            "image" => (format!("ui.mesh({})", self.what), 0),
            "portrait" => (format!("ui.meshWithTableauMaterial(-1, TroopNoteMesh, {})", self.what), 0),
            "slider" => (format!("ui.slider({from}, {to})"), if left { 125 } else { 0 }),
            "bar" => (format!("ui.progress({from}, {to})"), if left { 125 } else { 0 }),
            "number" => (format!("ui.numberBox({from}, {})", plus(to, 1)), if left { 0 } else { -25 }),
            "choice" => ("ui.comboButton".to_owned(), if left { 109 } else { 0 }),
            "edit" => ("ui.simpleTextBox".to_owned(), if left { 0 } else { -100 }),
            _ => ("ui.checkBox(CheckboxOff, CheckboxOn)".to_owned(), if left { 0 } else { -100 }),
        };
        if self.kind == "portrait" && !left {
            shift = -50;
        }
        out.put(format!("uiThing := {made};"));
        out.put(format!("Ui(uiThing).position := ({}, {y});", plus(x, shift)));
        let small = (self.kind == "portrait").then(|| ("0.35".to_owned(), "0.35".to_owned()));
        if let Some((wide, high)) = self.size.as_ref().or(small.as_ref()).filter(|_| !matches!(self.kind.as_str(), "button" | "number" | "edit")) {
            out.put(format!("Ui(uiThing).size := ({}, {});", milli(wide), milli(high)));
        }
        if let Some(value) = &self.color {
            out.put(format!("Ui(uiThing).color := {};", color(value)));
        }
        if let Some(tip) = &self.tip {
            out.put(format!("Ui(uiThing).tooltip := {tip};"));
        }
        if self.kind == "choice" {
            self.also.iter().for_each(|one| out.put(format!("Ui(uiThing).addItem({one});")));
        }
        if self.kind == "edit" {
            out.put(format!("Ui(uiThing).text := '{{{}}}';", self.what));
        }
        self.shows(out, false);
        if self.kind == "checkbox" {
            out.put(format!("uiThing := ui.text({});", self.also[0]));
            out.put(format!("Ui(uiThing).position := ({}, {y});", plus(x, shift + 30)));
            if let Some(value) = &self.color {
                out.put(format!("Ui(uiThing).color := {};", color(value)));
            }
            self.seen(out);
        }
    }

    fn seen(&self, out: &mut Out) {
        if let Some(when) = &self.when {
            out.put(format!("if {when} then Ui(uiThing).display := 1 else Ui(uiThing).display := 0;"));
        }
    }

    /// Shows what it has to show now; `uiThing` is its number. `again`: it was there already.
    fn shows(&self, out: &mut Out, again: bool) {
        match self.kind.as_str() {
            "label" | "button" | "link" if again && self.what.contains('{') => out.put(format!("Ui(uiThing).text := {};", self.what)),
            "slider" | "number" | "bar" | "choice" => {
                let fixed = |end: &Option<String>| end.as_deref().is_none_or(|end| end.parse::<i64>().is_ok());
                if again && !(fixed(&self.from) && fixed(&self.to)) && self.kind != "choice" {
                    let to = self.to.as_deref().unwrap_or("0");
                    let to = if self.kind == "number" { plus(to, 1) } else { to.to_owned() };
                    out.put(format!("Ui(uiThing).boundaries({}, {to});", self.from.as_deref().unwrap_or("0")));
                }
                out.put(format!("Ui(uiThing).val := {};", self.what));
            }
            "checkbox" => out.put(format!("if {} then Ui(uiThing).val := 1 else Ui(uiThing).val := 0;", self.what)),
            _ => {}
        }
        self.seen(out);
    }

    /// Whether a click or a change on it means something.
    fn hears(&self) -> bool {
        self.does.is_some() || matches!(self.kind.as_str(), "slider" | "number" | "choice" | "checkbox" | "edit")
    }

    fn heard(&self, out: &mut Out) {
        out.at = self.line;
        match self.kind.as_str() {
            "slider" | "number" | "choice" => out.put(format!("{} := uiValue;", self.what)),
            "checkbox" => out.put(format!("if uiValue = 1 then {0} := true else {0} := false;", self.what)),
            "edit" => {
                out.put("uiWords := text.storeString(s0);");
                out.put(format!("{} := uiWords;", self.what));
            }
            _ => {}
        }
        if let Some(does) = &self.does {
            out.says(does);
        }
    }
}

impl Screen {
    fn write(&self) -> (String, Vec<usize>) {
        let mut out = Out { text: String::new(), lines: Vec::new(), at: self.line };
        let own = format!("global.{}", camel(&snake(&self.name), false));
        let plain: Vec<&Part> = self.parts.iter().filter(|part| part.kind != "list").collect();
        let list = self.parts.iter().find(|part| part.kind == "list");
        out.put(format!("presentation {};", self.name));
        out.put("begin");
        if self.over {
            out.put("flags := [readOnly, manualEndOnly];");
        } else if !self.fields.iter().any(|(field, ..)| field == "backgroundMesh") {
            out.put("backgroundMesh := LoadWindow;");
        }
        for (field, value, line) in &self.fields {
            out.at = *line;
            out.put(format!("{field} := {value};"));
        }
        self.load(&mut out, &own, list);
        out.at = self.line;
        self.run(&mut out, &own, &plain, list);
        out.at = self.line;
        self.event(&mut out, &own, &plain, list);
        out.at = self.line;
        out.put("end;");
        (out.text, out.lines)
    }

    fn load(&self, out: &mut Out, own: &str, list: Option<&Part>) {
        out.put("on presentationLoad do");
        out.put("begin");
        out.put("presentation.duration := 999999;");
        if !self.opens.is_empty() {
            // it starts itself again when a list grows; that is not opening
            out.put(format!("if {own}Again <> 1 then"));
            out.put("begin");
            self.opens.iter().for_each(|does| out.says(does));
            out.put("end;");
        }
        if list.is_some() || !self.opens.is_empty() {
            out.put(format!("{own}Again := 0;"));
        }
        out.put(format!("{own}Next := 0;"));
        (0..self.every.len()).for_each(|n| out.put(format!("{own}Every{n} := 0;")));
        out.put("game.fixedPointMultiplier := 1000;");
        // what has no place of its own stands under the one before it
        let (mut x, mut y, mut left) = (if self.over { "20".to_owned() } else { MIDDLE.to_string() }, TOP.to_string(), self.over);
        let mut under: Option<i64> = None;
        let mut first = true;
        for part in &self.parts {
            if let Some((across, up)) = &part.at {
                if let Some(across) = across {
                    x.clone_from(across);
                    left = self.over;
                }
                if let Some(up) = up {
                    y.clone_from(up);
                }
            } else if let Some(under) = under {
                y = plus(&y, -(under.max(part.tall())));
            }
            left |= part.left;
            under = Some(part.tall());
            if part.kind == "list" {
                continue;
            }
            part.make(out, &x, &y, left);
            if std::mem::take(&mut first) {
                out.put(if part.takes() == 1 { format!("{own}First := uiThing;") } else { format!("{own}First := uiThing - 1;") });
            }
        }
        if let Some(part) = list {
            self.load_list(out, own, part);
        }
        out.at = self.line;
        out.put("end;");
    }

    fn load_list(&self, out: &mut Out, own: &str, part: &Part) {
        out.at = part.line;
        let Some((each, row)) = &part.row else { return };
        let (wide, high) = part.size.clone().unwrap_or_else(|| ("700".into(), "350".into()));
        let tall = part.height.clone().unwrap_or_else(|| row.iter().map(Part::tall).max().unwrap_or(32).max(32).to_string());
        let (x, y) = part.at.clone().unwrap_or_default();
        out.put("uiThing := ui.text('', textStyle.scrollableStyle_2);");
        out.put(format!("Ui(uiThing).position := ({}, {});", x.unwrap_or_else(|| "150".into()), y.unwrap_or_else(|| "120".into())));
        out.put(format!("Ui(uiThing).areaSize := ({wide}, {high});"));
        out.put(format!("{own}List := uiThing;"));
        out.put("game.containerOverlay := uiThing;");
        out.put("uiRows := 0;");
        self.each(out, each, part, |out| out.put("uiRows += 1;"));
        out.put(format!("{own}Rows := uiRows;"));
        out.put(format!("uiHigh := Max(uiRows * {tall}, {high}) - {tall};"));
        self.each(out, each, part, |out| {
            for (n, one) in row.iter().enumerate() {
                let (x, y) = one.at.clone().unwrap_or_default();
                let share = wide.parse::<i64>().unwrap_or(700) * n as i64 / row.len() as i64;
                one.make(out, &x.unwrap_or_else(|| share.to_string()), &y.map_or_else(|| "uiHigh".into(), |y| format!("uiHigh + {y}")), true);
            }
            out.at = part.line;
            out.put(format!("uiHigh -= {tall};"));
        });
        out.put("game.containerOverlay := -1;");
    }

    /// Goes over what the list shows.
    fn each(&self, out: &mut Out, each: &str, part: &Part, inside: impl FnOnce(&mut Out)) {
        out.at = part.line;
        out.put(format!("for {} do", each.split_whitespace().collect::<Vec<_>>().join(" ")));
        out.put("begin");
        if let Some(when) = &part.when {
            out.put(format!("if {when} then"));
            out.put("begin");
        }
        inside(out);
        out.at = part.line;
        if part.when.is_some() {
            out.put("end;");
        }
        out.put("end;");
    }

    fn run(&self, out: &mut Out, own: &str, plain: &[&Part], list: Option<&Part>) {
        let lives = plain.iter().any(|part| part.lives()) || list.is_some();
        out.put("on PresentationRun(uiNow) do");
        out.put("begin");
        out.put("game.fixedPointMultiplier := 1000;");
        if !self.over && !self.stays {
            // the key that opened it may still be down
            out.put("if key.escape.clicked and uiNow > 200 then presentation.duration := 0;");
        }
        for (n, (many, does)) in self.every.iter().enumerate() {
            out.at = does.1;
            out.put(format!("if uiNow >= {own}Every{n} then"));
            out.put("begin");
            out.put(format!("if {own}Every{n} > 0 then"));
            out.put("begin");
            out.says(does);
            out.put(format!("{own}Next := 0;"));
            out.put("end;");
            out.put(format!("{own}Every{n} := uiNow + ({many}) * 1000;"));
            out.put("end;");
        }
        out.at = self.line;
        if lives {
            out.put(format!("if uiNow >= {own}Next then"));
            out.put("begin");
            out.put(format!("{own}Next := uiNow + {FRESH};"));
            let mut place = 0;
            for part in plain {
                if part.lives() {
                    out.at = part.line;
                    out.put(format!("uiThing := {own}First + {place};"));
                    part.shows(out, true);
                    if part.kind == "checkbox" && part.when.is_some() {
                        out.put("uiThing += 1;");
                        part.seen(out);
                    }
                }
                place += part.takes();
            }
            if let Some((part, (each, row))) = list.and_then(|part| Some((part, part.row.as_ref()?))) {
                out.at = part.line;
                out.put("uiRow := 0;");
                self.each(out, each, part, |out| {
                    out.put(format!("if uiRow < {own}Rows then"));
                    out.put("begin");
                    let takes: usize = row.iter().map(Part::takes).sum();
                    let mut place = 1;
                    for one in row {
                        if one.lives() {
                            out.at = one.line;
                            out.put(format!("uiThing := {own}List + uiRow * {takes} + {place};"));
                            one.shows(out, true);
                        }
                        place += one.takes();
                    }
                    out.at = part.line;
                    out.put("end;");
                    out.put("uiRow += 1;");
                });
                out.put(format!("if uiRow <> {own}Rows then"));
                out.put("begin");
                out.put(format!("{own}Again := 1;"));
                out.put("presentation.duration := 0;");
                out.put(format!("{}.start();", self.name));
                out.put("end;");
            }
            out.at = self.line;
            out.put("end;");
        }
        out.put("end;");
    }

    fn event(&self, out: &mut Out, own: &str, plain: &[&Part], list: Option<&Part>) {
        let row = list.and_then(|part| Some((part, part.row.as_ref()?))).filter(|(_, (_, row))| row.iter().any(Part::hears));
        if !plain.iter().any(|part| part.hears()) && row.is_none() {
            return;
        }
        out.put("on PresentationEventStateChange(uiObject, uiValue) do");
        out.put("begin");
        // what was done is shown at once
        out.put(format!("{own}Next := 0;"));
        let mut place = 0;
        for part in plain {
            if part.hears() {
                out.at = part.line;
                out.put(format!("if uiObject = {own}First + {place} then"));
                out.put("begin");
                part.heard(out);
                out.put("end;");
            }
            place += part.takes();
        }
        if let Some((part, (each, row))) = row {
            out.at = part.line;
            out.put(format!("if uiObject > {own}List then"));
            out.put("begin");
            out.put(format!("uiPlace := {own}List + 1;"));
            let takes: usize = row.iter().map(Part::takes).sum();
            self.each(out, each, part, |out| {
                let mut place = 0;
                for one in row {
                    if one.hears() {
                        out.at = one.line;
                        out.put(format!("if uiObject = uiPlace + {place} then"));
                        out.put("begin");
                        one.heard(out);
                        out.put("end;");
                    }
                    place += one.takes();
                }
                out.at = part.line;
                out.put(format!("uiPlace += {takes};"));
            });
            out.put("end;");
        }
        out.at = self.line;
        out.put("end;");
    }
}

/// The text without its screens, and what each stands for.
pub(super) fn lay(file: &Path, text: &str) -> Result<(String, Vec<Made>), Error> {
    let mut out = text.to_owned();
    let mut made = Vec::new();
    let mut at = 0;
    for (n, line) in text.split_inclusive('\n').enumerate() {
        let start = at;
        at += line.len();
        let end = line.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(line.len());
        let Some(head) = HEADS.iter().find(|head| line[..end].eq_ignore_ascii_case(head) && line[end..].starts_with(' ')) else { continue };
        let wrong = |line: usize, message: String| Err(Error { line, message });
        let pieces = pieces(text, start, n + 1);
        let Some(name) = pieces.get(1).and_then(word) else { return wrong(n + 1, format!("a `{head}` needs a name: `{head} BankBook;`")) };
        if !name.starts_with(|c: char| c.is_ascii_uppercase()) {
            return wrong(n + 1, format!("the name of a `{head}` begins with a large letter: `{head} {};`", camel(&snake(name), true)));
        }
        let begin = 2 + usize::from(is(pieces.get(2), ";"));
        let Some(past) = Some(begin).filter(|_| low(pieces.get(begin)) == "begin").and_then(|_| past(&pieces, begin)) else {
            return wrong(n + 1, format!("what is on `{name}` stands between `begin` and `end;` below this"));
        };
        let mut reader = Reader { text, pieces: &pieces, n: begin + 1, end: past - 1 };
        let screen = reader.screen(name.to_owned(), n + 1, *head == "hud")?;
        let (written, lines) = screen.write();
        blank(&mut out, start..pieces[past - 1].at.end + usize::from(is(pieces.get(past), ";")));
        made.push(Made {
            card: format!("{head} {name}"),
            used: n + 1,
            text: written,
            from: file.to_path_buf(),
            from_line: 1,
            lines: Some(lines),
            kind: String::new(),
            name: name.to_owned(),
            says: BTreeMap::new(),
        });
    }
    Ok((out, made))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(text: &str) -> Made {
        lay(Path::new("a.uw"), text).unwrap().1.remove(0)
    }

    fn error(text: &str) -> String {
        lay(Path::new("a.uw"), text).unwrap_err().to_string()
    }

    #[test]
    fn a_click_is_found_by_its_place() {
        let made = one("// my book\nscreen Book;\nbegin\n  label 'Gold: {Player.gold}';\n  checkbox open 'Open';\n  button 'Take' when Player.gold > 5 do\n  begin\n    dec(Player.gold);\n    close;\n  end;\nend;\n");
        assert!(made.text.contains("if uiObject = global.bookFirst + 1 then") && made.text.contains("if uiObject = global.bookFirst + 3 then"), "{}", made.text);
        assert!(made.text.contains("dec(Player.gold);\n    presentation.duration := 0;\nend;"), "{}", made.text);
        // each line is the modder's own
        let lines = made.lines.unwrap();
        assert_eq!(lines.len(), made.text.lines().count());
        let said = made.text.lines().position(|line| line.contains("dec(Player.gold)")).unwrap();
        assert_eq!(lines[said], 8);
    }

    #[test]
    fn what_has_no_place_stands_under_the_one_before() {
        let made = one("screen Book;\nbegin\n  label 'A' size 2;\n  label 'B';\n  label 'C' at (100, 300) left;\n  label 'D';\nend;\n");
        let places: Vec<&str> = made.text.lines().filter(|line| line.contains(".position")).collect();
        assert_eq!(places, ["Ui(uiThing).position := (500, 660);", "Ui(uiThing).position := (500, 596);", "Ui(uiThing).position := (100, 300);", "Ui(uiThing).position := (100, 268);"]);
        assert!(made.text.contains("Ui(uiThing).size := (2000, 2000);"));
    }

    #[test]
    fn a_list_goes_over_the_same_things_each_time() {
        let made = one("screen Book;\nbegin\n  list town in towns when town.gold > 0 at (100, 100) size (600, 400) do\n  begin\n    label '{town.name}';\n    link 'Take' at 300 do\n      Take(town);\n  end;\nend;\n");
        assert_eq!(made.text.matches("for town in towns do").count(), 4, "{}", made.text);
        assert_eq!(made.text.matches("if town.gold > 0 then").count(), 4);
        assert!(made.text.contains("if uiObject = uiPlace + 1 then") && made.text.contains("uiPlace += 2;"));
    }

    #[test]
    fn a_text_behind_a_value_is_no_part_of_it_and_a_block_is_written_once() {
        let made = one("screen Book;\nbegin\n  checkbox Player.open 'Open' when Player.gold > 5;\n  button 'Go' do\n  begin\n    close;\n  end;\nend;\n");
        assert!(made.text.contains("if Player.open then Ui(uiThing).val := 1") && made.text.contains("ui.text('Open')"), "{}", made.text);
        assert!(!made.text.contains("begin\nbegin"), "{}", made.text);
    }

    #[test]
    fn a_hud_lies_over_the_game() {
        let made = one("hud Clock;\nbegin\n  label '{hours}' color yellow;\n  every 2 seconds do\n    Look;\nend;\n");
        assert!(made.text.contains("flags := [readOnly, manualEndOnly];") && !made.text.contains("escape") && !made.text.contains("backgroundMesh"), "{}", made.text);
        assert!(made.text.contains("0xFFE040") && made.text.contains("global.clockEvery0 := uiNow + (2) * 1000;"));
    }

    #[test]
    fn what_is_wrong_is_said() {
        assert_eq!(error("screen Book;\nbegin\n  button 'Take';\nend;\n"), "line 3: what happens when the button is clicked is missing: `button 'Take' do …;`");
        assert_eq!(error("screen Book;\nbegin\n  slider much;\nend;\n"), "line 3: how far it goes is missing: `slider much from 0 to 100;`");
        assert!(error("screen Book;\nbegin\n  labl 'Take';\nend;\n").starts_with("line 3: `labl` cannot stand on a screen"));
        assert!(error("screen Book;\nbegin\nend;\n").starts_with("line 1: there is nothing on `Book` yet"));
        assert!(error("screen Book;\nbegin\n  label 'A' at 5;\nend;\n").contains("a place has two numbers"));
        assert!(error("screen Book;\nbegin\n  label 'A' at (100, 900);\nend;\n").contains("off the screen, which goes from 0 (bottom)"));
        assert!(error("screen Book;\nbegin\n  label 'A' at (1200, 100);\nend;\n").contains("stands at 1200"));
        assert!(error(&format!("screen Book;\nbegin\n{}end;\n", "  label 'A';\n".repeat(30))).contains("there is no room left"));
        assert!(error("screen Book;\nbegin\n  label 'A' at (100, 300);\n  label 'B' at (100, 300);\nend;\n").starts_with("line 4: this `label` stands exactly on the one in line 3"));
        assert!(error("screen Book;\nbegin\n  edit much;\nend;\n").contains("`edit Player.name;`"));
    }
}
