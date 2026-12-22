//! The plain text as Pascal.

use super::plain::{self, spaced};
use super::token::{camel, Error, Token};
use super::{Line, Node, Things};

const INDENT: &str = "  ";
/// A longer line is broken behind a comma, `and` or `or`.
const WIDE: usize = 110;

/// Cards hold fields, everything else holds code.
#[derive(Clone, Copy, PartialEq)]
enum Place {
    Card,
    Code,
}

pub fn write(text: &str, things: &Things) -> Result<String, Error> {
    let mut writer = Writer { things, out: String::new(), answer: None };
    let nodes = plain::parse(text)?;
    for (n, node) in nodes.iter().enumerate() {
        writer.top(node, nodes.get(n + 1));
    }
    Ok(writer.out)
}

struct Writer<'t> {
    things: &'t Things,
    out: String,
    /// the register the function being written answers with a text in
    answer: Option<String>,
}

fn first(line: &Line) -> &str {
    match line.tokens.first() {
        Some(Token::Word(word)) => word,
        _ => "",
    }
}

impl Writer<'_> {
    fn line(&mut self, depth: usize, text: &str) {
        self.out.push_str(&INDENT.repeat(depth));
        self.out.push_str(text);
        self.out.push('\n');
    }

    fn top(&mut self, node: &Node, next: Option<&Node>) {
        match node {
            Node::Block { head, body, .. } if !matches!(first(head), "on" | "every") => {
                let short = match (first(head), head.tokens.get(1)) {
                    ("fn", Some(Token::Word(script))) => self.things.text_name(script).map(str::to_owned),
                    _ => None,
                };
                self.answer = short.as_ref().and_then(|_| if let Token::Word(script) = &head.tokens[1] { crate::native::text_answer(script) } else { None }).map(|(_, number)| format!("s{number}"));
                let (kind, place) = match first(head) {
                    "fn" => {
                        let answers = short.is_some() || matches!(body.last(), Some(Node::Line(line)) if first(line) == "return") || gives(body);
                        (if answers { "function" } else { "procedure" }.to_owned(), Place::Code)
                    }
                    "talk" => ("talk".to_owned(), Place::Code),
                    kind => (camel(kind, false), Place::Card),
                };
                // a card's own name is a thing of the game whether or not another has it too
                let mut head = head.clone();
                let mut said = vec![kind];
                if head.tokens.len() > 1 {
                    let name = match &head.tokens[1] {
                        _ if short.is_some() => camel(short.as_deref().unwrap_or_default(), true),
                        Token::Word(name) if first(&head) != "talk" => camel(name, true),
                        token => self.token(token),
                    };
                    let rest = head.tokens.split_off(2);
                    let tight = matches!(rest.first(), Some(Token::Sign("(")));
                    let rest = self.code(&rest).join("");
                    said.push(if rest.is_empty() || tight { format!("{name}{rest}") } else { format!("{name} {rest}") });
                }
                let mut text = said.join(" ");
                if short.is_some() {
                    text.push_str(": text");
                }
                self.wrapped(0, &text, ";");
                self.line(0, "begin");
                self.nodes(body, 1, place);
                self.answer = None;
                self.line(0, "end;");
            }
            Node::Line(line) => {
                let mut parts = Vec::new();
                let given = line.tokens.iter().position(|token| *token == Token::Sign("="));
                let names = given.unwrap_or(2).min(line.tokens.len());
                for (n, token) in line.tokens[..names].iter().enumerate() {
                    parts.push(match token {
                        Token::Word(name) => camel(name, n > 0),
                        token => self.token(token),
                    });
                }
                let value = &line.tokens[(names + usize::from(given.is_some())).min(line.tokens.len())..];
                if !value.is_empty() {
                    parts.push(":=".into());
                    parts.push(self.value(value));
                }
                let end = end_of(line);
                self.wrapped(0, &parts.join(" "), &end);
            }
            node => self.node(node, next, 0, Place::Card),
        }
    }

    fn nodes(&mut self, nodes: &[Node], depth: usize, place: Place) {
        for (n, node) in nodes.iter().enumerate() {
            let next = nodes[n + 1..].iter().find(|node| !matches!(node, Node::Comment(_) | Node::Blank));
            self.node(node, next, depth, place);
        }
    }

    fn node(&mut self, node: &Node, next: Option<&Node>, depth: usize, place: Place) {
        match node {
            Node::Comment(text) => self.line(depth, &format!("//{text}")),
            Node::Blank => self.out.push('\n'),
            Node::Line(line) => {
                let text = self.statement(line, place);
                self.wrapped(depth, &text, &end_of(line));
            }
            Node::Block { head, body, .. } => {
                let text = self.code(&head.tokens).join("");
                let joint = match first(head) {
                    "if" => " then",
                    "else" if head.tokens.len() > 1 => " then",
                    "else" | "attempt" => "",
                    "when" if head.tokens.len() == 1 => "",
                    _ => " do",
                };
                self.wrapped(depth, &text, joint);
                let goes_on = matches!(next, Some(Node::Block { more: true, .. }));
                let end = if goes_on { "" } else { ";" };
                match body.as_slice() {
                    [Node::Line(line)] if line.note.is_none() && !matches!(first(head), "when" | "attempt") && !line.tokens.is_empty() => {
                        let text = self.statement(line, Place::Code);
                        self.wrapped(depth + 1, &text, end);
                    }
                    body => {
                        self.line(depth, "begin");
                        self.nodes(body, depth + 1, Place::Code);
                        self.line(depth, &format!("end{end}"));
                    }
                }
            }
        }
    }

    fn statement(&self, line: &Line, place: Place) -> String {
        if place == Place::Code || first(line) == "spawn" {
            return self.code(&line.tokens).join("");
        }
        let name = camel(first(line), false);
        match line.tokens.get(1..) {
            Some(value) if !value.is_empty() => format!("{name} := {}", self.value(value)),
            _ => name,
        }
    }

    /// A field's value: `{weight 12, icon none}` is `(weight: 12; icon: none)`.
    fn value(&self, tokens: &[Token]) -> String {
        let mut out = String::new();
        let mut open: Vec<&str> = Vec::new();
        let mut key = false;
        for (n, token) in tokens.iter().enumerate() {
            let group = open.last() == Some(&"{");
            let before = n.checked_sub(1).map(|n| &tokens[n]);
            match token {
                Token::Sign(sign @ ("(" | "[" | "{")) => {
                    if before.is_some_and(|before| !out.ends_with(' ') && spaced(before, token) && !matches!(before, Token::Sign("("))) {
                        out.push(' ');
                    }
                    open.push(sign);
                    key = *sign == "{";
                    out.push_str(if key { "(" } else { sign });
                    if *sign == "(" && tokens.get(n + 1) == Some(&Token::Sign(")")) && !matches!(before, Some(Token::Word(_))) {
                        out.push(',');
                    }
                    continue;
                }
                Token::Sign(sign @ (")" | "]" | "}")) => {
                    open.pop();
                    out.push_str(if *sign == "}" { ")" } else { sign });
                    key = false;
                    continue;
                }
                Token::Sign(",") => {
                    out.push_str(if group { "; " } else { ", " });
                    key = group;
                    continue;
                }
                _ => {}
            }
            if before.is_some_and(|before| !out.ends_with(' ') && !matches!(before, Token::Sign("{")) && spaced(before, token)) {
                out.push(' ');
            }
            match token {
                Token::Word(word) => {
                    let after_dot = matches!(before, Some(Token::Sign(".")));
                    out.push_str(&camel(word, !key && !after_dot && self.things.has(word)));
                }
                token => out.push_str(&self.token(token)),
            }
            if key {
                out.push_str(": ");
                key = false;
            }
        }
        out
    }

    fn token(&self, token: &Token) -> String {
        match token {
            Token::Word(word) => camel(word, false),
            Token::Number(text) => text.clone(),
            Token::Text(text) => quoted(&self.filled(text, false)),
            Token::Sign(sign) => (*sign).to_owned(),
        }
    }

    /// A text with the values between its braces as the code says them: `{troop.player.level}` is `{Player.level}`.
    fn filled(&self, text: &str, code: bool) -> String {
        super::read::between_braces(text, |inside| {
            if self.answer.is_some() && (inside == "reg0" || Some(inside) == self.answer.as_deref()) {
                return (code && inside != "reg0").then(|| "result".to_owned());
            }
            if inside == "reg0" {
                return code.then(|| "result".to_owned());
            }
            let said = self.code(&super::read::value_tokens(inside).filter(|_| !inside.starts_with(|c: char| c.is_ascii_uppercase()))?).concat();
            (super::read::value_meant(&said, self.things).as_deref().unwrap_or(&said) == inside).then_some(said)
        })
    }

    /// Code, piece by piece, its spaces with it.
    fn code(&self, tokens: &[Token]) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut shown: Option<Token> = None;
        let mut n = 0;
        while n < tokens.len() {
            let after = tokens.get(n + 1);
            let dotted = n > 0 && tokens[n - 1] == Token::Sign(".");
            let mut used = 1;
            let (text, token) = match &tokens[n] {
                Token::Word(kind) if !dotted && self.thing(kind, &tokens[n + 1..]).is_some() => {
                    used = 3;
                    let name = self.thing(kind, &tokens[n + 1..]).unwrap_or_default();
                    (name, tokens[n + 2].clone())
                }
                Token::Word(word) if !dotted && Some(word) == self.answer.as_ref() => ("result".to_owned(), tokens[n].clone()),
                Token::Word(word) if !dotted && after == Some(&Token::Sign("(")) && self.things.text_name(word).is_some() => {
                    (camel(self.things.text_name(word).unwrap_or_default(), true), tokens[n].clone())
                }
                Token::Word(word) if word == "reg0" && !dotted && self.answer.is_none() => ("result".to_owned(), tokens[n].clone()),
                Token::Text(text) => (quoted(&self.filled(text, true)), tokens[n].clone()),
                Token::Word(word) => (camel(word, !dotted && after == Some(&Token::Sign("(")) && !WORDS.contains(&word.as_str())), tokens[n].clone()),
                Token::Sign(sign) => {
                    let said = match *sign {
                        "=" => ":=",
                        "==" => "=",
                        "!=" => "<>",
                        "%" => "mod",
                        "/" => "div",
                        other => other,
                    };
                    (said.to_owned(), tokens[n].clone())
                }
                token => (self.token(token), token.clone()),
            };
            let called = dotted_before(tokens, n) && token == Token::Sign("(");
            let space = !called && shown.as_ref().is_some_and(|before| spaced(before, &token));
            out.push(if space { format!(" {text}") } else { text });
            shown = Some(token);
            n += used;
        }
        out
    }

    /// `troop.king_harlaus` is `KingHarlaus`, when nothing else is called that.
    fn thing(&self, kind: &str, after: &[Token]) -> Option<String> {
        let [Token::Sign("."), Token::Word(name), rest @ ..] = after else { return None };
        if rest.first() == Some(&Token::Sign("(")) || self.things.kind(name) != Some(kind) {
            return None;
        }
        let said = camel(name, true);
        said.starts_with(|c: char| c.is_ascii_uppercase()).then_some(said)
    }

    fn wrapped(&mut self, depth: usize, text: &str, end: &str) {
        let mut rest = text;
        let mut indent = INDENT.repeat(depth);
        while indent.len() + rest.len() > WIDE {
            let Some(at) = break_at(rest, WIDE.saturating_sub(indent.len())) else { break };
            self.out.push_str(&indent);
            self.out.push_str(rest[..at].trim_end());
            self.out.push('\n');
            rest = rest[at..].trim_start();
            indent = INDENT.repeat(depth + 2);
        }
        self.out.push_str(&indent);
        self.out.push_str(rest);
        self.out.push_str(end);
        self.out.push('\n');
    }
}

/// Is the word before token `n` what stands behind a `.`?
fn dotted_before(tokens: &[Token], n: usize) -> bool {
    n > 1 && tokens[n - 2] == Token::Sign(".")
}

/// Words a `(` may follow without making them a call.
/// Does a body set what its script answers?
fn gives(body: &[Node]) -> bool {
    body.iter().any(|node| match node {
        Node::Line(line) => first(line) == "reg0",
        Node::Block { body, .. } => gives(body),
        _ => false,
    })
}

pub(super) const WORDS: &[&str] = &["and", "or", "not", "in", "if", "when", "where", "require", "return", "else", "outfit", "ai", "items", "count"];

fn end_of(line: &Line) -> String {
    line.note.as_ref().map_or(";".to_owned(), |note| format!("; //{note}"))
}

/// Where a line that must not pass `wide` is best broken: outside its texts, behind a `,` `;` `and` or `or`.
fn break_at(text: &str, wide: usize) -> Option<usize> {
    let mut quote = None;
    let (mut last, mut before) = (None, ' ');
    for (at, c) in text.char_indices() {
        match quote {
            Some(q) if c == q && before != '\\' => quote = None,
            Some(_) => {}
            None if c == '\'' || c == '"' => quote = Some(c),
            None if c == ' ' && (before == ',' || before == ';' || text[..at].ends_with(" and") || text[..at].ends_with(" or")) => {
                if at > wide && last.is_some() {
                    return last;
                }
                last = Some(at);
            }
            None => {}
        }
        if at > wide && last.is_some() {
            return last;
        }
        before = if before == '\\' { ' ' } else { c };
    }
    last
}

/// A text between the quotes that suit it best.
fn quoted(text: &str) -> String {
    let mut plain = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match (c, c == '\\') {
            (_, true) => match chars.next() {
                Some('"') => plain.push('"'),
                Some(other) => plain.extend(['\\', other]),
                None => plain.push('\\'),
            },
            _ => plain.push(c),
        }
    }
    let quote = if plain.contains('\'') && !plain.contains('"') { '"' } else { '\'' };
    format!("{quote}{}{quote}", plain.replace(quote, &format!("{quote}{quote}")))
}
