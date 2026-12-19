//! Compiler-derived catalogs shared by the LSP's Studio-parity features.
//!
//! Nothing here keeps its own copy of a word list: every table is read from the same data the
//! compiler uses — `kit-meta/core/words.toml` (the closed keyword contract), `std_sources()` (the
//! standard library), `embedded_meta::load_builtin_schemas()` (`kit-meta/records/*.toml`), and the
//! `uw words --core` vocabulary (the kit/language words the compiler lowers with).

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::OnceLock;

use serde_json::Value;

/// One entry of the closed keyword contract (`kit-meta/core/words.toml`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeywordInfo {
    pub name: String,
    pub role: String,
    /// `core`, `legacy_short` or `context` (a `[[context_word]]`).
    pub status: String,
    pub context: bool,
}

impl KeywordInfo {
    pub fn is_type(&self) -> bool {
        self.context && self.role == "type"
    }
}

const WORDS_TOML: &str = include_str!("../../../../kit-meta/core/words.toml");

fn parse_words_toml(text: &str) -> Vec<KeywordInfo> {
    let mut out = Vec::new();
    let mut current: Option<KeywordInfo> = None;
    let flush = |current: &mut Option<KeywordInfo>, out: &mut Vec<KeywordInfo>| {
        if let Some(info) = current.take()
            && !info.name.is_empty()
        {
            out.push(info);
        }
    };
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(inner) = line.strip_prefix("[[").and_then(|s| s.strip_suffix("]]")) {
            flush(&mut current, &mut out);
            let section = inner.trim();
            current = if section == "word" || section == "context_word" {
                Some(KeywordInfo {
                    name: String::new(),
                    role: String::new(),
                    status: if section == "context_word" { "context".to_owned() } else { "core".to_owned() },
                    context: section == "context_word",
                })
            } else {
                None
            };
            continue;
        }
        let Some((key, value)) = line.split_once('=') else { continue };
        let Some(info) = current.as_mut() else { continue };
        let value = value.trim().trim_matches('"').to_owned();
        match key.trim() {
            "name" => info.name = value,
            "role" => info.role = value,
            "status" => info.status = value,
            _ => {}
        }
    }
    flush(&mut current, &mut out);
    out
}

/// The closed keyword contract: `[[word]]` plus `[[context_word]]` entries, in file order.
pub fn keywords() -> &'static [KeywordInfo] {
    static KEYWORDS: OnceLock<Vec<KeywordInfo>> = OnceLock::new();
    KEYWORDS.get_or_init(|| parse_words_toml(WORDS_TOML))
}

pub fn keyword(name: &str) -> Option<&'static KeywordInfo> {
    keywords().iter().find(|k| k.name == name)
}

/// One standard-library parameter as written in its source (`a: number`, `f: fn(number) -> number`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StdFn {
    pub module: String,
    pub name: String,
    /// Parameter texts exactly as written in the std source.
    pub params: Vec<String>,
    pub ret: String,
    /// The contiguous `//` comment lines written right above the declaration.
    pub doc: String,
    /// `fn module.name(params) -> ret` with the std source's own parameter texts.
    pub signature: String,
    /// 1-based source line of the declaration.
    pub line: usize,
}

/// One standard-library module (`crates/uw_core/std/<name>.uw`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StdModule {
    pub name: String,
    /// Leading source comment (the file's own header) joined into one line.
    pub summary: String,
    pub functions: Vec<StdFn>,
    /// Top-level declarations with their source names (`fn min`, `class ModOption`).
    pub items: Vec<String>,
}

impl StdModule {
    /// One-line hint for completion (`Standart kütüphane — min, max, ...`).
    pub fn detail(&self) -> String {
        if self.items.is_empty() {
            "Standart kütüphane".to_owned()
        } else {
            format!("Standart kütüphane — {}", self.items.join(", "))
        }
    }
}

fn split_top_level(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut start = 0usize;
    let mut in_string = false;
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    for (pos, &(idx, c)) in chars.iter().enumerate() {
        if in_string {
            if c == '"' {
                in_string = false;
            }
            continue;
        }
        match c {
            '"' => in_string = true,
            '(' | '[' | '{' | '<' => depth += 1,
            ')' | ']' | '}' | '>' => depth -= 1,
            ',' if depth == 0 => {
                let part = text[start..idx].trim();
                if !part.is_empty() {
                    out.push(part.to_owned());
                }
                start = chars.get(pos + 1).map_or(text.len(), |(next, _)| *next);
            }
            _ => {}
        }
    }
    let last = text[start.min(text.len())..].trim();
    if !last.is_empty() {
        out.push(last.to_owned());
    }
    out
}

fn matching_paren(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let start = text.find('(')?;
    let mut depth = 0i32;
    let mut in_string = false;
    let mut escaped = false;
    for (i, &b) in bytes.iter().enumerate().skip(start) {
        if in_string {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_string = false;
            }
            continue;
        }
        match b {
            b'"' => in_string = true,
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

/// Parses one top-level std declaration line (`fn name(params) -> ret {`).
fn parse_std_fn_line(line: &str) -> Option<(String, Vec<String>, String)> {
    let rest = line.strip_prefix("fn ")?;
    let open = rest.find('(')?;
    let name = rest[..open].trim();
    if name.is_empty() || !name.chars().all(|c| c.is_alphanumeric() || c == '_') {
        return None;
    }
    let close = matching_paren(rest)?;
    let params = split_top_level(&rest[open + 1..close]);
    let mut ret = rest[close + 1..].trim();
    if let Some(after) = ret.strip_prefix("->").or_else(|| ret.strip_prefix(':')) {
        ret = after.trim();
    }
    ret = ret.trim_end_matches('{').trim();
    Some((name.to_owned(), params, ret.to_owned()))
}

fn parse_std_sources() -> Vec<StdModule> {
    let mut out = Vec::new();
    for (feature, source) in uw_core::lower::std_sources() {
        let lines: Vec<&str> = source.lines().collect();
        let mut summary = Vec::new();
        for line in &lines {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("//") {
                let rest = rest.trim();
                if !rest.is_empty() {
                    summary.push(rest.to_owned());
                }
            } else if trimmed.is_empty() {
                if !summary.is_empty() {
                    break;
                }
            } else {
                break;
            }
        }
        let mut functions = Vec::new();
        let mut items = Vec::new();
        let mut pending: Vec<String> = Vec::new();
        for (idx, line) in lines.iter().enumerate() {
            if let Some(rest) = line.strip_prefix("//") {
                let rest = rest.trim();
                if !rest.is_empty() {
                    pending.push(rest.to_owned());
                }
                continue;
            }
            if line.trim().is_empty() {
                pending.clear();
                continue;
            }
            if line.starts_with(' ') || line.starts_with('\t') {
                continue;
            }
            if let Some((name, params, ret)) = parse_std_fn_line(line) {
                let doc = pending.join(" ");
                pending.clear();
                let sig_params = params.join(", ");
                let signature = if ret.is_empty() {
                    format!("fn {feature}.{name}({sig_params})")
                } else {
                    format!("fn {feature}.{name}({sig_params}) -> {ret}")
                };
                items.push(name.clone());
                functions.push(StdFn {
                    module: feature.to_string(),
                    name,
                    params,
                    ret,
                    doc,
                    signature,
                    line: idx + 1,
                });
                continue;
            }
            if let Some(rest) = line.strip_prefix("class ") {
                let name: String = rest
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect();
                if !name.is_empty() && !items.contains(&name) {
                    items.push(name);
                }
            }
            pending.clear();
        }
        out.push(StdModule {
            name: feature.to_string(),
            summary: summary.join(" "),
            functions,
            items,
        });
    }
    out
}

pub fn std_modules() -> &'static [StdModule] {
    static MODULES: OnceLock<Vec<StdModule>> = OnceLock::new();
    MODULES.get_or_init(parse_std_sources)
}

/// Looks up a standard-library module by `math` or `std.math`.
pub fn std_module(name: &str) -> Option<&'static StdModule> {
    let bare = name.strip_prefix("std.").unwrap_or(name);
    if bare.contains('.') {
        return None;
    }
    std_modules().iter().find(|m| m.name == bare)
}

/// Looks up a standard-library function by `math.clamp` or `std.math.clamp`.
pub fn std_function(query: &str) -> Option<(&'static StdModule, &'static StdFn)> {
    let query = query.strip_prefix("std.").unwrap_or(query);
    let (module_name, member) = query.split_once('.')?;
    if member.contains('.') || member.is_empty() {
        return None;
    }
    let module = std_modules().iter().find(|m| m.name == module_name)?;
    let function = module.functions.iter().find(|f| f.name == member)?;
    Some((module, function))
}

/// One field of a record schema as the editor sees it: a top-level field or one named part of a
/// packed `bits` field (both are writable by the compiler's record validator).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordField {
    pub name: String,
    pub ty: String,
    /// Set for a `bits` part: the top-level field it belongs to.
    pub parent: Option<String>,
    pub shift: Option<u32>,
    pub width: Option<u32>,
    pub source: String,
    pub optional: bool,
    pub zero: Option<String>,
    /// `flags:` constant-name prefixes (`ff_`, `mnf_`, ...).
    pub enum_prefixes: Vec<String>,
}

/// One record schema (`kit-meta/records/<table>.toml`) keyed by its UW kind (`party`, `menu`, ...).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordSchemaInfo {
    pub kind: String,
    pub table: String,
    pub fields: Vec<RecordField>,
}

fn schema_to_info(schema: &uw_atlas::schema::Schema) -> RecordSchemaInfo {
    let mut fields = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for field in &schema.fields {
        if seen.insert(field.name.clone()) {
            fields.push(RecordField {
                name: field.name.clone(),
                ty: field.ty.clone(),
                parent: None,
                shift: None,
                width: None,
                source: field.source.clone(),
                optional: field.optional,
                zero: field.zero.clone(),
                enum_prefixes: field.enums.iter().map(|e| e.prefix.clone()).collect(),
            });
        }
        for part in &field.parts {
            if seen.insert(part.name.clone()) {
                fields.push(RecordField {
                    name: part.name.clone(),
                    ty: part.ty.clone().unwrap_or_else(|| field.ty.clone()),
                    parent: Some(field.name.clone()),
                    shift: Some(part.shift),
                    width: Some(part.width),
                    source: part.source.clone(),
                    optional: field.optional,
                    zero: None,
                    enum_prefixes: Vec::new(),
                });
            }
        }
    }
    RecordSchemaInfo { kind: schema.kind.clone(), table: schema.table.clone(), fields }
}

pub fn record_schemas() -> &'static [RecordSchemaInfo] {
    static SCHEMAS: OnceLock<Vec<RecordSchemaInfo>> = OnceLock::new();
    SCHEMAS.get_or_init(|| {
        crate::embedded_meta::load_builtin_schemas()
            .map(|schemas| schemas.iter().map(schema_to_info).collect())
            .unwrap_or_default()
    })
}

pub fn record_schema(kind: &str) -> Option<&'static RecordSchemaInfo> {
    record_schemas().iter().find(|s| s.kind == kind || s.table == kind)
}

/// One entry of `uw words --core` (the compiler's own vocabulary JSON lines).
#[derive(Debug, Clone)]
pub struct CoreWord {
    pub path: String,
    pub head: String,
    pub subject: String,
    pub name: String,
    pub params: Vec<String>,
    pub uses: Vec<String>,
    pub unit: Option<String>,
    pub set_unit: Option<String>,
    pub vector: bool,
    pub on_object: bool,
    pub native: String,
    pub natives: Vec<String>,
    pub param_units: Vec<String>,
    pub positions: Vec<String>,
    pub kit: bool,
    pub note: String,
    pub long: String,
    pub traps: Vec<String>,
    pub outputs: Vec<Value>,
    pub channels: Vec<String>,
    pub label: String,
    pub completion_kind: u32,
    pub detail: String,
}

fn value_str(value: &Value, key: &str) -> String {
    value.get(key).and_then(Value::as_str).unwrap_or_default().to_owned()
}

fn value_strs(value: &Value, key: &str) -> Vec<String> {
    value
        .get(key)
        .and_then(Value::as_array)
        .map(|items| items.iter().filter_map(Value::as_str).map(str::to_owned).collect())
        .unwrap_or_default()
}

fn value_bool(value: &Value, key: &str) -> bool {
    value.get(key).and_then(Value::as_bool).unwrap_or(false)
}

fn parse_core_value(value: &Value) -> Option<CoreWord> {
    let path = value_str(value, "path");
    if path.is_empty() {
        return None;
    }
    let label = path.split('(').next().unwrap_or(&path).trim().to_owned();
    if label.is_empty() {
        return None;
    }
    let head = label.clone();
    let has = |key: &str, needle: &str| {
        value
            .get(key)
            .and_then(Value::as_array)
            .is_some_and(|items| items.iter().any(|item| item.as_str() == Some(needle)))
    };
    let completion_kind = if has("positions", "event") {
        14
    } else if value.get("on_object").and_then(Value::as_bool) == Some(true)
        || has("uses", "value")
        || has("uses", "set")
    {
        5
    } else {
        3
    };
    let note = value_str(value, "note");
    let long = value_str(value, "long");
    let native = value_str(value, "native");
    let detail = if !note.is_empty() {
        note.clone()
    } else if !long.is_empty() {
        long.clone()
    } else {
        native.clone()
    };
    Some(CoreWord {
        path,
        head,
        subject: value_str(value, "subject"),
        name: value_str(value, "name"),
        params: value_strs(value, "params"),
        uses: value_strs(value, "uses"),
        unit: value.get("unit").and_then(Value::as_str).map(str::to_owned),
        set_unit: value.get("set_unit").and_then(Value::as_str).map(str::to_owned),
        vector: value_bool(value, "vector"),
        on_object: value.get("on_object").and_then(Value::as_bool).unwrap_or(false),
        native,
        natives: value_strs(value, "natives"),
        param_units: value_strs(value, "param_units"),
        positions: value_strs(value, "positions"),
        kit: value_bool(value, "kit"),
        note,
        long,
        traps: value_strs(value, "traps"),
        outputs: value
            .get("outputs")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default(),
        channels: value_strs(value, "channels"),
        label,
        completion_kind,
        detail,
    })
}

pub fn parse_core_lines(text: &str) -> Vec<CoreWord> {
    text.lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter_map(|value| parse_core_value(&value))
        .collect()
}

/// The `uw words --core` vocabulary through this binary, loaded once per process.
pub fn core_words() -> &'static [CoreWord] {
    static WORDS: OnceLock<Vec<CoreWord>> = OnceLock::new();
    WORDS.get_or_init(|| {
        let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("uw"));
        let Ok(output) = std::process::Command::new(exe)
            .args(["words", "--core"])
            .env("UW_NO_SELF_UPDATE", "1")
            .output()
        else {
            return Vec::new();
        };
        parse_core_lines(&String::from_utf8_lossy(&output.stdout))
    })
}

fn core_lookup() -> &'static BTreeMap<String, usize> {
    static LOOKUP: OnceLock<BTreeMap<String, usize>> = OnceLock::new();
    LOOKUP.get_or_init(|| {
        let mut map = BTreeMap::new();
        for (index, word) in core_words().iter().enumerate() {
            map.entry(word.head.clone()).or_insert(index);
        }
        map
    })
}

pub fn core_word(word: &str) -> Option<&'static CoreWord> {
    let map = core_lookup();
    map.get(word).and_then(|index| core_words().get(*index))
}

/// Raw kit identifiers/operations/constants/hooks from the atlas (for semantic colouring of
/// decompiled/raw-dialect names such as `p_town_6` or `set_relation`).
pub fn kit_identifiers() -> &'static BTreeSet<String> {
    static IDS: OnceLock<BTreeSet<String>> = OnceLock::new();
    IDS.get_or_init(|| {
        let mut set = BTreeSet::new();
        let Ok(path) = crate::atlas_path(None) else { return set };
        let Ok(atlas) = uw_atlas::Atlas::from_path(path) else { return set };
        for id in atlas.all_ids() {
            set.insert(id.to_owned());
        }
        for op in &atlas.ops {
            set.insert(op.name.clone());
        }
        for constant in &atlas.constants {
            set.insert(constant.name.clone());
        }
        for hook in &atlas.hooks {
            set.insert(hook.clone());
            set.insert(format!("script_{hook}"));
        }
        for range in &atlas.ranges {
            set.insert(range.name.clone());
        }
        for global in &atlas.globals {
            set.insert(format!("${global}"));
        }
        set
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keywords_come_from_the_closed_word_contract() {
        let fn_kw = keyword("fn").expect("fn is a core keyword");
        assert!(!fn_kw.context);
        assert_eq!(fn_kw.role, "decl");
        let text = keyword("text").expect("text is a builtin context word");
        assert!(text.is_type());
        assert!(keyword("sprint").is_none(), "no mechanic word is a language keyword");
        assert!(keywords().iter().any(|k| k.name == "import"));
        assert!(keywords().iter().all(|k| !k.name.is_empty()));
    }

    #[test]
    fn std_modules_and_functions_come_from_the_std_sources() {
        let module = std_module("math").expect("std.math exists");
        assert!(!module.summary.is_empty(), "the file header is the module summary");
        let clamp = std_function("math.clamp").expect("math.clamp exists");
        assert_eq!(clamp.1.params, ["x: number", "lo: number", "hi: number"]);
        assert_eq!(clamp.1.ret, "number");
        assert!(clamp.1.signature.starts_with("fn math.clamp(x: number, lo: number, hi: number)"));
        assert!(clamp.1.doc.contains("kept between"), "comment above fn: {}", clamp.1.doc);
        assert!(std_function("std.math.clamp").is_some());
        assert!(std_function("math.no_such_fn").is_none());
        for (name, _) in uw_core::lower::std_sources() {
            assert!(std_module(name).is_some(), "std/{name}.uw is in the catalog");
        }
    }

    #[test]
    fn record_schemas_come_from_the_embedded_kit_files() {
        let party = record_schema("party").expect("party schema");
        assert!(party.fields.iter().any(|f| f.name == "name" && f.ty == "text"));
        assert!(party.fields.iter().any(|f| f.name == "party_flags" && f.ty == "bits"));
        let part = party
            .fields
            .iter()
            .find(|f| f.name == "courage")
            .expect("personality part completes");
        assert_eq!(part.parent.as_deref(), Some("personality"));
        assert_eq!((part.shift, part.width), (Some(0), Some(4)));
        assert_eq!(record_schemas().len(), 27, "all 27 kit record tables");
    }

    #[test]
    fn core_words_parse_the_compiler_vocabulary_lines() {
        let text = concat!(
            "{\"path\":\"agent.health({value})\",\"subject\":\"agent\",\"name\":\"health\",",
            "\"params\":[],\"uses\":[\"value\",\"set\"],\"unit\":null,\"set_unit\":null,",
            "\"vector\":false,\"on_object\":true,\"native\":\"agent_get_hit_points\",",
            "\"natives\":[\"agent_get_hit_points\",\"agent_set_hit_points\"],",
            "\"param_units\":[],\"aliases\":{},\"positions\":[\"value\",\"set\"],",
            "\"kit\":true,\"note\":\"reads health\",\"long\":\"\",\"traps\":[\"tuzak-1 #2: trap\"]}\n",
            "{\"path\":\"math.clamp(a: number, b: number)\",\"subject\":\"math\",\"name\":\"clamp\",",
            "\"params\":[\"a: number\",\"b: number\"],\"uses\":[\"std\"],\"unit\":null,",
            "\"set_unit\":null,\"vector\":false,\"on_object\":false,\"native\":\"\",\"natives\":[],",
            "\"param_units\":[\"number\",\"number\"],\"aliases\":{},\"positions\":[\"call\"],",
            "\"kit\":false,\"note\":\"smaller\",\"long\":\"\",\"traps\":[]}\n",
        );
        let words = parse_core_lines(text);
        assert_eq!(words.len(), 2);
        assert_eq!(words[0].head, "agent.health");
        assert_eq!(words[0].completion_kind, 5);
        assert_eq!(words[0].detail, "reads health");
        assert_eq!(words[0].traps, ["tuzak-1 #2: trap"]);
        assert_eq!(words[1].head, "math.clamp");
        assert_eq!(words[1].completion_kind, 3);
        assert_eq!(words[1].positions, ["call"]);
    }
}
