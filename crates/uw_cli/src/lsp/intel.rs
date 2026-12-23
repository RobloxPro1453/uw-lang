//! Pure intelligence helpers (context detection, signatures, catalog completions) kept out of the
//! JSON-RPC layer so the same logic serves unit tests and the real server.

use serde_json::{Value, json};

use super::catalog;
use super::docs;

/// A completion item richer than the provider's `(label, kind, detail)`: the Studio parity items
/// also carry documentation, an insertion text (`name = ""`) and a sort prefix.
#[derive(Debug, Clone)]
pub(super) struct Candidate {
    pub label: String,
    pub kind: u32,
    pub detail: String,
    pub insert_text: Option<String>,
    pub documentation: Option<String>,
    pub sort_text: Option<String>,
}

pub(super) fn record_field_hover(
    text: &str,
    line: usize,
    character: usize,
    word: &str,
) -> Option<String> {
    if word.contains('.') {
        return None;
    }
    let kind = enclosing_record_kind(text, line, character)?;
    let schema = catalog::record_schema(&kind)?;
    let field = schema.fields.iter().find(|f| f.name == word)?;
    Some(docs::record_field_markdown(schema, field))
}

fn record_insert_text(field: &catalog::RecordField) -> String {
    let value = match field.ty.as_str() {
        "text" => Some("\"\""),
        "bool" => Some("false"),
        "raw" | "number_raw" | "number_milli" | "bits" => Some("0"),
        ty if ty.starts_with("list:") || ty.starts_with("list[") || ty.starts_with("list<") => {
            Some("[]")
        }
        _ => None,
    };
    match value {
        Some(value) => format!("{} = {value}", field.name),
        None => format!("{} = ", field.name),
    }
}

/// Context-aware record field completion inside `new <kind>.<id> { … }` / `override …` /
/// `extend <kind>.<id> { … }` / `menu <id> { … }`, derived from the compiler's embedded record
/// schemas (`kit-meta/records/*.toml`). Named parts of a packed `bits` field complete too, since
/// the compiler's record validator accepts them by their own names.
pub(super) fn record_field_candidates(
    text: &str,
    line: usize,
    character: usize,
    fragment: &str,
) -> Vec<Candidate> {
    if fragment.contains('.') {
        return Vec::new();
    }
    let Some(kind) = enclosing_record_kind(text, line, character) else {
        return Vec::new();
    };
    let Some(schema) = catalog::record_schema(&kind) else {
        return Vec::new();
    };
    schema
        .fields
        .iter()
        .filter(|field| field.name != "id")
        .filter(|field| super::completion_matches(&field.name, fragment))
        .map(|field| Candidate {
            label: field.name.clone(),
            kind: 10, // LSP CompletionItemKind::Property
            detail: format!("{}.{}: {}", schema.kind, field.name, field.ty),
            insert_text: Some(record_insert_text(field)),
            documentation: Some(docs::record_field_markdown(schema, field)),
            sort_text: Some(format!("00_{}", field.name)),
        })
        .collect()
}

/// UW v1 keywords and primitive types from the closed keyword contract.
pub(super) fn keyword_candidates(fragment: &str) -> Vec<Candidate> {
    catalog::keywords()
        .iter()
        .filter(|keyword| super::completion_matches(&keyword.name, fragment))
        .map(|keyword| {
            let is_type = keyword.is_type();
            Candidate {
                label: keyword.name.clone(),
                kind: if is_type { 25 } else { 14 }, // TypeParameter / Keyword
                detail: if is_type { "a kind of UW's own".to_owned() } else { "a word of UW".to_owned() },
                insert_text: None,
                documentation: Some(docs::keyword_markdown(keyword)),
                sort_text: Some(format!("2_{}", keyword.name)),
            }
        })
        .collect()
}

fn std_fn_candidate(module: &str, function: &catalog::StdFn, label: String) -> Candidate {
    Candidate {
        label,
        kind: 3, // Function
        detail: function.signature.clone(),
        insert_text: None,
        documentation: Some(docs::std_fn_markdown(module, function)),
        sort_text: Some(format!("1_{}", function.name)),
    }
}

fn std_module_candidate(module: &catalog::StdModule) -> Candidate {
    Candidate {
        label: format!("std.{}", module.name),
        kind: 9, // Module
        detail: module.detail(),
        insert_text: None,
        documentation: Some(docs::std_module_markdown(module)),
        sort_text: Some(format!("1_std.{}", module.name)),
    }
}

/// `std.*` module completion (`std.` / `std.ma`) and `std.<module>.<member>` function completion
/// from the standard library's own sources.
pub(super) fn std_candidates(fragment: &str) -> Vec<Candidate> {
    let mut out = Vec::new();
    if let Some(rest) = fragment.strip_prefix("std.")
        && let Some((module_name, _member)) = rest.split_once('.')
    {
        if let Some(module) = catalog::std_module(module_name) {
            for function in &module.functions {
                let label = format!("std.{module_name}.{}", function.name);
                if super::completion_matches(&label, fragment) {
                    out.push(std_fn_candidate(module_name, function, label));
                }
            }
        }
        return out;
    }
    for module in catalog::std_modules() {
        let candidate = std_module_candidate(module);
        if super::completion_matches(&candidate.label, fragment) {
            out.push(candidate);
        }
    }
    out
}

/// Splits a comma-separated parameter list at top level (types such as `fn(number) -> number` and
/// `list<number, 16>` keep their inner commas).
pub(super) fn split_params(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut in_string = false;
    let mut start = 0usize;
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

/// Parses a `DocSym` detail (`fn(a: number) -> number`, `inline fn(...)`, `event(q: number)`) into
/// the parts signature help needs.
pub(super) struct SymbolSignature {
    pub label: String,
    pub params: Vec<String>,
}

fn matching_paren(text: &str, open: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut depth = 0i32;
    for (i, &b) in bytes.iter().enumerate().skip(open) {
        match b {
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

pub(super) fn symbol_signature(name: &str, detail: &str) -> Option<SymbolSignature> {
    let open = detail.find('(')?;
    let prefix = detail[..open].trim();
    let is_event = prefix.ends_with("event");
    let is_fn = prefix.ends_with("fn");
    if !is_event && !is_fn {
        return None;
    }
    let close = matching_paren(detail, open)?;
    let params = split_params(&detail[open + 1..close]);
    let after = detail[close + 1..].trim();
    let ret = after
        .strip_prefix("->")
        .or_else(|| after.strip_prefix(':'))
        .map(|s| s.trim().to_owned())
        .unwrap_or_default();
    let label = if is_event {
        format!("event {name}({})", params.join(", "))
    } else if ret.is_empty() {
        format!("fn {name}({})", params.join(", "))
    } else {
        format!("fn {name}({}) -> {ret}", params.join(", "))
    };
    Some(SymbolSignature { label, params })
}

/// The call being typed before the cursor: the nearest unmatched `(`, the dotted call name before
/// it and how many top-level commas precede the cursor.
pub(super) fn call_context(line_text: &str, character: usize) -> Option<(String, usize)> {
    let chars: Vec<char> = line_text.chars().collect();
    let at = character.min(chars.len());
    let mut depth = 0i32;
    let mut commas = 0usize;
    let mut open = None;
    for i in (0..at).rev() {
        match chars[i] {
            ')' => depth += 1,
            '(' => {
                if depth == 0 {
                    open = Some(i);
                    break;
                }
                depth -= 1;
            }
            ',' if depth == 0 => commas += 1,
            _ => {}
        }
    }
    let open = open?;
    let before: String = chars[..open].iter().collect();
    let before = before.trim_end();
    let start = before
        .char_indices()
        .rev()
        .find(|(_, c)| !(*c == '.' || c.is_ascii_alphanumeric() || *c == '_'))
        .map_or(0, |(idx, c)| idx + c.len_utf8());
    let name = &before[start..];
    if name.is_empty() || name.ends_with('.') || name.starts_with('.') {
        return None;
    }
    let mut chars = name.chars();
    let first = chars.next()?;
    if !(first.is_ascii_alphabetic() || first == '_') {
        return None;
    }
    Some((name.to_owned(), commas))
}

/// LSP `SignatureHelp` JSON from a label, optional documentation and parameter labels.
pub(super) fn signature_help_json(
    label: &str,
    documentation: Option<String>,
    params: &[String],
    comma_count: usize,
) -> Value {
    let active = if params.is_empty() {
        0
    } else {
        comma_count.min(params.len() - 1)
    };
    let parameters: Vec<Value> = params.iter().map(|p| json!({ "label": p })).collect();
    let mut signature = json!({
        "label": label,
        "parameters": parameters,
    });
    if let Some(doc) = documentation
        && !doc.is_empty()
    {
        signature["documentation"] = json!({ "kind": "markdown", "value": doc });
    }
    json!({
        "signatures": [signature],
        "activeSignature": 0,
        "activeParameter": active,
    })
}

fn offset_of(text: &str, line: usize, character: usize) -> usize {
    let mut offset = 0usize;
    for (index, segment) in text.split_inclusive('\n').enumerate() {
        if index == line {
            let bare = segment.trim_end_matches('\n').trim_end_matches('\r');
            let char_offset = bare
                .char_indices()
                .nth(character)
                .map_or(bare.len(), |(idx, _)| idx);
            return offset + char_offset;
        }
        offset += segment.len();
    }
    text.len()
}

fn strip_comments_and_strings(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut in_string: Option<char> = None;
    let mut escaped = false;
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        if let Some(quote) = in_string {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == quote {
                in_string = None;
            }
            i += 1;
            continue;
        }
        if c == '"' || c == '\'' {
            in_string = Some(c);
            i += 1;
            continue;
        }
        if c == '/' && chars.get(i + 1) == Some(&'/') {
            break;
        }
        out.push(c);
        i += 1;
    }
    out
}

fn record_kind_from_header(trimmed: &str) -> Option<String> {
    let rest = trimmed
        .strip_prefix("new ")
        .or_else(|| trimmed.strip_prefix("override "))
        .or_else(|| trimmed.strip_prefix("extend "))?;
    let rest = rest.trim_start();
    let token: String = rest
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.'))
        .collect();
    let kind = token.split('.').next().unwrap_or("");
    if kind.is_empty() {
        None
    } else {
        Some(kind.to_ascii_lowercase())
    }
}

/// Detects the record kind whose `{ … }` body encloses the cursor: `new <kind>.<id> { … }`,
/// `override <kind>.<id> { … }`, `extend <kind>.<id> { … }` and `menu <id> { … }`. Uses the core
/// parser when the buffer parses; otherwise scans braces upward like Studio's
/// `enclosingRecordKind` (so in-progress edits still get record-field completion/hover).
pub(super) fn enclosing_record_kind(text: &str, line: usize, character: usize) -> Option<String> {
    let offset = offset_of(text, line, character);
    if let Ok(file) = uw_core::parse("doc", "doc.uw", text) {
        let inside = |span: &uw_core::ast::Span| {
            span.start <= offset
                && offset <= span.end
                && text.get(span.start..offset).is_some_and(|s| s.contains('{'))
        };
        for item in &file.items {
            match item {
                uw_core::ast::Item::NewRecord { kind, span, .. } if inside(span) => {
                    return Some(kind.text.clone());
                }
                uw_core::ast::Item::Override { target, span, .. }
                    if inside(span) && target.parts.len() >= 2 =>
                {
                    return Some(target.parts[0].text.clone());
                }
                uw_core::ast::Item::Extend { target, span, .. }
                    if inside(span) && !target.parts.is_empty() =>
                {
                    return Some(target.parts[0].text.clone());
                }
                uw_core::ast::Item::Menu { span, .. } if inside(span) => {
                    return Some("menu".to_owned());
                }
                _ => {}
            }
        }
    }
    let lines: Vec<&str> = text.lines().collect();
    let mut depth = 0i32;
    let lowest = line.saturating_sub(80);
    let last_line = line.min(lines.len().saturating_sub(1));
    for ln in (lowest..=last_line).rev() {
        let cleaned = strip_comments_and_strings(lines[ln]);
        let chars: Vec<char> = if ln == line {
            cleaned.chars().take(character).collect()
        } else {
            cleaned.chars().collect()
        };
        for c in chars.into_iter().rev() {
            match c {
                '}' => depth += 1,
                '{' => depth -= 1,
                _ => {}
            }
        }
        if depth < 0 {
            let trimmed = cleaned.trim_start();
            if let Some(kind) = record_kind_from_header(trimmed) {
                return Some(kind);
            }
            if let Some(rest) = trimmed.strip_prefix("menu ") {
                let rest = rest.trim_start();
                if rest.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_') {
                    return Some("menu".to_owned());
                }
            }
            return None;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enclosing_record_kind_detects_new_override_and_menu_bodies() {
        let text = "new party.north_fort like town_1 {\n  name = \"North Fort\"\n  faction = faction.kingdom_1\n}\nmenu camp_fire {\n  text = \"Camp\"\n}\n";
        assert_eq!(enclosing_record_kind(text, 1, 2).as_deref(), Some("party"));
        assert_eq!(enclosing_record_kind(text, 2, 2).as_deref(), Some("party"));
        assert_eq!(enclosing_record_kind(text, 5, 2).as_deref(), Some("menu"));
        assert_eq!(enclosing_record_kind(text, 0, 0), None, "header is not inside the body");
    }

    #[test]
    fn enclosing_record_kind_falls_back_to_braces_when_the_buffer_does_not_parse() {
        let text = "new item.broken like itm_sword {\n  na\n}\n";
        assert_eq!(enclosing_record_kind(text, 1, 2).as_deref(), Some("item"));
    }

    #[test]
    fn record_field_candidates_follow_the_compiler_schema() {
        let text = "new party.harbor like town_1 {\n  \n}\n";
        let items = record_field_candidates(text, 1, 2, "");
        let labels: Vec<&str> = items.iter().map(|c| c.label.as_str()).collect();
        assert!(labels.contains(&"name"), "{labels:?}");
        assert!(labels.contains(&"initial_coordinates"), "{labels:?}");
        assert!(labels.contains(&"courage"), "packed part completes: {labels:?}");
        assert!(!labels.contains(&"id"), "id comes from the record name");
        let name = items.iter().find(|c| c.label == "name").unwrap();
        assert_eq!(name.kind, 10);
        assert_eq!(name.detail, "party.name: text");
        assert_eq!(name.insert_text.as_deref(), Some("name = \"\""));
        let filtered = record_field_candidates(text, 1, 2, "init");
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].label, "initial_coordinates");
    }

    #[test]
    fn keyword_and_std_candidates_come_from_compiler_catalogs() {
        let keywords = keyword_candidates("imp");
        assert!(keywords.iter().any(|c| c.label == "import" && c.kind == 14));
        let types = keyword_candidates("num");
        assert!(types.iter().any(|c| c.label == "number" && c.kind == 25));
        let modules = std_candidates("std.m");
        assert!(modules.iter().any(|c| c.label == "std.math" && c.kind == 9));
        let funcs = std_candidates("std.math.cl");
        assert_eq!(funcs.len(), 1);
        assert_eq!(funcs[0].label, "std.math.clamp");
        assert_eq!(funcs[0].kind, 3);
        assert!(funcs[0].detail.contains("fn math.clamp"));
    }

    #[test]
    fn call_context_finds_name_and_active_parameter() {
        assert_eq!(call_context("let x = math.clamp(1, ", 22), Some(("math.clamp".to_owned(), 1)));
        assert_eq!(call_context("greet(", 6), Some(("greet".to_owned(), 0)));
        assert_eq!(call_context("foo(bar(1), 2)", 12), Some(("foo".to_owned(), 1)));
        assert_eq!(call_context("no parens", 9), None);
    }

    #[test]
    fn symbol_signature_parses_fn_and_event_details() {
        let sig = symbol_signature("greet", "fn(name: text, times: number) -> text").unwrap();
        assert_eq!(sig.label, "fn greet(name: text, times: number) -> text");
        assert_eq!(sig.params, ["name: text", "times: number"]);
        let event = symbol_signature("quest_done", "event(q: number)").unwrap();
        assert_eq!(event.label, "event quest_done(q: number)");
        assert_eq!(event.params, ["q: number"]);
        assert!(symbol_signature("menu", "menu").is_none());
    }
}
