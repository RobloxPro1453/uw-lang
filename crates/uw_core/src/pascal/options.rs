//! An option of a menu and an answer in a talk for each of several things: `option for place in towns where … '{place.name}'
//! do …`, `reply for thing in guests '{thing.name}' do …`; and `case` in a talk.
//!
//! A menu of the game has a number of options that never changes. So eight stand there, each only while there is a thing
//! for it, and one more, `More...`, that goes on to the next eight and at the end begins again. The first of them looks
//! for the things when the menu opens. A talk repeats an answer by itself (`repeat_for_100`), which the game does for its
//! own lists of lords and towns.
//!
//! A `case` in a talk is an `if` for each of its lines; what it looks at is worked out once, by the first of them.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::cards::{is, pieces, word, Piece};
use super::front::{Front, Knows, Laid, Reading, Said, Wrong};
use super::inner::renamed;
use super::later::{goes_over, Tail};
use super::quests::{low, one_line, wrong};
use super::token::{camel, snake, Error, Token};

/// So many of them a menu shows at once.
const SHOWN: usize = 8;
/// So many answers a talk offers at most.
const ANSWERS: usize = 100;

/// The lists each file tells, and what they hold: another file goes over them too.
#[derive(Debug, Clone, Default)]
pub struct Options {
    lists: BTreeMap<PathBuf, Vec<(String, String)>>,
}

impl Options {
    pub(super) fn kind(&self, name: &Piece) -> Option<String> {
        let name = snake(word(name)?);
        self.lists.values().flatten().find(|(there, _)| *there == name).map(|(_, kind)| kind.clone())
    }
}

impl Knows for Options {
    fn told_by(&self, file: &Path) -> Vec<Said> {
        self.lists.get(file).into_iter().flatten().map(|(name, kind)| Said { name: name.clone(), all: kind.clone(), elsewhere: true }).collect()
    }
}

pub(super) fn learn(front: &mut Front, reading: &Reading, laid: &Laid) -> Result<(), Error> {
    // `guests: list[20] of Troop;`
    let told = |line: &str| {
        let (name, rest) = line.split_once(':')?;
        let name = name.trim().trim_start_matches("var ").trim();
        let mut words = rest.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).filter(|word| !word.is_empty());
        words.next().filter(|word| ["list", "array"].iter().any(|many| word.eq_ignore_ascii_case(many)))?;
        let kind = words.skip_while(|word| !word.eq_ignore_ascii_case("of")).nth(1)?;
        name.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_').then(|| (snake(name), kind.to_owned()))
    };
    let lists: Vec<_> = laid.text.lines().filter_map(told).collect();
    match lists.is_empty() {
        true => drop(front.options.lists.remove(reading.file)),
        false => drop(front.options.lists.insert(reading.file.to_owned(), lists)),
    }
    Ok(())
}

pub(super) fn lay(front: &Front, file: &Path, laid: &mut Laid) -> Result<(), Wrong> {
    let has = |word: &str| laid.text.lines().any(|line| line.trim_start().get(..word.len()).is_some_and(|front| front.eq_ignore_ascii_case(word)));
    if !["option", "reply", "talk"].iter().any(|word| has(word)) {
        return Ok(());
    }
    let stem: String = file.file_stem().and_then(|stem| stem.to_str()).unwrap_or_default().chars().filter(char::is_ascii_alphanumeric).collect();
    let mut many = 0;
    // one that stands in another is seen once that one is written out
    loop {
        let pieces = pieces(&laid.text, 0, 1);
        let mut taking = Taking { lists: &front.options, text: &laid.text, pieces: &pieces, stem: camel(&snake(&stem), true), many, edits: Vec::new(), tail: Vec::new() };
        let error = taking.items().err();
        let Taking { edits, tail, many: now, .. } = taking;
        if edits.is_empty() || error.is_some() && many > 0 {
            return error.map_or(Ok(()), |error| Err(error.into()));
        }
        many = now;
        let count = laid.text.matches('\n').count();
        let (mut out, mut at) = (String::with_capacity(laid.text.len() * 2), 0);
        for (range, new) in edits {
            // in a text cut short one may begin before the other ends; it is seen the next time
            if range.start < at {
                continue;
            }
            out.push_str(&laid.text[at..range.start]);
            out.push_str(&new);
            // what follows it stays on its line
            let gone = laid.text[range.clone()].matches('\n').count();
            out.push_str(&"\n".repeat(gone.saturating_sub(new.matches('\n').count())));
            at = range.end;
        }
        out.push_str(&laid.text[at..]);
        debug_assert_eq!(out.matches('\n').count(), count);
        let mut behind = Tail::behind(&mut out);
        tail.iter().for_each(|(line, at)| behind.put(line, *at));
        laid.text = out;
        if let Some(error) = error {
            return Err(error.into());
        }
    }
}

struct Taking<'t> {
    lists: &'t Options,
    text: &'t str,
    pieces: &'t [Piece],
    stem: String,
    many: usize,
    edits: Vec<(std::ops::Range<usize>, String)>,
    /// what stands behind the last line, each with the line it comes from
    tail: Vec<(String, usize)>,
}

/// `for place in towns where place.lord = Player '{place.name}' when … do`
struct Each {
    /// the option's own name
    name: Option<String>,
    var: String,
    over: String,
    kind: String,
    fits: Vec<String>,
    said: String,
    line: usize,
    /// the pieces of what it does
    does: std::ops::Range<usize>,
}

impl Taking<'_> {
    fn low(&self, n: usize) -> String {
        low(self.pieces.get(n))
    }

    fn said(&self, from: usize, to: usize) -> String {
        one_line(self.text, &self.pieces[from..to.max(from)])
    }

    /// The piece behind the statement at `n`, with its `;`.
    fn past(&self, n: usize, end: usize) -> usize {
        let (mut depth, mut n) = (0, n);
        while n < end {
            let word = self.low(n);
            match word.as_str() {
                "begin" | "case" | "repeat" => depth += 1,
                "end" | "until" if depth > 0 => depth -= 1,
                "end" => return n,
                _ => {}
            }
            if depth == 0 && is(self.pieces.get(n), ";") {
                return n + 1;
            }
            // `begin … end` with no `;` behind it
            if depth == 0 && word == "end" && !is(self.pieces.get(n + 1), ";") && self.low(n + 1) != "else" {
                return n + 1;
            }
            n += 1;
        }
        end
    }

    fn items(&mut self) -> Result<(), Error> {
        let mut first = None;
        let starts: Vec<usize> = (0..self.pieces.len()).filter(|n| (self.pieces[*n].at.start == 0 || self.text[..self.pieces[*n].at.start].ends_with('\n')) && word(&self.pieces[*n]).is_some() && !matches!(self.low(*n).as_str(), "begin" | "end" | "var")).collect();
        for (n, from) in starts.iter().enumerate() {
            let end = starts.get(n + 1).copied().unwrap_or(self.pieces.len());
            let kind = from + usize::from(self.low(*from) == "extend");
            let done = match self.low(kind).as_str() {
                "menu" => {
                    let menu = self.pieces.get(kind + 1).and_then(word).unwrap_or_default().to_owned();
                    self.menu(&menu, kind + 2, end)
                }
                "talk" => self.talk(kind + 1, end),
                _ => Ok(()),
            };
            first = first.or(done.err());
        }
        first.map_or(Ok(()), Err)
    }

    /// `option for …` or `option Write for …` at `n`.
    fn each(&self, n: usize, end: usize) -> Result<Option<Each>, Error> {
        let named = self.pieces.get(n + 1).and_then(word).filter(|_| self.low(n + 1) != "for");
        // `option 'Go to {place.name}.' for place in towns do`
        let text_first = matches!(self.pieces.get(n + 1).map(|piece| &piece.token), Some(Token::Text(_)));
        let at = n + 1 + usize::from(named.is_some() || text_first);
        if self.low(at) != "for" {
            return Ok(None);
        }
        let line = self.pieces[n].line;
        let Some(var) = self.pieces.get(at + 1).and_then(word).filter(|_| self.low(at + 2) == "in") else {
            return wrong(line, format!("say what it goes over: `{} for place in towns '{{place.name}}' do`", self.low(n)));
        };
        // the parts, each up to the next one
        let mut depth = 0;
        let mut stops = Vec::new();
        for n in at + 3..end {
            let piece = self.pieces.get(n);
            depth += i32::from(is(piece, "(") || is(piece, "[")) - i32::from(is(piece, ")") || is(piece, "]"));
            let word = low(piece);
            let is_text = matches!(piece.map(|piece| &piece.token), Some(Token::Text(_))) && !text_first && !stops.iter().any(|(_, what)| what == "text") && !self.pieces.get(n - 1).is_some_and(|before| matches!(before.token, Token::Sign(_)) && !is(Some(before), ")") && !is(Some(before), "]"));
            if depth == 0 && (is_text || matches!(word.as_str(), "where" | "when" | "do")) {
                stops.push((n, if is_text { "text".to_owned() } else { word.clone() }));
            }
            if depth == 0 && (word == "do" || is(piece, ";")) {
                break;
            }
        }
        let Some((does, _)) = stops.iter().find(|(_, what)| what == "do").cloned() else { return wrong(line, "`do` is missing here") };
        let part = |what: &str| stops.iter().enumerate().filter(|(_, (_, one))| one == what).map(|(n, (at, _))| self.said(at + 1, stops.get(n + 1).map_or(does, |next| next.0))).filter(|part| !part.is_empty()).collect::<Vec<_>>();
        let text = if text_first { Some(n + 1) } else { stops.iter().find(|(_, what)| what == "text").map(|(at, _)| *at) };
        let Some(text) = text else { return wrong(line, format!("say what stands there: `{} for {var} in {} '{{{var}.name}}' do`", self.low(n), self.said(at + 3, stops[0].0))) };
        let Some(kind) = goes_over(self.pieces, at + 3).or_else(|| self.lists.kind(self.pieces.get(at + 3)?)) else {
            return wrong(line, format!("nothing says what `{}` holds: it goes over `towns`, `lords`, `kingdoms`, numbers (`1..5`) or a list of the mod (`guests: list[20] of Troop`)", self.said(at + 3, stops[0].0)));
        };
        Ok(Some(Each {
            name: named.map(str::to_owned),
            var: var.to_owned(),
            over: self.said(at + 3, stops[0].0),
            kind,
            fits: part("where").into_iter().chain(part("when")).collect(),
            said: self.text[self.pieces[text].at.clone()].to_owned(),
            line,
            does: does + 1..self.past(does + 1, end),
        }))
    }

    /// The lines that look for the things. `most`: so many are kept.
    fn finds(&mut self, one: &Each, name: &str, most: usize, pages: bool) -> String {
        let fits = if one.fits.is_empty() { String::new() } else { format!(" where {}", one.fits.iter().map(|fits| format!("({fits})")).collect::<Vec<_>>().join(" and ")) };
        let head = format!("for {} in {}{fits} do", one.var, one.over);
        self.tail.push((format!("var {name}Found: list[{most}] of {};{}", one.kind, if pages { format!(" {name}From, {name}All: integer;") } else { String::new() }), one.line));
        if pages {
            format!("{name}All := 0; {head} inc({name}All); if {name}From >= {name}All then {name}From := 0; {name}Found.clear; {name}All := 0; {head} begin inc({name}All); if {name}All > {name}From then if {name}Found.count < {most} then {name}Found.add({}); end;", one.var)
        } else {
            format!("{name}Found.clear; {head} if {name}Found.count < {most} then {name}Found.add({});", one.var)
        }
    }

    /// The pieces of what it does, without the `begin` and the `end;` around them.
    fn inside(&self, does: &std::ops::Range<usize>) -> std::ops::Range<usize> {
        let end = does.end - usize::from(is(self.pieces.get(does.end - 1), ";"));
        if self.low(does.start) == "begin" && super::cards::past_end(self.pieces, does.start).is_some_and(|past| past >= end) { does.start + 1..end - 1 } else { does.start..end }
    }

    /// Its code, each line on the line it comes from.
    fn body(&mut self, one: &Each, head: &str) {
        let does = self.inside(&one.does);
        if does.is_empty() {
            return self.tail.push((format!("{head} end;"), one.line));
        }
        let (from, to) = (self.pieces[does.start].at.start, self.pieces[does.end - 1].at.end);
        let line = self.pieces[does.start].line;
        self.tail.push((head.to_owned(), one.line));
        let mut lines: Vec<String> = self.text[from..to].lines().map(str::to_owned).collect();
        if let Some(last) = lines.last_mut().filter(|last| !last.trim_end().ends_with(';')) {
            last.push(';');
        }
        self.tail.extend(lines.into_iter().enumerate().map(|(n, text)| (text, line + n)));
        self.tail.push(("end;".to_owned(), line + self.text[from..to].matches('\n').count()));
    }

    fn menu(&mut self, menu: &str, from: usize, end: usize) -> Result<(), Error> {
        let mut n = from;
        while n < end {
            if self.low(n) != "option" || is(self.pieces.get(n.wrapping_sub(1)), ".") {
                n += 1;
                continue;
            }
            let Some(one) = self.each(n, end)? else {
                n += 1;
                continue;
            };
            self.many += 1;
            let name = format!("{}{}Each{}", self.stem, camel(&snake(menu), true), self.many);
            let finds = self.finds(&one, &name, SHOWN, true);
            self.tail.push((format!("function {name}Any: boolean; begin {finds} result := {name}Found.count > 0; end;"), one.line));
            self.body(&one, &format!("procedure {name}Do({}: {}); begin", one.var, one.kind));
            let option = one.name.clone().map_or(format!("{name}Pick"), |name| camel(&snake(&name), true));
            let mut new = String::new();
            for place in 1..=SHOWN {
                let when = if place == 1 { format!("{name}Any") } else { format!("{name}Found.count >= {place}") };
                let said = renamed(&one.said, &snake(&one.var), &format!("{name}Found[{place}]"));
                new.push_str(&format!("option {option}{place} {said} when {when} do {name}Do({name}Found[{place}]); "));
            }
            new.push_str(&format!("option {option}More 'More...' when {name}All > {SHOWN} do begin {name}From := {name}From + {SHOWN}; {menu}.jump; end;"));
            let range = self.pieces[n].at.start..self.pieces[one.does.end - 1].at.end;
            n = one.does.end;
            self.edits.push((range, new));
        }
        Ok(())
    }

    fn talk(&mut self, from: usize, end: usize) -> Result<(), Error> {
        let mut n = from;
        while n < end {
            match self.low(n).as_str() {
                "reply" => {
                    let Some(one) = self.each(n, end)? else {
                        n += 1;
                        continue;
                    };
                    self.many += 1;
                    let name = format!("{}Each{}", self.stem, self.many);
                    let finds = self.finds(&one, &name, ANSWERS, false);
                    self.tail.push((format!("var {name}One: {};", one.kind), one.line));
                    self.tail.push((format!("function {name}Is(nth: integer): boolean; begin if nth = 0 then begin {finds} end; if nth < {name}Found.count then {name}One := {name}Found[nth + 1]; result := nth < {name}Found.count; end;"), one.line));
                    self.tail.push((format!("procedure {name}Take(nth: integer); begin {name}One := {name}Found[nth + 1]; end;"), one.line));
                    let new = |text: &str| renamed(text, &snake(&one.var), &format!("{name}One"));
                    let does = self.inside(&one.does);
                    if does.is_empty() {
                        return wrong(one.line, "what is said to this answer is missing after `do`");
                    }
                    let start = self.pieces[does.start].at.start;
                    let head = format!("reply {} [repeatFor_100] when {name}Is(game.repeatObject) do ", new(&one.said));
                    let lines = self.text[self.pieces[n].at.start..start].matches('\n').count();
                    let to = self.pieces[does.end - 1].at.end;
                    let body = new(&self.text[start..to]);
                    // the `end;` stays on its line
                    let below = "\n".repeat(self.text[to..self.pieces[one.does.end - 1].at.end].matches('\n').count());
                    let body = format!("begin {name}Take(game.repeatObject); {body}{}{below} end;", if body.ends_with(';') { "" } else { ";" });
                    let range = self.pieces[n].at.start..self.pieces[one.does.end - 1].at.end;
                    n = one.does.end;
                    self.edits.push((range, format!("{head}{}{body}", "\n".repeat(lines))));
                }
                "case" => n = self.case(n, end)?,
                _ => n += 1,
            }
        }
        Ok(())
    }

    /// `case Random(3) of 0: say 'Move on.'; else say 'A cold night.'; end;` as an `if` for each.
    fn case(&mut self, n: usize, end: usize) -> Result<usize, Error> {
        let Some(of) = (n..end).find(|n| self.low(*n) == "of") else { return Ok(n + 1) };
        let past = super::cards::past_end(self.pieces, n).unwrap_or(end).min(end);
        // only one that says something; in the code of a line it is the language's own
        if !(of..past).any(|n| matches!(self.low(n).as_str(), "say" | "reply" | "goto" | "close")) {
            return Ok(past);
        }
        let arm = |n: usize| self.low(n + usize::from(self.low(n) == "begin"));
        let first = (of..past).find(|n| is(self.pieces.get(*n), ":")).map_or_else(String::new, |colon| arm(colon + 1));
        if first == "say" && !(of..past).any(|n| self.low(n) == "else") {
            return wrong(self.pieces[n].line, "say what is said when none of these fits: `else say '…';` behind the last one");
        }
        self.many += 1;
        let (line, name) = (self.pieces[n].line, format!("{}Case{}", self.stem, self.many));
        self.tail.push((format!("var {name}Is: integer;"), line));
        self.tail.push((format!("function {name}Look: integer; begin {name}Is := {}; result := {name}Is; end;", self.said(n + 1, of)), line));
        let cut = |this: &Self, from: usize, to: usize| this.pieces[from].at.start..this.pieces[to - 1].at.end;
        self.edits.push((cut(self, n, of + 1), String::new()));
        let (mut at, mut first) = (of + 1, true);
        while at < past && self.low(at) != "end" {
            if is(self.pieces.get(at), ";") {
                at += 1;
                continue;
            }
            if self.low(at) == "else" {
                // what stands behind it is one block
                let last = past - 1;
                self.edits.push((cut(self, at, at + 1), if first { "begin".to_owned() } else { "else begin".to_owned() }));
                let last = (last.saturating_sub(1)..past).find(|n| self.low(*n) == "end").unwrap_or(last);
                return self.ends(last, past, "end");
            }
            let mut depth = 0;
            let colon = (at..past).find(|n| {
                let piece = self.pieces.get(*n);
                depth += i32::from(is(piece, "(")) - i32::from(is(piece, ")"));
                depth == 0 && is(piece, ":")
            });
            let Some(colon) = colon else { return wrong(self.pieces[at].line, "a line of a `case` begins with its value: `1: say 'Yes?';`") };
            // only the first question works it out
            let mut asked = if first { format!("{name}Look") } else { format!("{name}Is") };
            let mut fits = Vec::new();
            for one in values(self.text, &self.pieces[at..colon]) {
                let looked = std::mem::replace(&mut asked, format!("{name}Is"));
                fits.push(match one {
                    (from, Some(to)) => format!("({looked} >= {from} and {name}Is <= {to})"),
                    (one, None) => format!("{looked} = {one}"),
                });
            }
            let block = self.low(colon + 1) == "begin";
            self.edits.push((cut(self, at, colon + 1), format!("{}if {} then{}", if first { "" } else { "else " }, fits.join(" or "), if block { "" } else { " begin" })));
            let next = self.past(colon + 1, past);
            if block {
                // it has its own `begin` and `end`
                if is(self.pieces.get(next - 1), ";") {
                    self.edits.push((self.pieces[next - 1].at.clone(), String::new()));
                }
                (at, first) = (next, false);
                continue;
            }
            // its `;` would end the `if`
            let stop = next - usize::from(is(self.pieces.get(next - 1), ";"));
            self.edits.push((self.pieces[stop - 1].at.end..self.pieces[next - 1].at.end, "; end".to_owned()));
            (at, first) = (next, false);
        }
        self.ends(at, past, "")
    }

    /// The `end` of a `case`, which ends the last `else` or nothing.
    fn ends(&mut self, at: usize, past: usize, new: &str) -> Result<usize, Error> {
        if let Some(piece) = self.pieces.get(at) {
            self.edits.push((piece.at.clone(), new.to_owned()));
        }
        Ok(past)
    }
}

/// The values in front of the `:` of a line of a `case`: `1, 5..9`.
fn values(text: &str, pieces: &[Piece]) -> Vec<(String, Option<String>)> {
    let mut depth = 0;
    let parts = pieces.split(|piece| {
        depth += i32::from(is(Some(piece), "(")) - i32::from(is(Some(piece), ")"));
        depth == 0 && is(Some(piece), ",")
    });
    let one = |part: &[Piece]| match part.iter().position(|piece| is(Some(piece), "..")) {
        Some(n) => (one_line(text, &part[..n]), Some(one_line(text, &part[n + 1..]))),
        None => (one_line(text, part), None),
    };
    parts.filter(|part| !part.is_empty()).map(one).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn laid(text: &str) -> String {
        let mut laid = Laid { text: text.to_owned(), ..Laid::default() };
        match lay(&Front::default(), Path::new("a.uw"), &mut laid) {
            Ok(()) => laid.text,
            Err(wrong) => format!("line {}: {}", wrong.error.line, wrong.error.message),
        }
    }

    #[test]
    fn a_menu_offers_eight_and_more() {
        let laid = laid("extend menu Camp;\nbegin\n  option for place in towns where place.lord = Player 'To {place.name}.' do\n    Ride(place);\n  option 'x' do Q;\nend;\n");
        let lines: Vec<&str> = laid.lines().collect();
        assert!(lines[2].contains("option ACampEach1Pick1 'To {ACampEach1Found[1].name}.' when ACampEach1Any do ACampEach1Do(ACampEach1Found[1]); option"), "{laid}");
        assert_eq!((lines[3], lines[4]), ("", "  option 'x' do Q;"));
        assert!(laid.contains("for place in towns where (place.lord = Player) do inc("), "{laid}");
        assert!(laid.contains("//{at 3}\nprocedure ACampEach1Do(place: Party); begin\nRide(place);\n"), "{laid}");
    }

    #[test]
    fn a_talk_repeats_an_answer() {
        let laid = laid("talk t;\nbegin\n  reply for place in towns 'Tell me of {place.name}.' do\n    say '{place.name} is far.';\nend;\n");
        assert_eq!(laid.lines().nth(2), Some("  reply 'Tell me of {AEach1One.name}.' [repeatFor_100] when AEach1Is(game.repeatObject) do "), "{laid}");
        assert_eq!(laid.lines().nth(3), Some("begin AEach1Take(game.repeatObject); say '{AEach1One.name} is far.'; end;"), "{laid}");
    }

    #[test]
    fn a_case_in_a_talk_is_an_if_for_each() {
        let laid = laid("talk t;\nbegin\n  case Random(3) of\n    0: say 'a';\n    1, 2..4: say 'b';\n  else\n    say 'c';\n  end;\nend;\n");
        let lines: Vec<&str> = laid.lines().map(str::trim).collect();
        assert_eq!(&lines[2..8], ["", "if ACase1Look = 0 then begin say 'a'; end", "else if ACase1Is = 1 or (ACase1Is >= 2 and ACase1Is <= 4) then begin say 'b'; end", "else begin", "say 'c';", "end;"], "{laid}");
    }

    #[test]
    fn what_it_goes_over_has_to_be_known() {
        for (text, part) in [
            ("menu M;\nbegin\n  option for one in things '{one.name}' do Q;\nend;\n", "nothing says what `things` holds"),
            ("menu M;\nbegin\n  option for one in towns do Q;\nend;\n", "say what stands there"),
            ("menu M;\nbegin\n  option for towns '{one.name}' do Q;\nend;\n", "say what it goes over"),
        ] {
            let said = laid(text);
            assert!(said.starts_with("line 3: ") && said.contains(part), "{said}");
        }
    }
}
