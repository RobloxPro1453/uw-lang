//! What comes to mind first and the game has nothing like: `towns.best by prosperity`, `count(towns where …)`,
//! `Random(towns where …)`, a loop with a `step`, texts put together with a `+`, a number that begins at 0 by itself.

use std::cell::RefCell;

use super::loops::word;
use super::token::{next, Error, Token};
use super::{plain, Line, Node};

/// What is worked out before the line it stands in, and what the line reads then.
const ANSWER: &str = "uw_fits_";
/// Each of those that are gone over: a name in its `where` that nothing else has is one of its own.
const ONE: &str = "uw_one_";
/// A value of a text that holds one of these, till its line is known.
const HELD: &str = "uw_held_";

/// The values in texts that are worked out before their line.
pub(super) type Held = RefCell<Vec<Vec<Token>>>;

fn is(token: Option<&Token>, said: &str) -> bool {
    matches!(token, Some(Token::Word(word)) if word.eq_ignore_ascii_case(said))
}

fn sign(token: Option<&Token>, said: &str) -> bool {
    matches!(token, Some(Token::Sign(sign)) if *sign == said)
}

fn opens(token: &Token) -> i32 {
    match token {
        Token::Sign("(" | "[") => 1,
        Token::Sign(")" | "]") => -1,
        _ => 0,
    }
}

/// The first of `tokens` from `from` on that is not inside brackets opened there, and that is what `found` says; the end
/// of the brackets it stands in ends the search.
fn at_level(tokens: &[Token], from: usize, found: impl Fn(&Token) -> bool) -> usize {
    let mut depth = 0;
    for (n, token) in tokens.iter().enumerate().skip(from) {
        if depth == 0 && (found(token) || opens(token) < 0) {
            return n;
        }
        depth += opens(token);
    }
    tokens.len()
}

/// Where the thing that ends before `end` begins: `MainParty.troops`, `Troop(x).items`, `(a + b)`.
fn begins(tokens: &[Token], end: usize) -> usize {
    let mut at = end;
    while at > 0 {
        let from = at;
        let mut depth = 0;
        while at > 0 && (depth > 0 || opens(&tokens[at - 1]) < 0) {
            at -= 1;
            depth -= opens(&tokens[at]);
        }
        if at > 0 && matches!(tokens[at - 1], Token::Word(_) | Token::Number(_) | Token::Text(_)) {
            at -= 1;
        }
        if at == from || !sign(tokens.get(at.wrapping_sub(1)), ".") {
            break;
        }
        at -= 1;
    }
    at
}

/// One of them: where it stands, and what it asks.
struct Whole {
    from: usize,
    to: usize,
    of: Vec<Token>,
    fits: Option<Vec<Token>>,
    asks: Asks,
}

enum Asks {
    Count,
    Any,
    /// by what, and is it the least of them?
    Most(Vec<Token>, bool),
}

/// The first one in `tokens` that has none in itself.
fn whole(tokens: &[Token], at: usize) -> Result<Option<Whole>, Error> {
    let wrong = |message: &str| Err(Error { line: at, message: message.into() });
    for n in (0..tokens.len()).rev() {
        let dotted = n > 0 && sign(tokens.get(n - 1), ".");
        let least = is(tokens.get(n), "least");
        if dotted && (least || is(tokens.get(n), "best")) && ["by", "where"].iter().any(|said| is(tokens.get(n + 1), said)) {
            let stops = |token: &Token| matches!(token, Token::Sign("," | ";" | "=" | "==" | "!=" | "<" | ">" | "<=" | ">=" | "{" | "}")) || ["by", "where", "and", "or", "then", "do"].iter().any(|said| is(Some(token), said));
            let (mut by, mut fits, mut end) = (None, None, n + 1);
            while is(tokens.get(end), "by") && by.is_none() || is(tokens.get(end), "where") && fits.is_none() {
                let asks = is(tokens.get(end), "where");
                let to = if asks { at_level(tokens, end + 1, |token| is(Some(token), "by") || matches!(token, Token::Sign("," | ";"))) } else { at_level(tokens, end + 1, stops) };
                *(if asks { &mut fits } else { &mut by }) = Some(tokens[end + 1..to].to_vec());
                end = to;
            }
            let from = begins(tokens, n - 1);
            let Some(by) = by.filter(|by| !by.is_empty()) else { return wrong("say by what: `towns.best by prosperity`") };
            return Ok(Some(Whole { from, to: end, of: tokens[from..n - 1].to_vec(), fits, asks: Asks::Most(by, least) }));
        }
        let (counts, any) = (is(tokens.get(n), "count"), is(tokens.get(n), "random"));
        if !dotted && (counts || any) && sign(tokens.get(n + 1), "(") {
            let to = at_level(tokens, n + 2, |token| is(Some(token), "where"));
            if !is(tokens.get(to), "where") || to == n + 2 {
                continue;
            }
            let end = at_level(tokens, to + 1, |_| false);
            if !sign(tokens.get(end), ")") || end == to + 1 {
                return wrong("say which: `count(towns where prosperity > 50)`");
            }
            let asks = if counts { Asks::Count } else { Asks::Any };
            return Ok(Some(Whole { from: n, to: end + 1, of: tokens[n + 2..to].to_vec(), fits: Some(tokens[to + 1..end].to_vec()), asks }));
        }
    }
    Ok(None)
}

/// Is there one of them between these braces? Then it is kept in `held`, and its name stands there.
pub(super) fn hold(inside: &str, held: &Held, code: impl Fn(&[Token]) -> Option<Vec<Token>>) -> Option<String> {
    if ![" where ", ".best ", ".least "].iter().any(|said| inside.contains(said)) {
        return None;
    }
    let (mut tokens, mut rest, mut before) = (Vec::new(), inside, None);
    while let Some(c) = rest.chars().next() {
        let mut len = c.len_utf8();
        if !c.is_whitespace() {
            let (token, long) = next(rest, before)?;
            tokens.push(token);
            len = long;
        }
        before = rest[..len].chars().last();
        rest = &rest[len..];
    }
    let tokens = code(&tokens)?;
    whole(&tokens, 0).map_or(true, |found| found.is_some()).then(|| {
        held.borrow_mut().push(tokens);
        format!("{HELD}{}", held.borrow().len())
    })
}

/// What is written for a card or a procedure.
pub(super) struct Everyday<'h> {
    pub held: &'h Held,
    pub count: usize,
}

impl Everyday<'_> {
    /// A card or a procedure, with each of them worked out in front of its line.
    pub fn lower(&mut self, node: Node) -> Result<Node, Error> {
        let Node::Block { head, body, more } = node else { return Ok(node) };
        self.none_in(&head)?;
        let code = head.tokens.iter().take(2).any(|token| ["fn", "script", "on", "every"].iter().any(|said| is(Some(token), said)));
        let mut body = if code { self.nodes(body)? } else { self.card(body)? };
        if code {
            from_nothing(&head, &mut body);
        }
        Ok(Node::Block { head, body, more })
    }

    fn none_in(&self, line: &Line) -> Result<(), Error> {
        let mut tokens = line.tokens.clone();
        let there = self.unheld(&mut tokens, line.at, &mut Vec::new())? || whole(&line.tokens, line.at)?.is_some();
        if there {
            return Err(Error { line: line.at, message: "this goes over many things, so it stands in a line of code: keep its answer in a variable first, `best := towns.best by prosperity;`".into() });
        }
        Ok(())
    }

    fn card(&mut self, body: Vec<Node>) -> Result<Vec<Node>, Error> {
        body.into_iter()
            .map(|node| match node {
                Node::Block { head, body, more } => {
                    self.none_in(&head)?;
                    let mut body = self.nodes(body)?;
                    from_nothing(&head, &mut body);
                    Ok(Node::Block { head, body, more })
                }
                Node::Line(line) => self.none_in(&line).map(|()| Node::Line(line)),
                node => Ok(node),
            })
            .collect()
    }

    fn nodes(&mut self, nodes: Vec<Node>) -> Result<Vec<Node>, Error> {
        let mut out: Vec<Node> = Vec::new();
        // where the `if` begins that an `else` goes on with
        let mut chain = 0;
        for node in nodes {
            match node {
                Node::Line(mut line) => {
                    let mut before = Vec::new();
                    self.line(&mut line, &mut before)?;
                    out.append(&mut before);
                    out.push(Node::Line(line));
                }
                Node::Block { mut head, body, more } => {
                    let mut before = Vec::new();
                    self.line(&mut head, &mut before)?;
                    if !more {
                        chain = out.len();
                    }
                    let long = before.len();
                    out.splice(chain..chain, before);
                    chain += long;
                    let body = self.nodes(body)?;
                    out.push(Node::Block { head, body, more });
                }
                node => out.push(node),
            }
        }
        Ok(out)
    }

    /// The values of the line's texts that were held back, as they are read then. Were there any?
    fn unheld(&self, tokens: &mut [Token], at: usize, texts: &mut Vec<(usize, String, Vec<Token>)>) -> Result<bool, Error> {
        for (n, token) in tokens.iter().enumerate() {
            let Token::Text(text) = token else { continue };
            for (from, _) in text.match_indices(HELD) {
                let name: String = text[from..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
                let held = name[HELD.len()..].parse::<usize>().ok().and_then(|n| self.held.borrow().get(n.wrapping_sub(1)).cloned());
                whole(held.as_deref().unwrap_or_default(), at)?;
                texts.extend(held.map(|held| (n, name, held)));
            }
        }
        Ok(!texts.is_empty())
    }

    fn line(&mut self, line: &mut Line, before: &mut Vec<Node>) -> Result<(), Error> {
        let mut texts = Vec::new();
        self.unheld(&mut line.tokens, line.at, &mut texts)?;
        for (n, name, mut held) in texts {
            self.answered(&mut held, line.at, before)?;
            if let Token::Text(text) = &mut line.tokens[n] {
                *text = text.replacen(&name, &plain::tokens(&held), 1);
            }
        }
        self.answered(&mut line.tokens, line.at, before)
    }

    /// Every one of them in `tokens` is worked out in lines of its own.
    fn answered(&mut self, tokens: &mut Vec<Token>, at: usize, before: &mut Vec<Node>) -> Result<(), Error> {
        while let Some(Whole { from, to, mut of, fits, asks }) = whole(tokens, at)? {
            self.count += 1;
            let n = self.count;
            let [answer, one, far, now] = [ANSWER, ONE, "uw_far_", "uw_now_"].map(|name| word(format!("{name}{n}")));
            let number = |n: &str| Token::Number(n.into());
            let set = |name: &Token, value: Vec<Token>| Node::Line(Line { at, tokens: [name.clone(), Token::Sign("=")].into_iter().chain(value).collect(), note: None });
            let more = |name: &Token| Node::Line(Line { at, tokens: vec![name.clone(), Token::Sign("+="), number("1")], note: None });
            let when = |test: Vec<Token>, body: Vec<Node>| Node::Block { head: Line { at, tokens: [word("if")].into_iter().chain(test).collect(), note: None }, body, more: false };
            let mut head = vec![word("for"), one.clone(), word("in")];
            head.append(&mut of);
            head.extend(fits.into_iter().flat_map(|fits| [word("where")].into_iter().chain(fits)));
            let body = match asks {
                Asks::Count => {
                    before.push(set(&answer, vec![number("0")]));
                    vec![more(&answer)]
                }
                // each has the same chance to be the last one that is taken
                Asks::Any => {
                    before.extend([set(&answer, vec![word("none")]), set(&far, vec![number("0")])]);
                    let any = vec![word("random"), Token::Sign("("), far.clone(), Token::Sign(")")];
                    vec![more(&far), set(&now, any), when(vec![now.clone(), Token::Sign("=="), number("0")], vec![set(&answer, vec![one.clone()])])]
                }
                Asks::Most(by, least) => {
                    before.extend([set(&answer, vec![word("none")]), set(&far, vec![number("0")])]);
                    let better = vec![answer.clone(), Token::Sign("=="), word("none"), word("or"), now.clone(), Token::Sign(if least { "<" } else { ">" }), far.clone()];
                    vec![set(&now, by), when(better, vec![set(&far, vec![now.clone()]), set(&answer, vec![one.clone()])])]
                }
            };
            before.push(Node::Block { head: Line { at, tokens: head, note: None }, body, more: false });
            tokens.splice(from..to, [answer]);
        }
        Ok(())
    }
}

/// `deep: integer;` that is asked before a line gives it something begins at 0, as everybody thinks.
fn from_nothing(head: &Line, body: &mut Vec<Node>) {
    let told = body.iter().take_while(|node| matches!(node, Node::Line(line) if matches!(line.tokens.first(), Some(Token::Word(first)) if first == "var" || first == "given"))).count();
    let mut new = Vec::new();
    for node in &body[..told] {
        let Node::Line(line) = node else { continue };
        for part in line.tokens[1..].split(|token| *token == Token::Sign(",")) {
            if let [Token::Word(name), Token::Sign("="), Token::Word(kind)] = part
                && ["integer", "real", "boolean"].contains(&kind.as_str())
                // what it is given has a value
                && !head.tokens.contains(&part[0])
                && asked_first(&body[told..], name) == Some(true)
            {
                new.push(Node::Line(Line { at: line.at, tokens: vec![word(name.as_str()), Token::Sign("="), Token::Number("0".into())], note: None }));
            }
        }
    }
    body.splice(told..told, new);
}

/// Does the first line that says `name` only ask for it? `None`: no line does.
fn asked_first(nodes: &[Node], name: &str) -> Option<bool> {
    let has = |token: &Token| match token {
        Token::Word(word) => word == name,
        Token::Text(text) => text.split('{').skip(1).any(|part| part.split(['}', '?']).next().is_some_and(|value| value.split(|c: char| !c.is_ascii_alphanumeric() && c != '_').any(|word| word == name))),
        _ => false,
    };
    let asks = |line: &Line| {
        let first = line.tokens.iter().position(has)?;
        let tokens = &line.tokens;
        // given something here, by the line or by what it calls
        let set = first == 0 && sign(tokens.get(1), "=") && !tokens[1..].iter().any(has);
        let turns = is(tokens.first(), "for") && first == 1;
        let handed = matches!(tokens[first], Token::Word(_)) && first > 0 && ["(", ","].iter().any(|said| sign(tokens.get(first - 1), said)) && [")", ","].iter().any(|said| sign(tokens.get(first + 1), said));
        Some(!set && !turns && !(handed && !is(tokens.first(), "inc") && !is(tokens.first(), "dec") && !is(tokens.first(), "message")))
    };
    nodes.iter().find_map(|node| match node {
        Node::Line(line) => asks(line),
        Node::Block { head, body, .. } => asks(head).or_else(|| asked_first(body, name)),
        _ => None,
    })
}

/// `for n in 0..101 step 10`: how far it goes each time, taken out of the head.
pub(super) fn step(tokens: &mut Vec<Token>, at: usize) -> Result<Option<Vec<Token>>, Error> {
    let end = |n: usize| tokens.get(n).is_some_and(|token| matches!(token, Token::Word(_) | Token::Number(_) | Token::Sign(")" | "]")));
    let Some(n) = (5..tokens.len().saturating_sub(1)).find(|n| is(tokens.get(*n), "step") && end(n - 1) && !matches!(tokens[n + 1], Token::Sign(sign) if sign != "(")) else { return Ok(None) };
    if at_level(tokens, 3, |token| *token == Token::Sign("..")) > n {
        return Err(Error { line: at, message: "only a loop that counts has a `step`: `for n := 0 to 100 step 10 do`".into() });
    }
    let by = tokens.split_off(n)[1..].to_vec();
    match by.as_slice() {
        [Token::Number(number)] if number.contains('.') => Err(Error { line: at, message: "a loop counts in whole steps: count more of them and divide, `for n := 0 to 10 do x := n / 10;`".into() }),
        [Token::Number(number)] if number.starts_with('-') || number.trim_start_matches('0').is_empty() => Err(Error { line: at, message: "a step is 1 or more; downwards it is `for n := 100 downto 0 step 10 do`".into() }),
        _ => Ok(Some(by)),
    }
}

/// `'red' + ' and ' + colour` is the one text `'red and {colour}'`. `value`: what stands between braces for a value.
pub(super) fn joined(tokens: &mut Vec<(usize, Token)>, value: impl Fn(&str) -> Option<String>) -> Result<(), Error> {
    let plus = |tokens: &[(usize, Token)], n: usize| tokens.get(n).is_some_and(|(_, token)| *token == Token::Sign("+"));
    let mut n = 0;
    while n < tokens.len() {
        if !matches!(tokens[n].1, Token::Text(_)) || !(plus(tokens, n + 1) || n > 0 && plus(tokens, n - 1)) {
            n += 1;
            continue;
        }
        let ends = |token: &Token| {
            matches!(token, Token::Sign("," | ";" | ":=" | ":" | "=" | "<>" | "<" | ">" | "<=" | ">=" | "+=" | ".."))
                || matches!(token, Token::Word(word) if ["and", "or", "not", "in", "then", "do", "else", "end", "of", "to", "return", "say", "message", "until", "if", "when", "where", "size", "at", "color"].contains(&word.to_ascii_lowercase().as_str()))
        };
        let (mut from, mut depth) = (n, 0);
        while from > 0 && (depth > 0 || !ends(&tokens[from - 1].1) && opens(&tokens[from - 1].1) <= 0) {
            from -= 1;
            depth -= opens(&tokens[from].1);
        }
        let line = tokens[n].0;
        let rest: Vec<Token> = tokens[from..].iter().map(|(_, token)| token.clone()).collect();
        let to = from + at_level(&rest, 0, ends);
        let mut parts: Vec<Vec<Token>> = vec![Vec::new()];
        for (_, token) in &tokens[from..to] {
            depth += opens(token);
            // what stands before the first text is one value
            let first = parts.len() == 1 && !matches!(parts[0].as_slice(), [] | [Token::Text(_)]) && !matches!(tokens[n].1, Token::Text(_) if parts[0].is_empty());
            let counts = first && from + parts[0].len() + 1 < n;
            if depth == 0 && *token == Token::Sign("+") && !counts {
                parts.push(Vec::new());
            } else {
                parts.last_mut().expect("one part").push(token.clone());
            }
        }
        let mut text = String::new();
        for part in &parts {
            match part.as_slice() {
                [Token::Text(one)] => text.push_str(one),
                [] => return Err(Error { line, message: "something is missing beside this `+`".into() }),
                part if part.iter().any(|token| matches!(token, Token::Text(_))) => return Err(Error { line, message: "keep this in a variable first, and put that into the text: `'… {name} …'`".into() }),
                part => {
                    let said = plain::tokens(part);
                    text.push_str(&format!("{{{}}}", value(&said).unwrap_or(said)));
                }
            }
        }
        tokens.splice(from..to, [(line, Token::Text(text))]);
        n = from + 1;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::pascal::{read, Things};

    fn plain(body: &str) -> String {
        read(&format!("procedure P;\nvar\n  n: integer;\nbegin\n{body}\nend;\n"), &Things::default()).unwrap_or_else(|error| error.to_string())
    }

    #[test]
    fn what_goes_over_many_stands_before_its_line() {
        let text = plain("  n := 1;\n  if count(towns where prosperity > n) > 3 then n := 2;");
        let (count, asks) = (text.find("for uw_one_1 in towns where prosperity > n"), text.find("if uw_fits_1 > 3"));
        assert!(count.is_some() && count < asks, "{text}");
        // an `else if` is worked out before the whole chain, or it would tear it apart
        let text = plain("  if n > 3 then n := 2\n  else if count(towns where prosperity > 5) > 1 then n := 3;");
        assert!(text.find("for uw_one_1") < text.find("if n > 3"), "{text}");
        // a loop asks anew each time
        let text = plain("  while count(towns where prosperity > n) > 3 do\n    inc(n);");
        assert!(text.find("for loop_") < text.find("for uw_one_1"), "{text}");
        let text = plain("  message('{count(towns where prosperity > 50)} and {(towns.best by prosperity).name}.');");
        assert!(text.contains("{uw_fits_1} and {(uw_fits_2).name}."), "{text}");
        assert!(plain("  n := towns.best where prosperity > 5;").contains("line 5: say by what"));
    }

    #[test]
    fn a_loop_goes_in_steps() {
        let text = plain("  for i := 0 to 100 step 10 do n := i;");
        assert!(text.contains("in 0..(101 - 0 + 10 - 1) / 10") && text.contains("i = 0 + loop_turns_1 * 10"), "{text}");
        for (loop_, said) in [("0 to 5 step 0", "a step is 1 or more"), ("0 to 5 step 0.5", "whole steps")] {
            assert!(plain(&format!("  for i := {loop_} do n := i;")).contains(said), "{loop_}");
        }
        // it is a name like any other
        assert!(!plain("  for i := 0 to step do n := i;").contains("loop_turns"));
    }

    #[test]
    fn texts_are_put_together() {
        assert!(plain("  message('a' + 'b' + n + ' c');").contains("\"ab{n} c\""));
        assert!(plain("  message(n + 1 + ' of ' + n * 2);").contains("\"{n + 1} of {n * 2}\""));
        assert!(plain("  message('a' + );").contains("something is missing beside this `+`"));
        assert!(plain("  message('a' + F('b'));").contains("in a variable first"));
    }

    #[test]
    fn a_number_nobody_set_begins_at_nothing() {
        assert!(plain("  inc(n);").contains("n = 0\n"));
        assert!(!plain("  n := 5;\n  inc(n);").contains("n = 0\n"));
        // what is called may set it
        assert!(!plain("  Halves(9, n);").contains("n = 0\n"));
    }

    #[test]
    fn a_function_answers_by_its_name() {
        let text = read("function Twice(n: integer): integer;\nbegin\n  Twice := n * 2;\nend;\n", &Things::default()).expect("fine");
        assert!(text.contains("reg0 = n * 2") && !text.contains("n = 0"), "{text}");
    }
}
