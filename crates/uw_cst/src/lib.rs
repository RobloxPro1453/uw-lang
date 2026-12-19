//! Lossless concrete syntax tree (CST) pilot for UW core v0.
//!
//! `uw_cst` is the first slice of the formatter plan (`docs/bilgi/derleyici/FMT.md`): a
//! full-coverage lexer, a rowan-backed lossless tree and a recursive-descent parser that wraps
//! unparseable regions in `ERROR` nodes. It depends only on `rowan`, performs no I/O, and does
//! not change the active `uw_core::lex` / `uw_core::parse` compiler path.
//!
//! The core guarantee is byte equality: for every source text, `parse(src).root.text()` equals
//! `src`, including whitespace, BOM, line endings, comments, malformed literals and syntax errors.

pub mod lex;
pub mod parser;
pub mod syntax_kind;
pub mod tree;

pub use lex::{lex_full, semantic_tokens, Diagnostic, FullToken, Lexed};
pub use parser::{parse_green, Parse};
pub use syntax_kind::SyntaxKind;
pub use tree::{raw_kind, SyntaxElement, SyntaxNode, SyntaxToken, UwLanguage};

use rowan::GreenNode;

/// Parsed source with its lossless syntax tree root and diagnostics.
#[derive(Debug, Clone)]
pub struct Parsed {
    pub root: SyntaxNode,
    pub diagnostics: Vec<Diagnostic>,
}

impl Parsed {
    pub fn has_errors(&self) -> bool {
        !self.diagnostics.is_empty()
    }

    /// Text of the whole tree (byte-identical to the input by construction).
    pub fn text(&self) -> String {
        self.root.text().to_string()
    }
}

/// Parses `src` into a lossless rowan CST rooted at `FILE`.
///
/// This function never panics and never rejects input: lexer and parser problems become
/// diagnostics and `ERROR` nodes while every byte stays in the tree.
pub fn parse(src: &str) -> Parsed {
    let Parse { green, diagnostics } = parse_green(src);
    Parsed { root: SyntaxNode::new_root(green), diagnostics }
}

/// Builds a root node directly from a green tree.
pub fn root_from_green(green: GreenNode) -> SyntaxNode {
    SyntaxNode::new_root(green)
}

/// True when parsing `src` is lossless and the resulting tree has no lexer/parser diagnostics.
pub fn parses_cleanly(src: &str) -> bool {
    let parsed = parse(src);
    !parsed.has_errors() && tree::is_lossless(&parsed.root, src)
}
