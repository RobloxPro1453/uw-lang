//! Rowan language binding and syntax-node aliases for the UW CST.

pub use rowan::GreenNode;
use rowan::{GreenToken, NodeOrToken, SyntaxText, TextRange, TextSize};

use crate::syntax_kind::SyntaxKind;

/// The rowan language marker for UW core syntax.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UwLanguage;

impl rowan::Language for UwLanguage {
    type Kind = SyntaxKind;

    fn kind_from_raw(raw: rowan::SyntaxKind) -> Self::Kind {
        SyntaxKind::from(raw.0)
    }

    fn kind_to_raw(kind: Self::Kind) -> rowan::SyntaxKind {
        rowan::SyntaxKind(kind as u16)
    }
}

/// Rowan's raw kind for a UW `SyntaxKind` (used with `GreenNodeBuilder`).
pub fn raw_kind(kind: SyntaxKind) -> rowan::SyntaxKind {
    rowan::SyntaxKind(kind as u16)
}

pub type SyntaxNode = rowan::SyntaxNode<UwLanguage>;
pub type SyntaxToken = rowan::SyntaxToken<UwLanguage>;
pub type SyntaxElement = NodeOrToken<SyntaxNode, SyntaxToken>;

/// Re-exported range types so callers do not need a direct rowan dependency.
pub use rowan::{TextRange as Range, TextSize as Size};

/// A checkpoint into a [`TreeBuilder`] (same wrapping semantics as rowan's builder).
#[derive(Clone, Copy, Debug)]
pub struct Checkpoint(usize);

/// Thin green-tree builder over rowan's public node/token constructors.
///
/// It mirrors `rowan::GreenNodeBuilder`'s `start_node`/`token`/`finish_node`/`checkpoint`/
/// `start_node_at` contract but skips rowan's global interner cache: the pilot parses whole
/// files once, and in debug builds hashing every token text into that cache dominated runtime
/// on the 188 MB repository corpus. The produced tree is a plain rowan `GreenNode`.
#[derive(Debug, Default)]
pub struct TreeBuilder {
    parents: Vec<(rowan::SyntaxKind, usize)>,
    children: Vec<NodeOrToken<GreenNode, GreenToken>>,
}

impl TreeBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    #[inline]
    pub fn token(&mut self, kind: rowan::SyntaxKind, text: &str) {
        self.children.push(NodeOrToken::Token(GreenToken::new(kind, text)));
    }

    #[inline]
    pub fn start_node(&mut self, kind: rowan::SyntaxKind) {
        self.parents.push((kind, self.children.len()));
    }

    #[inline]
    pub fn finish_node(&mut self) {
        let (kind, first) = self.parents.pop().expect("finish_node without start_node");
        let node = GreenNode::new(kind, self.children.drain(first..));
        self.children.push(NodeOrToken::Node(node));
    }

    #[inline]
    pub fn checkpoint(&self) -> Checkpoint {
        Checkpoint(self.children.len())
    }

    #[inline]
    pub fn start_node_at(&mut self, checkpoint: Checkpoint, kind: rowan::SyntaxKind) {
        let at = checkpoint.0;
        assert!(at <= self.children.len(), "checkpoint no longer valid");
        if let Some(&(_, first)) = self.parents.last() {
            assert!(at >= first, "checkpoint no longer valid, was an unmatched start_node_at called?");
        }
        self.parents.push((kind, at));
    }

    #[inline]
    pub fn finish(mut self) -> GreenNode {
        assert_eq!(self.children.len(), 1, "tree must have exactly one root");
        match self.children.pop().unwrap() {
            NodeOrToken::Node(node) => node,
            NodeOrToken::Token(_) => panic!("tree root must be a node"),
        }
    }
}

/// Builds a lossless tree from already-ordered tokens.
pub fn build_flat_tree(kind: SyntaxKind, tokens: &[(SyntaxKind, &str)]) -> GreenNode {
    let mut builder = TreeBuilder::new();
    builder.start_node(raw_kind(kind));
    for (k, text) in tokens {
        builder.token(raw_kind(*k), text);
    }
    builder.finish_node();
    builder.finish()
}

/// Returns all node kinds in preorder, for structural assertions in tests and tools.
pub fn node_kinds(root: &SyntaxNode) -> Vec<SyntaxKind> {
    root.descendants().map(|n| n.kind()).collect()
}

/// Returns the text of a node as an owned string.
pub fn node_text(node: &SyntaxNode) -> String {
    node.text().to_string()
}

/// Returns the comments of a tree in source order, byte for byte.
pub fn comments(root: &SyntaxNode) -> Vec<String> {
    root.descendants_with_tokens()
        .filter_map(|e| match e {
            NodeOrToken::Token(t) if t.kind() == SyntaxKind::COMMENT => Some(t.text().to_string()),
            _ => None,
        })
        .collect()
}

/// Returns the concatenated text of all tokens (the lossless invariant).
pub fn full_text(root: &SyntaxNode) -> String {
    let text: SyntaxText = root.text();
    text.to_string()
}

/// True when `node.text()` equals `source` byte for byte.
pub fn is_lossless(root: &SyntaxNode, source: &str) -> bool {
    let text: SyntaxText = root.text();
    text == source
}

/// Rowen element helpers kept here so `parser` does not import rowan directly for node kinds.
pub fn range_of(node: &SyntaxNode) -> TextRange {
    node.text_range()
}

pub fn size_of(node: &SyntaxNode) -> TextSize {
    node.text_range().end()
}
