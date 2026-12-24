//! A Pascal file as an editor sees it: half written, and still read. Words with their places, the items a file
//! holds (procedures, cards, `record`, `var`) and what each says of its variables. Nothing here is ever an error;
//! what is wrong in a file the compiler says (`native_text`).

use uw_core::pascal::snake;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Word,
    Number,
    Text,
    Sign,
    Note,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Token {
    pub kind: Kind,
    pub start: usize,
    pub end: usize,
    pub line: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Role {
    Param,
    /// a procedure inside this one; `is` says which of the two
    Inner,
    Local,
    /// a loop's, or one that is only given a value
    Loop,
    /// of the whole mod
    Own,
    /// of a `record`
    Field,
    /// `questions:` in a talk, which a `goto` goes back to
    Point,
}

#[derive(Debug, Clone)]
pub(super) struct Var {
    pub name: String,
    /// its word
    pub token: usize,
    /// `town`, `integer`; empty when nobody said
    pub is: String,
    pub list: bool,
    pub role: Role,
    /// the value it first gets, for one whose kind nobody said
    pub value: Option<usize>,
    /// where in the file it is known: in all of the thing it stands in, or in the procedure inside of it
    pub scope: (usize, usize),
}

/// One thing a file holds, from its first word to the next thing's.
#[derive(Debug, Clone, Default)]
pub(super) struct Item {
    /// `procedure`, `menu`, `record`; without the `extend` before it
    pub kind: String,
    pub extend: bool,
    pub name: Option<usize>,
    pub from: usize,
    pub to: usize,
    pub vars: Vec<Var>,
    /// what a function answers with
    pub answer: Option<String>,
    /// the procedures inside it, by their first and last words
    inner: Vec<(usize, usize)>,
}

impl Item {
    /// The variables that are known at this byte of the file, those of the innermost procedure first.
    pub fn known(&self, at: usize) -> Vec<&Var> {
        let mut out: Vec<&Var> = self.vars.iter().filter(|var| var.scope.0 <= at && at <= var.scope.1).collect();
        out.sort_by_key(|var| std::cmp::Reverse(var.scope.0));
        out
    }

    /// Is what is told at the token `told` known at the token `at`?
    fn reaches(&self, told: usize, at: usize) -> bool {
        self.inner.iter().all(|(from, to)| !(*from + 1 < told && told <= *to) || *from <= at && at <= *to)
    }

    pub fn is_procedure(&self) -> bool {
        matches!(self.kind.as_str(), "procedure" | "function")
    }

    /// Does code stand right in its `begin … end`?
    pub fn is_code(&self) -> bool {
        self.is_procedure() || matches!(self.kind.as_str(), "every" | "on")
    }

    pub fn params(&self) -> impl Iterator<Item = &Var> {
        self.vars.iter().filter(|var| var.role == Role::Param)
    }
}

pub(super) struct Code {
    pub text: String,
    /// without the notes
    pub tokens: Vec<Token>,
    pub notes: Vec<Token>,
    pub items: Vec<Item>,
    lines: Vec<usize>,
}

const SIGNS: [&str; 11] = [":=", "..", "<>", "<=", ">=", "+=", "-=", "*=", "==", "!=", "/="];

/// Does the word say that what follows is a thing of the game's, which is changed here and not made?
fn is_of_the_game(word: &str) -> bool {
    matches!(word, "extend" | "override" | "remove")
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The words of a piece of a text that begins at `from` and on `line`.
pub(super) fn tokens(text: &str, from: usize, mut line: usize) -> Vec<Token> {
    let (mut at, mut out) = (from, Vec::new());
    while let Some(c) = text[at..].chars().next() {
        let rest = &text[at..];
        let (kind, len) = if c == '\n' {
            line += 1;
            at += 1;
            continue;
        } else if c.is_whitespace() || c == '\u{feff}' {
            at += c.len_utf8();
            continue;
        } else if rest.starts_with("//") {
            (Kind::Note, rest.find('\n').unwrap_or(rest.len()))
        } else if rest.starts_with("(*") {
            (Kind::Note, rest.find("*)").map_or(rest.len(), |end| end + 2))
        } else if c == '\'' || c == '"' {
            (Kind::Text, text_len(rest, c))
        } else if c.is_ascii_digit() || c == '$' && rest[1..].starts_with(|c: char| c.is_ascii_hexdigit()) {
            let mut len = 1;
            let bytes = rest.as_bytes();
            while bytes.get(len).is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_' || *b == b'.' && bytes.get(len + 1).is_some_and(u8::is_ascii_digit)) {
                len += 1;
            }
            (Kind::Number, len)
        } else if is_word(c) || c == '&' && rest[1..].starts_with(is_word) {
            let from = usize::from(c == '&');
            (Kind::Word, from + rest[from..].find(|c| !is_word(c)).unwrap_or(rest.len() - from))
        } else {
            (Kind::Sign, SIGNS.iter().find(|sign| rest.starts_with(**sign)).map_or(c.len_utf8(), |sign| sign.len()))
        };
        out.push(Token { kind, start: at, end: at + len, line });
        line += rest[..len].matches('\n').count();
        at += len;
    }
    out
}

/// A text with its quotes; one that is not closed goes to the end of its line.
fn text_len(rest: &str, quote: char) -> usize {
    let mut chars = rest.char_indices().skip(1).peekable();
    while let Some((at, c)) = chars.next() {
        match c {
            '\n' => return at,
            '\\' => drop(chars.next()),
            c if c == quote => {
                if chars.peek().is_some_and(|(_, c)| *c == quote) {
                    chars.next();
                } else {
                    return at + 1;
                }
            }
            _ => {}
        }
    }
    rest.len()
}

impl Code {
    pub fn read(text: &str) -> Code {
        let all = tokens(text, 0, 0);
        let (notes, tokens): (Vec<Token>, Vec<Token>) = all.into_iter().partition(|token| token.kind == Kind::Note);
        let lines = std::iter::once(0).chain(text.match_indices('\n').map(|(at, _)| at + 1)).collect();
        let mut code = Code { text: text.to_owned(), tokens, notes, items: Vec::new(), lines };
        code.find_items();
        code
    }

    pub fn said(&self, token: usize) -> &str {
        self.tokens.get(token).map_or("", |token| &self.text[token.start..token.end])
    }

    /// The word as the compiler has it (`KingHarlaus` is `king_harlaus`); empty for a sign or a text.
    pub fn word(&self, token: usize) -> String {
        match self.tokens.get(token) {
            Some(Token { kind: Kind::Word, .. }) => snake(self.said(token)),
            _ => String::new(),
        }
    }

    pub fn is(&self, token: usize, sign: &str) -> bool {
        self.tokens.get(token).is_some_and(|token| token.kind == Kind::Sign) && self.said(token) == sign
    }

    pub fn line(&self, line: usize) -> &str {
        let from = self.lines.get(line).copied().unwrap_or(self.text.len());
        let to = self.lines.get(line + 1).copied().unwrap_or(self.text.len());
        self.text[from..to].trim_end_matches(['\n', '\r'])
    }

    /// The byte a place of the editor is at (it counts in UTF-16).
    pub fn offset(&self, line: usize, character: usize) -> usize {
        let from = self.lines.get(line).copied().unwrap_or(self.text.len());
        let mut left = character;
        for (at, c) in self.line(line).char_indices() {
            if left == 0 {
                return from + at;
            }
            left = left.saturating_sub(c.len_utf16());
        }
        from + self.line(line).len()
    }

    /// `(line, character)` of a byte.
    pub fn place(&self, offset: usize) -> (usize, usize) {
        let line = self.lines.partition_point(|start| *start <= offset).saturating_sub(1);
        (line, self.text[self.lines[line]..offset].chars().map(char::len_utf16).sum())
    }

    /// The item the byte is in.
    pub fn item_at(&self, offset: usize) -> Option<&Item> {
        let next = self.tokens.partition_point(|token| token.start < offset);
        self.items.iter().rfind(|item| item.from < next)
    }

    /// The variable of a block that is known from this byte on.
    pub fn local(&self, from: usize, name: &str) -> Option<&Var> {
        self.items.iter().flat_map(|item| &item.vars).find(|var| var.scope.0 == from && var.name == name)
    }

    fn first_of_line(&self, token: usize) -> bool {
        self.lines.get(self.tokens[token].line).is_some_and(|start| *start == self.tokens[token].start) || token == 0
    }

    fn find_items(&mut self) {
        let mut starts: Vec<usize> = Vec::new();
        // a procedure whose `begin` is still to come: a `var` is its own
        let mut head = false;
        for n in 0..self.tokens.len() {
            if self.tokens[n].kind != Kind::Word {
                continue;
            }
            let word = self.word(n);
            if self.first_of_line(n) && !matches!(word.as_str(), "begin" | "end" | "else" | "until" | "do" | "then") && !(word == "var" && head) {
                starts.push(n);
                let kind = if is_of_the_game(&word) { self.word(n + 1) } else { word };
                head = matches!(kind.as_str(), "procedure" | "function" | "every" | "on");
            } else if word == "begin" {
                head = false;
            }
        }
        for (n, from) in starts.iter().enumerate() {
            let to = starts.get(n + 1).copied().unwrap_or(self.tokens.len());
            let item = self.item(*from, to);
            self.items.push(item);
        }
    }

    fn item(&self, from: usize, to: usize) -> Item {
        let extend = is_of_the_game(&self.word(from));
        let first = from + usize::from(extend);
        let mut item = Item { kind: self.word(first), extend, from, to, ..Item::default() };
        let named = !matches!(item.kind.as_str(), "var" | "every" | "on") && first + 1 < to && self.tokens[first + 1].kind == Kind::Word;
        item.name = named.then_some(first + 1);
        let mut n = first + 1 + usize::from(named);
        if item.is_code() {
            self.inner(n, to, &mut item.inner);
        }
        if item.is_procedure() || item.kind == "card" {
            if self.is(n, "(") {
                n = self.told(n + 1, to, Role::Param, &mut item.vars) + 1;
            }
            if item.kind == "function" && self.is(n, ":") {
                item.answer = Some(self.word(n + 1)).filter(|answer| !answer.is_empty());
            }
        }
        match item.kind.as_str() {
            "var" => drop(self.told(n, to, Role::Own, &mut item.vars)),
            "record" => drop(self.told(n + usize::from(self.is(n, ";")), to, Role::Field, &mut item.vars)),
            _ => {
                while n < to {
                    n = self.variable(n, to, &mut item);
                }
                if item.kind == "talk" {
                    self.points(from, to, &mut item.vars);
                }
            }
        }
        let ends = (self.tokens[from].start, self.tokens.get(to).map_or(usize::MAX, |next| next.start - 1));
        for var in &mut item.vars {
            // the name of one is known around it
            let own = item.inner.iter().filter(|(from, to)| from + 1 < var.token && var.token <= *to).max_by_key(|(from, _)| *from);
            var.scope = own.map_or(ends, |(from, to)| (self.tokens[*from].start, self.tokens[*to].end));
        }
        item
    }

    /// The procedures inside another one, between `n` and `to`; the token behind them and the code they stand above.
    fn inner(&self, mut n: usize, to: usize, out: &mut Vec<(usize, usize)>) -> usize {
        while n < to {
            match self.word(n).as_str() {
                "procedure" | "function" => {
                    let me = out.len();
                    out.push((n, to - 1));
                    let end = self.inner(n + 1, to, out);
                    out[me].1 = end - 1;
                    n = end;
                }
                "begin" => {
                    let mut open = 0;
                    while n < to {
                        match self.word(n).as_str() {
                            "begin" | "case" => open += 1,
                            "end" => open -= 1,
                            _ => {}
                        }
                        n += 1;
                        if open == 0 {
                            break;
                        }
                    }
                    return n;
                }
                _ => n += 1,
            }
        }
        to
    }

    /// One word of code: does a variable begin here? The next one to look at.
    fn variable(&self, n: usize, to: usize, item: &mut Item) -> usize {
        let word = self.word(n);
        let known = item.vars.iter().any(|var| var.name == word && item.reaches(var.token, n));
        let vars = &mut item.vars;
        if word == "var" {
            return self.told(n + 1, to, Role::Local, vars).max(n + 1);
        }
        // one inside another: what it takes is known in it
        let inner = matches!(word.as_str(), "procedure" | "function") && !self.word(n + 1).is_empty();
        if inner {
            vars.push(Var { name: self.word(n + 1), token: n + 1, is: word.clone(), list: false, role: Role::Inner, value: None, scope: (0, 0) });
        }
        if inner && self.is(n + 2, "(") {
            let from = vars.len();
            let end = self.told(n + 3, to, Role::Param, vars) + 1;
            vars[from..].iter_mut().for_each(|var| var.role = Role::Local);
            return end;
        }
        let var = |token: usize, is: &str, value| Var { name: self.word(token), token, is: is.to_owned(), list: false, role: Role::Loop, value, scope: (0, 0) };
        if matches!(word.as_str(), "for" | "list") && n + 2 < to && !self.word(n + 1).is_empty() {
            if self.is(n + 2, ":=") {
                vars.push(var(n + 1, "integer", None));
                return n + 3;
            }
            if self.word(n + 2) == "in" {
                let numbers = self.is(n + 4, "..");
                let is = if numbers { "integer".to_owned() } else { one_of(&self.word(n + 3)) };
                vars.push(var(n + 1, &is, None));
                return n + 3;
            }
        }
        // `half := gold div 2;`
        if !word.is_empty() && self.is(n + 1, ":=") && n > 0 && self.begins(n) && word != "result" && !known {
            vars.push(var(n, "", Some(n + 2)));
        }
        n + 1
    }

    /// Does a statement begin with this word?
    pub fn begins(&self, n: usize) -> bool {
        n == 0 || self.is(n - 1, ";") || self.is(n - 1, ":") || matches!(self.word(n - 1).as_str(), "begin" | "do" | "then" | "else" | "repeat")
    }

    fn points(&self, from: usize, to: usize, vars: &mut Vec<Var>) {
        // in a `case` it is one of the numbers
        let mut open: Vec<bool> = Vec::new();
        for n in from..to {
            match self.word(n).as_str() {
                "begin" => open.push(false),
                "case" => open.push(true),
                "end" => drop(open.pop()),
                "" => {}
                word if self.is(n + 1, ":") && self.begins(n) && open.last() == Some(&false) => {
                    vars.push(Var { name: word.to_owned(), token: n, is: String::new(), list: false, role: Role::Point, value: None, scope: (0, 0) });
                }
                _ => {}
            }
        }
    }

    /// `a, b: Town; stock: array[1..5] of integer;`: the token behind the last one.
    fn told(&self, mut n: usize, to: usize, role: Role, vars: &mut Vec<Var>) -> usize {
        let mut waiting = Vec::new();
        while n < to && !self.is(n, ")") {
            let word = self.word(n);
            if word.is_empty() || matches!(word.as_str(), "begin" | "end" | "procedure" | "function") && role != Role::Param {
                // a `record` may have a `begin`
                if word == "begin" && role == Role::Field {
                    n += 1;
                    continue;
                }
                if !self.is(n, ";") && !self.is(n, ",") {
                    break;
                }
                n += 1;
                continue;
            }
            // `var gained: integer`
            n += usize::from(role == Role::Param && matches!(word.as_str(), "var" | "out" | "const") && !self.word(n + 1).is_empty());
            waiting.push(n);
            n += 1;
            if self.is(n, ",") {
                n += 1;
                continue;
            }
            let (mut is, mut list) = (String::new(), false);
            if self.is(n, ":") && n < to {
                n += 1;
                if self.word(n) == "array" {
                    list = true;
                    while n < to && self.word(n) != "of" && !self.is(n, ";") {
                        n += 1;
                    }
                    n += usize::from(self.word(n) == "of");
                }
                is = self.word(n);
                n += usize::from(!is.is_empty());
            } else if role != Role::Param {
                waiting.clear();
                break;
            }
            for token in waiting.drain(..) {
                vars.push(Var { name: self.word(token), token, is: is.clone(), list, role, value: None, scope: (0, 0) });
            }
            // `:= 10`
            let mut depth = 0;
            while n < to && !(depth == 0 && (self.is(n, ";") || self.is(n, ",") || self.is(n, ")"))) && self.word(n) != "begin" {
                depth += i32::from(self.is(n, "(") || self.is(n, "[")) - i32::from(self.is(n, ")") || self.is(n, "]"));
                n += 1;
            }
            if role != Role::Param && !self.is(n, ";") {
                break;
            }
            n += usize::from(self.is(n, ";") || self.is(n, ","));
        }
        // a name with nothing behind it is one all the same
        vars.extend(waiting.into_iter().filter(|_| role == Role::Param).map(|token| Var { name: self.word(token), token, is: String::new(), list: false, role, value: None, scope: (0, 0) }));
        n
    }

    /// The path a name is the end of, from its first word: `place.keeper` before `.name`. `None` for what is no path.
    pub fn path(tokens: &[Token], text: &str, mut end: usize) -> Option<Vec<Part>> {
        let mut out = Vec::new();
        loop {
            let (mut called, mut listed) = (false, false);
            loop {
                let token = tokens.get(end.checked_sub(1)?)?;
                let said = &text[token.start..token.end];
                if token.kind == Kind::Sign && matches!(said, ")" | "]") {
                    (called, listed) = (called || said == ")", listed || said == "]");
                    let mut depth = 0;
                    loop {
                        end = end.checked_sub(1)?;
                        let token = tokens[end];
                        match &text[token.start..token.end] {
                            _ if token.kind != Kind::Sign => {}
                            ")" | "]" => depth += 1,
                            "(" | "[" => depth -= 1,
                            _ => {}
                        }
                        if depth == 0 {
                            break;
                        }
                    }
                    continue;
                }
                if token.kind != Kind::Word {
                    return None;
                }
                break;
            }
            let token = tokens[end - 1];
            let said = &text[token.start..token.end];
            out.push(Part { name: snake(said), big: said.starts_with(|c: char| c.is_uppercase()), called, listed });
            let dot = end >= 2 && tokens[end - 2].kind == Kind::Sign && &text[tokens[end - 2].start..tokens[end - 2].end] == ".";
            if !dot {
                out.reverse();
                return Some(out);
            }
            end -= 2;
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Part {
    pub name: String,
    pub big: bool,
    pub called: bool,
    pub listed: bool,
}

/// What one of `towns` is.
pub(super) fn one_of(many: &str) -> String {
    match many {
        "ladies" => "lady".to_owned(),
        "parties" => "party".to_owned(),
        "factions" | "kingdoms" | "towns" | "castles" | "villages" | "centers" | "troops" | "lords" | "kings" | "companions" | "agents" | "items" | "quests" | "scenes" | "players" => many[..many.len() - 1].to_owned(),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_half_written_file_still_says_what_it_holds() {
        let code = Code::read("record Town;\n  tax, old: integer;\n  stock: array[1..5] of Item;\nend;\n\nvar\n  goal: Town := Praven;\n\n// Pays.\nprocedure Pay(who: Troop; much: integer);\nvar\n  half: integer;\nbegin\n  for place in towns do\n    rest := 5;\n  who.\n\nfunction Rank(who: Troop): text;\nbegin\nend;\n");
        let kinds: Vec<&str> = code.items.iter().map(|item| item.kind.as_str()).collect();
        assert_eq!(kinds, ["record", "var", "procedure", "function"]);
        let vars = |n: usize| code.items[n].vars.iter().map(|var| format!("{}:{}", var.name, var.is)).collect::<Vec<_>>();
        assert_eq!(vars(0), ["tax:integer", "old:integer", "stock:item"]);
        assert_eq!(vars(1), ["goal:town"]);
        assert_eq!(vars(2), ["who:troop", "much:integer", "half:integer", "place:town", "rest:"]);
        assert_eq!(code.items[3].answer.as_deref(), Some("text"));
    }

    #[test]
    fn a_path_goes_back_over_calls_and_lists() {
        let text = "a := PriceOf(Praven, (1)).stock[2].";
        let tokens = tokens(text, 0, 0);
        let path = Code::path(&tokens, text, tokens.len() - 1).unwrap();
        assert_eq!(path.iter().map(|part| (part.name.as_str(), part.called, part.listed)).collect::<Vec<_>>(), [("price_of", true, false), ("stock", false, true)]);
    }
}
