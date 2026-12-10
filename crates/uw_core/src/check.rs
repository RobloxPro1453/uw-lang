//! The type checker skeleton (ROADMAP B0.4): it walks a parsed file, asks [`crate::ty::type_of`] for
//! every expression's type, records them in a side table ([`Types`], keyed by [`ExprId`]) and collects
//! diagnostics — a type mismatch on the obvious cases and an "assumed number" note wherever the type
//! is unknown (U15). Diagnostics-only in this stage: nothing in the build calls it yet, so it cannot
//! break a compile path; the lowering picks the table up in the later half of B0.4/B1.2.

use crate::ast::{Block, Call, Expr, ExprId, File, Item, Stmt, TextPart, Wait};
use crate::ty::{type_of, Ty};

/// Which sort of problem a [`Diagnostic`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum DiagKind {
    /// Two known types that cannot meet (a `text` added to a number, a `text` condition, …).
    TypeMismatch,
    /// The type is unknown from the node kind alone; the value is treated as a number for now (U15).
    AssumedNumber,
}

/// One finding, with the expression it points at.
#[derive(Debug, Clone, PartialEq)]
pub struct Diagnostic {
    pub kind: DiagKind,
    pub span: crate::ast::Span,
    pub message: String,
}

/// The side table of expression types (ROADMAP B0.4: `Types: ExprId → Ty`). Ids are assigned in walk
/// order in this stage; giving the AST stable ids is work for the later half of B0.4.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Types {
    tys: Vec<Ty>,
}

impl Types {
    pub fn get(&self, id: ExprId) -> Option<&Ty> {
        self.tys.get(id.0 as usize)
    }

    pub fn len(&self) -> usize {
        self.tys.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tys.is_empty()
    }

    fn push(&mut self, ty: Ty) -> ExprId {
        let id = ExprId(self.tys.len() as u32);
        self.tys.push(ty);
        id
    }
}

/// What a check found: every diagnostic, plus the type of every expression that was walked.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CheckReport {
    pub diagnostics: Vec<Diagnostic>,
    pub types: Types,
}

impl CheckReport {
    pub fn mismatches(&self) -> impl Iterator<Item = &Diagnostic> {
        self.diagnostics
            .iter()
            .filter(|d| d.kind == DiagKind::TypeMismatch)
    }

    pub fn assumed_numbers(&self) -> impl Iterator<Item = &Diagnostic> {
        self.diagnostics
            .iter()
            .filter(|d| d.kind == DiagKind::AssumedNumber)
    }

    fn mismatch(&mut self, span: crate::ast::Span, message: String) {
        self.diagnostics.push(Diagnostic {
            kind: DiagKind::TypeMismatch,
            span,
            message,
        });
    }
}

/// Check one parsed file. Purely additive: the result is a report the caller may print or ignore.
pub fn check_file(file: &File) -> CheckReport {
    let mut report = CheckReport::default();
    for item in &file.items {
        check_item(item, &mut report);
    }
    report
}

fn check_item(item: &Item, report: &mut CheckReport) {
    match item {
        Item::Const { value, .. } => check_expr(value, report),
        Item::Var(decl) => {
            if let Some(init) = &decl.init {
                check_expr(init, report);
            }
            if let Some((lo, hi)) = &decl.range {
                check_expr(lo, report);
                check_expr(hi, report);
            }
            if let Some(ty) = &decl.ty {
                if let Some(size) = &ty.size {
                    check_expr(size, report);
                }
                if let Some(max) = &ty.max {
                    check_expr(max, report);
                }
            }
        }
        Item::Fn {
            param_defaults,
            max,
            body,
            ..
        } => {
            for default in param_defaults.iter().flatten() {
                check_expr(default, report);
            }
            if let Some(max) = max {
                check_expr(max, report);
            }
            check_block(body, report);
        }
        Item::Event { .. } => {}
        Item::WhileIn { body, .. } => check_block(body, report),
        Item::On { when, body, .. } => {
            check_condition(when.as_ref(), report);
            check_block(body, report);
        }
        Item::While {
            cond,
            body,
            otherwise,
            ..
        } => {
            check_condition(Some(cond), report);
            check_block(body, report);
            if let Some(otherwise) = otherwise {
                check_block(otherwise, report);
            }
        }
        Item::Ui { props, .. } => {
            for (_, value) in props {
                check_expr(value, report);
            }
        }
        Item::Every {
            period, when, body, ..
        } => {
            check_expr(period, report);
            check_condition(when.as_ref(), report);
            check_block(body, report);
        }
        Item::Screen {
            fields, handlers, ..
        } => {
            for (_, value) in fields {
                check_expr(value, report);
            }
            for handler in handlers {
                check_block(&handler.body, report);
            }
        }
        Item::Menu {
            fields,
            handlers,
            options,
            ..
        } => {
            for (_, value) in fields {
                check_expr(value, report);
            }
            for handler in handlers {
                check_block(&handler.body, report);
            }
            for option in options {
                check_expr(&option.text, report);
                check_condition(option.when.as_ref(), report);
                check_block(&option.body, report);
            }
        }
        Item::Extend { options, .. } => {
            for option in options {
                check_expr(&option.text, report);
                check_condition(option.when.as_ref(), report);
                check_block(&option.body, report);
            }
        }
        Item::Talk {
            text, when, body, ..
        } => {
            check_expr(text, report);
            check_condition(when.as_ref(), report);
            check_block(body, report);
        }
        Item::NewRecord { .. } => {}
        Item::Class { max, fields, .. } => {
            check_expr(max, report);
            for field in fields {
                if let Some(size) = &field.size {
                    check_expr(size, report);
                }
                if let Some(default) = &field.default {
                    check_expr(default, report);
                }
            }
        }
        Item::Override {
            text, when, body, ..
        } => {
            if let Some(text) = text {
                check_expr(text, report);
            }
            check_condition(when.as_ref(), report);
            if let Some(body) = body {
                check_block(body, report);
            }
        }
    }
}

fn check_block(block: &Block, report: &mut CheckReport) {
    for stmt in block {
        check_stmt(stmt, report);
    }
}

fn check_stmt(stmt: &Stmt, report: &mut CheckReport) {
    match stmt {
        Stmt::Let { value, .. } => check_expr(value, report),
        Stmt::LetTuple { value, .. } => check_expr(value, report),
        Stmt::Assign { value, .. } => check_expr(value, report),
        Stmt::SetIndex { index, value, .. } => {
            check_index(index, report);
            check_expr(value, report);
        }
        Stmt::Call(call) => check_call(call, report),
        Stmt::If {
            cond,
            then,
            otherwise,
            ..
        } => {
            check_condition(Some(cond), report);
            check_block(then, report);
            if let Some(otherwise) = otherwise {
                check_block(otherwise, report);
            }
        }
        Stmt::For {
            iter, filter, body, ..
        } => {
            check_expr(iter, report);
            check_condition(filter.as_ref(), report);
            check_block(body, report);
        }
        Stmt::While {
            cond, max, body, ..
        } => {
            check_condition(Some(cond), report);
            if let Some(max) = max {
                check_expr(max, report);
            }
            check_block(body, report);
        }
        Stmt::Break { .. } | Stmt::Continue { .. } | Stmt::Cancel { .. } => {}
        Stmt::Return { value, .. } => {
            if let Some(value) = value {
                check_expr(value, report);
            }
        }
        Stmt::After { delay, body, .. } => {
            check_expr(delay, report);
            check_block(body, report);
        }
        Stmt::Wait { what, .. } => match what {
            Wait::Time(expr) => check_expr(expr, report),
            Wait::Until(expr) => check_condition(Some(expr), report),
            Wait::On { call, when } => {
                check_call(call, report);
                check_condition(when.as_ref(), report);
            }
        },
        Stmt::Start { call, .. } => check_call(call, report),
        Stmt::Emit { call, .. } => check_call(call, report),
    }
}

fn check_call(call: &Call, report: &mut CheckReport) {
    for arg in &call.args {
        check_expr(arg, report);
    }
}

/// Record `expr`'s type, note it when unknown, check its parts, and flag the obvious mismatches.
/// A mismatch is only reported between two *known* types, so an unknown never produces both
/// diagnostics for the same spot.
fn check_expr(expr: &Expr, report: &mut CheckReport) {
    let ty = type_of(expr);
    report.types.push(ty.clone());
    if let Some(assumed) = ty.assumed_number(expr.span()) {
        report.diagnostics.push(Diagnostic {
            kind: DiagKind::AssumedNumber,
            span: assumed.span,
            message: "assumed number: the type of this value is not known yet \
                      (it is treated as a number; see B0.4/B1.1)"
                .to_owned(),
        });
    }
    match expr {
        Expr::Text { parts, .. } => {
            for part in parts {
                if let TextPart::Expr(inner) = part {
                    check_expr(inner, report);
                }
            }
        }
        Expr::Tuple { items, .. } => {
            for item in items {
                check_expr(item, report);
            }
        }
        Expr::Call(call) => check_call(call, report),
        Expr::Index { index, .. } => {
            check_index(index, report);
        }
        Expr::Unary {
            neg,
            not,
            expr: inner,
            span,
        } => {
            let inner_ty = type_of(inner);
            if *not && !inner_ty.is_unknown() && inner_ty != Ty::Bool {
                report.mismatch(
                    *span,
                    format!("`not` needs a bool, found {}", inner_ty.name()),
                );
            }
            if *neg && !inner_ty.is_unknown() && !inner_ty.is_number() {
                report.mismatch(
                    *span,
                    format!("`-` needs a number, found {}", inner_ty.name()),
                );
            }
            check_expr(inner, report);
        }
        Expr::Binary {
            op,
            left,
            right,
            span,
        } => {
            check_binary(*op, left, right, *span, report);
            check_expr(left, report);
            check_expr(right, report);
        }
        Expr::Aggregate {
            value,
            iter,
            filter,
            ..
        } => {
            if let Some(value) = value {
                check_expr(value, report);
            }
            check_expr(iter, report);
            check_condition(filter.as_deref(), report);
        }
        Expr::Start { call, .. } | Expr::Wait { call, .. } => check_call(call, report),
        Expr::Number { .. }
        | Expr::Percent { .. }
        | Expr::Rate { .. }
        | Expr::Duration { .. }
        | Expr::Color { .. }
        | Expr::Bool { .. }
        | Expr::Path(_) => {}
    }
}

fn check_binary(
    op: crate::ast::BinOp,
    left: &Expr,
    right: &Expr,
    span: crate::ast::Span,
    report: &mut CheckReport,
) {
    use crate::ast::BinOp;
    let (a, b) = (type_of(left), type_of(right));
    let both_known = !a.is_unknown() && !b.is_unknown();
    if !both_known {
        return;
    }
    let mismatch = |report: &mut CheckReport, what: &str| {
        report.mismatch(span, format!("{what}: {} and {}", a.name(), b.name()));
    };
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
                mismatch(report, "arithmetic needs numbers");
            }
        }
        BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
            if !a.is_number() || !b.is_number() {
                mismatch(report, "ordering needs numbers");
            }
        }
        BinOp::And | BinOp::Or => {
            if matches!(a, Ty::Text) || matches!(b, Ty::Text) {
                mismatch(report, "logic needs bools");
            }
        }
        BinOp::Eq | BinOp::Ne => {
            if !compatible(&a, &b) {
                mismatch(report, "cannot compare");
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
fn check_condition(cond: Option<&Expr>, report: &mut CheckReport) {
    if let Some(cond) = cond {
        check_expr(cond, report);
        if matches!(type_of(cond), Ty::Text) {
            report.mismatch(
                cond.span(),
                "a condition needs a bool or a number, found text".to_owned(),
            );
        }
    }
}

fn check_index(index: &Expr, report: &mut CheckReport) {
    check_expr(index, report);
    let ty = type_of(index);
    if matches!(ty, Ty::Text | Ty::Bool) {
        report.mismatch(
            index.span(),
            format!("a list index needs a number, found {}", ty.name()),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::{BinOp, Ident, Path, Span};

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
            }],
            imports: vec![],
            path: "t.uw".to_owned(),
            source: String::new(),
            warnings: vec![],
        }
    }

    #[test]
    fn known_number_is_clean() {
        let report = check_file(&file_with(num(3_000)));
        assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
        assert_eq!(
            report.types.get(ExprId(0)),
            Some(&Ty::Num(crate::ty::Scale::Milli))
        );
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
            items: vec![Item::While {
                cond: text("hi"),
                body: vec![],
                otherwise: None,
                span: span(),
            }],
            imports: vec![],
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
}
