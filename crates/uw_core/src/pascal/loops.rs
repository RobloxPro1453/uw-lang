//! Pascal's own statements the game has nothing like: `while`, `repeat`, `case`, `break`, `exit`, `inc`. They become
//! the loops and `if`s it has, before the compiler sees the text.

use super::plain;
use super::token::{Error, Token};
use super::{Line, Node};

/// A `while` that never ends would hang the game; this one gives up after so many turns.
const TURNS: &str = "1000000";

pub(super) fn word(text: impl Into<String>) -> Token {
    Token::Word(text.into())
}

/// `name = value`
fn set(at: usize, name: &str, value: &str) -> Node {
    Node::Line(Line { at, tokens: vec![word(name), Token::Sign("="), Token::Number(value.into())], note: None })
}

fn block(at: usize, tokens: Vec<Token>, body: Vec<Node>, more: bool) -> Node {
    Node::Block { head: Line { at, tokens, note: None }, body, more }
}

/// `if name == 1 { body }`
fn while_set(at: usize, name: &str, body: Vec<Node>) -> Node {
    block(at, vec![word("if"), word(name), Token::Sign("=="), Token::Number("1".into())], body, false)
}

fn first(line: &Line) -> &str {
    match line.tokens.first() {
        Some(Token::Word(word)) => word,
        _ => "",
    }
}

fn is_word(node: &Node, words: &[&str]) -> bool {
    matches!(node, Node::Line(line) if line.tokens.len() == 1 && words.contains(&first(line)))
}

fn is_loop(head: &Line) -> bool {
    matches!(first(head), "for" | "while" | "repeat")
}

/// Is one of the words said anywhere in it? `deep`: in a loop inside it too.
fn says(nodes: &[Node], words: &[&str], deep: bool) -> bool {
    nodes.iter().any(|node| is_word(node, words) || matches!(node, Node::Block { head, body, .. } if (deep || !is_loop(head)) && says(body, words, deep)))
}

/// `for … { if x { continue } … }`: the one form the plain text has itself. How many such there are.
fn plain_continues(body: &[Node]) -> usize {
    let alone = |n: usize| !matches!(body.get(n + 1), Some(Node::Block { more: true, .. }));
    let one = |n: usize, node: &Node| matches!(node, Node::Block { head, body, more: false } if first(head) == "if" && body.len() == 1 && is_word(&body[0], &["continue"])) && alone(n);
    body.iter().enumerate().filter(|(n, node)| one(*n, node)).count()
}

fn continues(nodes: &[Node]) -> usize {
    let of = |node: &Node| match node {
        Node::Block { head, body, .. } if !is_loop(head) => continues(body),
        node => usize::from(is_word(node, &["continue"])),
    };
    nodes.iter().map(of).sum()
}

/// Is it asked anywhere whether `name` is set?
fn asked(nodes: &[Node], name: &str) -> bool {
    nodes.iter().any(|node| matches!(node, Node::Block { head, body, .. } if head.tokens.iter().any(|token| matches!(token, Token::Word(word) if word == name)) || asked(body, name)))
}

/// Takes the lines out that set `name`.
fn unset(nodes: &mut Vec<Node>, name: &str) {
    nodes.retain(|node| !matches!(node, Node::Line(line) if first(line) == name));
    for node in nodes {
        if let Node::Block { body, .. } = node {
            unset(body, name);
        }
    }
}

/// A loop being written: the names of what it keeps.
#[derive(Clone)]
struct Loop {
    /// 0 when the rest of this turn is left out
    turn: String,
    /// 0 when no other turn comes
    more: String,
    /// `continue` stays what it is
    plain: bool,
}

#[derive(Default)]
struct Lower {
    count: usize,
    loops: Vec<Loop>,
    stay: bool,
}

const STAY: &str = "loop_stay";

/// `return x` is the answer, and the end: where more would come after it an `exit` stands behind it. `text`: the
/// register a function that answers with a text leaves it in. `last`: does nothing come after these lines?
fn returns(nodes: Vec<Node>, text: Option<&str>, last: bool) -> Vec<Node> {
    let mut out = Vec::new();
    let mut left = nodes.into_iter().peekable();
    // an `else` after an `if` is no line of its own
    let mut ends = false;
    while let Some(node) = left.next() {
        if !matches!(node, Node::Block { more: true, .. }) {
            ends = false;
        }
        match node {
            Node::Line(mut line) if first(&line) == "return" => {
                let last = last && left.peek().is_none();
                let at = line.at;
                if line.tokens.len() > 1 {
                    if text.is_some() || !last {
                        line.tokens.splice(..1, [word(text.unwrap_or("reg0")), Token::Sign("=")]);
                    }
                    out.push(Node::Line(line));
                }
                if !last {
                    out.push(Node::Line(Line { at, tokens: vec![word("exit")], note: None }));
                }
            }
            Node::Block { head, body, more } => {
                if !more {
                    let rest: Vec<Node> = left.by_ref().collect();
                    ends = last && !rest.iter().any(|node| !matches!(node, Node::Block { more: true, .. }));
                    left = rest.into_iter().peekable();
                }
                let body = returns(body, text, ends && !is_loop(&head));
                out.push(Node::Block { head, body, more });
            }
            node => out.push(node),
        }
    }
    out
}

/// The card or function with only what the plain text has. `text`: see [`returns`].
pub(super) fn lower(node: Node, text: Option<&str>) -> Result<Node, Error> {
    Ok(match node {
        Node::Block { head, body, more } => {
            let body = if matches!(first(&head), "fn" | "script") { returns(body, text, true) } else { body };
            let body = Lower::default().root(body, head.at)?;
            Node::Block { head, body, more }
        }
        node => node,
    })
}

impl Lower {
    /// What is run by itself: `exit` leaves it.
    fn root(&mut self, body: Vec<Node>, at: usize) -> Result<Vec<Node>, Error> {
        let mut inner = Lower { count: self.count, ..Lower::default() };
        let mut out = inner.nodes(body)?;
        self.count = inner.count;
        if inner.stay {
            // what a function is given stands first
            let behind = out.iter().take_while(|node| matches!(node, Node::Line(line) if matches!(first(line), "var" | "given"))).count();
            out.insert(behind, set(at, STAY, "1"));
            if !asked(&out, STAY) {
                unset(&mut out, STAY);
            }
        }
        Ok(out)
    }

    fn nodes(&mut self, nodes: Vec<Node>) -> Result<Vec<Node>, Error> {
        let mut out = Vec::new();
        let mut left = nodes.into_iter().peekable();
        while let Some(node) = left.next() {
            // may what stands here leave out what comes after it?
            let plain = self.loops.last().is_some_and(|one| one.plain);
            let mut leaves = self.leaves(&node, plain);
            self.one(node, &mut out)?;
            while let Some(node) = left.next_if(|node| matches!(node, Node::Block { more: true, .. })) {
                leaves |= self.leaves(&node, plain);
                self.one(node, &mut out)?;
            }
            if leaves && left.peek().is_some() {
                let mut rest = self.nodes(left.collect())?;
                let at = rest.iter().find_map(|node| match node {
                    Node::Line(line) | Node::Block { head: line, .. } => Some(line.at),
                    _ => None,
                });
                for node in &mut rest {
                    let Node::Line(line) = node else { continue };
                    match first(line) {
                        "return" => {
                            line.tokens[0] = word("reg0");
                            line.tokens.insert(1, Token::Sign("="));
                        }
                        "require" if self.loops.is_empty() => {
                            return Err(Error { line: line.at, message: "`require` cannot come after an `exit` or `return`; ask it before, or with `if`".into() });
                        }
                        _ => {}
                    }
                }
                let flag = self.loops.last().map_or(STAY, |one| &one.turn).to_owned();
                out.push(while_set(at.unwrap_or(1), &flag, rest));
                break;
            }
        }
        Ok(out)
    }

    fn leaves(&self, node: &Node, plain: bool) -> bool {
        let here: &[&str] = if plain { &["break"] } else { &["break", "continue"] };
        is_word(node, here) || is_word(node, &["exit"]) || matches!(node, Node::Block { head, body, .. } if says(body, &["exit"], true) || !is_loop(head) && says(body, here, false))
    }

    fn one(&mut self, node: Node, out: &mut Vec<Node>) -> Result<(), Error> {
        let (mut head, mut body, more) = match node {
            Node::Line(line) => return self.line(line, out),
            Node::Block { head, body, more } => (head, body, more),
            node => {
                out.push(node);
                return Ok(());
            }
        };
        let at = head.at;
        if first(&head) == "for" && let Some(by) = super::everyday::step(&mut head.tokens, at)? {
            self.in_steps(&mut head, &mut body, by, out);
        }
        match first(&head) {
            "case" => out.extend(self.nodes(body)?),
            "if" | "else" | "attempt" => {
                let body = self.nodes(body)?;
                out.push(Node::Block { head, body, more });
            }
            "for" | "while" | "repeat" => {
                self.count += 1;
                let n = self.count;
                let kind = first(&head).to_owned();
                let ends = says(&body, &["break"], false) || says(&body, &["exit"], true);
                let plain = kind == "for" && !ends && plain_continues(&body) == continues(&body);
                let turns = !plain && (ends || continues(&body) > 0);
                let one = Loop { turn: format!("loop_turn_{n}"), more: format!("loop_more_{n}"), plain };
                self.loops.push(one.clone());
                let mut body = self.nodes(body)?;
                self.loops.pop();
                if turns {
                    body.insert(0, set(at, &one.turn, "1"));
                    if !asked(&body, &one.turn) {
                        unset(&mut body, &one.turn);
                    }
                }
                if kind == "for" {
                    if ends {
                        out.push(set(at, &one.more, "1"));
                        body = vec![while_set(at, &one.more, body)];
                    }
                    out.push(Node::Block { head, body, more });
                    return Ok(());
                }
                let mut test = head.tokens;
                test[0] = word("if");
                let end = vec![set(at, &one.more, "0")];
                let body = if kind == "while" {
                    vec![block(at, test, body, false), block(at, vec![word("else")], end, true)]
                } else {
                    let last = body.iter().rev().find_map(|node| if let Node::Line(line) | Node::Block { head: line, .. } = node { Some(line.at) } else { None });
                    body.push(block(last.unwrap_or(at), test, end, false));
                    body
                };
                out.push(set(at, &one.more, TURNS));
                let over = vec![word("for"), word(format!("loop_{n}")), word("in"), Token::Number("0".into()), Token::Sign(".."), word(&one.more)];
                out.push(block(at, over, body, false));
            }
            _ => {
                let body = self.root(body, at)?;
                out.push(Node::Block { head, body, more });
            }
        }
        Ok(())
    }

    /// `for n in 0..101 step 10` goes over the turns, and each has its `n`.
    fn in_steps(&mut self, head: &mut Line, body: &mut Vec<Node>, by: Vec<Token>, out: &mut Vec<Node>) {
        self.count += 1;
        let (at, n) = (head.at, self.count);
        let down = matches!(head.tokens.last(), Some(Token::Word(word)) if word == "backwards");
        if down {
            head.tokens.pop();
        }
        let dots = head.tokens.iter().position(|token| *token == Token::Sign("..")).expect("asked before");
        let given = |tokens: Vec<Token>, name: Token| Node::Line(Line { at, tokens: [name, Token::Sign("=")].into_iter().chain(tokens).collect(), note: None });
        let [low, high, step, turn] = ["loop_low", "loop_high", "loop_step", "loop_turns"].map(|name| word(format!("{name}_{n}")));
        // each is worked out once, before the first turn
        let mut kept = |tokens: Vec<Token>, name: Token| match tokens.as_slice() {
            [one @ Token::Number(_)] => one.clone(),
            _ => {
                out.push(given(tokens, name.clone()));
                name
            }
        };
        let (low, high, step) = (kept(head.tokens[3..dots].to_vec(), low), kept(head.tokens[dots + 1..].to_vec(), high), kept(by, step));
        let one = || Token::Number("1".into());
        let far = vec![turn.clone(), Token::Sign("*"), step.clone()];
        let value: Vec<Token> = match down {
            false => [low.clone(), Token::Sign("+")].into_iter().chain(far).collect(),
            true => [high.clone(), Token::Sign("-"), one(), Token::Sign("-")].into_iter().chain(far).collect(),
        };
        body.insert(0, given(value, head.tokens[1].clone()));
        let turns = [Token::Sign("("), high, Token::Sign("-"), low, Token::Sign("+"), step.clone(), Token::Sign("-"), one(), Token::Sign(")"), Token::Sign("/"), step];
        head.tokens = [head.tokens[0].clone(), turn, head.tokens[2].clone(), Token::Number("0".into()), Token::Sign("..")].into_iter().chain(turns).collect();
    }

    fn line(&mut self, line: Line, out: &mut Vec<Node>) -> Result<(), Error> {
        let at = line.at;
        let wrong = |message: &str| Err(Error { line: at, message: message.into() });
        match (first(&line), line.tokens.len()) {
            // nothing is gone over: this time is over
            ("return" | "continue", 1) if self.loops.is_empty() || first(&line) == "return" => return self.line(Line { tokens: vec![word("exit")], ..line }, out),
            ("break", 1) if self.loops.is_empty() => return wrong(&format!("`{}` stands in a loop: `for`, `while` or `repeat`", first(&line))),
            ("continue", 1) if !self.loops.last().is_some_and(|one| one.plain) => {
                out.extend(self.loops.last().map(|one| set(at, &one.turn, "0")));
            }
            ("break", 1) => {
                let one = self.loops.last().expect("asked above");
                out.extend([set(at, &one.turn, "0"), set(at, &one.more, "0")]);
            }
            ("exit", 1) => {
                self.stay = true;
                out.extend(self.loops.iter().flat_map(|one| [set(at, &one.turn, "0"), set(at, &one.more, "0")]));
                out.push(set(at, STAY, "0"));
            }
            ("exit", 4..) if line.tokens[1] == Token::Sign("(") => return wrong("`exit` takes nothing with it; an answer is given like this: `return 5;`"),
            ("inc" | "dec", 4..) if line.tokens[1] == Token::Sign("(") && line.tokens.last() == Some(&Token::Sign(")")) => {
                let sign = Token::Sign(if first(&line) == "inc" { "+=" } else { "-=" });
                let inside = &line.tokens[2..line.tokens.len() - 1];
                let mut open = 0i32;
                let comma = inside.iter().position(|token| {
                    open += i32::from(matches!(token, Token::Sign("(" | "["))) - i32::from(matches!(token, Token::Sign(")" | "]")));
                    open == 0 && *token == Token::Sign(",")
                });
                let (place, by) = match comma {
                    Some(comma) => (&inside[..comma], inside[comma + 1..].to_vec()),
                    None => (inside, vec![Token::Number("1".into())]),
                };
                let tokens = place.iter().cloned().chain([sign]).chain(by).collect();
                out.push(Node::Line(Line { tokens, ..line }));
            }
            _ => out.push(Node::Line(line)),
        }
        Ok(())
    }
}

/// `case x of 1: …; 2, 5..9: …; else … end` as a chain of `if`s. `arms`: the labels (none for `else`) and what they do.
pub(super) fn case(at: usize, value: &[Token], arms: Vec<(usize, Option<Vec<Token>>, Vec<Node>)>) -> Result<Node, Error> {
    if value.is_empty() || arms.is_empty() {
        return Err(Error { line: at, message: "a `case` is written like this: `case n of 1: …; 2, 3: …; else …; end;`".into() });
    }
    if value.contains(&Token::Sign("(")) {
        return Err(Error { line: at, message: format!("keep this in a name first, so that it is worked out once: `it := {}; case it of …`", plain::tokens(value)) });
    }
    let mut out = Vec::new();
    // the numbers that have their branch already
    let mut taken: Vec<(i64, i64)> = Vec::new();
    let number = |tokens: &[Token]| if let [Token::Number(text)] = tokens { text.parse::<i64>().ok() } else { None };
    for (n, (at, labels, body)) in arms.into_iter().enumerate() {
        let mut tokens = if n > 0 { vec![word("else")] } else { Vec::new() };
        if let Some(labels) = labels {
            tokens.push(word("if"));
            for (n, label) in labels.split(|token| *token == Token::Sign(",")).enumerate() {
                if n > 0 {
                    tokens.push(word("or"));
                }
                if label.is_empty() {
                    return Err(Error { line: at, message: "a value is missing before the `:`".into() });
                }
                let range = match label.iter().position(|token| *token == Token::Sign("..")) {
                    Some(to) => number(&label[..to]).zip(number(&label[to + 1..])),
                    None => number(label).map(|one| (one, one)),
                };
                if let Some((from, to)) = range {
                    if from > to {
                        return Err(Error { line: at, message: format!("nothing is from {from} to {to}; the smaller number stands first: `{to}..{from}`") });
                    }
                    if taken.iter().any(|(a, b)| *a <= from && to <= *b) {
                        return Err(Error { line: at, message: format!("`{}` has a branch above this one, so this one never runs", plain::tokens(label)) });
                    }
                    taken.push((from, to));
                }
                tokens.extend(value.iter().cloned());
                match label.iter().position(|token| *token == Token::Sign("..")) {
                    Some(to) => {
                        tokens.extend([word("in")]);
                        tokens.extend(label[..=to].iter().cloned());
                        tokens.extend(one_more(&label[to + 1..]));
                    }
                    None => {
                        tokens.push(Token::Sign("=="));
                        tokens.extend(label.iter().cloned());
                    }
                }
            }
        } else if n == 0 {
            return Err(Error { line: at, message: "a `case` needs a value before its `else`".into() });
        }
        out.push(block(at, tokens, body, n > 0));
    }
    Ok(block(at, vec![word("case")], out, false))
}

/// `value + 1`: the plain text's ranges end before their last number.
pub(super) fn one_more(value: &[Token]) -> Vec<Token> {
    if let [Token::Number(text)] = value
        && let Ok(number) = text.parse::<i64>()
    {
        return vec![Token::Number((number + 1).to_string())];
    }
    value.iter().cloned().chain([Token::Sign("+"), Token::Number("1".into())]).collect()
}
