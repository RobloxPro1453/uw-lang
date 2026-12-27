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
use super::later::goes_over;
use super::token::{camel, snake, Error, Token};

/// The words a screen begins with.
pub(super) const HEADS: [&str; 2] = ["screen", "hud"];
/// A word, what it is, and how an editor writes it.
type Said = (&'static str, &'static str, &'static str);
/// What can be on one. The compiler knows the words of a screen from these lists, and so does the editor.
pub const PARTS: [Said; 12] = [
    ("label", "words on it; with `width` they go on in the next line", "label '$1';"),
    ("heading", "larger words over what follows", "heading '$1';"),
    ("button", "something to click", "button '$1' do\n  $0"),
    ("link", "words to click", "link '$1' do\n  $0"),
    ("image", "a picture", "image $1 at (${2:500}, ${3:400});"),
    ("portrait", "somebody's face", "portrait ${1:Player};"),
    ("slider", "a number to pull", "slider $1 from 0 to ${2:100};"),
    ("number", "a number to write", "number $1 from 0 to ${2:100};"),
    ("bar", "how full something is", "bar $1 from 0 to ${2:100};"),
    ("checkbox", "yes or no", "checkbox $1 '$2';"),
    ("choice", "one of several texts, or of the towns, the lords, a list", "choice $1 of '$2', '$3';"),
    ("edit", "words to write: into a `text` of the mod or somebody's name", "edit ${1:Player.name};"),
];
/// What holds several parts.
pub const BLOCKS: [Said; 4] = [
    ("row", "single parts side by side", "row\nbegin\n  $0\nend;"),
    ("column", "columns one after another stand side by side", "column\nbegin\n  $0\nend;"),
    ("page", "a page with a tab to open it", "page '$1'\nbegin\n  $0\nend;"),
    ("panel", "a frame behind what is in it", "panel\nbegin\n  $0\nend;"),
];
/// What else stands on a screen, but not in a row of a list.
pub const MORE: [Said; 7] = [
    ("list", "a row for each", "list ${1:place} in ${2:towns} do\nbegin\n  label '{${1:place}.name\\}';\nend;"),
    ("for", "parts for each, where you say", "for ${1:n} := ${2:0} to ${3:7} do\n  $0"),
    ("if", "parts that are there only while this is so", "if $1 then\n  $0"),
    ("on open", "when it opens", "on open do\n  $0"),
    ("every", "again and again", "every ${1:2} seconds do\n  $0"),
    ("background", "the picture behind it", "background := $0;"),
    ("escape", "does the Escape key close it", "escape := ${1:false};"),
];
/// What can be said behind a part.
pub const SAYS: [Said; 10] = [
    ("at", "where it stands, from the left and from the bottom", "at ($1, $2)"),
    ("size", "how large: 1 is as usual; of a list its width and height", "size $1"),
    ("color", "a colour by its name", "color $1"),
    ("tip", "what is said when the mouse is over it", "tip '$1'"),
    ("left", "begins at the left edge instead of the middle", "left"),
    ("width", "how wide words, a column or a panel may be", "width ${1:400}"),
    ("height", "how high words that scroll or one row of a list are", "height ${1:120}"),
    ("when", "it is there only while this is so", "when $1"),
    ("from", "the least it can be", "from ${1:0}"),
    ("to", "the most it can be", "to ${1:100}"),
];
/// What only a list says, and the heading over a part of its rows.
pub const LISTS: [Said; 3] = [
    ("by", "sorts the list, the highest first", "by $1"),
    ("empty", "what stands there when it has no rows", "empty '$1'"),
    ("under", "the heading over this part of the rows", "under '$1'"),
];

fn has(words: &[Said], said: &str) -> bool {
    words.iter().any(|(word, ..)| *word == said)
}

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
/// Where columns, rows and tabs begin on the left, how wide they are together, and what is free between two columns.
const EDGE: i64 = 40;
const WIDE: i64 = 920;
const GAP: i64 = 20;
/// About how wide a letter is and how high a line of words that go on in the next one.
/// Only for the height when none is said.
const LETTER: i64 = 9;
const LINE: i64 = 26;
/// The free edge inside a panel, and how thick its frame is.
const INSET: i64 = 15;
const FRAME: i64 = 2;
/// Every unit of the white plane's size is this wide and high on the screen, in thousandths (Native draws the bars of
/// `multiplayer_stats_chart` with it).
const PLANE: i64 = 50;
/// How high a list in a column is when nothing is said, and the line of its headings.
const LIST: i64 = 300;
const HEADINGS: i64 = 34;
/// How many things a list can put in order; what comes behind them stays in the order of the game.
pub(super) const SORTED: usize = 500;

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
    /// `for n := 0 to 7 do image … at (100 + n * 90, 300)`: a list with no frame around it, each part where it says
    free: bool,
    /// `choice home of towns`: what there is to choose
    over: Option<String>,
    /// of a list: the value it is sorted by, and what stands there when it has no rows
    by: Option<String>,
    empty: Option<String>,
    /// in a row of a list: the heading over it
    under: Option<String>,
    /// where it stands once everything has its place, and the page it is on
    place: (String, String),
    page: Option<usize>,
    /// a tab, and the page it opens
    tab: Option<usize>,
}

/// What stands on a screen, as it is written.
enum Item {
    Part(Part),
    /// parts side by side
    Row(Vec<Part>),
    /// columns that follow one another stand side by side
    Columns(Vec<Column>),
    /// a frame behind parts
    Panel(Column, Option<String>, Option<String>),
    /// `if … then … else …`: what is seen of them stands in the same place
    Either(Vec<Item>, Vec<Item>),
    /// pages that follow one another have tabs
    Pages(Vec<(usize, String, Vec<Item>)>),
}

struct Column {
    line: usize,
    wide: Option<i64>,
    left: bool,
    items: Vec<Item>,
}

/// Where the next part goes.
#[derive(Clone)]
struct Area {
    from: i64,
    wide: i64,
    x: String,
    y: String,
    left: bool,
    under: Option<i64>,
    /// in a column or a page a list without a place takes its turn like the rest
    flows: bool,
    page: Option<usize>,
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
    pages: usize,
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
    /// a `list` is being read: `by` and `empty` mean something
    list: bool,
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
            let text_next = matches!(self.pieces.get(self.n + 1).map(|piece| &piece.token), Some(Token::Text(_)));
            if depth == 0 && !dotted && self.n > from && (self.list && told == "by" || matches!(told.as_str(), "empty" | "under") && text_next) {
                break;
            }
            if depth == 0 && !dotted && (has(&SAYS, &told) || matches!(told.as_str(), "do" | "of" | "else") || self.n > from && matches!(told.as_str(), "min" | "max") && !is(self.pieces.get(self.n + 1), "(")) {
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
        let (from, mut depth, mut open) = (self.n, 0, 0);
        while self.n < self.end {
            match self.word().as_str() {
                "begin" | "case" | "repeat" => depth += 1,
                "end" | "until" => depth -= 1,
                "if" if depth == 0 => open += 1,
                // of the `if` this part stands in
                "else" if depth == 0 && open == 0 => break,
                "else" if depth == 0 => open -= 1,
                _ => {}
            }
            if depth == 0 && is(self.pieces.get(self.n), ";") && (open == 0 || low(self.pieces.get(self.n + 1)) != "else") {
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
            while self.n < self.end && !matches!(self.word().as_str(), "at" | "size" | "when" | "do" | "height" | "by" | "empty") {
                self.n += 1;
            }
            part.what = self.slice(from, self.n);
            self.list = true;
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
                    let (x, y) = self.pair("at")?;
                    let x = if x.is_empty() { x } else { whole(x) };
                    part.at = Some(match (x, y.map(whole)) {
                        (x, Some(y)) => (Some(x).filter(|x| !x.is_empty()), Some(y)),
                        (x, None) if rows => (Some(x), None),
                        _ => return self.wrong("a place has two numbers, from the left and from the bottom: `at (500, 400)`"),
                    });
                }
                "size" => {
                    let (x, y) = self.pair("size")?;
                    // of a list it is how wide and how high
                    let (x, y) = if kind == "list" { (whole(x), y.map(whole)) } else { (x, y) };
                    part.size = Some((x.clone(), y.unwrap_or(x)));
                }
                "color" => part.color = Some(self.value("color")?),
                "tip" => part.tip = Some(self.value("tip")?),
                "from" | "min" => part.from = Some(self.value("from")?),
                "to" | "max" => part.to = Some(self.value("to")?),
                "width" => part.width = Some(whole(self.value("width")?)),
                "height" => part.height = Some(whole(self.value("height")?)),
                "left" => part.left = true,
                "by" if kind == "list" => {
                    let by = self.value("by")?;
                    if by.to_ascii_lowercase().ends_with(".name") {
                        return self.wrong(format!("a list is sorted by a number, not by a text: `{by}`"));
                    }
                    part.by = Some(by);
                }
                "empty" if kind == "list" => part.empty = Some(self.text_of("list town in towns empty 'No towns yet.' do")?),
                "under" if rows => part.under = Some(self.text_of("label '{town.name}' under 'Town'")?),
                "when" => part.when = Some(self.value("when")?),
                "of" if kind == "choice" && !matches!(self.pieces.get(self.n).map(|piece| &piece.token), Some(Token::Text(_))) => {
                    let numbers = goes_over(self.pieces, self.n).is_some_and(|kind| kind == "integer");
                    part.over = Some(self.value("of")?);
                    let one = format!("uiOne{}", part.line);
                    part.also.push(if numbers { format!("'{{{one}}}'") } else { format!("'{{{one}.name}}'") });
                }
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
                    self.list = false;
                    let mut row = Vec::new();
                    while self.n < self.end {
                        if self.sign(";") {
                            continue;
                        }
                        if !has(&PARTS, &self.word()) {
                            return self.wrong(format!("a row can hold {}", parts_there()));
                        }
                        let one = self.part(true)?;
                        if one.wraps() {
                            return Err(Error { line: one.line, message: "in a row of a list words stand on one line, without `width`".into() });
                        }
                        row.push(one);
                    }
                    (self.end, self.n) = (end, past);
                    if row.is_empty() {
                        return self.wrong("a row of the list shows nothing yet: `label '{town.name}';`");
                    }
                    part.row = Some((std::mem::take(&mut part.what), row));
                    self.sign(";");
                    break;
                }
                "else" => {
                    self.n -= 1;
                    break;
                }
                "do" => {
                    part.does = Some(self.does()?);
                    break;
                }
                _ => {
                    self.n -= 1;
                    let there = self.slice(self.n, self.n + 1);
                    let more = if kind == "list" { ", `by`, `empty`" } else if rows { ", `under`" } else { "" };
                    return self.wrong(format!("`{there}` is not something a `{kind}` says; it can say {}{more}", said_there()));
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

    fn whole(&self, mut part: Part) -> Result<Part, Error> {
        if part.kind == "heading" {
            part.kind = "label".into();
            part.size.get_or_insert_with(|| ("1.5".into(), "1.5".into()));
        }
        let missing = |message: String| Err(Error { line: part.line, message });
        let plain = |said: &Option<String>| said.as_ref().is_none_or(|said| said.parse::<i64>().is_ok_and(|said| said > 0));
        if part.kind == "label" && (part.width.is_some() || part.height.is_some()) {
            if part.width.is_none() {
                return missing("say how wide these words may be too: `label '…' width 400 height 120;`".into());
            }
            if !plain(&part.width) || !plain(&part.height) {
                return missing("how wide and how high words may be are plain numbers: `label '…' width 400 height 120;`".into());
            }
        } else if part.width.is_some() || part.height.is_some() && part.kind != "list" {
            return missing(format!("a `{}` has no `width` or `height`; it can have a `size`", part.kind));
        }
        let missing = |message: String| Err(Error { line: part.line, message });
        match part.kind.as_str() {
            "button" | "link" if part.does.is_none() => missing(format!("what happens when the {} is clicked is missing: `{} {} do …;`", part.kind, part.kind, part.what)),
            "slider" | "number" | "bar" if part.to.is_none() => missing(format!("how far it goes is missing: `{} {} from 0 to 100;`", part.kind, part.what)),
            "choice" if part.also.is_empty() => missing(format!("what there is to choose is missing: `choice {} of 'Slow', 'Fast';`", part.what)),
            "list" if part.row.is_none() => missing(format!("what a row shows is missing: `list {} do begin … end;`", part.what)),
            "label" | "bar" if part.does.is_some() => missing(format!("a `{}` cannot be clicked; use `link` or `button`", part.kind)),
            "choice" if part.over.is_none() && part.also.iter().any(|one| one.contains('{')) => missing("the game cannot change what there is to choose while the screen is open, so these texts hold no `{ }`; a `link` for each can, and `choice home of towns;` chooses one of the towns".into()),
            "edit" if part.what.contains(['.', '(', '[']) && !part.what.ends_with(".name") => missing(format!("a written text is kept in a `text` of the mod or as the name of something: `edit motto;` or `edit Player.name;`, not `{}`", part.what)),
            _ => Ok(part),
        }
    }

    /// Whether something that is seen begins here.
    fn stands(&self, said: &str) -> bool {
        has(&PARTS, said) || matches!(said, "list" | "for" | "if") || has(&BLOCKS, said) && !is(self.pieces.get(self.n + 1), ":=")
    }

    /// Up to the word that ends it, which has to come: `if … then`, `for … do`.
    fn until(&mut self, word: &str, like: &str) -> Result<String, Error> {
        let from = self.n;
        while self.n < self.end && self.word() != word && !is(self.pieces.get(self.n), ";") {
            self.n += 1;
        }
        if self.word() != word || from == self.n {
            return self.wrong(format!("`{word}` is missing here: `{like}`"));
        }
        self.n += 1;
        Ok(self.slice(from, self.n - 1).split_whitespace().collect::<Vec<_>>().join(" "))
    }

    /// `for n := 0 to 7 do …`: the parts of one turn become a row; a loop inside has rows of its own.
    fn goes(&mut self, around: &str, when: Option<&str>, items: &mut Vec<Item>) -> Result<(), Error> {
        let line = self.pieces[self.n].line;
        self.n += 1;
        let head = self.until("do", "for n := 0 to 7 do image WhitePlane at (100 + n * 90, 300);")?;
        let head = if around.is_empty() { head } else { format!("{around} do for {head}") };
        let mut row = Vec::new();
        self.turn(&head, when, line, &mut row, items)?;
        items.extend(loose(&head, line, row));
        Ok(())
    }

    /// What stands behind the `do` of such a loop, or behind a `then` in it.
    fn turn(&mut self, head: &str, when: Option<&str>, line: usize, row: &mut Vec<Part>, items: &mut Vec<Item>) -> Result<(), Error> {
        match self.word().as_str() {
            "begin" => {
                let Some(past) = past(self.pieces, self.n) else { return self.wrong("the `end;` of this is missing") };
                let end = std::mem::replace(&mut self.end, past - 1);
                self.n += 1;
                while self.n < self.end {
                    if !self.sign(";") {
                        self.turn(head, when, line, row, items)?;
                    }
                }
                (self.end, self.n) = (end, past);
                self.sign(";");
            }
            "for" => {
                // what was said before it lies under it
                items.extend(loose(head, line, std::mem::take(row)));
                self.goes(head, when, items)?;
            }
            "if" => {
                self.n += 1;
                let said = self.until("then", "if n > 3 then label '{n}' at (100 + n * 90, 300);")?;
                self.turn(head, Some(&and(when, &said)), line, row, items)?;
                if self.word() == "else" {
                    self.n += 1;
                    self.turn(head, Some(&and(when, &format!("not ({said})"))), line, row, items)?;
                }
            }
            said if has(&PARTS, said) => {
                let mut part = self.part(false)?;
                if !matches!(part.at, Some((Some(_), Some(_)))) {
                    return Err(Error { line: part.line, message: format!("say where each `{}` stands: `at (100 + n * 90, 300)`; a `list … do` puts them one under another by itself", part.kind) });
                }
                part.when = part.when.map(|own| and(when, &own)).or(when.map(str::to_owned));
                row.push(part);
            }
            _ => {
                let there = self.slice(self.n, (self.n + 1).min(self.end));
                return self.wrong(format!("`{there}` cannot stand in a loop on a screen; there can be `for`, `if`, {}", parts_there()));
            }
        }
        Ok(())
    }

    /// What stands behind `then` or `else`.
    fn branch(&mut self, when: &str) -> Result<Vec<Item>, Error> {
        let mut items = Vec::new();
        if self.word() == "begin" {
            items = self.block("if", true)?;
        } else if self.stands(&self.word()) {
            self.item(&mut items, false)?;
        } else {
            let there = self.slice(self.n, (self.n + 1).min(self.end));
            return self.wrong(format!("`{there}` cannot stand in an `if` on a screen; there can be {}, `list`; what is done stands in `on open do` or behind the `do` of a button", parts_there()));
        }
        items.iter_mut().try_for_each(|item| only(item, when))?;
        Ok(items)
    }

    /// A part, or a block of them, put behind the ones there are.
    fn item(&mut self, items: &mut Vec<Item>, top: bool) -> Result<(), Error> {
        let said = self.word();
        let line = self.pieces[self.n].line;
        match said.as_str() {
            "for" => self.goes("", None, items)?,
            "if" => {
                self.n += 1;
                let when = self.until("then", "if Player.isFemale then label 'A lady.' else label 'A gentleman.';")?;
                let first = self.branch(&when)?;
                let mut second = Vec::new();
                if self.word() == "else" {
                    self.n += 1;
                    second = self.branch(&format!("not ({when})"))?;
                }
                items.push(Item::Either(first, second));
            }
            "row" => {
                self.n += 1;
                let mut parts = Vec::new();
                for item in self.block("row", false)? {
                    match item {
                        Item::Part(part) if part.kind != "list" && part.at.is_none() => parts.push(part),
                        _ => return Err(Error { line, message: "in a `row` stand single parts side by side, without `at`; for lists and more use `column`".into() }),
                    }
                }
                items.push(Item::Row(parts));
            }
            "column" | "panel" => {
                self.n += 1;
                let mut column = Column { line, wide: None, left: false, items: Vec::new() };
                let mut color = None;
                while self.word() != "begin" {
                    match self.word().as_str() {
                        "left" => {
                            self.n += 1;
                            column.left = true;
                        }
                        "width" => {
                            self.n += 1;
                            let wide = self.pieces.get(self.n).map(|_| self.slice(self.n, self.n + 1)).and_then(|wide| wide.parse::<i64>().ok());
                            let Some(wide) = wide.filter(|wide| *wide > 2 * INSET) else { return self.wrong(format!("how wide a {said} is is a plain number: `{said} width 300`")) };
                            self.n += 1;
                            column.wide = Some(wide);
                        }
                        "color" if said == "panel" => {
                            self.n += 1;
                            let from = self.n;
                            while self.n < self.end && !matches!(self.word().as_str(), "begin" | "left" | "width") && !is(self.pieces.get(self.n), ";") {
                                self.n += 1;
                            }
                            color = Some(self.slice(from, self.n)).filter(|color| !color.is_empty());
                        }
                        _ => break,
                    }
                }
                column.items = self.block(&said, said == "panel")?;
                match items.last_mut() {
                    _ if said == "panel" => items.push(Item::Panel(column, color, None)),
                    Some(Item::Columns(columns)) => columns.push(column),
                    _ => items.push(Item::Columns(vec![column])),
                }
            }
            "page" => {
                if !top {
                    return self.wrong("a `page` stands on the screen itself, not in a column or in another page");
                }
                self.n += 1;
                let name = self.text_of("page 'Towns' begin … end;")?;
                let inside = self.block("page", true)?;
                let more = items.iter().any(|item| matches!(item, Item::Pages(_)));
                match items.last_mut() {
                    Some(Item::Pages(pages)) => pages.push((line, name, inside)),
                    _ if more => return Err(Error { line, message: "the pages of a screen stand one after another, with nothing between them".into() }),
                    _ => items.push(Item::Pages(vec![(line, name, inside)])),
                }
            }
            _ => items.push(Item::Part(self.part(false)?)),
        }
        Ok(())
    }

    /// What stands between `begin` and `end;` of a `row`, a `column`, a `page` or a `panel`.
    fn block(&mut self, of: &str, columns: bool) -> Result<Vec<Item>, Error> {
        self.sign(";");
        let begin = self.n;
        let Some(past) = Some(begin).filter(|_| self.word() == "begin").and_then(|_| past(self.pieces, begin)) else {
            return self.wrong(format!("what is in a `{of}` stands between `begin` and `end;`"));
        };
        let end = std::mem::replace(&mut self.end, past - 1);
        self.n += 1;
        let mut items = Vec::new();
        while self.n < self.end {
            if self.sign(";") {
                continue;
            }
            let said = self.word();
            if !self.stands(&said) {
                let there = self.slice(self.n, self.n + 1);
                return self.wrong(format!("`{there}` cannot stand in a `{of}`; there can be {}, `list`", parts_there()));
            }
            if said == "column" && !columns {
                return self.wrong(format!("a `column` cannot stand in a `{of}`"));
            }
            self.item(&mut items, false)?;
        }
        (self.end, self.n) = (end, past);
        self.sign(";");
        if items.is_empty() {
            return self.wrong(format!("there is nothing in this `{of}` yet"));
        }
        Ok(items)
    }

    fn screen(&mut self, name: String, line: usize, over: bool) -> Result<Screen, Error> {
        let mut out = Screen { name, line, over, ..Screen::default() };
        let mut items = Vec::new();
        while self.n < self.end {
            if self.sign(";") {
                continue;
            }
            let said = self.word();
            let line = self.pieces[self.n].line;
            if self.stands(&said) {
                self.item(&mut items, true)?;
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
            } else if matches!(said.as_str(), "title" | "caption" | "text" | "name") && is(self.pieces.get(self.n + 1), ":=") {
                // `title := 'The pedlar';` is a heading
                self.n += 2;
                let what = self.text_of("title := 'The pedlar';")?;
                self.sign(";");
                items.push(Item::Part(self.whole(Part { kind: "heading".into(), what, line, ..Part::default() })?));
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
                return self.wrong(format!("`{there}` cannot stand on a screen; there can be {}, `list`, `row`, `column`, `page`, `panel`, `on open do` and `every 2 seconds do`", parts_there()));
            }
        }
        let left = over;
        let x = if over { "20".to_owned() } else { MIDDLE.to_string() };
        let mut area = Area { from: EDGE, wide: WIDE, x, y: TOP.to_string(), left, under: None, flows: false, page: None };
        out.stand(items, &mut area)?;
        if out.parts.is_empty() {
            return Err(Error { line: out.line, message: format!("there is nothing on `{}` yet: `label 'Hello, {{Player.name}}';`", out.name) });
        }
        out.fits()?;
        Ok(out)
    }
}

impl Screen {
    /// Gives everything its place; what has none of its own stands under the one before it.
    fn stand(&mut self, items: Vec<Item>, area: &mut Area) -> Result<(), Error> {
        for item in items {
            match item {
                Item::Part(mut part) if part.free => {
                    part.page = area.page;
                    part.row.iter_mut().flat_map(|(_, row)| row).for_each(|one| one.left |= self.over);
                    self.parts.push(part);
                }
                Item::Either(first, second) => {
                    let begun = area.clone();
                    self.stand(first, area)?;
                    if !second.is_empty() {
                        let ended = std::mem::replace(area, begun);
                        self.stand(second, area)?;
                        // what follows stands under the longer one
                        let higher = |a: &str, b: &str| a.parse::<i64>().ok().zip(b.parse::<i64>().ok()).is_some_and(|(a, b)| a < b);
                        if higher(&ended.y, &area.y) {
                            *area = ended;
                        }
                    }
                }
                Item::Part(part) if part.kind == "list" && area.flows && part.at.is_none() => self.stand_list(part, area)?,
                Item::Part(mut part) if part.wraps() => {
                    let (wide, high) = part.space();
                    match &part.at {
                        Some((across, up)) => {
                            area.x = across.clone().unwrap_or_else(|| area.x.clone());
                            area.y = up.clone().unwrap_or_else(|| area.y.clone());
                            part.place = (area.x.clone(), area.y.clone());
                        }
                        None => {
                            area.y = plus(&area.y, if area.under.is_some() { -6 } else { 28 } - high);
                            let x = if area.left || part.left { area.x.clone() } else { plus(&area.x, -wide / 2) };
                            part.place = (x, area.y.clone());
                        }
                    }
                    area.under = Some(0);
                    part.page = area.page;
                    self.parts.push(part);
                }
                Item::Panel(panel, color, when) => {
                    let line = panel.line;
                    let wide = panel.wide.unwrap_or(area.wide).min(area.wide);
                    let from = if panel.left || area.left { area.from } else { area.from + (area.wide - wide) / 2 };
                    let top = height(&area.y, line)? + if area.under.is_some() { -8 } else { 36 };
                    let (inner, left) = (wide - 2 * INSET, panel.left || area.left);
                    let x = from + INSET + if left { 0 } else { inner / 2 };
                    let mut inside = Area { from: from + INSET, wide: inner, x: x.to_string(), y: (top - 10).to_string(), left, under: Some(0), flows: true, page: area.page };
                    let first = self.parts.len();
                    self.stand(panel.items, &mut inside)?;
                    let bottom = height(&inside.y, line)? - INSET;
                    // it is made before what stands on it, or it would cover that
                    self.parts.insert(first, Part { kind: "panel".into(), line, color, when, place: (from.to_string(), bottom.to_string()), size: Some((wide.to_string(), (top - bottom).to_string())), page: area.page, ..Part::default() });
                    area.y = bottom.to_string();
                    area.under = Some(10);
                }
                Item::Part(mut part) => {
                    if let Some((across, up)) = &part.at {
                        if let Some(across) = across {
                            area.x.clone_from(across);
                            area.left = self.over;
                        }
                        if let Some(up) = up {
                            area.y.clone_from(up);
                        }
                    } else {
                        if let Some(under) = area.under {
                            area.y = plus(&area.y, -(under.max(part.tall())));
                        }
                        if part.left && area.flows {
                            area.x = area.from.to_string();
                        }
                    }
                    area.left |= part.left;
                    area.under = Some(part.tall());
                    if part.kind == "list" {
                        let (x, y) = part.at.clone().unwrap_or_default();
                        part.place = (x.unwrap_or_else(|| "150".into()), y.unwrap_or_else(|| "120".into()));
                        self.add_list(part, area.page);
                    } else {
                        part.place = (area.x.clone(), area.y.clone());
                        (part.left, part.page) = (area.left, area.page);
                        self.parts.push(part);
                    }
                }
                Item::Row(parts) => self.stand_row(parts, area),
                Item::Columns(columns) => {
                    let given: i64 = columns.iter().filter_map(|column| column.wide).sum();
                    let open = columns.iter().filter(|column| column.wide.is_none()).count() as i64;
                    let line = columns[0].line;
                    let share = (area.wide - given) / open.max(1);
                    if given > area.wide || open > 0 && share < 100 {
                        return Err(Error { line, message: format!("these columns do not fit side by side: together they can be {} wide", area.wide) });
                    }
                    let begun = area.clone();
                    let (mut from, mut lowest) = (area.from, height(&area.y, line)?);
                    for column in columns {
                        let whole = column.wide.unwrap_or(share);
                        let wide = whole - GAP;
                        let x = if column.left { from } else { from + wide / 2 };
                        let mut inside = Area { from, wide, x: x.to_string(), left: column.left, flows: true, ..begun.clone() };
                        self.stand(column.items, &mut inside)?;
                        lowest = lowest.min(height(&inside.y, column.line)?);
                        area.under = area.under.max(inside.under);
                        from += whole;
                    }
                    area.y = lowest.to_string();
                }
                Item::Pages(pages) => {
                    let line = pages[0].0;
                    let tabs = pages.iter().enumerate().map(|(n, (line, name, _))| Part {
                        kind: "link".into(),
                        line: *line,
                        what: name.clone(),
                        does: Some((format!("global.{}Turn := {}", camel(&snake(&self.name), false), n + 1), *line)),
                        tab: Some(n),
                        ..Part::default()
                    });
                    self.stand_row(tabs.collect(), area);
                    area.under = Some(45);
                    let begun = area.clone();
                    let mut lowest = height(&area.y, line)?;
                    self.pages = pages.len();
                    for (n, (line, _, items)) in pages.into_iter().enumerate() {
                        let mut inside = Area { x: MIDDLE.to_string(), left: self.over, flows: true, page: Some(n), ..begun.clone() };
                        self.stand(items, &mut inside)?;
                        lowest = lowest.min(height(&inside.y, line)?);
                        area.under = area.under.max(inside.under);
                    }
                    area.y = lowest.to_string();
                }
            }
        }
        Ok(())
    }

    fn stand_row(&mut self, parts: Vec<Part>, area: &mut Area) {
        let tall = parts.iter().map(Part::tall).max().unwrap_or(0);
        if let Some(under) = area.under {
            area.y = plus(&area.y, -under.max(tall));
        }
        area.under = Some(tall);
        let many = parts.len() as i64;
        for (n, mut part) in parts.into_iter().enumerate() {
            part.left |= area.left;
            let n = n as i64;
            let x = area.from + if part.left { area.wide * n / many } else { area.wide * (2 * n + 1) / (2 * many) };
            (part.place, part.page) = ((x.to_string(), area.y.clone()), area.page);
            self.parts.push(part);
        }
    }

    /// A list in a column or a page: as wide as that, under what is there.
    fn stand_list(&mut self, mut part: Part, area: &mut Area) -> Result<(), Error> {
        let line = part.line;
        let (wide, high) = part.size.clone().unwrap_or_else(|| (area.wide.to_string(), LIST.to_string()));
        let Ok(tall) = high.parse::<i64>() else { return Err(Error { line, message: "how high this list is has to be a plain number, or say where it stands: `at (50, 100)`".into() }) };
        let top = height(&area.y, line)? + if area.under.is_some() { -10 } else { 30 };
        let headed = part.row.iter().any(|(_, row)| row.iter().any(|one| one.under.is_some()));
        let y = top - tall - if headed { HEADINGS } else { 0 };
        part.size = Some((wide, high));
        part.place = (area.from.to_string(), y.to_string());
        area.y = y.to_string();
        area.under = Some(0);
        self.add_list(part, area.page);
        Ok(())
    }

    /// The list, and the headings over it, which do not scroll with it.
    fn add_list(&mut self, mut part: Part, page: Option<usize>) {
        part.page = page;
        let (wide, high) = part.area();
        for (n, one) in part.row.iter().flat_map(|(_, row)| row.iter().enumerate()) {
            let Some(under) = &one.under else { continue };
            let many = part.row.as_ref().map_or(1, |(_, row)| row.len());
            self.parts.push(Part { kind: "label".into(), line: one.line, what: under.clone(), left: true, page, place: (sum(&part.place.0, &one.across(n, many, &wide)), plus(&sum(&part.place.1, &high), 6)), ..Part::default() });
        }
        self.parts.push(part);
    }

    /// Refuses what nobody could see: a part off the screen, a text exactly on another one, a part on a list. Only
    /// places that are plain numbers are known here. What is on two different pages is never seen together.
    fn fits(&self) -> Result<(), Error> {
        let number = |text: &str| text.trim().parse::<i64>().ok().map(near);
        let together = |a: &Part, b: &Part| a.page.is_none() || b.page.is_none() || a.page == b.page;
        let lists: Vec<&Part> = self.parts.iter().filter(|part| part.kind == "list" && !part.free).collect();
        let field = |part: &Part| {
            let (wide, high) = part.area();
            Some((number(&part.place.0)?, number(&part.place.1)?, number(&wide)?, number(&high)?))
        };
        let mut taken: Vec<(i64, i64, &Part)> = Vec::new();
        for part in self.parts.iter().filter(|part| !part.free) {
            let own = part.at.is_some();
            let (x, y) = (number(&part.place.0), number(&part.place.1));
            let (kind, line) = (&part.kind, part.line);
            if part.wraps() {
                let (wide, high) = part.space();
                if x.is_some_and(|x| x < 0 || x + wide > 1000) || y.is_some_and(|y| y + high > 750) {
                    return Err(Error { line, message: format!("these words, {wide} wide and {high} high, go off the screen, which is 1000 wide and 750 high") });
                }
            }
            if let Some(y) = y.filter(|y| !(0..=750).contains(y)) {
                return Err(Error { line, message: if own || y > 750 { format!("this `{kind}` stands at a height of {y}, off the screen, which goes from 0 (bottom) to 750 (top)") } else { format!("there is no room left for this `{kind}`: it would stand below the screen; put what is there side by side with `column begin … end;`, or the rows in a `list`") } });
            }
            if let Some(x) = x.filter(|x| !(0..=1000).contains(x)) {
                return Err(Error { line, message: format!("this `{kind}` stands at {x}, off the screen, which goes from 0 (left) to 1000 (right)") });
            }
            if kind == "list" {
                if lists.iter().filter(|other| other.line < line && together(part, other)).count() > 1 {
                    return Err(Error { line, message: "two lists can be seen at once, not three: more were never seen to work in the game; put this one on a `page` of its own".into() });
                }
                if let Some((x, y, wide, high)) = field(part) {
                    if x + wide > 1000 || y + high > 750 {
                        return Err(Error { line, message: format!("this `list` goes off the screen: it ends at ({}, {}), and the screen at (1000, 750)", x + wide, y + high) });
                    }
                    for other in lists.iter().filter(|other| other.line < line && together(part, other)) {
                        if field(other).is_some_and(|(a, b, w, h)| x < a + w && a < x + wide && y < b + h && b < y + high) {
                            return Err(Error { line, message: format!("this `list` covers the one in line {}", other.line) });
                        }
                    }
                }
                continue;
            }
            let (Some(x), Some(y), None) = (x, y, &part.when) else { continue };
            if kind == "panel" {
                continue;
            }
            for list in lists.iter().filter(|list| together(part, list)) {
                if field(list).is_some_and(|(a, b, w, h)| (a..a + w).contains(&x) && (b..b + h).contains(&y)) {
                    return Err(Error { line, message: format!("this `{kind}` stands on the list in line {}, at ({x}, {y})", list.line) });
                }
            }
            if matches!(kind.as_str(), "label" | "button" | "link") {
                if let Some((.., other)) = taken.iter().find(|(a, b, other)| (*a, *b) == (x, y) && together(part, other)) {
                    return Err(Error { line, message: format!("this `{kind}` stands exactly on the one in line {}, at ({x}, {y})", other.line) });
                }
                taken.push((x, y, part));
            }
        }
        Ok(())
    }
}

/// A height that has to be known to put something under it.
fn height(y: &str, line: usize) -> Result<i64, Error> {
    y.parse().map_err(|_| Error { line, message: format!("what stands here goes under something at the height `{y}`, which is not a plain number") })
}

fn and(when: Option<&str>, more: &str) -> String {
    when.map_or_else(|| more.to_owned(), |when| format!("({when}) and ({more})"))
}

/// The parts of one turn of a loop, as a list with no frame. What all of them wait for says which turns there are.
fn loose(head: &str, line: usize, mut row: Vec<Part>) -> Option<Item> {
    let mut when = row.first()?.when.clone();
    if row.iter().any(|part| part.when != when) {
        when = None;
    } else {
        row.iter_mut().for_each(|part| part.when = None);
    }
    let zero = || "0".to_owned();
    Some(Item::Part(Part { kind: "list".into(), line, row: Some((head.to_owned(), row)), when, free: true, place: (zero(), zero()), size: Some((zero(), zero())), height: Some(zero()), ..Part::default() }))
}

/// It is there only while this is so, and while what it says itself is so.
fn only(item: &mut Item, when: &str) -> Result<(), Error> {
    let more = |own: &mut Option<String>| *own = Some(own.take().map_or_else(|| when.to_owned(), |own| and(Some(when), &own)));
    match item {
        Item::Part(part) if part.empty.is_some() => return Err(Error { line: part.line, message: "a list in an `if` has no `empty`, which would stand there also when the list does not; say it with a `label … when …`".into() }),
        Item::Part(part) => more(&mut part.when),
        Item::Row(parts) => parts.iter_mut().for_each(|part| more(&mut part.when)),
        Item::Columns(columns) => columns.iter_mut().flat_map(|column| &mut column.items).try_for_each(|item| only(item, when))?,
        Item::Panel(panel, _, own) => {
            more(own);
            panel.items.iter_mut().try_for_each(|item| only(item, when))?;
        }
        Item::Either(first, second) => first.iter_mut().chain(second).try_for_each(|item| only(item, when))?,
        Item::Pages(pages) => return Err(Error { line: pages[0].0, message: "a `page` cannot stand in an `if`; what is on it can".into() }),
    }
    Ok(())
}

/// Counts a picture in: when the count is another one later, one of them has changed.
fn sees(out: &mut Out, count: &str, what: &str) {
    out.put(format!("uiPicture := {what};"));
    out.put(format!("{count} := ({count} * 31 + uiPicture) mod 1000003;"));
}

fn sum(a: &str, b: &str) -> String {
    b.parse().map_or_else(|_| format!("{a} + {b}"), |b| plus(a, b))
}

fn parts_there() -> String {
    PARTS.iter().map(|(part, ..)| format!("`{part}`")).collect::<Vec<_>>().join(", ")
}

fn said_there() -> String {
    SAYS.iter().map(|(said, ..)| format!("`{said}`")).collect::<Vec<_>>().join(", ")
}

/// Whether it can be something else later: no plain number.
fn moves(value: &str) -> bool {
    value.trim().parse::<f64>().is_err()
}

/// The same of a text: a function, or one with a value in it.
fn tells(text: &str) -> bool {
    !text.starts_with('\'') || text.contains('{')
}

/// A place no screen reaches is as good as any further one, and can still be added to.
fn near(place: i64) -> i64 {
    place.clamp(-1_000_000, 1_000_000)
}

/// A place, a width or a height, which the screen counts in whole ones: `rent / 2` is rounded.
fn whole(value: String) -> String {
    match (value.parse::<i64>(), value.parse::<f64>()) {
        (Ok(_), _) => value,
        (_, Ok(number)) => (number.round() as i64).to_string(),
        _ => format!("round({value})"),
    }
}

/// A number the game counts in thousandths: `0.5` is `500`.
fn milli(value: &str) -> String {
    match value.parse::<f64>() {
        Ok(number) => format!("{}", (number * 1000.0).round() as i64),
        // half of it may be `0.5` or `half`: both are thousandths by then
        Err(_) => format!("round(({value}) * 1000)"),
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

pub(super) fn color(value: &str) -> String {
    COLORS.iter().find(|(name, _)| name.eq_ignore_ascii_case(value)).map_or_else(|| value.to_owned(), |(_, color)| format!("0x{color:06X}"))
}

impl Part {
    /// How many overlays it takes.
    fn takes(&self) -> usize {
        match self.kind.as_str() {
            "checkbox" => 2,
            "panel" => 5,
            _ => 1,
        }
    }

    /// Words that go on in the next line.
    fn wraps(&self) -> bool {
        self.kind == "label" && self.width.is_some()
    }

    /// How wide and high they may be; what does not fit scrolls.
    fn space(&self) -> (i64, i64) {
        let number = |said: &Option<String>| said.as_deref().and_then(|said| said.parse::<i64>().ok()).map(near);
        let wide = number(&self.width).unwrap_or(400);
        let size = self.size.as_ref().and_then(|(_, size)| size.parse::<f64>().ok()).unwrap_or(1.0);
        let fit = ((wide as f64 / (LETTER as f64 * size)) as usize).max(1);
        // what stands between curly brackets is about as long as a name
        let mut long = String::new();
        let mut open = false;
        for c in self.what.trim_matches('\'').chars() {
            match c {
                '{' => {
                    open = true;
                    long.push_str("0123456789");
                }
                '}' => open = false,
                _ if !open => long.push(c),
                _ => {}
            }
        }
        let lines: usize = if self.what.starts_with('\'') { long.split('^').map(|line| line.chars().count().div_ceil(fit).max(1)).sum() } else { 4 };
        (wide, number(&self.height).unwrap_or((lines as f64 * LINE as f64 * size).ceil() as i64 + 4))
    }

    /// The things it is a picture of can be others later, and the game has no word for that: the screen is made anew.
    fn pictures(&self) -> bool {
        matches!(self.kind.as_str(), "image" | "portrait")
    }

    fn told_color(&self) -> Option<String> {
        self.color.as_deref().map(color)
    }

    /// Says again what may have become something else since it was made: everything that is no plain number or text.
    fn follows(&self, out: &mut Out, place: Option<(&str, &str)>) {
        let turns = |value: &String| !value.starts_with("0x") && !value.starts_with('$') && moves(value);
        let size = self.size.as_ref().filter(|(wide, high)| self.sized() && (moves(wide) || moves(high)));
        let color = self.told_color().filter(turns);
        if let Some(color) = &color {
            out.put(format!("Ui(uiThing).color := {color};"));
        }
        if let Some((wide, high)) = size {
            out.put(format!("Ui(uiThing).size := ({}, {});", milli(wide), milli(high)));
        }
        if let Some(tip) = self.tip.as_ref().filter(|tip| tells(tip)) {
            out.put(format!("Ui(uiThing).tooltip := {tip};"));
        }
        let place = place.filter(|(x, y)| moves(x) || moves(y));
        let shift = self.shift(self.left);
        if let Some((x, y)) = place {
            out.put(format!("Ui(uiThing).position := ({}, {y});", plus(x, shift)));
        }
        if self.kind == "checkbox" {
            out.put("uiThing += 1;");
            if tells(&self.also[0]) {
                out.put(format!("Ui(uiThing).text := {};", self.also[0]));
            }
            if let Some(color) = &color {
                out.put(format!("Ui(uiThing).color := {color};"));
            }
            if let Some((x, y)) = place {
                out.put(format!("Ui(uiThing).position := ({}, {y});", plus(x, shift + 30)));
            }
            self.seen(out);
        }
    }

    /// Whether what is said behind it changes the size of what is made.
    fn sized(&self) -> bool {
        !matches!(self.kind.as_str(), "button" | "number" | "edit" | "panel")
    }

    /// The frame and what is behind the words: planes, as Native draws its bars.
    fn make_panel(&self, out: &mut Out) {
        let number = |said: &str| said.parse::<i64>().map_or(0, near);
        let (wide, high) = self.area();
        let (x, y, wide, high) = (number(&self.place.0), number(&self.place.1), number(&wide), number(&high));
        let ground = self.told_color().unwrap_or_else(|| color("white"));
        let edge = color("brown");
        let edges = [(x, y, wide, FRAME), (x, y + high - FRAME, wide, FRAME), (x, y, FRAME, high), (x + wide - FRAME, y, FRAME, high)];
        for (n, (x, y, wide, high)) in std::iter::once((x, y, wide, high)).chain(edges).enumerate() {
            out.put("uiThing := ui.mesh(WhitePlane);");
            out.put(format!("Ui(uiThing).color := {};", if n == 0 { &ground } else { &edge }));
            out.put(format!("Ui(uiThing).alpha := {};", if n == 0 { "0x60" } else { "0xD0" }));
            out.put(format!("Ui(uiThing).position := ({x}, {y});"));
            out.put(format!("Ui(uiThing).size := ({}, {});", wide * PLANE, high * PLANE));
            self.seen(out);
        }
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

    /// How wide and how high a list is.
    fn area(&self) -> (String, String) {
        self.size.clone().unwrap_or_else(|| ("700".into(), "350".into()))
    }

    /// What stands in one of its rows.
    fn rows(&self) -> impl Iterator<Item = &Part> {
        self.row.iter().flat_map(|(_, row)| row)
    }

    /// From one row of the list to the next.
    fn step(&self) -> String {
        self.height.clone().unwrap_or_else(|| self.rows().map(Part::tall).max().unwrap_or(32).max(32).to_string())
    }

    /// In a row: how high it stands.
    fn up(&self) -> String {
        self.at.as_ref().and_then(|(_, y)| y.as_ref()).map_or_else(|| "uiHigh".into(), |y| format!("uiHigh + {y}"))
    }

    /// Of a sorted list: `uiHigh` for the row of what is being gone over, under everything that has more.
    fn ranks(&self, out: &mut Out, order: &str) {
        out.put("uiHigh := uiTop;");
        out.put(format!("if uiRow < {SORTED} then"));
        out.put("begin");
        out.put(format!("uiMine := {order}[uiRow];"));
        out.put("uiOther := 0;");
        out.put(format!("while uiOther < uiRows and uiOther < {SORTED} do"));
        out.put("begin");
        out.put(format!("uiTheirs := {order}[uiOther];"));
        out.put(format!("if uiTheirs > uiMine then uiHigh -= {}", self.step()));
        out.put(format!("else if uiTheirs = uiMine and uiOther < uiRow then uiHigh -= {};", self.step()));
        out.put("uiOther += 1;");
        out.put("end;");
        out.put("end");
        out.put(format!("else uiHigh -= uiRow * {};", self.step()));
    }

    /// How far from the left of its list it stands, as the `n`-th of `many`.
    fn across(&self, n: usize, many: usize, wide: &str) -> String {
        let own = self.at.as_ref().and_then(|(x, _)| x.clone());
        own.unwrap_or_else(|| (wide.parse::<i64>().unwrap_or(700) * n as i64 / many as i64).to_string())
    }

    fn lives(&self) -> bool {
        self.when.is_some()
            || match self.kind.as_str() {
                "label" | "button" | "link" => tells(&self.what),
                "slider" | "number" | "bar" | "choice" | "checkbox" => true,
                _ => false,
            }
            || self.told_color().is_some_and(|color| !color.starts_with("0x") && !color.starts_with('$') && moves(&color))
            || self.tip.as_ref().is_some_and(|tip| tells(tip))
            || self.sized() && self.size.as_ref().is_some_and(|(wide, high)| moves(wide) || moves(high))
            || moves(&self.place.0) && !self.place.0.is_empty()
            || moves(&self.place.1) && !self.place.1.is_empty()
    }

    /// Makes it: `uiThing` is its number afterwards, also when it takes two.
    fn make(&self, out: &mut Out, own: &str, (x, y): (&str, &str), left: bool) {
        out.at = self.line;
        if self.kind == "panel" {
            return self.make_panel(out);
        }
        let style = if self.wraps() { ", textStyle.scrollable" } else if left { "" } else { ", textStyle.centerJustify" };
        let (from, to) = (self.from.as_deref().unwrap_or("0"), self.to.as_deref().unwrap_or("0"));
        let made = match self.kind.as_str() {
            "label" => format!("ui.text({}{style})", self.what),
            "link" => format!("ui.button({}{style})", self.what),
            "button" => format!("ui.gameButton({})", self.what),
            "image" if self.does.is_some() => format!("ui.imageButton({0}, {0})", self.what),
            "image" => format!("ui.mesh({})", self.what),
            "portrait" => format!("ui.meshWithTableauMaterial(-1, TroopNoteMesh, {})", self.what),
            "slider" => format!("ui.slider({from}, {to})"),
            "bar" => format!("ui.progress({from}, {to})"),
            "number" => format!("ui.numberBox({from}, {})", plus(to, 1)),
            "choice" => "ui.comboButton".to_owned(),
            "edit" => "ui.simpleTextBox".to_owned(),
            _ => "ui.checkBox(CheckboxOff, CheckboxOn)".to_owned(),
        };
        let shift = self.shift(left);
        if self.pictures() {
            sees(out, "uiSeen", &self.what);
        }
        out.put(format!("uiThing := {made};"));
        out.put(format!("Ui(uiThing).position := ({}, {y});", plus(x, shift)));
        let small = (self.kind == "portrait").then(|| ("0.35".to_owned(), "0.35".to_owned()));
        if let Some((wide, high)) = self.size.as_ref().or(small.as_ref()).filter(|_| self.sized()) {
            out.put(format!("Ui(uiThing).size := ({}, {});", milli(wide), milli(high)));
        }
        if self.wraps() {
            let (wide, high) = self.space();
            out.put(format!("Ui(uiThing).areaSize := ({wide}, {high});"));
        }
        if let Some(value) = &self.color {
            out.put(format!("Ui(uiThing).color := {};", color(value)));
        }
        if let Some(tip) = &self.tip {
            out.put(format!("Ui(uiThing).tooltip := {tip};"));
        }
        if let Some(over) = &self.over {
            // nobody has chosen yet: it is the first one that is seen
            let one = format!("uiOne{}", self.line);
            out.put("uiThere := 0;");
            out.put(format!("for {one} in {over} do"));
            out.put("begin");
            out.put(format!("Ui(uiThing).addItem({});", self.also[0]));
            out.put(format!("if {one} = {} then uiThere := 1;", self.what));
            out.put("end;");
            out.put(format!("for {one} in {over} do"));
            out.put("begin");
            out.put("if uiThere = 0 then");
            out.put("begin");
            out.put(format!("{} := {one};", self.what));
            out.put("uiThere := 1;");
            out.put("end;");
            out.put("end;");
        } else if self.kind == "choice" {
            self.also.iter().for_each(|one| out.put(format!("Ui(uiThing).addItem({one});")));
        }
        if self.kind == "edit" {
            out.put(format!("Ui(uiThing).text := '{{{}}}';", self.what));
        }
        if let Some(tab) = self.tab {
            out.put(format!("if {own}Page = {tab} then Ui(uiThing).color := {};", color("red")));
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

    /// The game sets these to the left of the place it is told; what is in the middle needs no more.
    fn shift(&self, left: bool) -> i64 {
        match (self.kind.as_str(), left) {
            ("button", true) => 74,
            ("slider" | "bar", true) => 125,
            ("choice", true) => 109,
            ("number", false) => -25,
            ("edit" | "checkbox", false) => -100,
            ("portrait", false) => -50,
            _ => 0,
        }
    }

    fn seen(&self, out: &mut Out) {
        if let Some(when) = &self.when {
            out.put(format!("if {when} then Ui(uiThing).display := 1 else Ui(uiThing).display := 0;"));
        }
    }

    /// Shows what it has to show now; `uiThing` is its number. `again`: it was there already.
    fn shows(&self, out: &mut Out, again: bool) {
        if self.kind == "panel" {
            for _ in 1..self.takes() {
                self.seen(out);
                out.put("uiThing += 1;");
            }
            self.seen(out);
            return out.put(format!("uiThing -= {};", self.takes() - 1));
        }
        if let Some(over) = &self.over {
            let one = format!("uiOne{}", self.line);
            out.put("uiNth := 0;");
            out.put(format!("for {one} in {over} do"));
            out.put("begin");
            out.put(format!("if {one} = {} then Ui(uiThing).val := uiNth;", self.what));
            out.put("uiNth += 1;");
            out.put("end;");
            return self.seen(out);
        }
        match self.kind.as_str() {
            "label" | "button" | "link" if again && tells(&self.what) => out.put(format!("Ui(uiThing).text := {};", self.what)),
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
            "choice" if self.over.is_some() => {
                let one = format!("uiOne{}", self.line);
                out.put("uiNth := 0;");
                out.put(format!("for {one} in {} do", self.over.as_deref().unwrap_or_default()));
                out.put("begin");
                out.put(format!("if uiNth = uiValue then {} := {one};", self.what));
                out.put("uiNth += 1;");
                out.put("end;");
            }
            "slider" | "number" | "choice" => out.put(format!("{} := uiValue;", self.what)),
            "checkbox" => out.put(format!("if uiValue = 1 then {0} := true else {0} := false;", self.what)),
            // said like this, the compiler refuses a variable that holds a number
            "edit" if !self.what.contains('.') => out.put(format!("{} := '{{s0}}';", self.what)),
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

/// What is made together: what is always there, or what is on one page.
struct Group<'s> {
    page: Option<usize>,
    /// where the number of its first overlay is kept
    first: String,
    plain: Vec<&'s Part>,
    /// each with the name its own variables begin with, and the list its values are kept in while it is sorted
    lists: Vec<(String, String, &'s Part)>,
}

impl Group<'_> {
    /// Only while its page is the chosen one.
    fn shown(&self, out: &mut Out, own: &str, inside: impl FnOnce(&mut Out)) {
        if let Some(page) = self.page {
            out.put(format!("if {own}Page = {page} then"));
            out.put("begin");
        }
        inside(out);
        if self.page.is_some() {
            out.put("end;");
        }
    }
}

/// The list the values of the `n`-th sorted list of a screen are kept in.
fn order(screen: &str, n: usize) -> String {
    format!("{}Order{}", camel(&snake(screen), false), if n == 0 { String::new() } else { n.to_string() })
}

/// The lists that keep the order of what is sorted on the screens of a text, and the line of each.
pub(super) fn orders(file: &Path, text: &str) -> Vec<(String, usize)> {
    // what is wrong with a screen is said when it is laid
    let Ok((_, made)) = lay(file, text) else { return Vec::new() };
    let mut out = Vec::new();
    for screen in made {
        for n in 0.. {
            let name = order(&screen.name, n);
            if !screen.text.contains(&format!("{name}[")) {
                break;
            }
            out.push((name, screen.used));
        }
    }
    out
}

impl Screen {
    fn groups(&self, own: &str) -> Vec<Group<'_>> {
        let pages = std::iter::once(None).chain((0..self.pages).map(Some));
        let (mut many, mut sorted) = (0, 0);
        pages
            .map(|page| {
                let begun = |n: usize| Group { page, first: format!("{own}{}First{}", if page.is_some() { "Page" } else { "" }, if n == 0 { String::new() } else { n.to_string() }), plain: Vec::new(), lists: Vec::new() };
                let mut groups = vec![begun(0)];
                for part in self.parts.iter().filter(|part| part.page == page) {
                    // what comes behind a loop is made behind it: it lies on it
                    if part.kind != "list" && groups.last().is_some_and(|group| group.lists.iter().any(|(.., list)| list.free)) {
                        groups.push(begun(groups.len()));
                    }
                    let group = groups.last_mut().expect("there is one from the start");
                    if part.kind != "list" {
                        group.plain.push(part);
                        continue;
                    }
                    let name = format!("{own}{}", if many == 0 { String::new() } else { many.to_string() });
                    group.lists.push((name, order(&self.name, sorted), part));
                    many += 1;
                    sorted += usize::from(part.by.is_some());
                }
                groups
            })
            .collect::<Vec<_>>()
            .into_iter()
            .flatten()
            .collect()
    }

    fn write(&self) -> (String, Vec<usize>) {
        let mut out = Out { text: String::new(), lines: Vec::new(), at: self.line };
        let own = format!("global.{}", camel(&snake(&self.name), false));
        let groups = self.groups(&own);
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
        self.load(&mut out, &own, &groups);
        out.at = self.line;
        self.run(&mut out, &own, &groups);
        out.at = self.line;
        self.event(&mut out, &own, &groups);
        out.at = self.line;
        out.put("end;");
        (out.text, out.lines)
    }

    /// Whether it starts itself again: when a list grows, or another page is chosen.
    fn again(&self) -> bool {
        self.pages > 0 || self.pictures() || self.parts.iter().any(|part| part.kind == "list")
    }

    fn load(&self, out: &mut Out, own: &str, groups: &[Group]) {
        out.put("on presentationLoad do");
        out.put("begin");
        out.put("presentation.duration := 999999;");
        if !self.opens.is_empty() || self.pages > 0 {
            // it starts itself again when a list grows; that is not opening
            out.put(format!("if {own}Again <> 1 then"));
            out.put("begin");
            if self.pages > 0 {
                out.put(format!("{own}Page := 0;"));
            }
            self.opens.iter().for_each(|does| out.says(does));
            out.put("end;");
        }
        if self.again() || !self.opens.is_empty() {
            out.put(format!("{own}Again := 0;"));
        }
        if self.pages > 0 {
            out.put(format!("{own}Turn := 0;"));
        }
        out.put(format!("{own}Next := 0;"));
        (0..self.every.len()).for_each(|n| out.put(format!("{own}Every{n} := 0;")));
        out.put("game.fixedPointMultiplier := 1000;");
        if self.pictures() {
            out.put("uiSeen := 0;");
        }
        for group in groups {
            group.shown(out, own, |out| {
                for (n, part) in group.plain.iter().enumerate() {
                    part.make(out, own, (&part.place.0, &part.place.1), part.left);
                    if n == 0 {
                        out.put(if part.takes() == 1 { format!("{} := uiThing;", group.first) } else { format!("{} := uiThing - {};", group.first, part.takes() - 1) });
                    }
                }
                group.lists.iter().for_each(|(name, order, part)| self.load_list(out, own, name, order, part));
                out.at = self.line;
            });
        }
        out.at = self.line;
        if self.pictures() {
            out.put(format!("{own}Seen := uiSeen;"));
        }
        out.put("end;");
    }

    fn pictures(&self) -> bool {
        self.parts.iter().any(|part| part.pictures() || part.rows().any(Part::pictures))
    }

    fn load_list(&self, out: &mut Out, own: &str, name: &str, order: &str, part: &Part) {
        out.at = part.line;
        let Some((each, row)) = &part.row else { return };
        let (wide, high) = part.area();
        let (x, y) = &part.place;
        // the parts of a loop are counted from what stands before them too
        out.put(if part.free { "uiThing := ui.text('');" } else { "uiThing := ui.text('', textStyle.scrollableStyle_2);" });
        out.put(format!("Ui(uiThing).position := ({x}, {y});"));
        if !part.free {
            out.put(format!("Ui(uiThing).areaSize := ({wide}, {high});"));
        }
        out.put(format!("{name}List := uiThing;"));
        if !part.free {
            out.put("game.containerOverlay := uiThing;");
        }
        out.put("uiRows := 0;");
        self.each(out, each, part, |out| {
            if let Some(by) = &part.by {
                out.put(format!("if uiRows < {SORTED} then {order}[uiRows] := {by};"));
            }
            out.put("uiRows += 1;");
        });
        out.put(format!("{name}Rows := uiRows;"));
        let tall = part.step();
        out.put(format!("uiHigh := Max(uiRows * {tall}, {high}) - {tall};"));
        if part.by.is_some() {
            out.put("uiTop := uiHigh;");
            out.put("uiRow := 0;");
        }
        self.each(out, each, part, |out| {
            if part.by.is_some() {
                part.ranks(out, order);
            }
            for (n, one) in row.iter().enumerate() {
                one.make(out, own, (&one.across(n, row.len(), &wide), &one.up()), !part.free || one.left);
            }
            out.at = part.line;
            out.put(if part.by.is_some() { "uiRow += 1;".to_owned() } else { format!("uiHigh -= {tall};") });
        });
        if !part.free {
            out.put("game.containerOverlay := -1;");
        }
        if let Some(empty) = &part.empty {
            out.put("if uiRows = 0 then");
            out.put("begin");
            out.put(format!("uiThing := ui.text({empty});"));
            out.put(format!("Ui(uiThing).position := ({x}, {});", plus(&sum(y, &high), -32)));
            out.put(format!("{name}Empty := uiThing;"));
            out.put("end;");
        }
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

    fn run(&self, out: &mut Out, own: &str, groups: &[Group]) {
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
        if self.again() || self.parts.iter().any(Part::lives) {
            out.put(format!("if uiNow >= {own}Next then"));
            out.put("begin");
            out.put(format!("{own}Next := uiNow + {FRESH};"));
            if self.pictures() {
                out.put("uiSeen := 0;");
            }
            for group in groups.iter().filter(|group| !group.lists.is_empty() || group.plain.iter().any(|part| part.lives() || part.pictures())) {
                group.shown(out, own, |out| {
                    let mut place = 0;
                    for part in &group.plain {
                        out.at = part.line;
                        if part.pictures() {
                            sees(out, "uiSeen", &part.what);
                        }
                        if part.lives() {
                            out.put(format!("uiThing := {} + {place};", group.first));
                            part.shows(out, true);
                            part.follows(out, Some((&part.place.0, &part.place.1)));
                        }
                        place += part.takes();
                    }
                    group.lists.iter().for_each(|(name, order, part)| self.run_list(out, own, name, order, part));
                    out.at = self.line;
                });
            }
            if self.pages > 0 {
                out.put(format!("if {own}Turn > 0 then"));
                out.put("begin");
                out.put(format!("{own}Page := {own}Turn - 1;"));
                out.put(format!("{own}Again := 1;"));
                out.put("end;");
            }
            if self.pictures() {
                out.put(format!("if uiSeen <> {own}Seen then {own}Again := 1;"));
            }
            if self.again() {
                out.put(format!("if {own}Again = 1 then"));
                out.put("begin");
                out.put("presentation.duration := 0;");
                out.put(format!("{}.start();", self.name));
                out.put("end;");
            }
            out.put("end;");
        }
        out.put("end;");
    }

    fn run_list(&self, out: &mut Out, own: &str, name: &str, order: &str, part: &Part) {
        let Some((each, row)) = &part.row else { return };
        let takes: usize = row.iter().map(Part::takes).sum();
        out.at = part.line;
        let (wide, high) = part.area();
        let tall = part.step();
        let (x, y) = &part.place;
        if [x, y, &wide, &high].into_iter().any(|one| moves(one)) {
            out.put(format!("uiThing := {name}List;"));
            out.put(format!("Ui(uiThing).position := ({x}, {y});"));
            out.put(format!("Ui(uiThing).areaSize := ({wide}, {high});"));
        }
        // rows that stand by a value go with it
        let turns = moves(&tall) || moves(&high) || row.iter().any(|one| one.at.as_ref().is_some_and(|(x, y)| [x, y].into_iter().flatten().any(|one| moves(one))));
        out.put("uiRow := 0;");
        if part.by.is_some() || turns {
            out.put(format!("uiMoved := {};", i32::from(turns)));
        }
        self.each(out, each, part, |out| {
            out.put(format!("if uiRow < {name}Rows then"));
            out.put("begin");
            if let Some(by) = &part.by {
                out.put(format!("if uiRow < {SORTED} then"));
                out.put("begin");
                out.put(format!("uiMine := {by};"));
                out.put(format!("if {order}[uiRow] <> uiMine then uiMoved := 1;"));
                out.put(format!("{order}[uiRow] := uiMine;"));
                out.put("end;");
            }
            let mut place = 1;
            for one in row {
                out.at = one.line;
                if one.pictures() {
                    sees(out, "uiSeen", &one.what);
                }
                if one.lives() {
                    out.put(format!("uiThing := {name}List + uiRow * {takes} + {place};"));
                    one.shows(out, true);
                    one.follows(out, None);
                }
                place += one.takes();
            }
            out.at = part.line;
            out.put("end;");
            out.put("uiRow += 1;");
        });
        out.put(format!("if uiRow <> {name}Rows then {own}Again := 1;"));
        if let Some(empty) = &part.empty {
            let words = tells(empty);
            if words || moves(x) || moves(y) || moves(&high) {
                out.put(format!("if {name}Rows = 0 and uiRow = 0 then"));
                out.put("begin");
                out.put(format!("uiThing := {name}Empty;"));
                if words {
                    out.put(format!("Ui(uiThing).text := {empty};"));
                }
                out.put(format!("Ui(uiThing).position := ({x}, {});", plus(&sum(y, &high), -32)));
                out.put("end;");
            }
        }
        if part.by.is_some() || turns {
            // the rows change places, and the list stays where it was scrolled to
            out.put(format!("if uiMoved = 1 and uiRow = {name}Rows then"));
            out.put("begin");
            out.put("uiRows := uiRow;");
            out.put(format!("uiTop := Max(uiRows * {tall}, {high}) - {tall};"));
            out.put("uiHigh := uiTop;");
            out.put("uiRow := 0;");
            self.each(out, each, part, |out| {
                if part.by.is_some() {
                    part.ranks(out, order);
                }
                let mut place = 1;
                for (n, one) in row.iter().enumerate() {
                    let x = plus(&one.across(n, row.len(), &wide), one.shift(!part.free || one.left));
                    for (k, more) in [0, 30].into_iter().enumerate().take(one.takes()) {
                        out.put(format!("uiThing := {name}List + uiRow * {takes} + {};", place + k));
                        out.put(format!("Ui(uiThing).position := ({}, {});", plus(&x, more), one.up()));
                    }
                    place += one.takes();
                }
                if part.by.is_none() {
                    out.put(format!("uiHigh -= {tall};"));
                }
                out.put("uiRow += 1;");
            });
            out.put("end;");
        }
    }

    fn event(&self, out: &mut Out, own: &str, groups: &[Group]) {
        let hears = |part: &Part| part.row.as_ref().is_some_and(|(_, row)| row.iter().any(Part::hears));
        if !self.parts.iter().any(|part| part.hears() || hears(part)) {
            return;
        }
        out.put("on PresentationEventStateChange(uiObject, uiValue) do");
        out.put("begin");
        // what was done is shown at once
        out.put(format!("{own}Next := 0;"));
        for group in groups.iter().filter(|group| group.plain.iter().any(|part| part.hears()) || group.lists.iter().any(|(.., part)| hears(part))) {
            group.shown(out, own, |out| {
                let mut place = 0;
                for part in &group.plain {
                    if part.hears() {
                        out.at = part.line;
                        out.put(format!("if uiObject = {} + {place} then", group.first));
                        out.put("begin");
                        part.heard(out);
                        out.put("end;");
                    }
                    place += part.takes();
                }
                for (name, _, part) in group.lists.iter().filter(|(.., part)| hears(part)) {
                    let Some((each, row)) = &part.row else { continue };
                    let takes: usize = row.iter().map(Part::takes).sum();
                    out.at = part.line;
                    out.put(format!("if uiObject > {name}List and uiObject <= {name}List + {name}Rows * {takes} then"));
                    out.put("begin");
                    out.put(format!("uiPlace := {name}List + 1;"));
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
            });
        }
        out.at = self.line;
        out.put("end;");
    }
}

/// The text without its screens, and what each stands for.
pub(super) fn lay(file: &Path, text: &str) -> Result<(String, Vec<Made>), Error> {
    let mut out = text.to_owned();
    let mut made = Vec::new();
    let mut over: Vec<(String, String)> = Vec::new();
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
        let mut begin = 2;
        let mut fights: Vec<(String, usize)> = Vec::new();
        if low(pieces.get(2)) == "over" {
            if *head != "hud" {
                return wrong(n + 1, format!("only a `hud` lies over a fight; a `{head}` is opened: `{name}.start;`"));
            }
            loop {
                let Some(fight) = pieces.get(begin + 1).and_then(word) else {
                    return wrong(n + 1, format!("say which fights it lies over: `hud {name} over LeadCharge;`"));
                };
                let line = pieces[begin + 1].line;
                // the game shows one at a time: the two would take turns every frame
                if let Some((_, other)) = over.iter().find(|(there, _): &&(String, String)| *there == snake(fight)) {
                    return wrong(line, format!("`{other}` lies over {fight} already, and the game shows one at a time; put what both show into one `hud`"));
                }
                over.push((snake(fight), name.to_owned()));
                fights.push((fight.to_owned(), line));
                begin += 2;
                if !is(pieces.get(begin), ",") {
                    break;
                }
            }
        }
        begin += usize::from(is(pieces.get(begin), ";"));
        let Some(past) = Some(begin).filter(|_| low(pieces.get(begin)) == "begin").and_then(|_| past(&pieces, begin)) else {
            return wrong(n + 1, format!("what is on `{name}` stands between `begin` and `end;` below this"));
        };
        let mut reader = Reader { text, pieces: &pieces, n: begin + 1, end: past - 1, list: false };
        let screen = reader.screen(name.to_owned(), n + 1, *head == "hud")?;
        let (mut written, mut lines) = screen.write();
        for (fight, line) in fights {
            // whatever the game shows meanwhile closes it, so it comes back by itself; the orders come first
            let kept = format!("extend mission {fight};\nbegin\nevery frame when not game.isPresentationActive({name}) and not game.isPresentationActive(presentation.battle) do\n{name}.start;\nend;\n");
            lines.extend(std::iter::repeat_n(line, kept.lines().count()));
            written.push_str(&kept);
        }
        blank(&mut out, start..super::cards::behind(&pieces, past - 1));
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
    fn places_and_widths_are_whole_ones() {
        let made = one("screen Book;\nbegin\n  label 'A' at (rent / 2, 20.4) size rate;\n  label 'B' at (100, 300) size 0.5;\nend;\n");
        for line in ["position := (round(rent / 2), 20);", "size := (round((rate) * 1000), round((rate) * 1000));", "size := (500, 500);"] {
            assert!(made.text.contains(line), "{line}: {}", made.text);
        }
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
    fn a_title_is_a_heading_and_a_bar_may_say_max() {
        let made = |title: &str, bar: &str| one(&format!("screen Book;\nbegin\n  {title}\n  {bar}\nend;\n"));
        assert_eq!(made("title := 'A';", "bar Player.gold min 5 max 100;"), made("heading 'A';", "bar Player.gold from 5 to 100;"));
        assert_eq!(made("heading 'A';", "bar Player.gold to max(5, 9);"), made("heading 'A';", "bar Player.gold max max(5, 9);"));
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
    fn a_hud_stays_over_the_fights_it_names() {
        let made = one("hud Breath over LeadCharge,\n  VillageRaid;\nbegin\n  bar breath from 0 to 100;\nend;\n");
        assert_eq!(made.text.matches("Breath.start;").count(), 2, "{}", made.text);
        assert!(made.text.contains("extend mission VillageRaid;\nbegin\nevery frame when not game.isPresentationActive(Breath)"), "{}", made.text);
        let lines = made.lines.unwrap();
        assert_eq!((lines.len(), lines.last()), (made.text.lines().count(), Some(&2)));
        assert!(!one("hud Breath;\nbegin\n  label 'A';\nend;\n").text.contains("extend"));
        assert!(error("screen Book over LeadCharge;\nbegin\n  label 'A';\nend;\n").contains("only a `hud`"));
        assert!(error("hud A over ;\nbegin\n  label 'A';\nend;\n").contains("which fights"));
        let two = "hud A over LeadCharge;\nbegin\n  label 'A';\nend;\nhud B over LeadCharge;\nbegin\n  label 'B';\nend;\n";
        assert!(error(two).contains("one at a time"));
    }

    #[test]
    fn columns_rows_and_pages_find_their_places() {
        let made = one("screen Book;\nbegin\n  label 'Book';\n  column\n  begin\n    label 'A';\n    label 'B';\n  end;\n  column width 300 left\n  begin\n    row\n    begin\n      label 'C';\n      label 'D';\n    end;\n  end;\n  button 'Done' do\n    close;\nend;\n");
        let places: Vec<&str> = made.text.lines().filter_map(|line| line.strip_prefix("Ui(uiThing).position := ")).collect();
        assert_eq!(places, ["(500, 660);", "(340, 628);", "(340, 596);", "(660, 628);", "(800, 628);", "(500, 546);"], "{}", made.text);
        let made = one("screen Book;\nbegin\n  page 'One'\n  begin\n    label 'A';\n  end;\n  page 'Two'\n  begin\n    label 'A';\n    button 'B' do\n      close;\n  end;\nend;\n");
        assert!(made.text.contains("global.bookTurn := 2;") && made.text.contains("if uiObject = global.bookPageFirst + 1 then"), "{}", made.text);
        assert_eq!(made.lines.unwrap().len(), made.text.lines().count());
    }

    #[test]
    fn everything_that_can_change_is_said_again() {
        let made = one("screen Book;\nbegin\n  label Motto tip '{Player.gold}' color shade at (100, high);\n  checkbox open 'Open {Player.gold}' at (100, 200);\n  image picture at (300, 300);\n  label 'still' at (600, 300);\nend;\n");
        let run = &made.text[made.text.find("on PresentationRun").unwrap()..];
        for wanted in ["Ui(uiThing).text := Motto;", "Ui(uiThing).tooltip := '{Player.gold}';", "Ui(uiThing).color := shade;", "Ui(uiThing).position := (100, round(high));", "Ui(uiThing).text := 'Open {Player.gold}';", "if uiSeen <> global.bookSeen then global.bookAgain := 1;"] {
            assert!(run.contains(wanted), "{wanted}: {run}");
        }
        assert!(!run.contains("still") && !run.contains("(600, 300)"), "{run}");
        assert_eq!(made.lines.unwrap().len(), made.text.lines().count());
    }

    #[test]
    fn a_panel_lies_behind_what_is_on_it() {
        let made = one("screen Book;\nbegin\n  heading 'Book';\n  panel width 400\n  begin\n    label 'Many words' width 200 height 100;\n    button 'Done' do\n      close;\n  end;\nend;\n");
        let at = |text: &str| made.text.find(text).unwrap_or_else(|| panic!("{text}: {}", made.text));
        assert!(at("ui.mesh(WhitePlane)") < at("ui.text('Many words', textStyle.scrollable)"));
        // 652 high at the top, 10 to the words, 6 over them, 100 of them, a button, the edge
        assert!(made.text.contains("Ui(uiThing).position := (400, 536);\nUi(uiThing).areaSize := (200, 100);"), "{}", made.text);
        assert!(made.text.contains("Ui(uiThing).position := (300, 471);\nUi(uiThing).size := (20000, 9050);"), "{}", made.text);
        let made = one("screen Book;\nbegin\n  panel\n  begin\n    label 'A';\n  end;\nend;\n");
        assert!(made.text.contains("global.bookFirst := uiThing - 4;"), "{}", made.text);
    }

    #[test]
    fn what_stands_on_a_panel_is_found_by_its_place() {
        let made = one("screen Book;\nbegin\n  heading 'Book';\n  panel\n  begin\n    label 'A';\n    button 'Done' do\n      close;\n  end;\nend;\n");
        // a heading, five planes and the words stand before the button
        assert!(made.text.contains("if uiObject = global.bookFirst + 7 then"), "{}", made.text);
    }

    #[test]
    fn a_loop_puts_its_parts_where_they_say() {
        let made = one("screen Chess;\nbegin\n  for row := 0 to 7 do\n    for n := 0 to 7 do\n      if (row + n) mod 2 = 0 then\n        button 'x' at (100 + n * 90, 90 * row) do Pick(n);\n  label 'On it.';\nend;\n").text;
        for part in [
            "for row := 0 to 7 do for n := 0 to 7 do\nbegin\nif (row + n) mod 2 = 0 then\n",
            "Ui(uiThing).position := (round(100 + n * 90), uiHigh + round(90 * row));",
            "if uiObject = uiPlace + 0 then\nbegin\nPick(n);\n",
            // behind the loop, so it lies on it
            "global.chessFirst1 := uiThing;",
        ] {
            assert!(made.contains(part), "{part}\n{made}");
        }
        assert!(!made.contains("containerOverlay"), "{made}");
    }

    #[test]
    fn an_if_shows_one_of_two_in_the_same_place() {
        let made = one("screen Mirror;\nbegin\n  if Player.isFemale then\n    label 'A lady.'\n  else\n    label 'A gentleman.';\n  button 'Done' do close;\nend;\n").text;
        assert!(made.contains("if Player.isFemale then Ui(uiThing).display := 1") && made.contains("if not (Player.isFemale) then Ui(uiThing).display := 1"), "{made}");
        let places: Vec<&str> = made.lines().filter(|line| line.starts_with("Ui(uiThing).position")).collect();
        assert_eq!((places[0], places[1] == places[0], places[2] == places[0]), ("Ui(uiThing).position := (500, 660);", true, false), "{made}");
    }

    #[test]
    fn one_of_the_towns_is_chosen() {
        let made = one("screen Which;\nbegin\n  choice home of towns;\nend;\n").text;
        for part in ["Ui(uiThing).addItem('{uiOne3.name}');", "if uiNth = uiValue then home := uiOne3;", "if uiOne3 = home then Ui(uiThing).val := uiNth;"] {
            assert!(made.contains(part), "{part}\n{made}");
        }
    }

    #[test]
    fn a_sorted_list_keeps_its_values() {
        let text = "screen Book;\nbegin\n  list town in towns by town.prosperity empty 'None.' at (100, 100) size (600, 400) do\n    begin\n    label '{town.name}' under 'Town';\n  end;\nend;\n";
        let made = one(text);
        assert!(made.text.contains("bookOrder[uiRows] := town.prosperity;") && made.text.contains("ui.text('None.')"), "{}", made.text);
        assert!(made.text.contains("ui.text('Town')") && made.text.contains("Ui(uiThing).position := (100, 506);"), "{}", made.text);
        assert_eq!(orders(Path::new("a.uw"), text), [("bookOrder".to_owned(), 1)]);
    }

    #[test]
    fn what_covers_a_list_is_told() {
        let list = "  list town in towns at (100, 100) size (600, 400) do\n  begin\n    label '{town.name}';\n  end;\n";
        let on = |more: &str| error(&format!("screen Book;\nbegin\n{list}{more}end;\n"));
        assert!(on("  label 'A' at (200, 200);\n").starts_with("line 7: this `label` stands on the list in line 3"));
        assert!(on(list).starts_with("line 7: this `list` covers the one in line 3"));
        assert!(error("screen Book;\nbegin\n  row\n  begin\n    column\n    begin\n      label 'A';\n    end;\n  end;\nend;\n").contains("cannot stand in a `row`"));
        assert!(error("screen Book;\nbegin\n  column width 600\n  begin\n    label 'A';\n  end;\n  column width 600\n  begin\n    label 'B';\n  end;\nend;\n").contains("do not fit side by side"));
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
        assert!(error("screen Book;\nbegin\n  edit much.gold;\nend;\n").contains("`edit Player.name;`"));
        assert!(error("screen Book;\nbegin\n  label 'A' width 300 at (900, 100);\nend;\n").contains("go off the screen"));
        assert!(error("screen Book;\nbegin\n  button 'A' width 300 do\n    close;\nend;\n").contains("a `button` has no `width`"));
        assert!(error("screen Book;\nbegin\n  choice pick of 'A', '{Player.name}';\nend;\n").starts_with("line 3: the game cannot change what there is to choose"));
    }
}
