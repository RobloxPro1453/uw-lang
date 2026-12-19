//! `uw_fmt`: the formatter for UW core v0.
//!
//! The crate has no I/O. It formats the lossless rowan tree from `uw_cst`, checks the result
//! against the active core parser and lowering contract, and refuses any input it cannot format
//! safely (`docs/bilgi/derleyici/FMT.md`). The CLI `uw fmt` and the LSP `textDocument/formatting`
//! handler both call [`format_text`].

pub mod config;
mod format;

pub use config::{
    FormatConfig, FormatRefusal, Formatted, GateFailure, GateKind, Indent, LineEnding,
};
pub use format::{format_lines, format_text, resolve_eol};
