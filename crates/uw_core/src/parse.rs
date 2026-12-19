//! Parser of the UW core language v0 (docs/dil/CORE-v0.md §3): tokens → [`ast::File`].
//!
//! Statements have no terminator, so the line breaks the lexer keeps decide where a statement or an item
//! ends (`return` takes a value only on its own line). Errors are collected per file: a broken item is
//! reported and skipped, so one file can show several messages.

use std::collections::BTreeMap;

use crate::Error;
use crate::ast::{
    self, AggKind, AssignOp, BinOp, Block, Call, ClassField, Expr, Ident, Item, MsArg, MsOp, Path,
    Span, Stmt, TextPart, VarDecl, Wait,
};
use crate::lex::{Tok, Token, lex_from};
use crate::ty::record_milli;

/// Parses one core file. `feature` is the file's feature name (`main` for `main.uw`), `file` the path used
/// in messages. `Err` carries every error found, in source order.
pub fn parse(feature: &str, file: &str, text: &str) -> Result<ast::File, Vec<Error>> {
    let (toks, errors, warnings) = crate::lex::lex(file, text);
    let mut p = Parser {
        file,
        src: text,
        toks,
        pos: 0,
        errors,
        warnings,
        imports: Vec::new(),
        depth: 0,
        anon_fns: Vec::new(),
        anon_next: 0,
        ct_consts: BTreeMap::new(),
    };
    let mut items = p.file();
    // Anonymous `fn(…) { … }` literals desugared to synthetic named functions ride at the
    // end of the file's items (parse order among themselves preserved).
    items.extend(std::mem::take(&mut p.anon_fns));
    let imports = std::mem::take(&mut p.imports);
    let mut bindings = BTreeMap::new();
    for import in &imports {
        if let (Some(bound), Some(last)) = (import.bound_name(), import.path.parts.last()) {
            bindings.insert(bound.to_string(), last.text.clone());
        }
    }
    let mut warnings: Vec<Error> = std::mem::take(&mut p.warnings)
        .into_iter()
        .map(|w| Error {
            file: feature.to_string(),
            ..w
        })
        .collect();
    if p.errors.is_empty() {
        check_shadowed_imports(feature, &items, &bindings, &mut warnings);
        warn_unused_private_names(feature, &items, &p.toks, &mut warnings);
        Ok(ast::File {
            feature: feature.to_string(),
            module: feature.to_string(),
            items,
            imports,
            bindings,
            path: file.to_string(),
            source: text.to_string(),
            warnings,
        })
    } else {
        Err(p.errors)
    }
}

/// One function parameter or local that hides an import's bound name (the `as` name, or the
/// path's last part) makes `name.x` ambiguous: it could be a field of the local or a name in
/// the imported file. Warn at the declaration, naming it as the parameter or local variable.
fn check_shadowed_imports(
    feature: &str,
    items: &[Item],
    bindings: &BTreeMap<String, String>,
    warnings: &mut Vec<Error>,
) {
    if bindings.is_empty() {
        return;
    }
    let mut walker = ShadowWalker { feature, bindings, warnings };
    for item in items {
        if let Item::Fn { params, body, .. } = item {
            for param in params {
                walker.check(param, true);
            }
            walker.block(body);
        }
    }
}

/// A top-level name starting with `_` is private to its file (DIL_V1 §9, K12). When the file
/// itself never mentions it besides its declaration, the declaration can do nothing: say so.
fn warn_unused_private_names(
    feature: &str,
    items: &[Item],
    toks: &[Token],
    warnings: &mut Vec<Error>,
) {
    let mut decls: BTreeMap<String, (Span, Vec<(usize, usize)>)> = BTreeMap::new();
    let mut add = |ident: &Ident| {
        // synthetic anonymous functions (`__anon0`, generated for `fn(…) { … }` literals) are
        // called through their value, never by name: they are not user-written top-level names.
        if !ident.text.starts_with('_') || ident.text.starts_with("__anon") {
            return;
        }
        let entry = decls.entry(ident.text.clone()).or_insert((ident.span, Vec::new()));
        entry.1.push((ident.span.start, ident.span.end));
    };
    for item in items {
        match item {
            Item::Const { name, .. }
            | Item::Var(VarDecl { name, .. })
            | Item::Fn { name, .. }
            | Item::Event { name, .. }
            | Item::Menu { name, .. }
            | Item::Screen { name, .. }
            | Item::Class { name, .. } => add(name),
            _ => {}
        }
    }
    for (name, (span, decl_spans)) in decls {
        let used = toks.iter().any(|token| {
            matches!(&token.tok, Tok::Word(word) if word == &name)
                && !decl_spans
                    .iter()
                    .any(|(start, end)| token.span.start == *start && token.span.end == *end)
        });
        if !used {
            warnings.push(Error {
                code: "",
                file: feature.to_string(),
                line: span.line,
                message: format!("`{name}` is never used"),
                span: Some((span.start, span.end)),
            });
        }
    }
}

struct ShadowWalker<'a> {
    feature: &'a str,
    bindings: &'a BTreeMap<String, String>,
    warnings: &'a mut Vec<Error>,
}

impl ShadowWalker<'_> {
    fn check(&mut self, ident: &Ident, parameter: bool) {
        if !self.bindings.contains_key(ident.text.as_str()) {
            return;
        }
        let role = if parameter { "the parameter" } else { "the local variable" };
        self.warnings.push(Error {
            code: "",
            file: self.feature.to_string(),
            line: ident.span.line,
            message: format!(
                "`{}` here is {role}, not the imported file; rename one, or import with `as`",
                ident.text
            ),
            span: Some((ident.span.start, ident.span.end)),
        });
    }

    fn block(&mut self, block: &Block) {
        for stmt in block {
            self.stmt(stmt);
        }
    }

    fn stmt(&mut self, stmt: &Stmt) {
        match stmt {
            Stmt::Let { name, value, .. } => {
                self.check(name, false);
                self.expr(value);
            }
            Stmt::LetTuple { names, value, .. } => {
                for name in names {
                    self.check(name, false);
                }
                self.expr(value);
            }
            Stmt::LetList { name, ty, init, .. } => {
                self.check(name, false);
                self.type_expr(ty);
                if let Some(init) = init {
                    self.expr(init);
                }
            }
            Stmt::Assign { value, .. } => self.expr(value),
            Stmt::SetIndex { index, value, .. } => {
                self.expr(index);
                self.expr(value);
            }
            Stmt::Call(call) => self.call(call),
            Stmt::If { cond, then, otherwise, .. } => {
                self.expr(cond);
                self.block(then);
                if let Some(otherwise) = otherwise {
                    self.block(otherwise);
                }
            }
            Stmt::For { var, iter, filter, body, .. } => {
                self.check(var, false);
                self.expr(iter);
                if let Some(filter) = filter {
                    self.expr(filter);
                }
                self.block(body);
            }
            Stmt::While { cond, max, body, .. } => {
                self.expr(cond);
                if let Some(max) = max {
                    self.expr(max);
                }
                self.block(body);
            }
            Stmt::Break { .. } | Stmt::Continue { .. } | Stmt::Cancel { .. } => {}
            Stmt::Return { value, .. } => {
                if let Some(value) = value {
                    self.expr(value);
                }
            }
            Stmt::After { delay, body, .. } => {
                self.expr(delay);
                self.block(body);
            }
            Stmt::Wait { what, .. } => match what {
                Wait::Time(expr) | Wait::Until(expr) => self.expr(expr),
                Wait::On { call, when } => {
                    self.call(call);
                    if let Some(when) = when {
                        self.expr(when);
                    }
                }
            },
            Stmt::Start { call, .. } | Stmt::Emit { call, .. } => self.call(call),
            Stmt::Ms { ops, .. } => {
                for op in ops {
                    for arg in &op.args {
                        if let MsArg::Expr(expr) = arg {
                            self.expr(expr);
                        }
                    }
                }
            }
            Stmt::Require { cond, .. } => self.expr(cond),
            Stmt::Attempt { arms, .. } => {
                for arm in arms {
                    self.block(arm);
                }
            }
        }
    }

    fn expr(&mut self, expr: &Expr) {
        match expr {
            Expr::Number { .. }
            | Expr::Percent { .. }
            | Expr::Rate { .. }
            | Expr::Duration { .. }
            | Expr::Color { .. }
            | Expr::Bool { .. }
            | Expr::Path(_) => {}
            Expr::Text { parts, .. } => {
                for part in parts {
                    if let TextPart::Expr(expr) = part {
                        self.expr(expr);
                    }
                }
            }
            Expr::Tuple { items, .. } => {
                for item in items {
                    self.expr(item);
                }
            }
            Expr::Record { fields, .. } => {
                for (_, value) in fields {
                    self.expr(value);
                }
            }
            Expr::Call(call) => self.call(call),
            Expr::Index { index, .. } => self.expr(index),
            Expr::Unary { expr, .. } => self.expr(expr),
            Expr::Binary { left, right, .. } => {
                self.expr(left);
                self.expr(right);
            }
            Expr::Aggregate { value, var, iter, filter, .. } => {
                self.check(var, false);
                if let Some(value) = value {
                    self.expr(value);
                }
                self.expr(iter);
                if let Some(filter) = filter {
                    self.expr(filter);
                }
            }
            Expr::Start { call, .. } | Expr::Wait { call, .. } => self.call(call),
            Expr::After { delay, body, .. } => {
                self.expr(delay);
                self.block(body);
            }
        }
    }

    fn call(&mut self, call: &Call) {
        for arg in &call.args {
            self.expr(arg);
        }
    }

    fn type_expr(&mut self, ty: &ast::TypeExpr) {
        if let Some(size) = &ty.size {
            self.expr(size);
        }
        if let Some(max) = &ty.max {
            self.expr(max);
        }
    }
}

fn join(a: Span, b: Span) -> Span {
    Span {
        start: a.start.min(b.start),
        end: a.end.max(b.end),
        line: a.line,
    }
}

fn binary(op: BinOp, left: Expr, right: Expr) -> Expr {
    let span = join(left.span(), right.span());
    Expr::Binary {
        op,
        left: Box::new(left),
        right: Box::new(right),
        span,
    }
}

/// Words that close a value where an aggregate word may also be a plain name: `x = count otherwise …`,
/// `return count in …`. None of them can be the name or the value a fold starts with.
fn ends_value_word(word: &str) -> bool {
    matches!(
        word,
        "and" | "or" | "in" | "where" | "for" | "per" | "as" | "else" | "otherwise"
    )
}

/// Words that open a clause right after a value, so `count`/`any`/`all` before one of them name something
/// instead of folding: `while count max 10 { … }` (the condition is the variable `count`, `max` its cap) and
/// `every count when sneaking { … }` (the period is `count`, `when` its condition). `sum`/`min`/`max` still
/// fold such a word when a `for` follows on the line, because `sum max for i in …` may name its value `max`.
fn opens_clause(word: &str) -> bool {
    matches!(word, "max" | "when")
}

/// A written whole number in thousandths (`7` → 7000), or `None` when the expression is not that: a name, a
/// call, `-(…)`. `-7` is given as `-7000`, which is the whole number the engine means.
fn whole_number(expr: &Expr) -> Option<i64> {
    match expr {
        Expr::Number { milli, .. } if milli % 1000 == 0 => Some(*milli),
        Expr::Unary {
            neg: true,
            not: false,
            expr,
            ..
        } => match &**expr {
            Expr::Number { milli, .. } if milli % 1000 == 0 => Some(-milli),
            _ => None,
        },
        _ => None,
    }
}

fn describe(tok: &Tok) -> String {
    match tok {
        Tok::Word(w) => format!("'{w}'"),
        Tok::Num(milli) if milli % 1000 == 0 => format!("number {}", milli / 1000),
        Tok::Num(milli) => format!("number {}", record_milli(*milli)),
        Tok::Percent(value) => format!("'{value}%'"),
        Tok::Rate { milli, unit } => {
            let unit = match unit {
                ast::RateUnit::Second => "second",
                ast::RateUnit::Minute => "minute",
                ast::RateUnit::Hour => "hour",
            };
            format!("'{} per {unit}'", record_milli(*milli))
        }
        Tok::Duration { milli, unit } => format!("'{} {}'", record_milli(*milli), unit.word()),
        Tok::Color(rgb) => format!("color #{rgb:06X}"),
        Tok::Str { .. } => "a text".into(),
        Tok::LBrace => "'{'".into(),
        Tok::RBrace => "'}'".into(),
        Tok::LParen => "'('".into(),
        Tok::RParen => "')'".into(),
        Tok::Comma => "','".into(),
        Tok::Colon => "':'".into(),
        Tok::LBracket => "'['".into(),
        Tok::RBracket => "']'".into(),
        Tok::Dot => "'.'".into(),
        Tok::DotDot => "'..'".into(),
        Tok::Assign => "'='".into(),
        Tok::PlusAssign => "'+='".into(),
        Tok::MinusAssign => "'-='".into(),
        Tok::StarAssign => "'*='".into(),
        Tok::SlashAssign => "'/='".into(),
        Tok::EqEq => "'=='".into(),
        Tok::NotEq => "'!='".into(),
        Tok::Lt => "'<'".into(),
        Tok::Le => "'<='".into(),
        Tok::Gt => "'>'".into(),
        Tok::Ge => "'>='".into(),
        Tok::Plus => "'+'".into(),
        Tok::Minus => "'-'".into(),
        Tok::Star => "'*'".into(),
        Tok::Slash => "'/'".into(),
        Tok::Pipe => "'|'".into(),
        Tok::PercentAssign => "'%='".into(),
        Tok::Rem => "'%'".into(),
        Tok::Amp => "'&'".into(),
        Tok::Caret => "'^'".into(),
        Tok::Shl => "'<<'".into(),
        Tok::Shr => "'>>'".into(),
        Tok::Newline => "the end of the line".into(),
        Tok::Eof => "the end of the file".into(),
    }
}

const ITEM_LIST: &str = "an item (import, const, var, fn, on, event, while, every, screen, menu, extend, talk, reply, new, ui)";

/// What to write today for a word of an earlier draft (`[[old_word]]` in `kit-meta/core/words.toml`), at an item's
/// start (`item`) or in a type (`type`).
fn old_word(word: &str, at: &str) -> Option<&'static str> {
    #[derive(serde::Deserialize)]
    struct Old {
        name: String,
        at: String,
        r#use: String,
    }
    #[derive(serde::Deserialize)]
    struct Words {
        old_word: Vec<Old>,
    }
    static WORDS: std::sync::OnceLock<Vec<Old>> = std::sync::OnceLock::new();
    let words = WORDS.get_or_init(|| {
        let text = include_str!("../../../kit-meta/core/words.toml");
        toml::from_str::<Words>(text)
            .expect("the committed words.toml is valid")
            .old_word
    });
    words
        .iter()
        .find(|old| old.name == word && old.at == at)
        .map(|old| old.r#use.as_str())
}

struct Parser<'a> {
    file: &'a str,
    src: &'a str,
    toks: Vec<Token>,
    pos: usize,
    errors: Vec<Error>,
    /// `ast::File::warnings` (C2.5).
    warnings: Vec<Error>,
    /// `import` lines seen so far (`ast::File::imports`).
    imports: Vec<ast::Import>,
    /// How deep the parser currently is inside nested expressions *and* nested statement blocks
    /// together (see [`MAX_DEPTH`]): one shared budget, because the two nest inside each other
    /// (`if` blocks around a parenthesised condition, `after … { … }` around a call chain), and
    /// the stack holds the sum of both, not each alone.
    depth: usize,
    /// Anonymous `fn(…) { … }` literals desugared to synthetic `Item::Fn`s (`__anon<N>`),
    /// appended to the file's items after the file's own parse (see [`parse`]).
    anon_fns: Vec<Item>,
    /// The next anonymous-function number in this file (parse order, so minting is stable).
    anon_next: usize,
    /// Literal `const` values seen so far, for item-level compile-time `for` bounds/lists
    /// (`const N = 3; for i in 0..N { … }`).
    ct_consts: BTreeMap<String, CtVal>,
}

/// The deepest combined nesting (expression descent + block descent) the parser follows by
/// recursion. Past it the parser reports an error instead of recursing until the stack
/// overflows: a file the compiler cannot hold is refused, not crashed on.
///
/// Calibrated for a debug build on a 2 MiB thread (the test harness and worker threads):
/// measured there, parenthesised expressions overflowed the stack at ~76 levels and nested
/// `if` blocks at ~64 levels, so the old separate limits (80 expression / 64 block levels,
/// each reachable *while the other was also deep*) sat past the edge. One budget of 48 —
/// comfortably above anything written by hand (the regression tests nest 40 parentheses and
/// 20 blocks) — keeps even the worst composition (48 block levels with an expression inside
/// the deepest, and vice versa) well inside the stack; verified by tests on a spawned
/// 2 MiB thread, composed nesting included.
const MAX_DEPTH: usize = 48;

/// The longest binary-operator chain counted within one precedence-level loop invocation
/// (`a + b + …` in `add_expr`, `a and b and …` in `and_expr`, …), mirroring `uw_syntax`'s
/// `MAX_CHAIN_TERMS`. On its own this is *not* a bound on the built tree — see
/// [`MAX_EXPR_DEPTH`], which is: a legal chain inside the leftmost term of the next level's
/// chain composes past any per-invocation count.
const MAX_SPINE: usize = 512;

/// The deepest expression tree (root-to-leaf spine of `Binary`/`Unary`/`Call`/… wrappers,
/// a leaf is 0) the parser will build, tracked as the built tree's own depth by the
/// expression readers and refused past this bound *before* wrapping one level deeper, so
/// no tree deeper than the bound ever exists to be dropped or walked. A binary chain builds
/// its tree by looping, not recursing, so a recursion limit alone misses the composed
/// case: a 400-term chain inside each of ~40 parenthesis levels (`((((1*1*…)+1)+1)…`)
/// builds a ~16k-deep tree whose drop (and the lowering's walk of it) recurses off the
/// stack — the `uw_syntax` hole this mirrors. 1024 is two full [`MAX_SPINE`] chains on one
/// spine (one `*` chain as the first term of a `+` chain, which plain precedence already
/// allows), so no expression the per-level chain limit admits on a single spine is refused
/// here; what is refused is chains composed *through nesting* past that. Dropping a
/// 1024-deep tree was verified on a spawned 2 MiB thread (and the checker's walk of one
/// too). The lowering's walk is NOT 2 MiB-safe (measured on a 2 MiB debug thread it
/// overflows between depth 350 and 400 standing alone, and at far less composed inside
/// nested blocks), so the lowering and checker entries do not run on a default stack:
/// `lower_with`/`check_file_with` run their walks via `crate::run_on_big_stack` (64 MiB),
/// which a 1024-deep tree composed inside the deepest legal block nesting fits comfortably.
/// Shrinking this bound enough for a 2 MiB stack would refuse single chains well inside
/// what the language has always admitted (a 200-term `and` chain is in the regression
/// tests), so the bound stays and the entries carry the big stack instead.
const MAX_EXPR_DEPTH: usize = 1024;

impl<'a> Parser<'a> {
    // ------------------------------------------------------------ token stream

    fn peek(&self) -> &Token {
        &self.toks[self.pos]
    }

    fn bump(&mut self) -> Token {
        let t = self.toks[self.pos].clone();
        if self.pos + 1 < self.toks.len() {
            self.pos += 1;
        }
        t
    }

    fn at(&self, tok: &Tok) -> bool {
        &self.peek().tok == tok
    }

    fn at_word(&self, word: &str) -> bool {
        matches!(&self.peek().tok, Tok::Word(w) if w == word)
    }

    /// True when the token at the cursor cannot begin an expression: what follows `when` or
    /// `max` when the modder left the condition or count out. Lets the clause report what is
    /// missing and how to write it instead of the generic "expected a value".
    fn at_clause_end(&self) -> bool {
        matches!(
            self.peek().tok,
            Tok::Newline
                | Tok::LBrace
                | Tok::RBrace
                | Tok::RParen
                | Tok::RBracket
                | Tok::Comma
                | Tok::Eof
        )
    }

    /// True when the `after` at [`Parser::pos`] opens the value sugar `after <delay> { … }` (D4k,
    /// W7-9 spec): a duration-shaped delay follows — a literal duration (`after 3 days { … }`) or
    /// one bare name, a constant (`after DRILL_SPAN { … }`) — and a `{` block ends the delay.
    /// Anything else keeps `after` a plain name: a place operator next (`after = 3`, `after += 1`,
    /// `after(x)`, `after.x`, `after[0]`) or no block after the delay means no sugar, so a variable
    /// called `after` still reads and writes as one.
    fn starts_after_expr(&self) -> bool {
        if self.next_is_place_op() {
            return false;
        }
        let delay = self.toks.get(self.pos + 1).map(|t| &t.tok);
        let opens = matches!(self.toks.get(self.pos + 2).map(|t| &t.tok), Some(Tok::LBrace));
        match delay {
            Some(Tok::Duration { .. }) => opens,
            Some(Tok::Word(_)) => opens,
            _ => false,
        }
    }

    /// True when the token after this one continues a place (`after = 3`, `cancel(x)`, `after.x`, `break[0] = 1`).
    fn next_is_place_op(&self) -> bool {
        self.toks.get(self.pos + 1).is_some_and(|next| {
            matches!(
                next.tok,
                Tok::Assign
                    | Tok::PlusAssign
                    | Tok::MinusAssign
                    | Tok::StarAssign
                    | Tok::SlashAssign
                    | Tok::PercentAssign
                    | Tok::LParen
                    | Tok::LBracket
                    | Tok::Dot
            )
        })
    }

    fn skip_newlines(&mut self) {
        while self.peek().tok == Tok::Newline {
            self.bump();
        }
    }

    /// One level deeper into a nested expression; refused past the shared [`MAX_DEPTH`]
    /// budget (see the field). On refusal the level is handed back here, so a caller that
    /// propagates with `?` owes no `ascend`.
    fn descend(&mut self, span: Span) -> Result<(), ()> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            self.error(span, "this is nested too deeply: break it into smaller pieces, with a name or a function for the inner part");
            self.depth -= 1;
            return Err(());
        }
        Ok(())
    }

    fn ascend(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }

    /// One level deeper into nested statement blocks — the same shared [`MAX_DEPTH`] budget
    /// as expressions (see [`Parser::depth`]), with a block's own message.
    fn descend_block(&mut self, span: Span) -> Result<(), ()> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            self.error(span, "these blocks are nested too deeply: break the inner ones into a function of their own");
            self.depth -= 1;
            return Err(());
        }
        Ok(())
    }

    fn ascend_block(&mut self) {
        self.ascend();
    }

    /// The refusal for a built expression tree past [`MAX_EXPR_DEPTH`]: the next wrapper
    /// is never built, so the caller drops only trees the bound already holds.
    fn refuse_too_deep<T>(&mut self, span: Span) -> Result<T, ()> {
        self.error(span, "this is nested too deeply: break it into smaller pieces, with a name or a function for the inner part");
        Err(())
    }

    fn error(&mut self, span: Span, message: impl Into<String>) {
        self.errors.push(Error { code: "",
            file: self.file.to_string(),
            line: span.line,
            message: message.into(),
            span: Some((span.start, span.end)),
        });
    }

    /// Like [`error`](Self::error) with a catalog code (E4 old-word spellings).
    fn error_coded(&mut self, span: Span, message: impl Into<String>, code: &'static str) {
        self.errors.push(Error {
            code,
            file: self.file.to_string(),
            line: span.line,
            message: message.into(),
            span: Some((span.start, span.end)),
        });
    }

    /// A warning: the code builds, but part of it can never do anything (C2.5).
    fn warn(&mut self, span: Span, message: &str) {
        self.warnings.push(Error { code: "",
            file: self.file.to_string(),
            line: span.line,
            message: message.to_owned(),
            span: Some((span.start, span.end)),
        });
    }

    /// Reports `expected <what>, found <token>` at the current token.
    fn expected(&mut self, what: &str) -> Span {
        let t = self.peek().clone();
        let found = describe(&t.tok);
        self.error(t.span, format!("expected {what}, found {found}"));
        t.span
    }

    fn expect(&mut self, tok: Tok, what: &str) -> Result<Token, ()> {
        if self.at(&tok) {
            Ok(self.bump())
        } else {
            self.expected(what);
            Err(())
        }
    }

    fn ident(&mut self, what: &str) -> Result<Ident, ()> {
        let t = self.peek().clone();
        match t.tok {
            Tok::Word(text) => {
                self.bump();
                Ok(Ident { text, span: t.span })
            }
            _ => {
                self.expected(what);
                Err(())
            }
        }
    }

    /// `a.b.c`
    fn path(&mut self) -> Result<Path, ()> {
        let first = self.ident("a name")?;
        let start = first.span;
        let mut parts = vec![first];
        while self.at(&Tok::Dot) {
            self.bump();
            // `t.0`: one value of a tuple, by its place (DIL_V1 §4.5)
            if let Tok::Num(milli) = self.peek().tok {
                let t = self.bump();
                if milli % 1000 != 0 || milli < 0 {
                    self.error(
                        t.span,
                        "a value of a tuple is read by its place: `t.0`, `t.1`, …",
                    );
                    return Err(());
                }
                parts.push(Ident {
                    text: (milli / 1000).to_string(),
                    span: t.span,
                });
                continue;
            }
            parts.push(self.ident("a name after '.'")?);
        }
        let end = parts.last().map(|p| p.span).unwrap_or(start);
        Ok(Path {
            parts,
            span: join(start, end),
        })
    }

    /// Skips a broken item or statement: to the end of the line, past any braces it opened.
    fn recover(&mut self) {
        let mut depth = 0usize;
        loop {
            let tok = self.peek().tok.clone();
            match tok {
                Tok::Eof => return,
                Tok::LBrace => {
                    depth += 1;
                    self.bump();
                }
                Tok::RBrace => {
                    if depth == 0 {
                        return;
                    }
                    depth -= 1;
                    self.bump();
                }
                Tok::Newline => {
                    self.bump();
                    if depth == 0 {
                        return;
                    }
                }
                _ => {
                    self.bump();
                }
            }
        }
    }

    // ------------------------------------------------------------ file and items

    fn file(&mut self) -> Vec<Item> {
        let mut items = Vec::new();
        loop {
            self.skip_newlines();
            if self.at(&Tok::Eof) {
                return items;
            }
            if matches!(&self.peek().tok, Tok::Word(word) if word == "import") {
                self.import_line();
                continue;
            }
            // `class Camp max 16 { … }`: the class and its methods as plain functions (DIL_V1 §8, C3.1)
            // Item-level compile-time `for` (DIL_V1 §13, §12.1): `for i in 0..3 { new troop.guard_{i} … }`
            // expands to one copy of the body per constant value; the loop name is substituted in
            // record identity templates (`guard_{i}`) and field expressions/text (`"Guard {i}"`).
            if matches!(&self.peek().tok, Tok::Word(word) if word == "for") {
                match self.ct_for_item() {
                    Ok(inner) => items.extend(inner),
                    Err(()) => self.recover(),
                }
                continue;
            }
            if matches!(&self.peek().tok, Tok::Word(word) if word == "class")
                && matches!(
                    self.toks.get(self.pos + 1).map(|n| &n.tok),
                    Some(Tok::Word(_))
                )
            {
                match self.class_item() {
                    Ok(inner) => items.extend(inner),
                    Err(()) => self.recover(),
                }
                continue;
            }
            // `override script.x { … }`: a Native entry changed by its name (DIL_V1 §14)
            if matches!(&self.peek().tok, Tok::Word(word) if word == "override")
                && matches!(
                    self.toks.get(self.pos + 1).map(|n| &n.tok),
                    Some(Tok::Word(_))
                )
            {
                match self.override_item() {
                    Ok(inner) => items.extend(inner),
                    Err(()) => self.recover(),
                }
                continue;
            }
            // `when c { on …; every …; when … }`: a system that runs only while `c` holds (DIL_V1 §10, C2.1)
            if matches!(&self.peek().tok, Tok::Word(word) if word == "when") {
                match self.when_block() {
                    Ok(inner) => items.extend(inner),
                    Err(()) => self.recover(),
                }
                continue;
            }
            match self.item() {
                Ok(item) => {
                    if let Item::Const { name, value, live: false, .. } = &item {
                        if let Some(constant) = const_value(value) {
                            self.ct_consts.insert(name.text.clone(), constant);
                        }
                    }
                    items.push(item);
                }
                Err(()) => {
                    let before = self.pos;
                    self.recover();
                    // A `}` with no block open would leave the loop where it was.
                    if self.pos == before {
                        self.bump();
                    }
                }
            }
        }
    }

    /// One `import` line: `import a.b` or `import a.b as x`. A malformed line gives one
    /// English error and one help line, then skips the rest of the line.
    fn import_line(&mut self) {
        let keyword = self.bump();
        if !matches!(self.peek().tok, Tok::Word(_)) {
            self.error(
                keyword.span,
                "`import` needs a file path after it\n  write a dotted path like `import a.b` (the file `a/b.uw`), or `import a.b as x`",
            );
            self.recover();
            return;
        }
        let path = match self.path() {
            Ok(path) => path,
            Err(()) => {
                self.recover();
                return;
            }
        };
        let path_text = path
            .parts
            .iter()
            .map(|part| part.text.as_str())
            .collect::<Vec<_>>()
            .join(".");
        if self.at(&Tok::DotDot) {
            let dot = self.peek().span;
            let suggestion = match self.toks.get(self.pos + 1).map(|token| &token.tok) {
                Some(Tok::Word(next)) => format!("import {path_text}.{next}"),
                _ => format!("import {path_text}.b"),
            };
            self.error(
                join(path.span, dot),
                &format!(
                    "`import {path_text}..` is not a path: use one dot between names\n  write `{suggestion}` (or `{suggestion} as x`)"
                ),
            );
            self.recover();
            return;
        }
        // `import lib.building as mill`
        let mut alias = None;
        if self.at_word("as") {
            let as_tok = self.bump();
            let name = match self.peek().tok.clone() {
                Tok::Word(text) => {
                    let token = self.bump();
                    Ident { text, span: token.span }
                }
                _ => {
                    self.error(
                        join(path.span, as_tok.span),
                        &format!(
                            "`import {path_text} as` needs a name after `as`\n  write one short name, like `import {path_text} as x`"
                        ),
                    );
                    self.recover();
                    return;
                }
            };
            if matches!(self.peek().tok, Tok::Dot | Tok::DotDot) {
                let mut end = name.span.end;
                let mut index = self.pos;
                while let Some(token) = self.toks.get(index) {
                    if matches!(token.tok, Tok::Newline | Tok::Eof) {
                        break;
                    }
                    end = end.max(token.span.end);
                    index += 1;
                }
                let written = self
                    .src
                    .get(name.span.start..end)
                    .unwrap_or(name.text.as_str())
                    .trim();
                self.error(
                    Span { start: name.span.start, end, line: name.span.line },
                    &format!(
                        "the name after `as` must be one name, not a dotted path (`{written}`)\n  write one short name, like `import {path_text} as {}`",
                        name.text
                    ),
                );
                self.recover();
                return;
            }
            alias = Some(name);
        }
        if !matches!(self.peek().tok, Tok::Newline | Tok::Eof) {
            let found = self.peek().clone();
            let alias_text = alias
                .as_ref()
                .map(|name| format!(" as {}", name.text))
                .unwrap_or_default();
            self.error(
                found.span,
                &format!(
                    "unexpected {} after import on the same line\n  write one import per line, like `import {path_text}{alias_text}`",
                    describe(&found.tok)
                ),
            );
            self.recover();
            return;
        }
        let import = ast::Import { path, alias };
        if let Some(bound) = import.bound_ident() {
            let earlier_line = self
                .imports
                .iter()
                .find(|old| old.bound_name() == import.bound_name())
                .map(|old| {
                    old.bound_ident()
                        .map(|ident| ident.span.line)
                        .unwrap_or(old.path.span.line)
                });
            if let Some(earlier_line) = earlier_line {
                self.error(
                    bound.span,
                    &format!(
                        "`{}` already names another import (line {earlier_line}); add `as <another name>` to one of them",
                        bound.text
                    ),
                );
            }
        }
        self.imports.push(import);
    }

    fn item(&mut self) -> Result<Item, ()> {
        let t = self.peek().clone();
        if let Tok::Word(word) = &t.tok {
            match word.as_str() {
                "const" => return self.const_item(false),
                // A top-level `let` is a live name (core council S4): its expression is worked out again at every
                // read (`let gold = player.gold` is always the player's gold now). `live` keeps it apart from
                // `const` for C4.3's read-only / side-effect checks.
                "let" => return self.const_item(true),
                "var" => return self.var_item().map(Item::Var),
                "fn" => return self.fn_item(false),
                "inline" if matches!(self.toks.get(self.pos + 1).map(|n| &n.tok), Some(Tok::Word(w)) if w == "fn") =>
                {
                    self.bump();
                    return self.fn_item(true);
                }
                "on" => return self.on_item(),
                // `event NAME(…)`: only when a name and `(` follow, so a variable may still be called `event`
                "event" if self.path_then_paren(self.pos + 1) => return self.event_item(),
                "while" => return self.while_item(),
                "every" => return self.every_item(),
                "screen"
                    if matches!(
                        self.toks.get(self.pos + 1).map(|n| &n.tok),
                        Some(Tok::Word(_))
                    ) =>
                {
                    return self.screen_item();
                }
                "menu"
                    if matches!(
                        self.toks.get(self.pos + 1).map(|n| &n.tok),
                        Some(Tok::Word(_))
                    ) =>
                {
                    return self.menu_item();
                }
                "extend" => return self.extend_item(),
                "new"
                    if matches!(
                        self.toks.get(self.pos + 1).map(|n| &n.tok),
                        Some(Tok::Word(_))
                    ) =>
                {
                    // `new menu.<menu>.<option> …` (E4) is a placed menu option; every other `new`
                    // keeps the record form `new <kind> <id> like <record> { … }` — the dotted
                    // record spelling (`new menu.<id> like <record> { … }`, W7-3 K1) and its
                    // from-scratch form (`new menu.<id> { … }`, `like` optional) included, even
                    // for kind `menu`: the option branch is taken only with a third dotted
                    // segment (`menu.<m>.<o>`, `menu.<m>.option.<o>`), or when the token after
                    // the second segment is neither `like` nor `{` (a path with neither is read
                    // as an option path, and refused there when it is too short).
                    let tok_at = |at: usize| self.toks.get(at).map(|n| &n.tok);
                    let is_menu_option = matches!(tok_at(self.pos + 1), Some(Tok::Word(w)) if w == "menu")
                        && matches!(tok_at(self.pos + 2), Some(Tok::Dot))
                        && matches!(tok_at(self.pos + 3), Some(Tok::Word(_)))
                        && (matches!(tok_at(self.pos + 4), Some(Tok::Dot))
                            && matches!(tok_at(self.pos + 5), Some(Tok::Word(_)))
                            || (!matches!(tok_at(self.pos + 4), Some(Tok::Word(w)) if w == "like")
                                && !matches!(tok_at(self.pos + 4), Some(Tok::LBrace))));
                    return if is_menu_option {
                        self.new_menu_option_item()
                    } else {
                        self.new_record_item()
                    };
                }
                "talk" | "reply"
                    if matches!(
                        self.toks.get(self.pos + 1).map(|n| &n.tok),
                        Some(Tok::Word(_))
                    ) =>
                {
                    return self.talk_item();
                }
                "otherwise" => {
                    self.error(t.span, "`otherwise` has nothing to follow here: an item-level `while … otherwise { … }` is gone; write `every frame { if <condition> { … } else { … } }`");
                    return Err(());
                }
                "ui" if self
                    .toks
                    .get(self.pos + 1)
                    .is_some_and(|n| n.tok == Tok::Dot) =>
                {
                    return self.old_ui_item();
                }
                "migrate" => return self.migrate_item(),
                _ => {}
            }
            if let Some(today) = old_word(word, "item") {
                self.error_coded(
                    t.span,
                    format!("`{word}` is an old UW keyword and is no longer accepted here\nuse the current form: {today}"),
                    crate::error::E4_OLD_WORD,
                );
                return Err(());
            }
        }
        self.expected(ITEM_LIST);
        Err(())
    }

    /// `migrate to N { … }` (DIL_V1 §15) is read whole, then refused: it runs on an old save, and how an old save loads
    /// is not measured in game yet (ROADMAP B3.9, experiment S1).
    fn migrate_item(&mut self) -> Result<Item, ()> {
        let start = self.bump().span;
        if !self.at_word("to") {
            self.expected("`to N` after `migrate`: `migrate to 2 { … }`");
            return Err(());
        }
        self.bump();
        let version = self.bump();
        if !matches!(version.tok, Tok::Num(milli) if milli >= 1000 && milli % 1000 == 0) {
            self.error(
                version.span,
                "the save version is a whole number from 1: `migrate to 2 { … }`",
            );
            return Err(());
        }
        self.block()?;
        self.error(
            join(start, version.span),
            "`migrate` is not built yet: it waits for the old-save experiment (S1 in the roadmap)\n\
             help: a new `var` reads 0 in an old save, so test for that where you use it",
        );
        Err(())
    }

    /// A type's name; the spelling of an earlier draft (`int`) says today's.
    fn type_name(&mut self, what: &str) -> Result<Ident, ()> {
        let name = self.ident(what)?;
        if let Some(today) = old_word(&name.text, "type") {
            if name.text == "int" {
                // `int` has its own meaning (E0303: not a UW type), not the old-word family.
                self.error_coded(
                    name.span,
                    "'int' is not a UW type; every number is 'number'\nwrite 'number' instead of 'int'",
                    crate::error::E3_NOT_A_TYPE,
                );
            } else {
                self.error_coded(
                    name.span,
                    format!(
                        "`{}` is an old UW keyword and is no longer accepted here\nuse the current form: {today}",
                        name.text
                    ),
                    crate::error::E4_OLD_WORD,
                );
            }
            return Err(());
        }
        Ok(name)
    }

    /// `fn(T, …) (-> T | -> (T, …))?`: a function type, carried as the kind text
    /// `fn(T,…)->R` (the slice-0 skeleton encoding of docs/bilgi/fn-degeri-tasarimi.md §5.1).
    fn fn_type(&mut self) -> Result<Ident, ()> {
        let start = self.bump().span; // `fn`
        self.expect(Tok::LParen, "'(' after `fn`")?;
        let mut parts: Vec<String> = Vec::new();
        self.skip_newlines();
        if !self.at(&Tok::RParen) {
            loop {
                let mut t = self.type_name("a parameter type in the fn type (number, troop, …)")?.text;
                if t == "list" && self.at_word("of") {
                    self.bump();
                    let of = self.type_name("the kind of the list's elements after 'of'")?;
                    if of.text != "number" {
                        t = format!("list:{}", of.text);
                    }
                }
                parts.push(t);
                self.skip_newlines();
                if self.at(&Tok::Comma) {
                    self.bump();
                    self.skip_newlines();
                } else {
                    break;
                }
            }
        }
        let mut end = self.expect(Tok::RParen, "')' after the fn type's parameters")?.span;
        let mut text = format!("fn({})", parts.join(","));
        let arrow = self.at(&Tok::Minus)
            && matches!(self.toks.get(self.pos + 1).map(|t| &t.tok), Some(Tok::Gt));
        if arrow {
            self.bump();
            self.bump();
            if self.at(&Tok::LParen) {
                self.bump();
                let mut tuple: Vec<String> = Vec::new();
                loop {
                    tuple.push(self.type_name("a kind in the fn type's result tuple")?.text);
                    self.skip_newlines();
                    if self.at(&Tok::Comma) {
                        self.bump();
                        self.skip_newlines();
                    } else {
                        break;
                    }
                }
                end = self.expect(Tok::RParen, "')' after the fn type's result tuple")?.span;
                text += &format!("->({})", tuple.join(","));
            } else {
                let ret = self.type_name("the fn type's result type")?;
                end = ret.span;
                text += &format!("->{}", ret.text);
            }
        }
        Ok(Ident { text, span: join(start, end) })
    }

    /// `event NAME(a: kind, b)`: an event of the modder's own (DIL_V1 §10).
    fn event_item(&mut self) -> Result<Item, ()> {
        let start = self.bump().span;
        let name = self.ident("the event's name")?;
        let (params, param_kinds, defaults, ret_kind, ret_tuple, close) = self.fn_signature()?;
        if let Some(default) = defaults.iter().flatten().next() {
            self.error(
                default.span(),
                "an event's value has no default: every `emit` gives all of them",
            );
            return Err(());
        }
        if let Some(ret) = ret_kind.as_ref().or(ret_tuple.first()) {
            self.error(
                ret.span,
                "an event gives nothing back (any number of listeners may hear it): leave out `->`",
            );
            return Err(());
        }
        Ok(Item::Event {
            name,
            params,
            param_kinds,
            span: join(start, close),
        })
    }

    /// `on <event> (<bound>, …)? (when <cond>)? (max <n>)? { … }` (`max` also read before `when`, D5k-b)
    fn on_item(&mut self) -> Result<Item, ()> {
        let start = self.bump().span;
        let event = self.path()?;
        let mut bound = None;
        let mut bound_kind = None;
        let mut more = Vec::new();
        if self.at(&Tok::LParen) {
            self.bump();
            // `on tick()`: an event of the modder's own may give no value
            while !self.at(&Tok::RParen) {
                let name = self.ident("the bound object's name")?;
                let mut kind = None;
                if self.at(&Tok::Colon) {
                    self.bump();
                    kind = Some(self.ident("a kind after ':' (agent, item, …)")?);
                }
                if bound.is_none() {
                    (bound, bound_kind) = (Some(name), kind);
                } else {
                    more.push((name, kind));
                }
                if !self.at(&Tok::Comma) {
                    break;
                }
                self.bump();
            }
            self.expect(Tok::RParen, "')'")?;
        }
        // `max <n>`: how many copies of this listener may run at once (D5k-b, as on an `fn` flow); read on
        // either side of the `when`, so `on done(q) max 1 when q == 3 { … }` and `… when q == 3 max 1 { … }`
        // are the same listener. The count itself (whole, 1..=255) is checked while lowering, like an `fn`'s.
        let mut max = None;
        if self.at_word("max") {
            let at = self.bump().span;
            if self.at_clause_end() {
                self.error(
                    at,
                    "`max` on a listener needs a count after it\n  \
                     help: write how many copies may run at once, from 1 to 255, e.g. `max 2`; \
                     leave out `max` for 1",
                );
                return Err(());
            }
            max = Some(self.expr()?);
        }
        let mut when = None;
        if self.at_word("when") {
            let at = self.bump().span;
            if self.at_clause_end() {
                self.error(
                    at,
                    "`when` on a listener needs a condition after it\n  \
                     help: write what must hold, e.g. `when q == 3`; leave out `when` to hear every event",
                );
                return Err(());
            }
            when = Some(self.expr()?);
        }
        if self.at_word("max") {
            let at = self.peek().span;
            self.bump();
            if self.at_clause_end() {
                self.error(
                    at,
                    "`max` on a listener needs a count after it\n  \
                     help: write how many copies may run at once, from 1 to 255, e.g. `max 2`; \
                     leave out `max` for 1",
                );
                return Err(());
            }
            let second = self.expr()?;
            if max.is_some() {
                self.error(at, "`max` is written twice on this listener");
                return Err(());
            }
            max = Some(second);
        }
        let body = self.block()?;
        let end = body.last().map(stmt_span).unwrap_or(event.span);
        Ok(Item::On {
            event,
            bound,
            bound_kind,
            more,
            when,
            max,
            body,
            span: join(start, end),
        })
    }

    /// `screen NAME { (on EVENT (NAME)? { … })* }`: a presentation; its events are the kit's
    /// `ti_on_presentation_<event>` (load, run, event_state_change, mouse_press, mouse_enter_leave).
    fn screen_item(&mut self) -> Result<Item, ()> {
        let start = self.bump().span;
        let name = self.ident("the screen's name")?;
        self.expect(Tok::LBrace, "'{'")?;
        let mut handlers = Vec::new();
        let mut fields = Vec::new();
        loop {
            self.skip_newlines();
            if self.at(&Tok::RBrace) {
                break;
            }
            if !self.at_word("on")
                && self
                    .toks
                    .get(self.pos + 1)
                    .is_some_and(|n| n.tok == Tok::Assign)
            {
                let field = self.ident("a field name")?;
                self.bump();
                fields.push((field, self.expr()?));
                continue;
            }
            if !self.at_word("on") {
                self.expected("`on <event> { … }` or '}' (a screen holds its events)");
                return Err(());
            }
            let Item::On {
                event,
                bound,
                more,
                when,
                max,
                body,
                span,
                ..
            } = self.on_item()?
            else {
                return Err(());
            };
            if let Some(max) = max {
                self.error(
                    max.span(),
                    "a screen event takes no `max`: its block runs inside the presentation and cannot `wait`; \
                     start a flow from it instead (`start f()`), or hear an event of your own with `on <event>(…) max 1 { … }`",
                );
                return Err(());
            }
            if let Some((extra, _)) = more.first() {
                self.error(
                    extra.span,
                    "a screen event binds one name: its other values are `trigger.param_2` …",
                );
                return Err(());
            }
            if let Some(when) = when {
                self.error(
                    when.span(),
                    "a screen event takes no `when`: test inside its block",
                );
                return Err(());
            }
            handlers.push(ast::ScreenOn {
                event,
                bound,
                body,
                span,
            });
        }
        let close = self.expect(Tok::RBrace, "'}'")?;
        Ok(Item::Screen {
            name,
            fields,
            handlers,
            span: join(start, close.span),
        })
    }

    /// `menu NAME { field = expr | on enter { … } | option … }`
    fn menu_item(&mut self) -> Result<Item, ()> {
        let start = self.bump().span;
        let name = self.ident("the menu's name")?;
        self.expect(Tok::LBrace, "'{'")?;
        let (mut fields, mut handlers, mut options) = (Vec::new(), Vec::new(), Vec::new());
        loop {
            self.skip_newlines();
            if self.at(&Tok::RBrace) {
                break;
            }
            if self.at_word("option") {
                options.push(self.menu_option()?);
                continue;
            }
            if !self.at_word("on")
                && self
                    .toks
                    .get(self.pos + 1)
                    .is_some_and(|n| n.tok == Tok::Assign)
            {
                let field = self.ident("a field name")?;
                self.bump();
                fields.push((field, self.expr()?));
                continue;
            }
            if !self.at_word("on") {
                self.expected(
                    "`text = \"…\"`, `on enter { … }`, `option …` or '}' (what a menu holds)",
                );
                return Err(());
            }
            let Item::On {
                event,
                bound,
                when,
                max,
                body,
                span,
                ..
            } = self.on_item()?
            else {
                return Err(());
            };
            if let Some(max) = max {
                self.error(
                    max.span(),
                    "a menu event takes no `max`: its block runs inside the menu and cannot `wait`; \
                     start a flow from it instead (`start f()`), or hear an event of your own with `on <event>(…) max 1 { … }`",
                );
                return Err(());
            }
            if let Some(when) = when {
                self.error(
                    when.span(),
                    "a menu event takes no `when`: test inside its block",
                );
                return Err(());
            }
            handlers.push(ast::ScreenOn {
                event,
                bound,
                body,
                span,
            });
        }
        let close = self.expect(Tok::RBrace, "'}'")?;
        Ok(Item::Menu {
            name,
            fields,
            handlers,
            options,
            span: join(start, close.span),
        })
    }

    /// `extend <kind>.<name> { option … }`
    fn extend_item(&mut self) -> Result<Item, ()> {
        let start = self.bump().span;
        let target = self.path()?;
        self.expect(Tok::LBrace, "'{'")?;
        let mut options = Vec::new();
        loop {
            self.skip_newlines();
            if self.at(&Tok::RBrace) {
                break;
            }
            if !self.at_word("option") {
                self.expected("`option ID \"Text\" { … }` or '}'");
                return Err(());
            }
            options.push(self.menu_option()?);
        }
        let close = self.expect(Tok::RBrace, "'}'")?;
        Ok(Item::Extend {
            target,
            options,
            span: join(start, close.span),
        })
    }

    /// `new <kind> <id> like <record> { <field> = <expr> … }` (U6, ROADMAP C5.3): each written field is a
    /// name with a UW expression, one field per line. The kit-layout spelling `field value` (no `=`) is read
    /// as the same field, so files written in the layout `uw new --from native` produces keep parsing.
    /// The `new <kind>.<id>` spelling (C5.4 follow-up:
    /// `new mission_template.uw_match like town_center { … }`) is the same item: the `.` between the kind
    /// and the id is read and dropped, so the [`Item::NewRecord`] carries the very same `kind` and `id`
    /// idents as the undotted spelling and everything downstream (the record's generated name, e.g.
    /// `mst_uw_match` in `declare`) is identical whichever spelling was written.
    /// Reads a record id, including an identity template (`troop.guard_{i}`, DIL_V1 §3 path:
    /// `IDENT { "_" "{" expr "}" }`). The template text is kept in the [`Ident`] (`guard_{i}`) for the
    /// item-level `for` to fill in; a template left outside such a loop is refused by lowering with a
    /// message naming the item-level loop. A brace separated from the id by whitespace is the
    /// record body, as before.
    fn record_id_ident(&mut self, dotted: bool) -> Result<Ident, ()> {
        let first = self.ident(if dotted {
            "the new record's id after '.'"
        } else {
            "the new record's id"
        })?;
        let mut text = first.text.clone();
        let mut span = first.span;
        loop {
            let adjacent_brace = self.at(&Tok::LBrace)
                && self.peek().span.start == span.end
                && (text.ends_with('_') || text.contains('{'));
            if adjacent_brace {
                let open = self.peek().span;
                self.bump();
                let inner = match self.expr() {
                    Ok(expr) => expr,
                    Err(()) => {
                        self.error(open, "expected a value after `{` in an identity template (`guard_{i}`)");
                        return Err(());
                    }
                };
                let close = self.expect(Tok::RBrace, "'}' after this identity template value")?;
                let written = self
                    .src
                    .get(inner.span().start..inner.span().end)
                    .unwrap_or_default()
                    .trim();
                text.push('{');
                text.push_str(written);
                text.push('}');
                span = Span {
                    start: span.start,
                    end: close.span.end,
                    line: span.line,
                };
                continue;
            }
            if text.contains('{') {
                let adjacent_word = match &self.peek().tok {
                    Tok::Word(next) if self.peek().span.start == span.end => Some(next.clone()),
                    _ => None,
                };
                if let Some(next) = adjacent_word {
                    let part = self.bump();
                    text.push_str(&next);
                    span = Span {
                        start: span.start,
                        end: part.span.end,
                        line: span.line,
                    };
                    continue;
                }
            }
            break;
        }
        Ok(Ident { text, span })
    }

    /// Item-level compile-time `for NAME in <const range|list> { items }` (DIL_V1 §13): the body is
    /// parsed once, then one copy per constant value is produced with `NAME` substituted in
    /// identity templates and record field expressions (including `{NAME}` inside text). The AST
    /// carries no loop node, so every later pass sees the same plain items it already handles.
    fn ct_for_item(&mut self) -> Result<Vec<Item>, ()> {
        let start = self.bump().span;
        let var = match self.peek().tok.clone() {
            Tok::Word(text) => {
                let token = self.bump();
                Ident { text, span: token.span }
            }
            _ => {
                self.expected("a loop name after `for` (`for i in 0..3 { … }`)");
                return Err(());
            }
        };
        if !self.at_word("in") {
            self.expected("`in` after the loop name (`for i in 0..3 { … }`)");
            return Err(());
        }
        self.bump();
        let first = if self.at(&Tok::LBracket) {
            self.record_value()?.0
        } else {
            self.expr()?
        };
        let values: Vec<CtVal> = if self.at(&Tok::DotDot) {
            self.bump();
            let last = self.expr()?;
            let env = self.ct_consts.clone();
            let (Some(lo), Some(hi)) = (const_int_with(&first, &env), const_int_with(&last, &env)) else {
                self.error(
                    join(first.span(), last.span()),
                    "an item-level `for` range needs whole constant bounds: `for i in 0..3 { … }`",
                );
                return Err(());
            };
            if hi < lo {
                self.error(
                    self.toks.get(self.pos.wrapping_sub(1)).map(|t| t.span).unwrap_or(start),
                    format!("the item-level `for` range {lo}..{hi} is empty (the end must not be below the start)"),
                );
                return Err(());
            }
            (lo..hi).map(|n| CtVal::Number(n * 1000)).collect()
        } else {
            match &first {
                Expr::Tuple { items, .. } => {
                    let mut values = Vec::new();
                    let env = self.ct_consts.clone();
                    for item in items {
                        let Some(value) = const_value_with(item, &env) else {
                            self.error(
                                item.span(),
                                "an item-level `for` list holds constant values (numbers, texts, `true`/`false`)",
                            );
                            return Err(());
                        };
                        values.push(value);
                    }
                    values
                }
                other => {
                    self.error(
                        other.span(),
                        "an item-level `for` runs over a constant range (`0..3`) or list (`[a, b]`)",
                    );
                    return Err(());
                }
            }
        };
        self.expect(Tok::LBrace, "'{' after the item-level `for`")?;
        let mut body = Vec::new();
        loop {
            self.skip_newlines();
            if self.at(&Tok::RBrace) {
                self.bump();
                break;
            }
            if self.at(&Tok::Eof) {
                self.error(start, "this `for` is never closed: expected '}'");
                return Err(());
            }
            if matches!(&self.peek().tok, Tok::Word(word) if word == "for") {
                match self.ct_for_item() {
                    Ok(inner) => body.extend(inner),
                    Err(()) => return Err(()),
                }
                continue;
            }
            match self.item() {
                Ok(item) => body.push(item),
                Err(()) => {
                    self.recover();
                    return Err(());
                }
            }
        }
        let mut out = Vec::new();
        for value in values {
            let mut copy = body.clone();
            for item in &mut copy {
                substitute_item(item, &var.text, &value);
            }
            out.extend(copy);
        }
        Ok(out)
    }

    fn new_record_item(&mut self) -> Result<Item, ()> {
        let start = self.bump().span;
        let kind = self.ident("a kind of record (`troop`, `item`, `town`, `scene_prop`, …)")?;
        let dotted = self.at(&Tok::Dot);
        if dotted {
            self.bump();
        }
        let id = self.record_id_ident(dotted)?;
        // DIL_V1: `like` is optional and header-only — no copy source writes the
        // record from scratch, which is exactly `like none` spelled shorter.
        let like = if self.at_word("like") {
            self.bump();
            let like = self.path()?;
            like.parts.last().cloned().ok_or(())?
        } else if self.at(&Tok::LBrace) {
            Ident { text: "none".to_owned(), span: id.span }
        } else {
            self.expected(
                "`like <record>` or `{`: `new troop.guard like troop.recruit { … }` copies a kit record, `new troop.guard { … }` writes one from scratch",
            );
            return Err(());
        };
        let open = self.expect(Tok::LBrace, "'{'")?;
        let (body, handlers, close) = self.record_body(open.span)?;
        Ok(Item::NewRecord {
            kind,
            id,
            like,
            body,
            handlers,
            span: join(start, close),
        })
    }

    /// `new menu.<menu>.<option> (before|after <anchor>)? (when <cond>)? { text = "…" on pick { … } }`
    /// (ROADMAP E4, DIL_V1 §12.1): one new option placed in an existing (kit) menu's list. DIL_V1 writes
    /// the paths with an `option.` segment (`new menu.town.option.ride before menu.town.option.town_leave`);
    /// the implemented `override` path has none (`override menu.camp.camp_action`), so the bare spelling
    /// `menu.<menu>.<option>` is the primary one here and the `option.` spelling is accepted as the same
    /// path. Without `before`/`after` the option goes at the end (the `extend` behaviour). The item built
    /// is an [`Item::Extend`] of one option carrying its [`ast::OptionPlace`], so checking and lowering
    /// see one shape whichever spelling was written.
    fn new_menu_option_item(&mut self) -> Result<Item, ()> {
        let start = self.bump().span;
        let target = self.path()?;
        let (menu, id) = self.menu_option_path(
            &target,
            "a new option: `new menu.camp.ride { text = \"…\" on pick { … } }`",
        )?;
        let mut place = ast::OptionPlace::End;
        if self.at_word("before") || self.at_word("after") {
            let before = self.at_word("before");
            self.bump();
            let anchor = self.path()?;
            let (_, anchor_id) = self.menu_option_path(
                &anchor,
                "the option it goes before/after: `before menu.camp.camp_action`",
            )?;
            if anchor.parts[1].text != menu.text {
                self.error(
                    anchor.span,
                    format!(
                        "this option goes in menu '{}', so its anchor must be an option of that menu too: `before menu.{}.{}`",
                        menu.text, menu.text, anchor_id.text
                    ),
                );
                return Err(());
            }
            place = if before {
                ast::OptionPlace::Before(anchor)
            } else {
                ast::OptionPlace::After(anchor)
            };
        }
        let mut when = None;
        if self.at_word("when") {
            self.bump();
            when = Some(self.expr()?);
        }
        let open = self.expect(Tok::LBrace, "'{'")?;
        let (mut text, mut body) = (None::<Expr>, None::<Block>);
        let close = loop {
            self.skip_newlines();
            if self.at(&Tok::RBrace) {
                break self.bump().span;
            }
            if self.at(&Tok::Eof) {
                self.error(open.span, "this `{` is never closed");
                return Err(());
            }
            // `text` is a field name here (a context word, as in a `menu` block), not a keyword.
            if matches!(&self.peek().tok, Tok::Word(w) if w == "text")
                && matches!(
                    self.toks.get(self.pos + 1).map(|n| &n.tok),
                    Some(Tok::Assign)
                )
            {
                let field = self.bump();
                self.bump();
                if text.is_some() {
                    self.error(field.span, "an option's `text` is written once");
                    return Err(());
                }
                text = Some(self.expr()?);
                continue;
            }
            if self.at_word("on") {
                let at = self.peek().span;
                match self.on_item()? {
                    Item::On { max: Some(max), .. } => {
                        self.error(
                            max.span(),
                            "an option's `on pick` takes no `max`: its block runs inside the menu and cannot `wait`; \
                                start a flow from it instead (`start f()`), or hear an event of your own with `on <event>(…) max 1 { … }`",
                        );
                        return Err(());
                    }
                    Item::On {
                        event,
                        bound,
                        more,
                        when: on_when,
                        body: pick,
                        ..
                    } if event
                        .parts
                        .iter()
                        .map(|p| p.text.as_str())
                        .collect::<Vec<_>>()
                        == ["pick"]
                        && bound.is_none()
                        && more.is_empty()
                        && on_when.is_none() =>
                    {
                        if body.replace(pick).is_some() {
                            self.error(at, "`on pick` is written twice in this option");
                            return Err(());
                        }
                    }
                    _ => {
                        self.error(at, "a new option holds its `text` and one `on pick { … }`");
                        return Err(());
                    }
                }
                continue;
            }
            self.expected("`text = \"…\"`, `on pick { … }` or '}' (what a new option holds)");
            return Err(());
        };
        let Some(text) = text else {
            self.error(start, "a new option needs its text: `text = \"Ride out\"`");
            return Err(());
        };
        let option = ast::MenuOption {
            id,
            text,
            when,
            body: body.unwrap_or_default(),
            place,
            span: join(start, close),
        };
        // The menu path alone (`menu.<menu>`) is the `extend` target; the option part stays in the option.
        let target = Path {
            parts: target.parts[..2].to_vec(),
            span: join(target.parts[0].span, target.parts[1].span),
        };
        Ok(Item::Extend {
            target,
            options: vec![option],
            span: join(start, close),
        })
    }

    /// Splits a written option path into its menu and its option: the primary spelling
    /// `menu.<menu>.<option>` (as `override menu.camp.camp_action` is written) and DIL_V1's
    /// `menu.<menu>.option.<option>`. Anything else is refused at the path.
    fn menu_option_path(&mut self, path: &Path, what: &str) -> Result<(Ident, Ident), ()> {
        let texts: Vec<&str> = path.parts.iter().map(|p| p.text.as_str()).collect();
        match texts.as_slice() {
            ["menu", _, _] | ["menu", _, "option", _] => {
                Ok((path.parts[1].clone(), path.parts.last().cloned().unwrap()))
            }
            _ => {
                self.error(
                    path.span,
                    format!("expected {what}, found `{}`", texts.join(".")),
                );
                Err(())
            }
        }
    }

    /// The `new` item's own body: the [`record_fields`](Parser::record_fields) loop plus the handlers
    /// (ROADMAP C5.4) written between the fields — `on <event> (…)? (when …)? { … }` and
    /// `every <period> (when …)? { … }`, read by the top level's own readers and kept apart from the
    /// fields (a handler is a statement block, never a record field, so it cannot leak into the
    /// kit-layout text the record layer reads). A nested sub-record's fields ([`record_fields`]) still
    /// refuse handlers: a spawn record has no trigger list of its own.
    fn record_body(
        &mut self,
        open: Span,
    ) -> Result<(Vec<(Ident, Expr)>, Vec<ast::RecordHandler>, Span), ()> {
        let mut fields = Vec::new();
        let mut handlers = Vec::new();
        let close = loop {
            self.skip_newlines();
            if self.at(&Tok::Comma) {
                self.bump();
                continue;
            }
            if self.at(&Tok::RBrace) {
                break self.bump().span;
            }
            if self.at(&Tok::Eof) {
                self.error(open, "this `{` is never closed");
                return Err(());
            }
            if self.at_word("on") {
                let Item::On {
                    event,
                    bound,
                    bound_kind,
                    more,
                    when,
                    max,
                    body,
                    span,
                } = self.on_item()?
                else {
                    return Err(());
                };
                if let Some(max) = max {
                    self.error(
                        max.span(),
                        "a handler inside a `new` record takes no `max`: its block runs as one of the \
                         record's own triggers and cannot `wait` for a second copy; start a flow from \
                         it instead, or hear the event at the top level with `on mission.<event>(…) max 1 { … }`",
                    );
                    return Err(());
                }
                if let Some((extra, _)) = more.first() {
                    self.error(
                        extra.span,
                        "a handler inside a `new` record binds one name: its other values are `trigger.param_2` …",
                    );
                    return Err(());
                }
                handlers.push(ast::RecordHandler::On {
                    event,
                    bound,
                    bound_kind,
                    when,
                    body,
                    span,
                });
                continue;
            }
            if self.at_word("every") {
                let Item::Every {
                    period, when, body, span,
                } = self.every_item()?
                else {
                    return Err(());
                };
                handlers.push(ast::RecordHandler::Every {
                    period,
                    when,
                    body,
                    span,
                });
                continue;
            }
            let field = self.ident("a field name (`name = \"…\"`), `on` or `every`")?;
            if self.at(&Tok::Assign) {
                self.bump();
            }
            let (value, _) = self.record_value()?;
            fields.push((field, value));
        };
        Ok((fields, handlers, close))
    }

    /// The fields of one `{ … }` record body (the `new` item's own, or a nested [`Expr::Record`]):
    /// `field = <value>` (or the older `field <value>`), one after another, with an optional `,`
    /// between fields (a sub-record inside a list needs none to end, and its fields read naturally
    /// comma-separated). `open` is the `{`'s span, named if the brace is never closed.
    fn record_fields(&mut self, open: Span) -> Result<(Vec<(Ident, Expr)>, Span, usize), ()> {
        let mut fields = Vec::new();
        let mut deepest = 0usize;
        let close = loop {
            self.skip_newlines();
            if self.at(&Tok::Comma) {
                self.bump();
                continue;
            }
            if self.at(&Tok::RBrace) {
                break self.bump().span;
            }
            if self.at(&Tok::Eof) {
                self.error(open, "this `{` is never closed");
                return Err(());
            }
            let field = self.ident("a field name (`name = \"…\"`)")?;
            // A handler belongs to statements, not to a record field (ROADMAP C5.4), and a nested
            // sub-record (a spawn record) has no trigger list of its own: refuse it by name instead of
            // misreading it as a field (no kit record field is called `on` or `every`). The `new`
            // item's own body reads handlers through `record_body`, never reaching this loop.
            if matches!(field.text.as_str(), "on" | "every") {
                self.error(
                    field.span,
                    format!(
                        "an `{}` handler does not belong inside a sub-record: write it directly in the \
                         `new` body (`new mission_template.x {{ … on agent_hit(a: agent) {{ … }} }}`), \
                         where it becomes that record's own trigger, or at the top level \
                         (`on mission.agent_hit(a: agent) {{ … }}`)",
                        field.text
                    ),
                );
                return Err(());
            }
            if self.at(&Tok::Assign) {
                self.bump();
            }
            let (value, value_depth) = self.record_value()?;
            deepest = deepest.max(value_depth);
            fields.push((field, value));
        };
        Ok((fields, close, deepest))
    }

    /// One field value of a `new` record: a UW expression, a `{ … }` sub-record ([`Expr::Record`], the
    /// nest of ROADMAP C5.4), or a `[...]` list of them (the kit layout's `scene_prop_flags
    /// [sokf_moveable, …]`), read as a [`Expr::Tuple`] of its items.
    fn record_value(&mut self) -> Result<(Expr, usize), ()> {
        if self.at(&Tok::LBrace) {
            return self.record_literal();
        }
        if self.at(&Tok::LBracket) {
            return self.record_list();
        }
        self.expr_d()
    }

    /// `{ <field> = <value>, … }` as an [`Expr::Record`]: a sub-record of a `new` record (a mission
    /// template's spawn record). Its fields are read by the same loop as the outer body, so a value
    /// inside may itself be a record or a list.
    fn record_literal(&mut self) -> Result<(Expr, usize), ()> {
        let open = self.bump().span;
        // A sub-record inside a sub-record recursed here with no guard at all (`{ a = { a = … } }`);
        // it takes a level of the shared depth budget like every other nesting, and its built
        // depth is one wrapper over its deepest field value.
        self.descend(open)?;
        let read = self.record_fields(open);
        self.ascend();
        let (fields, close, deepest) = read?;
        let depth = deepest + 1;
        let span = join(open, close);
        if depth > MAX_EXPR_DEPTH {
            return self.refuse_too_deep(span);
        }
        Ok((Expr::Record { fields, span }, depth))
    }

    /// `[<value>, …]` as a [`Expr::Tuple`]: the flag lists of the kit's record layout. An item may itself
    /// be a list; the kit's `rest 123` pair (a flag `rest` with its value, no comma or parentheses) is one
    /// call-shaped item carrying that value.
    fn record_list(&mut self) -> Result<(Expr, usize), ()> {
        let open = self.bump().span;
        // A list inside a list recursed here unguarded (`[[[[…]]]]`); it takes a level of the
        // shared depth budget like every other nesting.
        self.descend(open)?;
        let read = self.record_list_body(open);
        self.ascend();
        read
    }

    fn record_list_body(&mut self, open: Span) -> Result<(Expr, usize), ()> {
        let mut items = Vec::new();
        let mut deepest = 0usize;
        // The tuple this builds, checked against MAX_EXPR_DEPTH at each `]` that closes it.
        let tuple = |items: Vec<Expr>, deepest: usize, close: Span| {
            Ok((
                Expr::Tuple {
                    items,
                    span: join(open, close),
                },
                deepest + 1,
            ))
        };
        loop {
            self.skip_newlines();
            if self.at(&Tok::RBracket) {
                let close = self.bump().span;
                let (expr, depth) = tuple(items, deepest, close)?;
                if depth > MAX_EXPR_DEPTH {
                    return self.refuse_too_deep(expr.span());
                }
                return Ok((expr, depth));
            }
            if self.at(&Tok::Eof) {
                self.error(open, "this `[` is never closed");
                return Err(());
            }
            let (mut item, mut item_depth) = self.record_value()?;
            // `rest 123`: a bare `rest` followed on its line by its value is the kit layout's one pair.
            let rest = match &item {
                Expr::Path(path) if path.parts.len() == 1 && path.parts[0].text == "rest" => {
                    Some(path.clone())
                }
                _ => None,
            };
            if let Some(callee) = rest {
                let next = self.peek().clone();
                let starts_value = matches!(
                    next.tok,
                    Tok::Num(_)
                        | Tok::Percent(_)
                        | Tok::Rate { .. }
                        | Tok::Duration { .. }
                        | Tok::Color(_)
                        | Tok::Str { .. }
                        | Tok::Word(_)
                        | Tok::Minus
                        | Tok::LParen
                        | Tok::LBracket
                );
                if starts_value && next.span.line == callee.span.line {
                    let (value, value_depth) = self.record_value()?;
                    let span = join(callee.span, value.span());
                    item_depth = value_depth + 1;
                    item = Expr::Call(Call {
                        callee,
                        args: vec![value],
                        names: vec![None],
                        span,
                    });
                }
            }
            deepest = deepest.max(item_depth);
            items.push(item);
            self.skip_newlines();
            if self.at(&Tok::Comma) {
                self.bump();
                continue;
            }
            if self.at(&Tok::RBracket) {
                let close = self.bump().span;
                let (expr, depth) = tuple(items, deepest, close)?;
                if depth > MAX_EXPR_DEPTH {
                    return self.refuse_too_deep(expr.span());
                }
                return Ok((expr, depth));
            }
            self.expected("',' or ']' in a record field's list");
            return Err(());
        }
    }

    /// The text between a `{` and its matching `}` as written (a record layout), and the `}`'s span.
    fn raw_braces(&mut self) -> Result<(String, Span), ()> {
        let open = self.expect(Tok::LBrace, "'{'")?;
        let mut depth = 1usize;
        let close = loop {
            let t = self.bump().clone();
            match t.tok {
                Tok::LBrace => depth += 1,
                Tok::RBrace => {
                    depth -= 1;
                    if depth == 0 {
                        break t;
                    }
                }
                Tok::Eof => {
                    self.error(open.span, "this `{` is never closed");
                    return Err(());
                }
                _ => {}
            }
        };
        let body = self
            .src
            .get(open.span.end..close.span.start)
            .unwrap_or_default()
            .to_owned();
        Ok((body, close.span))
    }

    /// `talk|reply <from> -> <to> "Text" (when <cond>)? ({ … })?`
    fn talk_item(&mut self) -> Result<Item, ()> {
        let start = self.peek().span;
        let player = matches!(&self.bump().tok, Tok::Word(word) if word == "reply");
        let from = self.ident("the state the line is said in (`start`)")?;
        self.expect(Tok::Minus, "'->'")?;
        self.expect(Tok::Gt, "'->'")?;
        let to = self.ident("the state after the line (`close_window` ends the talk)")?;
        let text = self.expr()?;
        let when = if self.at_word("when") {
            self.bump();
            Some(self.expr()?)
        } else {
            None
        };
        let body = if self.at(&Tok::LBrace) {
            self.block()?
        } else {
            Vec::new()
        };
        let end = body.last().map(stmt_span).unwrap_or(text.span());
        Ok(Item::Talk {
            player,
            from,
            to,
            text,
            when,
            body,
            span: join(start, end),
        })
    }

    /// `option ID "Text" (when <cond>)? { … }`
    fn menu_option(&mut self) -> Result<ast::MenuOption, ()> {
        let start = self.bump().span;
        let id = self.ident("the option's name")?;
        let text = self.expr()?;
        let when = if self.at_word("when") {
            self.bump();
            Some(self.expr()?)
        } else {
            None
        };
        let body = self.block()?;
        let end = body.last().map(stmt_span).unwrap_or(text.span());
        Ok(ast::MenuOption {
            id,
            text,
            when,
            body,
            place: ast::OptionPlace::End,
            span: join(start, end),
        })
    }

    /// `every <duration> { … }`
    fn every_item(&mut self) -> Result<Item, ()> {
        let start = self.bump().span;
        let period = self.expr()?;
        // `every 0.5 seconds when sneaking { … }`: the body runs only while the condition holds
        let mut when = None;
        if self.at_word("when") {
            self.bump();
            when = Some(self.expr()?);
        }
        let body = self.block()?;
        let end = body.last().map(stmt_span).unwrap_or(period.span());
        Ok(Item::Every {
            period,
            when,
            body,
            span: join(start, end),
        })
    }

    /// `class NAME max N { field (: type)? (= value)?  …  fn m(self, …) { … } … }` → the class item, then each method
    /// as a plain function `NAME__m` whose `self` has the class as its kind.
    fn class_item(&mut self) -> Result<Vec<Item>, ()> {
        let start = self.bump().span;
        let name = self.ident("a class name")?;
        if !self.at_word("max") {
            let at = self.peek().span;
            self.error_coded(
                at,
                &format!(
                    "a `class` needs its maximum size: `class {} max N {{ ... }}`\nadd `max N` after the class name, e.g. `class Camp max 16 {{ nights = 0 }}`",
                    name.text
                ),
                crate::error::E1_CLASS_NEEDS_SIZE,
            );
            return Err(());
        }
        self.bump();
        let max = self.expr()?;
        self.expect(Tok::LBrace, "'{' after the class's `max`")?;
        let mut fields = Vec::new();
        let mut methods = Vec::new();
        loop {
            self.skip_newlines();
            match &self.peek().tok {
                Tok::RBrace => {
                    self.bump();
                    break;
                }
                Tok::Eof => {
                    self.error(start, "this `class` is never closed: expected '}'");
                    return Err(());
                }
                Tok::Word(w) if w == "fn" => {
                    let Item::Fn {
                        inline,
                        name: m,
                        mut params,
                        mut param_kinds,
                        param_defaults,
                        ret_kind,
                        ret_tuple,
                        max,
                        body,
                        span,
                    } = self.fn_item(false)?
                    else {
                        self.error(start, "fn_item gives a fn");
                        return Err(());
                    };
                    if params.first().map(|p| p.text.as_str()) != Some("self") {
                        self.error(
                            m.span,
                            "a method's first parameter is `self`: `fn rest(self) { … }`",
                        );
                        continue;
                    }
                    if let Some(kind) = param_kinds.first().cloned().flatten() {
                        if kind.text != name.text {
                            self.error(
                                kind.span,
                                &format!(
                                    "a method's `self` is a {}: write `self` alone",
                                    name.text
                                ),
                            );
                            continue;
                        }
                    }
                    param_kinds[0] = Some(Ident {
                        text: name.text.clone(),
                        span: params[0].span,
                    });
                    params[0].text = "self".to_owned();
                    let m = Ident {
                        text: format!("{}__{}", name.text, m.text),
                        span: m.span,
                    };
                    methods.push(Item::Fn {
                        inline,
                        name: m,
                        params,
                        param_kinds,
                        param_defaults,
                        ret_kind,
                        ret_tuple,
                        max,
                        body,
                        span,
                    });
                }
                Tok::Word(_) => {
                    let field = self.ident("a field name")?;
                    let mut ty = None;
                    let mut size = None;
                    let mut of = None;
                    let mut end = field.span;
                    if self.at(&Tok::Colon) {
                        self.bump();
                        let t = self.ident(
                            "the field's type (number, bool, text, pos, list[N], troop, …)",
                        )?;
                        end = t.span;
                        // `items: list[4] (of troop)`
                        if self.at(&Tok::LBracket) {
                            self.bump();
                            size = Some(self.expr()?);
                            end = self.expect(Tok::RBracket, "']'")?.span;
                            if self.at_word("of") {
                                self.bump();
                                let kind = self.type_name("a kind after `of` (troop, agent, …)")?;
                                end = kind.span;
                                // `list[4] of number` is the plain list (DIL_V1 §4.5)
                                of = (kind.text != "number").then_some(kind);
                            }
                        }
                        ty = Some(t);
                    }
                    let mut default = None;
                    if self.at(&Tok::Assign) {
                        self.bump();
                        default = Some(self.expr()?);
                    }
                    let span = join(
                        field.span,
                        default.as_ref().map(|d| d.span()).unwrap_or(end),
                    );
                    fields.push(ClassField {
                        name: field,
                        ty,
                        size,
                        of,
                        default,
                        span,
                    });
                }
                _ => {
                    let at = self.peek().span;
                    self.error(at, "inside a class write fields (`nights = 0`, `owner: troop`) and methods (`fn rest(self) { … }`)");
                    return Err(());
                }
            }
        }
        let span = join(start, name.span);
        let mut out = vec![Item::Class {
            name,
            max,
            fields,
            span,
        }];
        out.extend(methods);
        Ok(out)
    }

    /// `when c { item… }`: every listener inside runs only while `c` holds. Written out here, so the rest of the
    /// compiler sees plain items: an `on` gets `c and <its own when>`, an `every` body is wrapped in `if c { }`,
    /// an inner `when` joins its condition with `and` (C2.1).
    fn when_block(&mut self) -> Result<Vec<Item>, ()> {
        let span = self.peek().span;
        self.descend_block(span)?;
        let block = self.when_block_inner();
        self.ascend_block();
        block
    }

    fn when_block_inner(&mut self) -> Result<Vec<Item>, ()> {
        let start = self.bump().span;
        let cond = self.expr()?;
        self.expect(Tok::LBrace, "'{' after the `when` condition")?;
        let mut out = Vec::new();
        loop {
            self.skip_newlines();
            match &self.peek().tok {
                Tok::RBrace => {
                    self.bump();
                    break;
                }
                Tok::Eof => {
                    self.error(start, "this `when` block is never closed: expected '}'");
                    return Err(());
                }
                Tok::Word(word) if word == "when" => {
                    for item in self.when_block()? {
                        out.push(item);
                    }
                    continue;
                }
                _ => {}
            }
            let at = self.peek().span;
            let item = match self.item() {
                Ok(item) => item,
                Err(()) => {
                    self.recover();
                    continue;
                }
            };
            match &item {
                Item::On { body, .. } | Item::Every { body, .. } if body.is_empty() => {
                    // C2.5: it would run and do nothing, which is never what was meant
                    self.warn(at, "this listener inside `when` has an empty body: it does nothing; write what it should do or remove it");
                }
                _ => {}
            }
            out.push(item);
            if !matches!(out.last(), Some(Item::On { .. } | Item::Every { .. })) {
                out.pop();
                self.error(
                    at,
                    "inside `when … { }` write `on`, `every` or another `when`: they are what the condition turns on and off; put `fn`, `var` and the rest outside the block",
                );
            }
        }
        if out.is_empty() {
            self.warn(start, "this `when` block has nothing inside: write the `on`/`every` it turns on and off, or remove it");
        } else if matches!(
            cond,
            Expr::Bool { value: false, .. } | Expr::Number { milli: 0, .. }
        ) {
            self.warn(
                start,
                "`when` with a condition that is always false: nothing inside it can ever run",
            );
        }
        // the block's condition goes in front of each listener's own
        for item in &mut out {
            match item {
                Item::On { when, .. } => {
                    *when = Some(match when.take() {
                        Some(own) => and(cond.clone(), own),
                        None => cond.clone(),
                    });
                }
                Item::Every { when, .. } => {
                    *when = Some(match when.take() {
                        Some(own) => and(cond.clone(), own),
                        None => cond.clone(),
                    });
                }
                _ => {}
            }
        }
        Ok(out)
    }

    /// `const NAME = expr` (fixed value) or top-level `let NAME = expr` (live read-only name, C4.3).
    fn const_item(&mut self, live: bool) -> Result<Item, ()> {
        let start = self.bump().span;
        let name = self.ident(if live {
            "a name for the top-level `let`"
        } else {
            "a constant name"
        })?;
        self.expect(Tok::Assign, "'='")?;
        let value = self.expr()?;
        let span = join(start, value.span());
        Ok(Item::Const { name, value, span, live })
    }

    /// `var target ("=" expr)? ("in" expr ".." expr)?`, `target := NAME | KIND "." NAME`
    /// The written type after a `:` (already consumed): `list[10]`, `list[5] of agent`, `text max 256`.
    /// Shared by `var` declarations and a typed `let` (`let l: list[8] of number`).
    fn written_type(&mut self) -> Result<ast::TypeExpr, ()> {
        let type_name = self.type_name("a type after ':' (list[N])")?;
        let mut size = None;
        let mut end = type_name.span;
        if self.at(&Tok::LBracket) {
            self.bump();
            size = Some(self.expr()?);
            end = self.expect(Tok::RBracket, "']'")?.span;
        }
        let mut of = None;
        if self.at_word("of") {
            self.bump();
            let kind = self.type_name("a kind after `of` (ui, agent, troop, …)")?;
            end = kind.span;
            // `list[5] of number` is the plain list (DIL_V1 §4.5)
            of = (type_name.text != "list" || kind.text != "number").then_some(kind);
        }
        // `var party.nick: text max 256` (B2.3)
        let mut max = None;
        if self.at_word("max") {
            self.bump();
            let count = self.expr()?;
            end = count.span();
            max = Some(count);
        }
        Ok(ast::TypeExpr {
            span: join(type_name.span, end),
            name: type_name,
            size,
            of,
            max,
        })
    }

    fn var_item(&mut self) -> Result<VarDecl, ()> {
        let start = self.bump().span;
        let first = self.ident("a variable name")?;
        let (kind, name) = if self.at(&Tok::Dot) {
            self.bump();
            let name = self.ident("a field name after '.'")?;
            (Some(first), name)
        } else {
            (None, first)
        };
        let mut ty = None;
        if self.at(&Tok::Colon) {
            // `: list[10]`
            self.bump();
            ty = Some(self.written_type()?);
        }
        let mut init = None;
        if self.at(&Tok::Assign) {
            self.bump();
            init = Some(self.expr()?);
        }
        // `var on: bool` is `var on = false` (B1.3): a feature bool is known by its true/false start value
        if let Some(max) = ty
            .as_ref()
            .filter(|ty| ty.name.text != "text")
            .and_then(|ty| ty.max.as_ref())
        {
            self.error(
                max.span(),
                "`max` here is for a text on every object (`var party.nick: text max 256`)",
            );
            return Err(());
        }
        if kind.is_none()
            && ty
                .as_ref()
                .is_some_and(|ty| ty.name.text == "bool" && ty.size.is_none() && ty.of.is_none())
        {
            let at = ty.take().map(|ty| ty.span).unwrap_or(name.span);
            match &init {
                None => {
                    init = Some(Expr::Bool {
                        value: false,
                        span: at,
                    })
                }
                Some(Expr::Bool { .. }) => {}
                Some(other) => {
                    self.error(other.span(), "a `bool` variable starts `true` or `false`");
                    return Err(());
                }
            }
        }
        let mut range = None;
        if self.at_word("in") {
            self.bump();
            let lo = self.expr()?;
            self.expect(Tok::DotDot, "'..'")?;
            let hi = self.expr()?;
            range = Some((lo, hi));
        }
        let end = range
            .as_ref()
            .map(|(_, hi)| hi.span())
            .or_else(|| init.as_ref().map(|e| e.span()))
            .unwrap_or(name.span);
        let end = ty
            .as_ref()
            .map_or(end, |ty| if ty.span.end > end.end { ty.span } else { end });
        Ok(VarDecl {
            kind,
            name,
            init,
            range,
            ty,
            span: join(start, end),
        })
    }

    /// `fn NAME (NAME (":" KIND)?, …) { … }`
    /// `(a, b: agent, mult: number = 1) -> number`: a function's parameters and what it gives back, shared by
    /// `fn` and `override script.X(…) -> T`.
    #[allow(clippy::type_complexity)]
    fn fn_signature(
        &mut self,
    ) -> Result<
        (
            Vec<Ident>,
            Vec<Option<Ident>>,
            Vec<Option<Expr>>,
            Option<Ident>,
            Vec<Ident>,
            Span,
        ),
        (),
    > {
        self.expect(Tok::LParen, "'('")?;
        let mut params = Vec::new();
        let mut param_kinds = Vec::new();
        let mut param_defaults = Vec::new();
        self.skip_newlines();
        if !self.at(&Tok::RParen) {
            loop {
                params.push(self.ident("a parameter name")?);
                if self.at(&Tok::Colon) {
                    self.bump();
                    // `by: fn(troop) -> number`: a function-type parameter (slice 0: parsed
                    // and carried as the `fn(…)->…` kind text; calling through it waits for
                    // the B-fnv experiment, a `const` alias already lowers — design doc §8).
                    let kind = if self.at_word("fn") {
                        self.fn_type()?
                    } else {
                        let mut kind =
                            self.type_name("a type after ':' (number, bool, agent, troop, list of …)")?;
                        // `l: list of troop`: the list is passed, not copied (DIL_V1 K14); kept as `list:troop`
                        if kind.text == "list" && self.at_word("of") {
                            self.bump();
                            let of = self.type_name("the kind of the list's elements after 'of'")?;
                            if of.text != "number" {
                                kind.text = format!("list:{}", of.text);
                            }
                        }
                        kind
                    };
                    param_kinds.push(Some(kind));
                } else {
                    param_kinds.push(None);
                }
                // `mult: number = 1`: the value used when a call leaves this parameter out
                if self.at(&Tok::Assign) {
                    self.bump();
                    param_defaults.push(Some(self.expr()?));
                } else {
                    param_defaults.push(None);
                }
                self.skip_newlines();
                if self.at(&Tok::Comma) {
                    self.bump();
                    self.skip_newlines();
                } else {
                    break;
                }
            }
        }
        let close = self.expect(Tok::RParen, "')'")?;
        let mut ret_kind = None;
        let mut ret_tuple = Vec::new();
        // `-> number` (DIL_V1 §4.6) or the older `: ui`: what the function gives back
        let arrow = self.at(&Tok::Minus)
            && matches!(self.toks.get(self.pos + 1).map(|t| &t.tok), Some(Tok::Gt));
        if arrow {
            self.bump();
        }
        if arrow || self.at(&Tok::Colon) {
            self.bump();
            if self.at(&Tok::LParen) {
                // `fn split(…): (agent, number)`: the function gives a tuple, one kind per value
                self.bump();
                loop {
                    ret_tuple.push(self.ident("a kind in the tuple (number, agent, troop, …)")?);
                    if self.at(&Tok::Comma) {
                        self.bump();
                    } else {
                        break;
                    }
                }
                self.expect(Tok::RParen, "')' after the tuple's kinds")?;
            } else {
                ret_kind =
                    Some(self.type_name("the type the function returns (number, bool, agent, …)")?);
            }
        }
        Ok((
            params,
            param_kinds,
            param_defaults,
            ret_kind,
            ret_tuple,
            close.span,
        ))
    }

    /// `override <path>(params)? (-> kind)? (when false)? { … }` (DIL_V1 §14, ROADMAP E): a Native entry changed by
    /// its name. `override script.x { … }` replaces the body (a `native()` line in it keeps Native's own body
    /// there); `override script.x when false` empties it; `override script.game_x(a) -> number { return … }`
    /// answers an engine hook: its body becomes a plain function `override__game_x` and the hook gives back
    /// what it returns.
    ///
    /// The same verb takes any Native entry by its path (ROADMAP E11): a menu (`menu.x`, its enter block), a menu
    /// option (`menu.x.option`) and a dialog line (`dialog.state[n]`, K8) take a statement body the same way, an
    /// option or a line also a quoted text and a `when`; any other path is a record (`troop.x { level 22 }`), whose
    /// braces hold the kit's record layout as `new` writes it.
    fn override_item(&mut self) -> Result<Vec<Item>, ()> {
        let start = self.bump().span;
        let target = self.path()?;
        let mut end = target.span;
        let mut index = None;
        if self.at(&Tok::LBracket) {
            self.bump();
            let t = self.bump().clone();
            let Tok::Num(milli) = t.tok else {
                self.error(t.span, "a dialog line is named by its place among its state's lines: `dialog.start[0]`");
                return Err(());
            };
            if milli % 1000 != 0 || milli < 0 {
                self.error(
                    t.span,
                    "a line's place is a whole number from 0: `dialog.start[0]`",
                );
                return Err(());
            }
            end = self.expect(Tok::RBracket, "']'")?.span;
            index = Some((milli / 1000, t.span));
        }
        let kind = target
            .parts
            .first()
            .map(|p| p.text.as_str())
            .unwrap_or_default();
        let is_code_override = matches!(
            kind,
            "script" | "menu" | "dialog" | "trigger" | "simple_trigger"
        ) || (matches!(kind, "mission_template" | "presentation")
            && index.is_some());
        if !is_code_override {
            // a record: `override troop.x { <record layout> }`, as `new` writes it
            if !self.at(&Tok::LBrace) {
                let at = self.peek().span;
                self.error(
                    at,
                    "a record override takes its fields in braces: `override troop.x { level 22 }` (a record is never turned off: saved games count records by place)",
                );
                return Err(());
            }
            let (body, close) = self.raw_braces()?;
            return Ok(vec![Item::Override {
                target,
                index,
                params: Vec::new(),
                param_kinds: Vec::new(),
                answer: None,
                text: None,
                when: None,
                disable: false,
                body: None,
                record: Some(body),
                span: join(start, close),
            }]);
        }
        let mut params = Vec::new();
        let mut param_kinds = Vec::new();
        let mut ret_kind = None;
        let mut ret_tuple = Vec::new();
        if self.at(&Tok::LParen)
            || (self.at(&Tok::Minus)
                && matches!(self.toks.get(self.pos + 1).map(|t| &t.tok), Some(Tok::Gt)))
        {
            let sig = if self.at(&Tok::LParen) {
                self.fn_signature()?
            } else {
                // `override script.x -> number { … }` or `override script.x -> (number, number) { … }`: no parameters written
                let here = self.peek().span;
                self.bump();
                self.bump();
                if self.at(&Tok::LParen) {
                    self.bump();
                    let mut kinds = Vec::new();
                    loop {
                        kinds.push(self.ident("a kind in the tuple (text, color, number, …)")?);
                        if self.at(&Tok::Comma) {
                            self.bump();
                        } else {
                            break;
                        }
                    }
                    let close = self.expect(Tok::RParen, "')' after the tuple's kinds")?;
                    (Vec::new(), Vec::new(), Vec::new(), None, kinds, close.span)
                } else {
                    let kind = self.ident("the type the hook gives back (number, text, …)")?;
                    (
                        Vec::new(),
                        Vec::new(),
                        Vec::new(),
                        Some(kind),
                        Vec::new(),
                        here,
                    )
                }
            };
            if sig.2.iter().any(Option::is_some) {
                let span = sig.5;
                self.error(
                    span,
                    "an override takes the Native script's parameters as they come: no defaults",
                );
                return Err(());
            }
            if (sig.3.is_some() || !sig.4.is_empty()) && kind != "script" {
                let bad_span = sig
                    .3
                    .as_ref()
                    .map(|k| k.span)
                    .or_else(|| sig.4.first().map(|k| k.span))
                    .unwrap_or(sig.5);
                self.error(
                    bad_span,
                    "`-> kind` answers an engine hook (`override script.game_x(p) -> number { … }`): a menu, dialog line or trigger gives back nothing",
                );
                return Err(());
            }
            params = sig.0;
            param_kinds = sig.1;
            ret_kind = sig.3;
            ret_tuple = sig.4;
            end = sig.5;
        }
        let mut text = None;
        if matches!(self.peek().tok, Tok::Str { .. }) {
            let written = self.expr()?;
            end = written.span();
            text = Some(written);
        }
        let mut disable = false;
        let mut when = None;
        if self.at_word("when") {
            self.bump();
            let cond = self.expr()?;
            end = cond.span();
            if matches!(cond, Expr::Bool { value: false, .. }) {
                disable = true;
            } else {
                when = Some(cond);
            }
        }
        let body = if self.at(&Tok::LBrace) {
            Some(self.block()?)
        } else {
            None
        };
        if let Some(last) = body.as_ref().and_then(|b| b.last()) {
            end = stmt_span(last);
        }
        let span = join(start, end);
        if disable && body.is_some() {
            self.error(
                span,
                "`override … when false` turns the entry off: it takes no body",
            );
            return Err(());
        }
        if !disable && body.is_none() && text.is_none() && when.is_none() {
            self.error(
                span,
                "an override needs a body `{ … }` (or `when false` to turn the entry off)",
            );
            return Err(());
        }
        if ret_kind.is_none() && ret_tuple.is_empty() {
            return Ok(vec![Item::Override {
                target,
                index,
                params,
                param_kinds,
                answer: None,
                text,
                when,
                disable,
                body,
                record: None,
                span,
            }]);
        };
        // the answer's body is a plain function (its `return`s and paths are the function's), the hook calls it.
        // `when false` empties the script: there is no body to answer, so no function is made.
        let last = target
            .parts
            .last()
            .map(|p| p.text.clone())
            .unwrap_or_default();
        let name = Ident {
            text: format!("override__{last}"),
            span: target.span,
        };
        let over = Item::Override {
            target,
            index,
            params: params.clone(),
            param_kinds: param_kinds.clone(),
            answer: (!disable).then_some(name.clone()),
            text,
            when,
            disable,
            body: None,
            record: None,
            span,
        };
        if disable {
            return Ok(vec![over]);
        }
        let param_defaults = vec![None; params.len()];
        let func = Item::Fn {
            inline: false,
            name,
            params,
            param_kinds,
            param_defaults,
            ret_kind,
            ret_tuple,
            max: None,
            body: body.unwrap_or_default(),
            span,
        };
        Ok(vec![func, over])
    }

    fn fn_item(&mut self, inline: bool) -> Result<Item, ()> {
        let start = self.bump().span;
        let name = self.ident("a function name")?;
        let (params, param_kinds, param_defaults, ret_kind, ret_tuple, close_span) =
            self.fn_signature()?;
        // `max 8`: how many copies of this flow may run at once (DIL_V1 §11)
        let mut max = None;
        if self.at_word("max") {
            self.bump();
            max = Some(self.expr()?);
        }
        let body = self.block()?;
        let end = body.last().map(stmt_span).unwrap_or(close_span);
        Ok(Item::Fn {
            inline,
            name,
            params,
            param_kinds,
            param_defaults,
            ret_kind,
            ret_tuple,
            max,
            body,
            span: join(start, end),
        })
    }

    /// Item-level `while …` is the old form (C2.4k, finished in W5-4): a parse error now that the
    /// AST variants are gone. `Stmt::While` inside a body is a different thing and stays. The rest
    /// of the old item is still read (and thrown away) so the rest of the file parses and its own
    /// errors are still reported.
    fn while_item(&mut self) -> Result<Item, ()> {
        let start = self.bump().span;
        if self.at_word("in") {
            self.bump();
            let context = self.path()?;
            let name: Vec<&str> = context.parts.iter().map(|part| part.text.as_str()).collect();
            if name != ["mission"] {
                self.error(
                    start,
                    format!(
                        "`while in {}`: only `while in mission` exists; write `every frame {{ … }}`",
                        name.join(".")
                    ),
                );
            } else {
                self.error(
                    start,
                    "`while in mission { … }` is the old form: write `every frame { … }`",
                );
            }
            let _ = self.block();
            // An `otherwise` after the old block belongs to this same error, not to a stray item.
            self.skip_newlines();
            if self.at_word("otherwise") {
                self.bump();
                let _ = self.block();
            }
            return Err(());
        }
        let _ = self.expr()?;
        // `max` belongs to the loop inside a body only (DIL_V1 §6 `while_stmt`); at item level `while` is the
        // old per-frame loop, which has no cap. Say that instead of only asking for the `{`.
        if self.at_word("max") {
            let at = self.peek().span;
            self.error(
                at,
                "a top-level `while` runs each frame and takes no `max`: write `when <condition> { every frame { … } }`, or use `while <condition> max <n> { … }` inside an `fn`",
            );
            // read the count and the block, so the rest of the file still parses
            self.bump();
            let _ = self.expr();
            let _ = self.block();
            self.skip_newlines();
            if self.at_word("otherwise") {
                self.bump();
                let _ = self.block();
            }
            return Err(());
        }
        self.error(
            start,
            "an item-level `while c { … }` is the old form: write `when c { every frame { … } }` (with an `otherwise`, write `every frame { if c { … } else { … } }` so `c` is read once and one branch runs); for a key, write `on key.pressed(q) { … }` (or `on key.released(q) { … }`)",
        );
        let _ = self.block();
        // `otherwise` may sit on the line after the closing `}` of the old `while` block.
        self.skip_newlines();
        if self.at_word("otherwise") {
            self.bump();
            let _ = self.block();
        }
        Err(())
    }

    /// `ui.<part> <name> { prop = expr … }` is the earlier declarative HUD spelling: refused whole
    /// (nothing is consumed, so the caller's recovery skips the item and later items still read),
    /// naming the `screen` + `std/ui.uw` spelling that replaces each part.
    fn old_ui_item(&mut self) -> Result<Item, ()> {
        let span = self.peek().span;
        let part = match self.toks.get(self.pos + 2).map(|n| &n.tok) {
            Some(Tok::Word(word)) => word.as_str(),
            _ => "",
        };
        let help = match part {
            "bar" => {
                "write a `screen` kept up with `ui.keep_alive(<screen>)` from `every frame`; draw the bar in \
                 `on load` with `ui.bar(x, y, w, h, color, background, alpha)`, refresh it in `on run` with \
                 `ui.bar_update(fill, value, max, w, h)`, label it with `ui.bar_label(x, y, h)`, and show or \
                 hide its parts with `ui.show(part, on)`"
            }
            "text" => {
                "write a `screen` kept up with `ui.keep_alive(<screen>)` from `every frame`; draw the text in \
                 `on load` with `ui.text_at(label, x, y)`, and refresh and show or hide it in `on run` with \
                 `part.text = \"…\"` and `ui.show(part, on)`"
            }
            "button" => {
                "write a `screen` and place the button in its `on load` with `ui.button_at(label, x, y)` \
                 (or `ui.button(label)` with a `position` of its own)"
            }
            "panel" => {
                "write a `screen` and draw the panel in its `on load` with `ui.panel(x1, y1, x2, y2)`"
            }
            "image" => {
                "write a `screen` and place the image in its `on load` with `ui.mesh(mesh)`"
            }
            _ => {
                "write a `screen` kept up with `ui.keep_alive(<screen>)`, drawing its parts in `on load` with \
                 the `std/ui.uw` helpers (`ui.bar(…)`, `ui.text_at(…)`, `ui.panel(…)`, `ui.button_at(…)`) and \
                 showing or hiding them in `on run` with `ui.show(part, on)`"
            }
        };
        self.error(
            span,
            format!("`ui.{part} <name> {{ … }}` is gone: {help}"),
        );
        Err(())
    }

    // ------------------------------------------------------------ blocks and statements

    fn block(&mut self) -> Result<Block, ()> {
        let open = self.expect(Tok::LBrace, "'{'")?;
        self.descend_block(open.span)?;
        let body = self.block_body(open.span);
        self.ascend_block();
        body
    }

    fn block_body(&mut self, open: Span) -> Result<Block, ()> {
        let mut stmts = Vec::new();
        loop {
            self.skip_newlines();
            match self.peek().tok {
                Tok::RBrace => {
                    self.bump();
                    return Ok(stmts);
                }
                Tok::Eof => {
                    self.error(open, "this `{` is never closed: expected '}'");
                    return Err(());
                }
                _ => {}
            }
            match self.stmt() {
                Ok(stmt) => stmts.push(stmt),
                Err(()) => self.recover(),
            }
        }
    }

    fn stmt(&mut self) -> Result<Stmt, ()> {
        let t = self.peek().clone();
        if let Tok::Word(word) = &t.tok {
            match word.as_str() {
                "var"
                    if !self.next_is_place_op()
                        && matches!(
                            self.toks.get(self.pos + 1).map(|n| &n.tok),
                            Some(Tok::Word(_))
                        ) =>
                {
                    let at = self.bump().span;
                    self.error(
                        at,
                        "`var` declares a stored variable at the top of a file, not inside a function or block\n  \
                         help: write `let name = …` for a local copy, or move `var name = …` to the top level if it should be saved",
                    );
                    return Err(());
                }
                "let" => {
                    let start = self.bump().span;
                    if self.at(&Tok::LParen) {
                        // `let (a, b) = f()`: one name per value of a tuple
                        self.bump();
                        let mut names = Vec::new();
                        loop {
                            names.push(self.ident("a name")?);
                            if self.at(&Tok::Comma) {
                                self.bump();
                            } else {
                                break;
                            }
                        }
                        self.expect(Tok::RParen, "')' after the names")?;
                        self.expect(Tok::Assign, "'='")?;
                        let value = self.expr()?;
                        let span = join(start, value.span());
                        return Ok(Stmt::LetTuple { names, value, span });
                    }
                    let name = self.ident("a name")?;
                    if self.at(&Tok::Colon) {
                        // `let l: list[8] of number` (DIL_V1 §22 B1): a function-local list. A written
                        // type on a `let` names a list here; other values take their type from the value.
                        self.bump();
                        let ty = self.written_type()?;
                        if ty.name.text != "list" {
                            self.error(
                                ty.span,
                                "a type after `let` is for a list (`let l: list[8] of number`); \
                                 another value's type is inferred from what it is (`let x = 5`)",
                            );
                            return Err(());
                        }
                        let mut init = None;
                        let mut end = ty.span;
                        if self.at(&Tok::Assign) {
                            self.bump();
                            if self.at(&Tok::LBracket) {
                                // `= [1, 2]`: the starting elements, kept as a tuple for the lowering
                                let open = self.bump().span;
                                let mut items = Vec::new();
                                if !self.at(&Tok::RBracket) {
                                    loop {
                                        items.push(self.expr()?);
                                        if !self.at(&Tok::Comma) {
                                            break;
                                        }
                                        self.bump();
                                    }
                                }
                                let close = self.expect(Tok::RBracket, "']' after the list's starting elements")?;
                                end = close.span;
                                init = Some(Expr::Tuple {
                                    items,
                                    span: join(open, close.span),
                                });
                            } else {
                                let value = self.expr()?;
                                end = value.span();
                                init = Some(value);
                            }
                        }
                        let span = join(start, end);
                        return Ok(Stmt::LetList { name, ty, init, span });
                    }
                    self.expect(Tok::Assign, "'='")?;
                    let value = self.expr()?;
                    let span = join(start, value.span());
                    return Ok(Stmt::Let { name, value, span });
                }
                "if" => return self.if_stmt(),
                // `after` / `cancel` start a statement only when no `=`/`(` follows (a variable may be
                // called `after`).
                "after" if !self.next_is_place_op() => {
                    let start = self.bump().span;
                    let delay = self.expr()?;
                    // `after … as NAME` is the old spelling (D4k, E-M1-07): the block is a flow
                    // whose handle the writer keeps in a `flow` variable instead of naming the
                    // timer here. Refused whole, not read and redirected, so no file keeps
                    // compiling against a spelling that no longer means anything.
                    if self.at_word("as") {
                        self.bump();
                        let name = self.ident("a name for this `after`")?;
                        self.error(
                            join(start, name.span),
                            format!(
                                "`after … as {0}` is the old spelling here (E-M1-07): a delayed block is a flow, and its handle is kept in a variable\n\
                                 help: write `var NAME: flow`, then `NAME = after … {{ }}`, and stop it with `NAME.cancel()`\n\
                                 help: with this name that is `var {0}: flow`, `{0} = after … {{ }}`, `{0}.cancel()`",
                                name.text
                            ),
                        );
                        return Err(());
                    }
                    let body = self.block()?;
                    let end = body.last().map(stmt_span).unwrap_or_else(|| delay.span());
                    return Ok(Stmt::After {
                        delay,
                        name: None,
                        body,
                        span: join(start, end),
                    });
                }
                // `wait …` (DIL_V1 §11); a variable may still be called `wait`
                "wait" if !self.next_is_place_op() => return self.wait_stmt(),
                // `start f(x)` on its own line: the handle is not kept
                "start" if self.path_then_paren(self.pos + 1) => {
                    let start = self.bump().span;
                    let callee = self.path()?;
                    let call = self.call(callee)?.0;
                    let span = join(start, call.span);
                    return Ok(Stmt::Start { call, span });
                }
                // `emit NAME(…)`
                "emit" if self.path_then_paren(self.pos + 1) => {
                    let start = self.bump().span;
                    let name = self.path()?;
                    let call = self.call(name)?.0;
                    let span = join(start, call.span);
                    return Ok(Stmt::Emit { call, span });
                }
                // `cancel NAME` is the old spelling (D4k): what it stops is now a flow handle in a
                // variable, stopped through the handle. A variable called `cancel` is unaffected:
                // the guard above already leaves `cancel = …`, `cancel(…)`, `cancel.x` as a place.
                "cancel" if !self.next_is_place_op() => {
                    let start = self.bump().span;
                    let name = self.ident("the name of an `after … as NAME`")?;
                    self.error(
                        join(start, name.span),
                        format!(
                            "`cancel {0}` is the old spelling here: what it stops is a flow handle now\n\
                             help: call `NAME.cancel()` on the handle — here `{0}.cancel()`",
                            name.text
                        ),
                    );
                    return Err(());
                }
                // `ms { … }` (DIL_V1 §18, ROADMAP G2): the raw escape hatch, statement position only.
                // A variable may still be called `ms` (`ms = 3`, `ms.x`, `ms(…)`) — only a `{` after it
                // opens the block.
                "ms" if matches!(self.toks.get(self.pos + 1).map(|n| &n.tok), Some(Tok::LBrace)) => {
                    return self.ms_stmt()
                }
                "for" => return self.for_stmt(),
                "while" => return self.while_stmt(),
                // `attempt { … }` (SAL-B12): only a `{` after the word opens it, so a variable
                // called `attempt` (`attempt = 3`, `attempt(x)`) still reads as a place.
                "attempt" if matches!(self.toks.get(self.pos + 1).map(|n| &n.tok), Some(Tok::LBrace)) => {
                    return self.attempt_stmt()
                }
                // `require <cond>` (SAL-B12, with `attempt` — see `ast::Stmt::Require`): a variable
                // called `require` is unaffected while a place operator follows it.
                "require" if !self.next_is_place_op() => return self.require_stmt(),
                // `break` / `continue` end a turn of the loop around them; a variable may still be called so.
                "break" | "continue" if !self.next_is_place_op() => {
                    let span = self.bump().span;
                    if word == "break" {
                        return Ok(Stmt::Break { span });
                    }
                    return Ok(Stmt::Continue { span });
                }
                "return" => {
                    let start = self.bump().span;
                    // `return` takes a value only on its own line: the next line starts a new statement.
                    let value = if matches!(self.peek().tok, Tok::Newline | Tok::RBrace | Tok::Eof)
                    {
                        None
                    } else {
                        Some(self.expr()?)
                    };
                    let span = match &value {
                        Some(e) => join(start, e.span()),
                        None => start,
                    };
                    return Ok(Stmt::Return { value, span });
                }
                _ => {}
            }
        }
        let place = self.path()?;
        let index = if self.at(&Tok::LBracket) {
            self.bump();
            let index = self.expr()?;
            self.expect(Tok::RBracket, "']'")?;
            Some(index)
        } else {
            None
        };
        let mut field = Vec::new();
        while index.is_some() && self.at(&Tok::Dot) {
            self.bump();
            field.push(self.ident("a name after '.'")?);
        }
        let op = match self.peek().tok {
            Tok::Assign => Some(AssignOp::Set),
            Tok::PlusAssign => Some(AssignOp::Add),
            Tok::MinusAssign => Some(AssignOp::Sub),
            Tok::StarAssign => Some(AssignOp::Mul),
            Tok::SlashAssign => Some(AssignOp::Div),
            Tok::PercentAssign => Some(AssignOp::Rem),
            _ => None,
        };
        if let Some(op) = op {
            self.bump();
            let value = self.expr()?;
            let span = join(place.span, value.span());
            if let Some(index) = index {
                return Ok(Stmt::SetIndex {
                    list: place,
                    index,
                    field,
                    op,
                    value,
                    span,
                });
            }
            return Ok(Stmt::Assign {
                place,
                op,
                value,
                span,
            });
        }
        if index.is_some() {
            self.expected("'=', '+=', '-=', '*=' or '/=' after the element");
            return Err(());
        }
        if self.at(&Tok::LParen) {
            return Ok(Stmt::Call(self.call(place)?.0));
        }
        self.expected("'=', '+=', '-=', '*=', '/=' or '(' after this name");
        Err(())
    }

    /// `wait 2 seconds` | `wait until c` | `wait f(x)` | `wait quest_done(q) when q == 3`.
    fn wait_stmt(&mut self) -> Result<Stmt, ()> {
        let start = self.bump().span;
        if self.at_word("until") {
            self.bump();
            let cond = self.expr()?;
            let span = join(start, cond.span());
            return Ok(Stmt::Wait {
                what: Wait::Until(cond),
                span,
            });
        }
        if self.path_then_paren(self.pos) {
            let callee = self.path()?;
            let shown = callee
                .parts
                .iter()
                .map(|part| part.text.as_str())
                .collect::<Vec<_>>()
                .join(".");
            let call = self.call(callee)?.0;
            let mut when = None;
            if self.at_word("when") {
                let at = self.bump().span;
                if self.at_clause_end() {
                    self.error(
                        at,
                        format!(
                            "`wait {shown}(..) when` needs a condition after `when`\n  \
                             help: write what must hold when the event arrives, e.g. \
                             `wait {shown}(q) when q == 3`; leave out `when` to wait for any event"
                        ),
                    );
                    return Err(());
                }
                when = Some(self.expr()?);
            }
            let end = when.as_ref().map(Expr::span).unwrap_or(call.span);
            return Ok(Stmt::Wait {
                what: Wait::On { call, when },
                span: join(start, end),
            });
        }
        if matches!(self.peek().tok, Tok::Newline | Tok::RBrace | Tok::Eof) {
            self.expected("what to wait for: `wait 2 seconds`, `wait until c`, `wait f()` or `wait event(x) when c`");
            return Err(());
        }
        let time = self.expr()?;
        let span = join(start, time.span());
        Ok(Stmt::Wait {
            what: Wait::Time(time),
            span,
        })
    }

    /// `ms { … }` (DIL_V1 §18, ROADMAP G2): raw Module System operations, written verbatim. Each line
    /// inside is one operation — the spec's tuple shape `(op, args…)` (what the decompiler writes, so a
    /// dumped Native block round-trips) or the call-shaped `op(args…)`; both parse to the same
    /// [`ast::MsOp`]. `neg|` / `this_or_next|` before the operation name become its flags
    /// (`lower/ms.rs` validates the name against the atlas and errors on an unknown operation).
    fn ms_stmt(&mut self) -> Result<Stmt, ()> {
        let start = self.bump().span; // `ms`
        let open = self.expect(Tok::LBrace, "'{' after `ms`")?;
        self.descend_block(open.span)?;
        let mut ops = Vec::new();
        let close = loop {
            self.skip_newlines();
            match &self.peek().tok {
                Tok::RBrace => break self.bump().span,
                Tok::Eof => {
                    self.error(open.span, "this `ms {` is never closed: expected '}'");
                    self.ascend_block();
                    return Err(());
                }
                _ => {}
            }
            match self.ms_op() {
                Ok(op) => ops.push(op),
                Err(()) => {
                    self.ascend_block();
                    return Err(());
                }
            }
        };
        self.ascend_block();
        if ops.is_empty() {
            self.warn(
                start,
                "this `ms { }` holds no operations: write the raw operations inside it, or remove it",
            );
        }
        Ok(Stmt::Ms {
            ops,
            span: join(start, close),
        })
    }

    /// One raw operation inside `ms { … }`: `(op, args…)` or `op(args…)`, with optional
    /// `neg|` / `this_or_next|` prefixes on the operation name (in either order, as the kit spells
    /// `this_or_next|neg|op`).
    fn ms_op(&mut self) -> Result<MsOp, ()> {
        let start = self.peek().span;
        let tuple = self.at(&Tok::LParen);
        if tuple {
            self.bump();
        }
        let (name, neg, this_or_next, _name_span) = self.ms_op_head()?;
        let mut args = Vec::new();
        let close = if tuple {
            // `(name, arg, …)`: the name is separated from its arguments by a comma.
            if self.at(&Tok::RParen) {
                self.bump().span
            } else {
                self.expect(Tok::Comma, "',' after the operation name")?;
                loop {
                    self.skip_newlines();
                    if self.at(&Tok::RParen) {
                        break self.bump().span;
                    }
                    args.push(self.ms_arg()?);
                    self.skip_newlines();
                    if self.at(&Tok::Comma) {
                        self.bump();
                        continue;
                    }
                    if self.at(&Tok::RParen) {
                        break self.bump().span;
                    }
                    self.expected("',' or ')' after an `ms { }` argument");
                    return Err(());
                }
            }
        } else {
            // `name(arg, …)`: the call-shaped spelling of the same tuple.
            self.expect(Tok::LParen, "'(' after the operation name")?;
            loop {
                self.skip_newlines();
                if self.at(&Tok::RParen) {
                    break self.bump().span;
                }
                args.push(self.ms_arg()?);
                self.skip_newlines();
                if self.at(&Tok::Comma) {
                    self.bump();
                    continue;
                }
                if self.at(&Tok::RParen) {
                    break self.bump().span;
                }
                self.expected("',' or ')' after an `ms { }` argument");
                return Err(());
            }
        };
        Ok(MsOp {
            name,
            neg,
            this_or_next,
            args,
            span: join(start, close),
        })
    }

    /// The head of a raw operation: `[neg|] [this_or_next|] op_name`. A prefix segment that is neither
    /// is an error here; the operation name itself is checked against the atlas at lowering.
    fn ms_op_head(&mut self) -> Result<(String, bool, bool, Span), ()> {
        let mut neg = false;
        let mut this_or_next = false;
        let mut segment = self.ident("an operation name")?;
        let start = segment.span;
        let mut end = segment.span;
        while self.at(&Tok::Pipe) {
            match segment.text.as_str() {
                "neg" => neg = true,
                "this_or_next" => this_or_next = true,
                other => {
                    self.error(
                        segment.span,
                        format!(
                            "unknown `ms {{ }}` prefix '{other}|': the only prefixes are `neg|` and `this_or_next|`"
                        ),
                    );
                    return Err(());
                }
            }
            self.bump(); // `|`
            segment = self.ident("an operation name after '|'")?;
            end = segment.span;
        }
        if self.at(&Tok::Dot) {
            self.error(
                segment.span,
                "an `ms { }` operation is a kit name (`agent_set_speed_modifier`), not a dotted path",
            );
            return Err(());
        }
        Ok((segment.text, neg, this_or_next, join(start, end)))
    }

    /// One argument of a raw operation. The prefix spellings are classified here (`:local`,
    /// `$global`, `regN`, `sN`, `posN` — inside `ms { }` those words are registers even if a UW local
    /// shares the name: this block is the kit's own spelling); anything else is parsed as an
    /// expression and classified at lowering (`lower/ms.rs` accepts the raw value forms and paths,
    /// and refuses richer expressions with a "compute it into a `let` first" error).
    fn ms_arg(&mut self) -> Result<MsArg, ()> {
        if self.at(&Tok::Colon) {
            self.bump();
            let name = self.ident("a local name after ':' (`:dest`)")?;
            return Ok(MsArg::Local(name.text));
        }
        let t = self.peek().clone();
        if let Tok::Word(word) = &t.tok {
            // `$name`: the lexer has no `$` token yet (lex.rs is another lane's file), so the `$` was
            // dropped as an unknown character and the word stands alone. When the byte right before
            // this word is that `$`, this is a verbatim global: take it, and drop its lex error.
            // K-item: give the lexer a `$name` token and delete this rescue.
            if self.src[..t.span.start].ends_with('$') {
                self.bump();
                self.drop_dollar_lex_error(t.span.line);
                return Ok(MsArg::Global(word.clone()));
            }
        }
        let e = self.expr()?;
        if let Expr::Path(path) = &e {
            if path.parts.len() == 1 {
                let text = &path.parts[0].text;
                let digits = |prefix: &str| -> Option<&str> {
                    text.strip_prefix(prefix)
                        .filter(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()))
                };
                if let Some(rest) = digits("reg") {
                    return match rest.parse::<u32>() {
                        Ok(n) if n <= u8::MAX as u32 => Ok(MsArg::Reg(n as u8)),
                        _ => {
                            self.error(
                                path.span,
                                format!("'{text}' is not a register: numeric registers are reg0..reg255"),
                            );
                            Err(())
                        }
                    };
                }
                if digits("s").is_some() {
                    return Ok(MsArg::StrReg(text.clone()));
                }
                if digits("pos").is_some() {
                    return Ok(MsArg::PosReg(text.clone()));
                }
            }
        }
        Ok(MsArg::Expr(e))
    }

    /// Drops the one lexer error for a `$` on `line` that [`Parser::ms_arg`] just consumed as a
    /// global's `$` (see the note there).
    fn drop_dollar_lex_error(&mut self, line: u32) {
        if let Some(at) = self
            .errors
            .iter()
            .position(|e| e.line == line && e.message == "unknown character '$'")
        {
            self.errors.remove(at);
        }
    }

    /// True when a dotted name followed by `(` starts at token `at` (`f(`, `mission.agent_killed(`).
    fn path_then_paren(&self, mut at: usize) -> bool {
        loop {
            if !matches!(self.toks.get(at).map(|t| &t.tok), Some(Tok::Word(_))) {
                return false;
            }
            match self.toks.get(at + 1).map(|t| &t.tok) {
                Some(Tok::Dot) => at += 2,
                Some(Tok::LParen) => return true,
                _ => return false,
            }
        }
    }

    fn if_stmt(&mut self) -> Result<Stmt, ()> {
        let start = self.bump().span;
        let cond = self.expr()?;
        let then = self.block()?;
        self.skip_newlines();
        let mut otherwise = None;
        if self.at_word("else") {
            self.bump();
            if self.at_word("if") {
                // An `else if` chain recurses straight through `if_stmt` (no block in
                // between), so it takes a level of the shared depth budget per link:
                // unguarded, a 20k-link chain built a 20k-deep `otherwise` nest no
                // stack could drop or walk.
                let at = self.peek().span;
                self.descend_block(at)?;
                let nested = self.if_stmt();
                self.ascend_block();
                otherwise = Some(vec![nested?]);
            } else {
                otherwise = Some(self.block()?);
            }
        }
        let end = otherwise
            .as_ref()
            .and_then(|b| b.last())
            .map(stmt_span)
            .or_else(|| then.last().map(stmt_span))
            .unwrap_or(cond.span());
        Ok(Stmt::If {
            cond,
            then,
            otherwise,
            span: join(start, end),
        })
    }

    /// `require <cond>` (SAL-B12): one statement, the condition an expression as in an `if` head.
    fn require_stmt(&mut self) -> Result<Stmt, ()> {
        let start = self.bump().span;
        let cond = self.expr()?;
        let span = join(start, cond.span());
        Ok(Stmt::Require { cond, span })
    }

    /// `attempt { … } else attempt { … } else { … }` (SAL-B12, G3a; the old front's §4.3 form):
    /// each block is one arm, the last one may be a plain `else { … }`. An arm carries no condition
    /// of its own — `else if` after an attempt block is refused with the fix (put `require` inside
    /// the arm). The loop is flat (no recursion per arm): the depth budget is spent by `block()`.
    fn attempt_stmt(&mut self) -> Result<Stmt, ()> {
        let start = self.bump().span;
        let mut arms = vec![self.block()?];
        loop {
            // `else` may follow the `}` directly or on the next line.
            let save = self.pos;
            self.skip_newlines();
            if !self.at_word("else") {
                self.pos = save;
                break;
            }
            self.bump();
            // `elif` is no word of the language: probed only to refuse it with the fix named.
            if self.at_word("if") || matches!(&self.peek().tok, Tok::Word(w) if w == "elif") {
                let at = self.peek().span;
                self.error(
                    at,
                    "`else if` cannot follow an `attempt` block\n\
                     help: write `else attempt { ... }` here and put `require <condition>` inside the arm",
                );
                return Err(());
            }
            if self.at_word("attempt") {
                self.bump();
                arms.push(self.block()?);
                continue;
            }
            arms.push(self.block()?);
            break;
        }
        let end = arms
            .iter()
            .rev()
            .find_map(|arm| arm.last())
            .map(stmt_span)
            .unwrap_or(start);
        Ok(Stmt::Attempt {
            arms,
            span: join(start, end),
        })
    }

    fn for_stmt(&mut self) -> Result<Stmt, ()> {
        let start = self.bump().span;
        let var = self.ident("a name")?;
        if !self.at_word("in") {
            self.expected("'in'");
            return Err(());
        }
        self.bump();
        let mut iter = self.expr()?;
        if self.at(&Tok::DotDot) {
            // `for i in lo..hi`: the same range as the tuple form `(lo, hi)`, upper bound excluded.
            self.bump();
            let hi = self.expr()?;
            let span = join(iter.span(), hi.span());
            iter = Expr::Tuple {
                items: vec![iter, hi],
                span,
            };
        }
        let filter = if self.at_word("where") {
            self.bump();
            Some(self.expr()?)
        } else {
            None
        };
        let body = self.block()?;
        let end = body.last().map(stmt_span).unwrap_or(iter.span());
        Ok(Stmt::For {
            var,
            iter,
            filter,
            body,
            span: join(start, end),
        })
    }

    /// `while <cond> (max <count>)? { … }` inside a block: a loop that runs while the condition holds, at most
    /// `max` turns (DIL_V1 §6).
    fn while_stmt(&mut self) -> Result<Stmt, ()> {
        let start = self.bump().span;
        let cond = self.expr()?;
        let max = if self.at_word("max") {
            self.bump();
            Some(self.expr()?)
        } else {
            None
        };
        let body = self.block()?;
        let end = body.last().map(stmt_span).unwrap_or(cond.span());
        Ok(Stmt::While {
            cond,
            max,
            body,
            span: join(start, end),
        })
    }

    // ------------------------------------------------------------ expressions

    fn expr(&mut self) -> Result<Expr, ()> {
        Ok(self.expr_d()?.0)
    }

    /// One whole expression and the depth of the tree it built (a leaf is 0, each wrapper
    /// node — `Binary`, `Unary`, `Call`, tuple, … — adds one over its deepest child); see
    /// [`MAX_EXPR_DEPTH`]. The precedence readers below all return this pair, so a deep
    /// subtree composed through parentheses refutes the next wrapper *before* it is built,
    /// at whatever level the composition crosses. Callers that only need the tree use
    /// [`Parser::expr`], which discards the depth the readers already checked.
    fn expr_d(&mut self) -> Result<(Expr, usize), ()> {
        let span = self.peek().span;
        self.descend(span)?;
        let expr = self.or_expr();
        self.ascend();
        expr
    }

    fn or_expr(&mut self) -> Result<(Expr, usize), ()> {
        // Each `or` makes the value one level deeper (the left spine): the loop counts its
        // own chain (`MAX_SPINE`), and every wrap is checked against the composed tree
        // depth (`MAX_EXPR_DEPTH`) before it is built — a chain of thousands must be
        // refused, not built into a tree nobody can drop.
        let (mut left, mut left_depth) = self.and_expr()?;
        let mut terms = 0usize;
        while self.at_word("or") {
            let at = self.peek().span;
            self.bump();
            self.skip_newlines();
            terms += 1;
            if terms > MAX_SPINE {
                return self.refuse_too_deep(at);
            }
            let (right, right_depth) = self.and_expr()?;
            let depth = left_depth.max(right_depth) + 1;
            if depth > MAX_EXPR_DEPTH {
                return self.refuse_too_deep(join(left.span(), right.span()));
            }
            left_depth = depth;
            left = binary(BinOp::Or, left, right);
        }
        Ok((left, left_depth))
    }

    fn and_expr(&mut self) -> Result<(Expr, usize), ()> {
        let (mut left, mut left_depth) = self.not_expr()?;
        let mut terms = 0usize;
        while self.at_word("and") {
            let at = self.peek().span;
            self.bump();
            self.skip_newlines();
            terms += 1;
            if terms > MAX_SPINE {
                return self.refuse_too_deep(at);
            }
            let (right, right_depth) = self.not_expr()?;
            let depth = left_depth.max(right_depth) + 1;
            if depth > MAX_EXPR_DEPTH {
                return self.refuse_too_deep(join(left.span(), right.span()));
            }
            left_depth = depth;
            left = binary(BinOp::And, left, right);
        }
        Ok((left, left_depth))
    }

    fn not_expr(&mut self) -> Result<(Expr, usize), ()> {
        if self.at_word("not") {
            let start = self.bump().span;
            self.descend(start)?;
            let inner = self.not_expr();
            self.ascend();
            let (expr, inner_depth) = inner?;
            let span = join(start, expr.span());
            let depth = inner_depth + 1;
            if depth > MAX_EXPR_DEPTH {
                return self.refuse_too_deep(span);
            }
            return Ok((
                Expr::Unary {
                    neg: false,
                    not: true,
                    expr: Box::new(expr),
                    span,
                },
                depth,
            ));
        }
        self.cmp_expr()
    }

    /// One comparison at most (DIL_V1 §3 `cmp_expr`): `a < b < c` is an error, not `(a < b) < c`.
    fn cmp_expr(&mut self) -> Result<(Expr, usize), ()> {
        let (left, left_depth) = self.bit_expr()?;
        let Some(op) = cmp_op(&self.peek().tok) else {
            return Ok((left, left_depth));
        };
        self.bump();
        self.skip_newlines();
        let (right, right_depth) = self.bit_expr()?;
        if cmp_op(&self.peek().tok).is_some() {
            let span = self.peek().span;
            self.error(
                span,
                "comparisons do not chain: `a < b < c` would compare the yes/no of `a < b` with `c`
write `a < b and b < c`",
            );
            return Err(());
        }
        let depth = left_depth.max(right_depth) + 1;
        if depth > MAX_EXPR_DEPTH {
            return self.refuse_too_deep(join(left.span(), right.span()));
        }
        Ok((binary(op, left, right), depth))
    }

    /// `&`, `|`, `^`, `<<`, `>>` on whole numbers, all one level between comparison and `+`/`-` (DIL_V1 §3).
    fn bit_expr(&mut self) -> Result<(Expr, usize), ()> {
        let (mut left, mut left_depth) = self.add_expr()?;
        let mut terms = 0usize;
        loop {
            let op = match self.peek().tok {
                Tok::Amp => BinOp::BitAnd,
                Tok::Pipe => BinOp::BitOr,
                Tok::Caret => BinOp::BitXor,
                Tok::Shl => BinOp::Shl,
                Tok::Shr => BinOp::Shr,
                _ => return Ok((left, left_depth)),
            };
            let op_span = self.peek().span;
            self.bump();
            self.skip_newlines();
            terms += 1;
            if terms > MAX_SPINE {
                return self.refuse_too_deep(op_span);
            }
            let (right, right_depth) = self.add_expr()?;
            if matches!(op, BinOp::Shl | BinOp::Shr) {
                self.check_shift(whole_number(&left), whole_number(&right), op, op_span);
            }
            let depth = left_depth.max(right_depth) + 1;
            if depth > MAX_EXPR_DEPTH {
                return self.refuse_too_deep(join(left.span(), right.span()));
            }
            left_depth = depth;
            left = binary(op, left, right);
        }
    }

    /// The shift range is checked here, on the two written constants, so `0 << 70` is refused as well: the
    /// lowerer only folds when both sides are constants, and `0 << 70` there is 0. The rules are the lowerer's:
    /// a shift moves 0 to 62 places, and its result must fit the engine's 64-bit number (in thousandths).
    fn check_shift(&mut self, left: Option<i64>, right: Option<i64>, op: BinOp, span: Span) {
        let (Some(a), Some(n)) = (left, right) else {
            return;
        };
        let (a, n) = (a / 1000, n / 1000);
        if !(0..63).contains(&n) {
            self.error(span, &format!("a shift moves 0 to 62 places, not {n}"));
            return;
        }
        let value = if op == BinOp::Shl { a << n } else { a >> n };
        if value.checked_mul(1000).is_none() {
            self.error(span, "this number is too large for the engine");
        }
    }

    fn add_expr(&mut self) -> Result<(Expr, usize), ()> {
        let (mut left, mut left_depth) = self.mul_expr()?;
        let mut terms = 0usize;
        loop {
            let op = match self.peek().tok {
                Tok::Plus => BinOp::Add,
                Tok::Minus => BinOp::Sub,
                _ => return Ok((left, left_depth)),
            };
            let at = self.peek().span;
            self.bump();
            self.skip_newlines();
            terms += 1;
            if terms > MAX_SPINE {
                return self.refuse_too_deep(at);
            }
            let (right, right_depth) = self.mul_expr()?;
            let depth = left_depth.max(right_depth) + 1;
            if depth > MAX_EXPR_DEPTH {
                return self.refuse_too_deep(join(left.span(), right.span()));
            }
            left_depth = depth;
            left = binary(op, left, right);
        }
    }

    fn mul_expr(&mut self) -> Result<(Expr, usize), ()> {
        let (mut left, mut left_depth) = self.unary_expr()?;
        let mut terms = 0usize;
        loop {
            let op = match self.peek().tok {
                Tok::Star => BinOp::Mul,
                Tok::Slash => BinOp::Div,
                Tok::Rem => BinOp::Rem,
                _ => return Ok((left, left_depth)),
            };
            let at = self.peek().span;
            self.bump();
            self.skip_newlines();
            terms += 1;
            if terms > MAX_SPINE {
                return self.refuse_too_deep(at);
            }
            let (right, right_depth) = self.unary_expr()?;
            let depth = left_depth.max(right_depth) + 1;
            if depth > MAX_EXPR_DEPTH {
                return self.refuse_too_deep(join(left.span(), right.span()));
            }
            left_depth = depth;
            left = binary(op, left, right);
        }
    }

    fn unary_expr(&mut self) -> Result<(Expr, usize), ()> {
        if self.at(&Tok::Minus) {
            let start = self.bump().span;
            self.descend(start)?;
            let inner = self.unary_expr();
            self.ascend();
            let (expr, inner_depth) = inner?;
            let span = join(start, expr.span());
            let depth = inner_depth + 1;
            if depth > MAX_EXPR_DEPTH {
                return self.refuse_too_deep(span);
            }
            return Ok((
                Expr::Unary {
                    neg: true,
                    not: false,
                    expr: Box::new(expr),
                    span,
                },
                depth,
            ));
        }
        let (expr, depth) = self.primary()?;
        if self.at(&Tok::LBracket) {
            let Expr::Path(list) = expr else {
                self.error(expr.span(), "only a list's name can take `[…]`");
                return Err(());
            };
            self.bump();
            let (index, index_depth) = self.expr_d()?;
            let close = self.expect(Tok::RBracket, "']'")?;
            let span = join(list.span, close.span);
            let depth = index_depth + 1;
            if depth > MAX_EXPR_DEPTH {
                return self.refuse_too_deep(span);
            }
            return Ok((
                Expr::Index {
                    list,
                    index: Box::new(index),
                    span,
                },
                depth,
            ));
        }
        if self.at(&Tok::LParen) {
            let callee = match expr {
                Expr::Path(path) => path,
                other => {
                    let span = other.span();
                    self.error(span, "only a name can be called, this is a value");
                    return Err(());
                }
            };
            let (call, depth) = self.call(callee)?;
            return Ok((Expr::Call(call), depth));
        }
        Ok((expr, depth))
    }

    fn primary(&mut self) -> Result<(Expr, usize), ()> {
        let t = self.peek().clone();
        match t.tok {
            Tok::Num(milli) => {
                self.bump();
                Ok((
                    Expr::Number {
                        milli,
                        span: t.span,
                    },
                    0,
                ))
            }
            Tok::Percent(value) => {
                self.bump();
                Ok((
                    Expr::Percent {
                        value,
                        span: t.span,
                    },
                    0,
                ))
            }
            Tok::Rate { milli, unit } => {
                self.bump();
                Ok((
                    Expr::Rate {
                        milli,
                        unit,
                        span: t.span,
                    },
                    0,
                ))
            }
            Tok::Duration { milli, unit } => {
                self.bump();
                Ok((
                    Expr::Duration {
                        milli,
                        unit,
                        span: t.span,
                    },
                    0,
                ))
            }
            Tok::Color(rgb) => {
                self.bump();
                Ok((Expr::Color { rgb, span: t.span }, 0))
            }
            Tok::Str { start, end } => {
                let start_line = t.span.line;
                self.bump();
                self.text(start, end, start_line)
            }
            Tok::Word(word) => match word.as_str() {
                "true" => {
                    self.bump();
                    Ok((
                        Expr::Bool {
                            value: true,
                            span: t.span,
                        },
                        0,
                    ))
                }
                "false" => {
                    self.bump();
                    Ok((
                        Expr::Bool {
                            value: false,
                            span: t.span,
                        },
                        0,
                    ))
                }
                // `start f(x)`: only when a call follows, so a variable may still be called `start`
                "start" if self.path_then_paren(self.pos + 1) => {
                    self.bump();
                    let callee = self.path()?;
                    let (call, call_depth) = self.call(callee)?;
                    let span = join(t.span, call.span);
                    let depth = call_depth + 1;
                    if depth > MAX_EXPR_DEPTH {
                        return self.refuse_too_deep(span);
                    }
                    Ok((Expr::Start { call, span }, depth))
                }
                // `wait f(x)`: likewise
                "wait" if self.path_then_paren(self.pos + 1) => {
                    self.bump();
                    let callee = self.path()?;
                    let (call, call_depth) = self.call(callee)?;
                    let span = join(t.span, call.span);
                    let depth = call_depth + 1;
                    if depth > MAX_EXPR_DEPTH {
                        return self.refuse_too_deep(span);
                    }
                    Ok((Expr::Wait { call, span }, depth))
                }
                // `after <delay> { … }` as a value (D4k sugar): only in the guarded shapes of
                // `starts_after_expr` — a literal duration or one bare name, then the block — so
                // a variable called `after` (read, written, called, indexed) stays a place.
                // Statement position is not this arm: `stmt` reads a leading `after` itself.
                "after" if self.starts_after_expr() => {
                    self.bump();
                    let (delay, delay_depth) = self.expr_d()?;
                    let body = self.block()?;
                    let end = body.last().map(stmt_span).unwrap_or_else(|| delay.span());
                    let span = join(t.span, end);
                    // The body's own expressions were each depth-checked at their own
                    // root and its blocks took shared-budget levels, so this node's
                    // contribution over the delay is the one wrapper counted here.
                    let depth = delay_depth + 1;
                    if depth > MAX_EXPR_DEPTH {
                        return self.refuse_too_deep(span);
                    }
                    Ok((
                        Expr::After {
                            delay: Box::new(delay),
                            body,
                            span,
                        },
                        depth,
                    ))
                }
                // `fn(x: number) -> number { … }` as a value (K-D3, fn-degeri-tasarimi §2.3):
                // desugars to a synthetic named function (`__anon<N>`, collected on the parser
                // and appended to the file's items), so the value is that script's index
                // exactly like a named fn's (slice 1) and every call route works unchanged.
                // Only when `(` follows, so any other use of the word `fn` as a name keeps
                // working. The body is a plain function body: it sees its params, top-level
                // vars (globals) and records — never the enclosing function's locals, which
                // read as unknown names there (a capture is refused loud, not silently
                // misbound; Warband scripts have no environment to capture into). Defaults
                // make no sense on a value (every value call passes all arguments), so a
                // written one is refused by name.
                "fn" if matches!(self.toks.get(self.pos + 1).map(|t| &t.tok), Some(Tok::LParen)) => {
                    self.bump();
                    let (params, param_kinds, param_defaults, ret_kind, ret_tuple, close_span) =
                        self.fn_signature()?;
                    if param_defaults.iter().any(Option::is_some) {
                        self.error(
                            t.span,
                            "an anonymous fn takes no parameter defaults: a function value is always called with every argument",
                        );
                        return Err(());
                    }
                    let body = self.block()?;
                    let end = body.last().map(stmt_span).unwrap_or(close_span);
                    let name = Ident {
                        text: format!("__anon{}", self.anon_next),
                        span: t.span,
                    };
                    self.anon_next += 1;
                    self.anon_fns.push(Item::Fn {
                        inline: false,
                        name: name.clone(),
                        params,
                        param_kinds,
                        param_defaults,
                        ret_kind,
                        ret_tuple,
                        max: None,
                        body,
                        span: join(t.span, end),
                    });
                    Ok((Expr::Path(Path { parts: vec![name], span: t.span }), 1))
                }
                _ => match AggKind::from_word(&word) {
                    Some(kind) if self.starts_aggregate(kind) => self.aggregate(kind),
                    _ => Ok((Expr::Path(self.path()?), 0)),
                },
            },
            Tok::LParen => self.tuple_or_paren(),
            _ => {
                self.expected("a value");
                Err(())
            }
        }
    }

    /// True when `count`/`any`/`all` with a name, or `sum`/`min`/`max` with a value, opens an aggregate rather
    /// than naming something: the words are only keywords in that place (DIL_V1 §2), so `let count = 0` and
    /// `count += 1` keep working. `count|any|all` need a name next (`count a …`); `sum|min|max` a value next
    /// that is not an operator or a call/field of the word itself (`max(a, b)`, `max.x`, `sum > 0`). The value
    /// may go on after a parenthesis (`sum (i+1) * 2 for i in …`), so a `for` later on the line decides.
    fn starts_aggregate(&self, kind: AggKind) -> bool {
        let Some(next) = self.toks.get(self.pos + 1) else {
            return false;
        };
        let starts_value = match &next.tok {
            // `let count = 0`: a name follows that is clearly not a value (`count and …`, `count in …`).
            // A clause word (`while count max 10`, `every count when sneaking`) also means a plain name,
            // unless a value-taking word can fold it (`sum max for i in …`).
            Tok::Word(w) => {
                !ends_value_word(w)
                    && (!opens_clause(w)
                        || (kind.takes_value() && self.for_later_on_line(self.pos + 1)))
            }
            Tok::Num(_)
            | Tok::Percent(_)
            | Tok::Rate { .. }
            | Tok::Duration { .. }
            | Tok::Color(_)
            | Tok::Str { .. } => kind.takes_value(),
            // `sum -i for i in …` folds; `sum - 1` is a name minus one (no `for` on the line)
            Tok::Minus => kind.takes_value() && self.for_later_on_line(self.pos + 1),
            // `sum (i+1) * 2 for i in …` is a fold, `max(a, b)` a call: the `for` decides
            Tok::LParen => kind.takes_value() && self.for_later_on_line(self.pos + 1),
            _ => false,
        };
        if !starts_value {
            return false;
        }
        if kind.takes_value() {
            return true;
        }
        // `count a in …`: a name, then `in` (or a word that is clearly not an operator, reported below)
        matches!(&next.tok, Tok::Word(_))
    }

    /// True when a `for` comes after `from`, before the line ends or a block opens or closes.
    fn for_later_on_line(&self, from: usize) -> bool {
        for t in self.toks.iter().skip(from) {
            match &t.tok {
                Tok::Word(w) if w == "for" => return true,
                Tok::Newline | Tok::LBrace | Tok::RBrace | Tok::Eof => return false,
                _ => {}
            }
        }
        false
    }

    /// `count v in S [where c]` / `sum e for v in S [where c]` (DIL_V1 §3 `aggregate`). `S` is what `for` takes.
    fn aggregate(&mut self, kind: AggKind) -> Result<(Expr, usize), ()> {
        let span = self.peek().span;
        self.descend(span)?;
        let expr = self.aggregate_inner(kind);
        self.ascend();
        expr
    }

    fn aggregate_inner(&mut self, kind: AggKind) -> Result<(Expr, usize), ()> {
        let start = self.bump().span;
        let word = kind.word();
        let mut deepest = 0usize;
        let value = if kind.takes_value() {
            let (value, value_depth) = self.add_expr()?;
            deepest = deepest.max(value_depth);
            if !self.at_word("for") {
                let t = self.peek().clone();
                let found = describe(&t.tok);
                self.error(
                    t.span,
                    format!("expected 'for' after the value of `{word}`, found {found}: write `{word} a.hp for a in agent where …`"),
                );
                return Err(());
            }
            self.bump();
            Some(Box::new(value))
        } else {
            None
        };
        let var = self.ident("a name")?;
        if !self.at_word("in") {
            let t = self.peek().clone();
            let found = describe(&t.tok);
            let example = if kind.takes_value() {
                format!("{word} … for {} in agent where …", var.text)
            } else {
                format!("{word} {} in agent where …", var.text)
            };
            self.error(
                t.span,
                format!(
                    "expected 'in' after `{word} … {}`, found {found}: write `{example}`",
                    var.text
                ),
            );
            return Err(());
        }
        self.bump();
        // `range = expr ".." expr` (DIL_V1 §3): a bit operation belongs to the bound, so
        // `count i in 0..3 << 1` counts over `0..(3 << 1)`, exactly as `for i in 0..3 << 1` does. It is
        // not `(count i in 0..3) << 1`; write the parentheses when the count itself must be shifted.
        // The level stops at comparisons, so `count i in 0..3 > 1` still compares the count.
        let (mut iter, mut iter_depth) = self.bit_expr()?;
        if self.at(&Tok::DotDot) {
            // `lo..hi`: the same range as `for i in lo..hi`, upper bound excluded.
            self.bump();
            let (hi, hi_depth) = self.bit_expr()?;
            let span = join(iter.span(), hi.span());
            iter_depth = iter_depth.max(hi_depth) + 1;
            iter = Expr::Tuple {
                items: vec![iter, hi],
                span,
            };
        }
        deepest = deepest.max(iter_depth);
        let mut end = iter.span();
        let filter = if self.at_word("where") {
            self.bump();
            // the condition takes `and`/`or`/`not` and comparisons, as after `for … where`; so it runs to the end
            // of the expression: `(count a in agent where a.is_alive) > 3` compares the count
            let (filter, filter_depth) = self.expr_d()?;
            deepest = deepest.max(filter_depth);
            end = filter.span();
            Some(Box::new(filter))
        } else {
            None
        };
        let span = join(start, end);
        let depth = deepest + 1;
        if depth > MAX_EXPR_DEPTH {
            return self.refuse_too_deep(span);
        }
        Ok((
            Expr::Aggregate {
                kind,
                value,
                var,
                iter: Box::new(iter),
                filter,
                span,
            },
            depth,
        ))
    }

    /// `(expr)` is just that expression; `(expr, expr, …)` is a tuple.
    fn tuple_or_paren(&mut self) -> Result<(Expr, usize), ()> {
        let open = self.bump().span;
        self.skip_newlines();
        if self.at(&Tok::RParen) {
            let close = self.bump().span;
            return Ok((
                Expr::Tuple {
                    items: Vec::new(),
                    span: join(open, close),
                },
                0,
            ));
        }
        let (first, first_depth) = self.expr_d()?;
        self.skip_newlines();
        if !self.at(&Tok::Comma) {
            self.expect(Tok::RParen, "')'")?;
            // A parenthesised expression adds no node, so it adds no depth either:
            // the depth that composes through parentheses is the inner tree's own,
            // carried out by these pairs.
            return Ok((first, first_depth));
        }
        let mut items = vec![first];
        let mut deepest = first_depth;
        while self.at(&Tok::Comma) {
            self.bump();
            self.skip_newlines();
            let (item, item_depth) = self.expr_d()?;
            deepest = deepest.max(item_depth);
            items.push(item);
            self.skip_newlines();
        }
        let close = self.expect(Tok::RParen, "')' or ','")?;
        let span = join(open, close.span);
        let depth = deepest + 1;
        if depth > MAX_EXPR_DEPTH {
            return self.refuse_too_deep(span);
        }
        Ok((Expr::Tuple { items, span }, depth))
    }

    /// `path "(" (expr ("," expr)*)? ")"`. Returns the call and its built depth (one
    /// wrapper over its deepest argument); statement-position callers discard the depth,
    /// which this reader has already checked against [`MAX_EXPR_DEPTH`].
    fn call(&mut self, callee: Path) -> Result<(Call, usize), ()> {
        let open = self.expect(Tok::LParen, "'('")?;
        let mut args = Vec::new();
        let mut deepest = 0usize;
        let mut names = Vec::new();
        self.skip_newlines();
        if !self.at(&Tok::RParen) {
            loop {
                // `mult = 2`: a named argument (DIL_V1 §2 `arg`)
                let named = matches!(self.toks.get(self.pos).map(|t| &t.tok), Some(Tok::Word(_)))
                    && matches!(
                        self.toks.get(self.pos + 1).map(|t| &t.tok),
                        Some(Tok::Assign)
                    );
                if named {
                    names.push(Some(self.ident("an argument name")?));
                    self.bump();
                } else {
                    names.push(None);
                }
                let (arg, arg_depth) = self.expr_d()?;
                deepest = deepest.max(arg_depth);
                args.push(arg);
                self.skip_newlines();
                if self.at(&Tok::Comma) {
                    self.bump();
                    self.skip_newlines();
                } else {
                    break;
                }
            }
        }
        let close = self.expect(Tok::RParen, "')' after the arguments")?;
        let span = join(join(callee.span, open.span), close.span);
        let depth = if args.is_empty() { 0 } else { deepest + 1 };
        if depth > MAX_EXPR_DEPTH {
            return self.refuse_too_deep(span);
        }
        Ok((
            Call {
                callee,
                args,
                names,
                span,
            },
            depth,
        ))
    }

    // ------------------------------------------------------------ text with `{expr}`

    /// `"a {expr} b"` → [`TextPart`]s: literal text and expressions alternate (§2). `start_line` is
    /// the string token's own line, so a position inside the string is `start_line` plus the newlines
    /// in `[start..pos]` — never a rescan of the file from the top per interpolation.
    fn text(&mut self, start: usize, end: usize, start_line: u32) -> Result<(Expr, usize), ()> {
        let mut parts: Vec<TextPart> = Vec::new();
        let mut deepest = 0usize;
        let mut has_expr = false;
        let mut literal = String::new();
        let mut i = start;
        while i < end {
            let c = self.src[i..].chars().next().unwrap_or(' ');
            match c {
                '\\' => {
                    let esc_at = i;
                    let next_at = i + 1;
                    let Some(esc) = self.src[next_at..end].chars().next() else {
                        self.error(
                            Span {
                                start: esc_at,
                                end: next_at,
                                line: start_line + self.src[start..esc_at].matches('\n').count() as u32,
                            },
                            "'\\' at the end of a text",
                        );
                        i = next_at;
                        continue;
                    };
                    let decoded = match esc {
                        'n' => Some('\n'),
                        't' => Some('\t'),
                        '"' => Some('"'),
                        '\\' => Some('\\'),
                        '{' => Some('{'),
                        '}' => Some('}'),
                        _ => None,
                    };
                    match decoded {
                        Some(ch) => literal.push(ch),
                        None => {
                            let line = start_line + self.src[start..esc_at].matches('\n').count() as u32;
                            self.error(
                                Span {
                                    start: esc_at,
                                    end: next_at + esc.len_utf8(),
                                    line,
                                },
                                format!(
                                    "unknown escape '\\{esc}': use \\n, \\t, \\\", \\\\ or \\{{"
                                ),
                            );
                            literal.push(esc);
                        }
                    }
                    i = next_at + esc.len_utf8();
                }
                '{' => {
                    if !literal.is_empty() {
                        parts.push(TextPart::Literal(std::mem::take(&mut literal)));
                    }
                    let Some(close) = matching_brace(self.src, i) else {
                        self.error(
                            Span {
                                start: i,
                                end: i + 1,
                                line: start_line + self.src[start..i].matches('\n').count() as u32,
                            },
                            "this '{' in a text is never closed: expected '}'",
                        );
                        i = end;
                        continue;
                    };
                    let inner = i + 1;
                    let line = start_line + self.src[start..inner].matches('\n').count() as u32;
                    let (toks, errors, warnings) = lex_from(self.file, self.src, inner, close, line);
                    let mut sub = Parser {
                        file: self.file,
                        src: self.src,
                        toks,
                        pos: 0,
                        errors,
                        warnings,
                        imports: Vec::new(),
                        // A text inside a text's `{…}` continues the same nesting, so the depth limit holds there too.
                        depth: self.depth,
                        // Anonymous fns inside the interpolation register on the sub-parser and
                        // merge back below (same numbering sequence as the outer file).
                        anon_fns: Vec::new(),
                        anon_next: self.anon_next,
                        ct_consts: BTreeMap::new(),
                    };
                    match sub.expr_d() {
                        Ok((expr, expr_depth)) => {
                            has_expr = true;
                            deepest = deepest.max(expr_depth);
                            if !sub.at(&Tok::Eof) {
                                let t = sub.peek().clone();
                                let found = describe(&t.tok);
                                sub.error(
                                    t.span,
                                    format!(
                                        "expected '}}' after this value in the text, found {found}"
                                    ),
                                );
                            }
                            parts.push(TextPart::Expr(expr));
                        }
                        Err(()) => {}
                    }
                    self.errors.append(&mut sub.errors);
                    self.warnings.append(&mut sub.warnings);
                    self.anon_fns.append(&mut sub.anon_fns);
                    self.anon_next = sub.anon_next;
                    i = close + 1;
                }
                _ => {
                    literal.push(c);
                    i += c.len_utf8();
                }
            }
        }
        if !literal.is_empty() {
            parts.push(TextPart::Literal(literal));
        }
        // The span covers the quotes too, like the other literals (`start` is just after the opening one).
        let span = Span {
            start: start.saturating_sub(1),
            end: end + 1,
            line: start_line,
        };
        let depth = if has_expr { deepest + 1 } else { 0 };
        if depth > MAX_EXPR_DEPTH {
            return self.refuse_too_deep(span);
        }
        Ok((Expr::Text { parts, span }, depth))
    }
}

/// Byte offset of the `}` matching the `{` at `open`, skipping quoted text.
fn matching_brace(text: &str, open: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut i = open;
    while i < text.len() {
        let c = text[i..].chars().next()?;
        match c {
            '\\' => {
                i += 1;
                if let Some(next) = text[i..].chars().next() {
                    i += next.len_utf8();
                }
            }
            '"' => {
                i += 1;
                while let Some(c) = text[i..].chars().next() {
                    i += c.len_utf8();
                    match c {
                        '\\' => {
                            if let Some(next) = text[i..].chars().next() {
                                i += next.len_utf8();
                            }
                        }
                        '"' => break,
                        _ => {}
                    }
                }
            }
            '{' => {
                depth += 1;
                i += 1;
            }
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
                i += 1;
            }
            _ => i += c.len_utf8(),
        }
    }
    None
}

fn cmp_op(tok: &Tok) -> Option<BinOp> {
    Some(match tok {
        Tok::EqEq => BinOp::Eq,
        Tok::NotEq => BinOp::Ne,
        Tok::Lt => BinOp::Lt,
        Tok::Le => BinOp::Le,
        Tok::Gt => BinOp::Gt,
        Tok::Ge => BinOp::Ge,
        _ => return None,
    })
}

fn stmt_span(stmt: &Stmt) -> Span {
    match stmt {
        Stmt::Let { span, .. }
        | Stmt::LetTuple { span, .. }
        | Stmt::LetList { span, .. }
        | Stmt::Assign { span, .. }
        | Stmt::SetIndex { span, .. }
        | Stmt::If { span, .. }
        | Stmt::For { span, .. }
        | Stmt::While { span, .. }
        | Stmt::Break { span }
        | Stmt::Continue { span }
        | Stmt::Return { span, .. }
        | Stmt::After { span, .. }
        | Stmt::Cancel { span, .. }
        | Stmt::Wait { span, .. }
        | Stmt::Start { span, .. }
        | Stmt::Ms { span, .. }
        | Stmt::Require { span, .. }
        | Stmt::Attempt { span, .. }
        | Stmt::Emit { span, .. } => *span,
        Stmt::Call(call) => call.span,
    }
}

/// `a and b`.
fn and(left: Expr, right: Expr) -> Expr {
    let span = join(left.span(), right.span());
    Expr::Binary {
        op: BinOp::And,
        left: Box::new(left),
        right: Box::new(right),
        span,
    }
}

/// One constant value an item-level `for` binds its name to (`for i in 0..3`).
#[derive(Debug, Clone)]
enum CtVal {
    Number(i64),
    Text(String),
    Bool(bool),
}

impl CtVal {
    /// The text substituted into an identity template (`guard_{i}`) and `"{i}"` text.
    fn text(&self) -> String {
        match self {
            CtVal::Number(milli) => record_milli(*milli),
            CtVal::Text(text) => text.clone(),
            CtVal::Bool(value) => value.to_string(),
        }
    }

    fn expr(&self, span: Span) -> Expr {
        match self {
            CtVal::Number(milli) => Expr::Number { milli: *milli, span },
            CtVal::Text(text) => Expr::Text {
                parts: vec![TextPart::Literal(text.clone())],
                span,
            },
            CtVal::Bool(value) => Expr::Bool { value: *value, span },
        }
    }
}

/// A literal constant value of an item-level `for` list/range bound.
fn const_value(expr: &Expr) -> Option<CtVal> {
    const_value_with(expr, &BTreeMap::new())
}

fn const_value_with(expr: &Expr, env: &BTreeMap<String, CtVal>) -> Option<CtVal> {
    match expr {
        Expr::Number { milli, .. } => Some(CtVal::Number(*milli)),
        Expr::Bool { value, .. } => Some(CtVal::Bool(*value)),
        Expr::Unary { neg: true, expr, .. } => match &**expr {
            Expr::Number { milli, .. } => Some(CtVal::Number(-*milli)),
            _ => None,
        },
        Expr::Path(path) if path.parts.len() == 1 => env.get(&path.parts[0].text).cloned(),
        Expr::Text { parts, .. } if parts.iter().all(|part| matches!(part, TextPart::Literal(_))) => {
            let mut out = String::new();
            for part in parts {
                if let TextPart::Literal(text) = part {
                    out.push_str(text);
                }
            }
            Some(CtVal::Text(out))
        }
        _ => None,
    }
}

/// A whole-number bound of an item-level `for` range (`0..3`).
fn const_int_with(expr: &Expr, env: &BTreeMap<String, CtVal>) -> Option<i64> {
    match expr {
        Expr::Number { milli, .. } if milli % 1000 == 0 => Some(milli / 1000),
        Expr::Unary { neg: true, expr, .. } => match &**expr {
            Expr::Number { milli, .. } if milli % 1000 == 0 => Some(-(milli / 1000)),
            _ => None,
        },
        Expr::Path(path) if path.parts.len() == 1 => match env.get(&path.parts[0].text) {
            Some(CtVal::Number(milli)) if milli % 1000 == 0 => Some(milli / 1000),
            _ => None,
        },
        _ => None,
    }
}

/// Substitutes `{name}` occurrences inside an identity template (`guard_{i}`).
fn substitute_template(text: &str, name: &str, value: &CtVal) -> String {
    if !text.contains('{') {
        return text.to_owned();
    }
    let mut out = String::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let Some(close) = after.find('}') else {
            out.push_str(&rest[open..]);
            return out;
        };
        let inner = after[..close].trim();
        if inner == name {
            out.push_str(&value.text());
        } else {
            out.push('{');
            out.push_str(&after[..close]);
            out.push('}');
        }
        rest = &after[close + 1..];
    }
    out.push_str(rest);
    out
}

/// Substitutes a loop name in one already-parsed item (item-level compile-time `for`).
fn substitute_item(item: &mut Item, name: &str, value: &CtVal) {
    match item {
        Item::NewRecord { id, body, handlers, .. } => {
            id.text = substitute_template(&id.text, name, value);
            for (_, expr) in body.iter_mut() {
                substitute_expr(expr, name, value);
            }
            for handler in handlers {
                match handler {
                    ast::RecordHandler::On { when, body, .. } => {
                        if let Some(when) = when {
                            substitute_expr(when, name, value);
                        }
                        substitute_block(body, name, value);
                    }
                    ast::RecordHandler::Every { period, when, body, .. } => {
                        substitute_expr(period, name, value);
                        if let Some(when) = when {
                            substitute_expr(when, name, value);
                        }
                        substitute_block(body, name, value);
                    }
                }
            }
        }
        Item::Const { value: const_value, .. } => {
            substitute_expr(const_value, name, value);
        }
        Item::Var(decl) => {
            if let Some(init) = &mut decl.init {
                substitute_expr(init, name, value);
            }
            if let Some((lo, hi)) = &mut decl.range {
                substitute_expr(lo, name, value);
                substitute_expr(hi, name, value);
            }
        }
        Item::Fn { param_defaults, max, body, .. } => {
            for default in param_defaults.iter_mut().flatten() {
                substitute_expr(default, name, value);
            }
            if let Some(max) = max {
                substitute_expr(max, name, value);
            }
            substitute_block(body, name, value);
        }
        Item::On { when, body, .. } => {
            if let Some(when) = when {
                substitute_expr(when, name, value);
            }
            substitute_block(body, name, value);
        }
        Item::Every { period, when, body, .. } => {
            substitute_expr(period, name, value);
            if let Some(when) = when {
                substitute_expr(when, name, value);
            }
            substitute_block(body, name, value);
        }
        Item::Screen { fields, handlers, .. } => {
            for (_, value_expr) in fields {
                substitute_expr(value_expr, name, value);
            }
            for handler in handlers {
                substitute_block(&mut handler.body, name, value);
            }
        }
        Item::Menu { fields, handlers, options, .. } => {
            for (_, value_expr) in fields {
                substitute_expr(value_expr, name, value);
            }
            for handler in handlers {
                substitute_block(&mut handler.body, name, value);
            }
            for option in options {
                substitute_expr(&mut option.text, name, value);
                if let Some(when) = &mut option.when {
                    substitute_expr(when, name, value);
                }
                substitute_block(&mut option.body, name, value);
            }
        }
        Item::Extend { options, .. } => {
            for option in options {
                substitute_expr(&mut option.text, name, value);
                if let Some(when) = &mut option.when {
                    substitute_expr(when, name, value);
                }
                substitute_block(&mut option.body, name, value);
            }
        }
        Item::Talk { text, when, body, .. } => {
            substitute_expr(text, name, value);
            if let Some(when) = when {
                substitute_expr(when, name, value);
            }
            substitute_block(body, name, value);
        }
        Item::Override { text, when, body, .. } => {
            if let Some(text) = text {
                substitute_expr(text, name, value);
            }
            if let Some(when) = when {
                substitute_expr(when, name, value);
            }
            if let Some(body) = body {
                substitute_block(body, name, value);
            }
        }
        Item::Class { max, fields, .. } => {
            substitute_expr(max, name, value);
            for field in fields {
                if let Some(default) = &mut field.default {
                    substitute_expr(default, name, value);
                }
                if let Some(size) = &mut field.size {
                    substitute_expr(size, name, value);
                }
            }
        }
        Item::Event { .. } => {}
    }
}

fn substitute_block(block: &mut Block, name: &str, value: &CtVal) {
    for stmt in block.iter_mut() {
        substitute_stmt(stmt, name, value);
    }
}

fn substitute_stmt(stmt: &mut Stmt, name: &str, value: &CtVal) {
    match stmt {
        Stmt::Let { value: v, .. } | Stmt::LetTuple { value: v, .. } => {
            substitute_expr(v, name, value);
        }
        Stmt::LetList { init, .. } => {
            if let Some(init) = init {
                substitute_expr(init, name, value);
            }
        }
        Stmt::Assign { value: v, .. } => substitute_expr(v, name, value),
        Stmt::SetIndex { index, value: v, .. } => {
            substitute_expr(index, name, value);
            substitute_expr(v, name, value);
        }
        Stmt::Call(call) => substitute_call(call, name, value),
        Stmt::If { cond, then, otherwise, .. } => {
            substitute_expr(cond, name, value);
            substitute_block(then, name, value);
            if let Some(otherwise) = otherwise {
                substitute_block(otherwise, name, value);
            }
        }
        Stmt::For { iter, filter, body, .. } => {
            substitute_expr(iter, name, value);
            if let Some(filter) = filter {
                substitute_expr(filter, name, value);
            }
            substitute_block(body, name, value);
        }
        Stmt::While { cond, max, body, .. } => {
            substitute_expr(cond, name, value);
            if let Some(max) = max {
                substitute_expr(max, name, value);
            }
            substitute_block(body, name, value);
        }
        Stmt::Break { .. } | Stmt::Continue { .. } | Stmt::Cancel { .. } => {}
        Stmt::Return { value: v, .. } => {
            if let Some(v) = v {
                substitute_expr(v, name, value);
            }
        }
        Stmt::After { delay, body, .. } => {
            substitute_expr(delay, name, value);
            substitute_block(body, name, value);
        }
        Stmt::Wait { what, .. } => match what {
            Wait::Time(expr) | Wait::Until(expr) => substitute_expr(expr, name, value),
            Wait::On { call, when } => {
                substitute_call(call, name, value);
                if let Some(when) = when {
                    substitute_expr(when, name, value);
                }
            }
        },
        Stmt::Start { call, .. } | Stmt::Emit { call, .. } => substitute_call(call, name, value),
        Stmt::Ms { ops, .. } => {
            for op in ops {
                for arg in &mut op.args {
                    if let MsArg::Expr(expr) = arg {
                        substitute_expr(expr, name, value);
                    }
                }
            }
        }
        Stmt::Require { cond, .. } => substitute_expr(cond, name, value),
        Stmt::Attempt { arms, .. } => {
            for arm in arms {
                substitute_block(arm, name, value);
            }
        }
    }
}

fn substitute_call(call: &mut Call, name: &str, value: &CtVal) {
    for arg in &mut call.args {
        substitute_expr(arg, name, value);
    }
}

fn substitute_expr(expr: &mut Expr, name: &str, value: &CtVal) {
    match expr {
        Expr::Path(path) => {
            if path.parts.len() == 1 && path.parts[0].text == name {
                *expr = value.expr(path.span);
            }
        }
        Expr::Text { parts, span } => {
            for part in parts.iter_mut() {
                let replace = matches!(
                    part,
                    TextPart::Expr(Expr::Path(path))
                        if path.parts.len() == 1 && path.parts[0].text == name
                );
                if replace {
                    *part = TextPart::Literal(value.text());
                } else if let TextPart::Expr(inner) = part {
                    substitute_expr(inner, name, value);
                }
            }
            let _ = span;
        }
        Expr::Tuple { items, .. } => {
            for item in items {
                substitute_expr(item, name, value);
            }
        }
        Expr::Record { fields, .. } => {
            for (_, value_expr) in fields {
                substitute_expr(value_expr, name, value);
            }
        }
        Expr::Call(call) => substitute_call(call, name, value),
        Expr::Index { index, .. } => substitute_expr(index, name, value),
        Expr::Unary { expr, .. } => substitute_expr(expr, name, value),
        Expr::Binary { left, right, .. } => {
            substitute_expr(left, name, value);
            substitute_expr(right, name, value);
        }
        Expr::Aggregate { value: aggregate, iter, filter, .. } => {
            if let Some(aggregate) = aggregate {
                substitute_expr(aggregate, name, value);
            }
            substitute_expr(iter, name, value);
            if let Some(filter) = filter {
                substitute_expr(filter, name, value);
            }
        }
        Expr::Start { call, .. } | Expr::Wait { call, .. } => substitute_call(call, name, value),
        Expr::After { delay, body, .. } => {
            substitute_expr(delay, name, value);
            substitute_block(body, name, value);
        }
        Expr::Number { .. }
        | Expr::Percent { .. }
        | Expr::Rate { .. }
        | Expr::Duration { .. }
        | Expr::Color { .. }
        | Expr::Bool { .. } => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn new_record(text: &str) -> Vec<(Ident, Expr)> {
        let file = parse("t", "t.uw", text)
            .unwrap_or_else(|errors| panic!("{text:?} must parse, got {errors:?}"));
        let [Item::NewRecord { body, .. }] = file.items.as_slice() else {
            panic!("expected one `new` record, got {:?}", file.items);
        };
        body.clone()
    }

    fn field_names(body: &[(Ident, Expr)]) -> Vec<&str> {
        body.iter().map(|(field, _)| field.text.as_str()).collect()
    }

    fn callee_text(call: &Call) -> String {
        call.callee
            .parts
            .iter()
            .map(|p| p.text.as_str())
            .collect::<Vec<_>>()
            .join(".")
    }

    #[test]
    fn new_record_literal_reads_numbers_calls_and_nested_expressions() {
        let body = new_record(
            "new troop guard like swadian_recruit {\n  name = \"Guard {1 + 2}\"\n  level = 12\n  wage = compute(2, 3 + 4)\n  pair = (1, f(2))\n  flags = [sokf_a, rest 7]\n  plain \"Legacy\"\n}\n",
        );
        assert_eq!(
            field_names(&body),
            ["name", "level", "wage", "pair", "flags", "plain"]
        );
        // a text with a written expression inside it
        let Expr::Text { parts, .. } = &body[0].1 else {
            panic!("name is a text, got {:?}", body[0].1)
        };
        assert!(matches!(&parts[0], TextPart::Literal(text) if text == "Guard "));
        assert!(matches!(
            &parts[1],
            TextPart::Expr(Expr::Binary { op: BinOp::Add, .. })
        ));
        // a plain number, in thousandths
        assert!(
            matches!(&body[1].1, Expr::Number { milli: 12000, .. }),
            "{:?}",
            body[1].1
        );
        // a call whose argument is a binary expression
        let Expr::Call(call) = &body[2].1 else {
            panic!("wage is a call, got {:?}", body[2].1)
        };
        assert_eq!(callee_text(call), "compute");
        assert!(
            matches!(&call.args[1], Expr::Binary { op: BinOp::Add, .. }),
            "{:?}",
            call.args[1]
        );
        // a tuple holding a nested call
        let Expr::Tuple { items, .. } = &body[3].1 else {
            panic!("pair is a tuple, got {:?}", body[3].1)
        };
        assert!(matches!(&items[0], Expr::Number { milli: 1000, .. }));
        let Expr::Call(inner) = &items[1] else {
            panic!("the tuple's second item is a call, got {:?}", items[1])
        };
        assert_eq!(callee_text(inner), "f");
        // a bracket list: a plain flag and the kit layout's `rest 7` pair as one call-shaped item
        let Expr::Tuple { items, .. } = &body[4].1 else {
            panic!("flags is a list, got {:?}", body[4].1)
        };
        assert!(
            matches!(&items[0], Expr::Path(path) if path.parts.len() == 1 && path.parts[0].text == "sokf_a")
        );
        let Expr::Call(rest) = &items[1] else {
            panic!("`rest 7` is one item, got {:?}", items[1])
        };
        assert_eq!(callee_text(rest), "rest");
        assert!(matches!(&rest.args[..], [Expr::Number { milli: 7000, .. }]));
        // the older kit-layout spelling (`field value`, no `=`) is the same field with that value
        assert!(
            matches!(&body[5].1, Expr::Text { parts, .. } if matches!(&parts[..], [TextPart::Literal(text)] if text == "Legacy"))
        );
        // fields side by side on one line read the same way
        let body =
            new_record("new item sword like practice_sword { name = \"Sword\" price = 200 }\n");
        assert_eq!(field_names(&body), ["name", "price"]);
        assert!(matches!(&body[1].1, Expr::Number { milli: 200_000, .. }));
    }

    #[test]
    fn new_record_literal_may_be_empty() {
        assert!(new_record("new troop guard like player {}\n").is_empty());
        assert!(new_record("new troop guard like player {\n}\n").is_empty());
    }

    #[test]
    fn new_record_literal_reads_nested_sub_records_and_lists_of_them() {
        // C5.4: a mission template's spawn records are sub-records in a list; a sub-record's own
        // fields take the same spellings (commas optional) and its values may be lists again.
        let body = new_record(
            "new mission_template grader like town_center {\n  mission_template_flags = mtf_arena_fight\n  spawn_records = [\n    { entry = 0, spawn_flags = mtef_scene_source, equipment = [itm_pilgrim_hood, itm_practice_staff] },\n    { entry = 1 spawn_flags = mtef_visitor_source count = 2 }\n  ]\n  meta = { note = \"first\" }\n}\n",
        );
        assert_eq!(
            field_names(&body),
            ["mission_template_flags", "spawn_records", "meta"]
        );
        let Expr::Tuple { items, .. } = &body[1].1 else {
            panic!("spawn_records is a list, got {:?}", body[1].1)
        };
        assert_eq!(items.len(), 2, "{items:?}");
        let Expr::Record { fields, .. } = &items[0] else {
            panic!("a spawn record is a sub-record, got {:?}", items[0])
        };
        assert_eq!(
            fields.iter().map(|(f, _)| f.text.as_str()).collect::<Vec<_>>(),
            ["entry", "spawn_flags", "equipment"]
        );
        assert!(matches!(&fields[0].1, Expr::Number { milli: 0, .. }), "{:?}", fields[0].1);
        let Expr::Tuple { items: gear, .. } = &fields[2].1 else {
            panic!("equipment is a list inside the sub-record, got {:?}", fields[2].1)
        };
        assert_eq!(gear.len(), 2, "{gear:?}");
        // a sub-record written without commas reads the same way
        let Expr::Record { fields, .. } = &items[1] else {
            panic!("the second spawn record is a sub-record, got {:?}", items[1])
        };
        assert_eq!(
            fields.iter().map(|(f, _)| f.text.as_str()).collect::<Vec<_>>(),
            ["entry", "spawn_flags", "count"]
        );
        // and a sub-record may stand directly as a field value, not only inside a list
        let Expr::Record { fields, .. } = &body[2].1 else {
            panic!("meta is a sub-record, got {:?}", body[2].1)
        };
        assert_eq!(fields.len(), 1);
        assert_eq!(fields[0].0.text, "note");
    }

    #[test]
    fn new_record_body_reads_handlers_apart_from_the_fields() {
        // C5.4: `on`/`every` between the fields of the `new` body are the record's own handlers, kept
        // apart from the fields (never record text); the fields around them stay fields.
        let file = parse(
            "t",
            "t.uw",
            "new mission_template grader like town_center {\n  mission_type = -1\n  on agent_hit(a: agent) when a {\n    v = 2\n  }\n  every 5 seconds {\n    v = 3\n  }\n}\n",
        )
        .unwrap_or_else(|errors| panic!("must parse, got {errors:?}"));
        let [Item::NewRecord {
            body, handlers, ..
        }] = file.items.as_slice()
        else {
            panic!("expected one `new` record, got {:?}", file.items);
        };
        assert_eq!(field_names(body), ["mission_type"]);
        assert_eq!(handlers.len(), 2, "{handlers:?}");
        let ast::RecordHandler::On {
            event,
            bound,
            bound_kind,
            when,
            ..
        } = &handlers[0]
        else {
            panic!("the first handler is an `on`, got {:?}", handlers[0]);
        };
        assert_eq!(
            event.parts.iter().map(|p| p.text.as_str()).collect::<Vec<_>>(),
            ["agent_hit"]
        );
        assert_eq!(bound.as_ref().map(|b| b.text.as_str()), Some("a"));
        assert_eq!(bound_kind.as_ref().map(|k| k.text.as_str()), Some("agent"));
        assert!(when.is_some(), "the handler's `when` is kept: {when:?}");
        assert!(
            matches!(&handlers[1], ast::RecordHandler::Every { .. }),
            "the second handler is an `every`, got {:?}",
            handlers[1]
        );
        // a handler inside a nested sub-record is still refused by name (a spawn record has no
        // trigger list of its own)
        let errors = parse(
            "t",
            "t.uw",
            "new mission_template grader like town_center {\n  spawn_records = [{ on agent_hit { v = 2 } }]\n}\n",
        )
        .expect_err("a handler inside a sub-record is refused");
        assert!(
            errors.iter().any(|e| e.message.contains("does not belong inside a sub-record")),
            "{errors:?}"
        );
    }

    #[test]
    fn new_record_literal_bad_field_syntax_is_a_field_error() {
        // a number where a field name belongs: the error names the place and the line
        let errors = parse("t", "t.uw", "new troop guard like player {\n  12\n}\n")
            .expect_err("a number is no field");
        assert_eq!(errors[0].line, 2, "{errors:?}");
        assert!(
            errors[0].message.contains("expected a field name"),
            "{}",
            errors[0].message
        );
        assert!(
            errors[0].message.contains("found number 12"),
            "{}",
            errors[0].message
        );
        // a field with nothing after its `=`
        let errors = parse("t", "t.uw", "new troop guard like player {\n  name =\n}\n")
            .expect_err("a field needs a value");
        assert!(
            errors
                .iter()
                .any(|e| e.message.contains("expected a value")),
            "{errors:?}"
        );
    }

    #[test]
    fn new_record_dotted_kind_and_id_is_the_undotted_item() {
        // C5.4 follow-up: `new mission_template.uw_match like town_center { … }` is the same
        // `NewRecord` as the undotted spelling — same kind, id, like, fields and handlers — so
        // `declare` mints the same generated name (`mst_uw_match`) for either spelling. Spans are
        // the only difference (the dotted id sits one column later), so the summary compares texts.
        fn summary(text: &str) -> (String, String, String, Vec<String>, Vec<String>) {
            let file = parse("t", "t.uw", text)
                .unwrap_or_else(|errors| panic!("{text:?} must parse, got {errors:?}"));
            let [
                Item::NewRecord {
                    kind,
                    id,
                    like,
                    body,
                    handlers,
                    ..
                },
            ] = file.items.as_slice()
            else {
                panic!("expected one `new` record, got {:?}", file.items);
            };
            let handlers = handlers
                .iter()
                .map(|handler| match handler {
                    ast::RecordHandler::On { event, .. } => format!(
                        "on {}",
                        event
                            .parts
                            .iter()
                            .map(|p| p.text.as_str())
                            .collect::<Vec<_>>()
                            .join(".")
                    ),
                    ast::RecordHandler::Every { .. } => "every".to_owned(),
                })
                .collect();
            (
                kind.text.clone(),
                id.text.clone(),
                like.text.clone(),
                field_names(body)
                    .into_iter()
                    .map(ToOwned::to_owned)
                    .collect(),
                handlers,
            )
        }

        let dotted = summary(
            "new mission_template.uw_match like town_center {\n  mission_type = -1\n  on agent_hit(a: agent) {\n    v = 2\n  }\n  every 5 seconds {\n    v = 3\n  }\n}\n",
        );
        let undotted = summary(
            "new mission_template uw_match like town_center {\n  mission_type = -1\n  on agent_hit(a: agent) {\n    v = 2\n  }\n  every 5 seconds {\n    v = 3\n  }\n}\n",
        );
        assert_eq!(dotted, undotted);
        assert_eq!(
            dotted,
            (
                "mission_template".to_owned(),
                "uw_match".to_owned(),
                "town_center".to_owned(),
                vec!["mission_type".to_owned()],
                vec!["on agent_hit".to_owned(), "every".to_owned()],
            )
        );
        // the dotted spelling is general for record kinds, not a mission-template special case,
        // and spaces around the dot read the same way
        let troop = summary("new troop.guard like swadian_recruit { level = 2 }\n");
        assert_eq!(
            troop,
            summary("new troop guard like swadian_recruit { level = 2 }\n")
        );
        assert_eq!(
            troop,
            summary("new troop . guard like swadian_recruit { level = 2 }\n")
        );
        assert_eq!(troop.1, "guard");
    }

    #[test]
    fn new_record_dotted_spelling_still_needs_one_id() {
        // `..` is one token, not two dots: there is no id after the kind
        let errors =
            parse("t", "t.uw", "new mission_template..uw_match like town_center {}\n")
                .expect_err("`..` is not the dotted spelling");
        assert!(
            errors
                .iter()
                .any(|e| e.message.contains("expected the new record's id")),
            "{errors:?}"
        );
        assert!(
            errors.iter().any(|e| e.message.contains("found '..'")),
            "{errors:?}"
        );
        // a dot with no id after it names the place after the dot
        let errors = parse("t", "t.uw", "new troop. {}\n")
            .expect_err("a dot with nothing after it is no id");
        assert!(
            errors
                .iter()
                .any(|e| e.message.contains("expected the new record's id after '.'")),
            "{errors:?}"
        );
        assert!(
            errors.iter().any(|e| e.message.contains("found '{'")),
            "{errors:?}"
        );
        // exactly one dotted segment: after `<kind>.<id>`, `like` is what comes next
        let errors = parse(
            "t",
            "t.uw",
            "new mission_template.uw_match.extra like town_center {}\n",
        )
        .expect_err("a second dotted segment is not read as part of the id");
        assert!(
            errors
                .iter()
                .any(|e| e.message.contains("`like <record>` or `{`")),
            "{errors:?}"
        );
    }

    /// The one option of a `new menu.…` item, with its `extend` target's parts.
    fn new_menu_option(text: &str) -> (Vec<String>, ast::MenuOption) {
        let file = parse("t", "t.uw", text)
            .unwrap_or_else(|errors| panic!("{text:?} must parse, got {errors:?}"));
        let [
            Item::Extend {
                target, options, ..
            },
        ] = file.items.as_slice()
        else {
            panic!("expected one placed menu option, got {:?}", file.items);
        };
        let [option] = options.as_slice() else {
            panic!("expected exactly one option, got {options:?}")
        };
        (
            target.parts.iter().map(|p| p.text.clone()).collect(),
            option.clone(),
        )
    }

    fn anchor_text(place: &ast::OptionPlace) -> Option<String> {
        match place {
            ast::OptionPlace::End => None,
            ast::OptionPlace::After(path) | ast::OptionPlace::Before(path) => Some(
                path.parts
                    .iter()
                    .map(|p| p.text.as_str())
                    .collect::<Vec<_>>()
                    .join("."),
            ),
        }
    }

    #[test]
    fn new_menu_option_before_when_and_pick() {
        let (target, option) = new_menu_option(
            "new menu.camp.ride before menu.camp.camp_action when ready {\n  text = \"Ride out\"\n  on pick {\n    display.message(\"riding\")\n  }\n}\n",
        );
        assert_eq!(target, ["menu", "camp"]);
        assert_eq!(option.id.text, "ride");
        assert_eq!(
            anchor_text(&option.place).as_deref(),
            Some("menu.camp.camp_action")
        );
        assert!(matches!(&option.place, ast::OptionPlace::Before(_)));
        assert!(
            option.when.is_some(),
            "the header `when` is the option's condition"
        );
        assert!(
            matches!(&option.text, Expr::Text { parts, .. } if matches!(&parts[..], [TextPart::Literal(t)] if t == "Ride out"))
        );
        assert_eq!(
            option.body.len(),
            1,
            "the `on pick` block is the consequence"
        );
    }

    #[test]
    fn new_menu_option_after_and_dil_v1_option_spelling() {
        // DIL_V1 §12.1 writes `menu.<m>.option.<o>`; the implemented override spelling has no `option.`
        // segment. Both name the same option here (after town_1, the menu_demo shape).
        let (target, option) = new_menu_option(
            "new menu.start_phase_2.option.uw_rich after menu.start_phase_2.option.town_1 {\n  text = \"Start rich\"\n  on pick { display.message(\"rich\") }\n}\n",
        );
        assert_eq!(target, ["menu", "start_phase_2"]);
        assert_eq!(option.id.text, "uw_rich");
        assert!(matches!(&option.place, ast::OptionPlace::After(_)));
        assert_eq!(
            anchor_text(&option.place).as_deref(),
            Some("menu.start_phase_2.option.town_1")
        );
    }

    #[test]
    fn new_menu_option_without_before_goes_at_the_end() {
        let (_, option) =
            new_menu_option("new menu.camp.ride {\n  text = \"Ride\"\n  on pick {}\n}\n");
        assert_eq!(option.place, ast::OptionPlace::End);
        assert!(option.when.is_none());
    }

    #[test]
    fn new_menu_option_refuses_an_anchor_in_another_menu_and_a_missing_text() {
        let errors = parse(
            "t",
            "t.uw",
            "new menu.camp.ride before menu.town.town_leave {\n  text = \"Ride\"\n  on pick {}\n}\n",
        )
        .expect_err("an anchor of another menu is refused");
        assert!(
            errors
                .iter()
                .any(|e| e.message.contains("must be an option of that menu")),
            "{errors:?}"
        );

        let errors = parse("t", "t.uw", "new menu.camp.ride {\n  on pick {}\n}\n")
            .expect_err("a new option needs its text");
        assert!(
            errors.iter().any(|e| e.message.contains("needs its text")),
            "{errors:?}"
        );

        // Two segments then `{` is a from-scratch menu record, not a placed
        // option missing its id (`new menu.camp { … }` copies nothing: `like`
        // is optional) — the option route's too-short refusal now belongs to a
        // two-segment path carrying an anchor instead.
        let file = parse("t", "t.uw", "new menu.camp {\n  text = \"Camp\"\n}\n")
            .expect("a dotted menu record without `like` parses");
        assert!(
            file.items
                .iter()
                .any(|item| matches!(item, Item::NewRecord { kind, id, like, .. }
                    if kind.text == "menu" && id.text == "camp" && like.text == "none")),
            "{:?}",
            file.items
        );

        let errors = parse(
            "t",
            "t.uw",
            "new menu.camp before menu.camp.camp_action {\n  text = \"Camp\"\n}\n",
        )
        .expect_err("a two-segment option path is refused");
        assert!(
            errors
                .iter()
                .any(|e| e.message.contains("expected a new option")),
            "{errors:?}"
        );
    }

    // ---- `after <delay> { … }` as a value (D4k sugar) ----

    fn fn_body(text: &str) -> Block {
        let file = parse("t", "t.uw", text)
            .unwrap_or_else(|errors| panic!("{text:?} must parse, got {errors:?}"));
        let Some(Item::Fn { body, .. }) = file.items.iter().find(|item| matches!(item, Item::Fn { .. })) else {
            panic!("expected a `fn`, got {:?}", file.items);
        };
        body.clone()
    }

    #[test]
    fn after_as_value_parses_literal_and_const_delays() {
        // the target spelling: the handle lives in a `flow` variable, the block is the value
        let body = fn_body(
            "const SPAN = 3 days\nvar job: flow\nfn f() {\n  job = after 3 days { }\n  let other = after SPAN { }\n}\n",
        );
        let Stmt::Assign { value: delay, .. } = &body[0] else {
            panic!("expected the assignment, got {:?}", body[0]);
        };
        let Expr::After { delay, body: inner, .. } = delay else {
            panic!("expected an `after` value, got {:?}", delay);
        };
        assert!(
            matches!(&**delay, Expr::Duration { milli: 3000, unit: ast::TimeUnit::Day, .. }),
            "{delay:?}"
        );
        assert!(inner.is_empty());
        let Stmt::Let { value, .. } = &body[1] else {
            panic!("expected the `let`, got {:?}", body[1]);
        };
        assert!(
            matches!(
                value,
                Expr::After {
                    delay: delay2,
                    ..
                } if matches!(&**delay2, Expr::Path(p) if p.parts.len() == 1 && p.parts[0].text == "SPAN")
            ),
            "{value:?}"
        );
    }

    #[test]
    fn after_statement_still_parses_as_stmt_after() {
        let body = fn_body("fn f() {\n  after 3 days {\n    x = 1\n  }\n}\n");
        assert!(
            matches!(&body[0], Stmt::After { name: None, body, .. } if body.len() == 1),
            "{:?}",
            body[0]
        );
    }

    #[test]
    fn after_and_cancel_stay_names_when_no_block_follows() {
        // a variable called `after`/`cancel`: a place operator next, or no `{` block after a
        // delay, keeps the sugar off — reads, writes, calls and indexes stay places
        let body = fn_body(
            "fn f() {\n  after = 3\n  after += 1\n  cancel = 0\n  cancel += 1\n  let a = after\n  let b = after.x\n  let c = after(2)\n  let d = after[0]\n}\n",
        );
        assert!(matches!(&body[0], Stmt::Assign { .. }), "{:?}", body[0]);
        assert!(matches!(&body[4], Stmt::Let { value: Expr::Path(p), .. } if p.parts.len() == 1 && p.parts[0].text == "after"), "{:?}", body[4]);
        assert!(matches!(&body[6], Stmt::Let { value: Expr::Call(_), .. }), "{:?}", body[6]);
        assert!(matches!(&body[7], Stmt::Let { value: Expr::Index { .. }, .. }), "{:?}", body[7]);
        // `after <delay>` with no block is not the sugar and does not parse as anything else
        for text in [
            "fn f() {\n  let x = after 3 days\n}\n",
            "fn f() {\n  let x = after SPAN\n}\n",
            "fn f() {\n  let x = after { }\n}\n",
        ] {
            assert!(parse("t", "t.uw", text).is_err(), "{text:?} must be refused");
        }
    }

    #[test]
    fn after_as_name_is_a_hard_error_showing_the_flow_form() {
        let errors = parse("t", "t.uw", "fn f() {\n  after 3 days as job { }\n}\n")
            .expect_err("`after … as NAME` is gone");
        let joined = errors
            .iter()
            .map(|e| e.message.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        for needle in [
            "E-M1-07",
            "var NAME: flow",
            "NAME = after",
            "NAME.cancel()",
            "var job: flow",
            "job = after",
            "job.cancel()",
        ] {
            assert!(joined.contains(needle), "missing {needle:?} in {joined:?}");
        }
    }

    #[test]
    fn cancel_name_is_a_hard_error_showing_the_handle_form() {
        let errors = parse("t", "t.uw", "fn f() {\n  cancel job\n}\n")
            .expect_err("`cancel NAME` is gone");
        let joined = errors
            .iter()
            .map(|e| e.message.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        for needle in ["`cancel job`", "NAME.cancel()", "job.cancel()"] {
            assert!(joined.contains(needle), "missing {needle:?} in {joined:?}");
        }
    }

    #[test]
    fn new_menu_record_dotted_spelling_is_a_record_not_an_option() {
        // `new menu.<id> like <record>`: two segments then `like` — a record of kind `menu`,
        // not a placed option (W7-3 K1); the same item as the undotted spelling
        let file = parse("t", "t.uw", "new menu.my_menu like camp_menu { level = 2 }\n")
            .unwrap_or_else(|errors| panic!("must parse, got {errors:?}"));
        let [Item::NewRecord {
            kind,
            id,
            like,
            body,
            ..
        }] = file.items.as_slice()
        else {
            panic!("expected a new record, got {:?}", file.items);
        };
        assert_eq!(kind.text, "menu");
        assert_eq!(id.text, "my_menu");
        assert_eq!(like.text, "camp_menu");
        assert_eq!(field_names(body), ["level"]);
        assert_eq!(
            new_record("new menu.my_menu like camp_menu { level = 2 }\n"),
            new_record("new menu my_menu like camp_menu { level = 2 }\n")
        );
    }

    #[test]
    fn malformed_import_lines_give_one_error_line_and_one_help_line() {
        let cases = [
            (
                "import\n",
                "`import` needs a file path after it",
                "write a dotted path like `import a.b`",
            ),
            (
                "import a.b as\n",
                "`import a.b as` needs a name after `as`",
                "write one short name, like `import a.b as x`",
            ),
            (
                "import a.b as x.y\n",
                "not a dotted path (`x.y`)",
                "write one short name, like `import a.b as x`",
            ),
            (
                "import a..b\n",
                "`import a..` is not a path: use one dot between names",
                "write `import a.b`",
            ),
        ];
        for (source, error_needle, help_needle) in cases {
            let errors = parse("m", "m.uw", source).expect_err("malformed import must be refused");
            assert_eq!(errors.len(), 1, "{source:?}: {errors:?}");
            let error = &errors[0];
            assert_eq!(error.line, 1, "{source:?}: {errors:?}");
            let lines: Vec<&str> = error.message.lines().collect();
            assert_eq!(
                lines.len(),
                2,
                "{source:?}: one error line and one help line, got {lines:?}"
            );
            assert!(lines[0].contains(error_needle), "{source:?}: {lines:?}");
            assert!(lines[1].contains(help_needle), "{source:?}: {lines:?}");
        }
    }

    #[test]
    fn a_parameter_shadowing_an_import_gets_a_warning() {
        let source = "import a.stamina\nfn f(stamina: number) {\n  return stamina.MAX\n}\n";
        let file = parse("main", "main.uw", source).expect("parses");
        assert_eq!(file.warnings.len(), 1, "{:?}", file.warnings);
        let warning = &file.warnings[0];
        assert_eq!(warning.file, "main");
        assert_eq!(warning.line, 2);
        assert_eq!(
            warning.message,
            "`stamina` here is the parameter, not the imported file; rename one, or import with `as`"
        );
        let start = source.find("stamina: number").expect("parameter in source");
        assert_eq!(warning.span, Some((start, start + "stamina".len())));
    }

    #[test]
    fn an_alias_bound_name_is_shadowed_too() {
        let source = "import a.stamina as k\nfn f(k: number) {\n  return k.MAX\n}\n";
        let file = parse("main", "main.uw", source).expect("parses");
        assert_eq!(file.warnings.len(), 1, "{:?}", file.warnings);
        assert_eq!(
            file.warnings[0].message,
            "`k` here is the parameter, not the imported file; rename one, or import with `as`"
        );
    }

    #[test]
    fn local_variables_shadowing_an_import_get_warnings() {
        let file = parse(
            "main",
            "main.uw",
            "import a.stamina\nfn f() {\n  let stamina = 1\n  for stamina in 0..2 {\n    if true {\n      let stamina = 3\n    }\n  }\n}\n",
        )
        .expect("parses");
        let lines: Vec<u32> = file.warnings.iter().map(|warning| warning.line).collect();
        assert_eq!(lines, [3, 4, 6], "{:?}", file.warnings);
        for warning in &file.warnings {
            assert_eq!(
                warning.message,
                "`stamina` here is the local variable, not the imported file; rename one, or import with `as`"
            );
        }
    }

    #[test]
    fn using_an_import_without_shadowing_it_is_quiet() {
        let file = parse(
            "main",
            "main.uw",
            "import a.stamina\nfn f(x: number) {\n  return stamina.MAX + x\n}\n",
        )
        .expect("parses");
        assert!(file.warnings.is_empty(), "{:?}", file.warnings);
    }
}
