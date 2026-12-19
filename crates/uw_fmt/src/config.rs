//! Formatting options (`docs/bilgi/derleyici/FMT.md` §4.1).
//!
//! The formatter has one canonical style with three knobs: indentation, a soft maximum width and
//! the output line ending. There is deliberately no sorting or alignment option.

/// How a block level is indented.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Indent {
    /// `n` spaces per level (`FormatConfig::default()` uses 4).
    Spaces(usize),
    /// One tab per level.
    Tab,
}

/// Which line ending the formatted output uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineEnding {
    /// Keep the file's dominant style: CRLF when CRLF outnumbers LF, otherwise LF (ties -> LF).
    Auto,
    Lf,
    Crlf,
}

/// Formatting options. The defaults are the approved style: 4 spaces, soft width 100, automatic
/// line endings and a single trailing newline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatConfig {
    pub indent: Indent,
    pub max_width: usize,
    pub line_ending: LineEnding,
    pub trailing_newline: bool,
}

impl Default for FormatConfig {
    fn default() -> Self {
        Self {
            indent: Indent::Spaces(4),
            max_width: 100,
            line_ending: LineEnding::Auto,
            trailing_newline: true,
        }
    }
}

impl FormatConfig {
    pub fn new() -> Self {
        Self::default()
    }

    /// Width of one indentation level in columns, used for the soft width measurement.
    pub fn indent_columns(&self) -> usize {
        match self.indent {
            Indent::Spaces(n) => n,
            Indent::Tab => 4,
        }
    }

    /// The text for `levels` indentation levels.
    pub fn indent_text(&self, levels: usize, out: &mut String) {
        match self.indent {
            Indent::Spaces(n) => {
                for _ in 0..levels.saturating_mul(n) {
                    out.push(' ');
                }
            }
            Indent::Tab => {
                for _ in 0..levels {
                    out.push('\t');
                }
            }
        }
    }
}

/// One formatted result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Formatted {
    /// The complete formatted text (only meaningful and never equal to the input when refused).
    pub text: String,
    /// True when `text` differs from the input byte for byte.
    pub changed: bool,
}

/// Which safety gate refused an otherwise successfully formatted text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateKind {
    /// K1: the output must parse with `uw_core::parse` and the lossless CST with no diagnostics.
    Reparse,
    /// K2: the significant token sequence (without trivia and line breaks) must be identical.
    Tokens,
    /// K3: every comment must survive, in the same order, byte for byte.
    Comments,
    /// K4: formatting the output again must produce exactly the same bytes.
    Idempotence,
}

impl GateKind {
    pub fn label(self) -> &'static str {
        match self {
            GateKind::Reparse => "K1 reparse",
            GateKind::Tokens => "K2 tokens",
            GateKind::Comments => "K3 comments",
            GateKind::Idempotence => "K4 idempotence",
        }
    }
}

/// A safety gate failure with a short explanation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GateFailure {
    pub kind: GateKind,
    pub message: String,
}

impl std::fmt::Display for GateFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.kind.label(), self.message)
    }
}

/// Why the formatter left a file untouched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FormatRefusal {
    /// The input is not valid core v0 (legacy syntax, malformed source, …).
    Parse(Vec<String>),
    /// The CST could not represent the file cleanly even though core parsing accepted it.
    NotSupported(&'static str),
    /// One of the four safety gates refused the formatted output.
    Gate(GateFailure),
}

impl std::fmt::Display for FormatRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FormatRefusal::Parse(errors) => {
                if let Some(first) = errors.first() {
                    write!(f, "parse error: {first}")
                } else {
                    write!(f, "parse error")
                }
            }
            FormatRefusal::NotSupported(reason) => write!(f, "not supported: {reason}"),
            FormatRefusal::Gate(failure) => write!(f, "safety gate refused the output ({failure})"),
        }
    }
}

impl std::error::Error for FormatRefusal {}
