//! What an editor does with a mistake: marks the word it is about, looks past it for the next one, and offers to
//! put it right.

use serde_json::{json, Value};
use uw_core::native::words as native;
use uw_core::pascal::snake;

use super::code::{Code, Kind};
use super::Diag;

/// A change of the text, from byte to byte.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Edit {
    pub from: usize,
    pub to: usize,
    pub new: String,
}

pub(super) struct Fix {
    pub title: String,
    pub edit: Edit,
    /// there is one way only to put it right
    pub sure: bool,
}

/// The parts of a message between backticks.
fn quoted(message: &str) -> Vec<&str> {
    message.split('`').skip(1).step_by(2).collect()
}

/// The name a message is about: `` `Troop` has no `.gld` `` is about the second.
fn wrong_name(message: &str) -> Option<&str> {
    let all = quoted(message);
    all.get(usize::from(message.contains("` has no `"))).or(all.first()).copied()
}

/// The bytes of a line's code, without the note behind it.
fn code_of(code: &Code, line: usize) -> (usize, usize) {
    let from = code.offset(line, 0);
    let last = code.tokens.iter().filter(|token| token.line == line).map(|token| token.end).max();
    (from, last.unwrap_or(from))
}

/// The first place in the line where the name stands, whole.
fn name_in(code: &Code, line: usize, name: &str) -> Option<(usize, usize)> {
    let wanted = snake(name.trim_start_matches('.').split('(').next()?.trim_matches(['{', '}']));
    if wanted.is_empty() {
        return None;
    }
    for token in code.tokens.iter().filter(|token| token.line == line) {
        let inside = if token.kind == Kind::Text { super::code::tokens(&code.text[..token.end], token.start + 1, line) } else { vec![*token] };
        if let Some(found) = inside.iter().find(|word| word.kind == Kind::Word && snake(&code.text[word.start..word.end]) == wanted) {
            return Some((found.start, found.end));
        }
    }
    None
}

/// Marks the word a message is about, where it can be found in its line.
pub(super) fn mark(code: &Code, diag: &mut Diag) {
    let line = diag.line.saturating_sub(1);
    let Some((from, to)) = wrong_name(&diag.message).and_then(|name| name_in(code, line, name)) else { return };
    let (from, to) = (code.place(from), code.place(to));
    (diag.line, diag.column, diag.end_line, diag.end_column) = (from.0 + 1, from.1 + 1, to.0 + 1, to.1 + 1);
}

/// What can be done about it.
pub(super) fn fixes(code: &Code, line: usize, message: &str) -> Vec<Fix> {
    let mut out = Vec::new();
    let (from, end) = code_of(code, line);
    let sign = |said: &str| code.tokens.iter().find(|token| token.line == line && token.kind == Kind::Sign && &code.text[token.start..token.end] == said).copied();
    let mut fix = |title: String, from: usize, to: usize, new: &str, sure: bool| out.push(Fix { title, edit: Edit { from, to, new: new.to_owned() }, sure });
    if message.starts_with("`:=` gives a value") {
        if let Some(token) = sign("=") {
            fix("Write `:=`, which gives a value".into(), token.start, token.end, ":=", true);
        }
    } else if message.starts_with("`=` asks whether two are the same, `:=`") {
        if let Some(token) = sign(":=") {
            fix("Write `=`, which asks".into(), token.start, token.end, "=", true);
        }
    } else if message.starts_with("`=` asks whether two are the same, one sign") {
        if let Some(token) = sign("==") {
            fix("Write `=`".into(), token.start, token.end, "=", true);
        }
    } else if message.starts_with("`<>` asks") {
        if let Some(token) = sign("!=") {
            fix("Write `<>`".into(), token.start, token.end, "<>", true);
        }
    } else if message.starts_with("`;` is missing at the end") {
        // the message names the line that lacks it, or the last one of the file
        let end = if end > from { end } else { code.tokens.last().map_or(end, |token| token.end) };
        fix("Put a `;` at the end".into(), end, end, ";", true);
    } else if message.starts_with("`then` is missing") {
        fix("Write `then`".into(), end, end, " then", true);
    } else if message.starts_with("`do` is missing") {
        fix("Write `do`".into(), end, end, " do", true);
    } else if message.starts_with("`end` is missing") {
        let item = code.item_at(end.max(1)).filter(|item| item.to > item.from + 3);
        // the last `end;` at the edge closes the whole, so one inside is missing
        let whole = item.map(|item| item.to - 2).filter(|last| code.word(*last) == "end" && code.place(code.tokens[*last].start).1 == 0);
        match (whole, item) {
            (Some(last), _) => {
                let after = code.tokens[last - 1].end;
                fix("Write the missing `end;`".into(), after, after, "\n  end;", true);
            }
            (None, item) => {
                let after = item.map_or(code.text.trim_end().len(), |item| code.tokens[item.to - 1].end);
                fix("Write the missing `end;`".into(), after, after, "\nend;", true);
            }
        }
    } else if let Some(token) = message.starts_with("this text has no closing").then(|| code.tokens.iter().find(|token| token.line == line && token.kind == Kind::Text && !closed(code, token.start, token.end))).flatten() {
        let quote = &code.text[token.start..token.start + 1];
        let body = code.text[token.start..token.end].trim_end();
        let at = token.start + body.trim_end_matches(';').len();
        fix(format!("Close the text with `{quote}`"), at, at, quote, true);
    }
    for (wrong, right) in [("&&", "and"), ("||", "or")] {
        if message.starts_with(&format!("`{wrong}` is written")) && let Some(at) = code.line(line).find(wrong) {
            fix(format!("Write `{right}`"), from + at, from + at + 2, right, true);
        }
    }
    if message.starts_with("`!` is written") && let Some(token) = sign("!") {
        fix("Write `not`".into(), token.start, token.end, "not ", true);
    }
    if let Some(record) = quoted(message).into_iter().find(|said| said.starts_with("record ")) && let [head, field, _] = record.split("; ").collect::<Vec<_>>()[..] {
        let at = code.text.trim_end().len();
        fix(format!("Give every {} the field `{}`", &head[7..], field.split(':').next().unwrap_or(field)), at, at, &format!("\n\n{head};\n  {field};\nend;"), false);
    }
    // `did you mean `campMode` or …?`, `there is `x`, `y``
    let near = ["did you mean", "there is `", "it has `"].iter().filter_map(|said| message.find(said)).min();
    if let (Some(at), Some(wrong)) = (near, wrong_name(message)) {
        for right in quoted(&message[at..]).into_iter().take(4) {
            let name = right.trim_start_matches('.').split('(').next().unwrap_or(right).trim_matches(['{', '}']);
            if name.is_empty() || snake(name) == snake(wrong.trim_start_matches('.').split('(').next().unwrap_or(wrong)) || name.contains(' ') {
                continue;
            }
            if let Some((from, to)) = name_in(code, line, wrong) {
                let name = match &code.text[from..from + 1] {
                    first if first.starts_with(char::is_uppercase) && !name.contains('_') => name[..1].to_ascii_uppercase() + &name[1..],
                    _ => name.to_owned(),
                };
                fix(format!("Change to `{name}`"), from, to, &name, false);
            }
        }
    }
    out
}

fn closed(code: &Code, from: usize, to: usize) -> bool {
    to - from > 1 && code.text[from + 1..to].ends_with(&code.text[from..from + 1])
}

/// What to make when a name in the line stands for nothing: a procedure for a call, a menu for a jump.
/// `is`: what a value of the call is, by the token it begins with.
pub(super) fn make(code: &Code, line: usize, message: &str, is: &dyn Fn(usize, usize) -> Option<String>) -> Option<Fix> {
    let unknown = ["nothing", "there is no", "is not", "no such", "is no "].iter().any(|said| message.contains(said));
    let name = quoted(message).first().filter(|_| unknown).and_then(|name| name_in(code, line, name))?;
    let n = code.tokens.iter().position(|token| token.start == name.0)?;
    let said = code.said(n).to_owned();
    let end = code.text.trim_end().len();
    let gap = if end == 0 { "" } else { "\n\n" };
    let new = |title: String, text: String| Some(Fix { title, edit: Edit { from: end, to: end, new: format!("{gap}{text}") }, sure: false });
    if n > 0 && code.is(n - 1, ".") {
        return None;
    }
    if code.is(n + 1, ".") && matches!(code.word(n + 2).as_str(), "jump" | "start") {
        return match code.word(n + 2).as_str() {
            "jump" => new(format!("Make the menu `{said}`"), format!("menu {said};\nbegin\n  text := '';\n\n  option 'Leave.' do\n    Town.jump;\nend;")),
            _ => new(format!("Make the screen `{said}`"), format!("screen {said};\nbegin\n  label '{said}';\n  button 'Done' do\n    close;\nend;")),
        };
    }
    let called = code.is(n + 1, "(");
    if !called && !code.begins(n) && message.contains("`var ") {
        return new(format!("Make the variable `{said}`, shared by the whole mod"), format!("var\n  {said}: integer;"));
    }
    if !called && !(code.begins(n) && code.is(n + 1, ";")) {
        return None;
    }
    let mut params: Vec<String> = Vec::new();
    if called {
        let (mut depth, mut from, mut at) = (0, n + 2, n + 1);
        while at < code.tokens.len() {
            depth += i32::from(code.is(at, "(") || code.is(at, "[")) - i32::from(code.is(at, ")") || code.is(at, "]"));
            if depth == 0 || depth == 1 && code.is(at, ",") {
                if at > from {
                    let kind = is(from, at).filter(|kind| !kind.is_empty()).unwrap_or_else(|| "integer".into());
                    let last = code.word(at - 1);
                    let usual = match native::type_meant(&kind) {
                        "troop" => "who",
                        "party" => "place",
                        "integer" => "much",
                        _ => "what",
                    };
                    let name = if at == from + 1 && !last.is_empty() && code.said(from).starts_with(char::is_lowercase) { code.said(from).to_owned() } else { usual.to_owned() };
                    let twice = params.iter().filter(|param| param.trim_end_matches(char::is_numeric).split([':', '_']).next() == Some(name.as_str())).count();
                    let name = if twice > 0 { format!("{name}_{}", twice + 1) } else { name };
                    params.push(format!("{name}: {}", super::complete::kind_word(&kind)));
                }
                from = at + 1;
            }
            if depth == 0 {
                break;
            }
            at += 1;
        }
    }
    let params = if params.is_empty() { String::new() } else { format!("({})", params.join("; ")) };
    match code.begins(n) {
        true => new(format!("Make the procedure `{said}`"), format!("procedure {said}{params};\nbegin\n  \nend;")),
        false => new(format!("Make the function `{said}`"), format!("function {said}{params}: integer;\nbegin\n  return 0;\nend;")),
    }
}

/// A `begin` nobody ends shows only where the next procedure begins: the line it is missed in, and which one it is.
pub(super) fn unclosed(code: &Code, line: usize, message: &str) -> Option<(usize, String)> {
    let stands = message.contains("` cannot stand here: a ");
    if !stands && !message.starts_with("`begin` cannot hold a block") {
        return None;
    }
    let (_, end) = code_of(code, line);
    let next = code.item_at(end)?;
    let item = code.items.iter().rfind(|item| item.to == next.from)?;
    let edge = |token: usize| code.place(code.tokens[token].start).1 == 0;
    // one further in is meant to stand inside
    if stands && !edge(next.from) {
        return None;
    }
    let mut open: Vec<usize> = Vec::new();
    for n in item.from..item.to {
        match code.word(n).as_str() {
            "begin" | "case" => open.push(n),
            "end" => {
                let closes = open.pop()?;
                // the `end` at the edge is meant for the `begin` at the edge
                if edge(n) && !edge(closes) && !open.is_empty() {
                    open = vec![closes];
                }
            }
            _ => {}
        }
    }
    let begin = code.tokens[*open.first()?].line + 1;
    Some((code.tokens[item.to - 1].line, format!("`end` is missing for the `{}` in line {begin}", code.word(open[0]))))
}

/// The text with the change made.
pub(super) fn with(text: &str, edit: &Edit) -> String {
    format!("{}{}{}", &text[..edit.from], edit.new, &text[edit.to..])
}

/// The same change with every line behind it staying where it is: a new line takes the place of the empty one there.
pub(super) fn in_place(text: &str, edit: Edit) -> Edit {
    if !edit.new.contains('\n') {
        return edit;
    }
    let rest = &text[edit.to..];
    let gap = ["\n\n", "\r\n\r\n"].iter().find(|gap| rest.starts_with(**gap)).map(|gap| gap.len() / 2);
    match gap {
        Some(gap) => Edit { to: edit.to + gap, ..edit },
        None if rest.trim().is_empty() => edit,
        None => Edit { new: edit.new.replace('\n', " "), ..edit },
    }
}

/// The text without a piece; every line and every place behind it stays where it is.
pub(super) fn without(text: &str, from: usize, to: usize) -> String {
    let gone: String = text[from..to].bytes().map(|b| if b == b'\n' { '\n' } else { ' ' }).collect();
    format!("{}{gone}{}", &text[..from], &text[to..])
}

/// The item a line is in, from its first byte to its last.
pub(super) fn item_around(code: &Code, line: usize) -> Option<(usize, usize)> {
    let (_, end) = code_of(code, line);
    let end = if end == code.offset(line, 0) { code.offset(line, 0) + 1 } else { end };
    let item = code.item_at(end)?;
    Some((code.tokens[item.from].start, code.tokens.get(item.to.checked_sub(1)?)?.end)).filter(|(from, to)| from < to)
}

/// A whole statement on a line of its own, so that the others mean the same without it; and the names it gives a value.
pub(super) fn statement(code: &Code, line: usize) -> Option<(usize, usize, Vec<String>)> {
    let on: Vec<usize> = (0..code.tokens.len()).filter(|n| code.tokens[*n].line == line).collect();
    let (first, last) = (*on.first()?, *on.last()?);
    // the first line of a card or a procedure is no statement: what stands below it would belong to nothing
    if first == 0 || code.items.iter().any(|item| item.from == first) {
        return None;
    }
    let whole = (code.begins(first) || code.word(first - 1) == "var") && code.is(last, ";") && !on[..on.len() - 1].iter().any(|n| code.is(*n, ";"));
    // the one statement of an `if` cannot go
    let alone = !(code.is(first - 1, ";") || matches!(code.word(first - 1).as_str(), "begin" | "var"));
    let opens = on.iter().any(|n| matches!(code.word(*n).as_str(), "begin" | "end" | "else" | "until" | "case" | "var"));
    // a `var` of the whole mod tells one at least
    let only = code.word(first - 1) == "var" && !(code.word(last + 1) == "begin" || code.is(last + 2, ":") || code.is(last + 2, ","));
    if !whole || alone || opens || only {
        return None;
    }
    // `Player.gold := 5` gives no name a value
    let named = |n: usize| code.is(n + 1, ":=") && code.begins(n) && code.word(first) != "with";
    let mut gives: Vec<String> = on.iter().filter(|n| named(**n)).map(|n| code.word(*n)).collect();
    // `best, worst: list of Town;` tells two
    if let Some(told) = on.iter().position(|n| code.is(*n, ":")) {
        gives.extend(on[..told].iter().map(|n| code.word(*n)).filter(|word| !word.is_empty()));
    }
    Some((code.tokens[first].start, code.tokens[last].end, gives))
}

/// A code action of the editor's.
pub(super) fn action(uri: &str, code: &Code, fix: &Fix, diagnostic: &Value) -> Value {
    let at = |offset: usize| {
        let (line, character) = code.place(offset);
        json!({ "line": line, "character": character })
    };
    let mut changes = serde_json::Map::new();
    changes.insert(uri.to_owned(), json!([{ "range": { "start": at(fix.edit.from), "end": at(fix.edit.to) }, "newText": fix.edit.new }]));
    json!({ "title": fix.title, "kind": "quickfix", "isPreferred": fix.sure, "diagnostics": [diagnostic], "edit": { "changes": changes } })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mended(text: &str, line: usize, message: &str) -> String {
        let code = Code::read(text);
        with(text, &fixes(&code, line, message).first().expect("a fix").edit)
    }

    #[test]
    fn small_slips_are_put_right() {
        assert_eq!(mended("  a = 5;\n", 0, "`:=` gives a value; `=` only asks whether two are the same"), "  a := 5;\n");
        assert_eq!(mended("  Pay(5) // now\n", 0, "`;` is missing at the end of this line"), "  Pay(5); // now\n");
        assert_eq!(mended("  if a = 5\n", 0, "`then` is missing: `if gold > 5 then`"), "  if a = 5 then\n");
        assert_eq!(mended("  message('{Player.gld}');\n", 0, "`Troop` has no `.gld`; there is `.gold`"), "  message('{Player.gold}');\n");
    }

    #[test]
    fn what_is_missing_is_made() {
        let text = "procedure A;\nbegin\n  Pay(Player, 5);\nend;\n";
        let code = Code::read(text);
        let is = |from: usize, _: usize| (code.said(from) == "Player").then(|| "troop".to_owned());
        let fix = make(&code, 2, "nothing is called `Pay`", &is).expect("a procedure");
        assert_eq!(fix.edit.new, "\n\nprocedure Pay(who: Troop; much: integer);\nbegin\n  \nend;");
    }
}
