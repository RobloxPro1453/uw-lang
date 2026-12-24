//! A quest of the modder's own that lives: `quest CarryLetter; begin name := …; days := 10; reward := 200; on finish do …;
//! end;`. It becomes the game's record and the procedures that start and end it, tied to the kit's own `start_quest`,
//! `end_quest` and `fail_quest`, so what stands under `on` happens however the quest is ended. `CarryLetter.start`,
//! `.finish`, `.fail`, `.note` and `.daysLeft` are the words for it ([`said`]).
//!
//! The record stays at the end of the game's list, so a saved game still fits; the game counts no days there, and the
//! quest does it itself.

use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use super::cards::{blank, is, pieces, word, Made, Piece};
use super::token::{camel, snake, Error, Token};
use super::Things;

/// The line of the made text that tells [`Things`] of the quest.
pub(super) const LIVES: &str = "//{quest} ";
/// What stands in a quest of the modder's own: the word, what it is, and how an editor writes it.
pub const HOLDS: [(&str, &str, &str); 10] = [
    ("name", "what the quest book calls it", "name := '$0';"),
    ("description", "what the quest book says of it", "description := '$0';"),
    ("days", "how long there is time for it", "days := ${1:10};"),
    ("reward", "denars for finishing it", "reward := ${1:200};"),
    ("experience", "experience for finishing it", "experience := ${1:50};"),
    ("giver", "who gives it, when `start` does not say", "giver := ${1:KingHarlaus};"),
    ("on start", "when it begins", "on start do\n  $0"),
    ("on finish", "when it is done, however that came", "on finish do\n  $0"),
    ("on fail", "when it failed or its days are over", "on fail do\n  $0"),
    ("every", "again and again while it runs", "every ${1:1 day} do\n  $0"),
];
/// What stands behind the dot of such a quest.
pub const DOES: [(&str, &str, &str); 6] = [
    ("start", "writes it into the quest book; who gives it may stand between brackets", "start"),
    ("finish", "ends it and pays the reward", "finish"),
    ("fail", "ends it without the reward", "fail"),
    ("note", "a line in the quest book; `note(2, '…')` is a second one, up to 4", "note('$0')"),
    ("active", "is it in the quest book now?", "active"),
    ("daysLeft", "the days that are left for it", "daysLeft"),
];
const EVENTS: [&str; 3] = ["start", "finish", "fail"];
/// The game's own words for what is shown in a quest's text begin here; Native uses these for its quests.
const FIRST_TEXT: usize = 13;
const MOST_TEXTS: usize = 6;

/// Lines of the modder's file, each with its number.
pub(super) type Lines = Vec<(String, usize)>;

#[derive(Default)]
struct Quest {
    name: String,
    head: String,
    line: usize,
    fields: BTreeMap<String, (String, usize)>,
    /// what else the record says, as it is written
    more: Lines,
    on: BTreeMap<String, (Lines, usize)>,
    every: Vec<(String, Option<String>, Lines, usize)>,
}

pub(super) fn low(piece: Option<&Piece>) -> String {
    piece.and_then(word).map(str::to_ascii_lowercase).unwrap_or_default()
}

pub(super) fn wrong<T>(line: usize, message: impl Into<String>) -> Result<T, Error> {
    Err(Error { line, message: message.into() })
}

/// The piece behind the statement that begins at `n`, its `;` too. `var` may stand before its `begin`.
pub(super) fn statement_end(pieces: &[Piece], mut n: usize, last: usize) -> usize {
    if low(pieces.get(n)) == "var" {
        while n < last && low(pieces.get(n)) != "begin" {
            n += 1;
        }
    }
    let mut depth = 0;
    while n < last {
        match low(pieces.get(n)).as_str() {
            "begin" | "case" | "repeat" => depth += 1,
            "end" | "until" => depth -= 1,
            _ => {}
        }
        if depth <= 0 && is(pieces.get(n), ";") && low(pieces.get(n + 1)) != "else" {
            return n + 1;
        }
        n += 1;
    }
    last
}

/// The text of some pieces, line by line.
pub(super) fn lines(text: &str, pieces: &[Piece]) -> Lines {
    let (Some(first), Some(last)) = (pieces.first(), pieces.last()) else { return Vec::new() };
    text[first.at.start..last.at.end].lines().enumerate().map(|(n, line)| (line.to_owned(), first.line + n)).collect()
}

pub(super) fn one_line(text: &str, pieces: &[Piece]) -> String {
    let mut out = String::new();
    for (n, piece) in pieces.iter().enumerate() {
        if n > 0 && pieces[n - 1].at.end < piece.at.start {
            out.push(' ');
        }
        out.push_str(&text[piece.at.clone()]);
    }
    out
}

fn read(text: &str, pieces: &[Piece], begin: usize, end: usize, are: &dyn Fn(&str) -> Option<String>, quest: &mut Quest) -> Result<(), Error> {
    let name = quest.name.clone();
    let mut n = begin;
    while n < end {
        let (first, line) = (low(pieces.get(n)), pieces[n].line);
        if is(pieces.get(n), ";") {
            n += 1;
            continue;
        }
        if first == "on" {
            let event = low(pieces.get(n + 1));
            if !EVENTS.contains(&event.as_str()) {
                return wrong(line, format!("a quest has `on start do`, `on finish do` and `on fail do`, not `on {event}`; what happens as time goes by is `every 1 day do`"));
            }
            if low(pieces.get(n + 2)) != "do" {
                return wrong(line, format!("`do` is missing: `on {event} do`"));
            }
            if let Some((_, before)) = quest.on.get(&event) {
                return wrong(line, format!("`on {event} do` stands in line {before} already; put this there too"));
            }
            let past = statement_end(pieces, n + 3, end);
            if past == n + 3 {
                return wrong(line, format!("what happens is missing after `on {event} do`"));
            }
            quest.on.insert(event, (lines(text, &pieces[n + 3..past]), line));
            n = past;
        } else if first == "every" {
            let Some(does) = (n..end).find(|at| low(pieces.get(*at)) == "do") else { return wrong(line, "`do` is missing: `every 1 day do`") };
            let when = (n..does).find(|at| low(pieces.get(*at)) == "when");
            let past = statement_end(pieces, does + 1, end);
            quest.every.push((one_line(text, &pieces[n..when.unwrap_or(does)]), when.map(|when| one_line(text, &pieces[when + 1..does])), lines(text, &pieces[does + 1..past]), line));
            n = past;
        } else if !first.is_empty() && is(pieces.get(n + 1), ":=") {
            let past = statement_end(pieces, n, end);
            let field = match snake(word(&pieces[n]).unwrap_or_default()).as_str() {
                "expiration_days" => "days".to_owned(),
                "gold_reward" => "reward".to_owned(),
                "xp_reward" => "experience".to_owned(),
                other => other.to_owned(),
            };
            // the next line begins before this one ends
            let mut depth = 0i32;
            let next = (n + 2..past).find(|at| {
                let outside = depth == 0;
                depth += i32::from(["(", "["].iter().any(|sign| is(pieces.get(*at), sign))) - i32::from([")", "]"].iter().any(|sign| is(pieces.get(*at), sign)));
                outside && *at > n + 2 && pieces[*at].line > pieces[at - 1].line && (matches!(low(pieces.get(*at)).as_str(), "on" | "every") || is(pieces.get(at + 1), ":="))
            });
            if let Some(next) = next {
                return wrong(pieces[next - 1].line, "`;` is missing at the end of this line");
            }
            let value = one_line(text, &pieces[n + 2..past]).trim_end_matches(';').to_owned();
            match field.as_str() {
                field if HOLDS.iter().any(|(word, ..)| *word == field) => {
                    let number = matches!(field, "days" | "reward" | "experience");
                    if number && value.starts_with(['\'', '"']) {
                        return wrong(line, format!("`{field}` is a number: `{field} := 10;`"));
                    }
                    // the name of a thing, alone
                    let thing = pieces.get(n + 2).and_then(word).filter(|_| value.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'));
                    if let Some((name, is)) = thing.and_then(|name| Some((name, are(&snake(name))?))) {
                        let is = is.replace('_', " ");
                        match field {
                            "name" | "description" => return wrong(line, format!("`{field}` is a text, which stands between quotes: `'{name}'`")),
                            "giver" if is != "troop" => return wrong(line, format!("`giver` is a troop, and `{name}` is a {is}")),
                            "giver" => {}
                            _ => return wrong(line, format!("`{field}` is a number, and `{name}` is a {is}: `{field} := 10;`")),
                        }
                    }
                    let bare = value.contains(' ') && value.starts_with(|c: char| c.is_ascii_alphabetic()) && value.chars().all(|c| c.is_ascii_alphanumeric() || c == ' ');
                    if matches!(field, "name" | "description") && (bare || value.starts_with(|c: char| c.is_ascii_digit())) {
                        return wrong(line, format!("`{field}` is a text, which stands between quotes: `'{value}'`"));
                    }
                    if field == "days" && value.parse::<i64>().is_ok_and(|days| days < 1) {
                        return wrong(line, "a quest lasts at least one day; leave `days` out when there is no hurry");
                    }
                    if let Some((_, before)) = quest.fields.insert(field.to_owned(), (value, line)) {
                        return wrong(line, format!("`{field}` is said twice, in line {before} too"));
                    }
                }
                _ => {
                    if field == "group" {
                        quest.fields.insert(field, (value, line));
                    }
                    quest.more.extend(lines(text, &pieces[n..past]));
                }
            }
            n = past;
        } else {
            let there = &text[pieces[n].at.clone()];
            return wrong(line, format!("`{there}` cannot stand in a quest; it holds `name`, `description`, `days`, `reward`, `experience`, `giver`, `on start do`, `on finish do`, `on fail do` and `every 1 day do`"));
        }
    }
    if !quest.fields.contains_key("name") && !quest.head.contains(" like ") {
        return wrong(quest.line, format!("`{name}` needs the words the quest book shows: `name := 'Carry a letter';`"));
    }
    let counted = quest.fields.get("days").map(|(_, line)| ("days", *line)).or(quest.on.get("fail").map(|(_, line)| ("on fail do", *line)));
    if let (Some((_, line)), Some((what, _))) = (quest.fields.get("group"), counted) {
        return wrong(*line, format!("leave `group` out: in one of its groups the game looks after the quest itself, and `{what}` would not hold"));
    }
    Ok(())
}

/// Whether `{…}` is one of the game's own marks: `{s13}`, `{reg5}`, `{!}`, `{sir/madam}`, `{playername}`.
fn games_own(inside: &str) -> bool {
    let register = |head: &str| inside.strip_prefix(head).is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()));
    inside == "!" || inside == "playername" || inside.contains('/') || register("s") || register("reg")
}

/// `'To {letterTo.name}'` as `'To {s13}'`; what each of them stands for goes to `out`.
fn text_with(text: &str, out: &mut Vec<String>) -> String {
    let (mut new, mut rest) = (String::new(), text);
    while let Some(open) = rest.find('{') {
        let Some(len) = rest[open..].find('}') else { break };
        let inside = &rest[open + 1..open + len];
        new.push_str(&rest[..open]);
        if games_own(inside) {
            new.push_str(&rest[open..=open + len]);
        } else {
            let at = out.iter().position(|one| one == inside).unwrap_or_else(|| {
                out.push(inside.to_owned());
                out.len() - 1
            });
            new.push_str(&format!("{{s{}}}", FIRST_TEXT + at));
        }
        rest = &rest[open + len + 1..];
    }
    new + rest
}

pub(super) struct Out {
    text: String,
    lines: Vec<usize>,
    /// the modder's line that what is put now comes from
    pub(super) at: usize,
}

impl Out {
    pub(super) fn new(at: usize) -> Self {
        Out { text: String::new(), lines: Vec::new(), at }
    }

    pub(super) fn done(self) -> (String, Vec<usize>) {
        (self.text, self.lines)
    }

    pub(super) fn put(&mut self, line: impl AsRef<str>) {
        for line in line.as_ref().lines() {
            self.text.push_str(line);
            self.text.push('\n');
            self.lines.push(self.at);
        }
    }

    pub(super) fn says(&mut self, lines: &Lines) {
        let at = self.at;
        for (n, (line, from)) in lines.iter().enumerate() {
            self.at = *from;
            self.put(if n + 1 == lines.len() && !line.ends_with(';') { format!("{line};") } else if line.is_empty() { " ".into() } else { line.clone() });
        }
        self.at = at;
    }

    /// `procedure …; begin … end;`, or with the modder's own `var` before `begin`.
    pub(super) fn does(&mut self, head: &str, lines: &Lines) {
        self.put(head);
        let own = lines.first().is_some_and(|(line, _)| {
            let first = line.split(|c: char| !c.is_ascii_alphanumeric()).next().unwrap_or_default();
            first.eq_ignore_ascii_case("begin") || first.eq_ignore_ascii_case("var")
        });
        if own {
            self.says(lines);
        } else {
            self.put("begin");
            self.says(lines);
            self.put("end;");
        }
    }
}

impl Quest {
    fn field(&self, name: &str) -> Option<&str> {
        self.fields.get(name).map(|(value, _)| value.as_str())
    }

    fn at(&self, name: &str) -> usize {
        self.fields.get(name).map_or(self.line, |(_, line)| *line)
    }

    fn write(&self) -> Result<(String, Vec<usize>), Error> {
        let name = &self.name;
        let own = camel(&snake(name), true);
        let global = format!("global.{}", camel(&snake(name), false));
        let mut shown = Vec::new();
        let title = self.field("name").map(|text| text_with(text, &mut shown));
        let about = self.field("description").or(self.field("name")).map(|text| text_with(text, &mut shown));
        if shown.len() > MOST_TEXTS {
            return wrong(self.at("description"), format!("the name and the description of a quest can show {MOST_TEXTS} values together; here are {}", shown.len()));
        }
        let mut out = Out::new(self.line);
        out.put(format!("{LIVES}{}", snake(name)));
        out.put(&self.head);
        out.put("begin");
        for (field, value) in [("name", &title), ("description", &about)] {
            if let Some(value) = value {
                out.at = self.at(field);
                out.put(format!("{field} := {value};"));
            }
        }
        out.says(&self.more);
        out.at = self.line;
        out.put("end;");

        out.put(format!("procedure {own}QuestText;\nbegin"));
        out.at = self.at("description");
        for (n, value) in shown.iter().enumerate() {
            out.put(format!("s{} := '{{{value}}}';", FIRST_TEXT + n));
        }
        out.put(format!("{name}.setupText;"));
        if let Some(about) = &about {
            out.put(format!("s2 := {about};"));
        }
        out.at = self.line;
        out.put("end;");

        // started twice, it goes on as it was
        out.put(format!("procedure {own}QuestStart(questGiver);\nvar\n  questFrom: Troop;\nbegin\nif not {name}.active then\nbegin\nquestFrom := questGiver;"));
        out.at = self.at("giver");
        out.put(format!("if questGiver < 0 then questFrom := {};", self.field("giver").unwrap_or("Player")));
        out.at = self.at("days");
        if let Some(days) = self.field("days") {
            out.put(format!("{name}.expirationDays := {days};"));
        }
        out.at = self.line;
        out.put(format!("{own}QuestText;\nscript.startQuest({name}, questFrom);"));
        if self.field("giver").is_none() {
            // nobody gave it: the book says so of nobody
            out.put(format!("if questGiver < 0 then\nbegin\ntext.clear(s1);\n{name}.addNoteFromStringReg(1, s1, 0);\nend;"));
        }
        out.put("end;\nend;");

        let counts = self.field("group").is_none();
        let days_note = format!("{name}.addNoteFromStringReg(7, 'Days left: {{{name}.expirationDays}}.', 0);");
        for (event, (lines, line)) in &self.on {
            out.at = *line;
            out.does(&format!("procedure {own}QuestOn{};", camel(event, true)), lines);
        }
        out.at = self.line;
        out.put(format!("procedure {own}QuestBegun;\nbegin\n{global}Runs := 1;\n{global}Until := 0;"));
        if self.on.contains_key("start") {
            out.put(format!("{own}QuestOnStart;"));
        }
        // what it does at its start may be told in its text
        out.put(format!("if {name}.active then\nbegin\n{own}QuestText;\n{name}.addNoteFromStringReg(2, s2, 0);"));
        if counts {
            out.put(format!("if {name}.expirationDays > 0 then\nbegin\n{global}Until := game.currentHours + {name}.expirationDays * 24;\n{days_note}\nend;"));
        }
        out.put("end;\nend;");
        out.put(format!("extend procedure StartQuest;\nbegin\nif questNo = {name} then {own}QuestBegun;\nend;"));

        out.put(format!("procedure {own}QuestFinish;\nbegin\nif {name}.active then\nbegin\n{global}Runs := 1;\nscript.endQuest({name});\nend;\nend;"));
        out.put(format!("procedure {own}QuestDone;\nbegin\n{global}Runs := 0;\n{name}.expirationDays := 0;"));
        out.at = self.at("reward");
        if let Some(reward) = self.field("reward") {
            out.put(format!("inc(Player.gold, {reward});"));
        }
        out.at = self.at("experience");
        if let Some(experience) = self.field("experience") {
            out.put(format!("Player.addXp({experience});"));
        }
        out.at = self.line;
        if self.on.contains_key("finish") {
            out.put(format!("{own}QuestOnFinish;"));
        }
        out.put("end;");
        // one that failed is no longer running here
        out.put(format!("extend procedure EndQuest;\nbegin\nif questNo = {name} and {global}Runs = 1 then {own}QuestDone;\nend;"));

        out.put(format!("procedure {own}QuestFail;\nbegin\nif {name}.active then script.failQuest({name});\nend;"));
        out.put(format!("procedure {own}QuestLost;\nbegin\n{global}Runs := 0;\n{name}.expirationDays := 0;\nscript.endQuest({name});"));
        if self.on.contains_key("fail") {
            out.put(format!("{own}QuestOnFail;"));
        }
        out.put(format!("end;\nextend procedure FailQuest;\nbegin\nif questNo = {name} then {own}QuestLost;\nend;"));

        if counts {
            // the game says itself that a quest failed; why, only where the modder does not
            let ran_out = if self.on.contains_key("fail") { String::new() } else { format!("message('You ran out of time: {{{name}.name}}', red);\n") };
            // a game saved while the quest was a plain record has none of the two
            out.put(format!(
                "every 1 hour when {name}.active do\nvar\n  questLeft: integer;\nbegin\n{global}Runs := 1;\nif {global}Until = 0 and {name}.expirationDays > 0 then\n{global}Until := game.currentHours + {name}.expirationDays * 24;\nif {global}Until > 0 then\nbegin\nquestLeft := {global}Until - game.currentHours;\nif questLeft <= 0 then\nbegin\n{own}QuestText;\n{ran_out}{own}QuestFail;\nend\nelse\nbegin\nquestLeft := (questLeft + 23) div 24;\nif questLeft <> {name}.expirationDays then\nbegin\n{name}.expirationDays := questLeft;\n{days_note}\nend;\nend;\nend;\nend;"
            ));
        }
        for (every, when, lines, line) in &self.every {
            out.at = *line;
            let more = when.as_ref().map(|when| format!(" and ({when})")).unwrap_or_default();
            out.does(&format!("{every} when {name}.active{more} do"), lines);
        }
        Ok(out.done())
    }
}

/// The text without the modder's own quests, and what each stands for. `theirs`: the names the game has; `are`: what
/// kind of thing a name is.
pub(super) fn lay(file: &Path, text: &str, theirs: &HashSet<String>, are: &dyn Fn(&str) -> Option<String>) -> Result<(String, Vec<Made>), Error> {
    let mut out = text.to_owned();
    let mut made = Vec::new();
    let mut at = 0;
    for (n, line) in text.split_inclusive('\n').enumerate() {
        let start = at;
        at += line.len();
        if !line.get(..6).is_some_and(|head| head.eq_ignore_ascii_case("quest ")) {
            continue;
        }
        let pieces = pieces(text, start, n + 1);
        let Some(name) = pieces.get(1).and_then(word) else { continue };
        let Some(begin) = (2..pieces.len().min(6)).find(|at| low(pieces.get(*at)) == "begin") else { continue };
        let mut depth = 0;
        let past = (begin..pieces.len()).find(|at| {
            match low(pieces.get(*at)).as_str() {
                // `on begin do` is told of when it is read
                "begin" if low(pieces.get(at - 1)) == "on" => {}
                "begin" | "case" => depth += 1,
                "end" => depth -= 1,
                _ => {}
            }
            depth == 0
        });
        let Some(last) = past else { continue };
        let lives = (begin..last).find(|at| {
            matches!(low(pieces.get(*at)).as_str(), "on" | "every") || is(pieces.get(at + 1), ":=") && matches!(low(pieces.get(*at)).as_str(), "days" | "reward" | "experience" | "giver")
        });
        let known = theirs.contains(&snake(name));
        match lives {
            Some(lives) if known => {
                return wrong(pieces[lives].line, format!("`{name}` is one of the game's own quests, which the game starts and ends itself; this can only stand in a quest of your own"));
            }
            None if known || theirs.is_empty() => continue,
            _ => {}
        }
        let mut quest = Quest { name: name.to_owned(), head: format!("{};", one_line(text, &pieces[..begin]).trim_end_matches(';')), line: n + 1, ..Quest::default() };
        read(text, &pieces, begin + 1, last, are, &mut quest)?;
        let (written, lines) = quest.write()?;
        blank(&mut out, start..super::cards::behind(&pieces, last));
        made.push(Made { card: format!("quest {name}"), used: n + 1, text: written, from: file.to_path_buf(), from_line: 1, lines: Some(lines), kind: String::new(), name: name.to_owned(), says: BTreeMap::new() });
    }
    Ok((out, made))
}

/// `CarryLetter.start(giver)`, `.finish`, `.fail`, `.note('…')`, `.daysLeft` as what they stand for.
pub(super) fn said(tokens: Vec<(usize, Token)>, things: &Things) -> Result<Vec<(usize, Token)>, Error> {
    if things.quests.is_empty() {
        return Ok(tokens);
    }
    let sign = |n: usize, sign: &str| matches!(tokens.get(n), Some((_, Token::Sign(said))) if *said == sign);
    let mut out: Vec<(usize, Token)> = Vec::with_capacity(tokens.len());
    let mut n = 0;
    while n < tokens.len() {
        let (line, token) = &tokens[n];
        let quest = match token {
            Token::Word(name) if sign(n + 1, ".") && (n == 0 || !sign(n - 1, ".") || matches!(tokens.get(n.wrapping_sub(2)), Some((_, Token::Word(head))) if head == "quest")) => Some(name).filter(|name| things.quests.contains(&snake(name))),
            _ => None,
        };
        let (Some(name), Some((_, Token::Word(what)))) = (quest, tokens.get(n + 2)) else {
            out.push(tokens[n].clone());
            n += 1;
            continue;
        };
        // `quest.CarryLetter.start`
        let behind = n > 0 && sign(n - 1, ".");
        let called = sign(n + 3, "(");
        let mut close = n + 3;
        let mut depth = 0;
        while called && close < tokens.len() {
            depth += i32::from(sign(close, "(")) - i32::from(sign(close, ")"));
            if depth == 0 {
                break;
            }
            close += 1;
        }
        let empty = !called || close == n + 4;
        let own = camel(&snake(name), true);
        let word = |word: String| (*line, Token::Word(word));
        let mut call = |last: &str, given: &[(usize, Token)]| {
            if behind {
                out.truncate(out.len() - 2);
            }
            out.extend([word(format!("{own}Quest{last}")), (*line, Token::Sign("("))]);
            out.extend(given.iter().cloned());
            out.push((*line, Token::Sign(")")));
        };
        match snake(what).as_str() {
            "start" => {
                let none = [(*line, Token::Number("-1".into()))];
                call("Start", if empty { &none } else { &tokens[n + 4..close] });
            }
            what @ ("finish" | "fail" | "end_quest" | "fail_quest") => {
                if !empty {
                    return wrong(*line, format!("`{name}.{}` takes nothing between brackets", camel(what, false)));
                }
                call(if matches!(what, "finish" | "end_quest") { "Finish" } else { "Fail" }, &[]);
            }
            "note" => {
                if empty {
                    return wrong(*line, format!("say what the quest book shows: `{name}.note('Two of five are found.');`"));
                }
                let numbered = sign(n + 5, ",");
                let place = match &tokens[n + 4].1 {
                    Token::Number(number) if numbered => number.parse::<i64>().ok().filter(|number| (1..=4).contains(number)),
                    _ if numbered => None,
                    _ => Some(1),
                };
                let Some(place) = place else { return wrong(*line, format!("a quest has four notes, 1 to 4: `{name}.note(2, 'The bridge is out.');`")) };
                out.extend([tokens[n].clone(), (*line, Token::Sign(".")), word("addNoteFromStringReg".into()), (*line, Token::Sign("(")), (*line, Token::Number((place + 2).to_string())), (*line, Token::Sign(","))]);
                out.extend(tokens[if numbered { n + 6 } else { n + 4 }..close].iter().cloned());
                out.extend([(*line, Token::Sign(",")), (*line, Token::Number("0".into())), (*line, Token::Sign(")"))]);
            }
            other => {
                let other = match other {
                    "days_left" => "expirationDays",
                    "giver" => "giverTroop",
                    _ => what,
                };
                out.extend([tokens[n].clone(), tokens[n + 1].clone(), (tokens[n + 2].0, Token::Word(other.to_owned()))]);
                n += 3;
                continue;
            }
        }
        n = if called { close + 1 } else { n + 3 };
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game() -> HashSet<String> {
        HashSet::from(["deliver_message".to_owned()])
    }

    fn are(name: &str) -> Option<String> {
        [("praven", "party"), ("ymira", "troop")].iter().find(|(one, _)| *one == name).map(|(_, is)| (*is).to_owned())
    }

    fn quest(inner: &str) -> Result<Made, String> {
        lay(Path::new("a.uw"), &format!("quest Letter;\nbegin\n{inner}\nend;\n"), &game(), &are).map(|(_, mut made)| made.remove(0)).map_err(|e| e.to_string())
    }

    #[test]
    fn a_value_of_the_wrong_kind_is_told() {
        for (line, wanted) in [
            ("description := Praven;", "line 4: `description` is a text, which stands between quotes: `'Praven'`"),
            ("description := Find the ring;", "line 4: `description` is a text, which stands between quotes: `'Find the ring'`"),
            ("reward := Ymira;", "line 4: `reward` is a number, and `Ymira` is a troop: `reward := 10;`"),
            ("days := Praven;", "line 4: `days` is a number, and `Praven` is a party: `days := 10;`"),
            ("giver := Praven;", "line 4: `giver` is a troop, and `Praven` is a party"),
            ("reward := 5\n  on start do A;", "line 4: `;` is missing at the end of this line"),
            ("on begin do A;", "line 4: a quest has `on start do`"),
        ] {
            let said = quest(&format!("  name := 'A';\n  {line}")).unwrap_err();
            assert!(said.starts_with(wanted), "{line}: {said}");
        }
        assert!(quest("  name := 'A';\n  giver := Ymira;\n  reward := prize;").is_ok());
        assert!(quest("  name := 'A';\n  reward := Prize(\n    amount := 20);").map_or_else(|said| !said.contains("`;` is missing"), |_| true));
    }

    #[test]
    fn a_quest_is_a_record_and_what_happens_to_it() {
        let made = quest("  name := 'A letter to {goal.name}';\n  days := 10;\n  reward := pay * 2;\n  on fail do\n  var\n    n: integer;\n  begin\n    n := 1;\n  end;\n  every 2 days when pay > 3 do\n    Look;").unwrap();
        for line in ["name := 'A letter to {s13}';", "s13 := '{goal.name}';", "Letter.expirationDays := 10;", "inc(Player.gold, pay * 2);", "every 2 days when Letter.active and (pay > 3) do", "extend procedure EndQuest;"] {
            assert!(made.text.contains(line), "{line}\n{}", made.text);
        }
        assert!(made.text.contains("procedure LetterQuestOnFail;\n  var\n    n: integer;\n  begin".replace("\n  var", "\nvar").as_str()), "{}", made.text);
        // who says what `on fail` says needs no second line for it
        assert!(!made.text.contains("ran out of time"));
        assert!(quest("  name := 'A';\n  days := 10;").unwrap().text.contains("ran out of time"));
        // each line is the modder's own
        let at = made.text.lines().position(|line| line.trim() == "n := 1;").unwrap();
        assert_eq!((made.line(at + 1), made.text.lines().count()), (10, made.lines.as_ref().unwrap().len()));
        // the game's own stay as they are, and so does everything when nobody knows them
        let theirs = "quest DeliverMessage;\nbegin\n  name := 'Deliver Message to {s13}';\nend;\n";
        assert_eq!(lay(Path::new("a.uw"), theirs, &game(), &are).unwrap(), (theirs.to_owned(), Vec::new()));
    }

    #[test]
    fn what_an_editor_writes_is_a_quest() {
        // `${1:10}` as `10`, `$0` as something to do or a text
        let plain = |snippet: &str| {
            let mut out = snippet.replace("'$0'", "'A'").replace("$0", "Look;");
            while let Some(open) = out.find("${") {
                let close = open + out[open..].find('}').unwrap();
                let said = out[open..close].split_once(':').unwrap().1.to_owned();
                out.replace_range(open..=close, &said);
            }
            out
        };
        let whole: String = HOLDS.iter().map(|(_, _, snippet)| format!("  {}\n", plain(snippet))).collect();
        let made = quest(&whole).unwrap();
        for line in ["Letter.expirationDays := 10;", "inc(Player.gold, 200);", "Player.addXp(50);", "procedure LetterQuestOnFail;", "every 1 day when Letter.active do"] {
            assert!(made.text.contains(line), "{line}\n{}", made.text);
        }
        let mut things = Things::default();
        things.add_pascal(&made.text, &str::to_owned);
        for (word, _, snippet) in DOES {
            let tokens = ["Letter", ".", word].map(|said| (1, if said == "." { Token::Sign(".") } else { Token::Word(said.to_owned()) })).to_vec();
            if word != "note" {
                let said = said(tokens, &things).unwrap();
                assert!(matches!(&said[0].1, Token::Word(head) if head.starts_with("Letter")), "{word}: {said:?}");
                assert_eq!(said.len() == 3 && said[2].1 == Token::Word(word.to_owned()), word == "active", "{word}: {said:?}");
            } else {
                assert!(said(tokens, &things).is_err() && snippet.starts_with("note('"));
            }
        }
    }

    #[test]
    fn what_is_wrong_in_a_quest_is_said() {
        let error = |inner: &str| quest(inner).unwrap_err();
        let name = "  name := 'A';\n";
        assert_eq!(error("  days := 3;"), "line 1: `Letter` needs the words the quest book shows: `name := 'Carry a letter';`");
        assert!(error(&format!("{name}  on finished do\n    Look;")).starts_with("line 4: a quest has `on start do`, `on finish do` and `on fail do`, not `on finished`"));
        assert!(error(&format!("{name}  days := 'ten';")).contains("`days` is a number"));
        assert!(error(&format!("{name}  days := 0;")).contains("at least one day"));
        assert!(error(&format!("{name}  days := 5;\n  group := AllQuests;")).starts_with("line 5: leave `group` out"));
        assert!(error(&format!("{name}  on fail do\n    A;\n  on fail do\n    B;")).starts_with("line 6: `on fail do` stands in line 4 already"));
        assert!(error(&format!("{name}  name := 'B';")).contains("`name` is said twice, in line 3 too"));
        assert!(error(&format!("{name}  if a = 1 then\n    B;")).starts_with("line 4: `if` cannot stand in a quest"));
        let theirs = lay(Path::new("a.uw"), "quest DeliverMessage;\nbegin\n  days := 5;\nend;\n", &game(), &are).unwrap_err().to_string();
        assert!(theirs.starts_with("line 3: `DeliverMessage` is one of the game's own quests"), "{theirs}");
    }

    #[test]
    fn the_words_for_a_quest() {
        let mut things = Things::default();
        things.add("quest", "letter");
        things.add_pascal("//{quest} letter\n", &str::to_owned);
        let of = |line: &str| super::super::read(&format!("procedure X;\nbegin\n  {line}\nend;\n"), &things).map(|text| text.lines().nth(2).unwrap_or_default().trim().replace(" (", "(")).map_err(|e| e.to_string());
        assert_eq!(of("Letter.start(KingHarlaus);").unwrap(), "letter_quest_start(king_harlaus)");
        assert_eq!(of("Letter.start;").unwrap(), "letter_quest_start(-1)");
        assert_eq!(of("Letter.finish;").unwrap(), "letter_quest_finish()");
        assert_eq!(of("Letter.note('{Letter.daysLeft} left');").unwrap(), "quest.letter.add_note_from_string_reg(3, \"{quest.letter.expiration_days} left\", 0)");
        assert!(of("Letter.note(2, 'B');").unwrap().starts_with("quest.letter.add_note_from_string_reg(4,"));
        assert!(of("Letter.note;").unwrap_err().contains("say what the quest book shows"));
        assert!(of("Letter.note(7, 'B');").unwrap_err().contains("four notes, 1 to 4"));
        assert!(of("Letter.finish(100);").unwrap_err().contains("takes nothing between brackets"));
    }
}
