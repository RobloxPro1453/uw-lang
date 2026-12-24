//! What `override`, `remove`, `replace` and `extend … after` do to the game's own text. `uw_core::pascal::change` has
//! turned each into an `extend` with a marker in it; [`super::extend::put`] comes here with it.

use uw_core::native::answers::{self, Asked};
use uw_core::native::read::woven::{the_games, AFTER, BEFORE, OVER};
use uw_core::native::text_answer;
use uw_core::native::words::kind_of_name;
use uw_core::pascal::{self, change as marks};

use super::extend::{answering, is_result, Part};

/// What is to be done with the lines of an `extend`.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum How {
    /// they go on where the game's own end, a value takes the place of the one there
    Add,
    /// once the game's own are over, whatever ended them
    After,
    Before,
    /// they stand in place of the game's own; what the modder calls the values that are given
    Instead(Vec<String>),
    /// nothing is left of it
    Gone,
}

/// Takes the marker out of the lines: how they are meant.
pub(super) fn how(body: &mut [String], code: bool) -> How {
    let mark = |line: &str, mark: &str| line.strip_prefix("    ").and_then(|line| line.strip_prefix(mark)).filter(|rest| rest.is_empty() || rest.starts_with([' ', '('])).map(|rest| rest.trim().to_owned());
    for line in body.iter_mut() {
        let how = if code {
            let instead = |given: String| How::Instead(given.trim_matches(['(', ')']).split(',').map(|one| one.trim().to_owned()).filter(|one| !one.is_empty()).collect());
            let marks = [(marks::AFTER, How::After), (marks::BEFORE, How::Before), (marks::REMOVE, How::Gone)];
            mark(line, marks::OVERRIDE).map(instead).or_else(|| marks.into_iter().find(|(name, _)| mark(line, name).is_some()).map(|(_, how)| how))
        } else {
            match () {
                () if mark(line, marks::OVERRIDE).as_deref() == Some("1") => Some(How::Instead(Vec::new())),
                () if mark(line, marks::REMOVE).as_deref() == Some("1") => Some(How::Gone),
                () => None,
            }
        };
        if let Some(how) = how {
            line.clear();
            return how;
        }
    }
    How::Add
}

/// The names a script's first line has between its brackets.
pub(super) fn given(head: &str) -> Vec<String> {
    let inside = head.split_once('(').and_then(|(_, rest)| rest.split_once(')')).map_or("", |(inside, _)| inside);
    inside.split(',').map(|one| one.trim().to_owned()).filter(|one| !one.is_empty()).collect()
}

fn is_name(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '.'
}

/// Does the code of the line say `word`, or a text of it between braces?
fn says(line: &str, word: &str) -> bool {
    let mut found = false;
    each_word(line, &mut |one| {
        found |= one == word;
        None
    });
    found
}

/// The line with some of its words written anew: those of its code, and those between the braces of its texts.
fn each_word(line: &str, new: &mut dyn FnMut(&str) -> Option<String>) -> String {
    let mut out = String::with_capacity(line.len());
    let (mut quoted, mut inside, mut rest) = (false, 0, line);
    while let Some(c) = rest.chars().next() {
        if !quoted && rest.starts_with("//") {
            break;
        }
        if (!quoted || inside > 0) && (c.is_ascii_alphabetic() || c == '_') {
            let end = rest.find(|c| !is_name(c)).unwrap_or(rest.len());
            // `inherited.gold`: the word is what stands before the dot
            let end = rest[..end].find('.').unwrap_or(end);
            let after_dot = out.ends_with('.');
            match new(&rest[..end]).filter(|_| !after_dot) {
                Some(word) => out.push_str(&word),
                None => out.push_str(&rest[..end]),
            }
            rest = &rest[end..];
            continue;
        }
        match c {
            '\\' if quoted => {
                let end = 1 + rest[1..].chars().next().map_or(0, char::len_utf8);
                out.push_str(&rest[..end]);
                rest = &rest[end..];
                continue;
            }
            '"' => quoted = !quoted,
            '{' if quoted => inside += 1,
            '}' if quoted => inside -= 1,
            _ => {}
        }
        out.push(c);
        rest = &rest[c.len_utf8()..];
    }
    out + rest
}

/// `reg0 = 5`, `reg0 += 1`: the line gives the answer another value.
fn gives(line: &str, word: &str) -> bool {
    line.trim_start().strip_prefix(word).and_then(|rest| rest.strip_prefix(' ')).is_some_and(|rest| ["= ", "+= ", "-= ", "*= ", "/= ", "%= "].iter().any(|sign| rest.starts_with(sign)))
}

/// The number the modder's lines call `result`, while other procedures are run and use its register. No name a modder
/// gives is written like this: `uwAnswer` is `uw_answer`.
const ANSWER: &str = "uw__answer";
/// They have given one.
const GIVEN: &str = "uw__answer_given";

/// How the messages call those.
pub(super) fn said(message: &str) -> String {
    if message.contains(ANSWER) { message.replace(GIVEN, "result").replace(ANSWER, "result") } else { message.to_owned() }
}

/// What a script answers with, as its own lines have it.
struct Answers {
    /// it is one that answers with a text
    text: bool,
    /// the game takes the answer from the trigger's result
    handed: bool,
    any: bool,
    /// it leaves a number in `reg0` and says something else with the trigger's result: this
    beside: Option<String>,
}

fn answers_of(name: &str, body: &[String]) -> Answers {
    let asked = answers::of_script(name);
    let text = text_answer(name).is_some() || matches!(asked, Some(Asked::Text { .. }));
    let sets = |line: &String| gives(line, "reg0") || line.trim_start().starts_with("return ");
    let results: std::collections::BTreeSet<&str> = body.iter().filter_map(|line| line.trim().strip_prefix("game.trigger_result = ")).collect();
    let handed = matches!(asked, Some(Asked::Number { handed: true }));
    let beside = results.first().filter(|_| handed && results.len() == 1 && body.iter().any(|line| gives(line, "reg0"))).map(|one| (*one).to_owned());
    Answers { text, handed, any: !results.is_empty() || body.iter().any(|line| sets(line) || line.contains("game.result_string = ")), beside }
}

/// The game's own lines for one that asks them for their answer: it stands in the register of the answer once they are
/// over, however they hand it to the game. `last`: nothing comes after them, so a `return` may stay.
fn answered(name: &str, body: &[String], last: bool) -> Vec<(String, usize)> {
    let answers = answers_of(name, body);
    let to_number = !answers.text && !body.iter().any(|line| says(line, "reg0")) && body.iter().any(|line| line.trim_start().starts_with("game.trigger_result = "));
    let to_text = matches!(answers::of_script(name), Some(Asked::Text { ready: false })) && text_answer(name).is_none();
    let mut out: Vec<(String, usize)> = Vec::with_capacity(body.len() + 4);
    if to_number {
        out.push(("    reg0 = 0".into(), 0));
    } else if to_text {
        out.push(("    s0 = \"\"".into(), 0));
    }
    for (n, line) in body.iter().enumerate() {
        let (blank, code) = line.split_at(line.len() - line.trim_start().len());
        if let Some(value) = code.strip_prefix("return ").filter(|_| !last) {
            out.push((if value == "reg0" { String::new() } else { format!("{blank}reg0 = {value}") }, n));
            continue;
        }
        out.push((line.clone(), n));
        if let Some(value) = code.strip_prefix("game.trigger_result = ").filter(|_| to_number) {
            out.push((format!("{blank}reg0 = {value}"), n));
        }
        if let Some(value) = code.strip_prefix("game.result_string = ").filter(|value| to_text && *value != "s0") {
            out.push((format!("{blank}s0 = {value}"), n));
        }
    }
    out
}

/// The modder's lines with a number of their own for `result`, and what gives it to whoever asked.
fn with_answer(name: &str, old: &Answers, lines: &mut Vec<(String, usize)>, start: &str) {
    let mut out: Vec<(String, usize)> = vec![(format!("    {ANSWER} = {start}"), 0)];
    if old.handed {
        out.push((format!("    {GIVEN} = 0"), 0));
    }
    for (line, n) in lines.drain(..) {
        let blank = line.len() - line.trim_start().len();
        // more lines follow, so it goes on from here
        let line = line[blank..].strip_prefix("return ").map_or_else(|| line.clone(), |value| format!("{}reg0 = {value}", &line[..blank]));
        if old.handed && gives(&line, "reg0") {
            out.push((format!("{}{GIVEN} = 1", &line[..blank]), n));
        }
        out.push((each_word(&line, &mut |word| is_result(word).then(|| ANSWER.to_owned())), n));
    }
    let end = out.last().map_or(0, |(_, n)| *n);
    out.push((format!("    {OVER}"), end));
    let mut gives = vec![format!("reg0 = {ANSWER}")];
    gives.extend(old.beside.as_ref().map(|value| format!("game.trigger_result = {value}")));
    if old.handed && answers::of_script(name).is_some() {
        out.push((format!("    if {GIVEN} == 1 {{"), end));
        out.extend(gives.into_iter().map(|line| (format!("        {line}"), end)));
        out.push(("    }".into(), end));
    } else {
        out.extend(gives.into_iter().map(|line| (format!("    {line}"), end)));
    }
    *lines = out;
}

/// New text for a script: each line, and which of the lines it was made from it stands for.
pub(super) struct New {
    /// the script's first line and what the modder wrote
    pub head: String,
    pub body: Vec<(String, usize)>,
    /// the game's own, under another name
    pub old: Option<(String, Vec<(String, usize)>)>,
    /// what may not be what was meant
    pub note: Option<String>,
}

/// `override procedure X;`: `head` and `own` are the game's, `body` the modder's.
pub(super) fn instead(name: &str, head: &str, own: &[String], body: &[String], said: &[String]) -> Result<New, String> {
    let theirs = given(head);
    let shown = pascal::camel(text_answer(name).map_or(name, |(name, _)| name), true);
    if !said.is_empty() && said.len() != theirs.len() {
        let all: Vec<String> = theirs.iter().map(|one| pascal::camel(one, false)).collect();
        let takes = match all.len() {
            0 => format!("is given nothing: `override procedure {shown};`"),
            1 => format!("is given one value: `override procedure {shown}({});`", all[0]),
            n => format!("is given {n} values: `override procedure {shown}({});`", all.join(", ")),
        };
        return Err(format!("`{shown}` {takes}; its callers know no other"));
    }
    let named = if said.is_empty() { theirs } else { said.to_vec() };
    let old = answers_of(name, own);
    let asks = body.iter().any(|line| says(line, "inherited"));
    let nothing = !old.any && !old.text && !name.starts_with("cf_") && matches!(answers::of_script(name), None | Some(Asked::Nothing));
    if nothing && body.iter().any(|line| line.split_once(" = ").is_some_and(|(_, value)| says(value, "inherited"))) {
        return Err(format!("the game's own `{shown}` gives no answer; write `inherited;` on a line of its own"));
    }
    let mut lines: Vec<(String, usize)> = body.iter().cloned().enumerate().map(|(n, line)| (line, n)).collect();
    let mut note = None;
    let answers = body.iter().any(|line| says(line, "reg0") || line.trim_start().starts_with("return ") || line.contains("game.trigger_result") || line.contains("game.result_string"));
    let answers = answers || text_answer(name).is_some_and(|(_, n)| body.iter().any(|line| says(line, &format!("s{n}"))));
    if !asks && !answers && !name.starts_with("cf_") && (own.iter().any(|line| line.trim_start().starts_with("return ")) || !matches!(answers::of_script(name), None | Some(Asked::Nothing)) && old.any) {
        note = Some(format!("`{shown}` answers, and nothing here gives a `result`; write `result := …;`, or `inherited;` for the game's own answer"));
    }
    if asks {
        let numbers = old.any && !old.text && !name.starts_with("cf_");
        let call = format!("{}({})", the_games(name), named.join(", "));
        let of = |line: &str| {
            let line = inherited(line, &call);
            let blank = line.len() - line.trim_start().len();
            // the answer goes on to whoever asked, unless another one is given later
            let whole = line.trim_start().starts_with(&the_games(name)) && line.trim_end().ends_with(')') && !line.contains(") ");
            if whole && numbers { format!("{}{} = {}", &line[..blank], "reg0", line.trim_start()) } else { line }
        };
        lines.iter_mut().for_each(|(line, _)| *line = of(line));
        if numbers && lines.iter().any(|(line, _)| gives(line, "reg0")) {
            with_answer(name, &old, &mut lines, "0");
            let kind = lines.iter().find(|(line, _)| line.starts_with("    var ")).and_then(|(line, _)| line.split([',', ' ']).skip_while(|word| *word != "result").nth(2).map(str::to_owned));
            if let Some(kind) = kind {
                lines.insert(0, (format!("    var {ANSWER} = {kind}"), 0));
            }
        }
    }
    // one that is called otherwise here is still what the game's own name tells it to be
    for (new, own) in named.iter().zip(given(head)) {
        let told = lines.iter().filter_map(|(line, _)| line.strip_prefix("    var ")).flat_map(|line| line.split(',')).any(|one| one.split('=').next().is_some_and(|name| name.trim() == new));
        if let (false, false, Some(kind)) = (told, *new == own, kind_of_name(&own)) {
            lines.insert(0, (format!("    var {new} = {kind}"), 0));
        }
    }
    let start = head.split_once('(').map_or(head.trim_end_matches('{').trim_end(), |(start, _)| start);
    let kind = start.split_whitespace().next().unwrap_or("fn");
    let old = asks.then(|| (format!("{kind} {}({}) {{", the_games(name), given(head).join(", ")), answered(name, own, true)));
    Ok(New { head: format!("{start}({}) {{", named.join(", ")), body: lines, old, note })
}

/// The line with the call of the game's own for `inherited`.
fn inherited(line: &str, call: &str) -> String {
    let (name, _) = call.split_once('(').unwrap_or((call, ""));
    let mut out = String::new();
    let mut rest = each_word(line, &mut |word| (word == "inherited").then(|| "\u{1}".to_owned()));
    // `inherited (a, 3)` keeps what it is given, `inherited` and `inherited()` hand on what there is
    while let Some(at) = rest.find('\u{1}') {
        out.push_str(&rest[..at]);
        let behind = rest[at + 1..].to_owned();
        let open = behind.trim_start();
        match open.strip_prefix('(') {
            Some(inside) if !inside.trim_start().starts_with(')') => {
                out.push_str(name);
                rest = open.to_owned();
            }
            Some(inside) => {
                out.push_str(call);
                rest = inside.trim_start()[1..].to_owned();
            }
            None => {
                out.push_str(call);
                rest = behind;
            }
        }
    }
    out + &rest
}

/// `extend procedure X after;`: the game's lines and the modder's, both made to stand one behind the other.
pub(super) fn after(name: &str, own: &[String], body: &[String]) -> (Vec<(String, usize)>, Vec<(String, usize)>) {
    let old = answers_of(name, own);
    let asks = body.iter().any(|line| answering(line, "") != *line);
    let theirs = if asks { answered(name, own, false) } else {
        own.iter().enumerate().map(|(n, line)| {
            let blank = line.len() - line.trim_start().len();
            (line[blank..].strip_prefix("return ").map_or_else(|| line.clone(), |value| if value == "reg0" { String::new() } else { format!("{}reg0 = {value}", &line[..blank]) }), n)
        }).collect()
    };
    let mut lines: Vec<(String, usize)> = body.iter().cloned().enumerate().map(|(n, line)| (line, n)).collect();
    if asks && !old.text {
        with_answer(name, &old, &mut lines, "reg0");
    } else {
        lines.push((format!("    {OVER}"), body.len().saturating_sub(1)));
    }
    lines.insert(0, (format!("    {AFTER}"), 0));
    (theirs, lines)
}

/// `extend procedure X before;`
pub(super) fn before(body: &[String]) -> Vec<(String, usize)> {
    let mut lines: Vec<(String, usize)> = body.iter().cloned().enumerate().map(|(n, line)| (line, n)).collect();
    lines.push((format!("    {BEFORE}"), body.len().saturating_sub(1)));
    lines
}

/// The words of an entry's first line, as `remove` says them: `on tab_pressed`, `every 1 second`, `option camp_rest`.
fn words(line: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for word in line.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '.')).filter(|word| !word.is_empty()) {
        let word = pascal::snake(word);
        // `1 seconds` is `1 second`
        let unit = out.first().is_some_and(|first| first == "every") && out.len() == 2;
        out.push(match word.strip_suffix('s').filter(|_| unit) {
            Some(one) => one.to_owned(),
            None => word,
        });
    }
    out
}

/// An entry as the modder would say it: `on tabPressed`.
fn called(line: &str) -> String {
    let line = line.trim().trim_end_matches('{').trim_end();
    let mut words = line.split_whitespace();
    match (words.next().unwrap_or(""), words.next().unwrap_or("")) {
        (kind @ ("option" | "on"), name) => {
            let name: String = name.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
            format!("{kind} {}", pascal::camel(&name, false))
        }
        ("every", first) => {
            let more = words.next().filter(|_| first.starts_with(|c: char| c.is_ascii_digit())).unwrap_or("");
            let once = line.split_whitespace().any(|word| word == "once");
            let said = format!("every {first} {more}").trim_end().to_owned();
            said + if once { " once" } else { "" }
        }
        (kind, first) => format!("{kind} {first}").trim_end().to_owned(),
    }
}

/// Which of a card's entries is meant by `said`, `option campAction`. `card`: `menu camp`; `place` says where one stands.
pub(super) fn entry(lines: &[&str], there: &[Part], said: &str, (kind, name): (&str, &str), file: &str, place: &dyn Fn(usize) -> String) -> Result<(usize, usize), String> {
    let first = |part: &Part| part.first + lines[part.first..part.end].iter().position(|line| !line.trim().is_empty() && !line.trim().starts_with("//")).unwrap_or(0);
    let head = |part: &Part| lines[first(part)];
    let goes = |part: &&Part| part.block || matches!(part.word.as_str(), "option" | "spawn" | "step");
    let mut wanted = words(said);
    let of = |wanted: &[String]| -> Vec<&Part> { there.iter().filter(goes).filter(|part| words(head(part)).starts_with(wanted)).collect() };
    let mut found = of(&wanted);
    // `remove campAction;`
    if found.is_empty() && kind == "menu" && wanted.len() == 1 {
        let option = [vec!["option".to_owned()], wanted.clone()].concat();
        found = of(&option);
        if !found.is_empty() {
            wanted = option;
        }
    }
    let which = wanted.last().and_then(|last| last.parse::<usize>().ok());
    if let (true, Some(n)) = (found.is_empty(), which) {
        // `on agentSpawn 2`: the second of them
        let all = of(&wanted[..wanted.len() - 1]);
        if !all.is_empty() && wanted.len() > 1 {
            let all_of = all.len();
            return match all.get(n.wrapping_sub(1)) {
                Some(part) => Ok((part.first, part.end)),
                None => Err(format!("`{}` stands {} in {}", called(head(all[0])), if all_of == 1 { "once".to_owned() } else { format!("{all_of} times") }, shown(kind, name))),
            };
        }
    }
    match found.as_slice() {
        [one] => Ok((one.first, one.end)),
        [] => {
            let word = wanted.first().map_or("", String::as_str);
            if there.iter().any(|part| part.word == word && !goes(&part)) {
                return Err(format!("`{}` is a value, and a value is not taken out: say another one, `{} := …;`", pascal::camel(word, false), pascal::camel(word, false)));
            }
            let same: Vec<String> = there.iter().filter(goes).filter(|part| part.word == word).map(|part| called(head(part))).collect();
            let mut every: Vec<String> = if same.is_empty() { there.iter().filter(goes).map(|part| called(head(part))).collect() } else { same };
            every.dedup();
            // `camp_wait` is `camp_wait_here`; the kind in front says nothing
            let bare = |said: &str| words(said).split_first().map_or(String::new(), |(first, rest)| if rest.is_empty() { first.clone() } else { rest.join("_") });
            let names: Vec<(String, &String)> = every.iter().map(|one| (bare(one), one)).collect();
            let near = uw_atlas::near::near(&bare(said), names.iter().map(|(name, _)| name.as_str()));
            let near: Vec<String> = near.iter().take(3).filter_map(|near| names.iter().find(|(name, _)| name == near)).map(|(_, one)| format!("`{one}`")).collect();
            let near = if near.is_empty() { "; see".to_owned() } else { format!("; did you mean {}? See", near.join(" or ")) };
            let shown_all: Vec<String> = every.iter().take(12).map(|one| format!("`{one}`")).collect();
            let has = match shown_all.len() {
                0 => format!(" {file}, it has none"),
                _ => format!(" {file}, it has {}{}", shown_all.join(", "), if every.len() > 12 { " …" } else { "" }),
            };
            Err(format!("there is no `{said}` in {}{near}{has}", shown(kind, name)))
        }
        many => {
            let each: Vec<String> = many.iter().enumerate().map(|(n, part)| format!("`{said} {}` in {}", n + 1, place(first(part)))).collect();
            Err(format!("`{said}` stands {} times in {}; say which one goes: {}", many.len(), shown(kind, name), each.join(", ")))
        }
    }
}

/// `menu Camp`, in messages.
pub(super) fn shown(kind: &str, name: &str) -> String {
    let kind = if matches!(kind, "script" | "fn") { "procedure" } else { super::kind_said(kind) };
    format!("{} `{}`", pascal::camel(kind, false).trim_start_matches('&'), pascal::camel(name, true))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inherited_hands_on_what_there_is() {
        let of = |line: &str| inherited(line, "the_games_pay(a, b)");
        assert_eq!(of("    inherited"), "    the_games_pay(a, b)");
        assert_eq!(of("    inherited ()"), "    the_games_pay(a, b)");
        assert_eq!(of("    x = inherited * 2 + inherited (3, 4)"), "    x = the_games_pay(a, b) * 2 + the_games_pay(3, 4)");
        assert_eq!(of("    message (\"inherited {inherited}\")"), "    message (\"inherited {the_games_pay(a, b)}\")");
        assert_eq!(of("    x = who.inherited"), "    x = who.inherited");
    }

    #[test]
    fn the_answer_is_a_number_of_its_own_while_others_are_called() {
        let lines = |text: &str| text.lines().map(str::to_owned).collect::<Vec<_>>();
        let New { head, body, old, note } = instead("wage", "fn wage(who) {", &lines("    a = 1\n    return a"), &lines("    inherited\n    reg0 += pay(1)"), &["man".into()]).unwrap();
        let body: Vec<&str> = body.iter().map(|(line, _)| line.trim()).collect();
        assert_eq!((head.as_str(), note), ("fn wage(man) {", None));
        assert_eq!(body, ["uw__answer = 0", "uw__answer = the_games_wage(man)", "uw__answer += pay(1)", OVER, "reg0 = uw__answer"]);
        assert_eq!(old.unwrap().0, "fn the_games_wage(who) {");
        assert!(instead("wage", "fn wage(who) {", &[], &[], &["a".into(), "b".into()]).err().unwrap().contains("`override procedure Wage(who);`"));
    }

    #[test]
    fn an_entry_is_found_by_what_it_says() {
        let card = ["    text \"Hi\"", "    option go \"Go\" {", "    }", "    on agent_spawn(a) {", "    }", "    every 1 seconds {", "    }", "    on agent_spawn(b) {", "    }"];
        let there = super::super::extend::parts(&card);
        let find = |said: &str| entry(&card, &there, said, ("menu", "camp"), "camp.uw", &|n| format!("line {n}"));
        assert_eq!(find("option go"), Ok((1, 3)));
        assert_eq!(find("Go"), Ok((1, 3)));
        assert_eq!(find("every 1 second"), Ok((5, 7)));
        assert_eq!(find("on agentSpawn 2"), Ok((7, 9)));
        assert_eq!(find("on AgentSpawn").unwrap_err(), "`on AgentSpawn` stands 2 times in menu `Camp`; say which one goes: `on AgentSpawn 1` in line 3, `on AgentSpawn 2` in line 7");
        assert_eq!(find("on agentSpawn 3").unwrap_err(), "`on agentSpawn` stands 2 times in menu `Camp`");
        assert_eq!(find("option goo").unwrap_err(), "there is no `option goo` in menu `Camp`; did you mean `option go`? See camp.uw, it has `option go`");
        assert!(find("text").unwrap_err().contains("`text := …;`"));
    }
}
