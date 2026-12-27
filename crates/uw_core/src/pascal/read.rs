//! Pascal as the compiler's plain text.

use super::plain;
use super::token::{camel, next, snake, text_end, Error, Token};
use super::write::WORDS;
use super::{Line, Node, Things};

/// Blocks and brackets may nest this deep.
const MAX_DEPTH: usize = 100;

pub fn read(text: &str, things: &Things) -> Result<String, Error> {
    read_lines(text, things).map(|(plain, _)| plain)
}

/// And for each line of the plain text the one of `text` it says.
pub fn read_lines(text: &str, things: &Things) -> Result<(String, Vec<usize>), Error> {
    let Some(lines) = super::later::origin(text) else { return read_as_it_is(text, things) };
    let from = |line: usize| lines.get(line.wrapping_sub(1)).copied().unwrap_or(line);
    match read_as_it_is(text, things) {
        Ok((plain, at)) => Ok((plain, at.into_iter().map(from).collect())),
        Err(error) => Err(Error { line: from(error.line), ..error }),
    }
}

fn read_as_it_is(text: &str, things: &Things) -> Result<(String, Vec<usize>), Error> {
    let held = super::everyday::Held::default();
    let mut reader = Reader { tokens: tokens(text, things, &held)?, at: 0, things, depth: 0 };
    let mut everyday = super::everyday::Everyday { held: &held, count: 0 };
    let mut nodes = Vec::new();
    while !reader.done() {
        let node = reader.top()?;
        let text = match &node {
            Node::Block { head, .. } => head.tokens.iter().find_map(|token| match token {
                Token::Word(name) if things.text_name(name).is_some() => crate::native::text_answer(name).map(|(_, number)| format!("s{number}")),
                _ => None,
            }),
            _ => None,
        };
        nodes.push(everyday.lower(super::loops::lower(node, text.as_deref())?)?);
    }
    Ok(plain::print_lines(&nodes))
}

/// One that stands among code, or in what is no procedure; those at their place are gone by now (`inner.rs`).
fn not_a_procedure(line: &Line) -> Result<(), Error> {
    match &line.tokens[..] {
        [Token::Word(kind), Token::Word(name), ..] if matches!(kind.as_str(), "procedure" | "function") => {
            Reader::error(line.at, format!("`{}` cannot stand here: a {kind} inside another one stands above its `begin`, and every other one stands by itself", camel(&snake(name.trim_start_matches('&')), true)))
        }
        _ => Ok(()),
    }
}

/// Words that go on behind a value, with or without a blank: `case 'a'else`.
fn goes_on(word: &str) -> bool {
    ["and", "div", "do", "downto", "else", "end", "in", "mod", "of", "or", "then", "to", "until"].contains(&word.to_ascii_lowercase().as_str())
}

fn tokens(text: &str, things: &Things, held: &super::everyday::Held) -> Result<Vec<(usize, Token)>, Error> {
    let mut out = Vec::new();
    let (mut rest, mut line, mut before) = (text.trim_start_matches('\u{feff}'), 1, None);
    // the register the function being read answers with a text in
    let mut answer: Option<String> = None;
    // the function being read: its answer goes by its name too
    let mut function = String::new();
    let value = |value: &str| {
        super::everyday::hold(value, held, |tokens| Reader { tokens: Vec::new(), at: 0, things, depth: 0 }.code(tokens, 1).ok()).or_else(|| value_meant(value, things))
    };
    while let Some(c) = rest.chars().next() {
        let mut token = None;
        let len = if c.is_whitespace() {
            c.len_utf8()
        } else if rest.starts_with("//") {
            rest.find('\n').unwrap_or(rest.len())
        } else if rest.starts_with("(*") {
            rest.find("*)").ok_or(Error { line, message: "this comment has no closing `*)`".into() })? + 2
        } else if c == '\'' || c == '"' {
            let len = text_end(rest, true).ok_or(Error { line, message: format!("this text has no closing `{c}`") })?;
            if c == '\'' && let Some(word) = rest[len..].split(|c: char| !c.is_ascii_alphabetic()).next().filter(|word| !word.is_empty() && !goes_on(word)) {
                let before = rest[1..len - 1].rsplit(|c: char| !c.is_ascii_alphabetic()).next().unwrap_or_default();
                return Err(Error { line, message: format!("this text ends before `{word}`: a `'` inside it is written twice, `{before}''{word}`") });
            }
            let inside = rest[1..len - 1].replace(&format!("{c}{c}"), &c.to_string());
            token = Some(Token::Text(between_braces(&unquoted(&escaped(&inside)), |inside| match &answer {
                Some(register) if inside == "result" => Some(register.clone()),
                _ => value(inside),
            })));
            len
        } else {
            let (mut found, len) = next(rest, before).ok_or(Error { line, message: format!("`{c}` does not belong here") })?;
            if let Token::Word(word) = &mut found {
                if word == crate::native::BARE_REG0 {
                    return Err(Error { line, message: format!("there is no `{word}`; the registers are `reg0`, `reg1` … `reg127`") });
                }
                match out.last() {
                    Some((_, Token::Word(kind))) if kind.eq_ignore_ascii_case("function") => function.clone_from(word),
                    Some((_, Token::Word(kind))) if kind.eq_ignore_ascii_case("procedure") => function.clear(),
                    Some((_, Token::Sign("."))) => {}
                    _ if word.eq_ignore_ascii_case(&function) && rest[len..].trim_start().starts_with(":=") => "result".clone_into(word),
                    _ => {}
                }
                if matches!(before, None | Some('\n')) && !word.eq_ignore_ascii_case("begin") && !word.eq_ignore_ascii_case("var") {
                    answer = None;
                }
                if matches!(out.last(), Some((_, Token::Word(kind))) if kind.eq_ignore_ascii_case("procedure") || kind.eq_ignore_ascii_case("function"))
                    && let Some(script) = things.text_script(&snake(word))
                {
                    answer = crate::native::text_answer(script).map(|(_, number)| format!("s{number}"));
                    *word = script.to_owned();
                } else if let Some(register) = answer.as_ref().filter(|_| word.eq_ignore_ascii_case("result") && !matches!(out.last(), Some((_, Token::Sign("."))))) {
                    word.clone_from(register);
                } else if answer.is_none() && word == "reg0" && !matches!(out.last(), Some((_, Token::Sign(".")))) {
                    // the register by its own name is no answer, only `result` is
                    crate::native::BARE_REG0.clone_into(word);
                }
            }
            token = Some(found);
            len
        };
        out.extend(token.map(|token| (line, token)));
        line += rest[..len].matches('\n').count();
        before = rest[..len].chars().next_back();
        rest = &rest[len..];
    }
    super::hints::foreign(&out)?;
    super::everyday::joined(&mut out, value)?;
    super::missions::said(super::quests::said(out, things)?, things)
}

/// The text as the plain form holds it: a `"` stands behind a `\`.
fn escaped(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                out.push(c);
                out.extend(chars.next());
            }
            '"' => out.push_str("\\\""),
            c => out.push(c),
        }
    }
    out
}

struct Reader<'t> {
    tokens: Vec<(usize, Token)>,
    at: usize,
    things: &'t Things,
    depth: usize,
}

/// How a statement's words ended.
#[derive(PartialEq, Clone, Copy)]
enum End {
    Semicolon,
    Do,
    Then,
    Begin,
    /// `end` or `else` comes next, which need no `;` before them
    Other,
}

impl Reader<'_> {
    fn done(&self) -> bool {
        self.at >= self.tokens.len()
    }

    fn line(&self) -> usize {
        self.tokens.get(self.at).or(self.tokens.last()).map_or(1, |(line, _)| *line)
    }

    fn word(&self) -> Option<String> {
        match self.tokens.get(self.at) {
            Some((_, Token::Word(word))) if !word.starts_with('&') => Some(word.to_ascii_lowercase()),
            _ => None,
        }
    }

    fn take(&mut self, word: &str) -> bool {
        let hit = self.word().as_deref() == Some(word);
        self.at += usize::from(hit);
        hit
    }

    fn sign(&mut self, sign: &str) -> bool {
        let hit = matches!(self.tokens.get(self.at), Some((_, Token::Sign(s))) if *s == sign);
        self.at += usize::from(hit);
        hit
    }

    fn error<T>(line: usize, message: impl Into<String>) -> Result<T, Error> {
        Err(Error { line, message: message.into() })
    }

    /// The words up to the end of a statement, or of a block's head.
    fn words(&mut self) -> Result<(Line, End), Error> {
        let at = self.line();
        let mut out = Line { at, ..Line::default() };
        let mut open: Vec<&str> = Vec::new();
        while let Some((line, token)) = self.tokens.get(self.at).cloned() {
            if let Token::Sign(sign) = &token {
                match *sign {
                    "(" | "[" => open.push(sign),
                    ")" | "]" => {
                        let fits = matches!((open.pop(), *sign), (Some("("), ")") | (Some("["), "]"));
                        if !fits {
                            return Self::error(line, format!("this `{sign}` closes nothing"));
                        }
                    }
                    "{" | "}" => return Self::error(line, format!("`{sign}` does not belong here; a block is `begin … end`")),
                    ";" if open.is_empty() => {
                        self.at += 1;
                        return Ok((out, End::Semicolon));
                    }
                    _ => {}
                }
            }
            if let Some(word) = self.word() {
                let end = match word.as_str() {
                    "do" => End::Do,
                    "then" => End::Then,
                    "begin" => End::Begin,
                    "end" | "else" if !out.tokens.is_empty() => End::Other,
                    _ => End::Semicolon,
                };
                if end != End::Semicolon {
                    if !open.is_empty() {
                        return Self::error(line, format!("a bracket is not closed before `{word}`"));
                    }
                    self.at += usize::from(matches!(end, End::Do | End::Then));
                    return Ok((out, end));
                }
            }
            if open.is_empty() && self.at > 0 && self.tokens[self.at - 1].0 < line && super::hints::runs_on(&out.tokens, &token) {
                return Self::error(self.tokens[self.at - 1].0, "`;` is missing at the end of this line");
            }
            out.tokens.push(token);
            self.at += 1;
        }
        Self::error(self.line(), if open.is_empty() { "`;` is missing at the end" } else { "a bracket is not closed" })
    }

    fn top(&mut self) -> Result<Node, Error> {
        let at = self.line();
        match self.word().as_deref() {
            Some("on" | "every") => return self.statement(true, false),
            Some("begin") => return Self::error(at, "this `begin` belongs to nothing: before it stands the first line of a card or procedure (`procedure Pay;`), or one that ends in `do` (`every 1 hour do`)"),
            Some("end") => return Self::error(at, "this `end` closes nothing: there is one more `end` than `begin` above it"),
            Some("var") => return Self::error(at, "the variables of a procedure stand between its first line and its `begin`; one the whole game knows needs no `var`: `global.gold := 5`"),
            _ => {}
        }
        let (mut line, end) = self.words()?;
        if matches!(end, End::Do | End::Then | End::Other) {
            return Self::error(at, "only cards and procedures stand here: `menu Camp;`, `procedure Pay;`");
        }
        let kind = match line.tokens.first() {
            Some(Token::Word(word)) => snake(word),
            Some(Token::Sign("#")) => return Self::error(at, "a note begins with `//`: `// my first mod`"),
            _ => return Self::error(at, "a card begins with what it is: `troop`, `item`, `menu`, `procedure` …"),
        };
        if kind == "extend" {
            // `extend menu Camp;` is a card's first line behind one more word
            line.tokens.remove(0);
            let kind = line.tokens.first().and_then(|token| if let Token::Word(word) = token { Some(snake(word)) } else { None }).unwrap_or_default();
            let begin = if matches!(kind.as_str(), "procedure" | "function") { self.variables()? } else { Vec::new() };
            let mut told = Vec::new();
            // `extend function PriceOf(place: Town): integer;`: what the game hands over may be said again
            if matches!(kind.as_str(), "procedure" | "function") && matches!(line.tokens.get(2), Some(Token::Sign("(" | ":"))) {
                let taken = parameters(line.tokens.split_off(2), at)?;
                if !taken.given.is_empty() {
                    return Self::error(at, "what the game's own procedure is given is the game's to say: here nothing can be left out or come back");
                }
                told.splice(0..0, taken.told);
            }
            if self.word().as_deref() != Some("begin") || line.tokens.len() != 2 {
                return Self::error(at, "what is added to a thing of the game is written like this: `extend menu Camp;`, then `begin … end;`");
            }
            line.tokens.iter_mut().for_each(lower);
            let code = matches!(kind.as_str(), "procedure" | "function");
            if code {
                line.tokens[0] = Token::Word("fn".into());
            }
            line.tokens.insert(0, Token::Word("extend".into()));
            let mut body = self.block(code, false)?;
            body.splice(0..0, told_node(at, &told).into_iter().chain(begin));
            self.sign(";");
            return Ok(Node::Block { head: line, body, more: false });
        }
        let taking = matches!(kind.as_str(), "procedure" | "function");
        let gives = |token: &Token| !taking && *token == Token::Sign(":=") || kind == "const" && *token == Token::Sign("=");
        let given = line.tokens.iter().position(gives);
        if let Some(given) = given {
            // `string Hello := 'Hello';`, `const wage = 5;`
            let value = line.tokens.split_off(given + 1);
            line.tokens.pop();
            for token in &mut line.tokens {
                lower(token);
            }
            if given == 1 || kind == "const" {
                line.tokens.push(Token::Sign("="));
            }
            line.tokens.extend(if kind == "const" { self.code(&value, at)? } else { self.value(&value, at)? });
            return Ok(Node::Line(line));
        }
        let begin = self.variables()?;
        let (mut told, mut given) = (Vec::new(), Vec::new());
        if self.word().as_deref() != Some("begin") {
            let line = Line { tokens: self.code(&line.tokens, at)?, ..line };
            return Ok(Node::Line(line));
        }
        let code = matches!(kind.as_str(), "procedure" | "function" | "talk");
        let mut rest = line.tokens.split_off(line.tokens.len().min(2));
        for token in &mut line.tokens {
            lower(token);
        }
        if !code && matches!(rest.as_slice(), [Token::Word(word), Token::Word(_)] if word.eq_ignore_ascii_case("like")) {
            // `troop RedGuard like SwadianFootman;`: a card of the same kind, by its name alone
            rest.iter_mut().for_each(lower);
            line.tokens.append(&mut rest);
        } else if matches!(kind.as_str(), "procedure" | "function") {
            line.tokens[0] = Token::Word("fn".into());
            // `(): Troop`: a number and a text say so themselves
            let answer = match rest.as_slice() {
                [.., Token::Sign(":"), Token::Word(kind)] if !matches!(snake(kind).as_str(), "integer" | "number" | "boolean" | "text" | "string") => Some(snake(kind)),
                _ => None,
            };
            let taken = parameters(rest, at)?;
            told.extend(answer.map(|kind| ("result".to_owned(), kind)));
            line.tokens.extend(taken.names);
            told.splice(0..0, taken.told);
            for (name, value) in taken.given {
                let mut tokens = vec![Token::Word("given".into()), Token::Word(name)];
                if let Some(value) = value {
                    tokens.push(Token::Sign("="));
                    tokens.extend(self.code(&value, at)?);
                }
                given.push(Node::Line(Line { at, tokens, note: None }));
            }
        } else {
            line.tokens.extend(self.code(&rest, at)?);
        }
        let mut body = self.block(code, false)?;
        body.splice(0..0, told_node(at, &told).into_iter().chain(given).chain(begin));
        self.sign(";");
        Ok(Node::Block { head: line, body, more: false })
    }

    /// `var a, b: Troop;` says what a variable is.
    /// Each is told in a line of its own, so that what is wrong with it is said there. What they begin with
    /// (`best: integer := 5`) follows them.
    fn variables(&mut self) -> Result<Vec<Node>, Error> {
        let (mut out, mut begin) = (Vec::new(), Vec::new());
        if !self.take("var") {
            return Ok(out);
        }
        while !matches!(self.word().as_deref(), Some("begin") | None) {
            let at = self.line();
            let (told, first) = self.variable(false)?;
            out.extend(told_node(at, &told));
            begin.extend(first);
        }
        out.extend(begin);
        Ok(out)
    }

    /// `best, worst: integer := 5;`; `inside` a block `var best := 5;` too, which its value tells enough of.
    fn variable(&mut self, inside: bool) -> Result<Told, Error> {
        let mut begin = Vec::new();
        let at = self.line();
        let (mut line, end) = self.words()?;
        not_a_procedure(&line)?;
        let value = line.tokens.iter().position(|token| *token == Token::Sign(":=")).map(|n| line.tokens.split_off(n));
        let plain = inside && value.is_some() && matches!(line.tokens[..], [Token::Word(_)]);
        if end != End::Semicolon || !(plain || line.tokens.contains(&Token::Sign(":"))) {
            return Self::error(at, "a variable is told like this: `var town: Town;`");
        }
        if plain {
            line.tokens.extend(value.unwrap_or_default());
            return Ok((Vec::new(), vec![Node::Line(Line { at, tokens: self.code(&line.tokens, at)?, note: None })]));
        }
        let told = parameters(line.tokens, at)?.told;
        if let Some(value) = value {
            if told.iter().any(|(_, kind)| kind.contains(' ')) {
                return Self::error(at, "a list begins empty; what stands in it is given behind the `begin`");
            }
            for (name, _) in &told {
                let tokens = [&[Token::Word(name.clone())], &value[..]].concat();
                begin.push(Node::Line(Line { at, tokens: self.code(&tokens, at)?, note: None }));
            }
        }
        Ok((told, begin))
    }

    /// `begin … end`
    fn block(&mut self, code: bool, asks: bool) -> Result<Vec<Node>, Error> {
        let from = self.line();
        self.take("begin");
        if self.depth > MAX_DEPTH {
            return Self::error(from, "this is nested too deep");
        }
        self.depth += 1;
        let mut out = Vec::new();
        loop {
            if self.done() {
                return Self::error(self.line(), format!("`end` is missing for the `begin` in line {from}"));
            }
            if self.sign(";") {
                continue;
            }
            if self.take("end") {
                break;
            }
            // `var lord: Troop := RandomLord;` among what is done
            if code && self.word().as_deref() == Some("var") {
                let at = self.line();
                self.at += 1;
                let (told, begin) = self.variable(true)?;
                out.extend(told_node(at, &told));
                out.extend(begin);
                continue;
            }
            let node = self.statement(code, asks)?;
            if matches!(&node, Node::Block { more: true, .. }) && !matches!(out.last(), Some(Node::Block { .. })) {
                return Self::error(self.line(), "this `else` has no `if`");
            }
            out.push(node);
        }
        self.depth -= 1;
        Ok(out)
    }

    fn statement(&mut self, code: bool, asks: bool) -> Result<Node, Error> {
        let at = self.line();
        let more = self.take("else");
        let first = self.word().unwrap_or_default();
        let opens = matches!(first.as_str(), "if" | "for" | "while" | "on" | "every" | "option" | "operations" | "attempt" | "say" | "reply" | "when");
        if more && first != "if" {
            // a plain `else`
            let body = self.body()?;
            return Ok(Node::Block { head: Line { at, tokens: vec![Token::Word("else".into())], note: None }, body, more });
        }
        if code && first == "repeat" {
            self.at += 1;
            return self.repeat(at);
        }
        if code && first == "case" {
            self.at += 1;
            return self.case(at);
        }
        // `questions:` in a talk, where a `goto questions` comes back to
        if code && !more && matches!(self.tokens.get(self.at + 1), Some((_, Token::Sign(":")))) && !first.is_empty() {
            self.at += 2;
            return Ok(Node::Line(Line { at, tokens: vec![Token::Word("point".into()), Token::Word(snake(&first_said(&self.tokens[self.at - 2].1)))], note: None }));
        }
        let (mut line, end) = self.words()?;
        line.at = at;
        if code && !more && first == "spawn"
            && let Some(node) = self.spawned(&line)?
        {
            return Ok(node);
        }
        // `for barrel in props of Barrel do`
        if first == "for" && let Some(n) = (3..line.tokens.len()).find(|n| [(n - 1, "props"), (*n, "of")].iter().all(|(n, said)| matches!(&line.tokens[*n], Token::Word(word) if word.eq_ignore_ascii_case(said)))) {
            let end = (n + 1..line.tokens.len()).find(|n| matches!(&line.tokens[*n], Token::Word(word) if ["where", "backwards"].contains(&word.to_ascii_lowercase().as_str()))).unwrap_or(line.tokens.len());
            line.tokens[n] = Token::Sign("(");
            line.tokens.insert(end, Token::Sign(")"));
        }
        // `runners.sort by level;`, `runners.sort by level backwards;`
        if code && let Some(n) = (2..line.tokens.len()).find(|n| line.tokens[n - 1] == Token::Sign(".") && matches!(&line.tokens[*n], Token::Word(word) if word.eq_ignore_ascii_case("sort"))) {
            let is = |token: Option<&Token>, said: &str| matches!(token, Some(Token::Word(word)) if word.eq_ignore_ascii_case(said));
            if is(line.tokens.last(), "backwards") {
                line.tokens.pop();
                line.tokens[n] = Token::Word("sort_backwards".into());
            }
            if is(line.tokens.get(n + 1), "by") {
                if line.tokens.len() == n + 2 {
                    return Self::error(at, "say what the list is sorted by: `runners.sort by level;`");
                }
                line.tokens[n + 1] = Token::Sign("(");
                line.tokens.push(Token::Sign(")"));
            }
        }
        // `for var i := 1 to 5 do`: it is told by that anyway
        if first == "for" && line.tokens.len() > 3 && matches!(line.tokens.get(1), Some(Token::Word(word)) if word.eq_ignore_ascii_case("var")) {
            line.tokens.remove(1);
        }
        // `every 1 hour do var n: integer; begin … end;`
        let told_at = self.line();
        let begin = if end == End::Do && matches!(first.as_str(), "on" | "every" | "option" | "reply" | "say") { self.variables()? } else { Vec::new() };
        if !begin.is_empty() && self.word().as_deref() != Some("begin") {
            return Self::error(told_at, "`begin` is missing after these variables");
        }
        if matches!((first.as_str(), end), ("if", End::Then) | ("while", End::Do)) {
            let mut open = 0i32;
            for token in &line.tokens {
                match token {
                    Token::Sign("(" | "[") => open += 1,
                    Token::Sign(")" | "]") => open -= 1,
                    Token::Sign(":=") if open == 0 => return Self::error(at, format!("`=` asks whether two are the same, `:=` gives a value: `{first} gold = 5 …`")),
                    _ => {}
                }
            }
        }
        if first == "for" && matches!(line.tokens.get(2), Some(Token::Word(word)) if word.eq_ignore_ascii_case("of")) {
            return Self::error(at, "`for … in …`: `for town in towns do`");
        }
        // `every day do` is `every 1 day do`
        if first == "every" && line.tokens.len() == 2 && matches!(line.tokens.get(1), Some(Token::Word(unit)) if ["second", "minute", "hour", "day", "week"].contains(&unit.to_ascii_lowercase().as_str())) {
            line.tokens.insert(1, Token::Number("1".into()));
        }
        // `option 'Pay him.' do`: its words are its name
        if first == "option"
            && let Some(Token::Text(text)) = line.tokens.get(1)
        {
            let words: Vec<String> = text.split(|c: char| !c.is_ascii_alphanumeric()).filter(|word| word.starts_with(|c: char| c.is_ascii_alphabetic())).take(5).map(str::to_ascii_lowercase).collect();
            if words.is_empty() {
                return Self::error(at, "an option has a name before its words: `option PayHim 'Pay him.' do`");
            }
            line.tokens.insert(1, Token::Word(words.join("_")));
        }
        if first == "for" && line.tokens.get(2) == Some(&Token::Sign("=")) {
            return Self::error(at, "a loop that counts is written like this: `for i := 1 to 10 do`");
        }
        if first == "for" && line.tokens.get(2) == Some(&Token::Sign(":=")) {
            line.tokens = Self::counted(&line.tokens, at)?;
        }
        let block = matches!(end, End::Do | End::Then | End::Begin);
        if !block {
            if code {
                not_a_procedure(&line)?;
            }
            match first.as_str() {
                "if" => return Self::error(at, "`then` is missing: `if gold > 5 then`"),
                "for" | "while" | "on" | "every" | "option" | "operations" => return Self::error(at, format!("`do` is missing after this `{first}`")),
                _ => {}
            }
            line.tokens = if code || first == "spawn" {
                let depth = |upto: usize| line.tokens[..upto].iter().fold(0i32, |n, token| n + i32::from(*token == Token::Sign("(")) - i32::from(*token == Token::Sign(")")));
                let equals = line.tokens.iter().position(|token| *token == Token::Sign("="));
                let plain = !asks && !matches!(first.as_str(), "require" | "when" | "return" | "say" | "reply" | "goto" | "close");
                // `won := wins = 3` asks, and keeps the answer
                let kept = line.tokens.iter().position(|token| *token == Token::Sign(":="));
                if plain && equals.is_some_and(|n| depth(n) == 0 && kept.is_none_or(|kept| kept > n)) {
                    return Self::error(at, "`:=` gives a value; `=` only asks whether two are the same");
                }
                self.code(&line.tokens, at)?
            } else {
                self.field(&line.tokens, at)?
            };
            return Ok(Node::Line(line));
        }
        if !opens {
            if first == "with" {
                return Self::error(at, "there is no `with`: say in each line whose it is, `Player.gold := 5;`");
            }
            let what = if first.is_empty() { "this".to_owned() } else { format!("`{first}`") };
            return Self::error(at, format!("{what} cannot hold a block; is a `;` missing before it?"));
        }
        if first == "if" && end != End::Then {
            return Self::error(at, "`then` is missing: `if gold > 5 then`");
        }
        line.tokens = self.code(&line.tokens, at)?;
        if more {
            line.tokens.insert(0, Token::Word("else".into()));
        }
        let mut body = if first == "when" { self.block(true, true)? } else { self.body()? };
        if !begin.is_empty() {
            // a `when` stays the first thing said
            let when = matches!(body.first(), Some(Node::Block { head, .. } | Node::Line(head)) if head.tokens.first() == Some(&Token::Word("when".into())));
            let when = usize::from(when);
            body.splice(when..when, begin);
        }
        Ok(Node::Block { head: line, body, more })
    }

    /// `spawn 5 SwadianFootman at who.position team 0;`: `Troop(SwadianFootman).spawn(who.position, 0)`, five times.
    /// `None`: another line that begins so.
    fn spawned(&self, line: &Line) -> Result<Option<Node>, Error> {
        let (at, tokens) = (line.at, &line.tokens);
        if !matches!(tokens.get(1), Some(Token::Word(_) | Token::Number(_))) {
            return Ok(None);
        }
        let mut open = 0;
        let mut said = |word: &str, from: usize| {
            (from..tokens.len()).find(|n| {
                match &tokens[*n] {
                    Token::Sign("(" | "[") => open += 1,
                    Token::Sign(")" | "]") => open -= 1,
                    _ => {}
                }
                open == 0 && matches!(&tokens[*n], Token::Word(other) if other.eq_ignore_ascii_case(word))
            })
        };
        let wrong = || Self::error(at, "soldiers come like this: `spawn 5 SwadianFootman at who.position team 0;`");
        let Some(place) = said("at", 1) else { return wrong() };
        let team = said("team", place + 1).filter(|n| tokens[n - 1] != Token::Sign("."));
        // the last name before `at`, with what stands before its dots, is who comes
        let mut who = place - 1;
        while who > 2 && tokens[who - 1] == Token::Sign(".") {
            who -= 2;
        }
        let position = &tokens[place + 1..team.unwrap_or(tokens.len())];
        if who == 0 || position.is_empty() || !matches!(tokens[who], Token::Word(_)) || team.is_some_and(|n| n + 1 == tokens.len()) {
            return wrong();
        }
        let word = |text: &str| Token::Word(text.into());
        let mut one = vec![word("troop"), Token::Sign("(")];
        one.extend_from_slice(&tokens[who..place]);
        one.extend([Token::Sign(")"), Token::Sign("."), word("spawn"), Token::Sign("(")]);
        one.extend_from_slice(position);
        if let Some(team) = team {
            one.push(Token::Sign(","));
            one.extend_from_slice(&tokens[team + 1..]);
        }
        one.push(Token::Sign(")"));
        let one = Node::Line(Line { at, tokens: self.code(&one, at)?, note: None });
        let many = &tokens[1..who];
        if many.is_empty() {
            return Ok(Some(one));
        }
        let mut head = vec![word("for"), word("uw_spawned"), word("in"), Token::Number("0".into()), Token::Sign(".."), Token::Sign("(")];
        head.extend_from_slice(many);
        head.push(Token::Sign(")"));
        let head = self.code(&head, at)?;
        Ok(Some(Node::Block { head: Line { at, tokens: head, note: None }, body: vec![one], more: false }))
    }

    /// `for i := 1 to 10`, `for i := 10 downto 1`: `for i in 1..11`, `… backwards`
    fn counted(tokens: &[Token], at: usize) -> Result<Vec<Token>, Error> {
        let to = tokens.iter().position(|token| matches!(token, Token::Word(word) if word.eq_ignore_ascii_case("to") || word.eq_ignore_ascii_case("downto")));
        let Some(to) = to.filter(|to| *to > 3 && to + 1 < tokens.len()) else {
            return Self::error(at, "a loop that counts is written like this: `for i := 1 to 10 do`");
        };
        let down = matches!(&tokens[to], Token::Word(word) if word.eq_ignore_ascii_case("downto"));
        let mut until = tokens[to + 1..].to_vec();
        let step = super::everyday::step(&mut [&tokens[..1], &tokens[1..3], &[Token::Number("0".into()), Token::Sign("..")], &until].concat(), at)?;
        until.truncate(until.len() - step.as_ref().map_or(0, |step| step.len() + 1));
        let (from, until) = (&tokens[3..to], until.as_slice());
        let (low, high) = if down { (until, from) } else { (from, until) };
        let mut out = vec![tokens[0].clone(), tokens[1].clone(), Token::Word("in".into())];
        out.extend(low.iter().cloned());
        out.push(Token::Sign(".."));
        out.extend(super::loops::one_more(high));
        out.extend(down.then(|| Token::Word("backwards".into())));
        out.extend(step.into_iter().flat_map(|step| [Token::Word("step".into())].into_iter().chain(step)));
        Ok(out)
    }

    /// `repeat … until x`
    fn repeat(&mut self, at: usize) -> Result<Node, Error> {
        let mut body = Vec::new();
        while self.word().as_deref() != Some("until") {
            if self.done() || self.word().as_deref() == Some("end") {
                return Self::error(at, "this `repeat` has no `until`: `repeat …; until gold > 5;`");
            }
            if !self.sign(";") {
                body.push(self.statement(true, false)?);
            }
        }
        self.at += 1;
        let (line, _) = self.words()?;
        let mut tokens = vec![Token::Word("repeat".into())];
        tokens.extend(self.code(&line.tokens, at)?);
        Ok(Node::Block { head: Line { at, tokens, note: None }, body, more: false })
    }

    /// `case x of 1: …; 2, 3: …; else …; end`
    fn case(&mut self, at: usize) -> Result<Node, Error> {
        let mut value = Vec::new();
        while !self.take("of") {
            let Some((_, token)) = self.tokens.get(self.at).filter(|(_, token)| *token != Token::Sign(";")) else {
                return Self::error(at, "`of` is missing: `case n of`");
            };
            value.push(token.clone());
            self.at += 1;
        }
        let mut arms = Vec::new();
        while !self.take("end") {
            if self.done() {
                return Self::error(at, "`end` is missing for this `case`");
            }
            if self.sign(";") {
                continue;
            }
            let line = self.line();
            if self.take("else") {
                let mut body = Vec::new();
                while !self.done() && self.word().as_deref() != Some("end") {
                    if !self.sign(";") {
                        body.push(self.statement(true, false)?);
                    }
                }
                arms.push((line, None, body));
                continue;
            }
            let mut labels = Vec::new();
            while !self.sign(":") {
                let Some((_, token)) = self.tokens.get(self.at).filter(|(_, token)| !matches!(token, Token::Sign(";" | ":="))) else {
                    return Self::error(line, "`:` is missing after the value: `1: gold := 5;`");
                };
                labels.push(token.clone());
                self.at += 1;
            }
            let labels = self.code(&labels, line)?;
            arms.push((line, Some(labels), self.body()?));
        }
        self.sign(";");
        super::loops::case(at, &self.code(&value, at)?, arms)
    }

    /// What a head holds: `begin … end`, or one statement.
    fn body(&mut self) -> Result<Vec<Node>, Error> {
        if self.word().as_deref() == Some("begin") {
            let body = self.block(true, false)?;
            self.sign(";");
            return Ok(body);
        }
        if self.depth > MAX_DEPTH {
            return Self::error(self.line(), "this is nested too deep");
        }
        self.depth += 1;
        let mut out = vec![self.statement(true, false)?];
        // `if a then if b then x else y`: the `else` is the nearer one's
        while matches!(out.last(), Some(Node::Block { head, .. }) if is_if(head)) && self.word().as_deref() == Some("else") {
            out.push(self.statement(true, false)?);
        }
        self.depth -= 1;
        Ok(out)
    }

    /// `name := value;` of a card.
    fn field(&self, tokens: &[Token], at: usize) -> Result<Vec<Token>, Error> {
        match tokens {
            [Token::Word(name), Token::Sign(":="), value @ ..] => {
                let mut out = vec![Token::Word(snake(name))];
                out.extend(self.value(value, at)?);
                Ok(out)
            }
            [Token::Word(name)] => Ok(vec![Token::Word(snake(name))]),
            [Token::Word(name), Token::Sign("="), ..] => Self::error(at, format!("`:=` gives a value: `{name} := …`")),
            [Token::Word(_), Token::Sign("(" | "." | "+=" | "-="), ..] => Self::error(at, "a card holds lines like `name := 'Praven';`; what several lines do behind a `do` stands between `begin` and `end;`"),
            _ => Self::error(at, "a card holds lines like `name := 'Praven';`"),
        }
    }

    fn value(&self, tokens: &[Token], at: usize) -> Result<Vec<Token>, Error> {
        let mut out = Vec::new();
        let mut open: Vec<bool> = Vec::new();
        for (n, token) in tokens.iter().enumerate() {
            let group = open.last() == Some(&true);
            // `()` is an empty group of named parts, `(,)` an empty row
            if *token == Token::Sign(",") && n > 0 && tokens[n - 1] == Token::Sign("(") && tokens.get(n + 1) == Some(&Token::Sign(")")) {
                continue;
            }
            out.push(match token {
                Token::Sign("(") => {
                    let call = n > 0 && matches!(tokens[n - 1], Token::Word(_));
                    let named = matches!(&tokens[n + 1..], [Token::Word(_), Token::Sign(":"), ..]) || !call && tokens.get(n + 1) == Some(&Token::Sign(")"));
                    open.push(named);
                    Token::Sign(if named { "{" } else { "(" })
                }
                Token::Sign("[") => {
                    open.push(false);
                    token.clone()
                }
                Token::Sign("]") => {
                    open.pop();
                    token.clone()
                }
                Token::Sign(")") => Token::Sign(if open.pop() == Some(true) { "}" } else { ")" }),
                Token::Sign(":") if group => continue,
                Token::Sign(";") if group => {
                    // the last one may have it too
                    if tokens.get(n + 1) == Some(&Token::Sign(")")) {
                        continue;
                    }
                    Token::Sign(",")
                }
                Token::Sign(";" | ":=" | ":") => return Self::error(at, "a value cannot hold this; is a `;` missing at the end of the line before?"),
                Token::Word(word) => Token::Word(snake(word)),
                other => other.clone(),
            });
        }
        Ok(out)
    }

    fn code(&self, tokens: &[Token], at: usize) -> Result<Vec<Token>, Error> {
        let mut out = Vec::new();
        for (n, token) in tokens.iter().enumerate() {
            let after = tokens.get(n + 1);
            let dotted = n > 0 && tokens[n - 1] == Token::Sign(".");
            match token {
                Token::Word(word) => {
                    let mut name = snake(word);
                    if let Some(script) = self.things.text_script(&name).filter(|_| {
                        // `message(Rank)` asks it too, as `if Solved then` does
                        let alone = || word.starts_with(|c: char| c.is_ascii_uppercase()) && self.things.functions.contains(&name) && self.things.kind(&name).is_none();
                        !dotted && (after == Some(&Token::Sign("(")) || alone())
                    }) {
                        name = script.to_owned();
                    }
                    let thing = !dotted && word.starts_with(|c: char| c.is_ascii_uppercase()) && after != Some(&Token::Sign("("));
                    match name.as_str() {
                        "result" if !dotted && !word.starts_with('&') => out.push(Token::Word("reg0".into())),
                        "mod" if !dotted && !word.starts_with('&') => out.push(Token::Sign("%")),
                        "div" if !dotted && !word.starts_with('&') => out.push(Token::Sign("/")),
                        _ => {
                            if thing && !WORDS.contains(&name.as_str()) {
                                if let Some(kind) = self.things.kind(&name) {
                                    out.extend([Token::Word(kind.to_owned()), Token::Sign(".")]);
                                }
                            }
                            out.push(Token::Word(name));
                        }
                    }
                }
                Token::Sign(sign) => out.push(Token::Sign(match *sign {
                    ":=" => "=",
                    "=" => "==",
                    "/" => "/~",
                    "<>" => "!=",
                    "==" => return Self::error(at, "`=` asks whether two are the same, one sign only"),
                    "!=" => return Self::error(at, "`<>` asks whether two differ"),
                    other => other,
                })),
                other => out.push(other.clone()),
            }
        }
        Ok(out)
    }
}

fn first_said(token: &Token) -> String {
    if let Token::Word(word) = token { word.clone() } else { String::new() }
}

fn is_if(line: &Line) -> bool {
    matches!(line.tokens.first(), Some(Token::Word(word)) if word == "if" || word == "else") && line.tokens.len() > 1
}

fn lower(token: &mut Token) {
    if let Token::Word(word) = token {
        *word = snake(word);
    }
}

/// What the variables of a block are, and the lines that give them their first value.
type Told = (Vec<(String, String)>, Vec<Node>);

/// `var town = town, n = integer`
fn told_node(at: usize, told: &[(String, String)]) -> Option<Node> {
    if told.is_empty() {
        return None;
    }
    let mut out = vec![Token::Word("var".into())];
    for (n, (name, kind)) in told.iter().enumerate() {
        out.extend((n > 0).then_some(Token::Sign(",")));
        out.extend([Token::Word(name.clone()), Token::Sign("="), Token::Word(kind.clone())]);
    }
    Some(Node::Line(Line { at, tokens: out, note: None }))
}

/// What a procedure takes.
#[derive(Default)]
struct Taken {
    /// `(town, amount, more)`
    names: Vec<Token>,
    /// what the ones that are told are
    told: Vec<(String, String)>,
    /// what may be left out, with its value then; what comes back (`var`), without one
    given: Vec<(String, Option<Vec<Token>>)>,
}

/// `(town: Town; amount, more: integer := 5; var left: integer): integer`
fn parameters(tokens: Vec<Token>, at: usize) -> Result<Taken, Error> {
    let mut out = Taken::default();
    let mut tokens = tokens.into_iter().peekable();
    let open = tokens.next_if(|token| *token == Token::Sign("("));
    out.names.extend(open.clone());
    loop {
        // `a, b: integer := 5`, up to its `;`
        let (mut depth, mut one, mut closed) = (0, Vec::new(), true);
        for token in tokens.by_ref() {
            match token {
                Token::Sign(";") if depth == 0 => {
                    closed = false;
                    break;
                }
                Token::Sign(")") if depth == 0 => break,
                Token::Sign("(" | "[") => depth += 1,
                Token::Sign(")" | "]") => depth -= 1,
                _ => {}
            }
            one.push(token);
        }
        let mark = match one.as_slice() {
            [Token::Word(mark), Token::Word(_), ..] => mark.to_ascii_lowercase(),
            _ => String::new(),
        };
        if matches!(mark.as_str(), "var" | "out" | "const") {
            one.remove(0);
        }
        let value = one.iter().position(|token| matches!(token, Token::Sign(":=" | "="))).map(|n| one.split_off(n).split_off(1));
        let kind = one.iter().position(|token| *token == Token::Sign(":")).map(|n| one.split_off(n));
        // `array[1..5] of integer` goes on as it is
        let row = kind.as_ref().filter(|kind| matches!(kind.get(1), Some(Token::Word(word)) if word.eq_ignore_ascii_case("array") || word.eq_ignore_ascii_case("list") && kind.len() > 2)).map(|kind| plain::tokens(&kind[1..]));
        if let (Some(row), true) = (&row, open.is_some()) {
            return Err(Error { line: at, message: format!("a procedure is given single values, not a whole `{row}`; keep the list in a variable of the mod, which every procedure can use") });
        }
        let kind = row.or_else(|| kind?.into_iter().find_map(|token| if let Token::Word(word) = token { Some(snake(&word)) } else { None }));
        let names: Vec<String> = one.iter().filter_map(|token| if let Token::Word(name) = token { Some(snake(name)) } else { None }).collect();
        let back = matches!(mark.as_str(), "var" | "out");
        if let (true, Some(name)) = (back, names.first()) {
            let said = camel(name, false);
            if value.is_some() {
                return Err(Error { line: at, message: format!("`{said}` comes back, so a variable is given for it and it cannot be left out") });
            }
            if let Some(kind @ ("text" | "string" | "position")) = kind.as_deref() {
                return Err(Error { line: at, message: format!("a {kind} cannot come back like this; let a function answer with it (`function Name(): text;`) or keep it in a variable of the mod") });
            }
        }
        for name in &names {
            out.told.extend(kind.clone().map(|kind| (name.clone(), kind)));
            if back || value.is_some() {
                out.given.push((name.clone(), value.clone()));
            }
        }
        one.iter_mut().for_each(lower);
        out.names.extend(one);
        if closed {
            break;
        }
        out.names.push(Token::Sign(","));
    }
    if open.is_some() && out.names.len() > 1 {
        out.names.push(Token::Sign(")"));
    } else if open.is_some() {
        out.names.clear();
    }
    Ok(out)
}

/// `text` with what stands behind each `{`, up to its `}` or `?`, as `with` says it.
pub(super) fn between_braces(text: &str, with: impl Fn(&str) -> Option<String>) -> String {
    let (mut out, mut rest) = (String::new(), text);
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..=open]);
        rest = &rest[open + 1..];
        let end = rest.find(['{', '}', '?']).unwrap_or(rest.len());
        if rest[end..].starts_with(['}', '?'])
            && let Some(new) = with(&rest[..end])
        {
            out.push_str(&new);
            rest = &rest[end..];
        }
    }
    out.push_str(rest);
    out
}

/// The pieces of a value between braces; `None` for the game's own marks (`{sir/madam}`, `{!}`).
pub(super) fn value_tokens(inside: &str) -> Option<Vec<Token>> {
    let fits = inside.starts_with(|c: char| c.is_ascii_alphanumeric() || "&(".contains(c)) && inside.chars().all(|c| c.is_ascii_alphanumeric() || "&_.(), +-*[]".contains(c) || c == '/' && inside.contains(" / "));
    let (mut out, mut rest, mut before) = (Vec::new(), inside.trim_end(), None);
    while fits && !rest.is_empty() {
        let blank = rest.len() - rest.trim_start().len();
        if blank > 0 {
            (rest, before) = (&rest[blank..], Some(' '));
            continue;
        }
        let (token, len) = next(rest, before)?;
        before = rest[..len].chars().last();
        out.push(token);
        rest = &rest[len..];
    }
    fits.then_some(out)
}

/// `{won ? "Hurray!" : "Alas."}` is `{won?Hurray!:Alas.}`, as the game reads it: the quotes would be shown.
fn unquoted(text: &str) -> String {
    let (mut out, mut rest) = (String::new(), text);
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..=open]);
        rest = &rest[open + 1..];
        let Some(len) = rest.find('}') else { break };
        let part = |text: &str| text.trim().strip_prefix("\\\"").and_then(|text| text.strip_suffix("\\\"")).filter(|text| !text.contains("\\\"") && !text.contains(':')).map(str::to_owned);
        let halves = rest[..len].split_once('?').and_then(|(value, halves)| Some((value.trim(), halves.split_once("\\\" : \\\"").or_else(|| halves.split_once("\\\":\\\""))?)));
        if let Some((value, (yes, no))) = halves
            && let (Some(yes), Some(no)) = (part(&format!("{yes}\\\"")), part(&format!("\\\"{no}")))
        {
            out.push_str(&format!("{value}?{yes}:{no}"));
            rest = &rest[len..];
        }
    }
    out + rest
}

/// A value between braces as the plain text has it, when that is something else.
pub(super) fn value_meant(inside: &str, things: &Things) -> Option<String> {
    let capital = inside.contains(|c: char| c.is_ascii_uppercase()) || [" div ", " mod ", " / "].iter().any(|sign| inside.contains(sign));
    // `{He}` is a word of the game's own
    if inside != "result" && !capital || inside.starts_with(|c: char| c.is_ascii_uppercase()) && inside.chars().all(|c| c.is_ascii_alphanumeric() || c == ' ' || c == '_') && things.kind(&snake(inside)).is_none() && !things.functions.contains(&snake(inside)) {
        return None;
    }
    // a function that answers with a text is asked without `()` too, like one that answers with a number
    let called = things.functions.contains(&snake(inside)) && things.texts.contains_key(&snake(inside));
    let tokens = value_tokens(&if called { format!("{inside}()") } else { inside.to_owned() })?;
    let tokens = super::quests::said(tokens.into_iter().map(|token| (1, token)).collect(), things).and_then(|tokens| super::missions::said(tokens, things)).ok()?.into_iter().map(|(_, token)| token).collect::<Vec<_>>();
    let code = Reader { tokens: Vec::new(), at: 0, things, depth: 0 }.code(&tokens, 1).ok()?;
    Some(super::plain::tokens(&code))
}
