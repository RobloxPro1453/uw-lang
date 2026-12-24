//! What a line that belongs to another language, or lacks something small, should have been; and a message of the
//! compiler with the names as the modder writes them.

use super::token::{camel, snake, Error, Token};
use super::Things;

fn word(token: Option<&(usize, Token)>) -> &str {
    match token {
        Some((_, Token::Word(word))) => word,
        _ => "",
    }
}

fn sign(token: Option<&(usize, Token)>) -> &str {
    match token {
        Some((_, Token::Sign(sign))) => sign,
        _ => "",
    }
}

/// Words that carry a value on, so that nothing ends before or after them.
fn carries_on(word: &str) -> bool {
    matches!(word, "and" | "or" | "not" | "in" | "div" | "mod" | "where" | "when" | "to" | "downto" | "backwards" | "do" | "then" | "of" | "else" | "end" | "begin" | "until")
}

/// Looks for what other languages write.
pub(super) fn foreign(tokens: &[(usize, Token)]) -> Result<(), Error> {
    let wrong = |line: usize, message: &str| Err(Error { line, message: message.into() });
    let mut open = 0i32;
    for (n, (line, token)) in tokens.iter().enumerate() {
        let after = tokens.get(n + 1);
        let first = n == 0 || tokens[n - 1].0 < *line;
        match token {
            Token::Sign("(" | "[") => open += 1,
            Token::Sign(")" | "]") => open -= 1,
            Token::Sign("&") if sign(after) == "&" => return wrong(*line, "`&&` is written `and`"),
            Token::Sign("|") if sign(after) == "|" => return wrong(*line, "`||` is written `or`"),
            Token::Sign("!") => return wrong(*line, "`!` is written `not`: `if not CarryLetter.active then`"),
            Token::Sign(both @ ("+" | "-")) if sign(after) == *both && matches!(sign(tokens.get(n + 2)), ";" | ")") => {
                return wrong(*line, if *both == "+" { "`x++` is written `inc(x);` or `x += 1;`" } else { "`x--` is written `dec(x);` or `x -= 1;`" });
            }
            Token::Word(said) if n == 0 || sign(tokens.get(n - 1)) != "." => match said.to_ascii_lowercase().as_str() {
                "elif" | "elsif" | "elseif" if !word(after).is_empty() => return wrong(*line, &format!("`{said}` is written `else if`")),
                "def" | "func" | "void" | "fn" | "sub" if first && open == 0 && !word(after).is_empty() => {
                    return wrong(*line, "a piece of code with a name is written `procedure Heal(who: Troop);`, then `begin … end;`; one that answers with a value `function Price(place: Town): integer;`");
                }
                _ => {}
            },
            _ => {}
        }
    }
    Ok(())
}

/// Does a new statement begin with `next` though no `;` ended the one before it? `line`: what was read of that one.
pub(super) fn runs_on(line: &[Token], next: &Token) -> bool {
    let Token::Word(next) = next else { return false };
    let mut first = line.iter();
    let alone = match line {
        [Token::Word(word)] => word.eq_ignore_ascii_case("close"),
        [Token::Word(word), _, ..] => word.eq_ignore_ascii_case("goto") || word.eq_ignore_ascii_case("return"),
        _ => false,
    };
    // a call or an assignment: `Pay(5)`, `place.gold := 5`
    let mut called = || matches!(first.next(), Some(Token::Word(word)) if !carries_on(&word.to_ascii_lowercase())) && matches!(first.next(), Some(Token::Sign("(" | "." | ":=" | "+=" | "-=")));
    if !alone && !called() {
        return false;
    }
    let ended = match line.last() {
        Some(Token::Word(word)) => !carries_on(&word.to_ascii_lowercase()),
        Some(Token::Number(_) | Token::Text(_) | Token::Sign(")" | "]")) => true,
        _ => false,
    };
    ended && !carries_on(&next.to_ascii_lowercase())
}

/// `message` with the names in its backticks as the modder writes them: `swadian_fotman` as it stands in `line`, or
/// elsewhere in the `file`, or as the game's things are called. A name that is like none is given the nearest one.
pub fn told(message: &str, line: &str, file: &str, things: &Things) -> String {
    with_articles(&told_names(&super::names::unmarked(&super::names::as_said(message)), line, file, things))
}

/// `a Item` as `an Item`; what stands in backticks is left as it is.
fn with_articles(message: &str) -> String {
    let mut out = String::with_capacity(message.len() + 4);
    for (n, part) in message.split('`').enumerate() {
        if n > 0 {
            // `is a `Integr``
            if n % 2 == 1 && (out.ends_with(" a ") || out == "a ") && is_open(part) {
                out.insert(out.len() - 1, 'n');
            }
            out.push('`');
        }
        if n % 2 == 1 {
            out.push_str(part);
            continue;
        }
        let mut words = part.split(' ').peekable();
        let mut first = true;
        while let Some(word) = words.next() {
            if !first {
                out.push(' ');
            }
            out.push_str(word);
            if word == "a" && (!first || n == 0) && words.peek().is_some_and(|next| is_open(next)) {
                out.push('n');
            }
            first = false;
        }
    }
    out
}

/// Does it begin with a sound that wants `an`?
fn is_open(word: &str) -> bool {
    word.starts_with(['a', 'e', 'i', 'o', 'A', 'E', 'I', 'O']) && !word.starts_with("one") && !["a", "an"].contains(&word)
}

fn told_names(message: &str, line: &str, file: &str, things: &Things) -> String {
    let parts: Vec<&str> = message.split('`').collect();
    // an operation goes by the kit's name
    if parts.len() < 3 || message.contains("operation") {
        return message.to_owned();
    }
    let words = |text: &'_ str| -> Vec<String> { text.split(|c: char| !(c.is_alphanumeric() || c == '_')).filter(|word| word.starts_with(char::is_alphabetic)).map(str::to_owned).collect() };
    let here = [words(line), words(file)].concat();
    // `OuterInner` is what the procedure `Inner` inside `Outer` is called in the game
    let procedures: Vec<&String> = here.windows(2).filter(|two| ["procedure", "function"].contains(&two[0].to_ascii_lowercase().as_str())).map(|two| &two[1]).collect();
    let inner = |name: &str| {
        let name = snake(name);
        let ends = |one: &&&String| name.strip_suffix(&snake(one)).is_some_and(|outer| procedures.iter().any(|other| outer.strip_suffix('_').is_some_and(|outer| outer == snake(other) || outer.starts_with(&format!("{}_", snake(other))))));
        procedures.iter().filter(ends).max_by_key(|one| one.len()).map(|one| one.to_string())
    };
    let shown = |name: &str| match here.iter().find(|word| snake(word) == name) {
        Some(word) => word.clone(),
        None if things.text_name(name).is_some() => camel(things.text_name(name).unwrap_or(name), true),
        None if name.contains('_') => camel(name, things.kind(name).is_some()),
        None => name.to_owned(),
    };
    let mut out = String::new();
    for (n, part) in parts.iter().enumerate() {
        if n > 0 {
            out.push('`');
        }
        // `s0` and `{…}` of the plain text would not help
        if n % 2 == 0 {
            out.push_str(part);
            continue;
        }
        // what has a big letter is a name already, which may have another one here
        let named = part.contains(char::is_uppercase);
        // a line to write instead is as it should be
        if named && part.contains([' ', ';']) {
            out.push_str(part);
            continue;
        }
        let mut rest = *part;
        while let Some(at) = rest.find(|c: char| c.is_ascii_alphabetic()) {
            let len = rest[at..].find(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).unwrap_or(rest.len() - at);
            out.push_str(&rest[..at]);
            let name = &rest[at..at + len];
            match here.iter().find(|word| named && snake(word) == snake(name)) {
                _ if named && here.iter().any(|word| word == name) => out.push_str(name),
                Some(word) if name.contains(char::is_uppercase) => out.push_str(word),
                _ if named => out.push_str(&inner(name).unwrap_or_else(|| name.to_owned())),
                None if inner(name).is_some() => out.push_str(&inner(name).unwrap_or_default()),
                _ => out.push_str(&shown(name)),
            }
            rest = &rest[at + len..];
        }
        out.push_str(rest);
    }
    let unknown = ["nothing is called", "is called `", "there is no ", "there is nobody "].iter().any(|said| message.contains(said));
    if unknown && !message.contains("did you mean") && !message.contains("there is `") {
        let wanted = snake(parts[1]);
        let near = nearest(&wanted, things);
        if !near.is_empty() {
            let near: Vec<String> = near.iter().map(|name| format!("`{}`", camel(name, true))).collect();
            out.push_str(&format!("; did you mean {}?", near.join(" or ")));
        }
    }
    out
}

/// How many letters lie between two names; two that changed places count once.
fn far(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let (mut before, mut row): (Vec<usize>, Vec<usize>) = (Vec::new(), (0..=b.len()).collect());
    for i in 1..=a.len() {
        let mut next = vec![i];
        for j in 1..=b.len() {
            let mut least = (row[j] + 1).min(next[j - 1] + 1).min(row[j - 1] + usize::from(a[i - 1] != b[j - 1]));
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                least = least.min(before[j - 2] + 1);
            }
            next.push(least);
        }
        (before, row) = (row, next);
    }
    row[b.len()]
}

fn nearest<'t>(wanted: &str, things: &'t Things) -> Vec<&'t str> {
    let limit = (wanted.len() / 4).clamp(1, 3);
    let near = things.names().filter(|name| *name != wanted && name.len().abs_diff(wanted.len()) <= limit);
    let mut near: Vec<(usize, &str)> = near.map(|name| (far(wanted, name), name)).filter(|(far, _)| *far <= limit).collect();
    near.sort_unstable();
    let best = near.first().map(|(far, _)| *far);
    near.into_iter().filter(|(far, _)| Some(*far) == best).map(|(_, name)| name).take(3).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pascal::read;

    #[test]
    fn a_name_is_said_as_it_is_written() {
        let things = Things::default();
        let file = "procedure Outer;\n  procedure Inner(n: integer);\nbegin\n  GiveCenterToFactin(Praven, 3);\nend;\n";
        let says = |message: &str| told(message, "  GiveCenterToFactin(Praven, 3);", file, &things);
        assert!(says("there is no script called `giveCenterToFactin`").starts_with("there is no script called `GiveCenterToFactin`"));
        assert_eq!(says("`n` of `OuterInner` is a integer, and this is a text"), "`n` of `Inner` is an integer, and this is a text");
        let more = format!("{file}procedure Foo;\nbegin\nend;\nprocedure Bar;\n  procedure BarFoo;\n  begin\n  end;\nbegin\nend;\n");
        assert_eq!(told("`n` of `BarBarFoo` is wrong", "", &more, &things), "`n` of `BarFoo` is wrong");
        assert_eq!(says("nothing is a `Integr`; a one, a `Town`"), "nothing is an `Integr`; a one, a `Town`");
        assert_eq!(says("`&Inner` stands here, `a && b`"), "`Inner` stands here, `a && b`");
        // what is to be written stands as it does
        assert_eq!(says("`x` is none: `record Praven; x: integer; end;`"), "`x` is none: `record Praven; x: integer; end;`");
    }

    #[test]
    fn slips_say_what_to_write() {
        let mut things = Things::default();
        things.add("troop", "swadian_footman");
        things.add("item", "bread");
        let says = |body: &str| read(&format!("procedure X;\nbegin\n{body}\nend;\n"), &things).unwrap_err().to_string();
        for (body, want) in [
            ("  if a > 5 && b > 3 then c := 1;", "line 3: `&&` is written `and`"),
            ("  if a > 5 || b > 3 then c := 1;", "line 3: `||` is written `or`"),
            ("  if !a then c := 1;", "line 3: `!` is written `not`"),
            ("  a++;", "line 3: `x++` is written `inc(x);`"),
            ("  a := 1;\n  if a = 1 then b := 2\n  elsif a = 2 then b := 3;", "line 5: `elsif` is written `else if`"),
            ("  if a := 5 then b := 1;", "line 3: `=` asks"),
            ("  Pay(5)\n  a := 1;", "line 3: `;` is missing at the end of this line"),
            ("  a := 'x'\n  Pay(5);", "line 3: `;` is missing at the end of this line"),
            ("  for a of towns do Pay(5);", "line 3: `for … in …`"),
        ] {
            assert!(says(body).contains(want), "{body}\n{}", says(body));
        }
        assert!(read("def heal():\n  a = 5\n", &things).unwrap_err().to_string().contains("line 1: a piece of code with a name"));
        // a value may go on in the next line
        read("procedure X;\nbegin\n  a := b\n    + 3;\n  c := d\n    div 2;\n  Pay(a,\n    b);\nend;\n", &things).unwrap();
    }

    #[test]
    fn a_message_has_the_modders_names() {
        let mut things = Things::default();
        things.add("troop", "swadian_footman");
        assert_eq!(
            told("nothing is called `swadian_fotman` here", "  SwadianFotman.level := 5;", "", &things),
            "nothing is called `SwadianFotman` here; did you mean `SwadianFootman`?"
        );
        things.add("menu", "town");
        assert!(told("there is no menu called `twon` to extend", "extend menu Twon;", "", &things).ends_with("did you mean `Town`?"));
        assert_eq!(told("this troop still needs `plural_name`", "end;", "", &things), "this troop still needs `pluralName`");
        assert_eq!(told("the kit has no operation `add_gold`", "", "", &things), "the kit has no operation `add_gold`");
    }
}
