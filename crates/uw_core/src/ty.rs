//! The one type vocabulary (ROADMAP B0.4, M4 K1/K3/K4/K5) and [`type_of`], the single source that
//! says what type an expression has. This first stage types by AST node kind only: it needs no symbol
//! table, so anything whose type lives in a table (a name, a call, a list element) is [`Ty::Unknown`]
//! here and becomes an "assumed number" note in `check` (U15) instead of silently becoming a number.
//! The lowering does not use this yet; `check` is diagnostics-only for now.

use crate::ast::{AggKind, BinOp, Expr};

/// How a [`Ty::Num`] is scaled on the engine side (M4 K1: one `number`, two scales).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum Scale {
    /// A whole engine number (an id, a count, a percent value).
    Raw,
    /// A language number in thousandths (`0.5` is stored as 500).
    Milli,
}

impl Scale {
    /// The coarser of two scales: a `Milli` mixed into an operation makes the result `Milli`.
    pub fn promote(self, other: Scale) -> Scale {
        match (self, other) {
            (Scale::Milli, _) | (_, Scale::Milli) => Scale::Milli,
            _ => Scale::Raw,
        }
    }
}

/// A value's type. `Obj` and `Class` carry the kind/class name as written (`agent`, `Camp`); there is no
/// kind table in this stage, so [`type_of`] does not produce them yet — the variants fix the shape the
/// later half of B0.4 (symbol tables) fills.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Ty {
    Num(Scale),
    Bool,
    /// `text`: a string or a string register.
    Text,
    /// A kit object of the named kind (`troop`, `ui`, …).
    Obj(String),
    /// An instance of a `class` the modder defined, by its name.
    Class(String),
    /// A position (`pos`).
    Pos,
    /// `list[cap] of elem` (the capacity is `None` until the declaration is in a table).
    List(Box<Ty>, Option<usize>),
    Tuple(Vec<Ty>),
    Unit,
    /// The type is not known from the node kind alone. Never a number by itself: `check` reports an
    /// [`AssumedNumber`] for every use, so the guess is visible (U15).
    Unknown,
}

/// The task wording for [`Ty`]; the canonical name is `Ty` (ROADMAP B0.4).
pub type Type = Ty;

impl Ty {
    pub fn number(scale: Scale) -> Ty {
        Ty::Num(scale)
    }

    pub fn is_unknown(&self) -> bool {
        matches!(self, Ty::Unknown)
    }

    pub fn is_number(&self) -> bool {
        matches!(self, Ty::Num(_))
    }

    /// The word for messages: `number`, `bool`, `text`, the kind name, …, `unknown` for [`Ty::Unknown`].
    pub fn name(&self) -> String {
        match self {
            Ty::Num(_) => "number".to_owned(),
            Ty::Bool => "bool".to_owned(),
            Ty::Text => "text".to_owned(),
            Ty::Obj(kind) => kind.clone(),
            Ty::Class(name) => name.clone(),
            Ty::Pos => "pos".to_owned(),
            Ty::List(_, _) => "list".to_owned(),
            Ty::Tuple(_) => "tuple".to_owned(),
            Ty::Unit => "unit".to_owned(),
            Ty::Unknown => "unknown".to_owned(),
        }
    }

    /// The assumed-number report for this type at `span`: `Some` only when the type is unknown, so a
    /// caller can record the guess instead of silently treating the value as a number (U15).
    pub fn assumed_number(&self, span: crate::ast::Span) -> Option<AssumedNumber> {
        self.is_unknown().then_some(AssumedNumber { span })
    }
}

/// One use of an unknown type, reported as "assumed number" (ROADMAP B0.4, U15). This is a report, not
/// an error: the build keeps today's behaviour (the value is treated as a number), but the guess is
/// written down where the modder and the next stage can see it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AssumedNumber {
    pub span: crate::ast::Span,
}

/// The type of an expression, from its node kind alone — the single source every later typing rule
/// hangs off (B1.2 scale extraction, B3.3 mismatch messages). Recursive over the expression's own
/// parts; names, calls and list elements have no table in this stage and are [`Ty::Unknown`].
pub fn type_of(expr: &Expr) -> Ty {
    match expr {
        // UW numbers are kept in thousandths, so a number literal is `Milli`; telling a written
        // fraction from a written whole needs the lexer-side flag (B1.2), which the AST does not carry.
        Expr::Number { .. } | Expr::Rate { .. } | Expr::Duration { .. } => Ty::Num(Scale::Milli),
        Expr::Percent { .. } | Expr::Color { .. } => Ty::Num(Scale::Raw),
        Expr::Text { .. } => Ty::Text,
        Expr::Bool { .. } => Ty::Bool,
        Expr::Tuple { items, .. } => Ty::Tuple(items.iter().map(type_of).collect()),
        Expr::Unary { neg, not, expr, .. } => {
            if *not {
                Ty::Bool
            } else if *neg {
                match type_of(expr) {
                    Ty::Num(scale) => Ty::Num(scale),
                    other => other,
                }
            } else {
                Ty::Unknown
            }
        }
        Expr::Binary {
            op, left, right, ..
        } => type_of_binary(*op, left, right),
        Expr::Aggregate { kind, value, .. } => match kind {
            AggKind::Count => Ty::Num(Scale::Raw),
            AggKind::Any | AggKind::All => Ty::Bool,
            AggKind::Sum | AggKind::Min | AggKind::Max => {
                value.as_deref().map(type_of).unwrap_or(Ty::Unknown)
            }
        },
        // No symbol table in this stage: a name, a call (user `fn` or kit getter), a list element and a
        // flow handle all keep their type in tables `check` does not have yet (later half of B0.4).
        Expr::Path(_)
        | Expr::Call(_)
        | Expr::Index { .. }
        | Expr::Start { .. }
        | Expr::Wait { .. } => Ty::Unknown,
    }
}

fn type_of_binary(op: BinOp, left: &Expr, right: &Expr) -> Ty {
    match op {
        BinOp::Or
        | BinOp::And
        | BinOp::Eq
        | BinOp::Ne
        | BinOp::Lt
        | BinOp::Le
        | BinOp::Gt
        | BinOp::Ge => Ty::Bool,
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
            let left = type_of(left);
            let right = type_of(right);
            match (left, right) {
                (Ty::Num(a), Ty::Num(b)) => Ty::Num(a.promote(b)),
                (Ty::Unknown, Ty::Num(scale)) | (Ty::Num(scale), Ty::Unknown) => Ty::Num(scale),
                _ => Ty::Unknown,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::{AggKind, BinOp, Call, Ident, Path, RateUnit, Span};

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

    fn raw() -> Expr {
        Expr::Percent {
            value: 150,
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

    #[test]
    fn known_kinds_map_correctly() {
        assert_eq!(type_of(&num(500)), Ty::Num(Scale::Milli));
        assert_eq!(type_of(&raw()), Ty::Num(Scale::Raw));
        assert_eq!(
            type_of(&Expr::Rate {
                milli: 15_000,
                unit: RateUnit::Second,
                span: span()
            }),
            Ty::Num(Scale::Milli)
        );
        assert_eq!(
            type_of(&Expr::Color {
                rgb: 0x3FA34D,
                span: span()
            }),
            Ty::Num(Scale::Raw)
        );
        assert_eq!(
            type_of(&Expr::Bool {
                value: true,
                span: span()
            }),
            Ty::Bool
        );
        assert_eq!(
            type_of(&Expr::Text {
                parts: vec![],
                span: span()
            }),
            Ty::Text
        );
        assert_eq!(
            type_of(&Expr::Tuple {
                items: vec![
                    num(1_000),
                    Expr::Bool {
                        value: false,
                        span: span()
                    }
                ],
                span: span(),
            }),
            Ty::Tuple(vec![Ty::Num(Scale::Milli), Ty::Bool])
        );
    }

    #[test]
    fn operators_map_correctly() {
        // Arithmetic keeps the coarser scale; one unknown side keeps the known scale.
        assert_eq!(
            type_of(&binary(BinOp::Add, raw(), num(500))),
            Ty::Num(Scale::Milli)
        );
        assert_eq!(
            type_of(&binary(BinOp::Mul, raw(), raw())),
            Ty::Num(Scale::Raw)
        );
        assert_eq!(
            type_of(&binary(BinOp::Add, path("x"), num(500))),
            Ty::Num(Scale::Milli)
        );
        // Comparisons and logic always give a bool.
        assert_eq!(type_of(&binary(BinOp::Eq, num(1), num(2))), Ty::Bool);
        assert_eq!(type_of(&binary(BinOp::Lt, num(1), num(2))), Ty::Bool);
        assert_eq!(
            type_of(&binary(
                BinOp::And,
                Expr::Bool {
                    value: true,
                    span: span()
                },
                path("c")
            )),
            Ty::Bool
        );
        // `not` gives a bool; `-` keeps a number's scale.
        assert_eq!(
            type_of(&Expr::Unary {
                neg: false,
                not: true,
                expr: Box::new(num(1)),
                span: span(),
            }),
            Ty::Bool
        );
        assert_eq!(
            type_of(&Expr::Unary {
                neg: true,
                not: false,
                expr: Box::new(num(1)),
                span: span(),
            }),
            Ty::Num(Scale::Milli)
        );
    }

    #[test]
    fn aggregates_map_correctly() {
        let agg = |kind: AggKind, value: Option<Expr>| Expr::Aggregate {
            kind,
            value: value.map(Box::new),
            var: Ident {
                text: "a".to_owned(),
                span: span(),
            },
            iter: Box::new(path("agent")),
            filter: None,
            span: span(),
        };
        assert_eq!(type_of(&agg(AggKind::Count, None)), Ty::Num(Scale::Raw));
        assert_eq!(type_of(&agg(AggKind::Any, None)), Ty::Bool);
        assert_eq!(type_of(&agg(AggKind::All, None)), Ty::Bool);
        assert_eq!(
            type_of(&agg(AggKind::Sum, Some(num(3_000)))),
            Ty::Num(Scale::Milli)
        );
    }

    #[test]
    fn unknown_kinds_stay_unknown_but_report_assumed_number() {
        let call = Expr::Call(Call {
            callee: Path {
                parts: vec![
                    Ident {
                        text: "math".to_owned(),
                        span: span(),
                    },
                    Ident {
                        text: "random_in_range".to_owned(),
                        span: span(),
                    },
                ],
                span: span(),
            },
            args: vec![num(1), num(9)],
            names: vec![None, None],
            span: span(),
        });
        let index = Expr::Index {
            list: Path {
                parts: vec![Ident {
                    text: "cells".to_owned(),
                    span: span(),
                }],
                span: span(),
            },
            index: Box::new(num(0)),
            span: span(),
        };
        for expr in [path("gold"), call, index] {
            let ty = type_of(&expr);
            assert_eq!(ty, Ty::Unknown, "{expr:?}");
            assert_eq!(
                ty.assumed_number(span()),
                Some(AssumedNumber { span: span() })
            );
        }
        assert_eq!(Ty::Num(Scale::Raw).assumed_number(span()), None);
        assert_eq!(Ty::Unknown.name(), "unknown");
        assert!(Ty::number(Scale::Milli).is_number());
    }
}
