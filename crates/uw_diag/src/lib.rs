//! Diagnostics: the ONE error-code catalog (messages in English), `Span`, line/column rendering, did-you-mean suggestions, `.uwmap` types.
//!
//! Catalog unification: every code has a stable *meaning* and two spellings. The short
//! spelling (`E1`…`E8`, `W1`…`W3`, the M4 §3 codes) never changes meaning; the long
//! four-digit spelling is the canonical rendered token (`error[E0302]: …`). Rendering
//! always prints the long form ([`canonical_code`]): a short code passed in renders long,
//! a legacy long code (`E0001`, `E0100`…, `E0201`…) renders as itself, and an unknown
//! code renders unchanged — so every pre-unification rendered string is byte-identical
//! except where a short code's token becomes its long form. Long ranges: `E0001` name
//! resolution, `E01xx` syntax, `E02xx` the legacy `uw_check` front end, `E03xx`/`W03xx`
//! the `uw_core` checker family (suffix = the short number, so no meaning is renumbered).
//! [`Severity`] is carried by the catalog entry ([`severity_of`]), not guessed per site.
//!
//! Everything here is pure: no I/O, no dependencies. A diagnostic points into a `SourceFile`
//! with byte offsets and `render` turns it into the compiler's error text:
//!
//! ```text
//! error[E0001]: unknown name 'pravn'
//!  --> start.uw:3:22
//!   |
//! 3 |   dialogue:  praven, pravn
//!   |                      ^^^^^
//!   |
//!   = help: did you mean 'praven'?
//! ```

/// A byte range in a source file, `start` inclusive, `end` exclusive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

/// A named source file; offsets in a `Diagnostic` are byte offsets into `text`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceFile {
    pub name: String,
    pub text: String,
}

impl SourceFile {
    pub fn new(name: impl Into<String>, text: impl Into<String>) -> Self {
        SourceFile {
            name: name.into(),
            text: text.into(),
        }
    }

    /// 1-based `(line, column)` of a byte offset. The column counts chars, so UTF-8 text
    /// has one column per visible character. Offsets past the end map to the end position.
    /// A `\r` that is part of a CRLF terminator is not a column (the rendered line
    /// text trims it too): in `"ab\r\ncd"` the `c` is line 2, column 1, and the
    /// position at the `\r` itself is still column 3 of line 1.
    pub fn line_col(&self, offset: usize) -> (usize, usize) {
        let offset = offset.min(self.text.len());
        let mut line = 1;
        let mut col = 1;
        let mut chars = self.text.char_indices().peekable();
        while let Some((index, ch)) = chars.next() {
            if index >= offset {
                break;
            }
            if ch == '\n' {
                line += 1;
                col = 1;
            } else if ch == '\r' && chars.peek().is_some_and(|&(_, next)| next == '\n') {
                // CRLF terminator half: not a column.
            } else {
                col += 1;
            }
        }
        (line, col)
    }

    /// `(start (line, col), end (line, col), start-line text)` for a span, in ONE pass
    /// over the text (the render used to scan the file three times: two `line_col`
    /// calls plus `line_text`). Positions follow [`SourceFile::line_col`]'s rules
    /// (chars count, CRLF `\r` does not) and the line text is the start line without
    /// its terminator.
    fn span_view(&self, span_start: usize, span_end: usize) -> ((usize, usize), (usize, usize), &str) {
        let text = &self.text;
        let start = span_start.min(text.len());
        let end = span_end.min(text.len());
        let mut line = 1usize;
        let mut col = 1usize;
        let mut line_start = 0usize;
        let mut start_pos: Option<(usize, usize, usize)> = None; // (line, col, line_start byte)
        let mut end_pos: Option<(usize, usize)> = None;
        let mut line_end: Option<usize> = None;
        let mut chars = text.char_indices().peekable();
        while let Some((index, ch)) = chars.next() {
            if start_pos.is_none() && index >= start {
                start_pos = Some((line, col, line_start));
            }
            if end_pos.is_none() && index >= end {
                end_pos = Some((line, col));
            }
            if start_pos.is_some() && line_end.is_none() && ch == '\n' && index >= start {
                line_end = Some(index);
            }
            if ch == '\n' {
                line += 1;
                col = 1;
                line_start = index + 1;
            } else if ch == '\r' && chars.peek().is_some_and(|&(_, next)| next == '\n') {
                // CRLF terminator half: not a column, same rule as `line_col`.
            } else {
                col += 1;
            }
            if start_pos.is_some() && end_pos.is_some() && line_end.is_some() {
                break;
            }
        }
        // An offset at/past the last char index was never crossed inside the loop;
        // its position is the running one after the final char (as `line_col` gives).
        let (start_line, start_col, start_line_start) = start_pos.unwrap_or((line, col, line_start));
        let (end_line, end_col) = end_pos.unwrap_or((line, col));
        let raw = &text[start_line_start..line_end.unwrap_or(text.len())];
        ((start_line, start_col), (end_line, end_col), raw.trim_end_matches('\r'))
    }

}

/// How bad a diagnostic is. Carried by the catalog entry for its code
/// ([`severity_of`]); diagnostics store only the code, so the severity is derived
/// from the catalog at render time — a struct-literal `Diagnostic` needs no new field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Severity {
    #[default]
    Error,
    Warning,
}

impl Severity {
    /// The word printed before the code: `error` or `warning`.
    pub fn word(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
        }
    }

    pub fn is_error(self) -> bool {
        matches!(self, Severity::Error)
    }

    pub fn is_warning(self) -> bool {
        matches!(self, Severity::Warning)
    }
}

/// One compiler error: code (empty for an uncatalogued error, printed as plain `error:`), English message, the span it points at, extra notes and help.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub code: &'static str,
    pub message: String,
    pub span: Span,
    pub notes: Vec<String>,
    pub help: Option<String>,
}

impl Diagnostic {
    /// Severity carried by this diagnostic's code in the catalog ([`severity_of`]);
    /// an empty or unknown code is an error, as before unification.
    pub fn severity(&self) -> Severity {
        severity_of(self.code)
    }

    /// Renders the error as the compiler prints it (no trailing newline). The code
    /// token is the canonical long form ([`canonical_code`]) and the leading word is
    /// this diagnostic's [`Severity`](Diagnostic::severity).
    pub fn render(&self, file: &SourceFile) -> String {
        // One pass for both span ends and the line text (see `SourceFile::span_view`).
        let ((line, col), (end_line, end_col), text) = file.span_view(self.span.start, self.span.end);
        let gutter = line.to_string().len();

        let mut out = Vec::new();
        if self.code.is_empty() {
            out.push(format!("{}: {}", self.severity().word(), self.message));
        } else {
            out.push(format!(
                "{}[{}]: {}",
                self.severity().word(),
                canonical_code(self.code),
                self.message
            ));
        }
        out.push(format!(
            "{:w$}--> {}:{}:{}",
            "",
            file.name,
            line,
            col,
            w = gutter
        ));
        out.push(format!("{:w$} |", "", w = gutter));
        out.push(format!("{:>w$} | {}", line, text, w = gutter));

        let chars_in_line = text.chars().count();
        let mut carets = if end_line == line {
            end_col.saturating_sub(col)
        } else {
            chars_in_line.saturating_sub(col - 1)
        };
        if carets == 0 {
            carets = 1;
        }
        out.push(format!(
            "{:w$} | {}{}",
            "",
            " ".repeat(col - 1),
            "^".repeat(carets),
            w = gutter
        ));

        if self.help.is_some() || !self.notes.is_empty() {
            out.push(format!("{:w$} |", "", w = gutter));
        }
        // One `help:` line per line of help (several suggestions read as a list).
        for help in self.help.iter().flat_map(|h| h.lines()).map(str::trim).filter(|l| !l.is_empty()) {
            out.push(format!("{:w$} = help: {}", "", help, w = gutter));
        }
        for note in &self.notes {
            out.push(format!("{:w$} = note: {}", "", note, w = gutter));
        }

        out.join("\n")
    }
}

/// One catalog entry: a stable meaning under its short spelling (`None` for the
/// legacy long-only codes) and its canonical long four-digit spelling, with the
/// severity the code carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CodeInfo {
    pub short: Option<&'static str>,
    pub long: &'static str,
    /// Symbolic const-style name of the entry (e.g. `E2_TYPE_MISUSE`), for docs/tools.
    pub name: &'static str,
    pub severity: Severity,
}

/// `E0001`: a name that is not defined (long-only legacy code, no short alias).
pub const E0001_UNKNOWN_NAME: &str = "E0001";

/// E1 (M4 §3): a `class` without a size — `class 'Camp' needs a size: write 'class Camp max 16 { … }'`.
pub const E1_CLASS_NEEDS_SIZE: &str = "E1";
/// E2 (M4 §3): a value of the wrong kind used where another is required — the type-misuse code.
pub const E2_TYPE_MISUSE: &str = "E2";
/// E3 (M4 §3): `'int' is not a UW type; every number is 'number'`.
pub const E3_NOT_A_TYPE: &str = "E3";
/// E4 (M4 §3): an old-language word — `'group' is not a UW word; write …`.
pub const E4_OLD_WORD: &str = "E4";
/// E5 (M4 §3): text/position register lifetime (text used after a `wait`, register pool overflow).
pub const E5_REGISTER_LIFETIME: &str = "E5";
/// E6 (M4 §3): an ambiguous path — `player.gold` exists on two sides.
pub const E6_AMBIGUOUS_NAME: &str = "E6";
/// E7 (M4 §3): a saved field changed kind or scale — `(KAYIT KIRAR)`.
pub const E7_SAVE_BREAK: &str = "E7";
/// E8 (M4 §3): a `class` grew past its reserved columns.
pub const E8_CLASS_GREW: &str = "E8";
/// W1 (M4 §3): `'home' is a saved position: only rotation around z is kept`.
pub const W1_SAVED_POS: &str = "W1";
/// W2 (M4 §3): a fractional value goes where a whole number is taken and is truncated.
pub const W2_FRACTION_TO_WHOLE: &str = "W2";
/// The provisional "assumed number" report (U15), short spelling `W3`.
pub const W_ASSUMED_NUMBER: &str = "W3";
/// [`W_ASSUMED_NUMBER`] under its numbered name.
pub const W3_ASSUMED_NUMBER: &str = W_ASSUMED_NUMBER;

/// Long (canonical rendered) spellings of the short M4 codes: the `uw_core` checker
/// family `03`, suffix = the short number (`E2` → `E0302`, `W2` → `W0302`).
pub const E0301_CLASS_NEEDS_SIZE: &str = "E0301";
pub const E0302_TYPE_MISUSE: &str = "E0302";
pub const E0303_NOT_A_TYPE: &str = "E0303";
pub const E0304_OLD_WORD: &str = "E0304";
pub const E0305_REGISTER_LIFETIME: &str = "E0305";
pub const E0306_AMBIGUOUS_NAME: &str = "E0306";
pub const E0307_SAVE_BREAK: &str = "E0307";
pub const E0308_CLASS_GREW: &str = "E0308";
pub const W0301_SAVED_POS: &str = "W0301";
pub const W0302_FRACTION_TO_WHOLE: &str = "W0302";
pub const W0303_ASSUMED_NUMBER: &str = "W0303";

const fn core(short: &'static str, long: &'static str, name: &'static str, severity: Severity) -> CodeInfo {
    CodeInfo { short: Some(short), long, name, severity }
}

const fn legacy(long: &'static str, name: &'static str) -> CodeInfo {
    CodeInfo { short: None, long, name, severity: Severity::Error }
}

/// The unified code catalog: the M4 short/long pairs plus every legacy long code
/// already printed by `uw_syntax` (`E01xx`) and `uw_check` (`E02xx`), so lookups,
/// severity and canonical rendering cover the whole printed vocabulary.
pub static CATALOG: &[CodeInfo] = &[
    core(E1_CLASS_NEEDS_SIZE, E0301_CLASS_NEEDS_SIZE, "E1_CLASS_NEEDS_SIZE", Severity::Error),
    core(E2_TYPE_MISUSE, E0302_TYPE_MISUSE, "E2_TYPE_MISUSE", Severity::Error),
    core(E3_NOT_A_TYPE, E0303_NOT_A_TYPE, "E3_NOT_A_TYPE", Severity::Error),
    core(E4_OLD_WORD, E0304_OLD_WORD, "E4_OLD_WORD", Severity::Error),
    core(E5_REGISTER_LIFETIME, E0305_REGISTER_LIFETIME, "E5_REGISTER_LIFETIME", Severity::Error),
    core(E6_AMBIGUOUS_NAME, E0306_AMBIGUOUS_NAME, "E6_AMBIGUOUS_NAME", Severity::Error),
    core(E7_SAVE_BREAK, E0307_SAVE_BREAK, "E7_SAVE_BREAK", Severity::Error),
    core(E8_CLASS_GREW, E0308_CLASS_GREW, "E8_CLASS_GREW", Severity::Error),
    core(W1_SAVED_POS, W0301_SAVED_POS, "W1_SAVED_POS", Severity::Warning),
    core(W2_FRACTION_TO_WHOLE, W0302_FRACTION_TO_WHOLE, "W2_FRACTION_TO_WHOLE", Severity::Warning),
    core(W_ASSUMED_NUMBER, W0303_ASSUMED_NUMBER, "W_ASSUMED_NUMBER", Severity::Warning),
    legacy(E0001_UNKNOWN_NAME, "E0001_UNKNOWN_NAME"),
    legacy("E0100", "E0100_UNEXPECTED"),
    legacy("E0101", "E0101_UNCLOSED"),
    legacy("E0102", "E0102_STRAY_CLOSE"),
    legacy("E0103", "E0103_BAD_TOKEN"),
    legacy("E0104", "E0104_PYTHON_BLOCK"),
    legacy("E0201", "E0201_NOT_YET"),
    legacy("E0202", "E0202_DUPLICATE"),
    legacy("E0203", "E0203_TOO_FEW"),
    legacy("E0204", "E0204_TEXT"),
    legacy("E0205", "E0205_MOD_NAME"),
    legacy("E0206", "E0206_OPTION_EXISTS"),
    legacy("E0207", "E0207_OPTION_UNKNOWN"),
    legacy("E0208", "E0208_BAD_ID"),
    legacy("E0209", "E0209_NEW_EXISTS"),
    legacy("E0210", "E0210_LOCAL_TEMP"),
    legacy("E0211", "E0211_MEMBER_TWICE"),
    legacy("E0212", "E0212_ASSIGN_TARGET"),
    legacy("E0213", "E0213_FN_ARITY"),
    legacy("E0214", "E0214_FN_OP_NAME"),
    legacy("E0215", "E0215_FN_CYCLE"),
    legacy("E0216", "E0216_OBJECT_WORD"),
    legacy("E0217", "E0217_SAVE_NAME"),
    legacy("E0218", "E0218_TROOP_FIELD"),
    legacy("E0219", "E0219_AREA_UNKNOWN"),
    legacy("E0220", "E0220_AREA_POINTS"),
    legacy("E0221", "E0221_CONDITION_WORD"),
];

/// The canonical long spelling `CATALOG` carries for the symbolic `name`
/// (`"E0208_BAD_ID"` -> `"E0208"`), resolved at compile time so a crate that needs
/// the long constant owns no second copy of the string: the legacy ranges have no
/// named consts here, only catalog entries, so the entry is found by its symbolic
/// name and a missing entry is a compile error. The one shared home for the lookup
/// `uw_syntax`, `uw_record_patch` and `uw_check` all use.
pub const fn catalog_long(name: &str) -> &'static str {
    let mut i = 0;
    while i < CATALOG.len() {
        let entry = &CATALOG[i];
        let (a, b) = (entry.name.as_bytes(), name.as_bytes());
        if a.len() == b.len() {
            let mut j = 0;
            let mut same = true;
            while j < a.len() {
                if a[j] != b[j] {
                    same = false;
                    break;
                }
                j += 1;
            }
            if same {
                return entry.long;
            }
        }
        i += 1;
    }
    panic!("diagnostic code missing from uw_diag::CATALOG")
}

/// The catalog entry for a code in either spelling (short or long), if catalogued.
pub fn code_info(code: &str) -> Option<&'static CodeInfo> {
    CATALOG.iter().find(|info| info.long == code || info.short == Some(code))
}

/// The canonical long spelling of `code`: the catalog long form when catalogued,
/// otherwise `code` unchanged (unknown codes render exactly as they did before).
pub fn canonical_code(code: &str) -> &str {
    code_info(code).map_or(code, |info| info.long)
}

/// The short spelling of a catalogued code, if it has one (`E0302` → `Some("E2")`).
pub fn short_code(code: &str) -> Option<&'static str> {
    code_info(code).and_then(|info| info.short)
}

/// The severity a code carries: its catalog entry's severity, else by prefix
/// (`W…` warns, everything else — including the empty code — is an error).
pub fn severity_of(code: &str) -> Severity {
    if let Some(info) = code_info(code) {
        return info.severity;
    }
    if code.starts_with('W') { Severity::Warning } else { Severity::Error }
}

/// Closest candidate to `name` by Damerau-Levenshtein distance, if it is close enough
/// (`distance <= max(1, name.len() / 3)`). Ties keep the earlier candidate. Pure function.
pub fn suggest<'a>(name: &str, candidates: impl IntoIterator<Item = &'a str>) -> Option<String> {
    // Count characters, not bytes: edit distance is over chars (see `edit_distance`),
    // and a name like `çğüx` is 4 chars but 7 bytes.
    let name_chars: Vec<char> = name.chars().collect();
    let limit = std::cmp::max(1, name_chars.len() / 3);
    let mut best: Option<(usize, &'a str)> = None;
    for candidate in candidates {
        // The distance is at least the char-length difference, so a candidate whose
        // length differs by more than the limit can never qualify: skip its matrix.
        // (Callers may pass every atlas id; this keeps the common far candidates cheap.)
        let candidate_len = candidate.chars().count();
        if candidate_len.abs_diff(name_chars.len()) > limit {
            continue;
        }
        let distance = edit_distance(&name_chars, candidate);
        if distance > limit {
            continue;
        }
        match best {
            // Keep the earlier candidate on a tie.
            Some((best_distance, _)) if best_distance <= distance => {}
            _ => best = Some((distance, candidate)),
        }
    }
    best.map(|(_, candidate)| candidate.to_string())
}

/// Damerau-Levenshtein distance (optimal string alignment) over chars, in three
/// rolling rows — the transposition term needs the row two back (`d[i-2][j-2]`), so
/// three rows are kept, not the full matrix the old version allocated per candidate.
fn edit_distance(a: &[char], b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let (n, m) = (a.len(), b.len());
    if n == 0 {
        return m;
    }
    if m == 0 {
        return n;
    }
    // prev2 = row i-2, prev = row i-1, cur = row i being computed.
    let mut prev2 = vec![0usize; m + 1];
    let mut prev: Vec<usize> = (0..=m).collect();
    let mut cur = vec![0usize; m + 1];
    for i in 1..=n {
        cur[0] = i;
        for j in 1..=m {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut best = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                best = best.min(prev2[j - 2] + 1);
            }
            cur[j] = best;
        }
        std::mem::swap(&mut prev2, &mut prev);
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[m]
}

/// `E0001` for a name that is not defined; `help` comes from the closest candidate, if any.
pub fn unknown_name<'a>(
    name: &str,
    span: Span,
    candidates: impl IntoIterator<Item = &'a str>,
) -> Diagnostic {
    Diagnostic {
        code: E0001_UNKNOWN_NAME,
        message: format!("unknown name '{name}'"),
        span,
        notes: Vec::new(),
        help: suggest(name, candidates).map(|candidate| format!("did you mean '{candidate}'?")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_col_counts_chars_on_later_lines() {
        let file = SourceFile::new("start.uw", "ab\nçğü praven\nxyz");
        assert_eq!(file.line_col(0), (1, 1));
        // "ab\n" is 3 bytes; the non-ASCII prefix "çğü " is 7 bytes / 4 chars.
        assert_eq!(file.line_col(10), (2, 5));
        assert_eq!(file.line_col(16), (2, 11)); // one past "praven"
        assert_eq!(file.line_col(17), (3, 1));
        assert_eq!(file.line_col(file.text.len()), (3, 4));
        assert_eq!(file.line_col(9999), (3, 4));
    }

    #[test]
    fn render_matches_golden_output() {
        let text = "// start.uw\nmission start\n  dialogue:  praven, pravn\n";
        let start = text.find("pravn").unwrap();
        let file = SourceFile::new("start.uw", text);
        let diag = unknown_name(
            "pravn",
            Span {
                start,
                end: start + "pravn".len(),
            },
            ["praven", "paris"],
        );
        let expected = "\
error[E0001]: unknown name 'pravn'
 --> start.uw:3:22
  |
3 |   dialogue:  praven, pravn
  |                      ^^^^^
  |
  = help: did you mean 'praven'?";
        assert_eq!(diag.render(&file), expected);
    }

    /// B3.3k (closed in code 2026-12-05, tests added in the 2026-12-10 night
    /// run): the "did you mean" suggestion thresholds.
    #[test]
    fn suggest_respects_distance_limit_and_tie_order() {
        assert_eq!(suggest("pravn", ["praven", "paris"]).as_deref(), Some("praven"));
        // A known misspelling by transposition is distance 1 (Damerau).
        assert_eq!(suggest("praevn", ["praven"]).as_deref(), Some("praven"));
        // Limit is len/3 (min 1): len-6 names allow distance 2, not 3.
        assert_eq!(suggest("pravxx", ["praven"]).as_deref(), Some("praven"));
        assert_eq!(suggest("praxxx", ["praven"]), None);
        assert_eq!(suggest("zzzzzz", ["praven"]), None);
        assert_eq!(suggest("praven", Vec::<&str>::new()), None);
        // Equal distance keeps the earlier candidate.
        assert_eq!(suggest("abc", ["abd", "abe"]).as_deref(), Some("abd"));
        // unknown_name carries the suggestion as its help text.
        let span = Span { start: 0, end: 1 };
        let diag = unknown_name("pravn", span, ["praven"]);
        assert_eq!(diag.help.as_deref(), Some("did you mean 'praven'?"));
        let far = unknown_name("zzzzzz", span, ["praven"]);
        assert_eq!(far.help, None);
    }

    #[test]
    fn render_uses_wide_gutter_and_prints_notes() {
        let mut text = String::new();
        for i in 1..=9 {
            text.push_str(&format!("// line {i}\n"));
        }
        text.push_str("talk prasn");
        let start = text.find("prasn").unwrap();
        let file = SourceFile::new("a.uw", text);
        let diag = Diagnostic {
            code: E0001_UNKNOWN_NAME,
            message: "unknown name 'prasn'".to_string(),
            span: Span {
                start,
                end: start + "prasn".len(),
            },
            notes: vec!["declared names: praven".to_string()],
            help: None,
        };
        let expected = "\
error[E0001]: unknown name 'prasn'
  --> a.uw:10:6
   |
10 | talk prasn
   |      ^^^^^
   |
   = note: declared names: praven";
        assert_eq!(diag.render(&file), expected);
    }

    #[test]
    fn suggest_finds_the_close_candidate() {
        assert_eq!(suggest("pravn", ["praven", "paris"]), Some("praven".into()));
    }

    #[test]
    fn suggest_rejects_far_candidates() {
        assert_eq!(suggest("xyz", ["praven"]), None);
    }

    #[test]
    fn suggest_respects_the_threshold_for_longer_names() {
        // len 9 -> limit 3: distance 3 is accepted, distance 4 is not.
        assert_eq!(suggest("abcdefghi", ["abcdefxyz"]), Some("abcdefxyz".into()));
        assert_eq!(suggest("abcdefghi", ["abcwxyzuv"]), None);
        // len 1 -> limit 1.
        assert_eq!(suggest("a", ["b"]), Some("b".into()));
    }

    #[test]
    fn suggest_breaks_ties_by_candidate_order() {
        assert_eq!(suggest("cat", ["cot", "cut"]), Some("cot".into()));
        assert_eq!(suggest("cat", ["cut", "cot"]), Some("cut".into()));
    }

    #[test]
    fn catalog_unifies_short_and_long_without_renumbering() {
        // Stable mapping (M4 §3 meanings frozen): short -> long, suffix preserved.
        let pairs = [
            ("E1", "E0301"), ("E2", "E0302"), ("E3", "E0303"), ("E4", "E0304"),
            ("E5", "E0305"), ("E6", "E0306"), ("E7", "E0307"), ("E8", "E0308"),
            ("W1", "W0301"), ("W2", "W0302"), ("W3", "W0303"),
        ];
        for (short, long) in pairs {
            let by_short = code_info(short).unwrap_or_else(|| panic!("{short} not catalogued"));
            let by_long = code_info(long).unwrap_or_else(|| panic!("{long} not catalogued"));
            assert_eq!(by_short, by_long, "{short}/{long}");
            assert_eq!(canonical_code(short), long);
            assert_eq!(canonical_code(long), long);
            assert_eq!(short_code(long), Some(short));
            assert_eq!(short_code(short), Some(short));
        }
        // Legacy long codes are catalogued, long-only, and render as themselves.
        for long in ["E0001", "E0100", "E0104", "E0201", "E0221"] {
            assert_eq!(canonical_code(long), long, "{long}");
            assert_eq!(short_code(long), None, "{long}");
        }
        // Unknown codes pass through byte-identical.
        assert_eq!(canonical_code("E9999"), "E9999");
        assert_eq!(canonical_code(""), "");
        // No two entries share a long or a short spelling.
        for (i, a) in CATALOG.iter().enumerate() {
            for b in &CATALOG[i + 1..] {
                assert_ne!(a.long, b.long, "duplicate long {}", a.long);
                if let (Some(x), Some(y)) = (a.short, b.short) {
                    assert_ne!(x, y, "duplicate short {x}");
                }
            }
        }
    }

    #[test]
    fn severity_is_carried_through_the_catalog() {
        for code in ["E1", "E8", "E0301", "E0308", "E0001", "E0100", "E0221", ""] {
            assert_eq!(severity_of(code), Severity::Error, "{code}");
        }
        for code in ["W1", "W2", "W3", "W0301", "W0302", "W0303", "W9999"] {
            assert_eq!(severity_of(code), Severity::Warning, "{code}");
        }
        // A warning code renders with the warning word and the long token,
        // whichever spelling the diagnostic stored.
        let file = SourceFile::new("a.uw", "x = 1.5\n");
        for code in [W2_FRACTION_TO_WHOLE, W0302_FRACTION_TO_WHOLE] {
            let diag = Diagnostic {
                code,
                message: "cut off".to_string(),
                span: Span { start: 4, end: 7 },
                notes: Vec::new(),
                help: None,
            };
            assert_eq!(diag.severity(), Severity::Warning, "{code}");
            assert!(diag.render(&file).starts_with("warning[W0302]: cut off"), "{}", diag.render(&file));
        }
        // Uncatalogued/empty codes keep the pre-unification `error` word.
        let diag = Diagnostic {
            code: "",
            message: "plain".to_string(),
            span: Span { start: 0, end: 1 },
            notes: Vec::new(),
            help: None,
        };
        assert!(diag.render(&file).starts_with("error: plain"), "{}", diag.render(&file));
    }

    #[test]
    fn line_col_does_not_count_the_cr_of_a_crlf_terminator() {
        // "ab\r\ncd\r\nef": bytes a0 b1 \r2 \n3 c4 d5 \r6 \n7 e8 f9.
        let file = SourceFile::new("a.uw", "ab\r\ncd\r\nef");
        assert_eq!(file.line_col(2), (1, 3), "at the \\r: end of \"ab\"");
        assert_eq!(file.line_col(3), (1, 3), "at the \\n: the \\r before it was not a column");
        assert_eq!(file.line_col(4), (2, 1), "first char of line 2");
        assert_eq!(file.line_col(7), (2, 3), "at the second \\n: end of \"cd\"");
        assert_eq!(file.line_col(8), (3, 1), "first char of line 3");
        assert_eq!(file.line_col(file.text.len()), (3, 3));
        // A lone \r (no following \n) is an ordinary char and still counts.
        let cr_only = SourceFile::new("a.uw", "a\rb");
        assert_eq!(cr_only.line_col(3), (1, 4), "lone \\r counts as a column");
    }

    #[test]
    fn render_on_a_crlf_line_points_carets_at_the_right_columns() {
        let text = "one\r\ntalk pravn now\r\nthree\r\n";
        let start = text.find("pravn").unwrap();
        let file = SourceFile::new("a.uw", text);
        let diag = Diagnostic {
            code: E0001_UNKNOWN_NAME,
            message: "unknown name 'pravn'".to_string(),
            span: Span { start, end: start + "pravn".len() },
            notes: Vec::new(),
            help: None,
        };
        let rendered = diag.render(&file);
        assert!(rendered.contains(" --> a.uw:2:6"), "{rendered}");
        assert!(rendered.contains("2 | talk pravn now"), "line text has no \\r: {rendered}");
        assert!(rendered.contains("|      ^^^^^"), "carets under 'pravn': {rendered}");
    }

    #[test]
    fn catalog_long_resolves_symbolic_names_at_compile_time() {
        // The shared resolver the per-crate copies in uw_syntax/uw_record_patch used.
        assert_eq!(catalog_long("E0100_UNEXPECTED"), "E0100");
        assert_eq!(catalog_long("E0208_BAD_ID"), "E0208");
        assert_eq!(catalog_long("E1_CLASS_NEEDS_SIZE"), "E0301");
        assert_eq!(catalog_long("E0001_UNKNOWN_NAME"), "E0001");
    }

    #[test]
    fn suggest_counts_a_transposition_as_one_edit() {
        assert_eq!(suggest("paris", ["apris"]), Some("apris".into()));
    }

    #[test]
    fn suggest_threshold_counts_characters_not_bytes() {
        // `çğüx` is 4 chars but 7 bytes: the limit is max(1, 4/3) = 1, so a candidate
        // at distance 2 (`çğab`) is rejected — the byte count wrongly accepted it.
        assert_eq!(suggest("çğüx", ["çğab"]), None);
        assert_eq!(suggest("çğüx", ["çğüy"]), Some("çğüy".into()));
    }
}
