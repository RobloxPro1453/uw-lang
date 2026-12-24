//! Looking past a mistake for the next one: what is wrong is taken out of the text or put right in it, every line stays
//! where it is, and what only follows from it is told of by nobody.

use std::ops::Range;

use uw_core::pascal::snake;

use super::code::{Code, Kind, Token};
use super::mend::{self, Edit};

/// What always reads, in place of what does not.
const HOLDS: &str = "1 = 1";
const NOTHING: &str = "begin end";

/// A piece of the text between two `;`, or the first line of a block: `if … then`, `option … do`, `procedure …;`.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Part {
    from: usize,
    /// behind its last token: the `;`, `then` or `do` that ends it is one of it
    to: usize,
    sort: Sort,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Sort {
    /// the first line of a card or a procedure
    First,
    /// ends in `then`, `do` or `of`, or is what stands behind `until`
    Head,
    Plain,
}

/// Something whose own telling is wrong, or stood in a line that was: nothing is known of it.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Gone {
    pub name: String,
    /// a parameter or an answer: only wrong where this procedure is said, too
    pub of: Option<String>,
    /// the lines it is known in, from 0; the whole mod when `None`
    pub lines: Option<Range<usize>>,
    /// what it is is known, only not that it has a value
    pub unset: bool,
    /// the line that tells it, which has its own mistake to tell
    pub told: Option<usize>,
}

impl Gone {
    pub fn everywhere(name: &str) -> Gone {
        Gone { name: snake(name), of: None, lines: None, unset: false, told: None }
    }
}

/// Does this word begin a card, a procedure or something else that stands by itself, when it is the first of its line?
fn stands_alone(code: &Code, n: usize) -> bool {
    let word = code.word(n);
    if matches!(word.as_str(), "procedure" | "function" | "extend" | "var" | "const" | "type" | "record" | "card" | "every" | "on" | "remove" | "override") {
        return true;
    }
    let is_code = matches!(word.as_str(), "" | "if" | "for" | "while" | "return" | "goto" | "option" | "say" | "reply" | "repeat" | "case" | "not" | "with" | "list" | "begin" | "end" | "else" | "until" | "do" | "then" | "attempt" | "operations" | "when" | "close" | "require");
    // `menu Camp;`
    !is_code && !code.word(n + 1).is_empty() && !matches!(code.word(n + 1).as_str(), "end" | "else" | "until" | "do" | "then" | "div" | "mod" | "and" | "or" | "in")
}

/// The first and the last token (behind it) of the thing at this token. Lines of code at the edge belong to the one above.
fn whole(code: &Code, token: usize) -> Range<usize> {
    // the variables of a procedure or a talk belong to it
    let belongs = |from: usize| {
        let mut above = code.items.iter().rev().map(|item| item.from).filter(|other| *other < from && stands_alone(code, *other));
        code.word(from) == "var" && above.next().is_some_and(|head| matches!(code.word(head + usize::from(matches!(code.word(head).as_str(), "extend" | "override"))).as_str(), "procedure" | "function" | "talk") && !(head..from).any(|n| code.word(n) == "begin"))
    };
    let starts = || code.items.iter().map(|item| item.from).filter(|from| *from == 0 || stands_alone(code, *from) && !belongs(*from));
    let from = starts().take_while(|from| *from <= token).last().unwrap_or(0);
    from..starts().find(|next| *next > token).unwrap_or(code.tokens.len())
}

fn first_in(code: &Code, line: usize) -> usize {
    code.tokens.partition_point(|token| token.line < line)
}

/// How far in the line of a token begins.
fn indent(code: &Code, token: usize) -> usize {
    code.place(code.tokens[first_in(code, code.tokens[token].line)].start).1
}

/// An `end` that is missing.
#[derive(Debug, PartialEq)]
pub(super) struct Unclosed {
    /// the last line of what it is missing in, from 0
    pub line: usize,
    pub message: String,
    /// where it belongs, as far as the lines show
    pub at: usize,
    pub indent: usize,
}

/// The first `begin` nobody ends in the thing that a line is in. How far in the lines stand says which one it is.
fn unclosed_in(code: &Code, item: Range<usize>) -> Option<Unclosed> {
    // `on begin do` names what happens
    let opens = |n: usize| matches!(code.word(n).as_str(), "begin" | "case") && (n == 0 || !code.is(n - 1, ".") && code.word(n - 1) != "on");
    let ends = |n: usize| code.word(n) == "end" && (n == 0 || !code.is(n - 1, "."));
    // `record Town; … end;`
    let record = matches!(code.word(item.start).as_str(), "record");
    let (open, end) = (item.clone().filter(|n| opens(*n)).count(), item.clone().filter(|n| ends(*n)).count());
    if record || open <= end {
        return None;
    }
    let mut stack: Vec<usize> = Vec::new();
    let mut found = None;
    for n in item.clone() {
        if opens(n) {
            stack.push(n);
        } else if ends(n) {
            let here = indent(code, n);
            let first = first_in(code, code.tokens[n].line) == n;
            // it is meant for one further out
            if first && stack.len() > 1 && stack.last().is_some_and(|top| indent(code, *top) > here) && stack.iter().any(|open| indent(code, *open) <= here) {
                found = stack.last().copied();
                break;
            }
            stack.pop();
        }
    }
    let begin = found.or(stack.last().copied())?;
    let into = indent(code, begin);
    // up to the first line that stands no further in
    let alone = code.tokens[begin].line;
    let behind = (begin + 1..item.end).find(|n| {
        let line = code.tokens[*n].line;
        line > alone && first_in(code, line) == *n && code.place(code.tokens[*n].start).1 <= into && stack.first() != Some(&begin)
    });
    let last = behind.unwrap_or(item.end) - 1;
    let message = format!("`end` is missing for the `{}` in line {}", code.word(begin), alone + 1);
    Some(Unclosed { line: code.tokens[item.end - 1].line, message, at: code.tokens[last].end, indent: into })
}

/// Is an `end` missing in the thing a line is in, or, when the reader ran on, in the one before it?
pub(super) fn unclosed(code: &Code, line: usize) -> Option<Unclosed> {
    let at = first_in(code, line).min(code.tokens.len().checked_sub(1)?);
    let item = whole(code, at);
    unclosed_in(code, item.clone()).or_else(|| unclosed_in(code, whole(code, item.start.checked_sub(1)?)))
}

/// The word the thing in a line begins with, and the line it stands in.
pub(super) fn kind_of(code: &Code, line: usize) -> Option<(usize, String)> {
    let item = whole(code, first_in(code, line).min(code.tokens.len().checked_sub(1)?));
    Some((code.tokens[item.start].line, code.word(item.start))).filter(|(_, kind)| !kind.is_empty())
}

/// The line the unknown name of a message stands in, when it is not the one that is said: a line further down in the same
/// thing, or its first one.
pub(super) fn line_of(code: &Code, line: usize, message: &str) -> Option<usize> {
    if !is_unknown(message) || mend::place_of(code, line, message).is_some() {
        return None;
    }
    let item = whole(code, first_in(code, line).min(code.tokens.len().checked_sub(1)?));
    let head = code.tokens[item.start].line;
    let last = code.tokens[item.end - 1].line;
    (line + 1..=last).chain(Some(head)).find(|line| mend::place_of(code, *line, message).is_some())
}

/// The text without a piece; every line and every place behind it stays where it is.
fn without(text: &str, from: usize, to: usize) -> String {
    let gone: String = text[from..to].bytes().map(|b| if b == b'\n' { '\n' } else { ' ' }).collect();
    format!("{}{gone}{}", &text[..from], &text[to..])
}

/// Another piece in its place, with as many lines.
fn instead(text: &str, from: usize, to: usize, new: &str) -> String {
    let lines = "\n".repeat(text[from..to].matches('\n').count());
    format!("{}{new}{lines}{}", &text[..from], &text[to..])
}

fn parts(code: &Code, item: Range<usize>) -> Vec<Part> {
    let mut out = Vec::new();
    let (mut from, mut depth) = (item.start, 0i32);
    let mut first = !matches!(code.word(item.start).as_str(), "var");
    for n in item.clone() {
        let word = code.word(n);
        let ends = depth == 0 && matches!(word.as_str(), "begin" | "end" | "else" | "repeat" | "until" | "var");
        // a word that never stands in a bracket: one is not closed
        if ends || matches!(word.as_str(), "begin" | "end") {
            depth = 0;
            if n > from {
                out.push(Part { from, to: n, sort: if first { Sort::First } else { Sort::Plain } });
                first = false;
            }
            from = if word == "until" { n } else { n + 1 };
            continue;
        }
        depth += i32::from(code.is(n, "(") || code.is(n, "[")) - i32::from(code.is(n, ")") || code.is(n, "]"));
        let head = depth <= 0 && (matches!(word.as_str(), "then" | "do") || word == "of" && code.word(from) == "case");
        if head || depth <= 0 && code.is(n, ";") {
            depth = 0;
            // a `;` alone is what stands behind an `end`
            if head || n > from {
                let sort = if first { Sort::First } else if head || code.word(from) == "until" { Sort::Head } else { Sort::Plain };
                out.push(Part { from, to: n + 1, sort });
                first = false;
            }
            from = n + 1;
        }
    }
    if from < item.end {
        out.push(Part { from, to: item.end, sort: if first { Sort::First } else { Sort::Plain } });
    }
    out
}

/// The words of a piece, those shown in its texts too: which of them, and whether a `.` stands before it.
fn words(code: &Code, tokens: Range<usize>) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    for n in tokens {
        let Some(token) = code.tokens.get(n) else { break };
        match token.kind {
            Kind::Word => out.push((code.word(n), n > 0 && code.is(n - 1, "."))),
            Kind::Text => shown(code, *token, &mut out),
            _ => {}
        }
    }
    out
}

fn shown(code: &Code, text: Token, out: &mut Vec<(String, bool)>) {
    for part in code.text[text.start..text.end].split('{').skip(1) {
        let inside = part.split(['}', '?']).next().unwrap_or_default();
        let mut dot = false;
        for token in super::code::tokens(inside, 0, 0) {
            let said = &inside[token.start..token.end];
            if token.kind == Kind::Word {
                out.push((snake(said), dot));
            }
            dot = said == ".";
        }
    }
}

/// The parts of a message between backticks that are a name, as the compiler has it.
fn names_of(message: &str) -> Vec<String> {
    let message = message.split("; did you mean").next().unwrap_or(message);
    message.split('`').skip(1).step_by(2).map(|said| snake(said.trim_matches(['.', '{', '}']).split(['(', ' ']).next().unwrap_or_default())).filter(|name| !name.is_empty()).collect()
}

/// Is nothing known under the name the message is about?
fn is_unknown(message: &str) -> bool {
    ["nothing is called", "there is no ", "there is nobody ", "nothing leads to ", "this line does nothing"].iter().any(|said| message.contains(said))
}

/// Is this no mistake of its own, but one that is there because nothing is known of what is `gone`? `stopped`: it is the
/// way the line is written that is wrong.
pub(super) fn follows(code: &Code, line: usize, message: &str, stopped: bool, gone: &[Gone]) -> bool {
    // a name that stands twice is wrong in both places
    if message.contains("there is already ") {
        return false;
    }
    let near = gone.iter().filter(|one| one.told != Some(line) && one.lines.as_ref().is_none_or(|lines| lines.contains(&line)));
    let near: Vec<&Gone> = near.collect();
    if near.is_empty() {
        return false;
    }
    let names = names_of(message);
    let here = first_in(code, line)..first_in(code, line + 1);
    let said = words(code, here);
    let is_here = |name: &str| said.iter().any(|(word, _)| word == name);
    let unset = ["nothing is called", "has no value yet", "a value, so there is nothing to show"].iter().any(|said| message.contains(said));
    for one in near.iter().filter(|one| names.contains(&one.name)) {
        let of = one.of.as_ref().is_none_or(|of| names.contains(of) || is_here(of));
        if of && (!one.unset || unset && names.first() == Some(&one.name)) {
            return true;
        }
    }
    // how many values something takes is known by its first line
    if message.contains("` takes ") && message.contains(", and here ") && message.contains(" given") {
        return false;
    }
    // `{F(3)}` where nobody knows what `F` answers with
    let near: Vec<&Gone> = near.into_iter().filter(|one| !one.unset && one.of.is_none() && is_here(&one.name)).collect();
    if stopped || near.is_empty() {
        return false;
    }
    let is_gone = |name: &str| near.iter().any(|one| one.name == name);
    let about = names.get(usize::from(message.contains("` has no `"))).or(names.first());
    // another name nobody knows is a mistake whatever stands beside it
    let own = about.is_some_and(|about| {
        !is_gone(about)
            && said.iter().position(|(word, _)| word == about).is_some_and(|at| {
                let member = message.contains("` has no `");
                let root = (0..at).rev().find(|n| !said[*n].1);
                (is_unknown(message) || member) && !(said[at].1 && root.is_some_and(|root| said[root..at].iter().any(|(word, _)| is_gone(word))))
            })
    });
    !own
}

/// The kind a mistake calls nothing, where the part tells with it: `goal: Twon`.
fn unknown_kind(code: &Code, part: Part, message: &str) -> Option<usize> {
    let name = message.strip_prefix("nothing is a").and_then(|rest| rest.split('`').nth(1)).map(snake)?;
    (part.from + 1..part.to).find(|n| code.word(*n) == name && (code.is(n - 1, ":") || code.word(n - 1) == "of"))
}

/// What a part gives a name or a value. `inside`: the lines a name of its own is known in.
fn given(code: &Code, part: Part, inside: &Range<usize>, all: &mut Vec<Gone>) {
    let mut put = |n: usize, unset: bool| {
        let name = code.word(n);
        if !name.is_empty() {
            all.push(Gone { lines: Some(inside.clone()), unset, ..Gone::everywhere(&name) });
        }
    };
    // `for place in twns do`
    if code.word(part.from) == "for" {
        put(part.from + 1 + usize::from(code.word(part.from + 1) == "var"), false);
        return;
    }
    let told = (part.from..part.to).find(|n| code.is(*n, ":") || code.is(*n, ":="));
    match told {
        // `best, worst: list of Town;` tells two
        Some(told) if code.is(told, ":") => (part.from..told).for_each(|n| put(n, false)),
        // `Player.gold := 5` gives no name a value
        Some(told) if told == part.from + 1 => put(part.from, false),
        _ => {}
    }
    // `Halves(9, rest)` may give `rest` one
    for n in part.from + 1..part.to.saturating_sub(1) {
        if (code.is(n - 1, "(") || code.is(n - 1, ",")) && (code.is(n + 1, ")") || code.is(n + 1, ",")) && code.said(n).starts_with(char::is_lowercase) {
            put(n, true);
        }
    }
}

/// The names an event or a procedure is handed: `on agentKilled(dead, killer) do`.
fn handed(code: &Code, part: Part, inside: &Range<usize>, all: &mut Vec<Gone>) {
    for n in (part.from + 1..part.to).filter(|n| !code.word(*n).is_empty() && [",", ")", ":", ";"].iter().any(|sign| code.is(n + 1, sign))) {
        all.push(Gone { lines: Some(inside.clone()), ..Gone::everywhere(&code.word(n)) });
    }
}

/// What the text is when a mistake is looked past, or `None` when nothing in it can go. What is not known any more is
/// added to `gone`.
pub(super) fn look(code: &Code, line: usize, message: &str, stopped: bool, gone: &mut Vec<Gone>) -> Option<String> {
    let text = &code.text;
    let on = first_in(code, line)..first_in(code, line + 1);
    if on.is_empty() {
        return None;
    }
    let item = whole(code, on.start);
    let lines = code.tokens[item.start].line..code.tokens.get(item.end).map_or(usize::MAX, |next| next.line);
    let place = |n: usize| code.tokens[n].start;
    let behind = |n: usize| code.tokens[n - 1].end;
    // an `end` too many
    if stopped && message.starts_with("this `end` closes nothing") {
        let end = on.clone().rev().find(|n| code.word(*n) == "end")?;
        return Some(without(text, place(end), behind(end + 1 + usize::from(code.is(end + 1, ";")))));
    }
    // `procdure Pay;`
    if message.contains(" is no kind of record; did you mean") {
        let near = message.split("did you mean `").nth(1)?.split('`').next()?;
        return Some(instead(text, place(item.start), behind(item.start + 1), near));
    }
    // a `var` that stands where there can be none: `screen Bank; var sum: integer; begin`
    if stopped && on.contains(&item.start) && message.contains("stands between `begin` and `end;`") && code.word(item.end) == "var" {
        let var = item.end;
        let begin = (var..code.tokens.len()).find(|n| code.word(*n) == "begin")?;
        let names = (var..begin).filter(|n| code.is(n + 1, ":") || code.is(n + 1, ",")).map(|n| Gone::everywhere(&code.word(n)));
        gone.extend(names);
        return Some(without(text, place(var), behind(begin)));
    }
    let all = parts(code, item.clone());
    let there = |part: &&Part| part.from < on.end && part.to > on.start;
    // the one with the word the message is about, else the first
    let word = mend::place_of(code, line, message);
    let named = word.and_then(|at| all.iter().filter(there).find(|part| place(part.from) <= at && at < behind(part.to)));
    // `on afterMissionStart do foo();`: what it does may have a mistake of its own
    let named = named.or_else(|| all.iter().filter(there).find(|part| code.word(part.from) == "on" && message.contains("nobody would hear of `on ")));
    let mut order: Vec<&Part> = named.into_iter().collect();
    order.extend(all.iter().filter(there).filter(|part| Some(*part) != named));
    // a line that can go is better than the first line of a block
    if named.is_none() {
        order.sort_by_key(|part| (part.sort != Sort::Plain, part.from));
    }
    order.iter().find_map(|part| past(code, **part, &item, &lines, &all, message, gone)).or_else(|| {
        // nothing of it can be read
        let (from, to) = (place(item.start), behind(item.end));
        let named = (item.start + 1..item.end).take(2).map(|n| code.word(n)).find(|word| !word.is_empty() && word != "procedure" && word != "function");
        let new = stopped.then(|| without(text, from, to)).filter(|new| new != text)?;
        gone.extend(named.filter(|_| !matches!(code.word(item.start).as_str(), "extend" | "override" | "remove")).map(|name| Gone { told: Some(line), ..Gone::everywhere(&name) }));
        Some(new)
    })
}

/// The text with one part of it looked past.
fn past(code: &Code, part: Part, item: &Range<usize>, lines: &Range<usize>, all: &[Part], message: &str, gone: &mut Vec<Gone>) -> Option<String> {
    let text = &code.text;
    let place = |n: usize| code.tokens[n].start;
    let behind = |n: usize| code.tokens[n - 1].end;
    let first = code.word(part.from);
    // a kind nobody knows: what is told with it is there, and nothing is known of it
    if let Some(kind) = unknown_kind(code, part, message) {
        let colon = (part.from..kind).rev().find(|n| code.is(*n, ":"))?;
        let line = code.tokens[kind].line;
        let whole_mod = matches!(code.word(item.start).as_str(), "var" | "record");
        let procedure = Some(code.word(item.start + 1)).filter(|_| part.sort == Sort::First);
        let mut n = colon;
        while n > part.from && !code.word(n - 1).is_empty() {
            n -= 1;
            gone.push(Gone { lines: (!whole_mod).then(|| lines.clone()), told: whole_mod.then_some(line), ..Gone::everywhere(&code.word(n)) });
            gone.extend(procedure.iter().map(|name| Gone { of: Some(name.clone()), told: Some(line), ..Gone::everywhere(&code.word(n)) }));
            n -= usize::from(n > part.from && code.is(n - 1, ","));
        }
        // what a function answers with
        if part.sort == Sort::First && (code.is(colon - 1, ")") || colon == part.from + 2) {
            gone.push(Gone { told: Some(line), ..Gone::everywhere(&code.word(item.start + 1)) });
        }
        return Some(instead(text, place(kind), behind(kind + 1), "integer"));
    }
    match part.sort {
        // `troop Bob like Nobody;`
        Sort::First if message.contains(" to be like") => {
            let like = (part.from..part.to).find(|n| code.word(*n) == "like").filter(|like| like + 1 < part.to)?;
            let near = message.split("did you mean `").nth(1)?.split('`').next()?;
            Some(instead(text, place(like + 1), behind(like + 2), near)).filter(|new| new != text)
        }
        Sort::First => match first.as_str() {
            // `talk start with Nobody;`
            "talk" => {
                let with = (part.from..part.to).find(|n| code.word(*n) == "with").filter(|with| with + 1 < part.to)?;
                let end = part.to - usize::from(code.is(part.to - 1, ";"));
                Some(instead(text, place(with + 1), behind(end), "Player")).filter(|new| new != text)
            }
            "every" => {
                let when = (part.from..part.to).find(|n| code.word(*n) == "when");
                let (from, to, new) = when.map_or((place(part.from), behind(part.to), "every 1 hour do"), |when| (place(when), behind(part.to - 1), ""));
                Some(instead(text, from, to, new)).filter(|new| new != text)
            }
            "on" => {
                handed(code, part, lines, gone);
                Some(instead(text, place(part.from), behind(part.to), "every 1 hour do"))
            }
            "extend" | "override" | "remove" => {
                let name = code.tokens.get(part.from + 2).filter(|_| part.from + 2 < part.to)?;
                let near = message.split("did you mean `").nth(1)?.split('`').next()?;
                Some(instead(text, name.start, name.end, near)).filter(|new| new != text)
            }
            _ => None,
        },
        Sort::Head => {
            let (from, to) = (part.from + 1, part.to - 1);
            if to <= from {
                return None;
            }
            let new = match first.as_str() {
                "if" | "while" | "until" if text[place(from)..behind(to)] != *HOLDS => instead(text, place(from), behind(to), HOLDS),
                "case" => instead(text, place(from), behind(to), "1"),
                "for" if code.is(from + 1, ":=") => instead(text, place(from + 2), behind(to), "1 to 2"),
                // how many times does not matter, only that what stands inside is read
                "for" => {
                    given(code, part, lines, gone);
                    instead(text, place(part.from), behind(part.to), &format!("if {HOLDS} then"))
                }
                "option" | "reply" | "say" | "every" | "on" => match (from..to).find(|n| code.word(*n) == "when") {
                    Some(when) => without(text, place(when), behind(to)),
                    None if first == "every" => instead(text, place(from), behind(to), "1 second"),
                    None if first != "on" => said_anew(code, from, to)?,
                    None => {
                        handed(code, part, lines, gone);
                        let every = if code.word(item.start) == "quest" { "every 1 day do" } else { "every 1 second do" };
                        instead(text, place(part.from), behind(part.to), every)
                    }
                },
                // `with Player do`: a word that holds nothing
                _ => instead(text, place(part.from), behind(part.to), &format!("if {HOLDS} then")),
            };
            Some(new).filter(|new| new != text)
        }
        Sort::Plain => {
            let end = part.to - usize::from(code.is(part.to - 1, ";"));
            if end <= part.from {
                return None;
            }
            // `say 'Hi {Player.gld}';`: without it there would be no talk
            if matches!(first.as_str(), "say" | "reply" | "option") {
                return said_anew(code, part.from + 1, end).filter(|new| new != text);
            }
            // one that stands where no other can: the lines in it are read all the same
            if matches!(first.as_str(), "procedure" | "function") {
                // above the `begin` it is where it belongs
                if !(item.start..part.from).any(|n| code.word(n) == "begin") {
                    return None;
                }
                let begin = (part.to..item.end).find(|n| code.word(*n) == "begin")?;
                handed(code, part, lines, gone);
                (part.to..begin).filter(|n| code.is(n + 1, ":") || code.is(n + 1, ",")).for_each(|n| gone.push(Gone { lines: Some(lines.clone()), ..Gone::everywhere(&code.word(n)) }));
                gone.push(Gone { told: Some(code.tokens[part.from].line), ..Gone::everywhere(&code.word(part.from + 1)) });
                return Some(instead(text, place(part.from), behind(begin), &format!("if {HOLDS} then")));
            }
            let value = (part.from..end).find(|n| code.is(*n, ":="));
            let told = (part.from..end).find(|n| code.is(*n, ":"));
            // `n: integer := foo();` tells of `n` all the same
            if let (Some(told), Some(value)) = (told, value)
                && told < value
                && !is_label(code, part.from, item)
            {
                return Some(without(text, place(value), behind(end)));
            }
            // a card without its name would lack it
            if let Some(value) = value.filter(|_| message.contains("` is a text, which stands between quotes")) {
                return Some(instead(text, place(value + 1), behind(end), "'uw'")).filter(|new| new != text);
            }
            let mut names = Vec::new();
            given(code, part, lines, &mut names);
            // what it is was told in a line of its own
            let is_told = |name: &str| all.iter().any(|other| *other != part && (other.from..other.to).any(|n| code.word(n) == name && (code.is(n + 1, ":") || code.is(n + 1, ",") && other.sort == Sort::Plain && (n + 1..other.to).any(|n| code.is(n, ":")))));
            names.iter_mut().filter(|one| is_told(&one.name)).for_each(|one| one.unset = true);
            let top = matches!(code.word(item.start).as_str(), "var" | "record" | "const");
            // `score;`, of which nobody says what it is
            if top && end == part.from + 1 {
                names.push(Gone::everywhere(&first));
            }
            if top {
                names.iter_mut().for_each(|one| (one.lines, one.told) = (None, Some(code.tokens[part.from].line)));
            }
            gone.extend(names);
            // a `var` of the whole mod tells one at least
            if top && all.iter().filter(|other| other.sort == Sort::Plain).count() < 2 {
                return Some(without(text, place(item.start), behind(item.end)));
            }
            let alone = part.from > 0 && (matches!(code.word(part.from - 1).as_str(), "then" | "do" | "else") || code.is(part.from - 1, ":"));
            match alone {
                // the one statement of an `if` cannot go
                true if code.word(part.from) == "begin" => None,
                // a quest wants something to happen
                true if code.word(item.start) == "quest" => Some(instead(text, place(part.from), behind(end), &format!("if {HOLDS} then {NOTHING}"))),
                true => Some(instead(text, place(part.from), behind(end), NOTHING)),
                false => Some(without(text, place(part.from), behind(part.to))),
            }
        }
    }
}

/// Does this stand where a `case` has its values: `1: price := 5;`, and not where a name is told: `n: integer := 5;`?
fn is_label(code: &Code, from: usize, item: &Range<usize>) -> bool {
    let above = (item.start..from).rev().map(|n| code.word(n)).find(|word| matches!(word.as_str(), "var" | "record" | "const" | "begin" | "end" | "case" | "do" | "then" | "else"));
    above.is_some_and(|word| !matches!(word.as_str(), "var" | "record" | "const"))
}

/// What is said or shown, as a text that is right.
fn said_anew(code: &Code, from: usize, to: usize) -> Option<String> {
    let text = (from..to).find(|n| code.tokens[*n].kind == Kind::Text).unwrap_or(from);
    let when = (text..to).find(|n| matches!(code.word(*n).as_str(), "when" | "with")).unwrap_or(to);
    let (start, end) = (code.tokens[text].start, code.tokens[when.max(text + 1) - 1].end);
    let new = format!("'uw {}'", code.tokens[text].line + 1);
    if code.text[start..end] == new {
        // then it is what stands behind it
        return (when < to).then(|| without(&code.text, code.tokens[when].start, code.tokens[to - 1].end));
    }
    Some(instead(&code.text, start, end, &new))
}

/// The text with the missing `end` where it belongs, on the line that is there.
pub(super) fn ended(text: &str, missing: &Unclosed) -> String {
    format!("{} end;{}", &text[..missing.at], &text[missing.at..])
}

/// The change that writes it.
pub(super) fn end_of(missing: &Unclosed) -> Edit {
    Edit { from: missing.at, to: missing.at, new: format!("\n{}end;", " ".repeat(missing.indent)) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn missing(text: &str, line: usize) -> Option<(usize, String, String)> {
        let code = Code::read(text);
        unclosed(&code, line).map(|found| (found.line + 1, found.message.clone(), ended(text, &found)))
    }

    #[test]
    fn the_begin_nobody_ends_is_found_by_how_far_in_the_lines_stand() {
        let text = "procedure A;\nbegin\n  if a then\n  begin\n    b;\nend;\n\nprocedure B;\nbegin\nend;\n";
        let (line, message, ended) = missing(text, 7).expect("one");
        assert_eq!((line, message.as_str()), (6, "`end` is missing for the `begin` in line 4"));
        assert_eq!(ended, text.replace("    b;\n", "    b; end;\n"));
        let text = "menu A;\nbegin\n  option 'A' do\n  begin\n    b;\n\n  option 'B' do\n    c;\nend;\n";
        assert_eq!(missing(text, 6).expect("one").2, text.replace("    b;\n", "    b; end;\n"));
        // with none at all; code at the edge is no thing of its own
        let text = "procedure A;\nbegin\nb := 5;\nif c then d;\nprocedure B;\nbegin\nend;\n";
        assert_eq!(missing(text, 4).expect("one"), (4, "`end` is missing for the `begin` in line 2".into(), text.replace("then d;\n", "then d; end;\n")));
        assert_eq!(missing("procedure A;\nbegin\nif a then begin\n b;\nend;\nend;\n", 3), None);
    }

    fn looked(text: &str, line: usize, message: &str) -> (String, Vec<String>) {
        let mut gone = Vec::new();
        let new = look(&Code::read(text), line - 1, message, false, &mut gone).unwrap_or_else(|| text.to_owned());
        assert_eq!(new.matches('\n').count(), text.matches('\n').count());
        (new, gone.into_iter().map(|one| one.name).collect())
    }

    #[test]
    fn what_stands_around_a_mistake_is_still_read() {
        let in_code = |line: &str| format!("procedure A;\nbegin\n{line}\n  c;\nend;\n");
        for (line, message, new, gone) in [
            ("if a.b > 3 then d;", "`troop` has no `.b`", "if 1 = 1 then d;", &[][..]),
            ("if a then foo();", "there is no script called `foo`", "if a then begin end;", &[]),
            ("for x in twns do d;", "nothing is called `twns`", "if 1 = 1 then d;", &["x"]),
            ("a := 5; b.c := 3;", "`troop` has no `.c`", "a := 5;          ", &[]),
            ("while foo do d;", "nothing is called `foo`", "while 1 = 1 do d;", &[]),
            ("x := foo;", "nothing is called `foo`", "         ", &["x"]),
            ("option 'A' when foo do d;", "nothing is called `foo`", "option 'A'          do d;", &[]),
        ] {
            let (text, names) = looked(&in_code(line), 3, message);
            assert_eq!((text, names), (in_code(new), gone.iter().map(|name| (*name).to_owned()).collect()), "{line}");
        }
        // one of a `var` goes, and the last one with it
        let (text, gone) = looked("var\n  a: Twon;\n  b: Twon;\n", 2, "nothing is a `Twon`");
        assert_eq!((text.as_str(), gone), ("var\n  a: integer;\n  b: Twon;\n", vec!["a".to_owned()]));
        assert_eq!(looked("var\n  a: Town;\n", 2, "there are two `a`").0.trim(), "");
        // a parameter, too
        let (text, gone) = looked("procedure P(who: Twn; n: integer);\nbegin\nend;\n", 1, "nothing is a `twn`");
        assert_eq!((text.as_str(), gone.len()), ("procedure P(who: integer; n: integer);\nbegin\nend;\n", 2));
    }

    #[test]
    fn what_only_follows_is_no_mistake() {
        let code = Code::read("procedure P;\nbegin\n  Pay(rent);\n  Player.golld := rent;\n  foo(rent);\n  rent.golld := 5;\n  Player.gold := 'a';\nend;\n");
        let gone = [Gone::everywhere("rent")];
        let follows = |line: usize, message: &str| follows(&code, line - 1, message, false, &gone);
        assert!(follows(3, "`much` of `Pay` is a number, and this is a text"));
        assert!(!follows(4, "`troop` has no `.golld`; there is `.gold`"));
        assert!(!follows(5, "there is no script called `foo`"));
        assert!(follows(6, "`integer` has no `.golld`"));
        assert!(!follows(7, "`gold` is a number, and this is a text"));
    }
}
