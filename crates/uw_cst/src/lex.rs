//! Full-coverage lexer for UW core v0.
//!
//! Unlike `uw_core::lex`, this lexer owns every byte of the input: spaces, BOM, `\r`, comments and
//! line breaks become `WHITESPACE`, `COMMENT` and `NEWLINE` tokens, and malformed literals become
//! error tokens instead of disappearing. Concatenating the token texts yields the source byte for
//! byte. The token rules (numbers, `150%`, `15 per second`, `6 hours`, `x#2`, `#3FA34D`, strings
//! with `{expr}`, unknown characters) follow the current core lexer.

use std::ops::Range;

use crate::syntax_kind::SyntaxKind;

/// One token of the full token stream. `start..end` are byte offsets into the source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FullToken {
    pub kind: SyntaxKind,
    pub start: usize,
    pub end: usize,
    /// 1-based line the token starts on.
    pub line: u32,
}

impl FullToken {
    pub fn text<'a>(&self, src: &'a str) -> &'a str {
        &src[self.start..self.end]
    }

    pub fn range(&self) -> Range<usize> {
        self.start..self.end
    }
}

/// A lexer or parser diagnostic. Offsets are byte offsets into the source; `line` is 1-based.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub message: String,
    pub start: usize,
    pub end: usize,
    pub line: u32,
}

impl Diagnostic {
    pub fn range(&self) -> Range<usize> {
        self.start..self.end
    }
}

/// Result of lexing a whole source text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lexed {
    /// Every token in source order, ending with the zero-width `EOF` token.
    pub tokens: Vec<FullToken>,
    /// Lexer errors and warnings in source order.
    pub diagnostics: Vec<Diagnostic>,
}

impl Lexed {
    /// True when there is at least one lexer error (warnings are not tracked separately here).
    pub fn has_errors(&self) -> bool {
        !self.diagnostics.is_empty()
    }
}

/// Lexes `src` into a full-coverage token stream.
pub fn lex_full(src: &str) -> Lexed {
    let mut lx = Lexer { src, pos: 0, line: 1, tokens: Vec::new(), diagnostics: Vec::new() };
    lx.run();
    Lexed { tokens: lx.tokens, diagnostics: lx.diagnostics }
}

/// Views `lex_full` output through the core lexer's filter: trivia (whitespace, comments, BOM) is
/// dropped, while error tokens are represented by their diagnostics. The returned tokens include
/// semantic tokens (including `NEWLINE`) and the final `EOF`.
///
/// This mirror exists so the pilot can state the "single lexer, two views" contract without
/// touching `uw_core::lex`; the core lexer itself stays the compiler's active lexer in this slice.
pub fn semantic_tokens(src: &str) -> (Vec<FullToken>, Vec<Diagnostic>) {
    let lexed = lex_full(src);
    let tokens: Vec<FullToken> = lexed
        .tokens
        .iter()
        .filter(|t| {
            !matches!(
                t.kind,
                SyntaxKind::WHITESPACE
                    | SyntaxKind::COMMENT
                    | SyntaxKind::ERROR_CHAR
                    | SyntaxKind::BAD_STRING
                    | SyntaxKind::BAD_COLOR
                    | SyntaxKind::DOLLAR
            )
        })
        .cloned()
        .collect();
    let mut diagnostics = lexed.diagnostics;
    // A `$` is a token in the full view; the core lexer reports it as an unknown character.
    for t in &lexed.tokens {
        if t.kind == SyntaxKind::DOLLAR {
            diagnostics.push(Diagnostic {
                message: "unknown character '$'".to_string(),
                start: t.start,
                end: t.end,
                line: t.line,
            });
        }
    }
    diagnostics.sort_by_key(|d| (d.start, d.line));
    (tokens, diagnostics)
}

fn is_ident_start(c: char) -> bool {
    c.is_alphabetic() || c == '_'
}

fn is_ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn is_space(c: char) -> bool {
    c == ' ' || c == '\t' || c == '\r'
}

struct Lexer<'a> {
    src: &'a str,
    pos: usize,
    line: u32,
    tokens: Vec<FullToken>,
    diagnostics: Vec<Diagnostic>,
}

impl<'a> Lexer<'a> {
    fn run(&mut self) {
        while let Some(c) = self.peek() {
            let start = self.pos;
            let line = self.line;
            if c == '/' && self.rest().starts_with("//") {
                while self.peek().is_some_and(|c| c != '\n') {
                    self.bump_char();
                }
                self.push(SyntaxKind::COMMENT, start, line);
            } else if c == '\n' {
                self.bump_char();
                self.push(SyntaxKind::NEWLINE, start, line);
            } else if is_space(c) || c == '\u{feff}' {
                while self.peek().is_some_and(|c| is_space(c) || c == '\u{feff}') {
                    self.bump_char();
                }
                self.push(SyntaxKind::WHITESPACE, start, line);
            } else if let Some(kind) = self.punct(c) {
                self.push(kind, start, line);
            } else if c.is_ascii_digit() {
                self.number();
            } else if is_ident_start(c) {
                self.take_word();
                self.push(SyntaxKind::WORD, start, line);
            } else if c == '#' {
                self.color();
            } else if c == '"' {
                self.string();
            } else if c == '$' {
                // Kept as its own token so the `$name` escape hatch can test adjacency; the
                // trivia-free core view turns it into the familiar unknown-character error.
                self.bump_char();
                self.push(SyntaxKind::DOLLAR, start, line);
            } else {
                self.bump_char();
                self.diagnostics.push(Diagnostic {
                    message: format!("unknown character '{c}'"),
                    start,
                    end: self.pos,
                    line,
                });
                self.push(SyntaxKind::ERROR_CHAR, start, line);
            }
        }
        let (pos, line) = (self.pos, self.line);
        self.tokens.push(FullToken { kind: SyntaxKind::EOF, start: pos, end: pos, line });
    }

    fn peek(&self) -> Option<char> {
        if self.pos >= self.src.len() {
            return None;
        }
        self.src[self.pos..].chars().next()
    }

    fn rest(&self) -> &'a str {
        &self.src[self.pos.min(self.src.len())..]
    }

    fn bump_char(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += c.len_utf8();
        if c == '\n' {
            self.line += 1;
        }
        Some(c)
    }

    fn push(&mut self, kind: SyntaxKind, start: usize, line: u32) {
        self.tokens.push(FullToken { kind, start, end: self.pos, line });
    }

    fn diag(&mut self, line: u32, start: usize, end: usize, message: String) {
        self.diagnostics.push(Diagnostic { message, start, end, line });
    }

    fn punct(&mut self, c: char) -> Option<SyntaxKind> {
        use SyntaxKind as K;
        let rest = self.rest();
        let (kind, len) = match c {
            '{' => (K::L_BRACE, 1),
            '}' => (K::R_BRACE, 1),
            '(' => (K::L_PAREN, 1),
            ')' => (K::R_PAREN, 1),
            ',' => (K::COMMA, 1),
            ':' => (K::COLON, 1),
            '[' => (K::L_BRACKET, 1),
            ']' => (K::R_BRACKET, 1),
            '.' if rest.starts_with("..") => (K::DOTDOT, 2),
            '.' => (K::DOT, 1),
            '=' if rest.starts_with("==") => (K::EQEQ, 2),
            '=' => (K::EQ, 1),
            '!' if rest.starts_with("!=") => (K::NEQ, 2),
            '<' if rest.starts_with("<<") => (K::SHL, 2),
            '<' if rest.starts_with("<=") => (K::LE, 2),
            '<' => (K::LT, 1),
            '>' if rest.starts_with(">>") => (K::SHR, 2),
            '>' if rest.starts_with(">=") => (K::GE, 2),
            '>' => (K::GT, 1),
            '+' if rest.starts_with("+=") => (K::PLUS_EQ, 2),
            '+' => (K::PLUS, 1),
            '-' if rest.starts_with("-=") => (K::MINUS_EQ, 2),
            '-' => (K::MINUS, 1),
            '*' if rest.starts_with("*=") => (K::STAR_EQ, 2),
            '*' => (K::STAR, 1),
            '/' if rest.starts_with("/=") => (K::SLASH_EQ, 2),
            '/' => (K::SLASH, 1),
            '%' if rest.starts_with("%=") => (K::PERCENT_EQ, 2),
            '%' => (K::REM, 1),
            '&' => (K::AMP, 1),
            '^' => (K::CARET, 1),
            '|' => (K::PIPE, 1),
            _ => return None,
        };
        for _ in 0..len {
            self.bump_char();
        }
        Some(kind)
    }

    fn take_word(&mut self) {
        while self.peek().is_some_and(is_ident) {
            self.bump_char();
        }
        // `name#2`: duplicate kit entries keep the hash and digits as one word when adjacent.
        if let Some(after_hash) = self.rest().strip_prefix('#') {
            let digits = after_hash.bytes().take_while(|b| b.is_ascii_digit()).count();
            let next = after_hash[digits..].chars().next();
            if digits > 0 && !next.is_some_and(is_ident) {
                self.bump_char();
                for _ in 0..digits {
                    self.bump_char();
                }
            }
        }
    }

    fn skip_space(&mut self) {
        while self.peek().is_some_and(is_space) {
            self.bump_char();
        }
    }

    fn word_ahead(&self) -> Option<String> {
        let word: String = self.rest().chars().take_while(|c| is_ident(*c)).collect();
        (!word.is_empty()).then_some(word)
    }

    fn word_here(&self, word: &str) -> bool {
        let rest = self.rest();
        rest.starts_with(word) && !rest[word.len()..].chars().next().is_some_and(is_ident)
    }

    fn percent_suffix_here(&self) -> bool {
        let Some(after) = self.rest().strip_prefix('%') else { return false };
        if after.starts_with('=') {
            return false;
        }
        let after = after.trim_start_matches(is_space);
        let word: String = after.chars().take_while(|c| is_ident(*c)).collect();
        if ["and", "or", "max", "where", "in", "as", "else", "otherwise", "for", "when"].contains(&word.as_str()) {
            return true;
        }
        !after.chars().next().is_some_and(|c| c.is_ascii_alphanumeric() || c == '_' || c == '(' || c == '"')
    }

    fn is_time_unit(word: &str) -> bool {
        matches!(
            word.strip_suffix('s').unwrap_or(word),
            "second" | "minute" | "hour" | "day" | "week"
        )
    }

    fn number(&mut self) {
        let start = self.pos;
        let line = self.line;
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.bump_char();
        }
        // `0..100`: a `.` is a decimal point only when a digit follows it.
        if self.rest().starts_with('.') && self.rest()[1..].chars().next().is_some_and(|c| c.is_ascii_digit()) {
            self.bump_char();
            while self.peek().is_some_and(|c| c.is_ascii_digit()) {
                self.bump_char();
            }
        }
        let number_end = self.pos;
        // `150%` is a percent only with `%` touching the digits and no value after it.
        if self.percent_suffix_here() {
            self.bump_char();
            self.push(SyntaxKind::PERCENT, start, line);
            return;
        }
        self.skip_space();
        if self.word_here("per") {
            self.take_word();
            self.skip_space();
            let unit_start = self.pos;
            let unit_line = self.line;
            self.take_word();
            let unit_text = &self.src[unit_start..self.pos];
            if matches!(unit_text, "second" | "minute" | "hour") {
                self.push(SyntaxKind::RATE, start, line);
                return;
            }
            let found = if self.pos == unit_start { "nothing".to_string() } else { format!("'{unit_text}'") };
            self.diag(
                unit_line,
                start,
                self.pos,
                format!("expected a rate unit after 'per' (second, minute, hour), found {found}"),
            );
            // Fall through like the core lexer: a time unit after the failed rate word can still
            // form a duration, otherwise the number alone is the token.
        }
        if let Some(unit) = self.word_ahead().as_deref().filter(|w| Self::is_time_unit(w)) {
            let _ = unit;
            self.take_word();
            self.push(SyntaxKind::DURATION, start, line);
            return;
        }
        self.pos = number_end;
        self.push(SyntaxKind::NUMBER, start, line);
    }

    fn color(&mut self) {
        let start = self.pos;
        let line = self.line;
        self.bump_char(); // '#'
        let digits_start = self.pos;
        while self.peek().is_some_and(|c| c.is_ascii_hexdigit()) {
            self.bump_char();
        }
        let digits = &self.src[digits_start..self.pos];
        let valid = digits.len() == 6 && u32::from_str_radix(digits, 16).is_ok();
        if valid {
            self.push(SyntaxKind::COLOR, start, line);
        } else {
            self.diag(
                line,
                start,
                self.pos,
                format!("expected a color as '#' and six hex digits (e.g. #3FA34D), found '#{digits}'"),
            );
            self.push(SyntaxKind::BAD_COLOR, start, line);
        }
    }

    fn string(&mut self) {
        let start = self.pos;
        let line = self.line;
        self.bump_char(); // opening quote
        let mut depth = 0usize;
        loop {
            let Some(c) = self.peek() else {
                self.diag(line, start, self.pos, "this text is never closed".to_string());
                self.push(SyntaxKind::BAD_STRING, start, line);
                return;
            };
            match c {
                '\\' => {
                    self.bump_char();
                    self.bump_char();
                }
                '"' if depth == 0 => {
                    self.bump_char();
                    self.push(SyntaxKind::STRING, start, line);
                    return;
                }
                '"' => self.skip_inner_string(),
                '{' => {
                    depth += 1;
                    self.bump_char();
                }
                '}' if depth > 0 => {
                    depth -= 1;
                    self.bump_char();
                }
                '\n' if depth == 0 => {
                    self.diag(line, start, self.pos, "this text is never closed".to_string());
                    self.push(SyntaxKind::BAD_STRING, start, line);
                    return;
                }
                _ => {
                    self.bump_char();
                }
            }
        }
    }

    fn skip_inner_string(&mut self) {
        self.bump_char();
        while let Some(c) = self.peek() {
            match c {
                '\\' => {
                    self.bump_char();
                    self.bump_char();
                }
                '"' => {
                    self.bump_char();
                    return;
                }
                _ => {
                    self.bump_char();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use SyntaxKind as K;

    fn kinds(src: &str) -> Vec<(K, &str)> {
        lex_full(src).tokens.iter().map(|t| (t.kind, t.text(src))).collect()
    }

    #[test]
    fn covers_every_byte() {
        let src = "\u{feff}  // yorum\r\nconst X = 150% // t\nvar y = 6 hours\r\n";
        let lexed = lex_full(src);
        let mut at = 0;
        for t in &lexed.tokens {
            assert_eq!(t.start, at, "tokens must be contiguous");
            at = t.end;
        }
        assert_eq!(at, src.len());
        assert_eq!(lexed.tokens.last().unwrap().kind, K::EOF);
        assert_eq!(lexed.tokens.last().unwrap().start, src.len());
    }

    #[test]
    fn whitespace_comments_and_newlines_are_tokens() {
        let ks = kinds("  // a\nx\r\n");
        assert_eq!(
            ks,
            vec![
                (K::WHITESPACE, "  "),
                (K::COMMENT, "// a"),
                (K::NEWLINE, "\n"),
                (K::WORD, "x"),
                (K::WHITESPACE, "\r"),
                (K::NEWLINE, "\n"),
                (K::EOF, ""),
            ]
        );
    }

    #[test]
    fn number_suffixes_follow_core_rules() {
        assert_eq!(kinds("150%")[0], (K::PERCENT, "150%"));
        assert_eq!(kinds("15 per second")[0], (K::RATE, "15 per second"));
        assert_eq!(kinds("6 hours")[0], (K::DURATION, "6 hours"));
        assert_eq!(kinds("0.1239")[0], (K::NUMBER, "0.1239"));
        assert_eq!(kinds("0..100")[0], (K::NUMBER, "0"));
        assert_eq!(kinds("0..100")[1], (K::DOTDOT, ".."));
        assert_eq!(kinds("10 % 3")[0], (K::NUMBER, "10"));
        assert_eq!(kinds("10%3")[0], (K::NUMBER, "10"));
        assert_eq!(kinds("10%3")[1], (K::REM, "%"));
        assert_eq!(kinds("140% // yorum")[0], (K::PERCENT, "140%"));
    }

    #[test]
    fn words_colors_and_dollar() {
        assert_eq!(kinds("ad#2")[0], (K::WORD, "ad#2"));
        assert_eq!(kinds("#3FA34D")[0], (K::COLOR, "#3FA34D"));
        let bad = lex_full("#xyz");
        assert_eq!(bad.tokens[0].kind, K::BAD_COLOR);
        assert_eq!(bad.tokens[0].text("#xyz"), "#");
        assert_eq!(bad.tokens[1], FullToken { kind: K::WORD, start: 1, end: 4, line: 1 });
        assert_eq!(bad.diagnostics.len(), 1);
        let dollar = lex_full("$ad");
        assert_eq!(dollar.tokens[0].kind, K::DOLLAR);
        assert!(dollar.diagnostics.is_empty());
        let (toks, diags) = semantic_tokens("$ad");
        assert_eq!(toks[0].kind, K::WORD);
        assert_eq!(diags[0].message, "unknown character '$'");
    }

    #[test]
    fn strings_keep_interpolation_atomic() {
        let src = "\"Merhaba {ad} \\\"x\\\"\"";
        assert_eq!(kinds(src), vec![(K::STRING, src), (K::EOF, "")]);
        let bad = lex_full("\"acik\nx");
        assert_eq!(bad.tokens[0].kind, K::BAD_STRING);
        assert_eq!(bad.tokens[0].text("\"acik\nx"), "\"acik");
        assert_eq!(bad.diagnostics[0].message, "this text is never closed");
        assert_eq!(bad.tokens[1].kind, K::NEWLINE);
    }

    #[test]
    fn unknown_characters_are_error_tokens() {
        let lexed = lex_full("a ! b");
        let ks: Vec<_> = lexed.tokens.iter().map(|t| t.kind).collect();
        assert!(ks.contains(&K::ERROR_CHAR));
        assert_eq!(lexed.diagnostics.len(), 1);
        assert_eq!(lexed.diagnostics[0].message, "unknown character '!'");
    }
}
