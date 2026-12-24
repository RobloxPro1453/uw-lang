//! Words, numbers, texts and signs, which the plain text and Pascal share.

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Token {
    Word(String),
    Number(String),
    /// A text as the plain form holds it between its quotes, escapes and all
    Text(String),
    Sign(&'static str),
}

/// What is wrong, and on which line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    pub line: usize,
    pub message: String,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

/// Words Pascal needs for itself; a name that is one is written `&end`.
pub const RESERVED: &[&str] = &["begin", "end", "then", "do", "mod", "div", "procedure", "function", "var"];

/// `king_harlaus` as `KingHarlaus` (`kingHarlaus` when not `big`); as it is when that could not be read back.
pub fn camel(name: &str, big: bool) -> String {
    if let Some(own) = name.strip_suffix(super::names::OWN) {
        return camel(own, big) + super::names::OWN;
    }
    let mut out = String::new();
    let mut up = big;
    let mut chars = name.chars().peekable();
    while let Some(c) = chars.next() {
        // a number keeps its `_`: `team_1`
        if c == '_' && chars.peek().is_some_and(char::is_ascii_lowercase) {
            up = true;
        } else {
            out.push(if up { c.to_ascii_uppercase() } else { c });
            up = false;
        }
    }
    if RESERVED.contains(&name) || name.contains(|c: char| c.is_ascii_uppercase()) {
        return format!("&{name}");
    }
    if snake(&out) == name { out } else { name.to_owned() }
}

/// `KingHarlaus`, `kingHarlaus` and `king_harlaus` are one name; `&x` is `x` to the letter.
pub fn snake(name: &str) -> String {
    if let Some(exact) = name.strip_prefix('&') {
        return exact.to_owned();
    }
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_uppercase() && !out.is_empty() && !out.ends_with('_') {
            out.push('_');
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}

/// The text without what an editor on Windows puts into it: the mark in front of a file and the `\r` of each line.
pub(super) fn as_typed(text: &str) -> String {
    text.trim_start_matches('\u{feff}').replace("\r\n", "\n")
}

const SIGNS: &[&str] = &[
    ":=", "..", "==", "!=", "<>", "<=", ">=", "+=", "-=", "*=", "/=", "%=", "<<", ">>", "(", ")", "{", "}", "[", "]", ",", ".", ";", ":", "=",
    "<", ">", "+", "-", "*", "/", "%", "|", "&", "!", "@", "$", "^", "?", "#", "~",
];

/// One token at the start of `rest`, and its length. `before`: the character in front of it.
/// A `-` right at a number is its sign when nothing it could be taken from stands before it.
pub(super) fn next(rest: &str, before: Option<char>) -> Option<(Token, usize)> {
    let c = rest.chars().next()?;
    let digits = |text: &str| text.starts_with(|c: char| c.is_ascii_digit());
    let signed = c == '-' && digits(&rest[1..]) && before.is_none_or(|c| c.is_whitespace() || "([{,=:".contains(c));
    if c.is_ascii_digit() || signed {
        let from = usize::from(signed);
        let mut len = from;
        let bytes = rest.as_bytes();
        while let Some(b) = bytes.get(len) {
            let point = *b == b'.' && bytes.get(len + 1).is_some_and(u8::is_ascii_digit);
            let power = (*b == b'-' || *b == b'+') && bytes[len - 1] == b'e' && !rest[from..].starts_with("0x") && rest[from..len].contains('.');
            if !(b.is_ascii_alphanumeric() || *b == b'_' || point || power) {
                break;
            }
            len += 1;
        }
        return Some((Token::Number(rest[..len].to_owned()), len));
    }
    // `$FF6666`, as Pascal writes such a number
    let hex = if c == '$' { rest[1..].find(|c: char| !c.is_ascii_alphanumeric()).unwrap_or(rest.len() - 1) } else { 0 };
    if (1..=8).contains(&hex) && rest[1..=hex].bytes().all(|b| b.is_ascii_hexdigit()) {
        return Some((Token::Number(format!("0x{}", &rest[1..=hex])), hex + 1));
    }
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let exact = c == '&' && rest[1..].starts_with(|c: char| c.is_ascii_alphabetic() || c == '_');
    if c.is_alphabetic() || c == '_' || exact {
        let from = usize::from(exact);
        let len = from + rest[from..].find(|c| !word(c)).unwrap_or(rest.len() - from);
        return Some((Token::Word(rest[..len].to_owned()), len));
    }
    SIGNS.iter().find(|sign| rest.starts_with(**sign)).map(|sign| (Token::Sign(sign), sign.len()))
}

/// The end of the text that starts with `quote` at the start of `rest`: how many bytes it takes, its quotes included.
/// `doubled`: a quote inside is written twice (Pascal), not behind a `\`.
pub(super) fn text_end(rest: &str, doubled: bool) -> Option<usize> {
    let quote = rest.chars().next()?;
    let mut chars = rest.char_indices().skip(1).peekable();
    while let Some((at, c)) = chars.next() {
        match c {
            '\n' => return None,
            '\\' => drop(chars.next()),
            c if c == quote => {
                if doubled && chars.peek().is_some_and(|(_, c)| *c == quote) {
                    chars.next();
                } else {
                    return Some(at + quote.len_utf8());
                }
            }
            _ => {}
        }
    }
    None
}
