//! The B0.5 error-model skeleton for the core checker (ROADMAP B0.5, M4 §3).
//!
//! Code catalog (M4 §3, `docs/arsiv/meclis-v2-calisma/E4/M4-tur.md:114-124`): the short
//! `E1`…`E8` / `W1`…`W3` strings below are the stable *meanings*; the diagnostics print
//! the canonical long four-digit token in `error[Exxxx]:` / `warning[Wxxxx]:`
//! ([`canonical_code`]: `E2` → `E0302`, `W2` → `W0302`; the `03` family is the `uw_core`
//! checker range, suffix = the short number, so no meaning is renumbered). The full
//! texts are filled in during B1–B3.
//!
//! One catalog, owned by `uw_diag`: `uw_diag::CATALOG` is the single source of truth
//! (short + long + severity per code, including the legacy `E0001`/`E01xx`/`E02xx`
//! long codes). `uw_diag` is a leaf crate (no dependencies), so `uw_core` depending on
//! it is one-way and acyclic; the reverse (catalog in `uw_core`, `uw_diag` depending
//! here) would drag the whole core into every `uw_diag` consumer and cycle as soon as
//! `uw_core` adopts `uw_diag` rendering — hence the catalog lives in `uw_diag`.
//!
//! This file mirrors that catalog until the dependency is wired: the short constants
//! keep their values (read-only consumers such as `check.rs` store them in
//! `DiagKind::code()`), [`canonical_code`]/[`short_code`]/[`Severity::of_code`] below
//! repeat the `uw_diag` mapping, and [`render_diagnostic`] canonicalizes the printed
//! token. Every rendered string is byte-identical to the pre-unification output except
//! the code token itself (`E2` → `E0302`, `W3` → `W0303`, …).
//!
//! Integrator wiring (out of this lane's scope):
//! 1. `crates/uw_core/Cargo.toml`: add `uw_diag = { path = "../uw_diag" }`.
//! 2. Replace the mirror below with `pub use uw_diag::{canonical_code, short_code,
//!    severity_of, Severity, CATALOG}` (and long/short constants), and
//!    [`render_diagnostic`]'s body with `uw_diag::Diagnostic::render`.
//! 3. Convert `check.rs`'s mirror `Diagnostic` to the `uw_diag` type (the B0.5 main
//!    step); its stored short codes render long through the catalog unchanged.

/// E1 (M4 §3): a `class` without a size — `class 'Camp' needs a size: write 'class Camp max 16 { … }'`.
/// Not emitted by `check.rs` yet (parse/lower territory); skeleton only.
pub const E1_CLASS_NEEDS_SIZE: &str = "E1";
/// E2 (M4 §3): a value of the wrong kind used where another is required — the type-misuse
/// code (`'p' is a position and cannot become a number; use p.x, p.y or p.z`). `check.rs`
/// emits it for every known-type mismatch in this stage; B1–B3 split the texts per misuse.
pub const E2_TYPE_MISUSE: &str = "E2";
/// E3 (M4 §3): `'int' is not a UW type; every number is 'number'`. Skeleton only (B1.2).
pub const E3_NOT_A_TYPE: &str = "E3";
/// E4 (M4 §3): an old-language word — `'group' is not a UW word; write …`. Skeleton only.
pub const E4_OLD_WORD: &str = "E4";
/// E5 (M4 §3; also ROADMAP B0.6/U8): text/position register lifetime — text used after a
/// `wait`, or a text/position local in a recursive `fn` (register pool overflow). Skeleton.
pub const E5_REGISTER_LIFETIME: &str = "E5";
/// E6 (M4 §3): an ambiguous path — `player.gold` exists on two sides. Skeleton only.
pub const E6_AMBIGUOUS_NAME: &str = "E6";
/// E7 (M4 §3; ROADMAP B1.4): a saved field changed kind or scale — `(KAYIT KIRAR)`.
/// Skeleton only (the slot-lock stage emits it).
pub const E7_SAVE_BREAK: &str = "E7";
/// E8 (M4 §3): a `class` grew past its reserved columns. Skeleton only.
pub const E8_CLASS_GREW: &str = "E8";
/// W1 (M4 §3): `'home' is a saved position: only rotation around z is kept`. Skeleton only.
pub const W1_SAVED_POS: &str = "W1";
/// W2 (M4 §3; ROADMAP B1.2): a fractional value goes where a whole number is taken and is
/// truncated. Skeleton only (scale extraction emits it).
pub const W2_FRACTION_TO_WHOLE: &str = "W2";
/// The "assumed number" report (U15): a value whose type is not known yet is treated as a
/// number, and the guess is written down. PROVISIONAL (k-item): this is not an M4 §3 code —
/// B1.1's `types.toml` is meant to make it disappear; the integrator/council ratifies it or
/// folds it into the W-family then. Stable within this stage so goldens can lock onto it.
pub const W_ASSUMED_NUMBER: &str = "W3";
/// [`W_ASSUMED_NUMBER`] under its numbered name.
pub const W3_ASSUMED_NUMBER: &str = W_ASSUMED_NUMBER;

/// Long (canonical rendered) spellings of the short codes above — the same constants
/// `uw_diag` exports (mirror until the dependency is wired; see module docs).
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

/// The canonical long spelling of a short M4 code (`E2` → `E0302`); a code already
/// long, a legacy long code (`E0001`, `E0100`…), an unknown code and the empty code
/// pass through unchanged. Mirrors `uw_diag::canonical_code` (see module docs).
pub fn canonical_code(code: &str) -> &str {
    match code {
        E1_CLASS_NEEDS_SIZE => E0301_CLASS_NEEDS_SIZE,
        E2_TYPE_MISUSE => E0302_TYPE_MISUSE,
        E3_NOT_A_TYPE => E0303_NOT_A_TYPE,
        E4_OLD_WORD => E0304_OLD_WORD,
        E5_REGISTER_LIFETIME => E0305_REGISTER_LIFETIME,
        E6_AMBIGUOUS_NAME => E0306_AMBIGUOUS_NAME,
        E7_SAVE_BREAK => E0307_SAVE_BREAK,
        E8_CLASS_GREW => E0308_CLASS_GREW,
        W1_SAVED_POS => W0301_SAVED_POS,
        W2_FRACTION_TO_WHOLE => W0302_FRACTION_TO_WHOLE,
        W_ASSUMED_NUMBER => W0303_ASSUMED_NUMBER,
        _ => code,
    }
}

/// The short spelling of a long M4 code (`E0302` → `Some("E2")`); legacy long codes
/// and unknown codes have none. Mirrors `uw_diag::short_code`.
pub fn short_code(code: &str) -> Option<&'static str> {
    match code {
        E0301_CLASS_NEEDS_SIZE => Some(E1_CLASS_NEEDS_SIZE),
        E0302_TYPE_MISUSE => Some(E2_TYPE_MISUSE),
        E0303_NOT_A_TYPE => Some(E3_NOT_A_TYPE),
        E0304_OLD_WORD => Some(E4_OLD_WORD),
        E0305_REGISTER_LIFETIME => Some(E5_REGISTER_LIFETIME),
        E0306_AMBIGUOUS_NAME => Some(E6_AMBIGUOUS_NAME),
        E0307_SAVE_BREAK => Some(E7_SAVE_BREAK),
        E0308_CLASS_GREW => Some(E8_CLASS_GREW),
        W0301_SAVED_POS => Some(W1_SAVED_POS),
        W0302_FRACTION_TO_WHOLE => Some(W2_FRACTION_TO_WHOLE),
        W0303_ASSUMED_NUMBER => Some(W_ASSUMED_NUMBER),
        E1_CLASS_NEEDS_SIZE => Some(E1_CLASS_NEEDS_SIZE),
        E2_TYPE_MISUSE => Some(E2_TYPE_MISUSE),
        E3_NOT_A_TYPE => Some(E3_NOT_A_TYPE),
        E4_OLD_WORD => Some(E4_OLD_WORD),
        E5_REGISTER_LIFETIME => Some(E5_REGISTER_LIFETIME),
        E6_AMBIGUOUS_NAME => Some(E6_AMBIGUOUS_NAME),
        E7_SAVE_BREAK => Some(E7_SAVE_BREAK),
        E8_CLASS_GREW => Some(E8_CLASS_GREW),
        W1_SAVED_POS => Some(W1_SAVED_POS),
        W2_FRACTION_TO_WHOLE => Some(W2_FRACTION_TO_WHOLE),
        W_ASSUMED_NUMBER => Some(W_ASSUMED_NUMBER),
        _ => None,
    }
}

/// How bad a diagnostic is (mirrors `uw_diag::Severity`; see module docs).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

impl Severity {
    /// The word the compiler prints before the code: `error` or `warning`.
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

    /// The severity a code carries (mirrors `uw_diag::severity_of`): the warning
    /// codes `W1`…`W3` / `W0301`…`W0303` warn, everything else is an error.
    pub fn of_code(code: &str) -> Severity {
        severity_of(code)
    }
}

/// The severity a code carries, in either spelling (see [`Severity::of_code`]).
pub fn severity_of(code: &str) -> Severity {
    match canonical_code(code) {
        W0301_SAVED_POS | W0302_FRACTION_TO_WHOLE | W0303_ASSUMED_NUMBER => Severity::Warning,
        _ if code.starts_with('W') => Severity::Warning,
        _ => Severity::Error,
    }
}

/// 1-based `(line, column)` of a byte `offset` in `text`, counting chars (one column per
/// visible character, like `uw_diag::SourceFile::line_col`). Offsets past the end map to
/// the end position.
pub fn line_col(text: &str, offset: usize) -> (usize, usize) {
    let offset = offset.min(text.len());
    let mut line = 1;
    let mut col = 1;
    for (index, ch) in text.char_indices() {
        if index >= offset {
            break;
        }
        if ch == '\n' {
            line += 1;
            col = 1;
        } else {
            col += 1;
        }
    }
    (line, col)
}

fn line_text(text: &str, line: usize) -> &str {
    text.split('\n')
        .nth(line.saturating_sub(1))
        .unwrap_or("")
        .trim_end_matches('\r')
}

/// Render one diagnostic in the `uw_diag` / M4 §3 shape (no trailing newline):
///
/// ```text
/// error[E0302]: arithmetic needs numbers: text and number
///  --> features/mill.uw:3:14
///   |
/// 3 |   gold + "hi"
///   |        ^^^^
///   |
///   = help: both sides of arithmetic must be numbers
/// ```
///
/// `start`/`end` are the byte range in `text` the diagnostic points at; the caret run is
/// clamped to the span's first line and is at least one caret. An empty `code` prints the
/// bare severity word (`error: …`), mirroring `uw_diag`.
#[allow(clippy::too_many_arguments)]
pub fn render_diagnostic(
    severity: Severity,
    code: &str,
    message: &str,
    notes: &[String],
    help: Option<&str>,
    start: usize,
    end: usize,
    file_name: &str,
    text: &str,
) -> String {
    let (line, col) = line_col(text, start);
    let source_line = line_text(text, line);
    let gutter = line.to_string().len();

    let mut out = Vec::new();
    if code.is_empty() {
        out.push(format!("{}: {}", severity.word(), message));
    } else {
        // Canonical long token (short codes print long; see module docs).
        out.push(format!("{}[{}]: {}", severity.word(), canonical_code(code), message));
    }
    out.push(format!(
        "{:w$}--> {}:{}:{}",
        "",
        file_name,
        line,
        col,
        w = gutter
    ));
    out.push(format!("{:w$} |", "", w = gutter));
    out.push(format!("{:>w$} | {}", line, source_line, w = gutter));

    let (end_line, end_col) = line_col(text, end);
    let chars_in_line = source_line.chars().count();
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

    if help.is_some() || !notes.is_empty() {
        out.push(format!("{:w$} |", "", w = gutter));
    }
    // One `help:` line per line of help (several suggestions read as a list).
    for help_line in help
        .iter()
        .flat_map(|h| h.lines())
        .map(str::trim)
        .filter(|l| !l.is_empty())
    {
        out.push(format!("{:w$} = help: {}", "", help_line, w = gutter));
    }
    for note in notes {
        out.push(format!("{:w$} = note: {}", "", note, w = gutter));
    }

    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_codes_are_stable() {
        // M4 §3 skeleton, locked: renumbering a code is a breaking change for goldens,
        // `uw explain` and saved build reports.
        let catalog = [
            (E1_CLASS_NEEDS_SIZE, "E1"),
            (E2_TYPE_MISUSE, "E2"),
            (E3_NOT_A_TYPE, "E3"),
            (E4_OLD_WORD, "E4"),
            (E5_REGISTER_LIFETIME, "E5"),
            (E6_AMBIGUOUS_NAME, "E6"),
            (E7_SAVE_BREAK, "E7"),
            (E8_CLASS_GREW, "E8"),
            (W1_SAVED_POS, "W1"),
            (W2_FRACTION_TO_WHOLE, "W2"),
            (W_ASSUMED_NUMBER, "W3"),
        ];
        for (code, expected) in catalog {
            assert_eq!(code, expected);
        }
        // No two distinct catalog entries share a printed code.
        let mut sorted: Vec<&str> = catalog.iter().map(|(code, _)| *code).collect();
        sorted.dedup();
        assert_eq!(sorted.len(), catalog.len());
    }

    #[test]
    fn render_matches_the_error_shape() {
        let text = "const x = \"hi\" + 1\n";
        let start = text.find("\"hi\"").unwrap();
        let rendered = render_diagnostic(
            Severity::Error,
            E2_TYPE_MISUSE,
            "arithmetic needs numbers: text and number",
            &[],
            Some("both sides of arithmetic must be numbers"),
            start,
            start + "\"hi\"".len(),
            "features/mill.uw",
            text,
        );
        let expected = "\
error[E0302]: arithmetic needs numbers: text and number
 --> features/mill.uw:1:11
  |
1 | const x = \"hi\" + 1
  |           ^^^^
  |
  = help: both sides of arithmetic must be numbers";
        assert_eq!(rendered, expected);
    }

    #[test]
    fn render_says_warning_for_warnings() {
        let text = "gold\n";
        let rendered = render_diagnostic(
            Severity::Warning,
            W_ASSUMED_NUMBER,
            "assumed number: the type of this value is not known yet",
            &[],
            Some("it is treated as a number for now"),
            0,
            4,
            "features/mill.uw",
            text,
        );
        assert!(
            rendered.starts_with("warning[W0303]: assumed number"),
            "{rendered}"
        );
        assert!(rendered.contains(" --> features/mill.uw:1:1"), "{rendered}");
        assert!(rendered.contains("= help: it is treated as a number"), "{rendered}");
        assert_eq!(rendered.matches("error").count(), 0, "{rendered}");
    }

    #[test]
    fn short_codes_map_to_stable_long_codes() {
        // The unified mapping (mirrors `uw_diag::CATALOG`): short -> long, suffix kept.
        let pairs = [
            (E1_CLASS_NEEDS_SIZE, E0301_CLASS_NEEDS_SIZE),
            (E2_TYPE_MISUSE, E0302_TYPE_MISUSE),
            (E3_NOT_A_TYPE, E0303_NOT_A_TYPE),
            (E4_OLD_WORD, E0304_OLD_WORD),
            (E5_REGISTER_LIFETIME, E0305_REGISTER_LIFETIME),
            (E6_AMBIGUOUS_NAME, E0306_AMBIGUOUS_NAME),
            (E7_SAVE_BREAK, E0307_SAVE_BREAK),
            (E8_CLASS_GREW, E0308_CLASS_GREW),
            (W1_SAVED_POS, W0301_SAVED_POS),
            (W2_FRACTION_TO_WHOLE, W0302_FRACTION_TO_WHOLE),
            (W_ASSUMED_NUMBER, W0303_ASSUMED_NUMBER),
        ];
        for (short, long) in pairs {
            assert_eq!(canonical_code(short), long, "{short}");
            assert_eq!(canonical_code(long), long, "{long}");
            assert_eq!(short_code(long), Some(short), "{long}");
            assert_eq!(short_code(short), Some(short), "{short}");
        }
        // Legacy long codes and unknown codes pass through unchanged.
        for code in ["E0001", "E0100", "E0221", "E9999", ""] {
            assert_eq!(canonical_code(code), code, "{code}");
            assert_eq!(short_code(code), None, "{code}");
        }
    }

    #[test]
    fn severity_follows_the_code_in_either_spelling() {
        for code in ["E1", "E2", "E8", "E0301", "E0308", "E0001", ""] {
            assert_eq!(severity_of(code), Severity::Error, "{code}");
            assert_eq!(Severity::of_code(code), Severity::Error, "{code}");
        }
        for code in ["W1", "W2", "W3", "W0301", "W0302", "W0303"] {
            assert_eq!(severity_of(code), Severity::Warning, "{code}");
            assert!(severity_of(code).is_warning(), "{code}");
        }
    }

    #[test]
    fn line_col_counts_chars_past_multibyte_text() {
        let text = "ab\nçğü gold\n";
        assert_eq!(line_col(text, 0), (1, 1));
        assert_eq!(line_col(text, 10), (2, 5));
        assert_eq!(line_col(text, 9999), (3, 1));
    }
}
