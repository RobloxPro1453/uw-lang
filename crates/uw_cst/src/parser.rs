//! Recursive-descent parser for the UW core v0 CST.
//!
//! The parser never fails: diagnostics are collected and broken regions are wrapped in `ERROR`
//! nodes while every token remains in the tree. Rowan's `Checkpoint`/`start_node_at` provide the
//! wrapping used by binary-expression chains and error recovery, and pending trivia is emitted
//! immediately before the next meaningful token (leading-trivia attachment from FMT.md §3.3).
//! The grammar mirrors `uw_core::parse`; semantic checks (types, names, lowering rules) stay in
//! the compiler and are not duplicated here.

use crate::lex::{lex_full, Diagnostic, FullToken};
use crate::syntax_kind::SyntaxKind;
use crate::tree::{raw_kind, Checkpoint, GreenNode, TreeBuilder};

type PResult = Result<(), ()>;

/// Maximum combined nesting of blocks and expressions, matching the core parser's budget.
const MAX_DEPTH: usize = 48;

/// Parsed source with its lossless syntax tree and diagnostics.
#[derive(Debug, Clone)]
pub struct Parse {
    pub green: GreenNode,
    pub diagnostics: Vec<Diagnostic>,
}

impl Parse {
    pub fn has_errors(&self) -> bool {
        !self.diagnostics.is_empty()
    }
}

/// Parses `src` into a lossless rowan green tree rooted at `FILE` plus diagnostics.
pub fn parse_green(src: &str) -> Parse {
    let lexed = lex_full(src);
    let mut p = Parser {
        src,
        tokens: &lexed.tokens,
        pos: 0,
        builder: TreeBuilder::new(),
        diagnostics: lexed.diagnostics,
        depth: 0,
    };
    p.builder.start_node(raw_kind(SyntaxKind::FILE));
    p.file_body();
    // Safety net: any token the grammar did not consume stays in the tree inside an ERROR node.
    p.flush_remaining();
    p.builder.finish_node();
    Parse { green: p.builder.finish(), diagnostics: p.diagnostics }
}

struct Parser<'a> {
    src: &'a str,
    tokens: &'a [FullToken],
    /// Raw index into `tokens`; may point at trivia, which is emitted when the next token is bumped.
    pos: usize,
    builder: TreeBuilder,
    diagnostics: Vec<Diagnostic>,
    depth: usize,
}

impl<'a> Parser<'a> {
    // ---------------------------------------------------------------- raw token stream helpers

    fn emit_raw(&mut self, idx: usize) {
        let t = &self.tokens[idx];
        if t.kind.is_tree_token() {
            self.builder.token(raw_kind(t.kind), t.text(self.src));
        }
    }

    /// Index of the next non-trivia token (always valid; the last token is EOF).
    fn peek_index(&self) -> usize {
        let mut i = self.pos;
        while matches!(self.tokens[i].kind, SyntaxKind::WHITESPACE | SyntaxKind::COMMENT) {
            i += 1;
        }
        i
    }

    fn next_sig_index(&self, mut i: usize) -> usize {
        while matches!(self.tokens[i].kind, SyntaxKind::WHITESPACE | SyntaxKind::COMMENT) {
            i += 1;
        }
        i
    }

    fn nth_index(&self, n: usize) -> usize {
        let mut i = self.peek_index();
        for _ in 0..n {
            if self.tokens[i].kind == SyntaxKind::EOF {
                return i;
            }
            i = self.next_sig_index(i + 1);
        }
        i
    }

    fn peek_kind(&self) -> SyntaxKind {
        self.tokens[self.peek_index()].kind
    }

    fn nth_kind(&self, n: usize) -> SyntaxKind {
        self.tokens[self.nth_index(n)].kind
    }

    fn peek_text(&self) -> &'a str {
        let i = self.peek_index();
        self.tokens[i].text(self.src)
    }

    fn nth_text(&self, n: usize) -> &'a str {
        let i = self.nth_index(n);
        self.tokens[i].text(self.src)
    }

    fn at(&self, kind: SyntaxKind) -> bool {
        self.peek_kind() == kind
    }

    fn nth_is(&self, n: usize, kind: SyntaxKind) -> bool {
        self.nth_kind(n) == kind
    }

    fn at_word(&self, word: &str) -> bool {
        self.peek_kind() == SyntaxKind::WORD && self.peek_text() == word
    }

    fn nth_word_eq(&self, n: usize, word: &str) -> bool {
        self.nth_kind(n) == SyntaxKind::WORD && self.nth_text(n) == word
    }

    /// Emits pending trivia and the current meaningful token, then advances past it.
    fn bump(&mut self) {
        let target = self.peek_index();
        while self.pos < target {
            self.emit_raw(self.pos);
            self.pos += 1;
        }
        if self.pos >= self.tokens.len() || self.tokens[self.pos].kind == SyntaxKind::EOF {
            return;
        }
        self.emit_raw(self.pos);
        self.pos += 1;
    }

    fn skip_newlines(&mut self) {
        while self.at(SyntaxKind::NEWLINE) {
            self.bump();
        }
    }

    // ---------------------------------------------------------------- diagnostics and nodes

    fn error(&mut self, message: impl Into<String>) {
        let t = &self.tokens[self.peek_index()];
        self.diagnostics.push(Diagnostic {
            message: message.into(),
            start: t.start,
            end: t.end,
            line: t.line,
        });
    }

    fn error_at(&mut self, idx: usize, message: impl Into<String>) {
        let t = &self.tokens[idx];
        self.diagnostics.push(Diagnostic {
            message: message.into(),
            start: t.start,
            end: t.end,
            line: t.line,
        });
    }

    fn expect(&mut self, kind: SyntaxKind, what: &str) -> PResult {
        if self.at(kind) {
            self.bump();
            Ok(())
        } else {
            let found = self.peek_text().replace('\n', "\\n");
            self.error(format!("expected {what}, found '{found}'"));
            Err(())
        }
    }

    fn ident(&mut self, what: &str) -> PResult {
        if self.at(SyntaxKind::WORD) {
            self.bump();
            Ok(())
        } else {
            self.error(format!("expected {what}"));
            Err(())
        }
    }

    fn node(&mut self, kind: SyntaxKind, f: impl FnOnce(&mut Self) -> PResult) -> PResult {
        self.builder.start_node(raw_kind(kind));
        let r = f(self);
        self.builder.finish_node();
        r
    }

    fn start_node_at(&mut self, cp: Checkpoint, kind: SyntaxKind) {
        self.builder.start_node_at(cp, raw_kind(kind));
    }

    fn finish_node(&mut self) {
        self.builder.finish_node();
    }

    fn descend(&mut self) -> PResult {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            self.depth -= 1;
            self.error("this is nested too deeply: break it into smaller pieces");
            Err(())
        } else {
            Ok(())
        }
    }

    fn ascend(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }

    // ---------------------------------------------------------------- recovery

    /// Skips a broken item or statement like the core parser: to the end of the line, past any
    /// braces it opened, never consuming a closing brace of the enclosing block.
    fn recover_in_error(&mut self) {
        let mut brace_depth = 0usize;
        let mut consumed = false;
        loop {
            match self.peek_kind() {
                SyntaxKind::EOF => break,
                SyntaxKind::L_BRACE => {
                    brace_depth += 1;
                    self.bump();
                    consumed = true;
                }
                SyntaxKind::R_BRACE => {
                    if brace_depth == 0 {
                        if !consumed {
                            self.bump();
                        }
                        break;
                    }
                    brace_depth -= 1;
                    self.bump();
                    consumed = true;
                }
                SyntaxKind::NEWLINE => {
                    self.bump();
                    if brace_depth == 0 {
                        break;
                    }
                    consumed = true;
                }
                _ => {
                    self.bump();
                    consumed = true;
                }
            }
        }
    }

    /// Wraps everything emitted since `cp` in an `ERROR` node and recovers past a broken region.
    fn wrap_error(&mut self, cp: Checkpoint) {
        self.start_node_at(cp, SyntaxKind::ERROR);
        self.recover_in_error();
        self.finish_node();
    }

    fn flush_remaining(&mut self) {
        let eof_idx = self.tokens.len() - 1;
        if self.pos >= eof_idx {
            return;
        }
        let only_trivia = self.tokens[self.pos..eof_idx].iter().all(|t| t.kind.is_trivia());
        if !only_trivia {
            self.builder.start_node(raw_kind(SyntaxKind::ERROR));
        }
        while self.pos < eof_idx {
            self.emit_raw(self.pos);
            self.pos += 1;
        }
        if !only_trivia {
            self.builder.finish_node();
        }
    }

    // ---------------------------------------------------------------- lookahead predicates

    fn next_is_place_op(&self) -> bool {
        matches!(
            self.nth_kind(1),
            SyntaxKind::EQ
                | SyntaxKind::PLUS_EQ
                | SyntaxKind::MINUS_EQ
                | SyntaxKind::STAR_EQ
                | SyntaxKind::SLASH_EQ
                | SyntaxKind::PERCENT_EQ
                | SyntaxKind::L_PAREN
                | SyntaxKind::L_BRACKET
                | SyntaxKind::DOT
        )
    }

    /// True when a dotted name followed by `(` starts at significant offset `offset`.
    fn path_then_paren(&self, offset: usize) -> bool {
        let mut i = self.nth_index(offset);
        loop {
            if self.tokens[i].kind != SyntaxKind::WORD {
                return false;
            }
            let next = self.next_sig_index(i + 1);
            match self.tokens[next].kind {
                SyntaxKind::DOT => {
                    let after = self.next_sig_index(next + 1);
                    if self.tokens[after].kind != SyntaxKind::WORD {
                        return false;
                    }
                    i = after;
                }
                SyntaxKind::L_PAREN => return true,
                _ => return false,
            }
        }
    }

    fn starts_after_expr(&self) -> bool {
        if self.next_is_place_op() {
            return false;
        }
        let delay = self.nth_kind(1);
        let opens = self.nth_kind(2) == SyntaxKind::L_BRACE;
        opens && matches!(delay, SyntaxKind::DURATION | SyntaxKind::WORD)
    }

    fn for_later_on_line(&self, from_sig: usize) -> bool {
        let mut i = self.nth_index(from_sig);
        loop {
            let k = self.tokens[i].kind;
            match k {
                SyntaxKind::WORD if self.tokens[i].text(self.src) == "for" => return true,
                SyntaxKind::NEWLINE | SyntaxKind::L_BRACE | SyntaxKind::R_BRACE | SyntaxKind::EOF => {
                    return false
                }
                _ => {
                    let next = self.next_sig_index(i + 1);
                    if next == i {
                        return false;
                    }
                    i = next;
                }
            }
        }
    }

    fn aggregate_takes_value(word: &str) -> bool {
        matches!(word, "sum" | "min" | "max")
    }

    fn starts_aggregate(&self, word: &str) -> bool {
        let takes_value = Self::aggregate_takes_value(word);
        let next_kind = self.nth_kind(1);
        let next_text = self.nth_text(1);
        let starts_value = match next_kind {
            SyntaxKind::WORD => {
                let ends_value = matches!(
                    next_text,
                    "and" | "or" | "in" | "where" | "for" | "per" | "as" | "else" | "otherwise"
                );
                let opens_clause = matches!(next_text, "max" | "when");
                !ends_value && (!opens_clause || (takes_value && self.for_later_on_line(2)))
            }
            SyntaxKind::NUMBER
            | SyntaxKind::PERCENT
            | SyntaxKind::RATE
            | SyntaxKind::DURATION
            | SyntaxKind::COLOR
            | SyntaxKind::STRING => takes_value,
            SyntaxKind::MINUS | SyntaxKind::L_PAREN => takes_value && self.for_later_on_line(2),
            _ => false,
        };
        if !starts_value {
            return false;
        }
        if takes_value {
            true
        } else {
            next_kind == SyntaxKind::WORD
        }
    }

    // ---------------------------------------------------------------- file and items

    fn file_body(&mut self) {
        loop {
            self.skip_newlines();
            if self.at(SyntaxKind::EOF) {
                break;
            }
            let cp = self.builder.checkpoint();
            let diag_before = self.diagnostics.len();
            let r = if self.at_word("import") {
                self.parse_import()
            } else if self.at_word("for") {
                self.parse_ct_for_item()
            } else if self.at_word("class") && self.nth_is(1, SyntaxKind::WORD) {
                self.parse_class()
            } else if self.at_word("override") && self.nth_is(1, SyntaxKind::WORD) {
                self.parse_override()
            } else if self.at_word("when") {
                self.parse_when_block()
            } else {
                self.parse_item()
            };
            if r.is_err() {
                if self.diagnostics.len() == diag_before {
                    self.error("could not parse this item");
                }
                self.wrap_error(cp);
            }
        }
    }

    fn parse_item(&mut self) -> PResult {
        if self.peek_kind() == SyntaxKind::WORD {
            let word = self.peek_text();
            match word {
                "const" => return self.parse_const(false),
                "let" => return self.parse_const(true),
                "var" => return self.parse_var(),
                "fn" => return self.parse_fn(false),
                "inline" if self.nth_word_eq(1, "fn") => return self.parse_fn(true),
                "on" => return self.parse_on(),
                "event" if self.path_then_paren(1) => return self.parse_event(),
                "while" => return self.parse_while_item(),
                "every" => return self.parse_every_item(),
                "screen" if self.nth_is(1, SyntaxKind::WORD) => return self.parse_screen(),
                "menu" if self.nth_is(1, SyntaxKind::WORD) => return self.parse_menu(),
                "extend" => return self.parse_extend(),
                "new" if self.nth_is(1, SyntaxKind::WORD) => {
                    if self.is_new_menu_option() {
                        return self.parse_new_menu_option();
                    }
                    return self.parse_new_record();
                }
                "talk" | "reply" if self.nth_is(1, SyntaxKind::WORD) => return self.parse_talk(),
                "otherwise" => {
                    self.error(
                        "`otherwise` has nothing to follow here: use `every frame { if <condition> { ... } else { ... } }`",
                    );
                    return Err(());
                }
                "ui" if self.nth_is(1, SyntaxKind::DOT) => {
                    self.error("`ui.<part> <name> { ... }` is an old form; write a `screen`");
                    return Err(());
                }
                "migrate" => return self.parse_migrate(),
                _ => {}
            }
        }
        self.error("expected an item (import, const, var, fn, on, event, every, screen, menu, extend, talk, reply, new, class, override, when)");
        Err(())
    }

    fn is_new_menu_option(&self) -> bool {
        // Mirrors core: `new menu.<menu>.<option> ...`, dotted kind `new menu.<id>`, or a path
        // after the second segment that is neither `like` nor `{`.
        if !self.nth_word_eq(1, "menu") || !self.nth_is(2, SyntaxKind::DOT) || !self.nth_is(3, SyntaxKind::WORD) {
            return false;
        }
        (self.nth_is(4, SyntaxKind::DOT) && self.nth_is(5, SyntaxKind::WORD))
            || (!self.nth_word_eq(4, "like") && !self.nth_is(4, SyntaxKind::L_BRACE))
    }

    fn parse_import(&mut self) -> PResult {
        self.node(SyntaxKind::IMPORT, |p| {
            p.bump(); // import
            if !p.at(SyntaxKind::WORD) {
                p.error("`import` needs a file path after it, like `import a.b`");
                return Err(());
            }
            p.parse_path_node()?;
            if p.at_word("as") {
                p.bump();
                p.ident("a name after `as`")?;
            }
            if !matches!(p.peek_kind(), SyntaxKind::NEWLINE | SyntaxKind::EOF) {
                p.error("unexpected token after import on the same line; write one import per line");
                // Keep the rest of the line in the ERROR-wrapped attempt so the file continues cleanly.
                while !matches!(p.peek_kind(), SyntaxKind::NEWLINE | SyntaxKind::EOF) {
                    p.bump();
                }
                return Err(());
            }
            Ok(())
        })
    }

    fn parse_const(&mut self, live: bool) -> PResult {
        let kind = if live { SyntaxKind::LET_ITEM } else { SyntaxKind::CONST };
        self.node(kind, |p| {
            p.bump(); // const / let
            p.ident(if live { "a name for the top-level `let`" } else { "a constant name" })?;
            p.expect(SyntaxKind::EQ, "'='")?;
            p.parse_expr()
        })
    }

    fn parse_var(&mut self) -> PResult {
        self.node(SyntaxKind::VAR, |p| {
            p.bump(); // var
            p.ident("a variable name")?;
            if p.at(SyntaxKind::DOT) {
                p.bump();
                p.ident("a field name after '.'")?;
            }
            if p.at(SyntaxKind::COLON) {
                p.bump();
                p.parse_type()?;
            }
            if p.at(SyntaxKind::EQ) {
                p.bump();
                p.parse_expr()?;
            }
            if p.at_word("in") {
                p.bump();
                p.parse_expr()?;
                p.expect(SyntaxKind::DOTDOT, "'..'")?;
                p.parse_expr()?;
            }
            Ok(())
        })
    }

    fn parse_type(&mut self) -> PResult {
        self.node(SyntaxKind::TYPE, |p| {
            if p.at_word("fn") && p.nth_is(1, SyntaxKind::L_PAREN) {
                return p.parse_fn_type_inner();
            }
            p.ident("a type name")?;
            if p.at(SyntaxKind::L_BRACKET) {
                p.bump();
                p.parse_expr()?;
                p.expect(SyntaxKind::R_BRACKET, "']'")?;
            }
            if p.at_word("of") {
                p.bump();
                p.ident("a kind after `of`")?;
            }
            if p.at_word("max") {
                p.bump();
                p.parse_expr()?;
            }
            Ok(())
        })
    }

    fn parse_fn_type_inner(&mut self) -> PResult {
        self.bump(); // fn
        self.expect(SyntaxKind::L_PAREN, "'(' after `fn`")?;
        self.skip_newlines();
        if !self.at(SyntaxKind::R_PAREN) {
            loop {
                self.ident("a parameter type")?;
                if self.at_word("of") {
                    self.bump();
                    self.ident("a kind after `of`")?;
                }
                self.skip_newlines();
                if self.at(SyntaxKind::COMMA) {
                    self.bump();
                    self.skip_newlines();
                } else {
                    break;
                }
            }
        }
        self.expect(SyntaxKind::R_PAREN, "')' after the fn type's parameters")?;
        if self.at(SyntaxKind::MINUS) && self.nth_is(1, SyntaxKind::GT) {
            self.bump();
            self.bump();
            if self.at(SyntaxKind::L_PAREN) {
                self.bump();
                loop {
                    self.ident("a kind in the fn type's result tuple")?;
                    self.skip_newlines();
                    if self.at(SyntaxKind::COMMA) {
                        self.bump();
                        self.skip_newlines();
                    } else {
                        break;
                    }
                }
                self.expect(SyntaxKind::R_PAREN, "')' after the fn type's result tuple")?;
            } else {
                self.ident("the fn type's result type")?;
            }
        }
        Ok(())
    }

    /// Parses `(params...)` plus the optional `-> kind` / `: kind` return annotation.
    fn parse_signature(&mut self) -> PResult {
        self.node(SyntaxKind::PARAM_LIST, |p| {
            p.expect(SyntaxKind::L_PAREN, "'('")?;
            p.skip_newlines();
            if !p.at(SyntaxKind::R_PAREN) {
                loop {
                    p.node(SyntaxKind::PARAM, |p| {
                        p.ident("a parameter name")?;
                        if p.at(SyntaxKind::COLON) {
                            p.bump();
                            p.parse_type()?;
                        }
                        if p.at(SyntaxKind::EQ) {
                            p.bump();
                            p.parse_expr()?;
                        }
                        Ok(())
                    })?;
                    p.skip_newlines();
                    if p.at(SyntaxKind::COMMA) {
                        p.bump();
                        p.skip_newlines();
                    } else {
                        break;
                    }
                }
            }
            p.expect(SyntaxKind::R_PAREN, "')'")?;
            Ok(())
        })?;
        self.parse_return_type_opt()
    }

    fn parse_return_type_opt(&mut self) -> PResult {
        let arrow = self.at(SyntaxKind::MINUS) && self.nth_is(1, SyntaxKind::GT);
        if arrow || self.at(SyntaxKind::COLON) {
            self.node(SyntaxKind::TYPE, |p| {
                if arrow {
                    p.bump();
                    p.bump();
                } else {
                    p.bump();
                }
                if p.at(SyntaxKind::L_PAREN) {
                    p.bump();
                    loop {
                        p.ident("a kind in the tuple")?;
                        if p.at(SyntaxKind::COMMA) {
                            p.bump();
                        } else {
                            break;
                        }
                    }
                    p.expect(SyntaxKind::R_PAREN, "')' after the tuple's kinds")?;
                } else {
                    p.ident("the type the function returns")?;
                }
                Ok(())
            })?;
        }
        Ok(())
    }

    fn parse_fn(&mut self, inline: bool) -> PResult {
        self.node(SyntaxKind::FN, |p| {
            if inline {
                p.bump(); // inline
            }
            p.bump(); // fn
            p.ident("a function name")?;
            p.parse_signature()?;
            if p.at_word("max") {
                p.bump();
                p.parse_expr()?;
            }
            p.parse_block()
        })
    }

    fn parse_event(&mut self) -> PResult {
        self.node(SyntaxKind::EVENT, |p| {
            p.bump(); // event
            p.ident("the event's name")?;
            p.parse_signature()
        })
    }

    fn parse_on(&mut self) -> PResult {
        self.node(SyntaxKind::ON, |p| {
            p.bump(); // on
            p.parse_path_node()?;
            if p.at(SyntaxKind::L_PAREN) {
                p.bump();
                while !p.at(SyntaxKind::R_PAREN) {
                    p.ident("the bound object's name")?;
                    if p.at(SyntaxKind::COLON) {
                        p.bump();
                        p.ident("a kind after ':'")?;
                    }
                    if !p.at(SyntaxKind::COMMA) {
                        break;
                    }
                    p.bump();
                }
                p.expect(SyntaxKind::R_PAREN, "')'")?;
            }
            if p.at_word("max") {
                p.bump();
                p.parse_expr()?;
            }
            if p.at_word("when") {
                p.bump();
                p.parse_expr()?;
            }
            if p.at_word("max") {
                p.bump();
                p.parse_expr()?;
            }
            p.parse_block()
        })
    }

    fn parse_screen(&mut self) -> PResult {
        self.node(SyntaxKind::SCREEN, |p| {
            p.bump(); // screen
            p.ident("the screen's name")?;
            p.expect(SyntaxKind::L_BRACE, "'{'")?;
            loop {
                p.skip_newlines();
                if p.at(SyntaxKind::R_BRACE) {
                    p.bump();
                    break;
                }
                if p.at(SyntaxKind::EOF) {
                    p.error("this `screen` is never closed: expected '}'");
                    return Err(());
                }
                if p.at_word("on") {
                    p.parse_on()?;
                    continue;
                }
                if p.nth_is(1, SyntaxKind::EQ) {
                    p.node(SyntaxKind::RECORD_FIELD, |p| {
                        p.ident("a field name")?;
                        p.bump(); // '='
                        p.parse_expr()
                    })?;
                    continue;
                }
                p.error("expected `on <event> { ... }`, a field assignment or '}' in a screen");
                return Err(());
            }
            Ok(())
        })
    }

    fn parse_menu(&mut self) -> PResult {
        self.node(SyntaxKind::MENU, |p| {
            p.bump(); // menu
            p.ident("the menu's name")?;
            p.expect(SyntaxKind::L_BRACE, "'{'")?;
            loop {
                p.skip_newlines();
                if p.at(SyntaxKind::R_BRACE) {
                    p.bump();
                    break;
                }
                if p.at(SyntaxKind::EOF) {
                    p.error("this `menu` is never closed: expected '}'");
                    return Err(());
                }
                if p.at_word("option") {
                    p.parse_menu_option()?;
                    continue;
                }
                if p.at_word("on") {
                    p.parse_on()?;
                    continue;
                }
                if p.nth_is(1, SyntaxKind::EQ) {
                    p.node(SyntaxKind::RECORD_FIELD, |p| {
                        p.ident("a field name")?;
                        p.bump();
                        p.parse_expr()
                    })?;
                    continue;
                }
                p.error("expected `text = \"...\"`, `on enter { ... }`, `option ...` or '}' in a menu");
                return Err(());
            }
            Ok(())
        })
    }

    fn parse_menu_option(&mut self) -> PResult {
        self.node(SyntaxKind::MENU_OPTION, |p| {
            p.bump(); // option
            p.ident("the option's name")?;
            p.parse_expr()?; // text
            if p.at_word("when") {
                p.bump();
                p.parse_expr()?;
            }
            p.parse_block()
        })
    }

    fn parse_extend(&mut self) -> PResult {
        self.node(SyntaxKind::EXTEND, |p| {
            p.bump(); // extend
            p.parse_path_node()?;
            p.expect(SyntaxKind::L_BRACE, "'{'")?;
            loop {
                p.skip_newlines();
                if p.at(SyntaxKind::R_BRACE) {
                    p.bump();
                    break;
                }
                if p.at(SyntaxKind::EOF) {
                    p.error("this `extend` is never closed: expected '}'");
                    return Err(());
                }
                if !p.at_word("option") {
                    p.error("expected `option ID \"Text\" { ... }` or '}'");
                    return Err(());
                }
                p.parse_menu_option()?;
            }
            Ok(())
        })
    }

    fn parse_talk(&mut self) -> PResult {
        self.node(SyntaxKind::TALK, |p| {
            p.bump(); // talk / reply
            p.ident("the state the line is said in")?;
            p.expect(SyntaxKind::MINUS, "'->'")?;
            p.expect(SyntaxKind::GT, "'->'")?;
            p.ident("the state after the line")?;
            p.parse_expr()?;
            if p.at_word("when") {
                p.bump();
                p.parse_expr()?;
            }
            if p.at(SyntaxKind::L_BRACE) {
                p.parse_block()?;
            }
            Ok(())
        })
    }

    fn parse_every_item(&mut self) -> PResult {
        self.node(SyntaxKind::EVERY_ITEM, |p| {
            p.bump(); // every
            p.parse_expr()?;
            if p.at_word("when") {
                p.bump();
                p.parse_expr()?;
            }
            p.parse_block()
        })
    }

    fn parse_while_item(&mut self) -> PResult {
        self.node(SyntaxKind::WHILE_ITEM, |p| {
            let start_idx = p.peek_index();
            p.bump(); // while
            if p.at_word("in") {
                p.bump();
                p.parse_path_node()?;
                p.parse_block()?;
                p.skip_newlines();
                if p.at_word("otherwise") {
                    p.bump();
                    p.parse_block()?;
                }
                p.error_at(start_idx, "item-level `while` is the old form; write `every frame { ... }`");
                return Ok(());
            }
            p.parse_expr()?;
            if p.at_word("max") {
                p.bump();
                p.parse_expr()?;
            }
            p.parse_block()?;
            p.skip_newlines();
            if p.at_word("otherwise") {
                p.bump();
                p.parse_block()?;
            }
            p.error_at(
                start_idx,
                "an item-level `while` is the old form: write `when <condition> { every frame { ... } }`",
            );
            Ok(())
        })
    }

    fn parse_when_block(&mut self) -> PResult {
        if self.descend().is_err() {
            return Err(());
        }
        let r = self.parse_when_block_inner();
        self.ascend();
        r
    }

    fn parse_when_block_inner(&mut self) -> PResult {
        self.node(SyntaxKind::WHEN_BLOCK, |p| {
            p.bump(); // when
            p.parse_expr()?;
            p.expect(SyntaxKind::L_BRACE, "'{' after the `when` condition")?;
            loop {
                p.skip_newlines();
                if p.at(SyntaxKind::R_BRACE) {
                    p.bump();
                    break;
                }
                if p.at(SyntaxKind::EOF) {
                    p.error("this `when` block is never closed: expected '}'");
                    return Err(());
                }
                let cp = p.builder.checkpoint();
                let diag_before = p.diagnostics.len();
                let r = if p.at_word("when") {
                    p.parse_when_block()
                } else {
                    if !p.at_word("on") && !p.at_word("every") {
                        p.error("inside `when { ... }` write `on`, `every` or another `when`");
                    }
                    p.parse_item()
                };
                if r.is_err() {
                    if p.diagnostics.len() == diag_before {
                        p.error("could not parse this item");
                    }
                    p.wrap_error(cp);
                }
            }
            Ok(())
        })
    }

    fn parse_class(&mut self) -> PResult {
        self.node(SyntaxKind::CLASS, |p| {
            let start = p.peek_index();
            p.bump(); // class
            p.ident("a class name")?;
            if !p.at_word("max") {
                p.error_at(start, "a `class` needs its maximum size: `class Name max N { ... }`");
                return Err(());
            }
            p.bump();
            p.parse_expr()?;
            p.expect(SyntaxKind::L_BRACE, "'{' after the class's `max`")?;
            loop {
                p.skip_newlines();
                if p.at(SyntaxKind::R_BRACE) {
                    p.bump();
                    break;
                }
                if p.at(SyntaxKind::EOF) {
                    p.error_at(start, "this `class` is never closed: expected '}'");
                    return Err(());
                }
                if p.at_word("fn") {
                    p.parse_fn(false)?;
                    continue;
                }
                if p.at(SyntaxKind::WORD) {
                    p.node(SyntaxKind::CLASS_FIELD, |p| {
                        p.ident("a field name")?;
                        if p.at(SyntaxKind::COLON) {
                            p.bump();
                            p.parse_type()?;
                        }
                        if p.at(SyntaxKind::EQ) {
                            p.bump();
                            p.parse_expr()?;
                        }
                        Ok(())
                    })?;
                    continue;
                }
                p.error("inside a class write fields (`nights = 0`) and methods (`fn rest(self) { ... }`)");
                return Err(());
            }
            Ok(())
        })
    }

    fn parse_override(&mut self) -> PResult {
        self.node(SyntaxKind::OVERRIDE, |p| {
            p.bump(); // override
            let kind_idx = p.peek_index();
            let kind = if p.tokens[kind_idx].kind == SyntaxKind::WORD {
                p.tokens[kind_idx].text(p.src).to_string()
            } else {
                String::new()
            };
            p.parse_path_node()?;
            let mut has_index = false;
            if p.at(SyntaxKind::L_BRACKET) {
                p.bump();
                if p.at(SyntaxKind::NUMBER) {
                    // Dialog line index: keep the token; a non-whole number is a semantic error.
                    p.bump();
                    has_index = true;
                } else {
                    p.error("a dialog line is named by its place: `dialog.start[0]`");
                    return Err(());
                }
                p.expect(SyntaxKind::R_BRACKET, "']'")?;
            }
            let is_code = matches!(kind.as_str(), "script" | "menu" | "dialog" | "trigger" | "simple_trigger")
                || (matches!(kind.as_str(), "mission_template" | "presentation") && has_index);
            if !is_code {
                if !p.at(SyntaxKind::L_BRACE) {
                    p.error("a record override takes its fields in braces: `override troop.x { level 22 }`");
                    return Err(());
                }
                p.bump(); // '{'
                p.node(SyntaxKind::RAW_RECORD_BODY, |p| {
                    let mut depth = 1usize;
                    loop {
                        if p.at(SyntaxKind::EOF) {
                            p.error("this `{` is never closed");
                            return Err(());
                        }
                        if p.at(SyntaxKind::L_BRACE) {
                            depth += 1;
                            p.bump();
                        } else if p.at(SyntaxKind::R_BRACE) {
                            depth -= 1;
                            if depth == 0 {
                                // The raw body owns every byte between its braces, including the
                                // trailing trivia before the closing brace.
                                let closing = p.peek_index();
                                while p.pos < closing {
                                    let idx = p.pos;
                                    p.emit_raw(idx);
                                    p.pos += 1;
                                }
                                break;
                            }
                            p.bump();
                        } else {
                            p.bump();
                        }
                    }
                    Ok(())
                })?;
                p.expect(SyntaxKind::R_BRACE, "'}'")?;
                return Ok(());
            }
            if p.at(SyntaxKind::L_PAREN) {
                p.parse_signature()?;
            } else if p.at(SyntaxKind::MINUS) && p.nth_is(1, SyntaxKind::GT) {
                p.node(SyntaxKind::TYPE, |p| {
                    p.bump();
                    p.bump();
                    if p.at(SyntaxKind::L_PAREN) {
                        p.bump();
                        loop {
                            p.ident("a kind in the tuple")?;
                            if p.at(SyntaxKind::COMMA) {
                                p.bump();
                            } else {
                                break;
                            }
                        }
                        p.expect(SyntaxKind::R_PAREN, "')' after the tuple's kinds")?;
                    } else {
                        p.ident("the type the hook gives back")?;
                    }
                    Ok(())
                })?;
            }
            if p.at(SyntaxKind::STRING) {
                p.parse_expr()?;
            }
            if p.at_word("when") {
                p.bump();
                p.parse_expr()?;
            }
            if p.at(SyntaxKind::L_BRACE) {
                p.parse_block()?;
            }
            Ok(())
        })
    }

    fn parse_ct_for_item(&mut self) -> PResult {
        if self.descend().is_err() {
            return Err(());
        }
        let r = self.parse_ct_for_item_inner();
        self.ascend();
        r
    }

    fn parse_ct_for_item_inner(&mut self) -> PResult {
        self.node(SyntaxKind::FOR_ITEM, |p| {
            p.bump(); // for
            p.ident("a loop name after `for`")?;
            if !p.at_word("in") {
                p.error("expected `in` after the loop name");
                return Err(());
            }
            p.bump();
            if p.at(SyntaxKind::L_BRACKET) {
                p.parse_record_list()?;
            } else {
                p.parse_expr()?;
                if p.at(SyntaxKind::DOTDOT) {
                    p.bump();
                    p.parse_expr()?;
                }
            }
            p.expect(SyntaxKind::L_BRACE, "'{' after the item-level `for`")?;
            loop {
                p.skip_newlines();
                if p.at(SyntaxKind::R_BRACE) {
                    p.bump();
                    break;
                }
                if p.at(SyntaxKind::EOF) {
                    p.error("this `for` is never closed: expected '}'");
                    return Err(());
                }
                let cp = p.builder.checkpoint();
                let diag_before = p.diagnostics.len();
                let r = if p.at_word("for") { p.parse_ct_for_item() } else { p.parse_item() };
                if r.is_err() {
                    if p.diagnostics.len() == diag_before {
                        p.error("could not parse this item");
                    }
                    p.wrap_error(cp);
                }
            }
            Ok(())
        })
    }

    fn parse_new_record(&mut self) -> PResult {
        self.node(SyntaxKind::NEW_RECORD, |p| {
            p.bump(); // new
            p.ident("a kind of record")?;
            let dotted = p.at(SyntaxKind::DOT);
            if dotted {
                p.bump();
            }
            p.parse_record_id(dotted)?;
            if p.at_word("like") {
                p.bump();
                p.parse_path_node()?;
            } else if !p.at(SyntaxKind::L_BRACE) {
                p.error("expected `like <record>` or `{` after the new record's id");
                return Err(());
            }
            p.expect(SyntaxKind::L_BRACE, "'{'")?;
            p.parse_record_body()
        })
    }

    fn parse_record_id(&mut self, _dotted: bool) -> PResult {
        let first_idx = self.peek_index();
        let first = &self.tokens[first_idx];
        let adjacent_template = first.kind == SyntaxKind::WORD
            && self.tokens.get(first_idx + 1).is_some_and(|next| {
                next.kind == SyntaxKind::L_BRACE
                    && next.start == first.end
                    && first.text(self.src).ends_with('_')
            });
        if adjacent_template {
            self.node(SyntaxKind::RECORD_ID_TEMPLATE, |p| {
                p.ident("the new record's id")?;
                p.parse_record_id_tail()
            })
        } else {
            self.ident("the new record's id")?;
            self.parse_record_id_tail()
        }
    }

    fn parse_record_id_tail(&mut self) -> PResult {
        let mut has_template = false;
        loop {
            if self.pos == 0 {
                break;
            }
            let next_idx = self.pos;
            let next = &self.tokens[next_idx];
            let last = &self.tokens[self.pos - 1];
            if next.kind == SyntaxKind::L_BRACE
                && next.start == last.end
                && (has_template || last.text(self.src).ends_with('_'))
            {
                self.bump(); // '{'
                self.parse_expr()?;
                self.expect(SyntaxKind::R_BRACE, "'}' after this identity template value")?;
                has_template = true;
                continue;
            }
            if has_template && next.kind == SyntaxKind::WORD && next.start == last.end {
                self.bump();
                continue;
            }
            break;
        }
        Ok(())
    }

    fn parse_new_menu_option(&mut self) -> PResult {
        self.node(SyntaxKind::NEW_MENU_OPTION, |p| {
            p.bump(); // new
            p.parse_path_node()?;
            if p.at_word("before") || p.at_word("after") {
                p.bump();
                p.parse_path_node()?;
            }
            if p.at_word("when") {
                p.bump();
                p.parse_expr()?;
            }
            p.expect(SyntaxKind::L_BRACE, "'{'")?;
            let open = p.peek_index();
            let mut saw_text = false;
            loop {
                p.skip_newlines();
                if p.at(SyntaxKind::R_BRACE) {
                    p.bump();
                    break;
                }
                if p.at(SyntaxKind::EOF) {
                    p.error_at(open, "this `{` is never closed");
                    return Err(());
                }
                if p.at_word("text") && p.nth_is(1, SyntaxKind::EQ) {
                    p.node(SyntaxKind::RECORD_FIELD, |p| {
                        p.bump();
                        p.bump();
                        p.parse_expr()
                    })?;
                    saw_text = true;
                    continue;
                }
                if p.at_word("on") {
                    p.parse_on()?;
                    continue;
                }
                p.error("expected `text = \"...\"`, `on pick { ... }` or '}' in a new option");
                return Err(());
            }
            if !saw_text {
                p.error_at(open, "a new option needs its text: `text = \"...\"`");
                return Err(());
            }
            Ok(())
        })
    }

    /// `new` item body: record fields plus `on`/`every` handlers, ending at the closing `}`.
    fn parse_record_body(&mut self) -> PResult {
        loop {
            self.skip_newlines();
            if self.at(SyntaxKind::COMMA) {
                self.bump();
                continue;
            }
            if self.at(SyntaxKind::R_BRACE) {
                self.bump();
                return Ok(());
            }
            if self.at(SyntaxKind::EOF) {
                self.error("this `{` is never closed");
                return Err(());
            }
            if self.at_word("on") {
                self.node(SyntaxKind::RECORD_HANDLER, |p| p.parse_on())?;
                continue;
            }
            if self.at_word("every") {
                self.node(SyntaxKind::RECORD_HANDLER, |p| p.parse_every_item())?;
                continue;
            }
            self.node(SyntaxKind::RECORD_FIELD, |p| {
                p.ident("a field name")?;
                if p.at(SyntaxKind::EQ) {
                    p.bump();
                }
                p.record_value()
            })?;
        }
    }

    fn record_value(&mut self) -> PResult {
        if self.at(SyntaxKind::L_BRACE) {
            self.parse_record_literal()
        } else if self.at(SyntaxKind::L_BRACKET) {
            self.parse_record_list()
        } else {
            self.parse_expr()
        }
    }

    fn parse_record_literal(&mut self) -> PResult {
        if self.descend().is_err() {
            return Err(());
        }
        let r = self.parse_record_literal_inner();
        self.ascend();
        r
    }

    fn parse_record_literal_inner(&mut self) -> PResult {
        self.node(SyntaxKind::RECORD, |p| {
            p.expect(SyntaxKind::L_BRACE, "'{'")?;
            loop {
                p.skip_newlines();
                if p.at(SyntaxKind::COMMA) {
                    p.bump();
                    continue;
                }
                if p.at(SyntaxKind::R_BRACE) {
                    p.bump();
                    break;
                }
                if p.at(SyntaxKind::EOF) {
                    p.error("this `{` is never closed");
                    return Err(());
                }
                p.node(SyntaxKind::RECORD_FIELD, |p| {
                    p.ident("a field name")?;
                    if p.at(SyntaxKind::EQ) {
                        p.bump();
                    }
                    p.record_value()
                })?;
            }
            Ok(())
        })
    }

    fn parse_record_list(&mut self) -> PResult {
        if self.descend().is_err() {
            return Err(());
        }
        let r = self.parse_record_list_inner();
        self.ascend();
        r
    }

    fn parse_record_list_inner(&mut self) -> PResult {
        self.node(SyntaxKind::LIST, |p| {
            p.expect(SyntaxKind::L_BRACKET, "'['")?;
            loop {
                p.skip_newlines();
                if p.at(SyntaxKind::R_BRACKET) {
                    p.bump();
                    break;
                }
                if p.at(SyntaxKind::EOF) {
                    p.error("this `[` is never closed");
                    return Err(());
                }
                p.record_list_item()?;
                p.skip_newlines();
                if p.at(SyntaxKind::COMMA) {
                    p.bump();
                    continue;
                }
                if p.at(SyntaxKind::R_BRACKET) {
                    p.bump();
                    break;
                }
                p.error("expected ',' or ']' in a record field's list");
                return Err(());
            }
            Ok(())
        })
    }

    fn record_list_item(&mut self) -> PResult {
        if self.at_word("rest") {
            let here_line = self.tokens[self.peek_index()].line;
            let next = self.nth_index(1);
            let next_kind = self.tokens[next].kind;
            let next_line = self.tokens[next].line;
            let starts_value = matches!(
                next_kind,
                SyntaxKind::NUMBER
                    | SyntaxKind::PERCENT
                    | SyntaxKind::RATE
                    | SyntaxKind::DURATION
                    | SyntaxKind::COLOR
                    | SyntaxKind::STRING
                    | SyntaxKind::WORD
                    | SyntaxKind::MINUS
                    | SyntaxKind::L_PAREN
                    | SyntaxKind::L_BRACKET
            );
            if starts_value && next_line == here_line {
                // `rest 123`: the kit layout's flag-with-value pair.
                return self.node(SyntaxKind::CALL, |p| {
                    p.bump(); // rest
                    p.node(SyntaxKind::ARG_LIST, |p| {
                        p.node(SyntaxKind::ARG, |p| p.record_value())?;
                        Ok(())
                    })
                });
            }
        }
        self.record_value()
    }

    fn parse_migrate(&mut self) -> PResult {
        self.node(SyntaxKind::MIGRATE, |p| {
            p.bump(); // migrate
            if !p.at_word("to") {
                p.error("expected `to N` after `migrate`: `migrate to 2 { ... }`");
                return Err(());
            }
            p.bump();
            if !p.at(SyntaxKind::NUMBER) {
                p.error("the save version is a whole number from 1: `migrate to 2 { ... }`");
                return Err(());
            }
            p.bump();
            p.parse_block()?;
            p.error("`migrate` is not built yet: it waits for the old-save experiment");
            Err(())
        })
    }

    // ---------------------------------------------------------------- blocks and statements

    fn parse_block(&mut self) -> PResult {
        if self.descend().is_err() {
            return Err(());
        }
        let r = self.node(SyntaxKind::BLOCK, |p| {
            p.expect(SyntaxKind::L_BRACE, "'{'")?;
            loop {
                p.skip_newlines();
                if p.at(SyntaxKind::R_BRACE) {
                    p.bump();
                    break;
                }
                if p.at(SyntaxKind::EOF) {
                    p.error("this `{` is never closed: expected '}'");
                    return Err(());
                }
                let cp = p.builder.checkpoint();
                let diag_before = p.diagnostics.len();
                if p.parse_stmt().is_err() {
                    if p.diagnostics.len() == diag_before {
                        p.error("could not parse this statement");
                    }
                    p.wrap_error(cp);
                }
            }
            Ok(())
        });
        self.ascend();
        r
    }

    fn parse_stmt(&mut self) -> PResult {
        if self.at(SyntaxKind::WORD) {
            let word = self.peek_text();
            match word {
                "var" if !self.next_is_place_op() && self.nth_is(1, SyntaxKind::WORD) => {
                    self.error("`var` declares a stored variable at the top of a file, not inside a block; write `let name = ...` or move the `var` to the top level");
                    return Err(());
                }
                "let" => return self.parse_let_stmt(),
                "if" => return self.parse_if_stmt(),
                "after" if !self.next_is_place_op() => {
                    return self.node(SyntaxKind::STMT_AFTER, |p| {
                        let start = p.peek_index();
                        p.bump(); // after
                        p.parse_expr()?;
                        if p.at_word("as") {
                            p.bump();
                            let name_idx = p.peek_index();
                            p.ident("a name for this `after`")?;
                            p.error_at(
                                start,
                                format!(
                                    "`after ... as {}` is the old spelling: keep the handle in a `flow` variable instead",
                                    p.tokens[name_idx].text(p.src)
                                ),
                            );
                            return Err(());
                        }
                        p.parse_block()
                    });
                }
                "wait" if !self.next_is_place_op() => return self.parse_wait_stmt(),
                "start" if self.path_then_paren(1) => {
                    return self.node(SyntaxKind::STMT_START, |p| {
                        p.bump(); // start
                        p.parse_path_node()?;
                        p.parse_call_args()
                    });
                }
                "emit" if self.path_then_paren(1) => {
                    return self.node(SyntaxKind::STMT_EMIT, |p| {
                        p.bump(); // emit
                        p.parse_path_node()?;
                        p.parse_call_args()
                    });
                }
                "cancel" if !self.next_is_place_op() => {
                    self.error("`cancel NAME` is the old spelling: call `NAME.cancel()` on the flow handle");
                    return Err(());
                }
                "ms" if self.nth_is(1, SyntaxKind::L_BRACE) => return self.parse_ms_block(),
                "for" => return self.parse_for_stmt(),
                "while" => return self.parse_while_stmt(),
                "attempt" if self.nth_is(1, SyntaxKind::L_BRACE) => return self.parse_attempt_stmt(),
                "require" if !self.next_is_place_op() => {
                    return self.node(SyntaxKind::STMT_REQUIRE, |p| {
                        p.bump();
                        p.parse_expr()
                    });
                }
                "break" | "continue" if !self.next_is_place_op() => {
                    let kind = if word == "break" { SyntaxKind::STMT_BREAK } else { SyntaxKind::STMT_CONTINUE };
                    return self.node(kind, |p| {
                        p.bump();
                        Ok(())
                    });
                }
                "return" => {
                    return self.node(SyntaxKind::STMT_RETURN, |p| {
                        p.bump(); // return
                        if !matches!(
                            p.peek_kind(),
                            SyntaxKind::NEWLINE | SyntaxKind::R_BRACE | SyntaxKind::EOF
                        ) {
                            p.parse_expr()?;
                        }
                        Ok(())
                    });
                }
                _ => {}
            }
        }
        self.parse_place_stmt()
    }

    fn parse_let_stmt(&mut self) -> PResult {
        self.node(SyntaxKind::STMT_LET, |p| {
            p.bump(); // let
            if p.at(SyntaxKind::L_PAREN) {
                p.bump();
                loop {
                    p.ident("a name")?;
                    if p.at(SyntaxKind::COMMA) {
                        p.bump();
                    } else {
                        break;
                    }
                }
                p.expect(SyntaxKind::R_PAREN, "')' after the names")?;
                p.expect(SyntaxKind::EQ, "'='")?;
                return p.parse_expr();
            }
            p.ident("a name")?;
            if p.at(SyntaxKind::COLON) {
                p.bump();
                p.parse_type()?;
                if p.at(SyntaxKind::EQ) {
                    p.bump();
                    if p.at(SyntaxKind::L_BRACKET) {
                        return p.parse_bracket_list();
                    }
                    p.parse_expr()?;
                }
                return Ok(());
            }
            p.expect(SyntaxKind::EQ, "'='")?;
            p.parse_expr()
        })
    }

    /// `[a, b]`: list literal allowed in a typed local list's initializer.
    fn parse_bracket_list(&mut self) -> PResult {
        self.node(SyntaxKind::LIST, |p| {
            p.expect(SyntaxKind::L_BRACKET, "'['")?;
            if !p.at(SyntaxKind::R_BRACKET) {
                loop {
                    p.parse_expr()?;
                    if !p.at(SyntaxKind::COMMA) {
                        break;
                    }
                    p.bump();
                }
            }
            p.expect(SyntaxKind::R_BRACKET, "']' after the list's starting elements")
        })
    }

    fn parse_if_stmt(&mut self) -> PResult {
        self.node(SyntaxKind::STMT_IF, |p| {
            p.bump(); // if
            p.parse_expr()?;
            p.parse_block()?;
            p.skip_newlines();
            if p.at_word("else") {
                p.bump();
                if p.at_word("if") {
                    if p.descend().is_err() {
                        return Err(());
                    }
                    let r = p.parse_if_stmt();
                    p.ascend();
                    r?;
                } else {
                    p.parse_block()?;
                }
            }
            Ok(())
        })
    }

    fn parse_wait_stmt(&mut self) -> PResult {
        self.node(SyntaxKind::STMT_WAIT, |p| {
            p.bump(); // wait
            if p.at_word("until") {
                p.bump();
                return p.parse_expr();
            }
            if p.path_then_paren(0) {
                p.parse_path_node()?;
                p.parse_call_args()?;
                if p.at_word("when") {
                    p.bump();
                    p.parse_expr()?;
                }
                return Ok(());
            }
            if matches!(p.peek_kind(), SyntaxKind::NEWLINE | SyntaxKind::R_BRACE | SyntaxKind::EOF) {
                p.error("expected what to wait for: `wait 2 seconds`, `wait until c`, `wait f()` or `wait event(x) when c`");
                return Err(());
            }
            p.parse_expr()
        })
    }

    fn parse_ms_block(&mut self) -> PResult {
        if self.descend().is_err() {
            return Err(());
        }
        let r = self.node(SyntaxKind::MS_BLOCK, |p| {
            p.bump(); // ms
            p.expect(SyntaxKind::L_BRACE, "'{' after `ms`")?;
            loop {
                p.skip_newlines();
                if p.at(SyntaxKind::R_BRACE) {
                    p.bump();
                    break;
                }
                if p.at(SyntaxKind::EOF) {
                    p.error("this `ms {` is never closed: expected '}'");
                    return Err(());
                }
                let cp = p.builder.checkpoint();
                let diag_before = p.diagnostics.len();
                if p.parse_ms_op().is_err() {
                    if p.diagnostics.len() == diag_before {
                        p.error("could not parse this `ms` operation");
                    }
                    p.wrap_error(cp);
                }
            }
            Ok(())
        });
        self.ascend();
        r
    }

    fn parse_ms_op(&mut self) -> PResult {
        self.node(SyntaxKind::MS_OP, |p| {
            let tuple = p.at(SyntaxKind::L_PAREN);
            if tuple {
                p.bump();
            }
            p.ident("an operation name")?;
            while p.at(SyntaxKind::PIPE) {
                p.bump();
                p.ident("an operation name after '|'")?;
            }
            if p.at(SyntaxKind::DOT) {
                p.error("an `ms { }` operation is a kit name, not a dotted path");
                return Err(());
            }
            if tuple {
                if p.at(SyntaxKind::R_PAREN) {
                    p.bump();
                    return Ok(());
                }
                p.expect(SyntaxKind::COMMA, "',' after the operation name")?;
                loop {
                    p.skip_newlines();
                    if p.at(SyntaxKind::R_PAREN) {
                        p.bump();
                        break;
                    }
                    p.parse_ms_arg()?;
                    p.skip_newlines();
                    if p.at(SyntaxKind::COMMA) {
                        p.bump();
                        continue;
                    }
                    if p.at(SyntaxKind::R_PAREN) {
                        p.bump();
                        break;
                    }
                    p.error("expected ',' or ')' after an `ms { }` argument");
                    return Err(());
                }
            } else {
                p.expect(SyntaxKind::L_PAREN, "'(' after the operation name")?;
                loop {
                    p.skip_newlines();
                    if p.at(SyntaxKind::R_PAREN) {
                        p.bump();
                        break;
                    }
                    p.parse_ms_arg()?;
                    p.skip_newlines();
                    if p.at(SyntaxKind::COMMA) {
                        p.bump();
                        continue;
                    }
                    if p.at(SyntaxKind::R_PAREN) {
                        p.bump();
                        break;
                    }
                    p.error("expected ',' or ')' after an `ms { }` argument");
                    return Err(());
                }
            }
            Ok(())
        })
    }

    fn parse_ms_arg(&mut self) -> PResult {
        self.node(SyntaxKind::MS_ARG, |p| {
            if p.at(SyntaxKind::COLON) {
                p.bump();
                return p.ident("a local name after ':'");
            }
            if p.at(SyntaxKind::DOLLAR) {
                let dollar_idx = p.peek_index();
                let next_idx = p.next_sig_index(dollar_idx + 1);
                let adjacent = p.tokens[next_idx].kind == SyntaxKind::WORD
                    && p.tokens[next_idx].start == p.tokens[dollar_idx].end;
                if !adjacent {
                    p.error("expected a name written directly after '$'");
                    return Err(());
                }
                p.bump(); // '$'
                p.bump(); // name
                return Ok(());
            }
            p.parse_expr()
        })
    }

    fn parse_for_stmt(&mut self) -> PResult {
        self.node(SyntaxKind::STMT_FOR, |p| {
            p.bump(); // for
            p.ident("a name")?;
            if !p.at_word("in") {
                p.error("expected 'in'");
                return Err(());
            }
            p.bump();
            let cp = p.builder.checkpoint();
            p.parse_expr()?;
            if p.at(SyntaxKind::DOTDOT) {
                p.start_node_at(cp, SyntaxKind::RANGE);
                p.bump();
                if let Err(e) = p.parse_expr() {
                    p.finish_node();
                    return Err(e);
                }
                p.finish_node();
            }
            if p.at_word("where") {
                p.bump();
                p.parse_expr()?;
            }
            p.parse_block()
        })
    }

    fn parse_while_stmt(&mut self) -> PResult {
        self.node(SyntaxKind::STMT_WHILE, |p| {
            p.bump(); // while
            p.parse_expr()?;
            if p.at_word("max") {
                p.bump();
                p.parse_expr()?;
            }
            p.parse_block()
        })
    }

    fn parse_attempt_stmt(&mut self) -> PResult {
        self.node(SyntaxKind::STMT_ATTEMPT, |p| {
            p.bump(); // attempt
            p.parse_block()?;
            loop {
                // Peek past newlines without consuming them unless `else` follows.
                let mut n = 0usize;
                while p.nth_is(n, SyntaxKind::NEWLINE) {
                    n += 1;
                }
                if !p.nth_word_eq(n, "else") {
                    break;
                }
                p.skip_newlines();
                p.bump(); // else
                if p.at_word("attempt") {
                    p.bump();
                    p.parse_block()?;
                    continue;
                }
                if p.at_word("if") || p.at_word("elif") {
                    p.error("`else if` cannot follow an `attempt` block; write `else attempt { ... }` with `require` inside");
                    return Err(());
                }
                p.parse_block()?;
                break;
            }
            Ok(())
        })
    }

    fn parse_place_stmt(&mut self) -> PResult {
        let cp = self.builder.checkpoint();
        self.parse_path_node()?;
        let mut has_index = false;
        if self.at(SyntaxKind::L_BRACKET) {
            // Wrap the path already emitted together with the index in an INDEX node.
            let index_cp = cp;
            self.start_node_at(index_cp, SyntaxKind::INDEX);
            self.bump(); // '['
            if let Err(e) = self.parse_expr() {
                self.finish_node();
                return Err(e);
            }
            if let Err(e) = self.expect(SyntaxKind::R_BRACKET, "']'") {
                self.finish_node();
                return Err(e);
            }
            self.finish_node();
            has_index = true;
            while self.at(SyntaxKind::DOT) {
                self.bump();
                self.ident("a name after '.'")?;
            }
        }
        let op = match self.peek_kind() {
            SyntaxKind::EQ
            | SyntaxKind::PLUS_EQ
            | SyntaxKind::MINUS_EQ
            | SyntaxKind::STAR_EQ
            | SyntaxKind::SLASH_EQ
            | SyntaxKind::PERCENT_EQ => true,
            _ => false,
        };
        if op {
            let kind = if has_index { SyntaxKind::STMT_SET_INDEX } else { SyntaxKind::STMT_ASSIGN };
            self.start_node_at(cp, kind);
            self.bump(); // assignment operator
            if let Err(e) = self.parse_expr() {
                self.finish_node();
                return Err(e);
            }
            self.finish_node();
            return Ok(());
        }
        if has_index {
            self.error("expected '=', '+=', '-=', '*=' or '/=' after the element");
            return Err(());
        }
        if self.at(SyntaxKind::L_PAREN) {
            self.start_node_at(cp, SyntaxKind::STMT_CALL);
            if let Err(e) = self.parse_call_args() {
                self.finish_node();
                return Err(e);
            }
            self.finish_node();
            return Ok(());
        }
        self.error("expected '=', '+=', '-=', '*=', '/=' or '(' after this name");
        Err(())
    }

    // ---------------------------------------------------------------- expressions

    fn parse_expr(&mut self) -> PResult {
        self.descend()?;
        let r = self.parse_or_level();
        self.ascend();
        r
    }

    fn parse_or_level(&mut self) -> PResult {
        let cp = self.builder.checkpoint();
        self.parse_and_level()?;
        let mut open = false;
        while self.at_word("or") {
            if !open {
                self.start_node_at(cp, SyntaxKind::BINARY);
                open = true;
            }
            self.bump();
            self.skip_newlines();
            if let Err(e) = self.parse_and_level() {
                self.finish_node();
                return Err(e);
            }
        }
        if open {
            self.finish_node();
        }
        Ok(())
    }

    fn parse_and_level(&mut self) -> PResult {
        let cp = self.builder.checkpoint();
        self.parse_not_level()?;
        let mut open = false;
        while self.at_word("and") {
            if !open {
                self.start_node_at(cp, SyntaxKind::BINARY);
                open = true;
            }
            self.bump();
            self.skip_newlines();
            if let Err(e) = self.parse_not_level() {
                self.finish_node();
                return Err(e);
            }
        }
        if open {
            self.finish_node();
        }
        Ok(())
    }

    fn parse_not_level(&mut self) -> PResult {
        if self.at_word("not") {
            return self.node(SyntaxKind::UNARY, |p| {
                p.bump();
                p.descend()?;
                let r = p.parse_not_level();
                p.ascend();
                r
            });
        }
        self.parse_cmp_level()
    }

    fn is_cmp_op(kind: SyntaxKind) -> bool {
        matches!(kind, SyntaxKind::EQEQ | SyntaxKind::NEQ | SyntaxKind::LT | SyntaxKind::LE | SyntaxKind::GT | SyntaxKind::GE)
    }

    fn parse_cmp_level(&mut self) -> PResult {
        let cp = self.builder.checkpoint();
        self.parse_bit_level()?;
        if Self::is_cmp_op(self.peek_kind()) {
            self.start_node_at(cp, SyntaxKind::BINARY);
            self.bump();
            self.skip_newlines();
            if let Err(e) = self.parse_bit_level() {
                self.finish_node();
                return Err(e);
            }
            if Self::is_cmp_op(self.peek_kind()) {
                self.error("comparisons do not chain: write `a < b and b < c`");
                self.finish_node();
                return Err(());
            }
            self.finish_node();
        }
        Ok(())
    }

    fn parse_bit_level(&mut self) -> PResult {
        let cp = self.builder.checkpoint();
        self.parse_add_level()?;
        let mut open = false;
        while matches!(
            self.peek_kind(),
            SyntaxKind::AMP | SyntaxKind::PIPE | SyntaxKind::CARET | SyntaxKind::SHL | SyntaxKind::SHR
        ) {
            if !open {
                self.start_node_at(cp, SyntaxKind::BINARY);
                open = true;
            }
            self.bump();
            self.skip_newlines();
            if let Err(e) = self.parse_add_level() {
                self.finish_node();
                return Err(e);
            }
        }
        if open {
            self.finish_node();
        }
        Ok(())
    }

    fn parse_add_level(&mut self) -> PResult {
        let cp = self.builder.checkpoint();
        self.parse_mul_level()?;
        let mut open = false;
        while matches!(self.peek_kind(), SyntaxKind::PLUS | SyntaxKind::MINUS) {
            if !open {
                self.start_node_at(cp, SyntaxKind::BINARY);
                open = true;
            }
            self.bump();
            self.skip_newlines();
            if let Err(e) = self.parse_mul_level() {
                self.finish_node();
                return Err(e);
            }
        }
        if open {
            self.finish_node();
        }
        Ok(())
    }

    fn parse_mul_level(&mut self) -> PResult {
        let cp = self.builder.checkpoint();
        self.parse_unary_level()?;
        let mut open = false;
        while matches!(self.peek_kind(), SyntaxKind::STAR | SyntaxKind::SLASH | SyntaxKind::REM) {
            if !open {
                self.start_node_at(cp, SyntaxKind::BINARY);
                open = true;
            }
            self.bump();
            self.skip_newlines();
            if let Err(e) = self.parse_unary_level() {
                self.finish_node();
                return Err(e);
            }
        }
        if open {
            self.finish_node();
        }
        Ok(())
    }

    fn parse_unary_level(&mut self) -> PResult {
        if self.at(SyntaxKind::MINUS) {
            return self.node(SyntaxKind::UNARY, |p| {
                p.bump();
                p.descend()?;
                let r = p.parse_unary_level();
                p.ascend();
                r
            });
        }
        let cp = self.builder.checkpoint();
        let is_path = self.parse_primary()?;
        if self.at(SyntaxKind::L_BRACKET) {
            self.start_node_at(cp, SyntaxKind::INDEX);
            self.bump();
            if let Err(e) = self.parse_expr() {
                self.finish_node();
                return Err(e);
            }
            if let Err(e) = self.expect(SyntaxKind::R_BRACKET, "']'") {
                self.finish_node();
                return Err(e);
            }
            self.finish_node();
        } else if self.at(SyntaxKind::L_PAREN) {
            if !is_path {
                self.error("only a name can be called, this is a value");
                return Err(());
            }
            self.start_node_at(cp, SyntaxKind::CALL);
            if let Err(e) = self.parse_call_args() {
                self.finish_node();
                return Err(e);
            }
            self.finish_node();
        }
        Ok(())
    }

    /// Parses a primary expression; returns true when the node it emitted is a `PATH` that may be
    /// called or indexed.
    fn parse_primary(&mut self) -> Result<bool, ()> {
        match self.peek_kind() {
            SyntaxKind::NUMBER
            | SyntaxKind::PERCENT
            | SyntaxKind::RATE
            | SyntaxKind::DURATION
            | SyntaxKind::COLOR => {
                self.node(SyntaxKind::LITERAL, |p| {
                    p.bump();
                    Ok(())
                })?;
                Ok(false)
            }
            SyntaxKind::STRING => {
                self.node(SyntaxKind::TEXT, |p| {
                    p.bump();
                    Ok(())
                })?;
                Ok(false)
            }
            SyntaxKind::WORD => {
                let word = self.peek_text();
                match word {
                    "true" | "false" => {
                        self.node(SyntaxKind::LITERAL, |p| {
                            p.bump();
                            Ok(())
                        })?;
                        Ok(false)
                    }
                    "start" if self.path_then_paren(1) => {
                        self.node(SyntaxKind::START_EXPR, |p| {
                            p.bump();
                            p.parse_path_node()?;
                            p.parse_call_args()
                        })?;
                        Ok(false)
                    }
                    "wait" if self.path_then_paren(1) => {
                        self.node(SyntaxKind::WAIT_EXPR, |p| {
                            p.bump();
                            p.parse_path_node()?;
                            p.parse_call_args()
                        })?;
                        Ok(false)
                    }
                    "after" if self.starts_after_expr() => {
                        self.node(SyntaxKind::AFTER_EXPR, |p| {
                            p.bump();
                            p.parse_expr()?;
                            p.parse_block()
                        })?;
                        Ok(false)
                    }
                    "fn" if self.nth_is(1, SyntaxKind::L_PAREN) => {
                        self.node(SyntaxKind::FN, |p| {
                            p.bump();
                            p.parse_signature()?;
                            p.parse_block()
                        })?;
                        // Core desugars an anonymous fn to a path, so it may be called in place.
                        Ok(true)
                    }
                    _ if Self::aggregate_takes_value(word) || matches!(word, "count" | "any" | "all") => {
                        if self.starts_aggregate(word) {
                            self.parse_aggregate(word)?;
                            return Ok(false);
                        }
                        self.parse_path_node()?;
                        Ok(true)
                    }
                    _ => {
                        self.parse_path_node()?;
                        Ok(true)
                    }
                }
            }
            SyntaxKind::L_PAREN => {
                self.parse_tuple_or_paren()?;
                Ok(false)
            }
            _ => {
                self.error("expected a value");
                Err(())
            }
        }
    }

    fn parse_path_node(&mut self) -> PResult {
        self.node(SyntaxKind::PATH, |p| {
            if p.at(SyntaxKind::WORD) {
                p.bump();
            } else {
                p.error("expected a name");
                return Err(());
            }
            while p.at(SyntaxKind::DOT) {
                p.bump();
                if p.at(SyntaxKind::NUMBER) {
                    p.bump();
                } else if p.at(SyntaxKind::WORD) {
                    p.bump();
                } else {
                    p.error("expected a name after '.'");
                    return Err(());
                }
            }
            Ok(())
        })
    }

    fn parse_call_args(&mut self) -> PResult {
        self.node(SyntaxKind::ARG_LIST, |p| {
            p.expect(SyntaxKind::L_PAREN, "'('")?;
            p.skip_newlines();
            if !p.at(SyntaxKind::R_PAREN) {
                loop {
                    p.node(SyntaxKind::ARG, |p| {
                        if p.at(SyntaxKind::WORD) && p.nth_is(1, SyntaxKind::EQ) {
                            p.bump(); // argument name
                            p.bump(); // '='
                        }
                        p.parse_expr()
                    })?;
                    p.skip_newlines();
                    if p.at(SyntaxKind::COMMA) {
                        p.bump();
                        p.skip_newlines();
                    } else {
                        break;
                    }
                }
            }
            p.expect(SyntaxKind::R_PAREN, "')' after the arguments")?;
            Ok(())
        })
    }

    fn parse_tuple_or_paren(&mut self) -> PResult {
        let cp = self.builder.checkpoint();
        self.bump(); // '('
        self.skip_newlines();
        if self.at(SyntaxKind::R_PAREN) {
            self.bump();
            self.start_node_at(cp, SyntaxKind::TUPLE);
            self.finish_node();
            return Ok(());
        }
        self.parse_expr()?;
        self.skip_newlines();
        if self.at(SyntaxKind::COMMA) {
            self.start_node_at(cp, SyntaxKind::TUPLE);
            while self.at(SyntaxKind::COMMA) {
                self.bump();
                self.skip_newlines();
                if let Err(e) = self.parse_expr() {
                    self.finish_node();
                    return Err(e);
                }
                self.skip_newlines();
            }
            if let Err(e) = self.expect(SyntaxKind::R_PAREN, "')' or ','") {
                self.finish_node();
                return Err(e);
            }
            self.finish_node();
        } else {
            self.start_node_at(cp, SyntaxKind::PAREN);
            if let Err(e) = self.expect(SyntaxKind::R_PAREN, "')'") {
                self.finish_node();
                return Err(e);
            }
            self.finish_node();
        }
        Ok(())
    }

    fn parse_aggregate(&mut self, word: &str) -> PResult {
        if self.descend().is_err() {
            return Err(());
        }
        let r = self.parse_aggregate_inner(word);
        self.ascend();
        r
    }

    fn parse_aggregate_inner(&mut self, word: &str) -> PResult {
        self.node(SyntaxKind::AGGREGATE, |p| {
            p.bump(); // aggregate word
            if Self::aggregate_takes_value(word) {
                p.parse_add_level()?;
                if !p.at_word("for") {
                    p.error(format!("expected 'for' after the value of `{word}`"));
                    return Err(());
                }
                p.bump();
            }
            p.ident("a name")?;
            if !p.at_word("in") {
                p.error(format!("expected 'in' after `{word} ...`"));
                return Err(());
            }
            p.bump();
            let cp = p.builder.checkpoint();
            p.parse_bit_level()?;
            if p.at(SyntaxKind::DOTDOT) {
                p.start_node_at(cp, SyntaxKind::RANGE);
                p.bump();
                p.parse_bit_level()?;
                p.finish_node();
            }
            if p.at_word("where") {
                p.bump();
                p.parse_expr()?;
            }
            Ok(())
        })
    }
}
