//! Line-preserving UW core v0 formatter over the lossless CST.
//!
//! The formatter never moves a token across a source line break unless it is wrapping a line
//! that is wider than `max_width` at a point where the core grammar allows a line break. It
//! canonicalizes spacing, indentation, blank lines and line endings; strings, comments, numeric
//! spellings, `guard_{i}` templates, raw record bodies and `// uw fmt:` regions keep their bytes.
//! Every formatted file goes through the four safety gates of `docs/bilgi/derleyici/FMT.md` §5.

use uw_cst::{SyntaxElement, SyntaxKind as K, SyntaxToken};

use crate::config::{
    FormatConfig, FormatRefusal, Formatted, GateFailure, GateKind, LineEnding,
};

/// A leaf token with its immediate parent node kind.
#[derive(Debug, Clone, Copy)]
struct Leaf {
    kind: K,
    start: usize,
    end: usize,
    parent: K,
    grandparent: K,
}

fn is_trivia_kind(kind: K) -> bool {
    matches!(kind, K::WHITESPACE | K::COMMENT)
}

fn is_ignorable_for_target(kind: K) -> bool {
    matches!(kind, K::WHITESPACE | K::COMMENT | K::NEWLINE)
}

fn is_error_token(kind: K) -> bool {
    matches!(kind, K::ERROR_CHAR | K::BAD_STRING | K::BAD_COLOR)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OpaqueKind {
    /// `// uw fmt: off` .. `// uw fmt: on` lines (including their line endings), byte for byte.
    OffLine,
    /// The item/statement after `// uw fmt: ignore`, byte for byte.
    IgnoreInline,
    /// `override <record> { … }` raw record body between the braces, byte for byte.
    RawInline,
    /// `guard_{i}` / `id_{i}` identity template node (adjacency is meaningful).
    TemplateInline,
}

#[derive(Debug, Clone)]
struct RangeMeta {
    start: usize,
    end: usize,
    kind: OpaqueKind,
    first_kind: K,
    last_kind: K,
    brace_delta: i32,
    paren_delta: i32,
    last_binary: bool,
}

fn to_usize(size: uw_cst::tree::Size) -> usize {
    usize::from(size)
}

fn line_start_of(src: &str, pos: usize) -> usize {
    src[..pos.min(src.len())].rfind('\n').map(|i| i + 1).unwrap_or(0)
}

fn line_end_after(src: &str, pos: usize) -> usize {
    let pos = pos.min(src.len());
    src[pos..].find('\n').map(|i| pos + i + 1).unwrap_or(src.len())
}

/// Comment text with the line-ending `\r` of a CRLF source removed; the rest is kept byte for byte.
fn comment_display(src: &str, start: usize, end: usize) -> &str {
    let text = &src[start..end];
    if end < src.len() && src.as_bytes().get(end) == Some(&b'\n') {
        text.strip_suffix('\r').unwrap_or(text)
    } else {
        text
    }
}

/// Resolves `LineEnding::Auto` from the input's CRLF/LF counts.
pub fn resolve_eol(src: &str, cfg: &FormatConfig) -> &'static str {
    match cfg.line_ending {
        LineEnding::Lf => "\n",
        LineEnding::Crlf => "\r\n",
        LineEnding::Auto => {
            let bytes = src.as_bytes();
            let mut crlf = 0usize;
            let mut lf = 0usize;
            for (i, &b) in bytes.iter().enumerate() {
                if b == b'\n' {
                    if i > 0 && bytes[i - 1] == b'\r' {
                        crlf += 1;
                    } else {
                        lf += 1;
                    }
                }
            }
            if crlf > lf { "\r\n" } else { "\n" }
        }
    }
}

fn collect_leaves(root: &uw_cst::SyntaxNode, src: &str) -> (Vec<Leaf>, Vec<SyntaxToken>) {
    let mut leaves = Vec::new();
    let mut tokens = Vec::new();
    for element in root.descendants_with_tokens() {
        if let SyntaxElement::Token(token) = element {
            let range = token.text_range();
            let start = to_usize(range.start());
            let end = to_usize(range.end());
            debug_assert_eq!(end - start, token.text().len(), "token text length matches range");
            let _ = src;
            let parent_node = token.parent();
            let parent = parent_node.as_ref().map_or(K::FILE, |node| node.kind());
            let grandparent = parent_node
                .as_ref()
                .and_then(|node| node.parent())
                .map_or(K::FILE, |node| node.kind());
            leaves.push(Leaf {
                kind: token.kind(),
                start,
                end,
                parent,
                grandparent,
            });
            tokens.push(token);
        }
    }
    (leaves, tokens)
}

fn first_sig_in(leaves: &[Leaf], start: usize, end: usize) -> Option<(usize, K)> {
    leaves
        .iter()
        .find(|l| l.start >= start && l.end <= end && !is_ignorable_for_target(l.kind))
        .map(|l| (l.start, l.kind))
}

fn last_sig_in(leaves: &[Leaf], start: usize, end: usize) -> Option<(usize, Leaf)> {
    leaves
        .iter()
        .rev()
        .find(|l| l.start >= start && l.end <= end && !is_ignorable_for_target(l.kind))
        .map(|l| (l.end, *l))
}

/// Trims leading/trailing trivia from a node range, returning the first and last significant
/// token positions and kinds.
fn trim_node_range(leaves: &[Leaf], start: usize, end: usize) -> Option<(usize, usize, K, K)> {
    let first = first_sig_in(leaves, start, end)?;
    let last = last_sig_in(leaves, start, end)?;
    if first.0 >= last.0 {
        return None;
    }
    Some((first.0, last.0, first.1, last.1.kind))
}

fn range_meta(
    leaves: &[Leaf],
    src: &str,
    start: usize,
    end: usize,
    kind: OpaqueKind,
    fallback_first: K,
) -> Option<RangeMeta> {
    if start >= end {
        return None;
    }
    let mut brace_delta = 0i32;
    let mut paren_delta = 0i32;
    let mut first_sig = None;
    let mut last_sig = None;
    for leaf in leaves {
        if leaf.start >= start && leaf.end <= end {
            match leaf.kind {
                K::L_BRACE => brace_delta += 1,
                K::R_BRACE => brace_delta -= 1,
                K::L_PAREN | K::L_BRACKET => paren_delta += 1,
                K::R_PAREN | K::R_BRACKET => paren_delta -= 1,
                _ => {}
            }
            if !is_ignorable_for_target(leaf.kind) {
                if first_sig.is_none() {
                    first_sig = Some(leaf.kind);
                }
                last_sig = Some(*leaf);
            }
        }
    }
    let last = last_sig?;
    let last_binary = last.parent == K::BINARY
        && (matches!(
            last.kind,
            K::PLUS
                | K::MINUS
                | K::STAR
                | K::SLASH
                | K::REM
                | K::AMP
                | K::PIPE
                | K::CARET
                | K::SHL
                | K::SHR
                | K::EQEQ
                | K::NEQ
                | K::LT
                | K::LE
                | K::GT
                | K::GE
        ) || (last.kind == K::WORD
            && matches!(&src[last.start..last.end], "and" | "or")));
    Some(RangeMeta {
        start,
        end,
        kind,
        first_kind: first_sig.unwrap_or(fallback_first),
        last_kind: last.kind,
        brace_delta,
        paren_delta,
        last_binary,
    })
}

fn overlaps(a_start: usize, a_end: usize, b_start: usize, b_end: usize) -> bool {
    a_start < b_end && b_start < a_end
}

/// Computes the opaque (verbatim) ranges: directives, raw record bodies and identity templates.
fn collect_opaque_ranges(
    src: &str,
    root: &uw_cst::SyntaxNode,
    leaves: &[Leaf],
    tokens: &[SyntaxToken],
) -> Vec<RangeMeta> {
    let mut raw_nodes: Vec<(usize, usize)> = Vec::new();
    let mut template_nodes: Vec<(usize, usize)> = Vec::new();
    for node in root.descendants() {
        let r = node.text_range();
        let start = to_usize(r.start());
        let end = to_usize(r.end());
        match node.kind() {
            K::RAW_RECORD_BODY => raw_nodes.push((start, end)),
            K::RECORD_ID_TEMPLATE => template_nodes.push((start, end)),
            _ => {}
        }
    }
    let in_any = |start: usize, end: usize, ranges: &[(usize, usize)]| {
        ranges.iter().any(|&(s, e)| start >= s && end <= e)
    };
    // Comment leaves not inside a raw record body.
    let comment_leaves: Vec<&Leaf> = leaves
        .iter()
        .filter(|l| l.kind == K::COMMENT && !in_any(l.start, l.end, &raw_nodes))
        .collect();

    // 1. `// uw fmt: off` .. `// uw fmt: on` line ranges.
    let mut off_lines: Vec<(usize, usize)> = Vec::new();
    let mut open_off: Option<usize> = None;
    for leaf in &comment_leaves {
        let trimmed = comment_display(src, leaf.start, leaf.end).trim_end();
        match trimmed {
            "// uw fmt: off" => {
                if open_off.is_none() {
                    open_off = Some(line_start_of(src, leaf.start));
                }
            }
            "// uw fmt: on" => {
                if let Some(start) = open_off.take() {
                    off_lines.push((start, line_end_after(src, leaf.end)));
                }
            }
            _ => {}
        }
    }
    if let Some(start) = open_off {
        off_lines.push((start, src.len()));
    }

    let mut chosen: Vec<RangeMeta> = Vec::new();
    for (start, end) in off_lines {
        if let Some(meta) = range_meta(leaves, src, start, end, OpaqueKind::OffLine, K::WHITESPACE) {
            chosen.push(meta);
        }
    }

    // 2. `// uw fmt: ignore`: the next complete item/statement/expression node after the comment.
    for idx in 0..tokens.len() {
        let leaf = &leaves[idx];
        if leaf.kind != K::COMMENT || in_any(leaf.start, leaf.end, &raw_nodes) {
            continue;
        }
        let trimmed = comment_display(src, leaf.start, leaf.end).trim_end();
        if trimmed != "// uw fmt: ignore" {
            continue;
        }
        if chosen
            .iter()
            .any(|r| r.kind == OpaqueKind::OffLine && leaf.start >= r.start && leaf.start < r.end)
        {
            continue;
        }
        let Some((next_idx, next)) = leaves
            .iter()
            .enumerate()
            .find(|(_, l)| l.start >= leaf.end && !is_ignorable_for_target(l.kind))
        else {
            continue;
        };
        let token_start = next.start;
        let mut best: Option<(usize, usize)> = None;
        let mut node = tokens[next_idx].parent();
        while let Some(current) = node {
            let r = current.text_range();
            let start = to_usize(r.start());
            let end = to_usize(r.end());
            if start <= token_start && token_start < end {
                if let Some((first, _)) = first_sig_in(leaves, start, end)
                    && first == token_start
                {
                    let candidate = (token_start, end);
                    if best.is_none_or(|(_, old_end)| candidate.1 > old_end) {
                        best = Some(candidate);
                    }
                }
            }
            node = current.parent();
        }
        let Some((node_start, node_end)) = best else { continue };
        let Some((start, end, first_kind, last_kind)) =
            trim_node_range(leaves, node_start, node_end)
        else {
            continue;
        };
        if chosen.iter().any(|r| overlaps(start, end, r.start, r.end)) {
            continue;
        }
        if let Some(meta) = range_meta(leaves, src, start, end, OpaqueKind::IgnoreInline, first_kind)
        {
            let _ = (first_kind, last_kind);
            chosen.push(meta);
        }
    }

    // 3. Raw record bodies.
    for &(start, end) in &raw_nodes {
        if start >= end || chosen.iter().any(|r| overlaps(start, end, r.start, r.end)) {
            continue;
        }
        if let Some(meta) = range_meta(leaves, src, start, end, OpaqueKind::RawInline, K::WHITESPACE) {
            chosen.push(meta);
        }
    }

    // 4. Identity templates (`guard_{i}`); trim trivia so spacing around them stays normal.
    for &(node_start, node_end) in &template_nodes {
        let Some((start, end, first_kind, last_kind)) =
            trim_node_range(leaves, node_start, node_end)
        else {
            continue;
        };
        if chosen.iter().any(|r| overlaps(start, end, r.start, r.end)) {
            continue;
        }
        if let Some(meta) = range_meta(leaves, src, start, end, OpaqueKind::TemplateInline, first_kind)
        {
            let _ = (first_kind, last_kind);
            chosen.push(meta);
        }
    }

    chosen.sort_by_key(|r| (r.start, std::cmp::Reverse(r.end)));
    // Drop any accidental partial overlap, keeping the earlier/larger range.
    let mut out: Vec<RangeMeta> = Vec::new();
    for range in chosen {
        if out.last().is_some_and(|last| range.start < last.end) {
            continue;
        }
        out.push(range);
    }
    out
}

#[derive(Debug, Clone)]
enum Event {
    Tok(Leaf),
    Opaque(RangeMeta),
}

fn build_events(leaves: &[Leaf], ranges: &[RangeMeta], src: &str) -> Vec<Event> {
    let mut events = Vec::new();
    let mut i = 0usize;
    let mut r = 0usize;
    while i < leaves.len() {
        while r < ranges.len() && ranges[r].start < leaves[i].start {
            r += 1;
        }
        if r < ranges.len() && ranges[r].start == leaves[i].start {
            let range = ranges[r].clone();
            let text = &src[range.start..range.end];
            if !text.is_empty() {
                events.push(Event::Opaque(range.clone()));
            }
            while i < leaves.len() && leaves[i].start < range.end {
                i += 1;
            }
            r += 1;
            continue;
        }
        events.push(Event::Tok(leaves[i]));
        i += 1;
    }
    events
}

fn is_assign(kind: K) -> bool {
    matches!(
        kind,
        K::EQ | K::PLUS_EQ | K::MINUS_EQ | K::STAR_EQ | K::SLASH_EQ | K::PERCENT_EQ
    )
}

fn is_binop_kind(kind: K) -> bool {
    matches!(
        kind,
        K::PLUS
            | K::MINUS
            | K::STAR
            | K::SLASH
            | K::REM
            | K::AMP
            | K::PIPE
            | K::CARET
            | K::SHL
            | K::SHR
            | K::EQEQ
            | K::NEQ
            | K::LT
            | K::LE
            | K::GT
            | K::GE
    )
}

fn cur_is_binop(leaf: &Leaf, text: &str) -> bool {
    leaf.parent == K::BINARY && (is_binop_kind(leaf.kind) || (leaf.kind == K::WORD && matches!(text, "and" | "or")))
}

#[derive(Debug, Clone)]
struct Prev {
    kind: K,
    parent: K,
    is_not: bool,
    is_fn_word: bool,
    binary: bool,
}

impl Prev {
    fn from_leaf(leaf: &Leaf, text: &str) -> Self {
        Self {
            kind: leaf.kind,
            parent: leaf.parent,
            is_not: leaf.kind == K::WORD && text == "not" && leaf.parent == K::UNARY,
            is_fn_word: leaf.kind == K::WORD && text == "fn",
            binary: cur_is_binop(leaf, text),
        }
    }
}

/// Canonical single-space decision between two adjacent tokens on the same line.
fn compute_space(prev: &Prev, leaf: &Leaf, text: &str, prev_raw_opaque: bool) -> bool {
    if prev_raw_opaque {
        return false;
    }
    let cur = leaf.kind;
    let cur_parent = leaf.parent;
    let cur_binary = cur_is_binop(leaf, text);

    // Punctuation that attaches to the token before it.
    if cur == K::COMMA
        || cur == K::DOT
        || cur == K::DOTDOT
        || cur == K::R_PAREN
        || cur == K::R_BRACKET
    {
        return false;
    }
    if prev.kind == K::DOT
        || prev.kind == K::DOTDOT
        || prev.kind == K::DOLLAR
        || prev.kind == K::L_PAREN
        || prev.kind == K::L_BRACKET
    {
        return false;
    }
    if prev.kind == K::COMMA {
        return true;
    }
    if cur == K::COLON {
        return false;
    }
    if prev.kind == K::COLON {
        return prev.parent != K::MS_ARG;
    }
    if prev.kind == K::MINUS && cur == K::GT {
        return false;
    }
    if prev.kind == K::MINUS && prev.parent == K::UNARY {
        return false;
    }
    if prev.kind == K::PIPE && prev.parent == K::MS_OP {
        return false;
    }
    if cur == K::PIPE && cur_parent == K::MS_OP {
        return false;
    }
    if prev.kind == K::WORD && prev.is_not {
        return true;
    }
    if prev.binary || cur_binary {
        return true;
    }
    if is_assign(prev.kind) || is_assign(cur) {
        return true;
    }
    if cur == K::L_PAREN {
        return match cur_parent {
            K::ARG_LIST | K::PARAM_LIST | K::ON => false,
            K::MS_OP => prev.kind != K::WORD,
            K::TYPE => !prev.is_fn_word,
            _ => true,
        };
    }
    if cur == K::L_BRACKET {
        return !matches!(cur_parent, K::INDEX | K::TYPE);
    }
    if cur == K::L_BRACE {
        return !matches!(prev.kind, K::L_PAREN | K::L_BRACKET | K::L_BRACE);
    }
    if prev.kind == K::L_BRACE {
        return cur != K::R_BRACE;
    }
    if cur == K::R_BRACE {
        return true;
    }
    true
}

fn safe_break_after(leaf: &Leaf, text: &str) -> bool {
    match leaf.kind {
        K::COMMA => match leaf.parent {
            // `let x: list[N] = [a, b]` (parse_bracket_list) does not skip line breaks.
            K::LIST => leaf.grandparent != K::STMT_LET,
            K::ARG_LIST | K::PARAM_LIST | K::TUPLE | K::MS_OP | K::RECORD | K::NEW_RECORD => true,
            _ => false,
        },
        K::L_PAREN | K::L_BRACKET => match leaf.parent {
            K::LIST => leaf.grandparent != K::STMT_LET,
            K::ARG_LIST | K::PARAM_LIST | K::TUPLE | K::PAREN | K::MS_OP => true,
            _ => false,
        },
        K::L_BRACE => !matches!(leaf.parent, K::RECORD_ID_TEMPLATE | K::RAW_RECORD_BODY),
        K::MINUS => leaf.parent == K::BINARY,
        k if is_binop_kind(k) => leaf.parent == K::BINARY,
        K::WORD => leaf.parent == K::BINARY && matches!(text, "and" | "or"),
        _ => false,
    }
}

#[derive(Debug, Clone)]
struct Piece {
    text: String,
    kind: K,
    space_before: bool,
    safe_break_after: bool,
    binary: bool,
}

fn update_depths(brace: &mut usize, paren: &mut usize, kind: K) {
    match kind {
        K::L_BRACE => *brace = brace.saturating_add(1),
        K::R_BRACE => *brace = brace.saturating_sub(1),
        K::L_PAREN | K::L_BRACKET => *paren = paren.saturating_add(1),
        K::R_PAREN | K::R_BRACKET => *paren = paren.saturating_sub(1),
        _ => {}
    }
}

fn apply_deltas(brace: &mut usize, paren: &mut usize, brace_delta: i32, paren_delta: i32) {
    if brace_delta >= 0 {
        *brace = brace.saturating_add(brace_delta as usize);
    } else {
        *brace = brace.saturating_sub((-brace_delta) as usize);
    }
    if paren_delta >= 0 {
        *paren = paren.saturating_add(paren_delta as usize);
    } else {
        *paren = paren.saturating_sub((-paren_delta) as usize);
    }
}

struct Emitter<'a> {
    src: &'a str,
    cfg: &'a FormatConfig,
    eol: &'a str,
    has_bom: bool,
    out: String,
    brace_depth: usize,
    paren_depth: usize,
    line: Vec<Piece>,
    line_start_brace: usize,
    line_start_paren: usize,
    line_binary_cont_from_prev: bool,
    line_has_opaque: bool,
    line_multiline_token: bool,
    trailing_comment: Option<String>,
    prev_on_line: Option<Prev>,
    prev_global_binary: bool,
    last_sig_was_open_brace: bool,
    prev_raw_opaque: bool,
    want_blank: bool,
    emitted_any: bool,
}

impl<'a> Emitter<'a> {
    fn new(src: &'a str, cfg: &'a FormatConfig, eol: &'a str, has_bom: bool) -> Self {
        Self {
            src,
            cfg,
            eol,
            has_bom,
            out: String::with_capacity(src.len() + src.len() / 8),
            brace_depth: 0,
            paren_depth: 0,
            line: Vec::new(),
            line_start_brace: 0,
            line_start_paren: 0,
            line_binary_cont_from_prev: false,
            line_has_opaque: false,
            line_multiline_token: false,
            trailing_comment: None,
            prev_on_line: None,
            prev_global_binary: false,
            last_sig_was_open_brace: false,
            prev_raw_opaque: false,
            want_blank: false,
            emitted_any: false,
        }
    }

    fn ensure_line_start(&mut self) {
        if self.line.is_empty() {
            self.line_start_brace = self.brace_depth;
            self.line_start_paren = self.paren_depth;
            self.line_binary_cont_from_prev = self.prev_global_binary;
        }
    }

    fn push_token(&mut self, leaf: Leaf) {
        let text = &self.src[leaf.start..leaf.end];
        if leaf.kind == K::WHITESPACE {
            return;
        }
        if leaf.kind == K::NEWLINE {
            self.finish_line();
            return;
        }
        if leaf.kind == K::COMMENT {
            let comment = comment_display(self.src, leaf.start, leaf.end).to_owned();
            if self.line.is_empty() && self.trailing_comment.is_none() {
                self.ensure_line_start();
                self.line.push(Piece {
                    text: comment,
                    kind: K::COMMENT,
                    space_before: false,
                    safe_break_after: false,
                    binary: false,
                });
                self.prev_on_line = None;
            } else {
                self.trailing_comment = Some(comment);
            }
            return;
        }
        self.ensure_line_start();
        let space_before = match &self.prev_on_line {
            Some(prev) => compute_space(prev, &leaf, text, self.prev_raw_opaque),
            None => false,
        };
        let prev = Prev::from_leaf(&leaf, text);
        let binary = prev.binary;
        let space = safe_break_after(&leaf, text);
        let multiline = text.contains('\n');
        // A closing delimiter may start its own continuation line when the enclosing construct
        // skips line breaks there; mark the token before it as breakable.
        let closing_parent = match leaf.kind {
            K::R_PAREN => matches!(
                leaf.parent,
                K::ARG_LIST | K::PARAM_LIST | K::TUPLE | K::PAREN | K::MS_OP
            ),
            K::R_BRACKET => leaf.parent == K::LIST && leaf.grandparent != K::STMT_LET,
            K::R_BRACE => !matches!(leaf.parent, K::RECORD_ID_TEMPLATE | K::RAW_RECORD_BODY),
            _ => false,
        };
        if closing_parent
            && let Some(previous) = self.line.last_mut()
            && !matches!(
                previous.kind,
                K::L_PAREN | K::L_BRACKET | K::L_BRACE | K::COMMA
            )
        {
            previous.safe_break_after = true;
        }
        self.line.push(Piece {
            text: text.to_owned(),
            kind: leaf.kind,
            space_before,
            safe_break_after: space,
            binary,
        });
        self.prev_on_line = Some(prev);
        self.prev_raw_opaque = false;
        self.prev_global_binary = binary;
        update_depths(&mut self.brace_depth, &mut self.paren_depth, leaf.kind);
        if multiline {
            self.line_multiline_token = true;
        }
    }

    fn push_opaque_inline(&mut self, meta: &RangeMeta) {
        self.ensure_line_start();
        let text = self.src[meta.start..meta.end].to_owned();
        let (space_before, synthetic_kind) = match meta.kind {
            OpaqueKind::RawInline => (false, K::WHITESPACE),
            _ => {
                let synthetic = Leaf {
                    kind: meta.first_kind,
                    start: meta.start,
                    end: meta.start + 1,
                    parent: K::FILE,
                    grandparent: K::FILE,
                };
                let space = match &self.prev_on_line {
                    Some(prev) => compute_space(prev, &synthetic, &text, self.prev_raw_opaque),
                    None => false,
                };
                (space, meta.first_kind)
            }
        };
        let kind = synthetic_kind;
        self.line.push(Piece {
            text,
            kind,
            space_before,
            safe_break_after: false,
            binary: false,
        });
        self.line_has_opaque = true;
        self.prev_on_line = Some(Prev {
            kind: meta.last_kind,
            parent: K::FILE,
            is_not: false,
            is_fn_word: false,
            binary: meta.last_binary,
        });
        self.prev_global_binary = meta.last_binary;
        self.prev_raw_opaque = meta.kind == OpaqueKind::RawInline;
        apply_deltas(
            &mut self.brace_depth,
            &mut self.paren_depth,
            meta.brace_delta,
            meta.paren_delta,
        );
    }

    fn push_opaque_line(&mut self, meta: &RangeMeta) {
        if !self.line.is_empty() || self.trailing_comment.is_some() {
            self.finish_line();
        }
        let mut text = &self.src[meta.start..meta.end];
        if meta.start == 0
            && let Some(stripped) = text.strip_prefix('\u{feff}')
        {
            text = stripped;
        }
        let starts_close_brace = text.trim_start().starts_with('}');
        if self.want_blank
            && self.emitted_any
            && !self.last_sig_was_open_brace
            && !starts_close_brace
        {
            self.out.push_str(self.eol);
        }
        self.want_blank = false;
        self.out.push_str(text);
        if !text.is_empty() {
            self.emitted_any = true;
        }
        self.prev_on_line = None;
        self.prev_global_binary = meta.last_binary;
        self.last_sig_was_open_brace = meta.last_kind == K::L_BRACE;
        self.prev_raw_opaque = false;
        apply_deltas(
            &mut self.brace_depth,
            &mut self.paren_depth,
            meta.brace_delta,
            meta.paren_delta,
        );
    }

    fn finish_line(&mut self) {
        let pieces = std::mem::take(&mut self.line);
        let trailing = self.trailing_comment.take();
        let had_opaque = self.line_has_opaque;
        let had_multiline_token = self.line_multiline_token;
        self.line_has_opaque = false;
        self.line_multiline_token = false;
        self.prev_on_line = None;
        self.prev_raw_opaque = false;
        if pieces.is_empty() && trailing.is_none() {
            if self.emitted_any {
                self.want_blank = true;
            }
            return;
        }
        let starts_close_brace = pieces.first().is_some_and(|p| p.kind == K::R_BRACE);
        if self.want_blank
            && self.emitted_any
            && !self.last_sig_was_open_brace
            && !starts_close_brace
        {
            self.out.push_str(self.eol);
        }
        self.want_blank = false;
        self.last_sig_was_open_brace = pieces.last().is_some_and(|p| p.kind == K::L_BRACE);
        if pieces.is_empty() {
            // A trailing comment always follows code on the same line, so this is unreachable in
            // valid token streams; keep it defensive.
            if let Some(comment) = trailing {
                self.write_line(0, &comment, None);
            }
            return;
        }
        let comment_only = pieces.len() == 1 && pieces[0].kind == K::COMMENT;
        if had_opaque
            || had_multiline_token
            || comment_only
            || self.cfg.max_width == 0
            || !pieces.iter().any(|p| p.safe_break_after)
        {
            let level = self.level_at(&pieces, 0, pieces.len());
            let rendered = render_pieces(&pieces, 0, pieces.len());
            self.write_line(level, &rendered, trailing.as_deref());
            return;
        }
        let n = pieces.len();
        let mut s = 0usize;
        let mut wrapped_any = false;
        let is_closing = |piece: &Piece| matches!(piece.kind, K::R_PAREN | K::R_BRACKET | K::R_BRACE);
        while s < n {
            let level = self.level_at(&pieces, s, n);
            if fits(&pieces, s, n, level, self.cfg) {
                if wrapped_any
                    && s + 1 < n
                    && is_closing(&pieces[n - 1])
                    && pieces[n - 2].safe_break_after
                {
                    let body_level = self.level_at(&pieces, s, n - 1);
                    let body = render_pieces(&pieces, s, n - 1);
                    self.write_line(body_level, &body, None);
                    let closing_level = self.level_at(&pieces, n - 1, n);
                    let closing = render_pieces(&pieces, n - 1, n);
                    self.write_line(closing_level, &closing, trailing.as_deref());
                    break;
                }
                let rendered = render_pieces(&pieces, s, n);
                self.write_line(level, &rendered, trailing.as_deref());
                break;
            }
            let mut chosen = None;
            let mut first_break = None;
            for b in s..(n - 1) {
                if !pieces[b].safe_break_after {
                    continue;
                }
                if first_break.is_none() {
                    first_break = Some(b);
                }
                let chunk_level = self.level_at(&pieces, s, b + 1);
                if fits(&pieces, s, b + 1, chunk_level, self.cfg) {
                    chosen = Some(b);
                    break;
                }
            }
            let Some(b) = chosen.or(first_break) else {
                let rendered = render_pieces(&pieces, s, n);
                self.write_line(level, &rendered, trailing.as_deref());
                break;
            };
            let chunk_level = self.level_at(&pieces, s, b + 1);
            let rendered = render_pieces(&pieces, s, b + 1);
            let is_last = b + 1 >= n;
            self.write_line(chunk_level, &rendered, if is_last { trailing.as_deref() } else { None });
            s = b + 1;
            wrapped_any = true;
        }
    }

    /// Indentation level (in units) for the chunk `pieces[s..e]` of the current line. The base
    /// brace/parenthesis depths come from the start of the source line and are simulated through
    /// the earlier pieces; leading closing delimiters inside the chunk dedent, and a continuation
    /// after a binary operator gets one extra level when not already inside parentheses.
    fn level_at(&self, pieces: &[Piece], s: usize, e: usize) -> usize {
        let mut brace = self.line_start_brace;
        let mut paren = self.line_start_paren;
        for piece in &pieces[..s] {
            update_depths(&mut brace, &mut paren, piece.kind);
        }
        let mut brace_closers = 0usize;
        let mut paren_closers = 0usize;
        let mut i = s;
        while i < e {
            match pieces[i].kind {
                K::R_BRACE => {
                    brace_closers += 1;
                    i += 1;
                }
                K::R_PAREN | K::R_BRACKET => {
                    paren_closers += 1;
                    i += 1;
                }
                K::COMMA => i += 1,
                _ => break,
            }
        }
        let brace = brace.saturating_sub(brace_closers);
        let paren = paren.saturating_sub(paren_closers);
        let binary_cont = if s == 0 {
            self.line_binary_cont_from_prev
        } else {
            pieces[s - 1].binary
        };
        brace + paren + usize::from(binary_cont && paren == 0)
    }

    fn write_line(&mut self, level: usize, text: &str, trailing: Option<&str>) {
        let mut line = String::new();
        self.cfg.indent_text(level, &mut line);
        line.push_str(text);
        if let Some(comment) = trailing {
            if !text.is_empty() {
                line.push(' ');
            }
            line.push_str(comment);
        }
        self.out.push_str(&line);
        self.out.push_str(self.eol);
        self.emitted_any = true;
    }

    fn finish(mut self) -> String {
        self.finish_line();
        if !self.emitted_any {
            return if self.has_bom { "\u{feff}".to_owned() } else { String::new() };
        }
        let mut out = self.out;
        if self.has_bom && !out.starts_with('\u{feff}') {
            out.insert(0, '\u{feff}');
        }
        if self.cfg.trailing_newline {
            if !out.ends_with('\n') {
                out.push_str(self.eol);
            }
        } else if out.ends_with("\r\n") {
            out.truncate(out.len() - 2);
        } else if out.ends_with('\n') {
            out.truncate(out.len() - 1);
        }
        out
    }
}

fn render_pieces(pieces: &[Piece], s: usize, e: usize) -> String {
    let mut out = String::new();
    for (offset, piece) in pieces[s..e].iter().enumerate() {
        if offset > 0 && piece.space_before {
            out.push(' ');
        }
        out.push_str(&piece.text);
    }
    out
}

fn chunk_width(pieces: &[Piece], s: usize, e: usize, level: usize, cfg: &FormatConfig) -> usize {
    let mut width = level.saturating_mul(cfg.indent_columns());
    for (offset, piece) in pieces[s..e].iter().enumerate() {
        if offset > 0 && piece.space_before {
            width += 1;
        }
        width += piece.text.chars().count();
    }
    width
}

fn fits(pieces: &[Piece], s: usize, e: usize, level: usize, cfg: &FormatConfig) -> bool {
    chunk_width(pieces, s, e, level, cfg) <= cfg.max_width
}

fn format_inner(src: &str, cfg: &FormatConfig, eol: &str) -> Result<String, FormatRefusal> {
    let parsed = uw_cst::parse(src);
    if parsed.has_errors() {
        let messages: Vec<String> = parsed.diagnostics.iter().map(|d| d.message.clone()).collect();
        return Err(FormatRefusal::Parse(messages));
    }
    if parsed.root.descendants().any(|n| n.kind() == K::ERROR) {
        return Err(FormatRefusal::NotSupported("the lossless tree contains an error node"));
    }
    let has_bom = src.starts_with('\u{feff}');
    let (leaves, tokens) = collect_leaves(&parsed.root, src);
    if leaves.iter().any(|l| is_error_token(l.kind)) {
        return Err(FormatRefusal::NotSupported("the lossless lexer reported malformed tokens"));
    }
    let ranges = collect_opaque_ranges(src, &parsed.root, &leaves, &tokens);
    let events = build_events(&leaves, &ranges, src);
    let mut emitter = Emitter::new(src, cfg, eol, has_bom);
    for event in events {
        match event {
            Event::Tok(leaf) => emitter.push_token(leaf),
            Event::Opaque(meta) => match meta.kind {
                OpaqueKind::OffLine => emitter.push_opaque_line(&meta),
                _ => emitter.push_opaque_inline(&meta),
            },
        }
    }
    Ok(emitter.finish())
}

fn significant_tokens(root: &uw_cst::SyntaxNode) -> Vec<(K, String)> {
    root.descendants_with_tokens()
        .filter_map(|element| match element {
            SyntaxElement::Token(token) => Some(token),
            _ => None,
        })
        .filter(|token| !is_trivia_kind(token.kind()) && token.kind() != K::NEWLINE)
        .map(|token| {
            (token.kind(), token.text().to_owned())
        })
        .collect()
}

fn comment_list(root: &uw_cst::SyntaxNode, src: &str) -> Vec<String> {
    root.descendants_with_tokens()
        .filter_map(|element| match element {
            SyntaxElement::Token(token) => Some(token),
            _ => None,
        })
        .filter(|token| token.kind() == K::COMMENT)
        .map(|token| {
            let range = token.text_range();
            comment_display(src, to_usize(range.start()), to_usize(range.end())).to_owned()
        })
        .collect()
}

fn clean_tree(root: &uw_cst::SyntaxNode, src: &str) -> bool {
    let parsed_clean = root.descendants().all(|node| node.kind() != K::ERROR);
    let tokens_clean = root
        .descendants_with_tokens()
        .filter_map(|e| match e {
            SyntaxElement::Token(t) => Some(t),
            _ => None,
        })
        .all(|t| !is_error_token(t.kind()));
    parsed_clean && tokens_clean && root.text().to_string() == src
}

/// Removes source positions from an AST Debug dump: every `Span { start, end, line }` becomes
/// zeros and `span: Some((a, b))` becomes `None`. The rest of the tree (names, values, tokens in
/// text literals) stays byte-identical, so two canonical dumps being equal proves K2(b).
fn scrub_ast_positions(mut text: String) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text.as_str();
    while let Some(at) = rest.find("Span { start: ") {
        out.push_str(&rest[..at]);
        let tail = &rest[at..];
        if let Some(close) = tail.find(" }") {
            out.push_str("Span { start: 0, end: 0, line: 0 }");
            rest = &tail[close + 2..];
        } else {
            out.push_str("Span { start: ");
            rest = &tail["Span { start: ".len()..];
        }
    }
    out.push_str(rest);
    text = out;
    let mut out = String::with_capacity(text.len());
    let mut rest = text.as_str();
    while let Some(at) = rest.find("span: Some((") {
        out.push_str(&rest[..at]);
        let tail = &rest[at..];
        if let Some(close) = tail.find("))") {
            let inner = &tail["span: Some((".len()..close];
            let ok = inner.split_once(", ").is_some_and(|(a, b)| {
                !a.is_empty()
                    && !b.is_empty()
                    && a.bytes().all(|c| c.is_ascii_digit())
                    && b.bytes().all(|c| c.is_ascii_digit())
            });
            if ok {
                out.push_str("span: None");
                rest = &tail[close + 2..];
                continue;
            }
        }
        out.push_str("span: Some((");
        rest = &tail["span: Some((".len()..];
    }
    out.push_str(rest);
    text = out;
    let mut out = String::with_capacity(text.len());
    let mut rest = text.as_str();
    while let Some(at) = rest.find("line: ") {
        out.push_str(&rest[..at]);
        out.push_str("line: ");
        let tail = &rest[at + "line: ".len()..];
        let digits = tail.bytes().take_while(|b| b.is_ascii_digit()).count();
        if digits > 0 {
            out.push('0');
            rest = &tail[digits..];
        } else {
            rest = tail;
        }
    }
    out.push_str(rest);
    out
}

fn canonical_ast(file: &uw_core::ast::File) -> String {
    scrub_ast_positions(format!(
        "{:?}",
        (&file.items, &file.imports, &file.bindings, &file.warnings)
    ))
}

/// Formats `src` with `cfg` and enforces the four safety gates. On any refusal the caller must
/// leave the file untouched; this function performs no I/O.
pub fn format_text(src: &str, cfg: &FormatConfig) -> Result<Formatted, FormatRefusal> {
    if src.is_empty() {
        return Ok(Formatted { text: String::new(), changed: false });
    }
    let input_ast = match uw_core::parse("main", "main.uw", src) {
        Ok(file) => file,
        Err(errors) => {
            return Err(FormatRefusal::Parse(errors.iter().map(ToString::to_string).collect()));
        }
    };
    let input_cst = uw_cst::parse(src);
    if input_cst.has_errors() {
        return Err(FormatRefusal::NotSupported("the lossless tree reports syntax errors"));
    }
    let eol = resolve_eol(src, cfg);
    let out = format_inner(src, cfg, eol)?;

    // K1: reparse with both the active compiler parser and the lossless CST.
    let out_ast = match uw_core::parse("main", "main.uw", &out) {
        Ok(file) => file,
        Err(errors) => {
            return Err(FormatRefusal::Gate(GateFailure {
                kind: GateKind::Reparse,
                message: errors
                    .first()
                    .map(ToString::to_string)
                    .unwrap_or_else(|| "the formatted text does not parse".to_owned()),
            }));
        }
    };
    let out_cst = uw_cst::parse(&out);
    if out_cst.has_errors() || !clean_tree(&out_cst.root, &out) {
        return Err(FormatRefusal::Gate(GateFailure {
            kind: GateKind::Reparse,
            message: out_cst
                .diagnostics
                .first()
                .map(|d| format!("line {}: {}", d.line, d.message))
                .unwrap_or_else(|| "the formatted text does not round-trip through the CST".to_owned()),
        }));
    }

    // K2: the significant token stream is byte-identical.
    let before = significant_tokens(&input_cst.root);
    let after = significant_tokens(&out_cst.root);
    if before != after {
        let at = before
            .iter()
            .zip(after.iter())
            .position(|(a, b)| a != b)
            .unwrap_or_else(|| before.len().min(after.len()));
        return Err(FormatRefusal::Gate(GateFailure {
            kind: GateKind::Tokens,
            message: format!("significant token {at} changed"),
        }));
    }
    if canonical_ast(&input_ast) != canonical_ast(&out_ast) {
        return Err(FormatRefusal::Gate(GateFailure {
            kind: GateKind::Tokens,
            message: "the canonical AST changed".to_owned(),
        }));
    }

    // K3: comments survive in order, byte for byte (modulo a CRLF line ending's `\r`).
    let comments_before = comment_list(&input_cst.root, src);
    let comments_after = comment_list(&out_cst.root, &out);
    if comments_before != comments_after {
        let at = comments_before
            .iter()
            .zip(comments_after.iter())
            .position(|(a, b)| a != b)
            .unwrap_or_else(|| comments_before.len().min(comments_after.len()));
        return Err(FormatRefusal::Gate(GateFailure {
            kind: GateKind::Comments,
            message: format!("comment {at} changed or moved"),
        }));
    }

    // K4: formatting the output again is a fixed point.
    let eol2 = resolve_eol(&out, cfg);
    let again = format_inner(&out, cfg, eol2)?;
    if again != out {
        return Err(FormatRefusal::Gate(GateFailure {
            kind: GateKind::Idempotence,
            message: "the second pass differs from the first".to_owned(),
        }));
    }

    Ok(Formatted { changed: out != src, text: out })
}

/// Formats only the complete top-level items whose lines lie inside `start_line..=end_line`
/// (1-based, inclusive). Everything outside the range keeps its exact source bytes; when no
/// complete item lies in the range the input is returned unchanged. Used by `uw fmt --lines`.
pub fn format_lines(
    src: &str,
    cfg: &FormatConfig,
    start_line: usize,
    end_line: usize,
) -> Result<Formatted, FormatRefusal> {
    if start_line == 0 || end_line < start_line {
        return Err(FormatRefusal::NotSupported("invalid line range"));
    }
    if src.is_empty() {
        return Ok(Formatted { text: String::new(), changed: false });
    }
    let input_ast = match uw_core::parse("main", "main.uw", src) {
        Ok(file) => file,
        Err(errors) => {
            return Err(FormatRefusal::Parse(errors.iter().map(ToString::to_string).collect()));
        }
    };
    let parsed = uw_cst::parse(src);
    if parsed.has_errors() {
        return Err(FormatRefusal::NotSupported("the lossless tree reports syntax errors"));
    }
    // Byte offset at which each 1-based line starts.
    let mut line_starts = vec![0usize];
    for (i, b) in src.bytes().enumerate() {
        if b == b'\n' {
            line_starts.push(i + 1);
        }
    }
    let line_of = |offset: usize| -> usize {
        match line_starts.binary_search(&offset) {
            Ok(i) => i + 1,
            Err(i) => i,
        }
    };
    let (leaves, tokens) = collect_leaves(&parsed.root, src);
    let opaque = collect_opaque_ranges(src, &parsed.root, &leaves, &tokens);
    let mut edits: Vec<(usize, usize, String)> = Vec::new();
    for node in parsed.root.children() {
        let r = node.text_range();
        let start = to_usize(r.start());
        let end = to_usize(r.end());
        if start >= end {
            continue;
        }
        let (Some((first, _)), Some((last_end, _))) = (
            first_sig_in(&leaves, start, end),
            last_sig_in(&leaves, start, end),
        ) else {
            continue;
        };
        let first_line = line_of(first);
        let last_line = line_of(last_end.saturating_sub(1));
        if first_line < start_line || last_line > end_line {
            continue;
        }
        if opaque.iter().any(|r| overlaps(first, last_end, r.start, r.end)) {
            continue;
        }
        let text = &src[first..last_end];
        let formatted = format_text(text, cfg)?;
        let mut replacement = formatted.text;
        if let Some(stripped) = replacement.strip_suffix("\r\n") {
            replacement = stripped.to_owned();
        } else if let Some(stripped) = replacement.strip_suffix('\n') {
            replacement = stripped.to_owned();
        }
        edits.push((first, last_end, replacement));
    }
    if edits.is_empty() {
        return Ok(Formatted { text: src.to_owned(), changed: false });
    }
    let mut out = src.to_owned();
    for (start, end, replacement) in edits.into_iter().rev() {
        out.replace_range(start..end, &replacement);
    }
    // Validate the assembled document through the same gates as a whole-file format.
    let out_ast = match uw_core::parse("main", "main.uw", &out) {
        Ok(file) => file,
        Err(errors) => {
            return Err(FormatRefusal::Gate(GateFailure {
                kind: GateKind::Reparse,
                message: errors
                    .first()
                    .map(ToString::to_string)
                    .unwrap_or_else(|| "the assembled text does not parse".to_owned()),
            }));
        }
    };
    if canonical_ast(&input_ast) != canonical_ast(&out_ast) {
        return Err(FormatRefusal::Gate(GateFailure {
            kind: GateKind::Tokens,
            message: "the canonical AST changed".to_owned(),
        }));
    }
    let out_cst = uw_cst::parse(&out);
    if out_cst.has_errors() || !clean_tree(&out_cst.root, &out) {
        return Err(FormatRefusal::Gate(GateFailure {
            kind: GateKind::Reparse,
            message: "the assembled text does not round-trip through the CST".to_owned(),
        }));
    }
    if significant_tokens(&parsed.root) != significant_tokens(&out_cst.root) {
        return Err(FormatRefusal::Gate(GateFailure {
            kind: GateKind::Tokens,
            message: "significant tokens changed".to_owned(),
        }));
    }
    if comment_list(&parsed.root, src) != comment_list(&out_cst.root, &out) {
        return Err(FormatRefusal::Gate(GateFailure {
            kind: GateKind::Comments,
            message: "comments changed".to_owned(),
        }));
    }
    Ok(Formatted { changed: out != src, text: out })
}


