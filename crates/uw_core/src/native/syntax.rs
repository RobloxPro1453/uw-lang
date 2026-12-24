//! Text of a Native block as statements. One line is one statement; braces hold blocks.

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Int(i64),
    /// `1.5`, in thousandths
    Real(i64),
    Text(String),
    Name(String),
    Dot(Box<Expr>, String),
    Call(Box<Expr>, Vec<(Option<String>, Expr)>),
    Bin(&'static str, Box<Expr>, Box<Expr>),
    Range(Box<Expr>, Box<Expr>),
    /// `troop.slots[n]`: a slot by its number
    Slot(Box<Expr>, Box<Expr>),
    /// `[a, b]`, what `in` looks through
    List(Vec<Expr>),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Cond {
    And(Vec<Cond>),
    Or(Vec<Cond>),
    Not(Box<Cond>),
    Compare(&'static str, Expr, Expr),
    In(Expr, Expr),
    Test(Expr),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Stmt {
    pub line: u32,
    pub kind: Kind,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    Params(Vec<String>),
    /// What some names stand for: `var town = party`
    Var(Vec<(String, String)>),
    Set(Expr, Expr),
    /// `+=` and the rest, by the arithmetic sign.
    Change(&'static str, Expr, Expr),
    Run(Expr),
    Require(Cond),
    /// What a script answers, as its last line
    Return(Expr),
    /// Each arm: its condition (`None` for `attempt` and a plain `else`) and body.
    Arms(Vec<(Option<Cond>, Vec<Stmt>)>),
    /// `for x in xs where … {`: `only` holds for the ones the body is run for
    For { var: String, over: Expr, backwards: bool, only: Option<Cond>, body: Vec<Stmt> },
    /// A line of a `when { … }` that is a call: a condition, if what it calls is one
    Ask(Expr),
    /// On with the next one of the loop
    Continue,
}

impl Expr {
    /// Is one of its names, or one behind a dot, such a one?
    pub fn names(&self, is: &dyn Fn(&str) -> bool) -> bool {
        match self {
            Expr::Int(_) | Expr::Real(_) | Expr::Text(_) => false,
            Expr::Name(name) => is(name),
            Expr::Dot(object, word) => is(word) || object.names(is),
            Expr::Call(callee, args) => callee.names(is) || args.iter().any(|(_, arg)| arg.names(is)),
            Expr::Bin(_, a, b) | Expr::Range(a, b) | Expr::Slot(a, b) => a.names(is) || b.names(is),
            Expr::List(items) => items.iter().any(|item| item.names(is)),
        }
    }
}

impl Cond {
    pub fn names(&self, is: &dyn Fn(&str) -> bool) -> bool {
        match self {
            Cond::And(all) | Cond::Or(all) => all.iter().any(|one| one.names(is)),
            Cond::Not(one) => one.names(is),
            Cond::Compare(_, a, b) | Cond::In(a, b) => a.names(is) || b.names(is),
            Cond::Test(one) => one.names(is),
        }
    }
}

impl Stmt {
    /// [`Expr::names`] of all that stands in the line, and in the lines inside it.
    pub fn names(&self, is: &dyn Fn(&str) -> bool) -> bool {
        match &self.kind {
            Kind::Params(_) | Kind::Var(_) | Kind::Continue => false,
            Kind::Set(a, b) | Kind::Change(_, a, b) => a.names(is) || b.names(is),
            Kind::Run(one) | Kind::Return(one) | Kind::Ask(one) => one.names(is),
            Kind::Require(cond) => cond.names(is),
            Kind::Arms(arms) => arms.iter().any(|(cond, body)| cond.as_ref().is_some_and(|cond| cond.names(is)) || body.iter().any(|stmt| stmt.names(is))),
            Kind::For { over, only, body, .. } => over.names(is) || only.as_ref().is_some_and(|only| only.names(is)) || body.iter().any(|stmt| stmt.names(is)),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Word(String),
    Int(i64),
    Real(i64),
    Text(String),
    Sign(&'static str),
    Line,
    End,
}

/// Longest first, so `..` is not two dots and `+=` not a plus.
const SIGNS: &[&str] = &[
    "..", "==", "!=", "<=", ">=", "+=", "-=", "*=", "/=", "%=", "<<", ">>", "(", ")", "{", "}", "[", "]", ",", ".", "=", "<", ">", "+",
    "-", "*", "/~", "/", "%", "|", "&",
];

/// Words that start or join a statement; no variable can have one as its name.
pub const KEYWORDS: &[&str] = &[
    "if", "else", "for", "in", "where", "when", "and", "or", "not", "require", "attempt", "params", "backwards", "global", "local", "kit", "while",
    "let", "var", "fn", "on", "every", "return", "break", "continue", "wait", "after", "start", "emit", "ms", "true", "false",
];

/// The words of the text itself, for an editor to offer.
pub const KEYWORDS_IN_USE: &[&str] = &["if", "else", "for", "in", "where", "and", "or", "not", "continue", "require", "attempt", "backwards", "return", "true", "false", "global", "kit"];

type Res<T> = Result<T, (u32, String)>;

fn tokens(text: &str) -> Res<Vec<(u32, Tok)>> {
    let mut out: Vec<(u32, Tok)> = Vec::new();
    let mut line = 1u32;
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        if c == '\n' {
            if !matches!(out.last(), Some((_, Tok::Line)) | None) {
                out.push((line, Tok::Line));
            }
            line += 1;
            rest = &rest[1..];
        } else if c.is_whitespace() {
            rest = &rest[c.len_utf8()..];
        } else if rest.starts_with("//") {
            rest = &rest[rest.find('\n').unwrap_or(rest.len())..];
        } else if c == '"' {
            let (value, used) = text_literal(rest).ok_or((line, "this text has no closing `\"`".to_owned()))?;
            out.push((line, Tok::Text(value)));
            rest = &rest[used..];
        } else if c.is_ascii_digit() {
            let hex = rest.starts_with("0x");
            let body = if hex { &rest[2..] } else { rest };
            let len = body.find(|c: char| if hex { !c.is_ascii_hexdigit() } else { !c.is_ascii_digit() }).unwrap_or(body.len());
            let value = i64::from_str_radix(&body[..len], if hex { 16 } else { 10 })
                .map_err(|_| (line, format!("`{}` is not a number the game can hold", &body[..len])))?;
            rest = &body[len..];
            // `1.5`; `1..5` goes from one to five
            let behind = rest.strip_prefix('.').filter(|behind| !hex && behind.starts_with(|c: char| c.is_ascii_digit()));
            let Some(behind) = behind else {
                out.push((line, Tok::Int(value)));
                continue;
            };
            let len = behind.find(|c: char| !c.is_ascii_digit()).unwrap_or(behind.len());
            let parts: i64 = format!("{:0<4}", &behind[..len.min(4)]).parse().expect("only digits");
            // the fourth digit rounds the third
            let real = value.checked_mul(1000).and_then(|value| value.checked_add((parts + 5) / 10));
            out.push((line, Tok::Real(real.ok_or_else(|| (line, format!("`{value}` is not a number the game can hold")))?)));
            rest = &behind[len..];
        } else if c.is_ascii_alphabetic() || c == '_' {
            let len = rest.find(|c: char| !c.is_ascii_alphanumeric() && c != '_').unwrap_or(rest.len());
            out.push((line, Tok::Word(rest[..len].to_owned())));
            rest = &rest[len..];
        } else {
            let sign = SIGNS.iter().find(|sign| rest.starts_with(**sign)).ok_or((line, format!("`{c}` does not belong here")))?;
            out.push((line, Tok::Sign(sign)));
            rest = &rest[sign.len()..];
        }
    }
    out.push((line, Tok::Line));
    out.push((line, Tok::End));
    Ok(out)
}

/// The value of the literal `text` starts with, and how many bytes it takes.
fn text_literal(text: &str) -> Option<(String, usize)> {
    let mut out = String::new();
    let mut chars = text.char_indices().skip(1);
    while let Some((at, c)) = chars.next() {
        match c {
            '"' => return Some((out, at + 1)),
            '\\' => match chars.next()?.1 {
                'n' => out.push('\n'),
                't' => out.push('\t'),
                'r' => out.push('\r'),
                other => out.push(other),
            },
            '\n' => return None,
            other => out.push(other),
        }
    }
    None
}

/// What the one literal `text` is says.
pub fn unquote(text: &str) -> Option<String> {
    text.starts_with('"').then(|| text_literal(text)).flatten().filter(|(_, used)| *used == text.len()).map(|(value, _)| value)
}

/// A text as [`text_literal`] reads it.
pub fn quote(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

struct Parser {
    toks: Vec<(u32, Tok)>,
    at: usize,
    depth: usize,
    /// a `when { … }`: its own lines may be conditions, with no word before them
    bare: bool,
    lists: bool,
}

/// Blocks and parentheses may nest this deep; past it the text is refused instead of the stack running out.
const MAX_DEPTH: usize = 120;

/// `lists`: does `occupation.kingdom_hero` name one of the kit's numbers here (`Atlas::speaks`)?
pub fn parse(text: &str, lists: bool) -> Res<Vec<Stmt>> {
    let mut parser = Parser { toks: tokens(text)?, at: 0, depth: 0, bare: false, lists };
    parser.lines();
    parser.bare = parser.word("when");
    let body = parser.block()?;
    match parser.peek() {
        Tok::End => Ok(body),
        _ => Err(parser.error("this `}` closes nothing")),
    }
}

/// The lines of a condition's block as a `when { … }` holds them: what is asked there needs no `require`.
pub fn bare(text: &str) -> String {
    let mut out = String::new();
    for line in text.lines() {
        let rest = line.strip_prefix("require ").filter(|rest| {
            // a condition over several lines is read with its first one
            let end = text[rest.as_ptr() as usize - text.as_ptr() as usize..].split("\nrequire ").next().unwrap_or(rest);
            parse(&format!("when\n{end}"), true).is_ok_and(|stmts| matches!(stmts.first(), Some(Stmt { kind: Kind::Require(_) | Kind::Ask(_), .. })))
        });
        out.push_str(rest.unwrap_or(line));
        out.push('\n');
    }
    out
}

/// One condition on its own, as an `if` head writes it.
pub fn parse_condition(text: &str, lists: bool) -> Res<Cond> {
    let mut parser = Parser { toks: tokens(text)?, at: 0, depth: 0, bare: false, lists };
    parser.condition()
}

/// One value that is all of `text`.
pub fn parse_value(text: &str, lists: bool) -> Option<Expr> {
    let mut parser = Parser { toks: tokens(text).ok()?, at: 0, depth: 0, bare: false, lists };
    let value = parser.sum().ok()?;
    parser.lines();
    matches!(parser.peek(), Tok::End).then_some(value)
}

impl Parser {
    fn peek(&self) -> &Tok {
        &self.toks[self.at.min(self.toks.len() - 1)].1
    }
    fn line(&self) -> u32 {
        self.toks[self.at.min(self.toks.len() - 1)].0
    }
    fn error(&self, message: &str) -> (u32, String) {
        (self.line(), message.to_owned())
    }
    fn sign(&mut self, sign: &str) -> bool {
        let hit = matches!(self.peek(), Tok::Sign(s) if *s == sign);
        self.at += usize::from(hit);
        hit
    }
    fn word(&mut self, word: &str) -> bool {
        let hit = matches!(self.peek(), Tok::Word(w) if w == word);
        self.at += usize::from(hit);
        hit
    }
    fn need(&mut self, sign: &str) -> Res<()> {
        if self.sign(sign) {
            return Ok(());
        }
        Err(self.error(&format!("`{sign}` is missing here")))
    }
    fn name(&mut self) -> Res<String> {
        match self.peek().clone() {
            Tok::Word(word) => {
                self.at += 1;
                Ok(word)
            }
            _ => Err(self.error("a name is missing here")),
        }
    }
    fn lines(&mut self) {
        while matches!(self.peek(), Tok::Line) {
            self.at += 1;
        }
    }
    fn deeper<T>(&mut self, run: impl FnOnce(&mut Parser) -> Res<T>) -> Res<T> {
        if self.depth >= MAX_DEPTH {
            return Err(self.error("this is nested too deep"));
        }
        self.depth += 1;
        let out = run(self);
        self.depth -= 1;
        out
    }

    fn block(&mut self) -> Res<Vec<Stmt>> {
        let mut out = Vec::new();
        loop {
            self.lines();
            if matches!(self.peek(), Tok::End | Tok::Sign("}")) {
                return Ok(out);
            }
            let line = self.line();
            let when = matches!(self.peek(), Tok::Word(word) if word == "when");
            let kind = self.deeper(Parser::statement)?;
            if !matches!(self.peek(), Tok::Line | Tok::End | Tok::Sign("}")) {
                if when {
                    return Err((line, "`when` stands first, before everything the block does; further down ask with `if … then`".to_owned()));
                }
                return Err(self.error("this line should have ended here"));
            }
            out.push(Stmt { line, kind });
        }
    }

    fn braced(&mut self) -> Res<Vec<Stmt>> {
        self.need("{")?;
        let body = self.block()?;
        self.need("}")?;
        Ok(body)
    }

    fn statement(&mut self) -> Res<Kind> {
        if self.word("params") {
            let mut names = vec![self.name()?];
            while self.sign(",") {
                names.push(self.name()?);
            }
            return Ok(Kind::Params(names));
        }
        if matches!((self.peek(), self.toks.get(self.at + 1)), (Tok::Word(var), Some((_, Tok::Word(_)))) if var == "var") {
            self.word("var");
            let mut told = Vec::new();
            loop {
                let name = self.name()?;
                self.need("=")?;
                let kind = self.name()?;
                // `few = array[1..5] of integer`: how it is made is read by whoever keeps it
                let mut whole = kind.clone();
                if kind == "array" || kind == "list" && !matches!(self.peek(), Tok::Sign(",") | Tok::Line | Tok::End) {
                    let mut open = 0;
                    loop {
                        match self.peek().clone() {
                            Tok::Line | Tok::End => break,
                            Tok::Sign(",") if open == 0 => break,
                            Tok::Sign(sign) => {
                                open += i32::from(sign == "[") - i32::from(sign == "]");
                                whole.push_str(sign);
                            }
                            Tok::Word(word) => whole = format!("{whole} {word}"),
                            Tok::Int(n) => whole = format!("{whole}{n}"),
                            _ => return Err(self.error("a list is told like this: `few: array[1..5] of integer`")),
                        }
                        self.at += 1;
                    }
                }
                told.push((name, whole));
                if !self.sign(",") {
                    return Ok(Kind::Var(told));
                }
            }
        }
        // what may be left out, or comes back: the callers know it ([`super::read::Given`])
        if matches!((self.peek(), self.toks.get(self.at + 1)), (Tok::Word(given), Some((_, Tok::Word(_)))) if given == "given") {
            self.word("given");
            self.name()?;
            if self.sign("=") {
                self.sum()?;
            }
            return Ok(Kind::Var(Vec::new()));
        }
        if self.word("require") {
            return Ok(Kind::Require(self.condition()?));
        }
        if self.word("return") {
            if matches!(self.peek(), Tok::Line | Tok::End | Tok::Sign("}")) {
                return Err(self.error("say what the script answers: `return 1`"));
            }
            return self.told(Kind::Return);
        }
        if self.word("for") {
            let var = self.name()?;
            if !self.word("in") {
                return Err(self.error("`in` is missing: `for town in towns`"));
            }
            let over = self.range()?;
            let backwards = self.word("backwards");
            let only = if self.word("where") { Some(self.condition()?) } else { None };
            return Ok(Kind::For { var, over, backwards, only, body: self.braced()? });
        }
        if matches!(self.peek(), Tok::Word(w) if w == "if" || w == "attempt") {
            let mut arms = Vec::new();
            loop {
                let cond = if self.word("if") {
                    Some(self.condition()?)
                } else {
                    // `attempt`, or the plain `else` that ends the chain
                    self.word("attempt");
                    None
                };
                arms.push((cond, self.braced()?));
                // `else` may stand on the line after the `}`
                let back = self.at;
                self.lines();
                if !self.word("else") {
                    self.at = back;
                    return Ok(Kind::Arms(arms));
                }
            }
        }
        if self.word("continue") {
            return Ok(Kind::Continue);
        }
        if self.bare && self.depth == 1 {
            let back = self.at;
            if let Ok(cond) = self.condition()
                && matches!(self.peek(), Tok::Line | Tok::End | Tok::Sign("}"))
            {
                return Ok(match cond {
                    Cond::Test(call @ Expr::Call(..)) => Kind::Ask(call),
                    cond => Kind::Require(cond),
                });
            }
            self.at = back;
        }
        // `let` reads the same with or without it: the first line that sets a name makes it
        self.word("let");
        let place = self.postfix()?;
        if self.sign("=") {
            return self.told(|value| Kind::Set(place.clone(), value));
        }
        for (sign, plain) in [("+=", "+"), ("-=", "-"), ("*=", "*"), ("/=", "/"), ("%=", "%")] {
            if self.sign(sign) {
                return Ok(Kind::Change(plain, place, self.sum()?));
            }
        }
        Ok(Kind::Run(place))
    }

    /// What is set or answered: a value, or a condition that is then true or false (`won := not lost and gold > 5`).
    fn told(&mut self, is: impl Fn(Expr) -> Kind) -> Res<Kind> {
        let (back, line) = (self.at, self.line());
        let ends = |parser: &Self| matches!(parser.peek(), Tok::Line | Tok::End | Tok::Sign("}"));
        let value = self.range();
        if value.is_ok() && ends(self) {
            return value.map(is);
        }
        let there = std::mem::replace(&mut self.at, back);
        match self.condition() {
            Ok(cond) if ends(self) && !matches!(cond, Cond::Test(_)) => {
                let arm = |n: i64| vec![Stmt { line, kind: is(Expr::Int(n)) }];
                Ok(Kind::Arms(vec![(Some(cond), arm(1)), (None, arm(0))]))
            }
            _ => {
                self.at = there;
                value.map(is)
            }
        }
    }

    fn condition(&mut self) -> Res<Cond> {
        let mut parts = vec![self.all()?];
        while self.word("or") {
            self.lines();
            parts.push(self.all()?);
        }
        Ok(if parts.len() == 1 { parts.remove(0) } else { Cond::Or(parts) })
    }

    fn all(&mut self) -> Res<Cond> {
        let mut parts = vec![self.single()?];
        while self.word("and") {
            self.lines();
            parts.push(self.single()?);
        }
        Ok(if parts.len() == 1 { parts.remove(0) } else { Cond::And(parts) })
    }

    fn single(&mut self) -> Res<Cond> {
        if self.word("not") {
            return Ok(Cond::Not(Box::new(self.deeper(Parser::single)?)));
        }
        if matches!(self.peek(), Tok::Sign("(")) {
            // a group of conditions, or a number in parentheses: the sign after the `)` tells
            let back = self.at;
            self.at += 1;
            if let Ok(inner) = self.deeper(Parser::condition) {
                if self.sign(")") && !matches!(self.peek(), Tok::Sign(s) if !matches!(*s, "{" | ")" | "}" | ",")) {
                    return Ok(inner);
                }
            }
            self.at = back;
        }
        let left = self.sum()?;
        for sign in ["==", "!=", "<=", ">=", "<", ">"] {
            if self.sign(sign) {
                return Ok(Cond::Compare(sign, left, self.sum()?));
            }
        }
        if self.word("in") {
            return Ok(Cond::In(left, self.range()?));
        }
        let back = self.at;
        if self.word("not") {
            if self.word("in") {
                return Ok(Cond::Not(Box::new(Cond::In(left, self.range()?))));
            }
            self.at = back;
        }
        Ok(Cond::Test(left))
    }

    fn range(&mut self) -> Res<Expr> {
        if self.sign("[") {
            let mut items = Vec::new();
            self.lines();
            while !self.sign("]") {
                items.push(self.sum()?);
                self.lines();
                if !self.sign(",") {
                    self.need("]")?;
                    break;
                }
                self.lines();
            }
            return Ok(Expr::List(items));
        }
        let first = self.sum()?;
        if self.sign("..") {
            return Ok(Expr::Range(Box::new(first), Box::new(self.sum()?)));
        }
        Ok(first)
    }

    fn sum(&mut self) -> Res<Expr> {
        self.level(0)
    }

    fn level(&mut self, level: usize) -> Res<Expr> {
        const LEVELS: [&[&str]; 4] = [&["|"], &["&"], &["+", "-"], &["*", "/~", "/", "%"]];
        let Some(signs) = LEVELS.get(level) else { return self.deeper(Parser::unary) };
        let mut left = self.level(level + 1)?;
        'more: loop {
            for sign in *signs {
                if self.sign(sign) {
                    let right = self.level(level + 1)?;
                    left = Expr::Bin(sign, Box::new(left), Box::new(right));
                    continue 'more;
                }
            }
            return Ok(left);
        }
    }

    fn unary(&mut self) -> Res<Expr> {
        if self.sign("-") {
            return match self.deeper(Parser::unary)? {
                Expr::Int(n) => Ok(Expr::Int(-n)),
                Expr::Real(n) => Ok(Expr::Real(-n)),
                other => Ok(Expr::Bin("-", Box::new(Expr::Int(0)), Box::new(other))),
            };
        }
        self.postfix()
    }

    fn postfix(&mut self) -> Res<Expr> {
        let mut out = match self.peek().clone() {
            Tok::Int(n) => {
                self.at += 1;
                Expr::Int(n)
            }
            Tok::Real(n) => {
                self.at += 1;
                Expr::Real(n)
            }
            Tok::Text(text) => {
                self.at += 1;
                Expr::Text(text)
            }
            Tok::Word(word) => {
                self.at += 1;
                Expr::Name(word)
            }
            Tok::Sign("(") => {
                self.at += 1;
                let inner = self.deeper(Parser::range)?;
                // `(x, y)`: a place
                if self.sign(",") {
                    let mut items = vec![inner];
                    loop {
                        items.push(self.deeper(Parser::sum)?);
                        if !self.sign(",") {
                            break;
                        }
                    }
                    self.need(")")?;
                    Expr::List(items)
                } else {
                    self.need(")")?;
                    inner
                }
            }
            _ => return Err(self.error("a value is missing here")),
        };
        loop {
            if self.sign(".") {
                let word = self.name()?;
                out = match out {
                    // one of the kit's numbers by its list: `occupation.kingdom_hero`
                    Expr::Name(list) if self.lists && uw_atlas::speech::is_list(&list) => Expr::Name(format!("{list}.{word}")),
                    other => Expr::Dot(Box::new(other), word),
                };
            } else if !matches!(out, Expr::Int(_) | Expr::Text(_)) && self.sign("[") {
                // `troop.prices[n]` and `troop.prices.slots[n]` are the same
                let object = match out {
                    Expr::Dot(object, word) if word == "slots" => object,
                    other => Box::new(other),
                };
                let slot = self.deeper(Parser::sum)?;
                out = Expr::Slot(object, Box::new(slot));
                // `board[2, 3]`
                while self.sign(",") {
                    let next = self.deeper(Parser::sum)?;
                    out = Expr::Slot(Box::new(out), Box::new(next));
                }
                self.need("]")?;
            } else if self.sign("(") {
                let mut args = Vec::new();
                self.lines();
                while !self.sign(")") {
                    let label = match (self.peek().clone(), &self.toks[(self.at + 1).min(self.toks.len() - 1)].1) {
                        (Tok::Word(word), Tok::Sign("=")) => {
                            self.at += 2;
                            Some(word)
                        }
                        _ => None,
                    };
                    args.push((label, self.deeper(Parser::range)?));
                    self.lines();
                    if !self.sign(",") {
                        self.need(")")?;
                        break;
                    }
                    self.lines();
                }
                // `message("…")` is the one thing everybody writes
                if matches!(&out, Expr::Name(name) if name == "message") {
                    out = Expr::Dot(Box::new(Expr::Name("display".to_owned())), "message".to_owned());
                }
                out = Expr::Call(Box::new(out), args);
            } else {
                return Ok(out);
            }
        }
    }
}
