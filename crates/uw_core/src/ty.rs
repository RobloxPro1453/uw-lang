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
///
/// SAL-A19 (keep + document + pin): this is the checker's per-expression scale vocabulary —
/// a whole engine number (`Raw`) versus a UW number in thousandths (`Milli`) — and it is
/// deliberately **not** the lowering's private `Scaled` label (`lower/mod.rs`,
/// `Scaled::Engine`/`Scaled::Lang`). That label tags an already-lowered `Arg` as already in
/// engine units versus still in thousandths at a conversion boundary; this enum carries no
/// `Arg` and decides nothing at emission time. The two share the ×1000 theme but live in
/// different layers (types/checking here, lowering there) and must not be merged: a future
/// refactor that wants one must re-pin both sides (the whole-thousandths boundary test below
/// and `lower`'s `scaled_label_keeps_kit_global_comparisons_in_engine_units`).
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

/// A UW number (thousandths) as written: `12000` → `12`, `1250` → `1.25`, exact integer
/// arithmetic (never an f64 division, which loses digits past 2^53 and can print `9.223e18`).
pub(crate) fn record_milli(milli: i64) -> String {
    if milli % 1000 == 0 {
        return (milli / 1000).to_string();
    }
    let sign = if milli < 0 { "-" } else { "" };
    let abs = milli.unsigned_abs();
    let frac = format!("{:03}", abs % 1000);
    format!("{sign}{}.{}", abs / 1000, frac.trim_end_matches('0'))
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
    /// SAL-D03 (J3) asset region: an asset identity of the named subkind (`mesh.x` →
    /// `Asset("mesh")`), as declared by `kind = "asset"` fields in `kit-meta/records/*.toml`.
    /// Unlike `Obj` it lowers to a name, never a numeric id, so it is not an arithmetic operand.
    Asset(String),
    /// An instance of a `class` the modder defined, by its name.
    Class(String),
    /// A position (`pos`).
    Pos,
    /// `list[cap] of elem` (the capacity is `None` until the declaration is in a table).
    List(Box<Ty>, Option<usize>),
    /// A function value `fn(T, …) -> U` (slice 0: the shape exists and prints; the
    /// scopeless checker does not type paths through it yet — design doc §8).
    Fn { params: Vec<Ty>, ret: Box<Ty> },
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
            Ty::Asset(kind) => kind.clone(),
            Ty::Class(name) => name.clone(),
            Ty::Pos => "pos".to_owned(),
            Ty::List(_, _) => "list".to_owned(),
            Ty::Fn { params, ret } => {
                let params: Vec<String> = params.iter().map(|p| p.name()).collect();
                match ret.as_ref() {
                    Ty::Tuple(items) => {
                        let tuple: Vec<String> = items.iter().map(|p| p.name()).collect();
                        format!("fn({}) -> ({})", params.join(", "), tuple.join(", "))
                    }
                    other => format!("fn({}) -> {}", params.join(", "), other.name()),
                }
            }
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
        // An unparsable text warns (stderr) instead of silently leaving the checker blind:
        // the embedded copies are compile-time files, so a parse failure here is a broken
        // build artifact the owner must hear about, not graceful absence.
        let scale_rows: Vec<ScaleRow> = scales_toml
            .map(|text| match toml::from_str::<ScalesFile>(text) {
                Ok(file) => file.rows,
                Err(e) => {
                    eprintln!("uw: kit-meta/easy/scales.toml does not parse ({e}); scale data ignored");
                    Vec::new()
                }
            })
            .unwrap_or_default();
        let type_rows: Vec<TypeRow> = types_toml
            .map(|text| match toml::from_str::<TypesFile>(text) {
                Ok(file) => file.rows,
                Err(e) => {
                    eprintln!("uw: kit-meta/easy/types.toml does not parse ({e}); type data ignored");
                    Vec::new()
                }
            })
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

// --- SAL-D03 (J3) asset region ---------------------------------------------------------
// Lane boundary: only this block (plus the `Ty::Asset` variant arm above and the fallback in
// [`type_of_with`]'s `Expr::Path` arm) is D03's; A17/A19/C14 own the neighbouring regions, so
// keep the merge surface here. The one evidenced asset head is `mesh` (ROADMAP J-K1/J3:
// `mesh.x`); `texture`/`audio`/`material` schema subkinds have no evidenced UW head yet and
// stay out until a lane evidences one.
fn asset_ty_of_path(path: &crate::ast::Path) -> Option<Ty> {
    if path.parts.len() == 2 && path.parts[0].text == "mesh" {
        Some(Ty::Asset("mesh".to_owned()))
    } else {
        None
    }
}

// --- end SAL-D03 asset region ----------------------------------------------------------

// --- SAL-C14 (I5) raw-field region -------------------------------------------------------
// Lane boundary: only this block (plus its tests in `mod tests`) is C14's; A17/A19/D03 own
// the neighbouring regions (`Scale` docs, the literal-span table, `Ty::Asset` and the asset
// block above), so keep the merge surface here. [`schema_ty`] maps one record-schema field
// word (`kit-meta/records/<table>.toml`, `ty = "…"`) to the expression [`Ty`] vocabulary, so
// each schema word has exactly one meaning: `raw` stays [`Ty::Unknown`] (declared untyped,
// never guessed), `text`/`bool`/`number_raw`/`number_milli` are the scalar words, `bits` and
// `flags:<prefix>[,…]` are packed-int words (`Num(Raw)`), `ref:<table>` is `Obj(kind)`, and
// `list:<word>` / flat `tuple:<word>,…` compose them (a `tuple:` element may not itself be
// a tuple). Asset fields (`kind = "asset"` in the schemas, SAL-D03) keep `ty = "raw"` here.
// Anything else is `None` (unsupported), never a guessed type.
/// A written fn-type kind (`fn(troop,number)->number`, the slice-0 encoding the parser
/// carries in a parameter kind) back to [`Ty::Fn`]; the inner words are UW type words
/// (`number` is milli, as everywhere in UW). `None` for anything else.
pub fn fn_kind_ty(text: &str) -> Option<Ty> {
    fn word_ty(word: &str, depth: usize) -> Option<Ty> {
        if depth > 16 {
            return None;
        }
        // A nested fn type (`fn(fn(number) -> number, number) -> number`, the kind a
        // `let` of a higher-order function carries): recurse, depth-bounded like lists.
        if word.starts_with("fn(") {
            return fn_kind_ty_at(word, depth + 1);
        }
        Some(match word {
            "number" => Ty::Num(Scale::Milli),
            "bool" => Ty::Bool,
            "text" => Ty::Text,
            "pos" => Ty::Pos,
            // The parser writes a bare `list` for `list of number`: it is a list of milli
            // numbers, not an object kind named "list".
            "list" => Ty::List(Box::new(Ty::Num(Scale::Milli)), None),
            _ => {
                if let Some(inner) = word.strip_prefix("list:") {
                    Ty::List(Box::new(word_ty(inner, depth + 1)?), None)
                } else if word.is_empty() || !word.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                    return None;
                } else {
                    Ty::Obj(word.to_owned())
                }
            }
        })
    }
    fn fn_kind_ty_at(text: &str, depth: usize) -> Option<Ty> {
    if depth > 16 {
        return None;
    }
    let rest = text.strip_prefix("fn(")?;
    // The closing paren at depth zero (params may themselves be fn types).
    let mut nested = 0usize;
    let mut close = None;
    for (index, ch) in rest.char_indices() {
        match ch {
            '(' => nested += 1,
            ')' => {
                if nested == 0 {
                    close = Some(index);
                    break;
                }
                nested -= 1;
            }
            _ => {}
        }
    }
    let close = close?;
    let (params_text, after) = rest.split_at(close);
    let mut params = Vec::new();
    if !params_text.is_empty() {
        // Split at top-level commas only (a nested fn type carries its own).
        let mut level = 0usize;
        let mut start = 0usize;
        let mut parts: Vec<&str> = Vec::new();
        for (index, ch) in params_text.char_indices() {
            match ch {
                '(' => level += 1,
                ')' => level -= 1,
                ',' if level == 0 => {
                    parts.push(&params_text[start..index]);
                    start = index + 1;
                }
                _ => {}
            }
        }
        parts.push(&params_text[start..]);
        for part in parts {
            params.push(word_ty(part.trim(), depth)?);
        }
    }
    let after = after[1..].trim_start();
    if after.is_empty() {
        return Some(Ty::Fn { params, ret: Box::new(Ty::Unit) });
    }
    let Some(ret_text) = after.strip_prefix("->") else { return None };
    if let Some(tuple_text) = ret_text.strip_prefix('(').and_then(|t| t.strip_suffix(')')) {
        let mut tuple = Vec::new();
        for part in tuple_text.split(',') {
            // The depth carries through tuple results too: resetting it here let
            // `fn() -> (fn() -> (…))` nest without bound and overflow the stack
            // instead of returning None at the depth cap.
            tuple.push(word_ty(part.trim(), depth)?);
        }
        if tuple.is_empty() {
            return None;
        }
        return Some(Ty::Fn { params, ret: Box::new(Ty::Tuple(tuple)) });
    }
    Some(Ty::Fn { params, ret: Box::new(word_ty(ret_text.trim(), depth)?) })
    }
    fn_kind_ty_at(text, 0)
}

pub fn schema_ty(word: &str) -> Option<Ty> {
    schema_ty_at(word.trim(), 0, false)
}

const SCHEMA_TY_MAX_DEPTH: usize = 16;

fn schema_ty_at(word: &str, depth: usize, in_tuple: bool) -> Option<Ty> {
    if depth > SCHEMA_TY_MAX_DEPTH || word.is_empty() {
        return None;
    }
    match word {
        "raw" => Some(Ty::Unknown),
        "text" => Some(Ty::Text),
        "bool" => Some(Ty::Bool),
        "number_raw" | "bits" => Some(Ty::Num(Scale::Raw)),
        "number_milli" => Some(Ty::Num(Scale::Milli)),
        _ => {
            if let Some(table) = word.strip_prefix("ref:") {
                (!table.is_empty()).then(|| Ty::Obj(schema_kind_of_table(table)))
            } else if let Some(prefixes) = word.strip_prefix("flags:") {
                (!prefixes.is_empty()).then_some(Ty::Num(Scale::Raw))
            } else if let Some(inner) = word.strip_prefix("list:") {
                schema_ty_at(inner.trim(), depth + 1, false)
                    .map(|inner| Ty::List(Box::new(inner), None))
            } else if let Some(rest) = word.strip_prefix("tuple:") {
                if in_tuple {
                    return None;
                }
                let mut elems = Vec::new();
                for part in rest.split(',') {
                    elems.push(schema_ty_at(part.trim(), depth + 1, true)?);
                }
                (elems.len() >= 2).then_some(Ty::Tuple(elems))
            } else {
                None
            }
        }
    }
}

/// The [`Ty::Obj`] kind a schema `ref:<table>` names: the table's record word
/// (`ref:factions` → `faction`), from the schemas' own `table`/`kind` pairs.
fn schema_kind_of_table(table: &str) -> String {
    match table {
        "factions" => "faction".to_owned(),
        "troops" => "troop".to_owned(),
        "items" => "item".to_owned(),
        "menus" => "menu".to_owned(),
        "parties" => "party".to_owned(),
        "party_templates" => "party_template".to_owned(),
        "sounds" => "sound".to_owned(),
        "meshes" => "mesh".to_owned(),
        "particle_systems" => "particle_system".to_owned(),
        "scenes" => "scene".to_owned(),
        other => other.strip_suffix('s').unwrap_or(other).to_owned(),
    }
}

// --- end SAL-C14 raw-field region --------------------------------------------------------

/// The two names a dotted UW path can be looked up by: the easy dotted form (`agent.speed`) and the
/// native underscored form (`agent_get_speed`). A one-part path needs no joining at all (both
/// forms are the part itself, borrowed).
fn path_names(path: &crate::ast::Path) -> (std::borrow::Cow<'_, str>, std::borrow::Cow<'_, str>) {
    if path.parts.len() == 1 {
        let only = std::borrow::Cow::Borrowed(path.parts[0].text.as_str());
        return (only.clone(), only);
    }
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
    (std::borrow::Cow::Owned(dotted), std::borrow::Cow::Owned(underscored))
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
                .or_else(|| asset_ty_of_path(path)) // SAL-D03 asset region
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
    fn scale_boundary_is_exactly_the_whole_thousandths() {
        // SAL-A19 pin (checker side of the Scale/Scaled split): `Scale` stays the two-word
        // `Raw`/`Milli` vocabulary, and its `Raw`/`Milli` boundary is exactly
        // `milli % 1000 == 0` — the edges `literal_scale_splits_whole_from_fractional` does not
        // cover (999/1000/1001, 1999/2000, and the negative mirror). The lowering's
        // `Scaled::Engine`/`Scaled::Lang` label is pinned separately in `lower/mod.rs`.
        assert_eq!(literal_scale(999), Scale::Milli);
        assert_eq!(literal_scale(1_000), Scale::Raw);
        assert_eq!(literal_scale(1_001), Scale::Milli);
        assert_eq!(literal_scale(1_999), Scale::Milli);
        assert_eq!(literal_scale(2_000), Scale::Raw);
        assert_eq!(literal_scale(-1_000), Scale::Raw);
        assert_eq!(literal_scale(-999), Scale::Milli);
        assert_eq!(type_of(&num(1_000)).scale(), Some(Scale::Raw));
        assert_eq!(type_of(&num(999)).scale(), Some(Scale::Milli));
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

    // --- SAL-C14 (I5) raw-field tests ---------------------------------------------------

    #[test]
    fn schema_ty_maps_the_scalar_and_packed_words() {
        assert_eq!(schema_ty("raw"), Some(Ty::Unknown), "`raw` is declared untyped");
        assert_eq!(schema_ty("text"), Some(Ty::Text));
        assert_eq!(schema_ty("bool"), Some(Ty::Bool));
        assert_eq!(schema_ty("number_raw"), Some(Ty::Num(Scale::Raw)));
        assert_eq!(schema_ty("number_milli"), Some(Ty::Num(Scale::Milli)));
        assert_eq!(schema_ty("bits"), Some(Ty::Num(Scale::Raw)));
        assert_eq!(schema_ty("flags:pmf_"), Some(Ty::Num(Scale::Raw)));
        assert_eq!(
            schema_ty("flags:plyr,party_tpl,auto_proceed,multi_line"),
            Some(Ty::Num(Scale::Raw))
        );
        assert_eq!(schema_ty("ref:factions"), Some(Ty::Obj("faction".to_owned())));
        assert_eq!(
            schema_ty("ref:party_templates"),
            Some(Ty::Obj("party_template".to_owned()))
        );
        assert_eq!(schema_ty("ref:"), None);
        assert_eq!(schema_ty("flags:"), None);
        assert_eq!(schema_ty(""), None);
        assert_eq!(schema_ty("nonsense"), None, "an unknown word is never guessed");
    }

    #[test]
    fn schema_ty_maps_the_i5_list_and_tuple_words() {
        // Faction relations: a list of (faction name, value in -1..1) tuples
        // (module_factions.py:10-14).
        assert_eq!(
            schema_ty("list:tuple:text,number_milli"),
            Some(Ty::List(
                Box::new(Ty::Tuple(vec![Ty::Text, Ty::Num(Scale::Milli)])),
                None
            ))
        );
        // Scene bounds and party coordinates are (float, float) pairs (`%f %f` writes).
        assert_eq!(
            schema_ty("tuple:number_milli,number_milli"),
            Some(Ty::Tuple(vec![Ty::Num(Scale::Milli), Ty::Num(Scale::Milli)]))
        );
        // Party stacks are (troop, count, pmf flags) triples (module_parties.py:21-24).
        assert_eq!(
            schema_ty("list:tuple:ref:troops,number_raw,flags:pmf_"),
            Some(Ty::List(
                Box::new(Ty::Tuple(vec![
                    Ty::Obj("troop".to_owned()),
                    Ty::Num(Scale::Raw),
                    Ty::Num(Scale::Raw),
                ])),
                None
            ))
        );
        assert_eq!(schema_ty("list:text"), Some(Ty::List(Box::new(Ty::Text), None)));
        // A tuple inside a tuple and a one-element tuple have no schema meaning yet.
        assert_eq!(schema_ty("tuple:text,tuple:text,number_raw"), None);
        assert_eq!(schema_ty("tuple:text"), None);
        // Deep `list:` nesting is refused, not recursed into forever.
        let deep = format!("{}text", "list:".repeat(SCHEMA_TY_MAX_DEPTH + 2));
        assert_eq!(schema_ty(&deep), None);
    }

    #[test]
    fn schema_ty_covers_every_record_schema_word() {
        // SAL-C14 pin: every `ty` word in `kit-meta/records/*.toml` (fields and bits parts)
        // parses in this vocabulary, and the I5 fields named in ROADMAP I5 carry their
        // typed words. A schema word added without a mapping here fails this test.
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../kit-meta/records");
        let mut words: Vec<String> = Vec::new();
        let read = |table: &str, field: &str| -> String {
            let text = std::fs::read_to_string(dir.join(table))
                .unwrap_or_else(|e| panic!("{table} reads: {e}"))
                .lines()
                .filter(|line| !line.starts_with("called = "))
                .collect::<Vec<_>>()
                .join("\n");
            let key = format!("name = \"{field}\"\nty = \"");
            let start = text
                .find(&key)
                .unwrap_or_else(|| panic!("{table} field `{field}` has a ty word"))
                + key.len();
            text[start..].split('"').next().expect("ty word").to_owned()
        };
        for entry in std::fs::read_dir(&dir).expect("records dir reads").flatten() {
            if entry.path().extension().is_some_and(|ext| ext == "toml") {
                let text = std::fs::read_to_string(entry.path()).expect("schema reads");
                for line in text.lines() {
                    if let Some(rest) = line.trim().strip_prefix("ty = \"") {
                        words.push(rest.split('"').next().expect("ty word").to_owned());
                    }
                }
            }
        }
        assert!(!words.is_empty(), "the record schemas name ty words");
        for word in &words {
            assert!(schema_ty(word).is_some(), "schema word `{word}` has no Ty mapping");
        }
        assert_eq!(read("factions.toml", "relations"), "list:tuple:text,number_milli");
        assert_eq!(read("factions.toml", "coherence"), "number_milli");
        assert_eq!(read("scenes.toml", "terrain_code"), "text");
        assert_eq!(read("scenes.toml", "min_position"), "tuple:number_milli,number_milli");
        assert_eq!(read("parties.toml", "initial_coordinates"), "tuple:number_milli,number_milli");
        assert_eq!(
            read("parties.toml", "stacks"),
            "list:tuple:ref:troops,number_raw,flags:pmf_"
        );
        assert_eq!(read("mission_templates.toml", "mission_type"), "number_raw");
        assert_eq!(read("strings.toml", "field_2"), "text");
        // Operation blocks and id fields stay declared `raw` (no kit type fits them yet).
        assert_eq!(read("scripts.toml", "operation_block"), "raw");
        assert_eq!(read("triggers.toml", "conditions_block"), "raw");
        // Spawn records are fixed-shape (entry, three flag words, count,
        // equipment refs) since the 2026-12-13 I5 round.
        assert_eq!(
            read("mission_templates.toml", "spawn_records"),
            "list:tuple:number_raw,number_raw,number_raw,number_raw,number_raw,list:ref:items"
        );
    }
}
