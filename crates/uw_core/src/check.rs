//! The type checker skeleton (ROADMAP B0.4): it walks a parsed file, asks [`crate::ty::type_of`] for
//! every expression's type, records them in a side table ([`Types`], keyed by [`ExprId`]) and collects
//! diagnostics — a type mismatch on the obvious cases and an "assumed number" note wherever the type
//! is unknown (U15). `uw build`/`uw check` run it via `check_file_with` (`uw_cli` core_build)
//! and failing diagnostics stop the build before locks are written; the lowering itself does
//! not consume this side table yet (it recomputes types).
//!
//! B0.5 first slice: every diagnostic *is* a [`uw_diag::Diagnostic`] (W8-29 step 3): a stable
//! catalog `E`/`W` code ([`DiagKind::code`]), the byte range it points at and a `help` line, rendered
//! in the M4 §3 / `uw_diag` frame (`error[Exxx]: …`, `--> file:line:col`, source line + carets,
//! `= help: …`). Severity is derived from the code (the catalog entry, via
//! `uw_diag::Diagnostic::severity`) and the checker's kind from the code too
//! ([`DiagKind::from_code`]), so neither is stored. The texts stay generic where B1–B3 fill them.
//!
//! SAL-A17: the side table is spanned — [`Types::span_of`] returns the source span recorded for an
//! [`ExprId`] beside its type, so a consumer can pair a type (or its scale) with its source range
//! without re-walking the AST (the golden scale dump used to re-derive that pairing itself).
//!
//! B1.2 scale extraction: every expression also gets a scale side-channel ([`Types::scale`]) from
//! its type ([`crate::ty::type_of_with`] over [`KitData`]) — whole literals, Raw getters, counters
//! and `.length` are [`Scale::Raw`]; fractional literals, divisions, `*_fixed_point` parameters
//! and mixes are [`Scale::Milli`] (`Milli` wins). The boundary conversions themselves stay the
//! lowering's (a `Milli` value into a Raw slot is truncated there); the checker only warns where
//! the loss is certain: a fractional *constant* into a known Raw parameter is a W2
//! ([`DiagKind::FractionToWhole`]), and the old `int` type word where a type is written is E3
//! ([`DiagKind::NotAType`]). Kit parameter scales come from the embedded B1.1 data; a call's
//! arguments are aligned to its parameter rows by count (a leading destination row is the result
//! slot UW never writes, a leading subject row is the bound object), and a property assignment
//! uses its setter's value row — see `check_call` / the `Assign` arm. [`lock_declared_scales`]
//! is the pure bridge to `slots.lock`: it locks each declared field's inferred scale through
//! [`SlotLock::set_scale`], whose `KAYIT KIRAR` refusal is the save-break guard.

use crate::ast::{
    AssignOp, Block, Call, Expr, ExprId, File, Ident, Item, RecordHandler, Span, Stmt, TextPart,
    Wait,
};
use crate::slots::SlotLock;
use crate::ty::{is_fractional_literal, type_of_with, KitData, Scale, Ty};

/// The B0.5 error-model skeleton lives in [`crate::error`] (codes, severity,
/// `uw_diag`-shaped rendering); see `error.rs` module docs.
use crate::error;

pub use error::Severity;

/// Which sort of problem a [`Diagnostic`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum DiagKind {
    /// Two known types that cannot meet (a `text` added to a number, a `text` condition, …).
    TypeMismatch,
    /// The type is unknown from the node kind alone; the value is treated as a number for now (U15).
    AssumedNumber,
    /// B1.2: a fractional constant goes where a whole number is taken and is truncated (W2).
    FractionToWhole,
    /// B1.2: `int` used as a type word — every number is `number` (E3).
    NotAType,
}

impl DiagKind {
    /// The stable printed code of this kind (M4 §3 skeleton in [`error`]): type misuse is
    /// `E2`; the assumed-number report is the provisional `W3`.
    pub fn code(self) -> &'static str {
        match self {
            DiagKind::TypeMismatch => error::E2_TYPE_MISUSE,
            DiagKind::AssumedNumber => error::W_ASSUMED_NUMBER,
            DiagKind::FractionToWhole => error::W2_FRACTION_TO_WHOLE,
            DiagKind::NotAType => error::E3_NOT_A_TYPE,
        }
    }

    /// Type mismatches fail the build; an assumed number is a warning (today's behaviour —
    /// treated as a number — is kept, the guess is only written down). Derived from the code's
    /// catalog entry, exactly as `uw_diag::Diagnostic::severity` derives it for a stored
    /// diagnostic, so a kind and its diagnostic can never disagree.
    pub fn severity(self) -> Severity {
        error::severity_of(self.code())
    }

    /// The kind a stored diagnostic's code means, in either spelling (short `E2` or long
    /// `E0302`): the code→kind map is injective over the four checker codes, so a
    /// `uw_diag::Diagnostic` needs no stored `kind` field. `None` for any other code.
    pub fn from_code(code: &str) -> Option<DiagKind> {
        // `short_code` normalises the long spelling to the short one; an uncatalogued
        // code keeps its own spelling and simply matches nothing below.
        match error::short_code(code).unwrap_or(code) {
            c if c == error::E2_TYPE_MISUSE => Some(DiagKind::TypeMismatch),
            c if c == error::W_ASSUMED_NUMBER => Some(DiagKind::AssumedNumber),
            c if c == error::W2_FRACTION_TO_WHOLE => Some(DiagKind::FractionToWhole),
            c if c == error::E3_NOT_A_TYPE => Some(DiagKind::NotAType),
            _ => None,
        }
    }
}

/// One finding, with the expression it points at: exactly `uw_diag::Diagnostic`
/// (`code`, `message`, `span`, `notes`, `help`) — there is no mirror type any more
/// (W8-29 step 3). Severity is the catalog severity of `code`
/// ([`uw_diag::Diagnostic::severity`]) and the checker's kind is
/// [`DiagKind::from_code`]`(code)`, so neither is stored; render with
/// `diagnostic.render(&uw_diag::SourceFile::new(file.path, file.source))`.
pub use uw_diag::Diagnostic;

/// Build one finding of `kind` at an AST `span` (the AST span's `line` is dropped: the
/// `uw_diag` span is the byte range only, and the line is recomputed from the text at
/// render time). This free constructor stands in for the old inherent `Diagnostic::new`:
/// an inherent impl on the foreign `uw_diag` type cannot be added from `uw_core`.
/// The stored `code` is the kind's catalog constant, so the derived severity and kind
/// always match the kind it was built from.
fn new_diagnostic(
    kind: DiagKind,
    span: crate::ast::Span,
    message: String,
    help: Option<String>,
) -> Diagnostic {
    Diagnostic {
        code: kind.code(),
        message,
        span: uw_diag::Span {
            start: span.start,
            end: span.end,
        },
        notes: Vec::new(),
        help,
    }
}

/// The side table of expression types (ROADMAP B0.4: `Types: ExprId → Ty`). Ids are assigned in walk
/// order in this stage; giving the AST stable ids is work for the later half of B0.4.
///
/// SAL-A17: `spans` is a parallel table — `spans[i]` is the source span of the expression whose type
/// is `tys[i]` (`ExprId(i)`), recorded when the checker walked that expression. The two vectors stay
/// the same length by construction: [`Types::push`] is the only append site and it appends to both,
/// so an id that resolves in one resolves in the other (see [`Types::spanned`]).
#[derive(Debug, Clone, Default)]
pub struct Types {
    tys: Vec<Ty>,
    spans: Vec<Span>,
    /// Memo of `type_of_with` by expression node (pointer identity within one check run: the
    /// AST outlives the report). The checker used to re-type every subtree at each ancestor
    /// (the entry walk, then again for the operand rules), which is quadratic on a deep chain;
    /// the second and third lookups of the same node are now table hits. Not part of equality:
    /// two runs that recorded the same types are the same table, memo or not.
    memo: std::collections::HashMap<usize, Ty>,
}

impl PartialEq for Types {
    fn eq(&self, other: &Self) -> bool {
        self.tys == other.tys && self.spans == other.spans
    }
}

impl Types {
    pub fn get(&self, id: ExprId) -> Option<&Ty> {
        self.tys.get(id.0 as usize)
    }

    /// The recorded expression's number scale (B1.2): `Some(Raw)`/`Some(Milli)` for a number,
    /// `None` for a non-number or an id outside the table. This is the per-expression scale side
    /// channel beside [`Types::get`]; the type itself already carries the same scale.
    pub fn scale(&self, id: ExprId) -> Option<Scale> {
        self.get(id).and_then(Ty::scale)
    }

    /// The source span recorded for `id` when the checker walked that expression (SAL-A17), kept in
    /// the AST span's full form (byte range plus line, unlike a diagnostic's byte-only range).
    /// `None` for an id outside the table, exactly like [`Types::get`].
    pub fn span_of(&self, id: ExprId) -> Option<Span> {
        self.spans.get(id.0 as usize).copied()
    }

    /// The type and span recorded for `id` as one aligned pair (SAL-A17): both sides come from the
    /// same table row, so a consumer (the golden scale dump, a later lowering pass) never has to
    /// re-walk the AST to learn which source range a type belongs to. `None` outside the table.
    pub fn spanned(&self, id: ExprId) -> Option<(&Ty, Span)> {
        Some((self.get(id)?, self.span_of(id)?))
    }

    pub fn len(&self) -> usize {
        self.tys.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tys.is_empty()
    }

    fn push(&mut self, ty: Ty, span: Span) -> ExprId {
        let id = ExprId(self.tys.len() as u32);
        self.tys.push(ty);
        self.spans.push(span);
        id
    }

    /// `type_of_with` memoized by node identity (see the `memo` field): the same subtree is
    /// typed once per check run, however many ancestors ask again.
    fn type_of(&mut self, expr: &Expr, kit: &KitData) -> Ty {
        let key = expr as *const Expr as usize;
        if let Some(ty) = self.memo.get(&key) {
            return ty.clone();
        }
        let ty = crate::ty::type_of_with(expr, kit);
        self.memo.insert(key, ty.clone());
        ty
    }
}

/// What a check found: every diagnostic, plus the type of every expression that was walked.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CheckReport {
    pub diagnostics: Vec<Diagnostic>,
    pub types: Types,
}

impl CheckReport {
    // The kind filters compare the stored catalog code (injective with the kind,
    // see `DiagKind::from_code`); the severity filters compare the derived severity.
    pub fn mismatches(&self) -> impl Iterator<Item = &Diagnostic> {
        self.diagnostics
            .iter()
            .filter(|d| d.code == DiagKind::TypeMismatch.code())
    }

    pub fn assumed_numbers(&self) -> impl Iterator<Item = &Diagnostic> {
        self.diagnostics
            .iter()
            .filter(|d| d.code == DiagKind::AssumedNumber.code())
    }

    /// The B1.2 W2 warnings: a fractional constant into a known whole-number parameter.
    pub fn fraction_to_whole(&self) -> impl Iterator<Item = &Diagnostic> {
        self.diagnostics
            .iter()
            .filter(|d| d.code == DiagKind::FractionToWhole.code())
    }

    /// The B1.2 E3 errors: the `int` type word where a type is written.
    pub fn not_a_type(&self) -> impl Iterator<Item = &Diagnostic> {
        self.diagnostics
            .iter()
            .filter(|d| d.code == DiagKind::NotAType.code())
    }

    /// The findings that fail the build ([`Severity::Error`]).
    pub fn errors(&self) -> impl Iterator<Item = &Diagnostic> {
        self.diagnostics.iter().filter(|d| d.severity().is_error())
    }

    /// The findings that only warn ([`Severity::Warning`]: assumed numbers today).
    pub fn warnings(&self) -> impl Iterator<Item = &Diagnostic> {
        self.diagnostics
            .iter()
            .filter(|d| d.severity().is_warning())
    }

    fn mismatch(&mut self, span: crate::ast::Span, message: String, help: &str) {
        self.diagnostics.push(new_diagnostic(
            DiagKind::TypeMismatch,
            span,
            message,
            Some(help.to_owned()),
        ));
    }

    fn push_fraction_to_whole(&mut self, span: crate::ast::Span, message: String) {
        self.diagnostics.push(new_diagnostic(
            DiagKind::FractionToWhole,
            span,
            message,
            Some("write a whole number here, or scale the value for a milli parameter".to_owned()),
        ));
    }

    fn push_not_a_type(&mut self, word: &Ident) {
        self.diagnostics.push(new_diagnostic(
            DiagKind::NotAType,
            word.span,
            "'int' is not a UW type; every number is 'number'".to_owned(),
            Some("write 'number' instead of 'int'".to_owned()),
        ));
    }
}

/// Check one parsed file against the embedded kit data ([`KitData::embedded`]). Purely additive:
/// the result is a report the caller may print or ignore.
pub fn check_file(file: &File) -> CheckReport {
    check_file_with(file, KitData::embedded())
}

/// Check one parsed file against `kit` data (B1.2): [`check_file`] with the scales/results table
/// supplied by the caller (tests inject a synthetic table; a build without kit data passes
/// [`KitData::empty`] and gets AST-rule scales only).
pub fn check_file_with(file: &File, kit: &KitData) -> CheckReport {
    // Same big-stack discipline as the lowering entry: the checker walk recurses over the
    // deepest trees the parser admits, composed inside nested blocks.
    crate::run_on_big_stack(|| {
        let mut report = CheckReport::default();
        for item in &file.items {
            check_item(item, kit, &mut report);
        }
        report
    })
}

/// The scale each declared object field (`var agent.stamina = …`) starts from, as
/// `(kind, name, scale)` in declaration order (B1.2 → B1.4): a field whose initializer types as a
/// number. A field with no initializer, or a non-number one, declares no scale here.
pub fn declared_field_scales(file: &File, kit: &KitData) -> Vec<(String, String, Scale)> {
    let mut out = Vec::new();
    for item in &file.items {
        if let Item::Var(decl) = item {
            if let (Some(kind), Some(init)) = (&decl.kind, &decl.init) {
                if let Some(scale) = type_of_with(init, kit).scale() {
                    out.push((kind.text.clone(), decl.name.text.clone(), scale));
                }
            }
        }
    }
    out
}

/// Locks every declared field's inferred scale (across `files`, against the embedded kit data)
/// into a `slots.lock` through [`SlotLock::set_scale`] — the pure bridge from the checker to the
/// lock (B1.2/B1.4). The first field whose locked scale differs fails with `set_scale`'s
/// `KAYIT KIRAR` error (E7 territory); locking the same scale again is fine. The caller owns the
/// lock and decides when locking happens (the build's slot pass), so `check_file` stays pure.
pub fn lock_declared_scales(lock: &mut SlotLock, files: &[&File]) -> Result<(), crate::Error> {
    let kit = KitData::embedded();
    for file in files {
        for (kind, name, scale) in declared_field_scales(file, kit) {
            lock.set_scale(&kind, &name, scale)?;
        }
    }
    Ok(())
}

/// The E3 check (B1.2): a written type word that is not a UW type. Only `int` is checkable from
/// the AST alone — it is the old-language number word every number replaces with `number`; the
/// other old words (`record`, `group`, …) are the parser's E4 territory (B3.9).
fn check_type_word(word: &Ident, report: &mut CheckReport) {
    if word.text == "int" {
        report.push_not_a_type(word);
    }
}

fn check_item(item: &Item, kit: &KitData, report: &mut CheckReport) {
    match item {
        Item::Const { value, .. } => check_expr(value, kit, report),
        Item::Var(decl) => {
            if let Some(init) = &decl.init {
                check_expr(init, kit, report);
            }
            if let Some((lo, hi)) = &decl.range {
                check_expr(lo, kit, report);
                check_expr(hi, kit, report);
            }
            if let Some(ty) = &decl.ty {
                check_type_word(&ty.name, report);
                if let Some(of) = &ty.of {
                    check_type_word(of, report);
                }
                if let Some(size) = &ty.size {
                    check_expr(size, kit, report);
                }
                if let Some(max) = &ty.max {
                    check_expr(max, kit, report);
                }
            }
        }
        Item::Fn {
            param_defaults,
            param_kinds,
            ret_kind,
            ret_tuple,
            max,
            body,
            ..
        } => {
            for kind in param_kinds.iter().flatten() {
                check_type_word(kind, report);
            }
            if let Some(kind) = ret_kind {
                check_type_word(kind, report);
            }
            for kind in ret_tuple {
                check_type_word(kind, report);
            }
            for default in param_defaults.iter().flatten() {
                check_expr(default, kit, report);
            }
            if let Some(max) = max {
                check_expr(max, kit, report);
            }
            check_block(body, kit, report);
        }
        Item::Event { param_kinds, .. } => {
            for kind in param_kinds.iter().flatten() {
                check_type_word(kind, report);
            }
        }
        Item::On {
            bound_kind,
            more,
            when,
            body,
            ..
        } => {
            if let Some(kind) = bound_kind {
                check_type_word(kind, report);
            }
            for (_, kind) in more {
                if let Some(kind) = kind {
                    check_type_word(kind, report);
                }
            }
            check_condition(when.as_ref(), kit, report);
            check_block(body, kit, report);
        }
        Item::Every {
            period, when, body, ..
        } => {
            check_expr(period, kit, report);
            check_condition(when.as_ref(), kit, report);
            check_block(body, kit, report);
        }
        Item::Screen {
            fields, handlers, ..
        } => {
            for (_, value) in fields {
                check_expr(value, kit, report);
            }
            for handler in handlers {
                check_block(&handler.body, kit, report);
            }
        }
        Item::Menu {
            fields,
            handlers,
            options,
            ..
        } => {
            for (_, value) in fields {
                check_expr(value, kit, report);
            }
            for handler in handlers {
                check_block(&handler.body, kit, report);
            }
            for option in options {
                check_expr(&option.text, kit, report);
                check_condition(option.when.as_ref(), kit, report);
                check_block(&option.body, kit, report);
            }
        }
        Item::Extend { options, .. } => {
            for option in options {
                check_expr(&option.text, kit, report);
                check_condition(option.when.as_ref(), kit, report);
                check_block(&option.body, kit, report);
            }
        }
        Item::Talk {
            text, when, body, ..
        } => {
            check_expr(text, kit, report);
            check_condition(when.as_ref(), kit, report);
            check_block(body, kit, report);
        }
        Item::NewRecord { handlers, .. } => {
            for handler in handlers {
                check_record_handler(handler, kit, report);
            }
        }
        Item::Class { max, fields, .. } => {
            check_expr(max, kit, report);
            for field in fields {
                if let Some(ty) = &field.ty {
                    check_type_word(ty, report);
                }
                if let Some(of) = &field.of {
                    check_type_word(of, report);
                }
                if let Some(size) = &field.size {
                    check_expr(size, kit, report);
                }
                if let Some(default) = &field.default {
                    check_expr(default, kit, report);
                }
            }
        }
        Item::Override {
            param_kinds,
            text,
            when,
            body,
            ..
        } => {
            for kind in param_kinds.iter().flatten() {
                check_type_word(kind, report);
            }
            if let Some(text) = text {
                check_expr(text, kit, report);
            }
            check_condition(when.as_ref(), kit, report);
            if let Some(body) = body {
                check_block(body, kit, report);
            }
        }
    }
}

/// One `on`/`every` inside a `new` record (C5.4), checked exactly like its top-level namesake
/// above: the written bound kind (`int` is E3), the `when` condition, and the body statements —
/// so unknown values (W3), known type mismatches (E2) and fractional constants into Raw kit
/// parameters (W2) inside a record handler report just as they do in a top-level mission event.
/// This checker keeps no scope table, so the bound name types as unknown here exactly as it does
/// at the top level; the record's written fields (`body` of `NewRecord`) stay unwalked, as before.
fn check_record_handler(handler: &RecordHandler, kit: &KitData, report: &mut CheckReport) {
    match handler {
        RecordHandler::On {
            bound_kind,
            when,
            body,
            ..
        } => {
            if let Some(kind) = bound_kind {
                check_type_word(kind, report);
            }
            check_condition(when.as_ref(), kit, report);
            check_block(body, kit, report);
        }
        RecordHandler::Every {
            period, when, body, ..
        } => {
            check_expr(period, kit, report);
            check_condition(when.as_ref(), kit, report);
            check_block(body, kit, report);
        }
    }
}

fn check_block(block: &Block, kit: &KitData, report: &mut CheckReport) {
    for stmt in block {
        check_stmt(stmt, kit, report);
    }
}

fn check_stmt(stmt: &Stmt, kit: &KitData, report: &mut CheckReport) {
    match stmt {
        Stmt::Let { value, .. } => check_expr(value, kit, report),
        Stmt::LetTuple { value, .. } => check_expr(value, kit, report),
        Stmt::LetList { ty, init, .. } => {
            if let Some(size) = &ty.size {
                check_expr(size, kit, report);
            }
            if let Some(init) = init {
                check_expr(init, kit, report);
            }
        }
        Stmt::Assign {
            place, op, value, ..
        } => {
            check_expr(value, kit, report);
            // The assignment boundary (B1.2): `a.speed_modifier = 1.5` writes the setter's value
            // parameter, so a known Raw setter receiving a fractional constant truncates (W2).
            // Only `=` — `+=` and friends are read-modify-write conversions the lowering owns.
            // A class field that happens to share a kit property's unique name would be read as
            // the kit setter here; telling them apart needs the symbol table (k-item).
            if *op == AssignOp::Set && place.parts.len() >= 2 {
                if let Some(prop) = place.parts.last().map(|last| last.text.as_str()) {
                    if kit.setter_value_scale(prop) == Some(Scale::Raw)
                        && is_fractional_literal(value)
                    {
                        report.push_fraction_to_whole(
                            value.span(),
                            format!(
                                "fractional constant goes to a whole-number property (`{prop}`): \
                                 the fraction is cut off"
                            ),
                        );
                    }
                }
            }
        }
        Stmt::SetIndex { index, value, .. } => {
            check_index(index, kit, report);
            check_expr(value, kit, report);
        }
        Stmt::Call(call) => check_call(call, kit, report),
        Stmt::If {
            cond,
            then,
            otherwise,
            ..
        } => {
            check_condition(Some(cond), kit, report);
            check_block(then, kit, report);
            if let Some(otherwise) = otherwise {
                check_block(otherwise, kit, report);
            }
        }
        // `require c` (SAL-B12): a condition like an `if` head — walked and checked the same way.
        Stmt::Require { cond, .. } => check_condition(Some(cond), kit, report),
        // `attempt { … } else attempt { … }`: no condition of its own; every arm is walked.
        Stmt::Attempt { arms, .. } => {
            for arm in arms {
                check_block(arm, kit, report);
            }
        }
        Stmt::For {
            iter, filter, body, ..
        } => {
            check_expr(iter, kit, report);
            check_condition(filter.as_ref(), kit, report);
            check_block(body, kit, report);
        }
        Stmt::While {
            cond, max, body, ..
        } => {
            check_condition(Some(cond), kit, report);
            if let Some(max) = max {
                check_expr(max, kit, report);
            }
            check_block(body, kit, report);
        }
        Stmt::Break { .. } | Stmt::Continue { .. } | Stmt::Cancel { .. } => {}
        Stmt::Return { value, .. } => {
            if let Some(value) = value {
                check_expr(value, kit, report);
            }
        }
        Stmt::After { delay, body, .. } => {
            check_expr(delay, kit, report);
            check_block(body, kit, report);
        }
        Stmt::Wait { what, .. } => match what {
            Wait::Time(expr) => check_expr(expr, kit, report),
            Wait::Until(expr) => check_condition(Some(expr), kit, report),
            Wait::On { call, when } => {
                check_call(call, kit, report);
                check_condition(when.as_ref(), kit, report);
            }
        },
        Stmt::Start { call, .. } => check_call(call, kit, report),
        Stmt::Emit { call, .. } => check_call(call, kit, report),
        // `ms { … }` (G2): the raw operations are checked against the atlas at lowering; here only
        // their expression arguments are walked like any other value.
        Stmt::Ms { ops, .. } => {
            for op in ops {
                for arg in &op.args {
                    if let crate::ast::MsArg::Expr(e) = arg {
                        check_expr(e, kit, report);
                    }
                }
            }
        }
    }
}

/// The parameter scale each written argument of `call` lands in, by argument index (B1.2).
/// A named argument (`f(value = 1.5)`) is looked up by its written name (rows plus the
/// `*_fixed_point` name rule). Positional arguments align to the operation's `scales.toml` rows
/// by count: a leading `destination*` row is the result slot UW never writes, and when one row
/// more than arguments remain, a leading subject row (`<subject>_id` / `_no`) is the bound
/// object. Any other count means the written form is not the row form — every scale stays
/// unknown rather than guessed.
fn call_param_scales(call: &Call, kit: &KitData) -> Vec<Option<(String, Scale)>> {
    let dotted = call
        .callee
        .parts
        .iter()
        .map(|p| p.text.as_str())
        .collect::<Vec<_>>()
        .join(".");
    let underscored = call
        .callee
        .parts
        .iter()
        .map(|p| p.text.as_str())
        .collect::<Vec<_>>()
        .join("_");
    let key = if kit.param_rows(&dotted).is_empty() {
        underscored.as_str()
    } else {
        dotted.as_str()
    };
    let rows = kit.param_rows(key);
    let visible: &[(String, Scale)] = match rows.first() {
        Some((param, _)) if param.starts_with("destination") => &rows[1..],
        _ => rows,
    };
    let aligned: Option<&[(String, Scale)]> = if call.args.len() == visible.len() {
        Some(visible)
    } else if call.args.len() + 1 == visible.len()
        && visible
            .first()
            .is_some_and(|(param, _)| param.ends_with("_id") || param.ends_with("_no"))
    {
        Some(&visible[1..])
    } else {
        None
    };
    call.args
        .iter()
        .enumerate()
        .map(|(i, _)| {
            if let Some(Some(name)) = call.names.get(i) {
                if let Some(scale) = kit.param_scale_by_name(key, &name.text) {
                    return Some((name.text.clone(), scale));
                }
            }
            aligned.and_then(|rows| rows.get(i).cloned())
        })
        .collect()
}

fn check_call(call: &Call, kit: &KitData, report: &mut CheckReport) {
    for arg in &call.args {
        check_expr(arg, kit, report);
    }
    // The call boundary (B1.2): a fractional constant into a known Raw parameter truncates (W2).
    // A Milli argument into a Raw parameter is a runtime conversion the lowering performs — only
    // the constant case is certain, so only it warns here.
    let dotted = call
        .callee
        .parts
        .iter()
        .map(|p| p.text.as_str())
        .collect::<Vec<_>>()
        .join(".");
    for (arg, scale) in call.args.iter().zip(call_param_scales(call, kit)) {
        if let Some((param, Scale::Raw)) = scale {
            if is_fractional_literal(arg) {
                report.push_fraction_to_whole(
                    arg.span(),
                    format!(
                        "fractional constant goes to a whole-number parameter (`{param}` of `{dotted}`): \
                         the fraction is cut off"
                    ),
                );
            }
        }
    }
}

/// Record `expr`'s type, note it when unknown, check its parts, and flag the obvious mismatches.
/// A mismatch is only reported between two *known* types, so an unknown never produces both
/// diagnostics for the same spot.
fn check_expr(expr: &Expr, kit: &KitData, report: &mut CheckReport) {
    let ty = report.types.type_of(expr, kit);
    report.types.push(ty.clone(), expr.span());
    if let Some(assumed) = ty.assumed_number(expr.span()) {
        report.diagnostics.push(new_diagnostic(
            DiagKind::AssumedNumber,
            assumed.span,
            "assumed number: the type of this value is not known yet \
             (it is treated as a number)"
                .to_owned(),
            Some(
                "declare the value's type, or wait for the kit type data; \
                 until then it is treated as a number"
                    .to_owned(),
            ),
        ));
    }
    match expr {
        Expr::Text { parts, .. } => {
            for part in parts {
                if let TextPart::Expr(inner) = part {
                    check_expr(inner, kit, report);
                }
            }
        }
        Expr::Tuple { items, .. } => {
            for item in items {
                check_expr(item, kit, report);
            }
        }
        Expr::Call(call) => check_call(call, kit, report),
        Expr::Index { index, .. } => {
            check_index(index, kit, report);
        }
        Expr::Unary {
            neg,
            not,
            expr: inner,
            span,
        } => {
            let inner_ty = report.types.type_of(inner, kit);
            // `not` takes what a condition takes (bool or number, as `and`/`or` accept):
            // numbers are conditions everywhere else in UW, so `not` rejecting only text
            // keeps one rule for all three logical words.
            if *not && matches!(inner_ty, Ty::Text) {
                report.mismatch(
                    *span,
                    format!("`not` needs a bool, found {}", inner_ty.name()),
                    "write a bool here, e.g. a comparison or `true` / `false`",
                );
            }
            if *neg && !inner_ty.is_unknown() && !inner_ty.is_number() {
                report.mismatch(
                    *span,
                    format!("`-` needs a number, found {}", inner_ty.name()),
                    "apply `-` to a number",
                );
            }
            check_expr(inner, kit, report);
        }
        Expr::Binary {
            op,
            left,
            right,
            span,
        } => {
            check_binary(*op, left, right, *span, kit, report);
            check_expr(left, kit, report);
            check_expr(right, kit, report);
        }
        Expr::Aggregate {
            value,
            iter,
            filter,
            ..
        } => {
            if let Some(value) = value {
                check_expr(value, kit, report);
            }
            check_expr(iter, kit, report);
            check_condition(filter.as_deref(), kit, report);
        }
        // A sub-record's fields are field values of a `new` record, never checked as expressions
        // (the `new` item itself is not walked); descend so nothing inside is silently skipped if
        // a record ever stands in a checked place.
        Expr::Record { fields, .. } => {
            for (_, value) in fields {
                check_expr(value, kit, report);
            }
        }
        Expr::Start { call, .. } | Expr::Wait { call, .. } => check_call(call, kit, report),
        // `after <delay> { … }` as a value: the delay is read now, and the body is checked like any
        // block (it runs later, in the anonymous flow it becomes). The whole expression is a flow
        // handle, typed exactly like `start f()`: `type_of_with` keeps flow handles in tables this
        // checker does not have yet (see `ty.rs`), so no type is invented for it here — in the
        // lowering's kind vocabulary it is the `flow` kind, as `start` is.
        Expr::After { delay, body, .. } => {
            check_expr(delay, kit, report);
            check_block(body, kit, report);
        }
        Expr::Number { .. }
        | Expr::Percent { .. }
        | Expr::Rate { .. }
        | Expr::Duration { .. }
        | Expr::Color { .. }
        | Expr::Bool { .. }
        | Expr::Path(_) => {}
    }
}

/// The source spelling of a binary operator, for diagnostics.
fn bin_op_symbol(op: crate::ast::BinOp) -> &'static str {
    use crate::ast::BinOp;
    match op {
        BinOp::Or => "or",
        BinOp::And => "and",
        BinOp::Eq => "==",
        BinOp::Ne => "!=",
        BinOp::Lt => "<",
        BinOp::Le => "<=",
        BinOp::Gt => ">",
        BinOp::Ge => ">=",
        BinOp::Add => "+",
        BinOp::Sub => "-",
        BinOp::Mul => "*",
        BinOp::Div => "/",
        BinOp::Rem => "%",
        BinOp::BitAnd => "&",
        BinOp::BitOr => "|",
        BinOp::BitXor => "^",
        BinOp::Shl => "<<",
        BinOp::Shr => ">>",
    }
}

fn check_binary(
    op: crate::ast::BinOp,
    left: &Expr,
    right: &Expr,
    span: crate::ast::Span,
    kit: &KitData,
    report: &mut CheckReport,
) {
    use crate::ast::BinOp;
    let (a, b) = (report.types.type_of(left, kit), report.types.type_of(right, kit));
    let both_known = !a.is_unknown() && !b.is_unknown();
    if !both_known {
        return;
    }
    let sym = bin_op_symbol(op);
    match op {
        BinOp::Add
        | BinOp::Sub
        | BinOp::Mul
        | BinOp::Div
        | BinOp::Rem
        | BinOp::BitAnd
        | BinOp::BitOr
        | BinOp::BitXor
        | BinOp::Shl
        | BinOp::Shr => {
            if !a.is_number() || !b.is_number() {
                report.mismatch(
                    span,
                    format!("`{sym}` needs numbers, found {} and {}", a.name(), b.name()),
                    &format!("write a number on each side of `{sym}`, e.g. `gold + 100`"),
                );
            }
        }
        BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
            if !a.is_number() || !b.is_number() {
                report.mismatch(
                    span,
                    format!("`{sym}` needs numbers, found {} and {}", a.name(), b.name()),
                    &format!("write a number on each side of `{sym}`, e.g. `gold >= 500`"),
                );
            }
        }
        BinOp::And | BinOp::Or => {
            if matches!(a, Ty::Text) || matches!(b, Ty::Text) {
                report.mismatch(
                    span,
                    format!("`{sym}` needs bools, found {} and {}", a.name(), b.name()),
                    "compare first, then join the comparisons with `and` / `or`",
                );
            }
        }
        BinOp::Eq | BinOp::Ne => {
            if !compatible(&a, &b) {
                report.mismatch(
                    span,
                    format!("`{sym}` cannot compare {} and {}", a.name(), b.name()),
                    "compare values of the same kind (numbers of either scale are fine)",
                );
            }
        }
    }
}

/// Whether two known types can stand in one comparison: numbers of either scale, or the same type.
fn compatible(a: &Ty, b: &Ty) -> bool {
    (a.is_number() && b.is_number()) || a == b
}

/// A condition (`if`, `while`, a `when` clause, a filter, `wait until`): walked like any expression,
/// and a number is a fine condition in UW today while a `text` never is. Unknown conditions stay
/// silent here (already noted as assumed numbers by the walk).
fn check_condition(cond: Option<&Expr>, kit: &KitData, report: &mut CheckReport) {
    if let Some(cond) = cond {
        check_expr(cond, kit, report);
        if matches!(report.types.type_of(cond, kit), Ty::Text) {
            report.mismatch(
                cond.span(),
                "a condition needs a bool or a number, found text".to_owned(),
                "write a comparison instead of text, e.g. `name == \"hi\"`",
            );
        }
    }
}

fn check_index(index: &Expr, kit: &KitData, report: &mut CheckReport) {
    check_expr(index, kit, report);
    let ty = report.types.type_of(index, kit);
    if matches!(ty, Ty::Text | Ty::Bool) {
        report.mismatch(
            index.span(),
            format!("a list index needs a number, found {}", ty.name()),
            "index the list with a number, e.g. `cells[2]`",
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::{BinOp, Ident, Path, RecordHandler, Span};

    fn span() -> Span {
        Span {
            start: 0,
            end: 0,
            line: 1,
        }
    }

    fn num(milli: i64) -> Expr {
        Expr::Number {
            milli,
            span: span(),
        }
    }

    fn text(s: &str) -> Expr {
        Expr::Text {
            parts: vec![TextPart::Literal(s.to_owned())],
            span: span(),
        }
    }

    fn boolean(value: bool) -> Expr {
        Expr::Bool {
            value,
            span: span(),
        }
    }

    fn path(name: &str) -> Expr {
        Expr::Path(Path {
            parts: vec![Ident {
                text: name.to_owned(),
                span: span(),
            }],
            span: span(),
        })
    }

    fn binary(op: BinOp, left: Expr, right: Expr) -> Expr {
        Expr::Binary {
            op,
            left: Box::new(left),
            right: Box::new(right),
            span: span(),
        }
    }

    fn file_with(value: Expr) -> File {
        File {
            feature: "t".to_owned(),
            module: "t".to_owned(),
            items: vec![Item::Const {
                name: Ident {
                    text: "x".to_owned(),
                    span: span(),
                },
                value,
                span: span(),
                live: false,
            }],
            imports: vec![],
            bindings: Default::default(),
            path: "t.uw".to_owned(),
            source: String::new(),
            warnings: vec![],
        }
    }

    #[test]
    fn known_number_is_clean() {
        let report = check_file(&file_with(num(3_000)));
        assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
        // B1.2: a whole literal (`3`) is Raw; its scale is recorded beside its type.
        assert_eq!(report.types.get(ExprId(0)), Some(&Ty::Num(Scale::Raw)));
        assert_eq!(report.types.scale(ExprId(0)), Some(Scale::Raw));
    }

    #[test]
    fn unknown_value_is_reported_as_assumed_number() {
        let report = check_file(&file_with(path("gold")));
        assert_eq!(report.mismatches().count(), 0);
        let assumed: Vec<_> = report.assumed_numbers().collect();
        assert_eq!(assumed.len(), 1, "{:?}", report.diagnostics);
        assert!(assumed[0].message.contains("assumed number"));
    }

    #[test]
    fn obvious_mismatch_is_diagnosed() {
        // text + number
        let report = check_file(&file_with(binary(BinOp::Add, text("hi"), num(1_000))));
        assert_eq!(report.mismatches().count(), 1, "{:?}", report.diagnostics);
        // equality between unrelated known types
        let report = check_file(&file_with(binary(BinOp::Eq, text("hi"), num(1_000))));
        assert_eq!(report.mismatches().count(), 1, "{:?}", report.diagnostics);
        // ordering a bool
        let report = check_file(&file_with(binary(BinOp::Lt, boolean(true), num(1_000))));
        assert_eq!(report.mismatches().count(), 1, "{:?}", report.diagnostics);
    }

    #[test]
    fn matching_types_are_not_mismatches() {
        for value in [
            binary(BinOp::Add, num(1_000), num(2_000)),
            binary(BinOp::Eq, num(1_000), num(2_000)),
            binary(BinOp::And, boolean(true), boolean(false)),
            binary(BinOp::Eq, text("a"), text("b")),
        ] {
            let report = check_file(&file_with(value));
            assert_eq!(report.mismatches().count(), 0, "{:?}", report.diagnostics);
        }
    }

    #[test]
    fn text_condition_and_text_index_are_mismatches() {
        let file = File {
            feature: "t".to_owned(),
            module: "t".to_owned(),
            items: vec![Item::Every {
                period: num(1_000),
                when: Some(text("hi")),
                body: vec![],
                span: span(),
            }],
            imports: vec![],
            bindings: Default::default(),
            path: "t.uw".to_owned(),
            source: String::new(),
            warnings: vec![],
        };
        let report = check_file(&file);
        assert_eq!(report.mismatches().count(), 1, "{:?}", report.diagnostics);

        let index = Expr::Index {
            list: Path {
                parts: vec![Ident {
                    text: "cells".to_owned(),
                    span: span(),
                }],
                span: span(),
            },
            index: Box::new(text("first")),
            span: span(),
        };
        let report = check_file(&file_with(index));
        assert_eq!(report.mismatches().count(), 1, "{:?}", report.diagnostics);
    }

    #[test]
    fn unknown_operands_do_not_become_mismatches() {
        // A path has no table yet: assumed number, but never a spurious mismatch.
        let report = check_file(&file_with(binary(BinOp::Add, path("gold"), num(1_000))));
        assert_eq!(report.mismatches().count(), 0, "{:?}", report.diagnostics);
        assert!(
            report.assumed_numbers().count() >= 1,
            "{:?}",
            report.diagnostics
        );
    }

    #[test]
    fn codes_and_severities_are_stable() {
        // B0.5 skeleton (M4 §3): renumbering is a breaking change for goldens/reports.
        assert_eq!(DiagKind::TypeMismatch.code(), "E2");
        assert_eq!(DiagKind::TypeMismatch.severity(), Severity::Error);
        assert_eq!(DiagKind::AssumedNumber.code(), "W3");
        assert_eq!(DiagKind::AssumedNumber.severity(), Severity::Warning);
        assert_eq!(DiagKind::FractionToWhole.code(), "W2");
        assert_eq!(DiagKind::FractionToWhole.severity(), Severity::Warning);
        assert_eq!(DiagKind::NotAType.code(), "E3");
        assert_eq!(DiagKind::NotAType.severity(), Severity::Error);
        assert_eq!(error::E1_CLASS_NEEDS_SIZE, "E1");
        assert_eq!(error::E3_NOT_A_TYPE, "E3");
        assert_eq!(error::E8_CLASS_GREW, "E8");
        assert_eq!(error::W1_SAVED_POS, "W1");
        assert_eq!(error::W2_FRACTION_TO_WHOLE, "W2");
        // The stored code derives the kind back, in either spelling (W8-29 step 3).
        for (kind, short, long) in [
            (DiagKind::TypeMismatch, "E2", "E0302"),
            (DiagKind::AssumedNumber, "W3", "W0303"),
            (DiagKind::FractionToWhole, "W2", "W0302"),
            (DiagKind::NotAType, "E3", "E0303"),
        ] {
            assert_eq!(kind.code(), short);
            assert_eq!(DiagKind::from_code(short), Some(kind), "{short}");
            assert_eq!(DiagKind::from_code(long), Some(kind), "{long}");
            assert_eq!(kind.severity(), error::severity_of(short), "{short}");
        }
        assert_eq!(DiagKind::from_code("E1"), None);
        assert_eq!(DiagKind::from_code(""), None);
    }

    #[test]
    fn mismatch_carries_code_help_and_range() {
        let report = check_file(&file_with(binary(BinOp::Add, text("hi"), num(1_000))));
        let diag = report.mismatches().next().expect("one mismatch");
        assert_eq!(diag.code, error::E2_TYPE_MISUSE);
        assert_eq!(diag.severity(), Severity::Error);
        assert_eq!(DiagKind::from_code(diag.code), Some(DiagKind::TypeMismatch));
        assert!(
            diag.message.contains("`+` needs numbers, found text and number"),
            "{diag:?}"
        );
        assert_eq!(
            diag.help.as_deref(),
            Some("write a number on each side of `+`, e.g. `gold + 100`")
        );
        // The stored span is the byte range only (the AST span's `line` is dropped).
        assert_eq!((diag.span.start, diag.span.end), (0, 0));
        assert_eq!(report.errors().count(), 1);
        // The `text + number` node itself also types as Unknown, so it earns one
        // assumed-number warning alongside the mismatch error.
        assert_eq!(report.warnings().count(), 1, "{:?}", report.diagnostics);
    }

    #[test]
    fn assumed_number_carries_warning_code_and_help() {
        let report = check_file(&file_with(path("gold")));
        let diag = report.assumed_numbers().next().expect("one assumed number");
        assert_eq!(diag.code, error::W_ASSUMED_NUMBER);
        assert_eq!(diag.severity(), Severity::Warning);
        assert_eq!(
            DiagKind::from_code(diag.code),
            Some(DiagKind::AssumedNumber)
        );
        assert!(
            diag.help
                .as_deref()
                .is_some_and(|help| help.contains("treated as a number")),
            "{diag:?}"
        );
        assert_eq!(report.warnings().count(), 1);
        assert_eq!(report.errors().count(), 0);
    }

    #[test]
    fn rendered_mismatch_matches_the_m4_shape() {
        // error[E0302]: msg / --> file:line:col / frame + carets / = help: — the uw_diag frame.
        let span = Span {
            start: 10,
            end: 18,
            line: 1,
        };
        let value = Expr::Binary {
            op: BinOp::Add,
            left: Box::new(text("hi")),
            right: Box::new(num(1_000)),
            span,
        };
        let mut file = file_with(value);
        file.path = "t.uw".to_owned();
        file.source = "const x = \"hi\" + 1\n".to_owned();
        let report = check_file(&file);
        let diag = report.mismatches().next().expect("one mismatch");
        let expected = "\
error[E0302]: `+` needs numbers, found text and number
 --> t.uw:1:11
  |
1 | const x = \"hi\" + 1
  |           ^^^^^^^^
  |
  = help: write a number on each side of `+`, e.g. `gold + 100`";
        let source = uw_diag::SourceFile::new(file.path.clone(), file.source.clone());
        assert_eq!(diag.render(&source), expected);
    }

    #[test]
    fn rendered_assumed_number_says_warning_with_its_code() {
        let mut file = file_with(path("gold"));
        file.path = "t.uw".to_owned();
        file.source = "gold\n".to_owned();
        let report = check_file(&file);
        let diag = report.assumed_numbers().next().expect("one assumed number");
        let source = uw_diag::SourceFile::new(file.path.clone(), file.source.clone());
        let rendered = diag.render(&source);
        assert!(
            rendered.starts_with("warning[W0303]: assumed number:"),
            "{rendered}"
        );
        assert!(rendered.contains(" --> t.uw:1:1"), "{rendered}");
        assert!(
            rendered.contains("= help: declare the value's type"),
            "{rendered}"
        );
        assert!(!rendered.contains("error["), "{rendered}");
    }

    // ---- B1.2 scale extraction ----

    fn percent(value: i64) -> Expr {
        Expr::Percent {
            value,
            span: span(),
        }
    }

    fn dotted(parts: &[&str]) -> Expr {
        Expr::Path(Path {
            parts: parts
                .iter()
                .map(|part| Ident {
                    text: (*part).to_owned(),
                    span: span(),
                })
                .collect(),
            span: span(),
        })
    }

    fn ident(text: &str) -> Ident {
        Ident {
            text: text.to_owned(),
            span: span(),
        }
    }

    fn file_with_stmts(stmts: Vec<Stmt>) -> File {
        let mut file = file_with(num(0));
        file.items = vec![Item::Fn {
            inline: false,
            name: ident("f"),
            params: vec![],
            param_kinds: vec![],
            param_defaults: vec![],
            ret_kind: None,
            ret_tuple: vec![],
            max: None,
            body: stmts,
            span: span(),
        }];
        file
    }

    fn assign(place: &[&str], value: Expr) -> Stmt {
        Stmt::Assign {
            place: Path {
                parts: place.iter().map(|part| ident(part)).collect(),
                span: span(),
            },
            op: AssignOp::Set,
            value,
            span: span(),
        }
    }

    #[test]
    fn scales_promote_milli_over_raw() {
        // Raw + Milli mixes to Milli; two whole values stay Raw (B1.2).
        let report = check_file(&file_with(binary(BinOp::Add, percent(150), num(500))));
        assert_eq!(
            report.types.scale(ExprId(0)),
            Some(Scale::Milli),
            "{:?}",
            report.diagnostics
        );
        let report = check_file(&file_with(binary(BinOp::Add, num(1_000), num(2_000))));
        assert_eq!(report.types.scale(ExprId(0)), Some(Scale::Raw));
        let report = check_file(&file_with(binary(BinOp::Mul, num(2_500), percent(50))));
        assert_eq!(
            report.types.scale(ExprId(0)),
            Some(Scale::Milli),
            "one fractional side is enough"
        );
    }

    #[test]
    fn division_is_milli_bit_ops_and_length_stay_raw() {
        let report = check_file(&file_with(binary(BinOp::Div, num(6_000), num(2_000))));
        assert_eq!(report.types.scale(ExprId(0)), Some(Scale::Milli));
        let report = check_file(&file_with(binary(BinOp::BitAnd, num(500), num(1_500))));
        assert_eq!(
            report.types.scale(ExprId(0)),
            Some(Scale::Raw),
            "bit ops cut the fraction off"
        );
        let report = check_file(&file_with(binary(BinOp::Shr, num(500), num(1_000))));
        assert_eq!(report.types.scale(ExprId(0)), Some(Scale::Raw));
        let report = check_file(&file_with(dotted(&["cells", "length"])));
        assert_eq!(
            report.types.scale(ExprId(0)),
            Some(Scale::Raw),
            "`.length` is a counter"
        );
        assert_eq!(report.mismatches().count(), 0, "{:?}", report.diagnostics);
    }

    #[test]
    fn fractional_constant_into_raw_setter_warns_w2() {
        // Real B1.1 data: `agent.speed_modifier`'s value parameter is Raw.
        let report = check_file(&file_with_stmts(vec![assign(
            &["a", "speed_modifier"],
            num(1_500),
        )]));
        let warnings: Vec<_> = report.fraction_to_whole().collect();
        assert_eq!(warnings.len(), 1, "{:?}", report.diagnostics);
        assert_eq!(warnings[0].code, error::W2_FRACTION_TO_WHOLE);
        assert_eq!(warnings[0].severity(), Severity::Warning);
        assert!(
            warnings[0].message.contains("speed_modifier"),
            "{:?}",
            warnings[0]
        );
        assert!(
            warnings[0].message.contains("fraction is cut off"),
            "{:?}",
            warnings[0]
        );
        // A whole constant into the same Raw setter is fine, as is a fraction into a Milli one
        // (`pos.x`'s value parameter is `value_fixed_point`).
        let report = check_file(&file_with_stmts(vec![assign(
            &["a", "speed_modifier"],
            num(2_000),
        )]));
        assert_eq!(
            report.fraction_to_whole().count(),
            0,
            "{:?}",
            report.diagnostics
        );
        let report = check_file(&file_with_stmts(vec![assign(&["p", "x"], num(500))]));
        assert_eq!(
            report.fraction_to_whole().count(),
            0,
            "{:?}",
            report.diagnostics
        );
    }

    #[test]
    fn fractional_constant_into_raw_call_param_warns_w2() {
        // Real B1.1 data: `game.angle_between_positions` reads two Raw position parameters (its
        // leading destination row is the result slot UW does not write) and returns Milli.
        let call = |second: Expr| {
            Expr::Call(crate::ast::Call {
                callee: Path {
                    parts: vec![ident("game"), ident("angle_between_positions")],
                    span: span(),
                },
                args: vec![path("p1"), second],
                names: vec![None, None],
                span: span(),
            })
        };
        let report = check_file(&file_with(call(num(1_500))));
        assert_eq!(
            report.types.scale(ExprId(0)),
            Some(Scale::Milli),
            "the getter is a Milli result"
        );
        let warnings: Vec<_> = report.fraction_to_whole().collect();
        assert_eq!(warnings.len(), 1, "{:?}", report.diagnostics);
        assert!(
            warnings[0].message.contains("position_no_2"),
            "{:?}",
            warnings[0]
        );
        assert!(
            warnings[0].message.contains("game.angle_between_positions"),
            "{:?}",
            warnings[0]
        );
        let report = check_file(&file_with(call(num(2_000))));
        assert_eq!(
            report.fraction_to_whole().count(),
            0,
            "{:?}",
            report.diagnostics
        );
    }

    #[test]
    fn w2_also_fires_against_an_injected_kit_table() {
        // The diagnostic path with a synthetic table (check_file_with): a Raw setter value.
        let scales = "[[scale]]\nnative = \"demo_set\"\neasy = \"demo.set\"\nparam = \"thing_id\"\nscale = \"raw\"\n\
                      [[scale]]\nnative = \"demo_set\"\neasy = \"demo.set\"\nparam = \"value\"\nscale = \"raw\"\n";
        let types = "[[type]]\nnative = \"demo_set\"\neasy = \"demo.set\"\nkind = \"property_set\"\nresult = \"unknown\"\nsource = \"kind:no-result\"\n";
        let kit = KitData::from_texts(Some(scales), Some(types));
        let file = file_with_stmts(vec![assign(&["a", "set"], num(1_500))]);
        let report = check_file_with(&file, &kit);
        assert_eq!(
            report.fraction_to_whole().count(),
            1,
            "{:?}",
            report.diagnostics
        );
        // And with no kit data at all the boundary is unknown, so nothing warns.
        let report = check_file_with(&file, &KitData::empty());
        assert_eq!(
            report.fraction_to_whole().count(),
            0,
            "{:?}",
            report.diagnostics
        );
    }

    #[test]
    fn int_type_word_is_e3_wherever_a_type_is_written() {
        use crate::ast::{TypeExpr, VarDecl};
        let mut file = file_with(num(0));
        file.items = vec![Item::Var(VarDecl {
            kind: None,
            name: ident("n"),
            init: None,
            range: None,
            ty: Some(TypeExpr {
                name: ident("int"),
                size: None,
                of: None,
                max: None,
                span: span(),
            }),
            span: span(),
        })];
        let report = check_file(&file);
        let errors: Vec<_> = report.not_a_type().collect();
        assert_eq!(errors.len(), 1, "{:?}", report.diagnostics);
        assert_eq!(errors[0].code, error::E3_NOT_A_TYPE);
        assert_eq!(errors[0].severity(), Severity::Error);
        assert!(
            errors[0].message.contains("every number is 'number'"),
            "{:?}",
            errors[0]
        );
        // A `fn` parameter kind written `int` is the same error; `number` is clean.
        let fn_with_kind = |kind: &str| {
            let mut file = file_with(num(0));
            file.items = vec![Item::Fn {
                inline: false,
                name: ident("f"),
                params: vec![ident("x")],
                param_kinds: vec![Some(ident(kind))],
                param_defaults: vec![None],
                ret_kind: None,
                ret_tuple: vec![],
                max: None,
                body: vec![],
                span: span(),
            }];
            file
        };
        assert_eq!(check_file(&fn_with_kind("int")).not_a_type().count(), 1);
        assert_eq!(check_file(&fn_with_kind("number")).not_a_type().count(), 0);
    }

    #[test]
    fn declared_field_scales_lock_through_set_scale() {
        use crate::ast::VarDecl;
        let field = |init: Expr| {
            let mut file = file_with(num(0));
            file.items = vec![Item::Var(VarDecl {
                kind: Some(ident("troop")),
                name: ident("loyalty"),
                init: Some(init),
                range: None,
                ty: None,
                span: span(),
            })];
            file
        };
        let fractional = field(num(1_500));
        assert_eq!(
            declared_field_scales(&fractional, KitData::embedded()),
            vec![("troop".to_owned(), "loyalty".to_owned(), Scale::Milli)]
        );
        // A scale already locked Raw cannot become Milli: KAYIT KIRAR, and the lock keeps Raw.
        let mut lock = SlotLock::parse(
            "[schema]\nformat = 2\nsave_schema = 0\n\n[scale]\n\"troop.loyalty\" = \"raw\"\n",
        )
        .unwrap();
        let err = lock_declared_scales(&mut lock, &[&fractional]).unwrap_err();
        assert!(err.message.contains("save break"), "{err}");
        assert_eq!(err.code, "E7", "scale changes carry the E7 save-break code");
        assert_eq!(lock.scale("troop", "loyalty"), Some(Scale::Raw));
        // Locking the same scale the field declares is fine.
        let whole = field(num(42_000));
        lock_declared_scales(&mut lock, &[&whole]).unwrap();
        assert_eq!(lock.scale("troop", "loyalty"), Some(Scale::Raw));
    }

    // ---- `new` record handlers (C5.4): walked like top-level `on` / `every` ----

    fn file_with_record_handlers(handlers: Vec<RecordHandler>) -> File {
        let mut file = file_with(num(0));
        file.items = vec![Item::NewRecord {
            kind: ident("mission_template"),
            id: ident("uw_match"),
            like: ident("town_center"),
            body: vec![],
            handlers,
            span: span(),
        }];
        file
    }

    fn on_handler(body: Vec<Stmt>) -> RecordHandler {
        RecordHandler::On {
            event: Path {
                parts: vec![ident("agent_hit")],
                span: span(),
            },
            bound: Some(ident("a")),
            bound_kind: Some(ident("agent")),
            when: None,
            body,
            span: span(),
        }
    }

    fn let_stmt(value: Expr) -> Stmt {
        Stmt::Let {
            name: ident("x"),
            value,
            span: span(),
        }
    }

    #[test]
    fn valid_record_on_handler_body_passes() {
        let file = file_with_record_handlers(vec![on_handler(vec![let_stmt(binary(
            BinOp::Add,
            num(1_000),
            num(2_000),
        ))])]);
        let report = check_file(&file);
        assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
        assert_eq!(report.errors().count(), 0, "{:?}", report.diagnostics);
    }

    #[test]
    fn record_on_handler_type_error_reports_the_body_span() {
        // `text + number` inside the handler: the mismatch points at that expression's own
        // span (distinct from every other span here), exactly as at the top level.
        let bad = Span {
            start: 42,
            end: 57,
            line: 7,
        };
        let value = Expr::Binary {
            op: BinOp::Add,
            left: Box::new(text("hi")),
            right: Box::new(num(1_000)),
            span: bad,
        };
        let file = file_with_record_handlers(vec![on_handler(vec![let_stmt(value)])]);
        let report = check_file(&file);
        let mismatches: Vec<_> = report.mismatches().collect();
        assert_eq!(mismatches.len(), 1, "{:?}", report.diagnostics);
        assert_eq!(
            (mismatches[0].span.start, mismatches[0].span.end),
            (bad.start, bad.end)
        );
        assert_eq!((mismatches[0].span.start, mismatches[0].span.end), (42, 57));
        assert_eq!(mismatches[0].code, error::E2_TYPE_MISUSE);
    }

    #[test]
    fn record_every_handler_body_is_checked() {
        // The `every` body carries both a type error and a W2 scale error (a fractional
        // constant into the Raw `speed_modifier` setter); both must surface.
        let bad = binary(BinOp::Add, text("hi"), num(1_000));
        let file = file_with_record_handlers(vec![RecordHandler::Every {
            period: num(5_000),
            when: None,
            body: vec![let_stmt(bad), assign(&["a", "speed_modifier"], num(1_500))],
            span: span(),
        }]);
        let report = check_file(&file);
        assert_eq!(report.mismatches().count(), 1, "{:?}", report.diagnostics);
        let warnings: Vec<_> = report.fraction_to_whole().collect();
        assert_eq!(warnings.len(), 1, "{:?}", report.diagnostics);
        assert_eq!(warnings[0].code, error::W2_FRACTION_TO_WHOLE);
    }

    #[test]
    fn record_on_handler_int_bound_kind_is_e3() {
        // The bound kind is a written type word, so `int` is E3 here as on a top-level `on`.
        let mut handler = on_handler(vec![]);
        if let RecordHandler::On { bound_kind, .. } = &mut handler {
            *bound_kind = Some(ident("int"));
        }
        let file = file_with_record_handlers(vec![handler]);
        let report = check_file(&file);
        let errors: Vec<_> = report.not_a_type().collect();
        assert_eq!(errors.len(), 1, "{:?}", report.diagnostics);
        assert_eq!(errors[0].code, error::E3_NOT_A_TYPE);
    }

    // ---- `after <delay> { … }` as a value: delay and body are both walked ----

    fn after_expr(delay: Expr, body: Vec<Stmt>) -> Expr {
        Expr::After {
            delay: Box::new(delay),
            body,
            span: span(),
        }
    }

    fn bad_at(span: Span) -> Expr {
        Expr::Binary {
            op: BinOp::Add,
            left: Box::new(text("hi")),
            right: Box::new(num(1_000)),
            span,
        }
    }

    #[test]
    fn after_expression_walks_delay_and_body() {
        // A known mismatch in the delay and one in the body: both must surface, at their own
        // spans, in walk order (delay first, then the body block). Nothing else mismatches:
        // the whole `after` value, like a `start` handle, is never itself a mismatch here.
        let delay_span = Span {
            start: 10,
            end: 20,
            line: 1,
        };
        let body_span = Span {
            start: 30,
            end: 45,
            line: 1,
        };
        let file = file_with_stmts(vec![let_stmt(after_expr(
            bad_at(delay_span),
            vec![let_stmt(bad_at(body_span))],
        ))]);
        let report = check_file(&file);
        let spans: Vec<_> = report
            .mismatches()
            .map(|d| (d.span.start, d.span.end))
            .collect();
        assert_eq!(
            spans,
            vec![
                (delay_span.start, delay_span.end),
                (body_span.start, body_span.end)
            ],
            "{:?}",
            report.diagnostics
        );
    }

    #[test]
    fn after_expression_types_like_start() {
        // The whole `after` value records exactly the type a `start` handle records (no type is
        // invented for it in the checker), and a clean delay/body yields no mismatch at all.
        let call = crate::ast::Call {
            callee: Path {
                parts: vec![ident("f")],
                span: span(),
            },
            args: vec![],
            names: vec![],
            span: span(),
        };
        let start = Expr::Start {
            call,
            span: span(),
        };
        let after = after_expr(num(1_000), vec![let_stmt(num(2_000))]);
        let start_ty = check_file(&file_with(start)).types.get(ExprId(0)).cloned();
        let report = check_file(&file_with(after));
        assert_eq!(report.types.get(ExprId(0)).cloned(), start_ty);
        assert_eq!(report.mismatches().count(), 0, "{:?}", report.diagnostics);
    }

    // ---- SAL-A17: the spanned side table (`span_of` / `spanned`) ----

    fn sp(start: usize, end: usize, line: u32) -> Span {
        Span { start, end, line }
    }

    #[test]
    fn spanned_literals_carry_their_own_spans() {
        // Each leaf literal records its own span (not a parent's), with the type `ty.rs` gives it:
        // a whole number is Raw, a fractional one Milli, a percent Raw, text and bool their kinds.
        let cases: Vec<(Expr, Ty, Option<Scale>, Span)> = vec![
            (
                Expr::Number {
                    milli: 3_000,
                    span: sp(10, 11, 2),
                },
                Ty::Num(Scale::Raw),
                Some(Scale::Raw),
                sp(10, 11, 2),
            ),
            (
                Expr::Number {
                    milli: 1_500,
                    span: sp(20, 24, 3),
                },
                Ty::Num(Scale::Milli),
                Some(Scale::Milli),
                sp(20, 24, 3),
            ),
            (
                Expr::Percent {
                    value: 150,
                    span: sp(30, 34, 4),
                },
                Ty::Num(Scale::Raw),
                Some(Scale::Raw),
                sp(30, 34, 4),
            ),
            (
                Expr::Text {
                    parts: vec![TextPart::Literal("hi".to_owned())],
                    span: sp(40, 44, 5),
                },
                Ty::Text,
                None,
                sp(40, 44, 5),
            ),
            (
                Expr::Bool {
                    value: true,
                    span: sp(50, 54, 6),
                },
                Ty::Bool,
                None,
                sp(50, 54, 6),
            ),
        ];
        for (value, ty, scale, at) in cases {
            let report = check_file(&file_with(value));
            assert_eq!(report.types.len(), 1, "{at:?}");
            assert_eq!(report.types.get(ExprId(0)), Some(&ty), "{at:?}");
            assert_eq!(report.types.scale(ExprId(0)), scale, "{at:?}");
            assert_eq!(report.types.span_of(ExprId(0)), Some(at), "{at:?}");
            assert_eq!(report.types.spanned(ExprId(0)), Some((&ty, at)), "{at:?}");
        }
    }

    #[test]
    fn span_of_follows_walk_order_and_stays_aligned_with_get_and_scale() {
        // Pre-order walk: the binary root is ExprId(0), then its left and right operands. Each row's
        // span must stay aligned with its type/scale (fractional left is Milli, whole right is Raw,
        // the promoted root is Milli) — the pairing the golden scale dump used to re-derive by hand.
        let root = sp(100, 120, 7);
        let left = sp(100, 104, 7);
        let right = sp(110, 120, 8);
        let value = Expr::Binary {
            op: BinOp::Add,
            left: Box::new(Expr::Number {
                milli: 500,
                span: left,
            }),
            right: Box::new(Expr::Number {
                milli: 2_000,
                span: right,
            }),
            span: root,
        };
        let report = check_file(&file_with(value));
        assert_eq!(report.types.len(), 3, "{:?}", report.diagnostics);
        assert_eq!(
            report.types.spanned(ExprId(0)),
            Some((&Ty::Num(Scale::Milli), root))
        );
        assert_eq!(
            report.types.spanned(ExprId(1)),
            Some((&Ty::Num(Scale::Milli), left))
        );
        assert_eq!(
            report.types.spanned(ExprId(2)),
            Some((&Ty::Num(Scale::Raw), right))
        );
        assert_eq!(report.types.scale(ExprId(1)), Some(Scale::Milli));
        assert_eq!(report.types.scale(ExprId(2)), Some(Scale::Raw));

        // An interpolated expression inside a text literal is walked right after the text node and
        // keeps its own span, distinct from the enclosing literal's.
        let outer = sp(200, 220, 9);
        let inner = sp(205, 210, 9);
        let value = Expr::Text {
            parts: vec![
                TextPart::Literal("gold: ".to_owned()),
                TextPart::Expr(Expr::Number {
                    milli: 5_000,
                    span: inner,
                }),
            ],
            span: outer,
        };
        let report = check_file(&file_with(value));
        assert_eq!(report.types.len(), 2, "{:?}", report.diagnostics);
        assert_eq!(report.types.span_of(ExprId(0)), Some(outer));
        assert_eq!(report.types.get(ExprId(0)), Some(&Ty::Text));
        assert_eq!(report.types.span_of(ExprId(1)), Some(inner));
        assert_eq!(
            report.types.get(ExprId(1)),
            Some(&Ty::Num(Scale::Raw)),
            "the interpolated literal types on its own row"
        );
    }

    #[test]
    fn span_of_misses_cleanly_outside_the_table() {
        // An empty table resolves nothing, on any accessor.
        let empty = Types::default();
        assert!(empty.is_empty());
        assert_eq!(empty.len(), 0);
        assert_eq!(empty.get(ExprId(0)), None);
        assert_eq!(empty.scale(ExprId(0)), None);
        assert_eq!(empty.span_of(ExprId(0)), None);
        assert_eq!(empty.spanned(ExprId(0)), None);

        // Past the last recorded id (and far past it) every accessor misses instead of panicking or
        // returning a neighbouring row's span.
        let report = check_file(&file_with(num(1_000)));
        assert_eq!(report.types.span_of(ExprId(0)), Some(span()));
        for id in [ExprId(1), ExprId(999)] {
            assert_eq!(report.types.get(id), None, "{id:?}");
            assert_eq!(report.types.scale(id), None, "{id:?}");
            assert_eq!(report.types.span_of(id), None, "{id:?}");
            assert_eq!(report.types.spanned(id), None, "{id:?}");
        }
    }
}
