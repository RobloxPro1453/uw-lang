//! The compiler's plain text as a tree, and the tree as plain text.

use super::token::{next, text_end, Error, Token};
use super::{Line, Node};

/// First words of what holds code or cards; any other `{` is a value: `stats {weight 1}`.
const OPENS: &[&str] = &["on", "every", "option", "operations", "when", "say", "reply", "if", "else", "for", "attempt"];

pub(super) fn parse(text: &str) -> Result<Vec<Node>, Error> {
    let mut reader = Reader { rest: text, line: 1, before: None };
    let out = reader.nodes(0)?;
    Ok(out)
}

struct Reader<'t> {
    rest: &'t str,
    line: usize,
    before: Option<char>,
}

impl Reader<'_> {
    fn skip(&mut self, len: usize) {
        self.before = self.rest[..len].chars().next_back().or(self.before);
        self.line += self.rest[..len].matches('\n').count();
        self.rest = &self.rest[len..];
    }

    fn spaces(&mut self) {
        let len = self.rest.find(|c: char| c == '\n' || !c.is_whitespace()).unwrap_or(self.rest.len());
        self.skip(len);
    }

    fn comment(&mut self) -> Option<String> {
        self.spaces();
        let text = self.rest.strip_prefix("//")?;
        let len = text.find('\n').unwrap_or(text.len());
        let out = text[..len].trim_end().to_owned();
        self.skip(2 + len);
        Some(out)
    }

    fn nodes(&mut self, depth: usize) -> Result<Vec<Node>, Error> {
        let mut out = Vec::new();
        let mut fresh = true;
        loop {
            self.spaces();
            if self.rest.is_empty() {
                return if depth == 0 { Ok(out) } else { Err(Error { line: self.line, message: "`}` is missing at the end".into() }) };
            }
            if self.rest.starts_with('\n') {
                self.skip(1);
                if fresh && !out.is_empty() && out.last() != Some(&Node::Blank) {
                    out.push(Node::Blank);
                }
                fresh = true;
                continue;
            }
            if self.rest.starts_with('}') {
                if depth == 0 {
                    return Err(Error { line: self.line, message: "this `}` closes nothing".into() });
                }
                self.skip(1);
                while out.last() == Some(&Node::Blank) {
                    out.pop();
                }
                return Ok(out);
            }
            if let Some(text) = self.comment() {
                let own = std::mem::replace(&mut fresh, false);
                match out.last_mut() {
                    Some(Node::Line(line)) if !own => line.note = Some(text),
                    _ => out.push(Node::Comment(text)),
                }
                continue;
            }
            fresh = false;
            let (line, open) = self.line(depth)?;
            if open {
                let more = matches!(line.tokens.first(), Some(Token::Word(word)) if word == "else");
                let body = self.nodes(depth + 1)?;
                if more {
                    while out.last() == Some(&Node::Blank) {
                        out.pop();
                    }
                }
                out.push(Node::Block { head: line, body, more });
            } else {
                out.push(Node::Line(line));
            }
        }
    }

    /// One statement, and whether its `{` was opened.
    fn line(&mut self, depth: usize) -> Result<(Line, bool), Error> {
        let mut out = Line { at: self.line, ..Line::default() };
        let mut open: Vec<&str> = Vec::new();
        loop {
            self.spaces();
            let joined = matches!(out.tokens.last(), Some(Token::Word(word)) if word == "and" || word == "or") || !open.is_empty();
            if self.rest.starts_with('\n') && joined {
                self.skip(1);
                continue;
            }
            if self.rest.is_empty() || self.rest.starts_with('\n') || self.rest.starts_with("//") || self.rest.starts_with('}') && open.is_empty() {
                if !open.is_empty() {
                    return Err(Error { line: out.at, message: "a bracket is not closed".into() });
                }
                return Ok((out, false));
            }
            if self.rest.starts_with('"') {
                let len = text_end(self.rest, false).ok_or(Error { line: self.line, message: "this text has no closing `\"`".into() })?;
                out.tokens.push(Token::Text(self.rest[1..len - 1].to_owned()));
                self.skip(len);
                continue;
            }
            let Some((token, len)) = next(self.rest, self.before) else {
                return Err(Error { line: self.line, message: format!("`{}` does not belong here", self.rest.chars().next().unwrap_or(' ')) });
            };
            if let Token::Sign(sign) = token {
                match sign {
                    "{" if open.is_empty() && (depth == 0 || matches!(out.tokens.first(), Some(Token::Word(word)) if OPENS.contains(&word.as_str()))) => {
                        self.skip(1);
                        return Ok((out, true));
                    }
                    "(" | "[" | "{" => open.push(sign),
                    ")" | "]" | "}" => {
                        open.pop();
                        // the comma after the last one says nothing
                        if out.tokens.last() == Some(&Token::Sign(",")) {
                            out.tokens.pop();
                        }
                    }
                    _ => {}
                }
            }
            out.tokens.push(token);
            self.skip(len);
        }
    }
}

/// A tree as plain text, every statement on the line it says it is from.
/// The text, and for each of its lines the one its statement was written on.
pub(super) fn print_lines(nodes: &[Node]) -> (String, Vec<usize>) {
    let mut out = String::new();
    let mut lines = vec![1];
    print_all(nodes, 0, &mut out, &mut lines);
    out.push('\n');
    (out, lines)
}

fn print_all(nodes: &[Node], depth: usize, out: &mut String, lines: &mut Vec<usize>) {
    let start = |at: usize, out: &mut String, lines: &mut Vec<usize>| {
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
            lines.push(at);
        }
        while lines.len() < at {
            out.push('\n');
            lines.push(at);
        }
        *lines.last_mut().expect("it has one") = at;
        out.push_str(&"    ".repeat(depth));
    };
    for node in nodes {
        match node {
            Node::Comment(_) | Node::Blank => {}
            Node::Line(one) => {
                start(one.at, out, lines);
                out.push_str(&tokens(&one.tokens));
            }
            Node::Block { head, body, more } => {
                if *more {
                    out.push(' ');
                } else {
                    start(head.at, out, lines);
                }
                out.push_str(&tokens(&head.tokens));
                out.push_str(" {");
                print_all(body, depth + 1, out, lines);
                out.push('\n');
                lines.push(lines.last().copied().unwrap_or(1));
                out.push_str(&"    ".repeat(depth));
                out.push('}');
            }
        }
    }
}

pub(super) fn tokens(tokens: &[Token]) -> String {
    let mut out = String::new();
    for (n, token) in tokens.iter().enumerate() {
        let before = n.checked_sub(1).map(|n| &tokens[n]);
        if before.is_some_and(|before| spaced(before, token)) && !(*token == Token::Sign("(") && n > 1 && tokens[n - 2] == Token::Sign("."))
            || n == 1 && matches!(token, Token::Sign("(" | "[")) && matches!(tokens[0], Token::Word(_)) {
            out.push(' ');
        }
        match token {
            Token::Word(text) | Token::Number(text) => out.push_str(text),
            Token::Text(text) => {
                out.push('"');
                out.push_str(text);
                out.push('"');
            }
            Token::Sign(sign) => out.push_str(sign),
        }
    }
    out
}

/// Does a space stand between the two?
pub(super) fn spaced(before: &Token, token: &Token) -> bool {
    let word = |token: &Token| !matches!(token, Token::Sign(_));
    match (before, token) {
        (Token::Sign("(" | "[" | "{" | "." | ".." | "$" | "@" | "|"), _) => false,
        (_, Token::Sign(")" | "]" | "}" | "," | ";" | "." | ".." | ":" | "|")) => false,
        (Token::Word(word), Token::Sign("(")) => matches!(word.as_str(), "and" | "or" | "not" | "in" | "if" | "when" | "where" | "require" | "return" | "mod" | "div" | "else"),
        (Token::Word(word), Token::Sign("[")) => matches!(word.as_str(), "in" | "outfit" | "ai" | "items" | "return"),
        (Token::Sign(")" | "]"), Token::Sign("(" | "[")) => false,
        (before, _) if word(before) => true,
        _ => true,
    }
}

/// The first place where two trees differ, comments and line breaks aside.
pub(super) fn difference(a: &[Node], b: &[Node]) -> Option<String> {
    let real = |nodes: &[Node]| nodes.iter().filter(|node| !matches!(node, Node::Comment(_) | Node::Blank)).cloned().collect::<Vec<_>>();
    let (a, b) = (real(a), real(b));
    for (a, b) in a.iter().zip(&b) {
        match (a, b) {
            (Node::Line(a), Node::Line(b)) if a.tokens == b.tokens => {}
            (Node::Block { head: x, body: xs, more: m }, Node::Block { head: y, body: ys, more: n }) if x.tokens == y.tokens && m == n => {
                if let Some(found) = difference(xs, ys) {
                    return Some(found);
                }
            }
            (a, b) => {
                let said = |node: &Node| match node {
                    Node::Line(line) | Node::Block { head: line, .. } => (line.at, tokens(&line.tokens)),
                    _ => (0, String::new()),
                };
                let ((at, a), (_, b)) = (said(a), said(b));
                return Some(format!("line {at}: `{a}` became `{b}`"));
            }
        }
    }
    (a.len() != b.len()).then(|| format!("{} statements became {}", a.len(), b.len()))
}
