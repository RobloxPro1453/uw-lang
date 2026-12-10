//! The B0.5 error-model skeleton for the core checker (ROADMAP B0.5, M4 §3).
//!
//! Code catalog (M4 §3, `docs/arsiv/meclis-v2-calisma/E4/M4-tur.md:114-124`): the short
//! `E1`…`E8` / `W1` / `W2` strings below are the stable codes the diagnostics print in
//! `error[Exxx]:` / `warning[Wxxx]:`. The full texts are filled in during B1–B3; this stage
//! only fixes the codes, the shape (severity word + code + file:line:col + source frame +
//! `help:`/`note:` lines) and the emission sites in `check.rs`.
//!
//! Why this file mirrors `uw_diag` instead of using it: `uw_core` does not depend on
//! `uw_diag` yet (adding the dependency and `pub mod error;` in `lib.rs` is the integrator's
//! wiring step, see the lane-C1 report). The fields and the rendering here deliberately match
//! `uw_diag::Diagnostic`/`Span`/`SourceFile` one-to-one — `code`, `message`, byte range,
//! `notes`, `help`, and the rustc-style frame — so the integrator can swap the mirror for the
//! real type without touching the emission sites or the golden strings. One real difference:
//! `uw_diag::Diagnostic` has no severity and its `render` always prints `error`, so warnings
//! need the [`Severity`] word here; when the types are unified, `uw_diag` needs severity
//! support (or the integrator swaps the prefix) — flagged as a k-item.
//!
//! Integrator wiring (out of this lane's scope):
//! 1. `crates/uw_core/Cargo.toml`: add `uw_diag = { path = "../uw_diag" }`.
//! 2. `crates/uw_core/src/lib.rs`: add `pub mod error;`, drop the `#[path]` declaration in
//!    `check.rs`, and convert `crate::Error` to the `uw_diag` type (the B0.5 main step).
//! 3. Replace [`render_diagnostic`]'s body with `uw_diag::Diagnostic::render` (prefix swap
//!    for warnings until `uw_diag` learns severity).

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

/// How bad a diagnostic is. `uw_diag::Diagnostic` cannot say this today (see module docs).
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
/// error[E2]: arithmetic needs numbers: text and number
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
        out.push(format!("{}[{}]: {}", severity.word(), code, message));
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
error[E2]: arithmetic needs numbers: text and number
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
            rendered.starts_with("warning[W3]: assumed number"),
            "{rendered}"
        );
        assert!(rendered.contains(" --> features/mill.uw:1:1"), "{rendered}");
        assert!(rendered.contains("= help: it is treated as a number"), "{rendered}");
        assert_eq!(rendered.matches("error").count(), 0, "{rendered}");
    }

    #[test]
    fn line_col_counts_chars_past_multibyte_text() {
        let text = "ab\nçğü gold\n";
        assert_eq!(line_col(text, 0), (1, 1));
        assert_eq!(line_col(text, 10), (2, 5));
        assert_eq!(line_col(text, 9999), (3, 1));
    }
}
