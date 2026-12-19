//! `textDocument/inlayHint` for `uw lsp` (ROADMAP L10): inferred types, fixed-point/time
//! units and kit parameter names shown inline in the editor.
//!
//! Everything here is read from the compiler's own data, never from a hand-maintained list:
//! - expression types come from `uw_core::check::check_file` (`Types`: every expression the
//!   checker walked, keyed by [`uw_core::ast::ExprId`] with its source span and [`Ty`]);
//! - duration clock units come from `uw_core::ast::TimeUnit::clock` and the lowering rule in
//!   `crates/uw_core/src/lower/expr.rs` (mission time is valued in seconds, game time in hours);
//! - kit parameter names and arities come from `uw_core::lower::CoreData::builtin().properties`
//!   (the same `kit-meta/core/properties.toml` + `kit-meta/easy/ops.json` vocabulary lowering
//!   resolves calls against, including the `player.*` aspect paths);
//! - parameter scales/units come from the generated `kit-meta/easy/scales.toml` rows
//!   (`milli` → ×1000 fixed point, `time_ms` → ms, `time_100ms` → 1/100 s, `time_hours` →
//!   hours; `raw` stays whole and carries no unit label);
//! - project function signatures come from the parsed file's `fn`/`event` items plus the
//!   server's project-wide [`super::signatures::ProjectIndex`] for imported modules, legacy
//!   `feature.fn(…)` calls and UFCS methods in other project files; standard library signatures
//!   come from `lsp::catalog::std_modules` (embedded `std/*.uw` sources).
//!
//! An unknown type or an unresolved/ambiguous callee stays silent: a hint is never guessed.
//! Positions are clamped to the document, range filtering happens after the cached full-document
//! computation, and no `inlayHint/resolve` is needed (`resolveProvider: false`).
//!
//! Configuration (`initializationOptions`, `workspace/didChangeConfiguration`, and the pull
//! model `workspace/configuration` when the client advertises `capabilities.workspace.configuration`):
//! the settings tree may hold `inlayHints` (or `inlay_hints`) as a boolean (`false` disables
//! all hints) or an object `{ "enabled": bool, "types": bool, "parameters": bool,
//! "units": bool }` (all default `true`); `inlayHints` may also sit under `"uw"` or use flat
//! dotted keys such as `"uw.inlayHints.enabled"`. A pulled section result may be the settings
//! tree, a direct inlay object or a boolean; `null`/empty sections carry no settings. When the
//! client advertises `workspace.inlayHint.refreshSupport`, recognized configuration updates make
//! the server send `workspace/inlayHint/refresh`.
//!
//! VS Code (`vscode-languageclient`): pass `initializationOptions: { inlayHints: { enabled:
//! true, types: true, parameters: true, units: true } }` (or configure a `uw` section and
//! send `workspace/didChangeConfiguration` with `settings: { uw: { inlayHints: { ... } } }`).
//! Zed (`settings.json`): `"lsp": { "uw": { "initialization_options": { "inlayHints": {
//! "enabled": true } } } }` (or omit it for the defaults; toggle at runtime with
//! `workspace/didChangeConfiguration`).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use serde_json::{Value, json};

use super::catalog;
use super::signatures::{self, FnSig, ProjectIndex, required_count};
use uw_core::ast::{
    Block, Call, Clock, Expr, Ident, Item, MsArg, RecordHandler, ScreenOn, Stmt, TextPart, TimeUnit,
    Wait,
};
use uw_core::ty::{Scale, Ty};

/// LSP `InlayHintKind`: 1 = Type, 2 = Parameter.
const KIND_TYPE: u8 = 1;
const KIND_PARAMETER: u8 = 2;

/// Which inlay hints the editor asked for (all enabled by default).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct InlayConfig {
    pub enabled: bool,
    pub types: bool,
    pub parameters: bool,
    pub units: bool,
}

impl Default for InlayConfig {
    fn default() -> Self {
        Self { enabled: true, types: true, parameters: true, units: true }
    }
}

fn as_bool(value: &Value) -> Option<bool> {
    match value {
        Value::Bool(flag) => Some(*flag),
        Value::String(text) => match text.trim().to_ascii_lowercase().as_str() {
            "true" | "on" | "yes" | "1" => Some(true),
            "false" | "off" | "no" | "0" => Some(false),
            _ => None,
        },
        _ => None,
    }
}

fn field_bool(node: &Value, names: &[&str]) -> Option<bool> {
    for name in names {
        if let Some(found) = node.get(*name).and_then(as_bool) {
            return Some(found);
        }
    }
    None
}

fn config_from_node(node: &Value) -> Option<InlayConfig> {
    if let Some(flag) = as_bool(node) {
        return Some(InlayConfig { enabled: flag, ..InlayConfig::default() });
    }
    let object = node.as_object()?;
    let mut config = InlayConfig::default();
    let mut found = false;
    if let Some(flag) = field_bool(node, &["enabled", "enable"]) {
        config.enabled = flag;
        found = true;
    }
    if let Some(flag) = field_bool(node, &["types", "typeHints", "type_hints", "type"]) {
        config.types = flag;
        found = true;
    }
    if let Some(flag) = field_bool(
        node,
        &["parameters", "parameterHints", "parameter_hints", "params", "parameter"],
    ) {
        config.parameters = flag;
        found = true;
    }
    if let Some(flag) = field_bool(node, &["units", "unitHints", "unit_hints"]) {
        config.units = flag;
        found = true;
    }
    if !found {
        // An object that names only unrelated settings is not an inlay configuration; an empty
        // `inlayHints: {}` object still means "use the defaults".
        if object.is_empty() {
            return Some(config);
        }
        return None;
    }
    Some(config)
}

fn flat_config(value: &Value) -> Option<InlayConfig> {
    let object = value.as_object()?;
    let mut config = InlayConfig::default();
    let mut found = false;
    for (key, flag) in object {
        // Lowercase and drop `_`/`-` so `uw.inlay_hints.parameter_hints` matches `uw.inlayhints.parameterhints`.
        let lower = key.trim().to_ascii_lowercase().replace(['_', '-'], "");
        let without_uw = lower.strip_prefix("uw.").unwrap_or(lower.as_str());
        let Some(field) = without_uw
            .strip_prefix("inlayhints.")
            .or_else(|| without_uw.strip_prefix("inlayhint."))
        else {
            continue;
        };
        let Some(flag) = as_bool(flag) else { continue };
        match field {
            "enabled" | "enable" => config.enabled = flag,
            "types" | "typehints" => config.types = flag,
            "parameters" | "parameterhints" | "params" | "parameter" => config.parameters = flag,
            "units" | "unithints" => config.units = flag,
            _ => continue,
        }
        found = true;
    }
    found.then_some(config)
}

/// Reads one `workspace/configuration` result item: an inlay settings tree (`{ "inlayHints": … }`,
/// `{ "uw": { "inlayHints": … } }`), a direct inlay object (`{ "enabled": false, "types": true }`)
/// or a boolean (`false` disables all hints). `null`, empty objects and unrelated objects carry
/// no inlay configuration and return `None`.
pub(super) fn config_from_section(value: &Value) -> Option<InlayConfig> {
    if value.is_null() {
        return None;
    }
    if let Some(flag) = as_bool(value) {
        return Some(InlayConfig { enabled: flag, ..InlayConfig::default() });
    }
    let object = value.as_object()?;
    if object.is_empty() {
        return None;
    }
    config_from_settings(value).or_else(|| config_from_node(value))
}

/// Reads an inlay-hint configuration from an `initializationOptions` or
/// `workspace/didChangeConfiguration` settings tree. Returns `None` when the tree carries no
/// inlay-hint settings at all (the caller then keeps the previous/default configuration).
pub(super) fn config_from_settings(settings: &Value) -> Option<InlayConfig> {
    if settings.is_null() {
        return None;
    }
    for key in [
        "inlayHints",
        "inlay_hints",
        "inlayHint",
        "inlay_hint",
        "uw.inlayHints",
        "uw.inlay_hints",
    ] {
        if let Some(node) = settings.get(key)
            && let Some(config) = config_from_node(node)
        {
            return Some(config);
        }
    }
    if let Some(uw) = settings.get("uw") {
        for key in ["inlayHints", "inlay_hints", "inlayHint", "inlay_hint"] {
            if let Some(node) = uw.get(key)
                && let Some(config) = config_from_node(node)
            {
                return Some(config);
            }
        }
        // `uw` itself may be the inlay object in a section-less settings map.
        if let Some(config) = config_from_node(uw)
            && uw.get("inlayHints").is_none()
            && uw.get("inlay_hints").is_none()
        {
            // Only when `uw` holds one of the inlay keys directly.
            if field_bool(uw, &["enabled", "types", "parameters", "units"]).is_some() {
                return Some(config);
            }
        }
    }
    flat_config(settings)
}

/// One computed inlay hint, already positioned in 0-based LSP coordinates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct InlayHint {
    pub line: u32,
    pub character: u32,
    pub label: String,
    /// 1 = Type, 2 = Parameter.
    pub kind: u8,
    pub padding_left: bool,
    pub padding_right: bool,
    pub tooltip: Option<String>,
}

impl InlayHint {
    pub(super) fn to_json(&self) -> Value {
        let mut value = json!({
            "position": { "line": self.line, "character": self.character },
            "label": self.label,
            "kind": self.kind,
        });
        if self.padding_left {
            value["paddingLeft"] = Value::Bool(true);
        }
        if self.padding_right {
            value["paddingRight"] = Value::Bool(true);
        }
        if let Some(tooltip) = &self.tooltip
            && !tooltip.is_empty()
        {
            value["tooltip"] = json!({ "kind": "markdown", "value": tooltip });
        }
        value
    }
}

/// Full-document hint cache entry kept by the server, keyed to a content hash and the
/// configuration that produced it. `didChange` also drops the entry eagerly.
#[derive(Debug, Clone)]
pub(super) struct CachedHints {
    pub hash: u64,
    pub config: InlayConfig,
    /// Revision of the server's project-wide signature cache that produced these hints.
    pub project_rev: u64,
    pub hints: Vec<InlayHint>,
}

/// Fast content fingerprint for the inlay-hint cache (the document text is hashed once per
/// request; the cache also drops entries eagerly on open/change/save/close and config changes).
pub(super) fn content_hash(text: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut hasher);
    text.len().hash(&mut hasher);
    hasher.finish()
}

/// Filters cached hints to a client `range` (inclusive position bounds) and converts them to
/// LSP JSON. A missing or malformed range means the whole document.
pub(super) fn hints_json(hints: &[InlayHint], range: Option<&Value>) -> Vec<Value> {
    let bounds = range.and_then(|range| {
        let sl = range.pointer("/start/line")?.as_u64()? as u32;
        let sc = range.pointer("/start/character")?.as_u64()? as u32;
        let el = range.pointer("/end/line")?.as_u64()? as u32;
        let ec = range.pointer("/end/character")?.as_u64()? as u32;
        let start = (sl, sc);
        let end = (el, ec);
        Some(if start <= end { (start, end) } else { (end, start) })
    });
    hints
        .iter()
        .filter(|hint| match bounds {
            Some((start, end)) => {
                let position = (hint.line, hint.character);
                position >= start && position <= end
            }
            None => true,
        })
        .map(InlayHint::to_json)
        .collect()
}

// ---------------------------------------------------------------------------------------------
// Kit scales (`kit-meta/easy/scales.toml`)
// ---------------------------------------------------------------------------------------------

const SCALES_TOML: &str = include_str!("../../../../kit-meta/easy/scales.toml");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ScaleWord {
    Raw,
    Milli,
    TimeMs,
    Time100Ms,
    TimeHours,
}

impl ScaleWord {
    fn parse(word: &str) -> Option<Self> {
        match word {
            "raw" => Some(Self::Raw),
            "milli" => Some(Self::Milli),
            "time_ms" => Some(Self::TimeMs),
            "time_100ms" => Some(Self::Time100Ms),
            "time_hours" => Some(Self::TimeHours),
            _ => None,
        }
    }

    fn word(self) -> &'static str {
        match self {
            Self::Raw => "raw",
            Self::Milli => "milli",
            Self::TimeMs => "time_ms",
            Self::Time100Ms => "time_100ms",
            Self::TimeHours => "time_hours",
        }
    }

    /// The short unit shown in a hint label (none for whole `raw` numbers).
    fn label(self) -> Option<&'static str> {
        match self {
            Self::Raw => None,
            Self::Milli => Some("×1000"),
            Self::TimeMs => Some("ms"),
            Self::Time100Ms => Some("1/100 s"),
            Self::TimeHours => Some("hours"),
        }
    }

    fn describe(self) -> &'static str {
        match self {
            Self::Raw => "whole units",
            Self::Milli => "×1000 fixed point (thousandths)",
            Self::TimeMs => "milliseconds (1/1000 s)",
            Self::Time100Ms => "1/100 seconds",
            Self::TimeHours => "hours",
        }
    }
}

#[derive(Debug, Default)]
struct KitScales {
    /// Operation (native or easy name) → normalized parameter name → scale word. Ambiguous or
    /// malformed rows are absent, never guessed.
    ops: BTreeMap<String, BTreeMap<String, Option<ScaleWord>>>,
}

fn unquote_toml(value: &str) -> Option<String> {
    let value = value.trim();
    let inner = value.strip_prefix('"')?.strip_suffix('"')?;
    Some(inner.replace("\\\"", "\"").replace("\\\\", "\\"))
}

fn base_param_name(raw: &str) -> String {
    raw.chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '_' {
                ch
            } else {
                '_'
            }
        })
        .collect()
}

/// Mirrors `crates/uw_core/src/lower/kit.rs`'s `clean_params`: parameter names become
/// identifiers (`duration-in-1/1000-seconds` → `duration_in_1_1000_seconds`; repeated names get
/// `__dup1`, `__dup2`), so `scales.toml` rows line up with the property patterns' placeholders.
fn normalized_params(raw: &[String]) -> Vec<String> {
    let bases: Vec<String> = raw.iter().map(|name| base_param_name(name)).collect();
    let mut out = Vec::with_capacity(bases.len());
    for (index, base) in bases.iter().enumerate() {
        let total = bases.iter().filter(|other| *other == base).count();
        if total <= 1 {
            out.push(base.clone());
        } else {
            let ord = bases[..=index].iter().filter(|other| *other == base).count();
            out.push(format!("{base}__dup{ord}"));
        }
    }
    out
}

fn parse_scales() -> KitScales {
    let mut rows: Vec<(String, String, String, ScaleWord)> = Vec::new();
    let mut native = String::new();
    let mut easy = String::new();
    let mut param = String::new();
    let mut scale: Option<ScaleWord> = None;
    let mut flush = |native: &mut String, easy: &mut String, param: &mut String, scale: &mut Option<ScaleWord>| {
        if !native.is_empty() && !easy.is_empty() && !param.is_empty()
            && let Some(word) = scale.take()
        {
            rows.push((native.clone(), easy.clone(), param.clone(), word));
        }
        native.clear();
        easy.clear();
        param.clear();
        *scale = None;
    };
    for line in SCALES_TOML.lines() {
        let line = line.trim();
        if line.starts_with('#') || line.is_empty() {
            continue;
        }
        if line == "[[scale]]" {
            flush(&mut native, &mut easy, &mut param, &mut scale);
            continue;
        }
        let Some((key, value)) = line.split_once('=') else { continue };
        let key = key.trim();
        let Some(value) = unquote_toml(value) else { continue };
        match key {
            "native" => native = value,
            "easy" => easy = value,
            "param" => param = value,
            "scale" => scale = ScaleWord::parse(&value),
            _ => {}
        }
    }
    flush(&mut native, &mut easy, &mut param, &mut scale);

    // Group in file order per operation key, then normalize names with the same duplicate rule.
    let mut grouped: BTreeMap<String, Vec<(String, ScaleWord)>> = BTreeMap::new();
    for (native, easy, param, word) in rows {
        grouped.entry(native.clone()).or_default().push((param.clone(), word));
        if easy != native {
            grouped.entry(easy).or_default().push((param, word));
        }
    }
    let mut ops = BTreeMap::new();
    for (op, entries) in grouped {
        let raw: Vec<String> = entries.iter().map(|(param, _)| param.clone()).collect();
        let norm = normalized_params(&raw);
        let mut map: BTreeMap<String, Option<ScaleWord>> = BTreeMap::new();
        for (name, (_, word)) in norm.into_iter().zip(entries) {
            map.entry(name)
                .and_modify(|existing| {
                    if *existing != Some(word) {
                        *existing = None;
                    }
                })
                .or_insert(Some(word));
        }
        ops.insert(op, map);
    }
    KitScales { ops }
}

fn kit_scales() -> &'static KitScales {
    static SCALES: OnceLock<KitScales> = OnceLock::new();
    SCALES.get_or_init(parse_scales)
}

impl KitScales {
    /// The single scale fixing `param` for the relevant steps of a property; conflicting or
    /// missing rows mean no unit label (silent, never a guess).
    fn param_scale(&self, ops: &[String], param: &str) -> Option<ScaleWord> {
        let mut found: Option<ScaleWord> = None;
        let mut saw_row = false;
        for op in ops {
            let Some(scale) = self.ops.get(op).and_then(|params| params.get(param).copied().flatten()) else {
                continue;
            };
            saw_row = true;
            match found {
                Some(prev) if prev != scale => return None,
                _ => found = Some(scale),
            }
        }
        if saw_row { found } else { None }
    }

    /// The scale of a getter/function's written-back destination slot, by easy (dotted) or native
    /// (underscored) operation name. Only used for time units (`time_ms`, `time_100ms`,
    /// `time_hours`) on top of the checker's result type; conflicting rows stay silent.
    fn result_scale(&self, dotted: &str, underscored: &str) -> Option<ScaleWord> {
        let lookup = |op: &str| -> Option<ScaleWord> {
            let params = self.ops.get(op)?;
            for slot in ["destination", "destination_fixed_point"] {
                if let Some(Some(scale)) = params.get(slot) {
                    return Some(*scale);
                }
            }
            None
        };
        match (lookup(dotted), lookup(underscored)) {
            (Some(a), Some(b)) if a != b => None,
            (Some(a), _) => Some(a),
            (None, found) => found,
        }
    }
}

/// The dotted and underscored operation names of a kit path or call (`player.ping`,
/// `store_current_hours`), excluding `.length` (a language count, never a kit operation).
fn expr_op_names(expr: &Expr) -> Option<(String, String)> {
    let parts: Vec<&str> = match expr {
        Expr::Path(path) => path.parts.iter().map(|part| part.text.as_str()).collect(),
        Expr::Call(call) => call.callee.parts.iter().map(|part| part.text.as_str()).collect(),
        _ => return None,
    };
    if parts.len() < 2 || parts.last() == Some(&"length") {
        return None;
    }
    Some((parts.join("."), parts.join("_")))
}

// ---------------------------------------------------------------------------------------------
// Kit property vocabulary (`CoreData::builtin().properties`)
// ---------------------------------------------------------------------------------------------

#[derive(Debug)]
struct PropEntry {
    /// The full pattern as the compiler prints it (`troop.add_gold({value})`).
    pattern: String,
    name: String,
    prefix: Vec<String>,
    /// Normalized placeholder names, in written order.
    params: Vec<String>,
    /// Every step this property entry stands for: the native operation plus its argument
    /// template (`{dest}`, `{object}`, `{param}`, literals).
    steps: Vec<(String, Vec<String>)>,
}

impl PropEntry {
    /// The native operations of the steps that actually carry `{param}`; a helper step such as
    /// `set_fixed_point_multiplier` is not the operation a written argument belongs to.
    fn step_ops_for(&self, param: &str) -> Vec<String> {
        let mut ops = Vec::new();
        for (op, args) in &self.steps {
            let carries = args.iter().any(|arg| {
                let inner = arg.trim_matches(|c| c == '{' || c == '}').trim();
                inner == param
            });
            if carries && !ops.contains(op) {
                ops.push(op.clone());
            }
        }
        if ops.is_empty() {
            for (op, _) in &self.steps {
                if !ops.contains(op) {
                    ops.push(op.clone());
                }
            }
        }
        ops
    }

    fn all_step_ops(&self) -> Vec<String> {
        let mut ops = Vec::new();
        for (op, _) in &self.steps {
            if !ops.contains(op) {
                ops.push(op.clone());
            }
        }
        ops
    }
}

#[derive(Debug, Default)]
struct KitWords {
    entries: Vec<PropEntry>,
}

fn parse_property_path(pattern: &str) -> Option<(String, Vec<String>, Vec<String>)> {
    let mut parts: Vec<&str> = pattern.split('.').collect();
    let last = parts.pop()?;
    let name = last.split('(').next()?.trim().to_owned();
    if name.is_empty() {
        return None;
    }
    let mut params = Vec::new();
    if let Some(open) = last.find('(') {
        let inner = last[open + 1..].trim_end_matches(')').trim();
        if !inner.is_empty() {
            for param in inner.split(',') {
                let clean = param.trim().trim_matches(|c| c == '{' || c == '}').trim();
                if !clean.is_empty() {
                    params.push(clean.to_owned());
                }
            }
        }
    }
    Some((name, parts.into_iter().map(str::to_owned).collect(), params))
}

fn kit_words() -> &'static KitWords {
    static WORDS: OnceLock<KitWords> = OnceLock::new();
    WORDS.get_or_init(|| {
        let mut entries = Vec::new();
        let Ok(data) = uw_core::lower::CoreData::builtin() else {
            return KitWords::default();
        };
        for prop in &data.properties {
            let Some((name, prefix, params)) = parse_property_path(&prop.path) else { continue };
            let mut steps: Vec<(String, Vec<String>)> = Vec::new();
            for list in [&prop.get, &prop.set, &prop.run, &prop.cond] {
                for step in list {
                    if !steps.iter().any(|(op, args)| *op == step.op && *args == step.args) {
                        steps.push((step.op.clone(), step.args.clone()));
                    }
                }
            }
            entries.push(PropEntry {
                pattern: prop.path.clone(),
                name,
                prefix,
                params,
                steps,
            });
        }
        KitWords { entries }
    })
}

/// Direct pattern match against an object path (`game.rest` → prefix `game`; `a07.hit` with
/// `a07: ui` → prefix `ui`; record paths such as `scene.town_6_center` and `troop.player`
/// match a single subject prefix, the same record-reference rule lowering applies).
fn layout_match(prefix: &[String], object: &[String]) -> bool {
    if prefix.is_empty() {
        return object.is_empty();
    }
    if prefix == object {
        return true;
    }
    if object.len() > prefix.len() && &object[object.len() - prefix.len()..] == prefix {
        return true;
    }
    // A kit record path (`scene.town_6_center`, `troop.player`) is an object of its kind.
    prefix.len() == 1 && object.len() == 2 && object[0] == prefix[0]
}

// ---------------------------------------------------------------------------------------------
// Duration clock units (lowering's value semantics)
// ---------------------------------------------------------------------------------------------

/// The unit the lowering values a written duration in: mission time (seconds/minutes) is
/// lowered to seconds, game time (hours/days/weeks) to hours (`lower/expr.rs`).
fn duration_clock(expr: &Expr) -> Option<(&'static str, &'static str)> {
    match expr {
        Expr::Duration { unit, .. } => Some(match unit.clock() {
            Clock::Mission => ("seconds", "mission clock"),
            Clock::Game => ("hours", "game clock"),
        }),
        Expr::Unary { neg: true, not: false, expr, .. } => duration_clock(expr),
        _ => None,
    }
}

/// Time-unit words of a duration literal, for the parameter hint tooltip (kept from the AST's
/// own `TimeUnit` so `2 minutes` stays minutes even though its value is lowered to seconds).
fn duration_literal_unit(expr: &Expr) -> Option<&'static str> {
    match expr {
        Expr::Duration { unit, .. } => Some(match unit {
            TimeUnit::Second => "seconds",
            TimeUnit::Minute => "minutes",
            TimeUnit::Hour => "hours",
            TimeUnit::Day => "days",
            TimeUnit::Week => "weeks",
        }),
        Expr::Unary { neg: true, not: false, expr, .. } => duration_literal_unit(expr),
        _ => None,
    }
}

// ---------------------------------------------------------------------------------------------
// Type formatting
// ---------------------------------------------------------------------------------------------

fn format_ty(ty: &Ty, include_units: bool) -> Option<String> {
    match ty {
        Ty::Num(Scale::Raw) => Some("number".to_owned()),
        Ty::Num(Scale::Milli) => Some(if include_units { "number ×1000".to_owned() } else { "number".to_owned() }),
        Ty::Bool => Some("bool".to_owned()),
        Ty::Text => Some("text".to_owned()),
        Ty::Pos => Some("pos".to_owned()),
        Ty::Obj(kind) => Some(kind.clone()),
        Ty::Asset(kind) => Some(kind.clone()),
        Ty::Class(name) => Some(name.clone()),
        Ty::Tuple(items) => {
            let mut parts = Vec::with_capacity(items.len());
            for item in items {
                parts.push(format_ty(item, include_units)?);
            }
            Some(format!("({})", parts.join(", ")))
        }
        Ty::List(elem, capacity) => {
            let elem = format_ty(elem, include_units)?;
            Some(match capacity {
                Some(size) => format!("list[{size}] of {elem}"),
                None => format!("list of {elem}"),
            })
        }
        Ty::Fn { params, ret } => {
            let mut parts = Vec::with_capacity(params.len());
            for param in params {
                parts.push(format_ty(param, include_units)?);
            }
            let ret = format_ty(ret, include_units)?;
            Some(format!("fn({}) -> {ret}", parts.join(", ")))
        }
        Ty::Unit => Some("unit".to_owned()),
        Ty::Unknown => None,
        other => {
            let name = other.name();
            (name != "unknown").then_some(name)
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Resolution helpers
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
struct ParamHint {
    name: String,
    unit: Option<ScaleWord>,
    owner: String,
}

fn parse_std_param(param: &str) -> (String, bool) {
    let mut text = param.trim();
    let mut has_default = false;
    if let Some((before, _)) = text.split_once('=') {
        text = before.trim();
        has_default = true;
    }
    let name = text.split(':').next().unwrap_or(text).trim().to_owned();
    (name, has_default)
}

// ---------------------------------------------------------------------------------------------
// AST walker
// ---------------------------------------------------------------------------------------------

struct Walker<'a> {
    text: &'a str,
    /// Byte offset of every line start (`0` plus each byte after a `\n`), for O(log n) positions.
    line_starts: Vec<usize>,
    types: &'a BTreeMap<(usize, usize), Ty>,
    config: InlayConfig,
    feature: String,
    /// Project-wide signatures of the enclosing workspace project, when the document belongs to one.
    project: Option<&'a ProjectIndex>,
    fns: BTreeMap<String, FnSig>,
    events: BTreeMap<String, FnSig>,
    imports: BTreeMap<String, String>,
    /// Classes declared in this file (their methods are the `Class__method` functions).
    classes: BTreeSet<String>,
    scopes: Vec<BTreeMap<String, Option<String>>>,
    hints: Vec<InlayHint>,
}

impl<'a> Walker<'a> {
    fn new(
        text: &'a str,
        types: &'a BTreeMap<(usize, usize), Ty>,
        config: InlayConfig,
        file: &uw_core::ast::File,
        project: Option<&'a ProjectIndex>,
    ) -> Self {
        let extracted = signatures::file_sigs(file, &file.feature);
        let classes: BTreeSet<String> = extracted.classes.iter().cloned().collect();
        let mut base_scope: BTreeMap<String, Option<String>> = BTreeMap::new();
        for item in &file.items {
            if let Item::Var(decl) = item
                && decl.kind.is_none()
            {
                let kind = decl.ty.as_ref().map(|ty| ty.name.text.clone()).or_else(|| {
                    if let Some(Expr::Call(call)) = &decl.init
                        && call.callee.parts.len() == 1
                    {
                        let word = &call.callee.parts[0].text;
                        let is_class = classes.contains(word) || project.is_some_and(|index| index.has_class(word));
                        if is_class && !extracted.fns.contains_key(word) {
                            return Some(word.clone());
                        }
                    }
                    None
                });
                base_scope.insert(decl.name.text.clone(), kind);
            }
        }
        let mut line_starts = vec![0usize];
        for (index, byte) in text.bytes().enumerate() {
            if byte == b'\n' {
                line_starts.push(index + 1);
            }
        }
        Self {
            text,
            line_starts,
            types,
            config,
            feature: file.feature.clone(),
            project,
            fns: extracted.fns,
            events: extracted.events,
            imports: extracted.imports,
            classes,
            scopes: vec![base_scope],
            hints: Vec::new(),
        }
    }

    fn is_class(&self, name: &str) -> bool {
        self.classes.contains(name) || self.project.is_some_and(|index| index.has_class(name))
    }

    /// The class kind of a `let c = Class(…)` construction, when `Class` names a class rather than
    /// a function of the same name.
    fn new_class_kind(&self, value: &Expr) -> Option<String> {
        if let Expr::Call(call) = value
            && call.callee.parts.len() == 1
        {
            let word = &call.callee.parts[0].text;
            if self.is_class(word) && !self.fns.contains_key(word) {
                return Some(word.clone());
            }
        }
        None
    }

    fn push_scope(&mut self) {
        self.scopes.push(BTreeMap::new());
    }

    fn pop_scope(&mut self) {
        self.scopes.pop();
    }

    fn bind(&mut self, name: &str, kind: Option<String>) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name.to_owned(), kind);
        }
    }

    fn is_bound(&self, name: &str) -> bool {
        self.scopes.iter().rev().any(|scope| scope.contains_key(name))
    }

    fn lookup_kind(&self, name: &str) -> Option<&str> {
        for scope in self.scopes.iter().rev() {
            if let Some(kind) = scope.get(name) {
                return kind.as_deref();
            }
        }
        None
    }

    /// Byte offset → clamped 0-based LSP position (character columns, the same convention the
    /// rest of `uw lsp` uses). Uses the precomputed line table: O(log n) per hint.
    fn position_of(&self, offset: usize) -> (u32, u32) {
        let offset = offset.min(self.text.len());
        let line_index = self.line_starts.partition_point(|&start| start <= offset).saturating_sub(1);
        let line_start = self.line_starts.get(line_index).copied().unwrap_or(0);
        let line_end = self
            .line_starts
            .get(line_index + 1)
            .map(|next| next.saturating_sub(1))
            .unwrap_or(self.text.len());
        let bare_end = if line_end > line_start && self.text.as_bytes().get(line_end - 1) == Some(&b'\r') {
            line_end - 1
        } else {
            line_end
        };
        let clamped = offset.clamp(line_start, bare_end.max(line_start));
        let character = self.text[line_start..clamped].chars().count() as u32;
        (line_index as u32, character)
    }

    fn push_hint(
        &mut self,
        offset: usize,
        label: String,
        kind: u8,
        padding_left: bool,
        padding_right: bool,
        tooltip: Option<String>,
    ) {
        let (line, character) = self.position_of(offset);
        self.hints.push(InlayHint {
            line,
            character,
            label,
            kind,
            padding_left,
            padding_right,
            tooltip,
        });
    }

    fn type_hint(&mut self, name: &Ident, value: &Expr) {
        if !self.config.types {
            return;
        }
        let span = value.span();
        let Some(ty) = self.types.get(&(span.start, span.end)) else { return };
        let Some(ty_text) = format_ty(ty, self.config.units) else { return };
        let clock = duration_clock(value);
        let result_scale = if clock.is_none() && self.config.units && matches!(ty, Ty::Num(_)) {
            expr_op_names(value)
                .and_then(|(dotted, underscored)| kit_scales().result_scale(&dotted, &underscored))
                .filter(|scale| matches!(scale, ScaleWord::TimeMs | ScaleWord::Time100Ms | ScaleWord::TimeHours))
        } else {
            None
        };
        let label = match (self.config.units, clock, result_scale.and_then(ScaleWord::label)) {
            (true, Some((unit, _)), _) => format!(": {ty_text} ({unit})"),
            (true, None, Some(unit)) => format!(": {ty_text} ({unit})"),
            _ => format!(": {ty_text}"),
        };
        let mut tooltip = format!("Inferred type: `{ty_text}`");
        if matches!(ty, Ty::Num(Scale::Milli)) && self.config.units {
            tooltip.push_str(" — ×1000 fixed point (thousandths)");
        }
        if let Some((unit, clock_desc)) = clock
            && self.config.units
        {
            let literal = duration_literal_unit(value).unwrap_or(unit);
            tooltip.push_str(&format!(
                "; a duration valued in {unit} on the {clock_desc} (written `{literal}`)"
            ));
        }
        if let Some(scale) = result_scale {
            tooltip.push_str(&format!(" — kit result scale `{}` ({})", scale.word(), scale.describe()));
        }
        self.push_hint(name.span.end, label, KIND_TYPE, false, false, Some(tooltip));
    }

    fn walk_block(&mut self, block: &Block) {
        self.push_scope();
        for stmt in block {
            self.walk_stmt(stmt);
        }
        self.pop_scope();
    }

    fn iterate_kind(&self, iter: &Expr) -> Option<String> {
        let kind = match iter {
            Expr::Path(path) if path.parts.len() == 1 => {
                let word = &path.parts[0].text;
                if self.is_bound(word) {
                    None
                } else {
                    Some(word.clone())
                }
            }
            Expr::Call(call) if call.callee.parts.len() == 1 => Some(call.callee.parts[0].text.clone()),
            _ => None,
        }?;
        kind.contains(char::is_alphabetic).then_some(kind)
    }

    fn walk_stmt(&mut self, stmt: &Stmt) {
        match stmt {
            Stmt::Let { name, value, .. } => {
                self.type_hint(name, value);
                let class_kind = self.new_class_kind(value);
                self.walk_expr(value);
                self.bind(&name.text, class_kind);
            }
            Stmt::LetTuple { names, value, .. } => {
                if self.config.types
                    && let Some(Ty::Tuple(items)) =
                        self.types.get(&(value.span().start, value.span().end))
                    && items.len() == names.len()
                {
                    for (name, item) in names.iter().zip(items.iter()) {
                        if let Some(ty_text) = format_ty(item, self.config.units) {
                            let tooltip = format!("Inferred type: `{ty_text}`");
                            let label = format!(": {ty_text}");
                            self.push_hint(name.span.end, label, KIND_TYPE, false, false, Some(tooltip));
                        }
                    }
                }
                self.walk_expr(value);
                for name in names {
                    self.bind(&name.text, None);
                }
            }
            Stmt::LetList { name, ty, init, .. } => {
                if let Some(size) = &ty.size {
                    self.walk_expr(size);
                }
                if let Some(init) = init {
                    self.walk_expr(init);
                }
                self.bind(&name.text, None);
            }
            Stmt::Assign { value, .. } => self.walk_expr(value),
            Stmt::SetIndex { index, value, .. } => {
                self.walk_expr(index);
                self.walk_expr(value);
            }
            Stmt::Call(call) => self.walk_call(call),
            Stmt::If { cond, then, otherwise, .. } => {
                self.walk_expr(cond);
                self.walk_block(then);
                if let Some(otherwise) = otherwise {
                    self.walk_block(otherwise);
                }
            }
            Stmt::For { var, iter, filter, body, .. } => {
                self.walk_expr(iter);
                let kind = self.iterate_kind(iter);
                self.push_scope();
                self.bind(&var.text, kind);
                if let Some(filter) = filter {
                    self.walk_expr(filter);
                }
                self.walk_block(body);
                self.pop_scope();
            }
            Stmt::While { cond, max, body, .. } => {
                self.walk_expr(cond);
                if let Some(max) = max {
                    self.walk_expr(max);
                }
                self.walk_block(body);
            }
            Stmt::Return { value, .. } => {
                if let Some(value) = value {
                    self.walk_expr(value);
                }
            }
            Stmt::After { delay, body, .. } => {
                self.walk_expr(delay);
                self.walk_block(body);
            }
            Stmt::Wait { what, .. } => match what {
                Wait::Time(expr) | Wait::Until(expr) => self.walk_expr(expr),
                Wait::On { call, when } => {
                    self.walk_call(call);
                    if let Some(when) = when {
                        self.walk_expr(when);
                    }
                }
            },
            Stmt::Start { call, .. } | Stmt::Emit { call, .. } => self.walk_call(call),
            Stmt::Ms { ops, .. } => {
                for op in ops {
                    for arg in &op.args {
                        if let MsArg::Expr(expr) = arg {
                            self.walk_expr(expr);
                        }
                    }
                }
            }
            Stmt::Require { cond, .. } => self.walk_expr(cond),
            Stmt::Attempt { arms, .. } => {
                for arm in arms {
                    self.walk_block(arm);
                }
            }
            Stmt::Break { .. } | Stmt::Continue { .. } | Stmt::Cancel { .. } => {}
        }
    }

    fn walk_expr(&mut self, expr: &Expr) {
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
                    if let TextPart::Expr(inner) = part {
                        self.walk_expr(inner);
                    }
                }
            }
            Expr::Tuple { items, .. } => {
                for item in items {
                    self.walk_expr(item);
                }
            }
            Expr::Record { fields, .. } => {
                for (_, value) in fields {
                    self.walk_expr(value);
                }
            }
            Expr::Index { index, .. } => self.walk_expr(index),
            Expr::Unary { expr, .. } => self.walk_expr(expr),
            Expr::Binary { left, right, .. } => {
                self.walk_expr(left);
                self.walk_expr(right);
            }
            Expr::Aggregate { value, var, iter, filter, .. } => {
                self.walk_expr(iter);
                let kind = self.iterate_kind(iter);
                self.push_scope();
                self.bind(&var.text, kind);
                if let Some(value) = value {
                    self.walk_expr(value);
                }
                if let Some(filter) = filter {
                    self.walk_expr(filter);
                }
                self.pop_scope();
            }
            Expr::Call(call) => self.walk_call(call),
            Expr::Start { call, .. } | Expr::Wait { call, .. } => self.walk_call(call),
            Expr::After { delay, body, .. } => {
                self.walk_expr(delay);
                self.walk_block(body);
            }
        }
    }

    fn module_bound(&self, name: &str) -> bool {
        self.imports.contains_key(name) && !self.is_bound(name)
    }

    fn kit_object_match(&self, prefix: &[String], object: &[String]) -> bool {
        if layout_match(prefix, object) {
            return true;
        }
        if object.len() == 1 && self.is_bound(&object[0]) {
            if let Some(kind) = self.lookup_kind(&object[0]) {
                return layout_match(prefix, &[kind.to_owned()]);
            }
        }
        false
    }

    fn resolve_kit(&self, parts: &[String], argc: usize) -> Option<Vec<ParamHint>> {
        if parts.len() < 2 || argc == 0 {
            return None;
        }
        let words = kit_words();
        let name = parts.last()?;
        let object = &parts[..parts.len() - 1];
        let mut matched: Vec<&PropEntry> = Vec::new();
        for entry in &words.entries {
            if entry.name == *name && entry.params.len() == argc && self.kit_object_match(&entry.prefix, object) {
                matched.push(entry);
            }
        }
        // `player.<word>` resolves through the player aspects when no own `player.<word>`
        // property matched (`player.add_gold` → the troop's `troop.add_gold`).
        if matched.is_empty()
            && parts.len() == 2
            && parts[0] == "player"
            && !self.is_bound("player")
            && !self.module_bound("player")
        {
            for aspect in uw_core::lower::kit::player_aspects() {
                if aspect.path.is_empty() {
                    continue;
                }
                for entry in &words.entries {
                    if entry.name == *name && entry.params.len() == argc && layout_match(&entry.prefix, &aspect.path)
                        && !matched.iter().any(|seen| seen.pattern == entry.pattern)
                    {
                        matched.push(entry);
                    }
                }
            }
        }
        // A bound local/parameter with an unknown written kind (`let a = …`, `for a in …`) or
        // a repo-local name shadows no kit namespace: accept a unique tail signature.
        if matched.is_empty() && object.len() == 1 && self.is_bound(&object[0]) {
            let candidates: Vec<&PropEntry> = words
                .entries
                .iter()
                .filter(|entry| entry.name == *name && entry.params.len() == argc)
                .collect();
            if candidates.is_empty() {
                return None;
            }
            let first = kit_params(candidates[0])?;
            if candidates.iter().skip(1).all(|entry| kit_params(entry) == Some(first.clone())) {
                return Some(first);
            }
            return None;
        }
        if matched.is_empty() {
            return None;
        }
        let first = kit_params(matched[0])?;
        if matched.iter().skip(1).all(|entry| kit_params(entry) == Some(first.clone())) {
            Some(first)
        } else {
            None
        }
    }

    /// A call through an import binding (`alias.fn(…)`): standard-library imports use the
    /// embedded catalog; project imports look the target file up through the project index and
    /// read that file's own `fn`/`event` signature. Anything unresolved stays silent.
    fn resolve_import_call(&self, parts: &[String], argc: usize) -> Option<Vec<ParamHint>> {
        if parts.len() < 2 || self.is_bound(&parts[0]) {
            return None;
        }
        let module_path = self.imports.get(&parts[0])?;
        if module_path == "std" || module_path.starts_with("std.") {
            return self.resolve_std(parts, argc);
        }
        if parts.len() != 2 {
            return None;
        }
        let target = self.project?.file_for_module(module_path)?;
        let name = &parts[1];
        if name.starts_with('_') || target.feature == self.feature {
            return None;
        }
        if let Some(sig) = target.fns.get(name) {
            return fn_call_hints(sig, &format!("fn {}.{name}", target.feature), argc, 0);
        }
        if let Some(sig) = target.events.get(name) {
            return fn_call_hints(sig, &format!("event {}.{name}", target.feature), argc, 0);
        }
        None
    }

    /// The legacy direct `feature.fn(…)` call: the unshadowed head names a project file's real
    /// feature (lowering's `qualify` leaves a non-import head as written). Other files' private
    /// (`_`) names never resolve.
    fn resolve_project_qualified(&self, head: &str, name: &str, argc: usize) -> Option<Vec<ParamHint>> {
        if name.starts_with('_') {
            return None;
        }
        let target = self.project?.file_for_feature(head)?;
        if target.feature == self.feature {
            return None;
        }
        if let Some(sig) = target.fns.get(name) {
            return fn_call_hints(sig, &format!("fn {head}.{name}"), argc, 0);
        }
        if let Some(sig) = target.events.get(name) {
            return fn_call_hints(sig, &format!("event {head}.{name}"), argc, 0);
        }
        None
    }

    fn resolve_user(&self, parts: &[String], argc: usize) -> Option<Vec<ParamHint>> {
        if parts.len() == 1 {
            // A local variable/parameter shadows a top-level function or event of the same name.
            if self.is_bound(&parts[0]) {
                return None;
            }
            if let Some(sig) = self.fns.get(&parts[0]) {
                return fn_call_hints(sig, &format!("fn {}", parts[0]), argc, 0);
            }
            if let Some(sig) = self.events.get(&parts[0]) {
                return fn_call_hints(sig, &format!("event {}", parts[0]), argc, 0);
            }
            return None;
        }
        if parts.len() != 2 {
            return None;
        }
        let head = &parts[0];
        let name = &parts[1];
        if self.is_bound(head) {
            // A local/parameter receiver: UFCS method call on its written kind. The current
            // feature's method wins; with none here a single other feature's matching method is
            // used; several matches are ambiguous and stay silent.
            if let Some(kind) = self.lookup_kind(head).map(str::to_owned) {
                // A class method (`c.rest(2)` → `Class__rest(c, 2)`) is the compiler's first
                // resolution step, before free-function UFCS methods.
                if self.is_class(&kind) {
                    let key = format!("{kind}__{name}");
                    if let Some(sig) = self.fns.get(&key)
                        && sig.first_kind.as_deref() == Some(kind.as_str())
                    {
                        return fn_call_hints(sig, &format!("fn {kind}.{name}"), argc, 1);
                    }
                    if let Some((feature, sig)) = self.project.and_then(|index| index.class_method(&kind, name))
                        && feature != self.feature
                    {
                        return fn_call_hints(sig, &format!("fn {kind}.{name}"), argc, 1);
                    }
                }
                if let Some(sig) = self.fns.get(name)
                    && sig.first_kind.as_deref() == Some(kind.as_str())
                {
                    return fn_call_hints(sig, &format!("fn {name}"), argc, 1);
                }
                if let Some((feature, sig)) = self.project.and_then(|index| index.ufcs_method(&self.feature, name, &kind)) {
                    return fn_call_hints(sig, &format!("fn {feature}.{name}"), argc, 1);
                }
            }
            return None;
        }
        if head == &self.feature {
            if let Some(sig) = self.fns.get(name) {
                return fn_call_hints(sig, &format!("fn {name}"), argc, 0);
            }
            if let Some(sig) = self.events.get(name) {
                return fn_call_hints(sig, &format!("event {name}"), argc, 0);
            }
        }
        if self.module_bound(head) {
            return self.resolve_import_call(parts, argc);
        }
        if let Some(params) = self.resolve_project_qualified(head, name, argc) {
            return Some(params);
        }
        // UFCS on a bare kind-like receiver (`agent.heal(…)`): local-file methods first, then a
        // single project method whose first parameter is that kind.
        if let Some(sig) = self.fns.get(name)
            && sig.first_kind.as_deref() == Some(head.as_str())
        {
            return fn_call_hints(sig, &format!("fn {name}"), argc, 1);
        }
        if let Some((feature, sig)) = self.project.and_then(|index| index.ufcs_method(&self.feature, name, head)) {
            return fn_call_hints(sig, &format!("fn {feature}.{name}"), argc, 1);
        }
        None
    }

    fn resolve_std(&self, parts: &[String], argc: usize) -> Option<Vec<ParamHint>> {
        if parts.len() < 2 {
            return None;
        }
        let canonical = match self.imports.get(&parts[0]) {
            Some(path) if !self.is_bound(&parts[0]) => format!("{path}.{}", parts[1..].join(".")),
            _ => parts.join("."),
        };
        let (module, function) = catalog::std_function(&canonical)?;
        let parsed: Vec<(String, bool)> = function.params.iter().map(|param| parse_std_param(param)).collect();
        let defaults: Vec<bool> = parsed.iter().map(|(_, has)| *has).collect();
        let names: Vec<String> = parsed.iter().map(|(name, _)| name.clone()).collect();
        let required = required_count(names.len(), &defaults);
        if argc > names.len() || argc < required {
            return None;
        }
        let owner = format!("fn {}.{}", module.name, function.name);
        Some(
            names
                .into_iter()
                .take(argc)
                .map(|name| ParamHint { name, unit: None, owner: owner.clone() })
                .collect(),
        )
    }

    fn walk_call(&mut self, call: &Call) {
        if self.config.parameters && !call.args.is_empty() && call.names.iter().all(Option::is_none) {
            let parts: Vec<String> = call.callee.parts.iter().map(|p| p.text.clone()).collect();
            let argc = call.args.len();
            if parts.len() >= 2 && self.module_bound(&parts[0]) {
                // An imported module's call: std and project signatures resolve through the
                // import binding; anything unresolved stays silent (never falls through to a kit
                // word of the same spelling).
                if let Some(params) = self.resolve_import_call(&parts, argc)
                    && params.len() == argc
                {
                    self.emit_param_hints(&call.args, &params);
                }
            } else {
                let resolved = self
                    .resolve_user(&parts, argc)
                    .or_else(|| self.resolve_std(&parts, argc))
                    .or_else(|| self.resolve_kit(&parts, argc));
                if let Some(params) = resolved
                    && params.len() == argc
                {
                    self.emit_param_hints(&call.args, &params);
                }
            }
        }
        for arg in &call.args {
            self.walk_expr(arg);
        }
    }

    fn emit_param_hints(&mut self, args: &[Expr], params: &[ParamHint]) {
        for (arg, param) in args.iter().zip(params.iter()) {
            let label = match (self.config.units, param.unit.and_then(ScaleWord::label)) {
                (true, Some(unit)) => format!("{} ({}):", param.name, unit),
                _ => format!("{}:", param.name),
            };
            let mut tooltip = format!("`{}` parameter `{}`", param.owner, param.name);
            if let Some(scale) = param.unit
                && self.config.units
            {
                tooltip.push_str(&format!(" — kit scale `{}` ({})", scale.word(), scale.describe()));
            }
            self.push_hint(arg.span().start, label, KIND_PARAMETER, false, true, Some(tooltip));
        }
    }

    fn walk_items(&mut self, items: &[Item]) {
        for item in items {
            match item {
                Item::Const { name, value, .. } => {
                    self.type_hint(name, value);
                    self.walk_expr(value);
                }
                Item::Var(decl) => {
                    if let Some(init) = &decl.init {
                        if decl.ty.is_none() {
                            self.type_hint(&decl.name, init);
                        }
                        self.walk_expr(init);
                    }
                    if let Some((lo, hi)) = &decl.range {
                        self.walk_expr(lo);
                        self.walk_expr(hi);
                    }
                    if let Some(ty) = &decl.ty {
                        if let Some(size) = &ty.size {
                            self.walk_expr(size);
                        }
                        if let Some(max) = &ty.max {
                            self.walk_expr(max);
                        }
                    }
                }
                Item::Fn { params, param_kinds, param_defaults, max, body, .. } => {
                    self.push_scope();
                    for (index, param) in params.iter().enumerate() {
                        let kind = param_kinds.get(index).and_then(|k| k.as_ref()).map(|k| k.text.clone());
                        self.bind(&param.text, kind);
                    }
                    for default in param_defaults.iter().flatten() {
                        self.walk_expr(default);
                    }
                    if let Some(max) = max {
                        self.walk_expr(max);
                    }
                    self.walk_block(body);
                    self.pop_scope();
                }
                Item::Event { .. } => {}
                Item::On { bound, bound_kind, more, when, max, body, .. } => {
                    self.push_scope();
                    if let Some(bound) = bound {
                        self.bind(&bound.text, bound_kind.as_ref().map(|k| k.text.clone()));
                    }
                    for (name, kind) in more {
                        self.bind(&name.text, kind.as_ref().map(|k| k.text.clone()));
                    }
                    if let Some(when) = when {
                        self.walk_expr(when);
                    }
                    if let Some(max) = max {
                        self.walk_expr(max);
                    }
                    self.walk_block(body);
                    self.pop_scope();
                }
                Item::Every { period, when, body, .. } => {
                    self.walk_expr(period);
                    if let Some(when) = when {
                        self.walk_expr(when);
                    }
                    self.walk_block(body);
                }
                Item::Screen { fields, handlers, .. } => {
                    for (_, value) in fields {
                        self.walk_expr(value);
                    }
                    for handler in handlers {
                        self.walk_screen_handler(handler);
                    }
                }
                Item::Menu { fields, handlers, options, .. } => {
                    for (_, value) in fields {
                        self.walk_expr(value);
                    }
                    for handler in handlers {
                        self.walk_screen_handler(handler);
                    }
                    for option in options {
                        self.walk_expr(&option.text);
                        if let Some(when) = &option.when {
                            self.walk_expr(when);
                        }
                        self.walk_block(&option.body);
                    }
                }
                Item::Extend { options, .. } => {
                    for option in options {
                        self.walk_expr(&option.text);
                        if let Some(when) = &option.when {
                            self.walk_expr(when);
                        }
                        self.walk_block(&option.body);
                    }
                }
                Item::Talk { text, when, body, .. } => {
                    self.walk_expr(text);
                    if let Some(when) = when {
                        self.walk_expr(when);
                    }
                    self.walk_block(body);
                }
                Item::NewRecord { body, handlers, .. } => {
                    for (_, value) in body {
                        self.walk_expr(value);
                    }
                    for handler in handlers {
                        match handler {
                            RecordHandler::On { bound, bound_kind, when, body, .. } => {
                                self.push_scope();
                                if let Some(bound) = bound {
                                    self.bind(&bound.text, bound_kind.as_ref().map(|k| k.text.clone()));
                                }
                                if let Some(when) = when {
                                    self.walk_expr(when);
                                }
                                self.walk_block(body);
                                self.pop_scope();
                            }
                            RecordHandler::Every { period, when, body, .. } => {
                                self.walk_expr(period);
                                if let Some(when) = when {
                                    self.walk_expr(when);
                                }
                                self.walk_block(body);
                            }
                        }
                    }
                }
                Item::Class { max, fields, .. } => {
                    self.walk_expr(max);
                    for field in fields {
                        if let Some(size) = &field.size {
                            self.walk_expr(size);
                        }
                        if let Some(default) = &field.default {
                            if field.ty.is_none() {
                                self.type_hint(&field.name, default);
                            }
                            self.walk_expr(default);
                        }
                    }
                }
                Item::Override { params, param_kinds, text, when, body, .. } => {
                    self.push_scope();
                    for (index, param) in params.iter().enumerate() {
                        let kind = param_kinds.get(index).and_then(|k| k.as_ref()).map(|k| k.text.clone());
                        self.bind(&param.text, kind);
                    }
                    if let Some(text) = text {
                        self.walk_expr(text);
                    }
                    if let Some(when) = when {
                        self.walk_expr(when);
                    }
                    if let Some(body) = body {
                        self.walk_block(body);
                    }
                    self.pop_scope();
                }
            }
        }
    }

    fn walk_screen_handler(&mut self, handler: &ScreenOn) {
        self.push_scope();
        if let Some(bound) = &handler.bound {
            self.bind(&bound.text, Some("ui".to_owned()));
        }
        self.walk_block(&handler.body);
        self.pop_scope();
    }
}

fn fn_call_hints(sig: &FnSig, owner: &str, argc: usize, shift: usize) -> Option<Vec<ParamHint>> {
    let available = sig.params.len().checked_sub(shift)?;
    if argc > available {
        return None;
    }
    let required = sig.required.saturating_sub(shift);
    if argc < required {
        return None;
    }
    Some(
        (0..argc)
            .map(|index| ParamHint {
                name: sig.params[shift + index].clone(),
                unit: None,
                owner: owner.to_owned(),
            })
            .collect(),
    )
}

fn kit_params(entry: &PropEntry) -> Option<Vec<ParamHint>> {
    let scales = kit_scales();
    // A property with no step operation at all (should not happen) is not trusted.
    if entry.all_step_ops().is_empty() {
        return None;
    }
    let mut out = Vec::with_capacity(entry.params.len());
    for param in &entry.params {
        let ops = entry.step_ops_for(param);
        let unit = scales.param_scale(&ops, param);
        out.push(ParamHint {
            name: param.clone(),
            unit,
            owner: entry.pattern.clone(),
        });
    }
    Some(out)
}

// ---------------------------------------------------------------------------------------------
// Entry point
// ---------------------------------------------------------------------------------------------

/// Computes every inlay hint for one document buffer without a project index (single files
/// and unit tests). Parse or check failures return an empty list (the editor's diagnostics
/// already report them); unknown types and unresolved calls add no hint.
#[cfg(test)]
pub(super) fn hints_for_text(feature: &str, path_label: &str, text: &str, config: InlayConfig) -> Vec<InlayHint> {
    hints_for_text_with_project(feature, path_label, text, config, None)
}

/// Computes every inlay hint for one document buffer, resolving project-wide parameter names
/// through `project` when the document belongs to a workspace project. `feature` must be the
/// current file's real feature from the index so `feature.fn(…)` and import bindings agree with
/// the compiler's `qualify`.
pub(super) fn hints_for_text_with_project(
    feature: &str,
    path_label: &str,
    text: &str,
    config: InlayConfig,
    project: Option<&ProjectIndex>,
) -> Vec<InlayHint> {
    if !config.enabled {
        return Vec::new();
    }
    let Ok(file) = uw_core::parse(feature, path_label, text) else {
        return Vec::new();
    };
    let report = uw_core::check::check_file(&file);
    let mut types: BTreeMap<(usize, usize), Ty> = BTreeMap::new();
    for index in 0..report.types.len() {
        let id = uw_core::ast::ExprId(index as u32);
        if let Some((ty, span)) = report.types.spanned(id) {
            types.entry((span.start, span.end)).and_modify(|_| {}).or_insert_with(|| ty.clone());
        }
    }
    let mut walker = Walker::new(text, &types, config, &file, project);
    walker.walk_items(&file.items);
    let mut hints = walker.hints;
    hints.sort_by(|a, b| {
        (a.line, a.character, a.kind, &a.label).cmp(&(b.line, b.character, b.kind, &b.label))
    });
    let mut seen: BTreeSet<(u32, u32, u8, String)> = BTreeSet::new();
    hints.retain(|hint| seen.insert((hint.line, hint.character, hint.kind, hint.label.clone())));
    hints
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(text: &str) -> Vec<String> {
        hints_for_text("doc", "doc.uw", text, InlayConfig::default())
            .into_iter()
            .map(|hint| format!("{}:{} {} ({})", hint.line, hint.character, hint.label, hint.kind))
            .collect()
    }

    #[test]
    fn config_parses_bool_object_nested_and_flat_shapes() {
        assert_eq!(config_from_settings(&json!(null)), None);
        assert_eq!(config_from_settings(&json!({ "unrelated": 1 })), None);
        assert_eq!(config_from_settings(&json!(true)), None);
        let off = config_from_settings(&json!({ "inlayHints": false })).unwrap();
        assert_eq!(off, InlayConfig { enabled: false, ..InlayConfig::default() });
        let shaped = config_from_settings(&json!({
            "inlayHints": { "enabled": true, "types": false, "parameterHints": false, "units": false }
        }))
        .unwrap();
        assert_eq!(shaped, InlayConfig { enabled: true, types: false, parameters: false, units: false });
        let nested = config_from_settings(&json!({
            "uw": { "inlayHints": { "enabled": false } }
        }))
        .unwrap();
        assert!(!nested.enabled);
        let snake = config_from_settings(&json!({ "inlay_hints": { "units": false } })).unwrap();
        assert!(!snake.units && snake.enabled);
        let flat = config_from_settings(&json!({
            "uw.inlayHints.enabled": true,
            "uw.inlayHints.types": false,
            "uw.inlayHints.parameters": true
        }))
        .unwrap();
        assert!(flat.enabled && !flat.types && flat.parameters);

        // `workspace/configuration` section results: null/empty/unrelated carry no settings,
        // booleans and direct inlay objects are accepted, and settings trees keep working.
        assert_eq!(config_from_section(&json!(null)), None);
        assert_eq!(config_from_section(&json!({})), None);
        assert_eq!(config_from_section(&json!({ "unrelated": 1 })), None);
        assert_eq!(config_from_section(&json!([1, 2])), None);
        assert_eq!(
            config_from_section(&json!(false)).unwrap(),
            InlayConfig { enabled: false, ..InlayConfig::default() }
        );
        let direct = config_from_section(&json!({ "enabled": true, "types": false, "units": false })).unwrap();
        assert_eq!(direct, InlayConfig { enabled: true, types: false, parameters: true, units: false });
        let tree = config_from_section(&json!({ "inlayHints": { "enabled": false } })).unwrap();
        assert!(!tree.enabled);
        let nested = config_from_section(&json!({ "uw": { "inlayHints": { "parameters": false } } })).unwrap();
        assert!(!nested.parameters && nested.enabled);
    }

    #[test]
    fn type_hints_come_from_the_checker_and_stay_silent_on_unknowns() {
        let out = labels(
            "let half = 0.5\nlet whole = 12\nlet name = \"hero\"\nlet ok = 1 < 2\nlet unknown = mystery\nvar counter = 0\nconst LIMIT = 3\nvar typed: number = 4\n",
        );
        assert!(out.iter().any(|line| line == "0:8 : number ×1000 (1)"), "{out:?}");
        assert!(out.iter().any(|line| line == "1:9 : number (1)"), "{out:?}");
        assert!(out.iter().any(|line| line == "2:8 : text (1)"), "{out:?}");
        assert!(out.iter().any(|line| line == "3:6 : bool (1)"), "{out:?}");
        assert!(!out.iter().any(|line| line.starts_with("4:")), "unknown type stays silent: {out:?}");
        assert!(out.iter().any(|line| line.starts_with("5:11 : number (1)")), "{out:?}");
        assert!(out.iter().any(|line| line.starts_with("6:11 : number (1)")), "{out:?}");
        assert!(!out.iter().any(|line| line.starts_with("7:")), "written type gets no hint: {out:?}");
        assert!(!out.iter().any(|line| line.contains("unknown")), "{out:?}");
    }

    #[test]
    fn durations_show_the_clock_unit_seconds_or_hours() {
        let out = labels(
            "let wait_time = 2 seconds\nlet pause = 5 minutes\nlet day = 1 day\nlet week = 2 weeks\n",
        );
        assert!(
            out.iter().any(|line| line.contains(": number ×1000 (seconds)")),
            "mission-time durations are valued in seconds: {out:?}"
        );
        assert!(
            out.iter().any(|line| line.contains(": number ×1000 (hours)")),
            "game-time durations are valued in hours: {out:?}"
        );
        let day_hint = hints_for_text("doc", "doc.uw", "let day = 1 day\n", InlayConfig::default())
            .into_iter()
            .next()
            .expect("day hint");
        assert!(day_hint.label.contains("(hours)"), "{}", day_hint.label);
        assert!(
            day_hint.tooltip.unwrap_or_default().contains("game clock"),
            "tooltip names the clock"
        );
    }

    #[test]
    fn kit_parameter_names_and_units_follow_scales_toml() {
        let out = labels(
            "fn f() {\n  game.rest(8)\n  game.rest_interactive(8, 5, 1)\n  ui.animate_to_alpha(2000, 50)\n  player.add_gold(140)\n  player.raise_attribute(ca.strength, 2)\n}\n",
        );
        assert!(out.iter().any(|line| line.contains("rest_period (hours): (2)")), "{out:?}");
        assert!(out.iter().any(|line| line.contains("time_speed: (2)")), "{out:?}");
        assert!(out.iter().any(|line| line.contains("remain_attackable: (2)")), "{out:?}");
        assert!(
            out.iter().any(|line| line.contains("duration_in_1_1000_seconds (ms): (2)")),
            "time_ms parameters show ms: {out:?}"
        );
        assert!(out.iter().any(|line| line.contains("color: (2)")), "{out:?}");
        assert!(out.iter().any(|line| line.contains("value: (2)")), "{out:?}");
        assert!(out.iter().any(|line| line.contains("attribute_id: (2)")), "{out:?}");
    }

    #[test]
    fn bound_locals_and_fixed_point_parameters_resolve_without_guessing() {
        let out = labels(
            "var frame: ui\nfn f() {\n  frame.animate_to_alpha(2000, 50)\n  let x = math.sqrt(0.25)\n  prop.animate_to_position(p, (1, 2), 100)\n  frobnicate(1)\n  frame.no_such_kit_word(1)\n}\n",
        );
        assert!(
            out.iter().any(|line| line.contains("duration_in_1_1000_seconds (ms): (2)")),
            "typed local resolves the ui property: {out:?}"
        );
        assert!(
            out.iter().any(|line| line.contains("value_fixed_point (×1000): (2)")),
            "fixed-point kit parameter shows ×1000: {out:?}"
        );
        assert!(
            out.iter().any(|line| line.contains("duration_in_1_100_seconds (1/100 s): (2)")),
            "time_100ms kit parameter shows 1/100 s: {out:?}"
        );
        assert!(out.iter().any(|line| line.contains(": number ×1000 (1)")), "{out:?}");
        assert!(!out.iter().any(|line| line.contains("frobnicate")), "{out:?}");
        assert!(
            !out.iter().any(|line| line.contains("no_such_kit_word")),
            "unknown method adds no hint: {out:?}"
        );
    }

    #[test]
    fn kit_result_time_units_show_on_getter_types() {
        let out = labels(
            "let ping = player.ping\nlet hour = game.current_hours\nlet timer = mission.timer_a_msec\nlet plain = 0.5\n",
        );
        assert!(out.iter().any(|line| line.contains(": number (ms) (1)")), "{out:?}");
        assert!(out.iter().any(|line| line.contains(": number (hours) (1)")), "{out:?}");
        assert!(out.iter().filter(|line| line.contains("(ms)")).count() >= 2, "{out:?}");
        assert!(out.iter().any(|line| line.contains(": number ×1000 (1)")), "{out:?}");
    }

    #[test]
    fn user_std_and_named_function_parameters_are_hinted() {
        let out = labels(
            "import std.math as m\nfn greet(name, count: number = 1) {\n  let total = m.clamp(1, 2, 3)\n  let t = ui.text_at(\"hi\", 0.1, 0.2)\n}\nfn run() {\n  greet(\"ann\", 2)\n  greet(\"bob\")\n}\n",
        );
        assert!(out.iter().any(|line| line.contains("clamp") || line.contains("x: (2)")), "{out:?}");
        assert!(out.iter().any(|line| line.contains("lo: (2)")), "{out:?}");
        assert!(out.iter().any(|line| line.contains("hi: (2)")), "{out:?}");
        assert!(out.iter().any(|line| line.contains("label: (2)")), "{out:?}");
        assert!(out.iter().any(|line| line.contains("name: (2)")), "{out:?}");
        assert!(out.iter().any(|line| line.contains("count: (2)")), "{out:?}");
        let named = labels("fn greet(name, count: number = 1) {}\nfn run() { greet(name = \"a\", count = 2) }\n");
        assert!(
            !named.iter().any(|line| line.contains("name: (2)") || line.contains("count: (2)")),
            "named arguments already show their names: {named:?}"
        );
    }

    #[test]
    fn range_filter_and_config_toggles_and_document_bounds() {
        let text = "let half = 0.5\nfn f() {\n  game.rest(8)\n  ui.animate_to_alpha(2000, 50)\n}\n";
        let hints = hints_for_text("doc", "doc.uw", text, InlayConfig::default());
        assert!(!hints.is_empty());
        let only_line_two = hints_json(
            &hints,
            Some(&json!({"start":{"line":2,"character":0},"end":{"line":2,"character":99}})),
        );
        assert!(!only_line_two.is_empty());
        assert!(only_line_two.iter().all(|hint| hint["position"]["line"] == 2), "{only_line_two:?}");
        let empty_range = hints_json(
            &hints,
            Some(&json!({"start":{"line":0,"character":0},"end":{"line":0,"character":0}})),
        );
        assert!(empty_range.is_empty(), "range before the name end excludes the type hint: {empty_range:?}");
        // A huge range never produces positions outside the open buffer.
        let all = hints_json(
            &hints,
            Some(&json!({"start":{"line":0,"character":0},"end":{"line":9999,"character":9999}})),
        );
        assert_eq!(all.len(), hints.len());
        let line_lengths: Vec<usize> = text.split('\n').map(|line| line.chars().count()).collect();
        for hint in &all {
            let line = hint["position"]["line"].as_u64().unwrap() as usize;
            let character = hint["position"]["character"].as_u64().unwrap() as usize;
            assert!(line < line_lengths.len(), "{hint}");
            assert!(character <= line_lengths[line], "{hint}");
            assert!(hint.get("data").is_none(), "no resolve data is needed: {hint}");
        }

        let types_off = hints_for_text(
            "doc",
            "doc.uw",
            text,
            InlayConfig { types: false, ..InlayConfig::default() },
        );
        assert!(types_off.iter().all(|hint| hint.kind == KIND_PARAMETER));
        let params_off = hints_for_text(
            "doc",
            "doc.uw",
            text,
            InlayConfig { parameters: false, ..InlayConfig::default() },
        );
        assert!(params_off.iter().all(|hint| hint.kind == KIND_TYPE));
        let units_off = hints_for_text(
            "doc",
            "doc.uw",
            text,
            InlayConfig { units: false, ..InlayConfig::default() },
        );
        assert!(units_off.iter().all(|hint| !hint.label.contains("×1000") && !hint.label.contains("hours") && !hint.label.contains("(ms)")), "{units_off:?}");
        let disabled = hints_for_text("doc", "doc.uw", text, InlayConfig { enabled: false, ..InlayConfig::default() });
        assert!(disabled.is_empty());
        assert!(hints_for_text("doc", "doc.uw", "let broken = (\n", InlayConfig::default()).is_empty());
    }

    #[test]
    fn project_wide_parameter_hints_follow_imports_features_and_private_boundaries() {
        let root = std::path::Path::new("proj");
        let main_text = concat!(
            "import lib.helpers as h\n",
            "fn run() {\n",
            "  h.greet(\"ann\", 2)\n",
            "  h.greet(\"bob\")\n",
            "  h.greet(\"ann\", 2, 3)\n",
            "  helpers.greet(\"zed\", 5)\n",
            "  other.greet(1, 2, 3)\n",
            "  h._secret(1)\n",
            "  h.missing(1)\n",
            "  game.rest(8)\n",
            "}\n",
        );
        let index = ProjectIndex::build(
            root,
            vec![
                (root.join("main.uw"), main_text.to_owned()),
                (
                    root.join("lib/helpers.uw"),
                    "fn greet(name: text, count: number = 1) {}\nfn _secret(x: number) {}\n".to_owned(),
                ),
                (
                    root.join("other.uw"),
                    "fn greet(x: number, y: number, z: number) {}\n".to_owned(),
                ),
            ],
        );
        let hints = hints_for_text_with_project(
            "main",
            "proj/main.uw",
            main_text,
            InlayConfig::default(),
            Some(&index),
        );
        let params = |line: u32| -> Vec<String> {
            hints
                .iter()
                .filter(|hint| hint.line == line && hint.kind == KIND_PARAMETER)
                .map(|hint| hint.label.clone())
                .collect()
        };
        assert_eq!(params(2), ["name:", "count:"], "imported module call");
        assert_eq!(params(3), ["name:"], "a defaulted trailing parameter may be left out");
        assert!(params(4).is_empty(), "too many arguments stay silent: {:?}", params(4));
        assert_eq!(params(5), ["name:", "count:"], "legacy direct feature call");
        assert_eq!(params(6), ["x:", "y:", "z:"], "same-named fn in another feature is not mixed");
        assert!(params(7).is_empty(), "private `_secret` does not resolve across files");
        assert!(params(8).is_empty(), "unknown project function stays silent");
        assert_eq!(params(9), ["rest_period (hours):"], "kit parameters keep resolving");
        let owner = hints
            .iter()
            .find(|hint| hint.label == "name:" && hint.line == 2)
            .and_then(|hint| hint.tooltip.clone())
            .unwrap_or_default();
        assert!(owner.contains("fn helpers.greet"), "{owner}");
    }

    #[test]
    fn duplicate_stem_files_keep_their_own_parameter_names() {
        let root = std::path::Path::new("proj");
        let main_text = concat!(
            "import a.helper as ha\n",
            "import b.helper as hb\n",
            "fn run() {\n",
            "  ha.one(1)\n",
            "  hb.one(2)\n",
            "  a_helper.one(3)\n",
            "  b_helper.one(4)\n",
            "}\n",
        );
        let index = ProjectIndex::build(
            root,
            vec![
                (root.join("main.uw"), main_text.to_owned()),
                (root.join("a/helper.uw"), "fn one(alpha) {}\n".to_owned()),
                (root.join("b/helper.uw"), "fn one(beta) {}\n".to_owned()),
            ],
        );
        assert_eq!(index.feature_of_path(&root.join("a/helper.uw")), Some("a_helper"));
        assert_eq!(index.feature_of_path(&root.join("b/helper.uw")), Some("b_helper"));
        let hints = hints_for_text_with_project(
            "main",
            "proj/main.uw",
            main_text,
            InlayConfig::default(),
            Some(&index),
        );
        let line_param = |line: u32| -> Option<String> {
            hints
                .iter()
                .find(|hint| hint.line == line && hint.kind == KIND_PARAMETER)
                .map(|hint| hint.label.clone())
        };
        assert_eq!(line_param(3).as_deref(), Some("alpha:"));
        assert_eq!(line_param(4).as_deref(), Some("beta:"));
        assert_eq!(line_param(5).as_deref(), Some("alpha:"));
        assert_eq!(line_param(6).as_deref(), Some("beta:"));
    }

    #[test]
    fn project_ufcs_methods_prefer_own_feature_and_stay_silent_when_ambiguous() {
        let root = std::path::Path::new("proj");
        let main_text = concat!(
            "fn own(t: troop, own_amount: number = 1) {}\n",
            "fn run(t: troop) {\n",
            "  t.heal(3)\n",
            "  t.boost(4)\n",
            "  t._poke(5)\n",
            "  t.own(6)\n",
            "}\n",
        );
        let index = ProjectIndex::build(
            root,
            vec![
                (root.join("main.uw"), main_text.to_owned()),
                (
                    root.join("lib/a.uw"),
                    "fn heal(t: troop, delta: number = 1) {}\nfn boost(t: troop, a: number) {}\nfn _poke(t: troop, x: number) {}\n"
                        .to_owned(),
                ),
                (root.join("lib/b.uw"), "fn boost(t: troop, b: number) {}\n".to_owned()),
            ],
        );
        let hints = hints_for_text_with_project(
            "main",
            "proj/main.uw",
            main_text,
            InlayConfig::default(),
            Some(&index),
        );
        let params = |line: u32| -> Vec<String> {
            hints
                .iter()
                .filter(|hint| hint.line == line && hint.kind == KIND_PARAMETER)
                .map(|hint| hint.label.clone())
                .collect()
        };
        assert_eq!(params(2), ["delta:"], "unique project method skips the receiver");
        assert!(params(3).is_empty(), "two features define boost: ambiguous stays silent");
        assert!(params(4).is_empty(), "private _poke does not resolve from another file");
        assert_eq!(params(5), ["own_amount:"], "own feature method wins and skips the receiver");
    }

    #[test]
    fn project_hints_coexist_with_type_unit_kit_and_std_hints() {
        let root = std::path::Path::new("proj");
        let main_text = concat!(
            "import std.math as m\n",
            "import lib.helpers as h\n",
            "var half = 0.5\n",
            "fn run() {\n",
            "  let wait_time = 2 seconds\n",
            "  h.greet(\"ann\", 2)\n",
            "  game.rest(8)\n",
            "  let clamped = m.clamp(1, 2, 3)\n",
            "}\n",
        );
        let index = ProjectIndex::build(
            root,
            vec![
                (root.join("main.uw"), main_text.to_owned()),
                (root.join("lib/helpers.uw"), "fn greet(name: text, count: number = 1) {}\n".to_owned()),
            ],
        );
        let hints = hints_for_text_with_project(
            "main",
            "proj/main.uw",
            main_text,
            InlayConfig::default(),
            Some(&index),
        );
        let labels = |line: u32| -> Vec<String> {
            hints.iter().filter(|hint| hint.line == line).map(|hint| hint.label.clone()).collect()
        };
        assert!(labels(2).contains(&": number ×1000".to_owned()), "{:?}", labels(2));
        assert!(
            labels(4).contains(&": number ×1000 (seconds)".to_owned()),
            "duration clock unit stays: {:?}",
            labels(4)
        );
        let line5 = labels(5);
        assert!(line5.contains(&"name:".to_owned()) && line5.contains(&"count:".to_owned()), "{line5:?}");
        assert_eq!(labels(6), ["rest_period (hours):"]);
        let line7 = labels(7);
        for expected in ["x:", "lo:", "hi:"] {
            assert!(line7.contains(&expected.to_owned()), "std parameter {expected} missing: {line7:?}");
        }
    }

    #[test]
    fn class_method_hints_skip_the_receiver_locally_and_across_files() {
        let local = concat!(
            "class Camp max 4 {\n",
            "  nights = 0\n",
            "  fn rest(self, hours: number = 1) {\n",
            "  }\n",
            "}\n",
            "fn run() {\n",
            "  let c = Camp()\n",
            "  c.rest(2)\n",
            "}\n",
        );
        let local_hints = hints_for_text("doc", "doc.uw", local, InlayConfig::default());
        let local_params: Vec<&str> = local_hints
            .iter()
            .filter(|hint| hint.line == 7 && hint.kind == KIND_PARAMETER)
            .map(|hint| hint.label.as_str())
            .collect();
        assert_eq!(local_params, ["hours:"], "class method skips its `self` receiver: {local_hints:?}");

        let root = std::path::Path::new("proj");
        let main_text = concat!(
            "import lib.camp as camp\n",
            "fn run() {\n",
            "  let c = Camp()\n",
            "  c.rest(2)\n",
            "  c._hidden(3)\n",
            "}\n",
        );
        let index = ProjectIndex::build(
            root,
            vec![
                (root.join("main.uw"), main_text.to_owned()),
                (
                    root.join("lib/camp.uw"),
                    concat!(
                        "class Camp max 4 {\n",
                        "  nights = 0\n",
                        "  fn rest(self, hours: number = 1) {\n",
                        "  }\n",
                        "  fn _hidden(self, x: number) {\n",
                        "  }\n",
                        "}\n",
                    )
                    .to_owned(),
                ),
            ],
        );
        let hints = hints_for_text_with_project("main", "proj/main.uw", main_text, InlayConfig::default(), Some(&index));
        let params = |line: u32| -> Vec<String> {
            hints
                .iter()
                .filter(|hint| hint.line == line && hint.kind == KIND_PARAMETER)
                .map(|hint| hint.label.clone())
                .collect()
        };
        assert_eq!(params(3), ["hours:"], "class methods resolve from their declaring project file");
        assert!(params(4).is_empty(), "private class methods stay in their file");
    }

    #[test]
    fn large_document_computes_quickly() {
        let mut text = String::new();
        for index in 0..1500 {
            text.push_str(&format!("let value_{index} = {index} + 1\n"));
        }
        text.push_str("fn run() {\n  game.rest(8)\n}\n");
        // First call also initializes the once-per-process kit vocabulary lookup; warm that so
        // the assertion measures the per-request cost (the server caches the result per version).
        let _ = kit_words();
        let _ = hints_for_text("doc", "doc.uw", "let warm = 0\n", InlayConfig::default());
        let started = std::time::Instant::now();
        let hints = hints_for_text("doc", "doc.uw", &text, InlayConfig::default());
        let elapsed = started.elapsed();
        assert!(hints.len() >= 1500, "expected a type hint per declaration, got {}", hints.len());
        assert!(
            elapsed < std::time::Duration::from_millis(800),
            "1500-line inlay pass took {elapsed:?}"
        );
    }
}
