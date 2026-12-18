//! Legacy (`uw_syntax`) -> core AST converter **for checking only** (W8-40 phase 0, W9-3).
//!
//! Legacy mod projects are never lowered through the core AST; this converter exists so the
//! core type/scale checker ([`uw_core::check::check_file_with`]) can also run over them. Every
//! legacy variant (55 in the W8-40 inventory: 10 `Item`, 5 `Member`, 2 `When`, 2 `Place`,
//! 6 `Stmt`, 6 `AssignOp`, 5 `BinOp`, 6 `CmpOp`, 5 `Cond`, 5 `Arg`, 3 `Expr`) is handled by an
//! exhaustive `match` below, so a new legacy variant is a compile error here, never a silent
//! drop. Anything that has no core-checkable expression/block form is *skipped and counted*
//! (see [`ConvertedForCheck::skipped`]) instead of being invented.
//!
//! Mapping summary (W8-40 §3):
//! - `Stmt::Call`/`Assign`/`If` map directly (`If` arms fold into nested `If`/`otherwise`);
//!   `Require` becomes a synthetic `If { cond, then: [] }`; `Attempt` arms are flattened
//!   inline (all arms' statements spliced into the enclosing block); `For` becomes
//!   `For { iter: Call(kind, args) }` (a `range` keeps its two arguments that way).
//! - `Expr::Value`/`Neg`/`Bin` become `Number { milli = n * 1000 }` / `Text` / `Path`
//!   (dotted names split into path parts) / `Unary` / `Binary`. Legacy `true`/`false` are the
//!   integers 1/0, so as a `Name` they become `Number { 1000 / 0 }`, **not** `Bool`.
//!   `Arg::Global`/`Arg::Local` keep their `$`/`:` prefix as a single-part `Path`.
//! - `Cond` (all 5): `Cmp` -> `Binary` comparison, `Call` -> `Expr::Call`, `Not` -> `Unary`,
//!   `And`/`Or` fold left into `Binary`.
//! - Items: `Fn` (the `test` flag is dropped: the checker walks a call the same either way,
//!   `param_kinds` are all `None`), `On { path }`, `Every` (the interval string is parsed to
//!   milli, fallback 0), `Save` -> `Var { init }`, `Override` -> core `Override` skeleton
//!   plus one synthetic item per handler/member body, `New` -> core `Menu` for `menu_`-shaped
//!   ids else a `NewRecord` skeleton carrying the handlers, `Dialog` -> one `Talk` per line,
//!   `AreaEnter` -> synthetic `On { event: [enter, area] }`.
//! - Members become `MenuOption`s in synthetic `Extend` items (or the `Menu` itself for a
//!   menu-shaped `New`): `Option`/`ChangeOption` keep id/text/when/body/place, `Text` becomes
//!   a synthetic `text` option, `RemoveOption` an empty option.
//! - `When::Block` cannot be an expression condition: its block is prepended to the file as
//!   the body of a synthetic `Fn` (so the checker walks it) and the `when` slot stays `None`.
//! - Record text has no expression form and is skipped but counted: each `like` field line,
//!   each `Member::Field`, and each `Area` item adds 1 to `skipped`. `Like` becomes an empty
//!   `NewRecord` skeleton; an `Override`'s fields are kept as its `record` text skeleton.
//!
//! Spans: a legacy `uw_diag::Span { start, end }` becomes a core `Span { start, end, line }`;
//! the line comes from a precomputed line-start table over the source text (the same 1-based
//! line [`uw_diag::SourceFile::line_col`] computes, without its per-call scan).

use uw_core::ast as c;
use uw_syntax as ls;

/// One legacy source converted for checking: the core [`c::File`] plus the number of legacy
/// constructs that were skipped because they have no core-checkable form (record-text field
/// lines of `like` items and `override` members, and `area` items — see the module docs).
pub struct ConvertedForCheck {
    pub file: c::File,
    /// Skipped-construct count (see the module docs for exactly what is counted).
    pub skipped: usize,
}

/// Converts one already-parsed legacy file ([`uw_check::Source`]: the `uw_syntax` tree plus
/// its [`uw_diag::SourceFile`] text) into a core file for checking.
pub fn convert_for_check(source: &uw_check::Source) -> ConvertedForCheck {
    file_for_check(&source.tree, &source.file.text, &source.file.name)
}

/// [`convert_for_check`] over a bare legacy tree: `source_text` is the file's text (for spans
/// and the converted file's `source`), `shown` the path as shown in messages.
pub fn file_for_check(tree: &ls::File, source_text: &str, shown: &str) -> ConvertedForCheck {
    let mut conv = Conv::new(source_text);
    let mut items: Vec<c::Item> = Vec::new();
    for item in &tree.items {
        items.extend(conv.item(item));
    }
    // Orphan `when { … }` blocks were collected as synthetic `Fn`s during conversion; they are
    // prepended to the file so the checker walks them like any other function body.
    let mut orphans = std::mem::take(&mut conv.orphans);
    orphans.extend(items);
    let feature = feature_of(shown);
    ConvertedForCheck {
        file: c::File {
            feature: feature.clone(),
            module: feature,
            items: orphans,
            imports: Vec::new(),
            bindings: Default::default(),
            path: shown.to_owned(),
            source: source_text.to_owned(),
            warnings: Vec::new(),
        },
        skipped: conv.skipped,
    }
}

/// Converts and checks every legacy source, returning the core checker's findings as
/// [`crate::build::CoreDiag`]s (the same shape the core build gate produces, so callers share
/// [`crate::core_build::core_diag_split`]'s W3 suppression instead of copying it) plus the total
/// skipped-construct count across all files (see [`ConvertedForCheck::skipped`]).
pub fn check_sources_for_check(sources: &[uw_check::Source]) -> (Vec<crate::build::CoreDiag>, usize) {
    let kit = uw_core::ty::KitData::embedded();
    let mut out = Vec::new();
    let mut skipped = 0;
    for source in sources {
        let converted = convert_for_check(source);
        skipped += converted.skipped;
        let report = uw_core::check::check_file_with(&converted.file, kit);
        let src = uw_diag::SourceFile::new(converted.file.path.clone(), converted.file.source.clone());
        for d in report.diagnostics {
            let (line, column) = src.line_col(d.span.start);
            let (end_line, end_column) = src.line_col(d.span.end);
            out.push(crate::build::CoreDiag {
                shown: converted.file.path.clone(),
                rendered: d.render(&src),
                severity: d.severity(),
                code: d.code,
                message: d.message.clone(),
                help: d.help.clone().unwrap_or_default(),
                line,
                column,
                end_line,
                end_column,
            });
        }
    }
    (out, skipped)
}

/// The file stem `shown` names (`features/mill.uw` -> `mill`, `main.uw` -> `main`).
fn feature_of(shown: &str) -> String {
    let base = shown.rsplit(['/', '\\']).next().unwrap_or(shown);
    let stem = base.strip_suffix(".uw").unwrap_or(base);
    if stem.is_empty() { shown.to_owned() } else { stem.to_owned() }
}

/// Parses a legacy `every` interval string (`24`, `0.5`) to milli (thousandths), as core
/// numbers are kept. Anything unparsable falls back to 0 — the interval is a plain number the
/// checker only walks.
fn interval_milli(text: &str) -> i64 {
    let text = text.trim();
    let (sign, rest) = match text.strip_prefix('-') {
        Some(rest) => (-1i64, rest),
        None => (1, text.strip_prefix('+').unwrap_or(text)),
    };
    let (whole, frac) = match rest.split_once('.') {
        Some((whole, frac)) => (whole, frac),
        None => (rest, ""),
    };
    let Ok(whole) = whole.parse::<i64>() else { return 0 };
    if !frac.bytes().all(|b| b.is_ascii_digit()) {
        return 0;
    }
    let mut thousandths = String::with_capacity(3);
    thousandths.push_str(frac);
    thousandths.truncate(3);
    while thousandths.len() < 3 {
        thousandths.push('0');
    }
    let frac: i64 = thousandths.parse().unwrap_or(0);
    sign * (whole.saturating_mul(1000).saturating_add(frac))
}

struct Conv {
    line_starts: Vec<usize>,
    skipped: usize,
    orphans: Vec<c::Item>,
    orphan_seq: usize,
}

impl Conv {
    fn new(source_text: &str) -> Conv {
        let mut line_starts = vec![0];
        for (index, byte) in source_text.bytes().enumerate() {
            if byte == b'\n' {
                line_starts.push(index + 1);
            }
        }
        Conv { line_starts, skipped: 0, orphans: Vec::new(), orphan_seq: 0 }
    }

    fn line_of(&self, offset: usize) -> u32 {
        // 1-based line of `offset`: how many line starts are at or before it.
        self.line_starts.partition_point(|&start| start <= offset) as u32
    }

    fn span(&self, span: uw_diag::Span) -> c::Span {
        c::Span { start: span.start, end: span.end, line: self.line_of(span.start) }
    }

    fn zero_span(&self) -> c::Span {
        c::Span { start: 0, end: 0, line: 1 }
    }

    fn ident(&self, ident: &ls::Ident) -> c::Ident {
        c::Ident { text: ident.text.clone(), span: self.span(ident.span) }
    }

    fn synthetic_ident(&self, text: &str, span: uw_diag::Span) -> c::Ident {
        c::Ident { text: text.to_owned(), span: self.span(span) }
    }

    /// One legacy dotted name (`player.gold`) as core path parts, each part keeping its own
    /// sub-span of the written name.
    fn dotted_parts(&self, ident: &ls::Ident) -> Vec<c::Ident> {
        let mut parts = Vec::new();
        let mut at = ident.span.start;
        for part in ident.text.split('.') {
            parts.push(c::Ident {
                text: part.to_owned(),
                span: self.span(uw_diag::Span { start: at, end: at + part.len() }),
            });
            at += part.len() + 1;
        }
        if parts.is_empty() {
            parts.push(self.ident(ident));
        }
        parts
    }

    fn path_of(&self, ident: &ls::Ident) -> c::Path {
        c::Path { parts: self.dotted_parts(ident), span: self.span(ident.span) }
    }

    /// A legacy `on a.b` path (already split by the parser) as one core path.
    fn path_of_many(&self, idents: &[ls::Ident]) -> c::Path {
        let mut parts = Vec::new();
        for ident in idents {
            parts.extend(self.dotted_parts(ident));
        }
        let span = match (idents.first(), idents.last()) {
            (Some(first), Some(last)) => {
                self.span(uw_diag::Span { start: first.span.start, end: last.span.end })
            }
            _ => self.zero_span(),
        };
        if parts.is_empty() {
            parts.push(self.synthetic_ident("on", span_span(span)));
        }
        c::Path { parts, span }
    }

    fn number(&self, milli: i64, span: uw_diag::Span) -> c::Expr {
        c::Expr::Number { milli, span: self.span(span) }
    }

    fn text_expr(&self, text: &str, span: uw_diag::Span) -> c::Expr {
        c::Expr::Text {
            parts: vec![c::TextPart::Literal(text.to_owned())],
            span: self.span(span),
        }
    }

    fn arg_expr(&self, arg: &ls::Arg) -> c::Expr {
        match arg {
            // Legacy `true`/`false` are the integers 1/0 (W8-40): numbers, not bools.
            ls::Arg::Name(ident) if ident.text == "true" => self.number(1000, ident.span),
            ls::Arg::Name(ident) if ident.text == "false" => self.number(0, ident.span),
            ls::Arg::Name(ident) => c::Expr::Path(self.path_of(ident)),
            ls::Arg::Global(ident) | ls::Arg::Local(ident) => {
                // `$name` / `:name`: the sigil is kept, one single-part path.
                c::Expr::Path(c::Path { parts: vec![self.ident(ident)], span: self.span(ident.span) })
            }
            ls::Arg::Int(value, span) => self.number(value.saturating_mul(1000), *span),
            ls::Arg::Str(text, span) => self.text_expr(text, *span),
        }
    }

    /// An [`ls::Arg`] written as an assignment target / anchor: a core path.
    fn arg_path(&self, arg: &ls::Arg) -> c::Path {
        match arg {
            ls::Arg::Name(ident) => self.path_of(ident),
            ls::Arg::Global(ident) | ls::Arg::Local(ident) => {
                c::Path { parts: vec![self.ident(ident)], span: self.span(ident.span) }
            }
            ls::Arg::Int(value, span) => {
                c::Path { parts: vec![self.synthetic_ident(&value.to_string(), *span)], span: self.span(*span) }
            }
            ls::Arg::Str(text, span) => {
                c::Path { parts: vec![self.synthetic_ident(text, *span)], span: self.span(*span) }
            }
        }
    }

    /// An [`ls::Arg`] written where the core AST wants one plain identifier (`for` variable).
    fn arg_ident(&self, arg: &ls::Arg) -> c::Ident {
        match arg {
            ls::Arg::Name(ident) | ls::Arg::Global(ident) | ls::Arg::Local(ident) => self.ident(ident),
            ls::Arg::Int(value, span) => self.synthetic_ident(&value.to_string(), *span),
            ls::Arg::Str(text, span) => self.synthetic_ident(text, *span),
        }
    }

    fn call(&self, call: &ls::Call) -> c::Call {
        c::Call {
            callee: self.path_of(&call.op),
            args: call.args.iter().map(|arg| self.arg_expr(arg)).collect(),
            names: vec![None; call.args.len()],
            span: self.span(call.span),
        }
    }

    fn expr(&self, expr: &ls::Expr) -> c::Expr {
        match expr {
            ls::Expr::Value(arg) => self.arg_expr(arg),
            ls::Expr::Neg(inner, span) => c::Expr::Unary {
                neg: true,
                not: false,
                expr: Box::new(self.expr(inner)),
                span: self.span(*span),
            },
            ls::Expr::Bin { op, left, right, span } => c::Expr::Binary {
                op: bin_op(*op),
                left: Box::new(self.expr(left)),
                right: Box::new(self.expr(right)),
                span: self.span(*span),
            },
        }
    }

    fn cond(&self, cond: &ls::Cond) -> c::Expr {
        match cond {
            ls::Cond::Cmp { op, left, right, span } => c::Expr::Binary {
                op: cmp_op(*op),
                left: Box::new(self.expr(left)),
                right: Box::new(self.expr(right)),
                span: self.span(*span),
            },
            ls::Cond::Call(call) => c::Expr::Call(self.call(call)),
            ls::Cond::Not(inner, span) => c::Expr::Unary {
                neg: false,
                not: true,
                expr: Box::new(self.cond(inner)),
                span: self.span(*span),
            },
            ls::Cond::And(parts) => self.fold(parts, c::BinOp::And),
            ls::Cond::Or(parts) => self.fold(parts, c::BinOp::Or),
        }
    }

    /// `And`/`Or` have no span of their own in the legacy tree: fold left, spanning the parts.
    fn fold(&self, parts: &[ls::Cond], op: c::BinOp) -> c::Expr {
        let mut iter = parts.iter();
        let Some(first) = iter.next() else {
            return c::Expr::Number { milli: 1000, span: self.zero_span() };
        };
        let mut acc = self.cond(first);
        for part in iter {
            let span = uw_diag::Span { start: cond_span(first).start, end: cond_span(part).end };
            acc = c::Expr::Binary {
                op,
                left: Box::new(acc),
                right: Box::new(self.cond(part)),
                span: self.span(span),
            };
        }
        acc
    }

    fn block(&self, block: &ls::Block) -> Vec<c::Stmt> {
        let mut out = Vec::new();
        for stmt in &block.stmts {
            out.extend(self.stmt(stmt));
        }
        out
    }

    fn stmt(&self, stmt: &ls::Stmt) -> Vec<c::Stmt> {
        match stmt {
            ls::Stmt::Call(call) => vec![c::Stmt::Call(self.call(call))],
            ls::Stmt::Assign { target, op, value, span } => vec![c::Stmt::Assign {
                place: self.arg_path(target),
                op: assign_op(*op),
                value: self.expr(value),
                span: self.span(*span),
            }],
            ls::Stmt::If { arms, otherwise, span } => self.if_chain(arms, otherwise.as_ref(), *span),
            // `require c`: the rest of the block runs only while `c` holds; for checking, the
            // condition inside a synthetic `If` with an empty body is walked exactly like that.
            ls::Stmt::Require { cond, span } => vec![c::Stmt::If {
                cond: self.cond(cond),
                then: Vec::new(),
                otherwise: None,
                span: self.span(*span),
            }],
            // `attempt { … } else attempt { … }`: flattened inline (the checker has no flow
            // sensitivity, so walking every arm's statements in order is the check).
            ls::Stmt::Attempt { arms, .. } => {
                let mut out = Vec::new();
                for arm in arms {
                    out.extend(self.block(arm));
                }
                out
            }
            ls::Stmt::For { var, kind, args, body, span } => {
                // The core loop variable is a bare name: `:i`/`$i` spellings lose their sigil here
                // (the legacy checker keeps its own locals; this converter feeds the core one).
                let mut var_ident = self.arg_ident(var);
                var_ident.text = var_ident.text.trim_start_matches([':', '$']).to_owned();
                vec![c::Stmt::For {
                    var: var_ident,
                    // `range(lo, hi)` (and the `lo..hi` sugar, which desugars to the same head)
                    // becomes the core range tuple the core `for` head reads; every other kind
                    // stays a call (the core resolves singular kind words itself).
                    iter: if kind.text == "range" && args.len() == 2 {
                        c::Expr::Tuple {
                            items: args.iter().map(|arg| self.arg_expr(arg)).collect(),
                            span: self.span(*span),
                        }
                    } else {
                        c::Expr::Call(c::Call {
                            callee: self.path_of(kind),
                            args: args.iter().map(|arg| self.arg_expr(arg)).collect(),
                            names: vec![None; args.len()],
                            span: self.span(*span),
                        })
                    },
                    filter: None,
                    body: self.block(body),
                    span: self.span(*span),
                }]
            }
        }
    }

    /// Legacy `if c { } else if c { } else { }` folded onto core's single-if shape.
    fn if_chain(
        &self,
        arms: &[(ls::Cond, ls::Block)],
        otherwise: Option<&ls::Block>,
        span: uw_diag::Span,
    ) -> Vec<c::Stmt> {
        let Some((cond, block)) = arms.first() else {
            return otherwise.map(|block| self.block(block)).unwrap_or_default();
        };
        let otherwise = if arms.len() > 1 {
            Some(self.if_chain(&arms[1..], otherwise, cond_span(&arms[1].0)))
        } else {
            otherwise.map(|block| self.block(block))
        };
        vec![c::Stmt::If {
            cond: self.cond(cond),
            then: self.block(block),
            otherwise,
            span: self.span(span),
        }]
    }

    /// A legacy `when` as a core condition expression. `When::Block` has no expression form:
    /// its statements become the body of a synthetic `Fn` orphan (prepended to the file), and
    /// the condition slot stays `None`.
    fn when_expr(&mut self, when: &Option<ls::When>) -> Option<c::Expr> {
        match when {
            None => None,
            Some(ls::When::Cond(cond)) => Some(self.cond(cond)),
            Some(ls::When::Block(block)) => {
                let body = self.block(block);
                self.orphan_seq += 1;
                let name = c::Ident {
                    text: format!("__legacy_when_{}", self.orphan_seq),
                    span: self.span(block.span),
                };
                self.orphans.push(c::Item::Fn {
                    inline: false,
                    name,
                    params: Vec::new(),
                    param_kinds: Vec::new(),
                    param_defaults: Vec::new(),
                    ret_kind: None,
                    ret_tuple: Vec::new(),
                    max: None,
                    body,
                    span: self.span(block.span),
                });
                None
            }
        }
    }

    fn place(&self, place: &Option<ls::Place>) -> c::OptionPlace {
        match place {
            Some(ls::Place::After(anchor)) => c::OptionPlace::After(self.path_of(anchor)),
            Some(ls::Place::Before(anchor)) => c::OptionPlace::Before(self.path_of(anchor)),
            None => c::OptionPlace::End,
        }
    }

    /// One legacy member as a menu option. `Field` members are record text: skipped (counted),
    /// no option. `RemoveOption` becomes an empty option (its id is kept, nothing to walk).
    fn member_option(&mut self, member: &ls::Member) -> Option<c::MenuOption> {
        match member {
            ls::Member::Text { text, span } => Some(c::MenuOption {
                id: self.synthetic_ident("text", *span),
                text: self.text_expr(text, *span),
                when: None,
                body: Vec::new(),
                place: c::OptionPlace::End,
                span: self.span(*span),
            }),
            ls::Member::Option { id, text, when, place, body, span } => {
                let when = self.when_expr(when);
                Some(c::MenuOption {
                    id: self.ident(id),
                    text: self.text_expr(text, *span),
                    when,
                    body: self.block(body),
                    place: self.place(place),
                    span: self.span(*span),
                })
            }
            ls::Member::ChangeOption { id, text, when, body, span } => {
                let when = self.when_expr(when);
                let text_expr = match text {
                    Some((text, text_span)) => self.text_expr(text, *text_span),
                    None => self.text_expr("", *span),
                };
                Some(c::MenuOption {
                    id: self.ident(id),
                    text: text_expr,
                    when,
                    body: body.as_ref().map(|block| self.block(block)).unwrap_or_default(),
                    place: c::OptionPlace::End,
                    span: self.span(*span),
                })
            }
            ls::Member::RemoveOption { id, span } => Some(c::MenuOption {
                id: self.ident(id),
                text: self.text_expr("", *span),
                when: None,
                body: Vec::new(),
                place: c::OptionPlace::End,
                span: self.span(*span),
            }),
            ls::Member::Field(_) => {
                self.skipped += 1;
                None
            }
        }
    }

    fn handler_screen_on(&self, handler: &ls::Handler) -> c::ScreenOn {
        c::ScreenOn {
            event: self.path_of(&handler.event),
            bound: None,
            body: self.block(&handler.body),
            span: self.span(handler.body.span),
        }
    }

    fn handler_record(&self, handler: &ls::Handler) -> c::RecordHandler {
        c::RecordHandler::On {
            event: self.path_of(&handler.event),
            bound: None,
            bound_kind: None,
            when: None,
            body: self.block(&handler.body),
            span: self.span(handler.body.span),
        }
    }

    /// `override menu camp` / `override menu_camp` as a core target path (`[menu, camp]`).
    fn override_target(&self, kind: &Option<ls::Ident>, name: &ls::Ident) -> c::Path {
        let mut parts = Vec::new();
        if let Some(kind) = kind {
            parts.extend(self.dotted_parts(kind));
        }
        parts.extend(self.dotted_parts(name));
        let start = kind.as_ref().map_or(name.span.start, |kind| kind.span.start);
        c::Path { parts, span: self.span(uw_diag::Span { start, end: name.span.end }) }
    }

    fn item(&mut self, item: &ls::Item) -> Vec<c::Item> {
        match item {
            ls::Item::Override { kind, name, handlers, members, span } => {
                let target = self.override_target(kind, name);
                // Record-text fields keep one skeleton string on the `Override` (the checker
                // never walks it); the fields themselves are counted as skipped, in
                // `member_option`, like every other record-text line.
                let record_lines: Vec<String> = members
                    .iter()
                    .filter_map(|member| match member {
                        ls::Member::Field(field) => {
                            Some(format!("{} {}", field.name.text, field.value))
                        }
                        _ => None,
                    })
                    .collect();
                let mut out = vec![c::Item::Override {
                    target: target.clone(),
                    index: None,
                    params: Vec::new(),
                    param_kinds: Vec::new(),
                    answer: None,
                    text: None,
                    when: None,
                    disable: false,
                    body: None,
                    record: if record_lines.is_empty() {
                        None
                    } else {
                        Some(record_lines.join("\n"))
                    },
                    span: self.span(*span),
                }];
                for handler in handlers {
                    out.push(c::Item::On {
                        event: self.path_of(&handler.event),
                        bound: None,
                        bound_kind: None,
                        more: Vec::new(),
                        when: None,
                        max: None,
                        body: self.block(&handler.body),
                        span: self.span(handler.body.span),
                    });
                }
                for member in members {
                    if let Some(option) = self.member_option(member) {
                        out.push(c::Item::Extend {
                            target: target.clone(),
                            options: vec![option.clone()],
                            span: option.span,
                        });
                    }
                }
                out
            }
            ls::Item::New { id, text, handlers, members, span } => {
                if id.text.starts_with("menu_") {
                    let bare = id.text.strip_prefix("menu_").unwrap_or(&id.text).to_owned();
                    let fields = match text {
                        Some((text, text_span)) => {
                            vec![(self.synthetic_ident("text", *text_span), self.text_expr(text, *text_span))]
                        }
                        None => Vec::new(),
                    };
                    let mut options = Vec::new();
                    for member in members {
                        if let Some(option) = self.member_option(member) {
                            options.push(option);
                        }
                    }
                    vec![c::Item::Menu {
                        name: c::Ident { text: bare, span: self.span(id.span) },
                        fields,
                        handlers: handlers.iter().map(|handler| self.handler_screen_on(handler)).collect(),
                        options,
                        span: self.span(*span),
                    }]
                } else {
                    // A non-menu `new`: a `NewRecord` skeleton (kind from the id's prefix —
                    // the checker walks only handlers, never kind/like/body) plus synthetic
                    // `Extend`s so member bodies are walked too.
                    let kind_text = id
                        .text
                        .split('_')
                        .next()
                        .filter(|part| !part.is_empty())
                        .unwrap_or("record")
                        .to_owned();
                    let kind = self.synthetic_ident(&kind_text, id.span);
                    let target = c::Path {
                        parts: vec![kind.clone(), self.ident(id)],
                        span: self.span(*span),
                    };
                    let mut out = vec![c::Item::NewRecord {
                        kind,
                        id: self.ident(id),
                        like: self.synthetic_ident("none", id.span),
                        body: Vec::new(),
                        handlers: handlers.iter().map(|handler| self.handler_record(handler)).collect(),
                        span: self.span(*span),
                    }];
                    if let Some((text, text_span)) = text {
                        out.push(c::Item::Extend {
                            target: target.clone(),
                            options: vec![c::MenuOption {
                                id: self.synthetic_ident("text", *text_span),
                                text: self.text_expr(text, *text_span),
                                when: None,
                                body: Vec::new(),
                                place: c::OptionPlace::End,
                                span: self.span(*text_span),
                            }],
                            span: self.span(*text_span),
                        });
                    }
                    for member in members {
                        if let Some(option) = self.member_option(member) {
                            out.push(c::Item::Extend {
                                target: target.clone(),
                                options: vec![option.clone()],
                                span: option.span,
                            });
                        }
                    }
                    out
                }
            }
            ls::Item::On { path, body, span } => vec![c::Item::On {
                event: self.path_of_many(path),
                bound: None,
                bound_kind: None,
                more: Vec::new(),
                when: None,
                max: None,
                body: self.block(body),
                span: self.span(*span),
            }],
            ls::Item::Fn { name, params, body, span, test: _ } => vec![c::Item::Fn {
                inline: false,
                name: self.ident(name),
                params: params.iter().map(|param| self.ident(param)).collect(),
                // Legacy params carry no kinds: one `None` per param (the `test` flag is
                // dropped — a condition word walks exactly like a plain function here).
                param_kinds: vec![None; params.len()],
                param_defaults: vec![None; params.len()],
                ret_kind: None,
                ret_tuple: Vec::new(),
                max: None,
                body: self.block(body),
                span: self.span(*span),
            }],
            ls::Item::Save { name, value, span } => vec![c::Item::Var(c::VarDecl {
                kind: None,
                name: self.ident(name),
                init: Some(self.expr(value)),
                range: None,
                ty: None,
                span: self.span(*span),
            })],
            ls::Item::Every { interval, body, span } => vec![c::Item::Every {
                period: self.number(interval_milli(interval), *span),
                when: None,
                body: self.block(body),
                span: self.span(*span),
            }],
            ls::Item::Area { .. } => {
                // A polygon has no core-checkable expression: skipped, counted.
                self.skipped += 1;
                Vec::new()
            }
            ls::Item::AreaEnter { area, when, body, span } => {
                let when = self.when_expr(when);
                vec![c::Item::On {
                    event: c::Path {
                        parts: vec![
                            c::Ident {
                                text: "enter".to_owned(),
                                span: self.span(uw_diag::Span {
                                    start: span.start,
                                    end: span.start.saturating_add(5).min(span.end),
                                }),
                            },
                            self.ident(area),
                        ],
                        span: self.span(*span),
                    },
                    bound: None,
                    bound_kind: None,
                    more: Vec::new(),
                    when,
                    max: None,
                    body: self.block(body),
                    span: self.span(*span),
                }]
            }
            ls::Item::Like { kind, id, like, fields, span } => {
                // Record text (`level 22`, `name "…"`) has no expression form: an empty
                // `NewRecord` skeleton is emitted and every field line is counted skipped.
                self.skipped += fields.len();
                vec![c::Item::NewRecord {
                    kind: self.ident(kind),
                    id: self.ident(id),
                    like: self.ident(like),
                    body: Vec::new(),
                    handlers: Vec::new(),
                    span: self.span(*span),
                }]
            }
            ls::Item::Dialog { name, lines, .. } => lines
                .iter()
                .map(|line| {
                    let when = self.when_expr(&line.when);
                    c::Item::Talk {
                        player: line.speaker.text == "player",
                        from: self.ident(&line.speaker),
                        to: self.ident(name),
                        text: self.text_expr(&line.text, line.span),
                        when,
                        body: line.body.as_ref().map(|block| self.block(block)).unwrap_or_default(),
                        span: self.span(line.span),
                    }
                })
                .collect(),
        }
    }
}

/// The first byte of a condition's written span (for `And`/`Or` folds and nested `If`s, whose
/// legacy nodes carry no span of their own).
fn cond_span(cond: &ls::Cond) -> uw_diag::Span {
    match cond {
        ls::Cond::Cmp { span, .. } => *span,
        ls::Cond::Call(call) => call.span,
        ls::Cond::Not(_, span) => *span,
        ls::Cond::And(parts) | ls::Cond::Or(parts) => parts.first().map(cond_span).unwrap_or(uw_diag::Span { start: 0, end: 0 }),
    }
}

/// A core span back to the legacy form (only `start`/`end` are ever read back).
fn span_span(span: c::Span) -> uw_diag::Span {
    uw_diag::Span { start: span.start, end: span.end }
}

fn assign_op(op: ls::AssignOp) -> c::AssignOp {
    match op {
        ls::AssignOp::Set => c::AssignOp::Set,
        ls::AssignOp::Add => c::AssignOp::Add,
        ls::AssignOp::Sub => c::AssignOp::Sub,
        ls::AssignOp::Mul => c::AssignOp::Mul,
        ls::AssignOp::Div => c::AssignOp::Div,
        ls::AssignOp::Mod => c::AssignOp::Rem,
    }
}

fn bin_op(op: ls::BinOp) -> c::BinOp {
    match op {
        ls::BinOp::Add => c::BinOp::Add,
        ls::BinOp::Sub => c::BinOp::Sub,
        ls::BinOp::Mul => c::BinOp::Mul,
        ls::BinOp::Div => c::BinOp::Div,
        ls::BinOp::Mod => c::BinOp::Rem,
    }
}

fn cmp_op(op: ls::CmpOp) -> c::BinOp {
    match op {
        ls::CmpOp::Eq => c::BinOp::Eq,
        ls::CmpOp::Ne => c::BinOp::Ne,
        ls::CmpOp::Gt => c::BinOp::Gt,
        ls::CmpOp::Ge => c::BinOp::Ge,
        ls::CmpOp::Lt => c::BinOp::Lt,
        ls::CmpOp::Le => c::BinOp::Le,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn convert(text: &str) -> ConvertedForCheck {
        let tree = uw_syntax::parse(text).unwrap_or_else(|e| panic!("legacy parse failed: {e:?}\n{text}"));
        file_for_check(&tree, text, "test.uw")
    }

    fn diags(text: &str) -> Vec<uw_core::check::Diagnostic> {
        let converted = convert(text);
        uw_core::check::check_file_with(&converted.file, uw_core::ty::KitData::embedded()).diagnostics
    }

    fn has_e2(text: &str) -> bool {
        diags(text).iter().any(|d| d.code == uw_core::error::E2_TYPE_MISUSE)
    }

    const BROKEN_ASSIGN: &str = "mod m\n\non game.start {\n    $g_x = \"hi\" + 1\n}\n";

    #[test]
    fn text_plus_number_is_e2_at_its_line() {
        assert!(has_e2(BROKEN_ASSIGN), "{:?}", diags(BROKEN_ASSIGN));
        let all = diags(BROKEN_ASSIGN);
        let e2 = all.iter().find(|d| d.code == uw_core::error::E2_TYPE_MISUSE).expect("E2");
        assert_eq!(uw_core::error::line_col(BROKEN_ASSIGN, e2.span.start).0, 4, "{e2:?}");
    }

    #[test]
    fn a_clean_praven_shaped_override_has_no_errors() {
        let text = "mod praven_start\n\noverride menu start_phase_2 {\n    on enter {\n        party_relocate_near_party(p_main_party, p_town_6, 1)\n        change_screen_map()\n    }\n}\n";
        let errors: Vec<_> = diags(text).into_iter().filter(|d| d.severity().is_error()).collect();
        assert!(errors.is_empty(), "{errors:?}");
    }

    #[test]
    fn true_and_false_become_numbers_not_bools() {
        let converted = convert("mod m\n\nsave rich = true\nsave poor = false\n");
        let inits: Vec<i64> = converted
            .file
            .items
            .iter()
            .filter_map(|item| match item {
                c::Item::Var(decl) => match &decl.init {
                    Some(c::Expr::Number { milli, .. }) => Some(*milli),
                    other => panic!("var init is not a Number: {other:?}"),
                },
                _ => None,
            })
            .collect();
        assert_eq!(inits, vec![1000, 0]);
    }

    #[test]
    fn every_interval_parses_to_milli_with_zero_fallback() {
        assert_eq!(interval_milli("24"), 24000);
        assert_eq!(interval_milli("0.5"), 500);
        assert_eq!(interval_milli("1.25"), 1250);
        assert_eq!(interval_milli("bogus"), 0);
        let converted = convert("mod m\n\nevery 0.5 hours {\n    display_message(\"tick\")\n}\n");
        let c::Item::Every { period, .. } = &converted.file.items[0] else {
            panic!("expected Every, got {:?}", converted.file.items[0]);
        };
        assert!(matches!(period, c::Expr::Number { milli: 500, .. }), "{period:?}");
    }

    #[test]
    fn for_range_becomes_a_tuple_with_its_two_arguments() {
        let converted = convert(
            "mod m\n\non game.start {\n    for :i in range(0, 10) {\n        display_message(\"x\")\n    }\n}\n",
        );
        let c::Item::On { body, .. } = &converted.file.items[0] else { panic!("expected On") };
        let c::Stmt::For { var, iter, .. } = &body[0] else { panic!("expected For, got {:?}", body[0]) };
        // The core loop variable is a bare name (the sigil is the legacy spelling's, dropped here).
        assert_eq!(var.text, "i");
        let c::Expr::Tuple { items, .. } = iter else { panic!("expected Tuple iter, got {iter:?}") };
        assert_eq!(items.len(), 2);
    }

    #[test]
    fn attempt_arms_flatten_inline_and_require_becomes_an_if() {
        // The broken assignment sits in the second `attempt` arm: flattening must still walk it.
        let text = "mod m\n\non game.start {\n    attempt {\n        require party_is_active(p_town_6)\n    } else attempt {\n        $g_x = \"hi\" + 1\n    }\n}\n";
        assert!(has_e2(text), "{:?}", diags(text));
        let converted = convert(text);
        let c::Item::On { body, .. } = &converted.file.items[0] else { panic!("expected On") };
        assert!(
            matches!(&body[0], c::Stmt::If { then, .. } if then.is_empty()),
            "require must become an empty synthetic If, got {:?}",
            body[0]
        );
    }

    #[test]
    fn a_when_block_is_walked_as_a_prepended_synthetic_fn() {
        let text = "mod m\n\noverride menu camp {\n    option wait_here \"Wait\" when {\n        $g_x = \"hi\" + 1\n    } {\n    }\n}\n";
        assert!(has_e2(text), "{:?}", diags(text));
        let converted = convert(text);
        let c::Item::Fn { name, body, .. } = &converted.file.items[0] else {
            panic!("orphan When::Block Fn must be prepended, got {:?}", converted.file.items[0])
        };
        assert!(name.text.starts_with("__legacy_when_"), "{}", name.text);
        assert!(!body.is_empty());
    }

    #[test]
    fn dialog_lines_become_talks_with_player_flags() {
        let converted = convert(
            "mod m\n\ndialog trp_king_harlaus first_meeting {\n    trp_king_harlaus: \"Hello.\"\n    player: \"Hi.\" -> end\n}\n",
        );
        let players: Vec<bool> = converted
            .file
            .items
            .iter()
            .map(|item| match item {
                c::Item::Talk { player, .. } => *player,
                other => panic!("expected Talk, got {other:?}"),
            })
            .collect();
        assert_eq!(players, vec![false, true]);
    }

    #[test]
    fn new_menu_shaped_id_becomes_a_menu_other_ids_a_record() {
        let converted = convert(
            "mod m\n\nnew menu_uw_ask \"Really?\" {\n    on enter {\n        display_message(\"hi\")\n    }\n    option yes \"Yes\" {\n    }\n}\n",
        );
        let c::Item::Menu { name, handlers, options, .. } = &converted.file.items[0] else {
            panic!("menu-shaped new must become Menu, got {:?}", converted.file.items[0])
        };
        assert_eq!(name.text, "uw_ask");
        assert_eq!(handlers.len(), 1);
        assert_eq!(options.len(), 1);

        let converted = convert(
            "mod m\n\nnew trp_uw_guard \"Guard\" {\n    on spawn {\n        display_message(\"x\")\n    }\n}\n",
        );
        let c::Item::NewRecord { handlers, body, .. } = &converted.file.items[0] else {
            panic!("non-menu new must become NewRecord, got {:?}", converted.file.items[0])
        };
        assert_eq!(handlers.len(), 1);
        assert!(body.is_empty(), "record text is a skeleton: {body:?}");
    }

    #[test]
    fn area_enter_becomes_on_enter_area() {
        let converted = convert("mod m\n\non enter mountain_road {\n    display_message(\"in\")\n}\n");
        let c::Item::On { event, .. } = &converted.file.items[0] else { panic!("expected On") };
        assert_eq!(
            event.parts.iter().map(|p| p.text.as_str()).collect::<Vec<_>>(),
            vec!["enter", "mountain_road"]
        );
    }

    #[test]
    fn skipped_counts_area_likes_and_override_fields() {
        let text = "mod m\n\narea mountain_road [(10, 20), (30, 20), (20, 40)]\n\n\
                    troop uw_guard like trp_swadian_recruit {\n    level 22\n    name \"Guard\"\n}\n\n\
                    override troop trp_player {\n    agility 18\n}\n";
        let converted = convert(text);
        // 1 area + 2 like field lines + 1 override field = 4 skipped constructs.
        assert_eq!(converted.skipped, 4, "{:?}", converted.file.items);
        assert!(
            converted.file.items.iter().any(|item| matches!(
                item,
                c::Item::NewRecord { body, .. } if body.is_empty()
            )),
            "like must leave a NewRecord skeleton"
        );
    }

    #[test]
    fn globals_and_locals_keep_their_sigil_as_one_path_part() {
        let converted = convert(
            "mod m\n\nfn give_gold(:amount) {\n    troop_add_gold(trp_player, :amount)\n}\n\non game.start {\n    $g_x = :amount + 1\n}\n",
        );
        let body = converted
            .file
            .items
            .iter()
            .find_map(|item| match item {
                c::Item::On { body, .. } => Some(body),
                _ => None,
            })
            .expect("On item");
        let c::Stmt::Assign { place, .. } = &body[0] else { panic!("expected Assign, got {:?}", body[0]) };
        assert_eq!(place.parts.len(), 1);
        assert_eq!(place.parts[0].text, "$g_x");

        let c::Item::Fn { body, param_kinds, .. } = &converted.file.items[0] else { panic!("expected Fn") };
        assert!(param_kinds.iter().all(Option::is_none));
        let c::Stmt::Call(call) = &body[0] else { panic!("expected Call, got {:?}", body[0]) };
        let c::Expr::Path(path) = &call.args[1] else { panic!("expected Path arg, got {:?}", call.args[1]) };
        assert_eq!(path.parts.len(), 1);
        assert_eq!(path.parts[0].text, ":amount");
    }
}
