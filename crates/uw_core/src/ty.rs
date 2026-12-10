//! The one type vocabulary (ROADMAP B0.4, M4 K1/K3/K4/K5) and [`type_of`], the single source that
//! says what type an expression has. This first stage types by AST node kind only: it needs no symbol
//! table, so anything whose type lives in a table (a name, a call, a list element) is [`Ty::Unknown`]
//! here and becomes an "assumed number" note in `check` (U15) instead of silently becoming a number.
//! The lowering does not use this yet; `check` is diagnostics-only for now.
//!
//! B1.2 scale extraction: [`type_of`] delegates to [`type_of_with`] over the embedded kit data
//! ([`KitData`], parsed once from `kit-meta/easy/{scales,types}.toml` with `include_str!` — the same
//! build-time embedding `lower` uses for its kit tables, so there is no CWD dependence). The rules
//! over the AST alone: a whole number literal is [`Scale::Raw`], a fractional literal and any
//! division are [`Scale::Milli`], bit operations stay `Raw` (a fraction is cut off first),
//! `count …` and `…​.length` are `Raw`, and mixing promotes (`Milli` wins, [`Scale::promote`]). A kit
//! getter/function whose easy name matches a `types.toml` result row additionally types by that row
//! (`number_raw` / `number_milli` / `bool` / `text`); rows that say `unknown` or `subject_kind` stay
//! [`Ty::Unknown`]. Bound-subject calls (`a.speed` on a variable `a`) do not match an easy name —
//! resolving those needs the symbol table of B0.4's later half.

use std::collections::HashMap;
use std::sync::OnceLock;

use serde::Deserialize;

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

    /// The `slots.lock` word for this scale (`"raw"` / `"milli"`, M4 §4).
    pub fn word(self) -> &'static str {
        match self {
            Scale::Raw => "raw",
            Scale::Milli => "milli",
        }
    }

    /// Whether this scale carries thousandths (the finer scale).
    pub fn is_milli(self) -> bool {
        matches!(self, Scale::Milli)
    }
}

/// The scale of a written number literal (B1.2): UW keeps numbers in thousandths (`0.5` → 500,
/// `12` → 12000), so a literal whose thousandths are whole (`milli % 1000 == 0`) is [`Scale::Raw`]
/// and a fractional one is [`Scale::Milli`].
pub fn literal_scale(milli: i64) -> Scale {
    if milli % 1000 == 0 {
        Scale::Raw
    } else {
        Scale::Milli
    }
}

/// Whether `expr` is a fractional number constant the checker can see value-wise: a fractional
/// [`Expr::Number`] literal, optionally negated. Only these are *known* to lose their fraction at a
/// whole-number boundary (W2 in `check`); a `Milli` variable converted there is the lowering's job.
pub fn is_fractional_literal(expr: &Expr) -> bool {
    match expr {
        Expr::Number { milli, .. } => milli % 1000 != 0,
        Expr::Unary {
            neg: true,
            not: false,
            expr: inner,
            ..
        } => is_fractional_literal(inner),
        _ => false,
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

    /// The scale of a number type (B1.2): the per-expression scale the checker records beside the
    /// type. `None` for every non-number type.
    pub fn scale(&self) -> Option<Scale> {
        match self {
            Ty::Num(scale) => Some(*scale),
            _ => None,
        }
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

/// The kit scale/result data ([`KitData::from_texts`] over `kit-meta/easy/scales.toml` +
/// `types.toml`, B1.1): which parameter of which operation is `Milli`, and what a getter returns.
/// [`KitData::embedded`] parses the compiled-in copies once; a tree whose data is absent or
/// unparsable degrades to an empty table (everything `Raw`/unknown) instead of failing — see
/// [`KitData::from_texts`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct KitData {
    /// Easy (dotted) or native (underscored) name → the type its result row fixes. Only the rows
    /// that fix a plain `number_raw` / `number_milli` / `bool` / `text` are indexed here.
    results: HashMap<String, Ty>,
    /// Easy or native name → its `(parameter, scale)` rows in file (native parameter) order.
    params: HashMap<String, Vec<(String, Scale)>>,
    /// Property last segment (`speed_modifier` in `agent.speed_modifier`) → the scale of a setter's
    /// value parameter, present only when the property name identifies exactly one setter.
    setter_value: HashMap<String, Scale>,
    /// Native name → its easy name, for joining the two B1.1 files.
    easy_of_native: HashMap<String, String>,
}

/// `kit-meta/easy/scales.toml` (`[[scale]]` rows, B1.1).
#[derive(Deserialize)]
struct ScalesFile {
    #[serde(default, rename = "scale")]
    rows: Vec<ScaleRow>,
}

#[derive(Deserialize)]
struct ScaleRow {
    native: String,
    easy: String,
    param: String,
    scale: String,
}

/// `kit-meta/easy/types.toml` (`[[type]]` rows, B1.1).
#[derive(Deserialize)]
struct TypesFile {
    #[serde(default, rename = "type")]
    rows: Vec<TypeRow>,
}

#[derive(Deserialize)]
struct TypeRow {
    native: String,
    easy: String,
    #[serde(default)]
    kind: String,
    result: String,
}

/// The `scales.toml` word for a row: `raw` stays whole; `milli` and the `time_*` units
/// (`time_ms`, `time_100ms`, `time_hours`) are scaled values, so for the binary Raw/Milli
/// vocabulary they count as `Milli` (the exact factor at a boundary is the lowering's).
fn scale_of_word(word: &str) -> Option<Scale> {
    match word {
        "raw" => Some(Scale::Raw),
        "milli" | "time_ms" | "time_100ms" | "time_hours" => Some(Scale::Milli),
        _ => None,
    }
}

/// The `types.toml` result word as a type, when the row fixes a plain type. `unknown` (setters,
/// methods, flow) and `subject_kind` (the result is an object of the subject's kind, which needs a
/// kind table) fix nothing here.
fn ty_of_result_word(word: &str) -> Option<Ty> {
    match word {
        "number_raw" => Some(Ty::Num(Scale::Raw)),
        "number_milli" => Some(Ty::Num(Scale::Milli)),
        "bool" => Some(Ty::Bool),
        "text" => Some(Ty::Text),
        _ => None,
    }
}

impl KitData {
    /// An empty table: every lookup misses, so typing falls back to the AST rules alone
    /// (all kit getters unknown — the graceful absence of B1.2).
    pub fn empty() -> KitData {
        KitData::default()
    }

    /// The compiled-in kit data: `kit-meta/easy/scales.toml` and `types.toml`, embedded at build
    /// time with `include_str!` (no CWD dependence, the `lower` precedent) and parsed once.
    pub fn embedded() -> &'static KitData {
        static DATA: OnceLock<KitData> = OnceLock::new();
        DATA.get_or_init(|| {
            KitData::from_texts(
                Some(include_str!("../../../kit-meta/easy/scales.toml")),
                Some(include_str!("../../../kit-meta/easy/types.toml")),
            )
        })
    }

    /// Builds the tables from the two B1.1 texts. `None` (data absent) or an unparsable text
    /// yields the corresponding empty index — never a panic, never a wrong scale: a missing row is
    /// `None` from every lookup, which the checker treats as unknown.
    pub fn from_texts(scales_toml: Option<&str>, types_toml: Option<&str>) -> KitData {
        let mut data = KitData::empty();
        let scale_rows: Vec<ScaleRow> = scales_toml
            .and_then(|text| toml::from_str::<ScalesFile>(text).ok())
            .map(|file| file.rows)
            .unwrap_or_default();
        let type_rows: Vec<TypeRow> = types_toml
            .and_then(|text| toml::from_str::<TypesFile>(text).ok())
            .map(|file| file.rows)
            .unwrap_or_default();
        for row in &type_rows {
            data.easy_of_native
                .insert(row.native.clone(), row.easy.clone());
            if let Some(ty) = ty_of_result_word(&row.result) {
                data.results.insert(row.easy.clone(), ty.clone());
                data.results.entry(row.native.clone()).or_insert(ty);
            }
        }
        for row in &scale_rows {
            let Some(scale) = scale_of_word(&row.scale) else {
                continue;
            };
            let entry = (row.param.clone(), scale);
            data.params
                .entry(row.easy.clone())
                .or_default()
                .push(entry.clone());
            data.params
                .entry(row.native.clone())
                .or_default()
                .push(entry);
        }
        // A setter's written value is its last parameter row (the subject row comes first); index
        // it by property name only when one property name means one setter, so `x` (`pos.x`) is
        // known while a name many kinds share stays unknown.
        let mut by_property: HashMap<String, Vec<&TypeRow>> = HashMap::new();
        for row in &type_rows {
            if row.kind == "property_set" {
                if let Some(prop) = row.easy.rsplit('.').next() {
                    by_property.entry(prop.to_owned()).or_default().push(row);
                }
            }
        }
        for (prop, rows) in by_property {
            if rows.len() == 1 {
                let native = &rows[0].native;
                if let Some(value) = data.params.get(native).and_then(|params| params.last()) {
                    data.setter_value.insert(prop, value.1);
                }
            }
        }
        data
    }

    /// The type a kit getter/function result row fixes, by easy (dotted) or native name.
    pub fn result_of(&self, name: &str) -> Option<&Ty> {
        self.results.get(name)
    }

    /// The scale of one named parameter of a kit operation (easy or native name), if a row fixes it.
    pub fn param_scale(&self, easy_or_native: &str, param: &str) -> Option<Scale> {
        self.params.get(easy_or_native).and_then(|rows| {
            rows.iter()
                .find(|(name, _)| name == param)
                .map(|(_, scale)| *scale)
        })
    }

    /// Every `(parameter, scale)` row of a kit operation (easy or native name), in native
    /// parameter order — destination and subject rows included, as written in `scales.toml`.
    pub fn param_rows(&self, easy_or_native: &str) -> &[(String, Scale)] {
        self.params
            .get(easy_or_native)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// The scale of a property setter's value parameter, by property name (`speed_modifier`),
    /// when that name identifies exactly one setter (see the module docs of [`KitData`]).
    pub fn setter_value_scale(&self, property: &str) -> Option<Scale> {
        self.setter_value.get(property).copied()
    }

    /// The scale a `*_fixed_point` parameter name implies even without a row (the B1.1 generator's
    /// name rule): `Milli`. Everything else unknown stays `None`.
    pub fn param_scale_by_name(&self, easy_or_native: &str, param: &str) -> Option<Scale> {
        self.param_scale(easy_or_native, param)
            .or_else(|| param.ends_with("_fixed_point").then_some(Scale::Milli))
    }
}

/// The two names a dotted UW path can be looked up by: the easy dotted form (`agent.speed`) and the
/// native underscored form (`agent_get_speed`).
fn path_names(path: &crate::ast::Path) -> (String, String) {
    let dotted = path
        .parts
        .iter()
        .map(|part| part.text.as_str())
        .collect::<Vec<_>>()
        .join(".");
    let underscored = path
        .parts
        .iter()
        .map(|part| part.text.as_str())
        .collect::<Vec<_>>()
        .join("_");
    (dotted, underscored)
}

/// The type of an expression against `kit` data (B1.2) — the single source every later typing rule
/// hangs off (scale extraction, B3.3 mismatch messages). Recursive over the expression's own parts;
/// a name, call or list element with no AST rule and no kit row is [`Ty::Unknown`].
pub fn type_of_with(expr: &Expr, kit: &KitData) -> Ty {
    match expr {
        // A written number: whole when its thousandths are whole, fractional otherwise (B1.2).
        Expr::Number { milli, .. } => Ty::Num(literal_scale(*milli)),
        Expr::Rate { .. } | Expr::Duration { .. } => Ty::Num(Scale::Milli),
        Expr::Percent { .. } | Expr::Color { .. } => Ty::Num(Scale::Raw),
        Expr::Text { .. } => Ty::Text,
        Expr::Bool { .. } => Ty::Bool,
        Expr::Tuple { items, .. } => {
            Ty::Tuple(items.iter().map(|item| type_of_with(item, kit)).collect())
        }
        Expr::Unary { neg, not, expr, .. } => {
            if *not {
                Ty::Bool
            } else if *neg {
                match type_of_with(expr, kit) {
                    Ty::Num(scale) => Ty::Num(scale),
                    other => other,
                }
            } else {
                Ty::Unknown
            }
        }
        Expr::Binary {
            op, left, right, ..
        } => type_of_binary_with(*op, left, right, kit),
        Expr::Aggregate { kind, value, .. } => match kind {
            // A count is a counter: always whole.
            AggKind::Count => Ty::Num(Scale::Raw),
            AggKind::Any | AggKind::All => Ty::Bool,
            AggKind::Sum | AggKind::Min | AggKind::Max => value
                .as_deref()
                .map(|value| type_of_with(value, kit))
                .unwrap_or(Ty::Unknown),
        },
        Expr::Path(path) => {
            // `cells.length`: the number of elements — a count, hence whole (B1.2, like `count …`).
            if path.parts.len() >= 2 && path.parts.last().is_some_and(|last| last.text == "length")
            {
                return Ty::Num(Scale::Raw);
            }
            let (dotted, underscored) = path_names(path);
            kit.result_of(&dotted)
                .or_else(|| kit.result_of(&underscored))
                .cloned()
                .unwrap_or(Ty::Unknown)
        }
        Expr::Call(call) => {
            let (dotted, underscored) = path_names(&call.callee);
            kit.result_of(&dotted)
                .or_else(|| kit.result_of(&underscored))
                .cloned()
                .unwrap_or(Ty::Unknown)
        }
        // No symbol table in this stage: a list element and a flow handle keep their type in tables
        // `check` does not have yet (later half of B0.4).
        Expr::Index { .. }
        | Expr::Start { .. }
        | Expr::Wait { .. }
        | Expr::Record { .. }
        | Expr::After { .. } => Ty::Unknown,
    }
}

/// The type of an expression against the embedded kit data ([`KitData::embedded`]) — see
/// [`type_of_with`]. Kept as the one entry point existing callers use; the data is parsed once.
pub fn type_of(expr: &Expr) -> Ty {
    type_of_with(expr, KitData::embedded())
}

/// Whether a type can stand in an arithmetic operand: a number, or not known yet (an unknown may
/// still turn out a number; a known `text`/`bool`/… never does).
fn arithmetic_operand(ty: &Ty) -> bool {
    matches!(ty, Ty::Num(_) | Ty::Unknown)
}

fn type_of_binary_with(op: BinOp, left: &Expr, right: &Expr, kit: &KitData) -> Ty {
    match op {
        BinOp::Or
        | BinOp::And
        | BinOp::Eq
        | BinOp::Ne
        | BinOp::Lt
        | BinOp::Le
        | BinOp::Gt
        | BinOp::Ge => Ty::Bool,
        // Division makes a fractional value (B1.2): Milli, even between two whole numbers, and
        // even when an operand's scale is not known yet — the rule fixes the result's scale.
        BinOp::Div => {
            let (left, right) = (type_of_with(left, kit), type_of_with(right, kit));
            if arithmetic_operand(&left) && arithmetic_operand(&right) {
                Ty::Num(Scale::Milli)
            } else {
                Ty::Unknown
            }
        }
        // Bit operations work on whole numbers (a fraction is cut off first, see `ast::BinOp`):
        // the result stays Raw whatever the operands were (B1.2).
        BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor | BinOp::Shl | BinOp::Shr => {
            let (left, right) = (type_of_with(left, kit), type_of_with(right, kit));
            if arithmetic_operand(&left) && arithmetic_operand(&right) {
                Ty::Num(Scale::Raw)
            } else {
                Ty::Unknown
            }
        }
        BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Rem => {
            let left = type_of_with(left, kit);
            let right = type_of_with(right, kit);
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
                    num(1_500),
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
            Ty::Num(Scale::Raw),
            "a whole literal is Raw (B1.2)"
        );
        assert_eq!(
            type_of(&agg(AggKind::Sum, Some(num(2_500)))),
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
        // B1.2: a kit call whose easy name has a result row is no longer unknown —
        // `math.random_in_range` is a Raw getter in the embedded B1.1 data.
        assert_eq!(type_of(&call), Ty::Num(Scale::Raw));
        assert_eq!(type_of(&call).assumed_number(span()), None);
        for expr in [path("gold"), index] {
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

    #[test]
    fn literal_scale_splits_whole_from_fractional() {
        // B1.2: `12` (12000 thousandths) is Raw, `0.5` (500) is Milli.
        assert_eq!(type_of(&num(12_000)), Ty::Num(Scale::Raw));
        assert_eq!(type_of(&num(0)), Ty::Num(Scale::Raw));
        assert_eq!(type_of(&num(-3_000)), Ty::Num(Scale::Raw));
        assert_eq!(type_of(&num(500)), Ty::Num(Scale::Milli));
        assert_eq!(type_of(&num(-250)), Ty::Num(Scale::Milli));
        assert_eq!(literal_scale(1_500), Scale::Milli);
        assert!(is_fractional_literal(&num(1_500)));
        assert!(!is_fractional_literal(&num(2_000)));
        let neg = Expr::Unary {
            neg: true,
            not: false,
            expr: Box::new(num(500)),
            span: span(),
        };
        assert!(
            is_fractional_literal(&neg),
            "a negated fraction is still a fractional constant"
        );
        assert_eq!(Ty::Num(Scale::Milli).scale(), Some(Scale::Milli));
        assert_eq!(Ty::Text.scale(), None);
        assert_eq!(Scale::Raw.word(), "raw");
        assert!(Scale::Milli.is_milli() && !Scale::Raw.is_milli());
    }

    #[test]
    fn division_is_milli_and_bit_ops_stay_raw() {
        // B1.2 rules over the AST alone.
        assert_eq!(
            type_of(&binary(BinOp::Div, num(6_000), num(2_000))),
            Ty::Num(Scale::Milli)
        );
        assert_eq!(
            type_of(&binary(BinOp::Div, raw(), raw())),
            Ty::Num(Scale::Milli)
        );
        assert_eq!(
            type_of(&binary(BinOp::Div, path("x"), num(2_000))),
            Ty::Num(Scale::Milli)
        );
        // Bit operations cut a fraction off first, so the result is whole even from Milli operands.
        assert_eq!(
            type_of(&binary(BinOp::BitAnd, num(500), num(1_500))),
            Ty::Num(Scale::Raw)
        );
        assert_eq!(
            type_of(&binary(BinOp::Shl, num(500), raw())),
            Ty::Num(Scale::Raw)
        );
        assert_eq!(
            type_of(&binary(BinOp::BitOr, num(500), path("x"))),
            Ty::Num(Scale::Raw)
        );
        // `%` keeps the operand scale (promotion), unlike the bit operations.
        assert_eq!(
            type_of(&binary(BinOp::Rem, num(7_500), num(2_000))),
            Ty::Num(Scale::Milli)
        );
        // A known non-number operand still makes all of them unknown, never a guessed scale.
        let text_expr = Expr::Text {
            parts: vec![],
            span: span(),
        };
        assert_eq!(
            type_of(&binary(BinOp::Div, text_expr.clone(), num(2_000))),
            Ty::Unknown
        );
        assert_eq!(
            type_of(&binary(BinOp::BitAnd, text_expr, num(2_000))),
            Ty::Unknown
        );
        assert_eq!(Scale::Raw.promote(Scale::Milli), Scale::Milli);
        assert_eq!(Scale::Raw.promote(Scale::Raw), Scale::Raw);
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

    #[test]
    fn length_and_count_are_raw_counters() {
        assert_eq!(type_of(&dotted(&["cells", "length"])), Ty::Num(Scale::Raw));
        let agg = Expr::Aggregate {
            kind: AggKind::Count,
            value: None,
            var: Ident {
                text: "a".to_owned(),
                span: span(),
            },
            iter: Box::new(path("agent")),
            filter: None,
            span: span(),
        };
        assert_eq!(type_of(&agg), Ty::Num(Scale::Raw));
        assert_eq!(
            type_of(&path("length")),
            Ty::Unknown,
            "a bare `length` name is not `.length`"
        );
    }

    #[test]
    fn embedded_kit_data_types_real_getters() {
        // Real B1.1 rows: `game.script_param_1` is a Raw getter, `math.to_fixed_point` returns Milli.
        assert_eq!(
            type_of(&dotted(&["game", "script_param_1"])),
            Ty::Num(Scale::Raw)
        );
        assert_eq!(
            KitData::embedded().result_of("game.script_param_1"),
            Some(&Ty::Num(Scale::Raw))
        );
        assert_eq!(
            KitData::embedded()
                .param_scale("agent_set_horse_speed_factor", "speed_multiplier-in-1/100"),
            Some(Scale::Milli)
        );
        assert_eq!(
            KitData::embedded().param_scale("agent.horse_speed_factor", "agent_id"),
            Some(Scale::Raw)
        );
        assert_eq!(
            KitData::embedded().setter_value_scale("speed_modifier"),
            Some(Scale::Raw)
        );
        assert_eq!(
            KitData::embedded().setter_value_scale("x"),
            Some(Scale::Milli),
            "`pos.x` value is fixed-point"
        );
        // Graceful absence: an empty table types by the AST rules alone.
        let empty = KitData::empty();
        assert_eq!(
            type_of_with(&dotted(&["game", "script_param_1"]), &empty),
            Ty::Unknown
        );
        assert_eq!(type_of_with(&num(12_000), &empty), Ty::Num(Scale::Raw));
        let absent = KitData::from_texts(None, None);
        assert_eq!(absent, KitData::empty());
        let garbled = KitData::from_texts(Some("not toml ["), Some("also not ["));
        assert_eq!(
            garbled,
            KitData::empty(),
            "unparsable data degrades to empty, never panics"
        );
    }

    #[test]
    fn synthetic_kit_data_indexes_results_params_and_setters() {
        let scales = "[[scale]]\nnative = \"demo_set\"\neasy = \"demo.set\"\nparam = \"value\"\nscale = \"raw\"\n\
                      [[scale]]\nnative = \"demo_set\"\neasy = \"demo.set\"\nparam = \"amount_fixed_point\"\nscale = \"milli\"\n";
        let types = "[[type]]\nnative = \"demo_set\"\neasy = \"demo.set\"\nkind = \"property_set\"\nresult = \"unknown\"\nsource = \"kind:no-result\"\n\
                     [[type]]\nnative = \"demo_get\"\neasy = \"demo.get\"\nkind = \"property_get\"\nresult = \"number_milli\"\nsource = \"anlam:destination\"\n";
        let kit = KitData::from_texts(Some(scales), Some(types));
        assert_eq!(kit.param_scale("demo.set", "value"), Some(Scale::Raw));
        assert_eq!(
            kit.param_scale_by_name("demo.set", "other_fixed_point"),
            Some(Scale::Milli)
        );
        assert_eq!(kit.param_scale_by_name("demo.set", "plain"), None);
        assert_eq!(
            type_of_with(&dotted(&["demo", "get"]), &kit),
            Ty::Num(Scale::Milli)
        );
        // The setter's value parameter is its last row.
        assert_eq!(kit.setter_value_scale("set"), Some(Scale::Milli));
    }
}
