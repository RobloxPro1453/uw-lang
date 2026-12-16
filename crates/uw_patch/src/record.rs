//! Pure record-field text helpers, extracted from `uw_check` (E14 step 2).
//!
//! These need only `serde_json` values and `uw_diag::Span`, so they can live
//! here without a dependency cycle. The schema/atlas-bound steps
//! (`print_with_blocks`/`parse_with_blocks` from `uw_decomp`, the error codes
//! and diagnostics) stay in `uw_check` for now: `uw_patch -> uw_decomp`
//! would cycle through `uw_decomp -> uw_lower -> uw_patch` (verified with
//! cargo: "cyclic package dependency"). `uw_check` re-uses these helpers via
//! its existing `uw_patch` dependency; its `Ctx` record methods are thin
//! shims over a callback-shaped free function there.

use serde_json::Value as Json;
use uw_diag::Span;

/// One parsed record field: `(name, value text, name span, whole-field span)`.
pub type RecordField = (String, String, Span, Span);

/// The field name of one printed record line (`  level 22` -> `level`).
pub fn printed_field(line: &str) -> Option<&str> {
    let rest = line.strip_prefix("  ")?;
    rest.split_once(' ').map(|(name, _)| name)
}

/// Splits a `{a 1, b [x, y], c 3}` body on top-level commas only, ignoring commas inside
/// `[...]`, `{...}`, `(...)`, and `"..."`.
fn split_top_level_commas(inner: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut in_str = false;
    let mut esc = false;
    let mut start = 0usize;
    for (idx, ch) in inner.char_indices() {
        if in_str {
            if esc {
                esc = false;
            } else if ch == '\\' {
                esc = true;
            } else if ch == '"' {
                in_str = false;
            }
            continue;
        }
        match ch {
            '"' => in_str = true,
            '[' | '{' | '(' => depth += 1,
            ']' | '}' | ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                let piece = inner[start..idx].trim();
                if !piece.is_empty() {
                    parts.push(piece);
                }
                start = idx + 1;
            }
            _ => {}
        }
    }
    let tail = inner[start..].trim();
    if !tail.is_empty() {
        parts.push(tail);
    }
    parts
}

/// One `  <field> {a 1, b 2}` line with the packed part `part` set to `value`; `None` when the line
/// does not hold a `{…}` of named parts.
pub fn set_part(line: &str, part: &str, value: &str) -> Option<String> {
    let name = printed_field(line)?;
    let open = line.find('{')?;
    let close = line.rfind('}')?;
    if close < open {
        return None;
    }
    let mut pairs: Vec<(String, String)> = Vec::new();
    for item in split_top_level_commas(&line[open + 1..close]) {
        let (part_name, part_value) = item.split_once(' ')?;
        pairs.push((part_name.to_owned(), part_value.trim().to_owned()));
    }
    match pairs.iter_mut().find(|(part_name, _)| part_name == part) {
        Some((_, part_value)) => *part_value = value.to_owned(),
        None => pairs.push((part.to_owned(), value.to_owned())),
    }
    let pairs: Vec<String> = pairs
        .into_iter()
        .map(|(name, value)| format!("{name} {value}"))
        .collect();
    Some(format!("  {name} {{{}}}", pairs.join(", ")))
}

/// The record text of the printed record `lines`, as the reader takes it.
pub fn record_text(lines: &[String]) -> String {
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

/// True when the copy has the shape of the record it copies: every field still holds the kind of
/// value it held (a number, a text, a list, …). A value the record reader could not encode back
/// keeps its readable form (`{level "high"}` stays a named set), so this reports it instead of
/// writing something the kit never asked for (T-092).
pub fn same_shape(copied: &Json, made: &Json) -> bool {
    fn shape(value: &Json) -> u8 {
        match value {
            Json::Null => 0,
            Json::Bool(_) => 1,
            Json::Number(_) => 2,
            Json::String(_) => 3,
            Json::Object(map) if map.contains_key("list") => 4,
            Json::Object(_) => 5,
            Json::Array(_) => 6,
        }
    }
    if shape(copied) != shape(made) {
        return false;
    }
    fn items(value: &Json) -> Option<&[Json]> {
        match value {
            Json::Array(items) => Some(items),
            Json::Object(map) => map.get("list").and_then(Json::as_array).map(Vec::as_slice),
            _ => None,
        }
    }
    match (items(copied), items(made)) {
        (Some(copied), Some(made)) => {
            copied.len() == made.len()
                && copied
                    .iter()
                    .zip(made)
                    .all(|(copied, made)| same_shape(copied, made))
        }
        _ => true,
    }
}

/// One atlas value as Python source: `None` for JSON null, numbers as written, text quoted, a tuple
/// `(a, b)` and a list `[a, b]` (the kit tells them apart; the atlas writes a list as `{"list": …}`).
pub fn py_record(value: &Json) -> String {
    let mut out = String::new();
    write_py(value, &mut out);
    out
}

fn write_py(value: &Json, out: &mut String) {
    let seq = |open: char, close: char, items: &[Json], out: &mut String| {
        out.push(open);
        for (i, item) in items.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            write_py(item, out);
        }
        // `(a,)` is the one-element tuple; a bare `(a)` would only be a value between brackets.
        if open == '(' && items.len() == 1 {
            out.push(',');
        }
        out.push(close);
    };
    match value {
        Json::Null => out.push_str("None"),
        Json::Bool(true) => out.push_str("True"),
        Json::Bool(false) => out.push_str("False"),
        Json::Number(number) => out.push_str(&number.to_string()),
        Json::String(text) => write_py_str(text, out),
        Json::Array(items) => seq('(', ')', items, out),
        Json::Object(map) => match map.get("list") {
            Some(Json::Array(items)) => seq('[', ']', items, out),
            // Not a Python container at all: keep the value visible as text, as records reads it.
            _ => write_py_str(&value.to_string(), out),
        },
    }
}

fn write_py_str(text: &str, out: &mut String) {
    out.push('"');
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            c => out.push(c),
        }
    }
    out.push('"');
}

/// Parses `<field> <value>` lines inside a core `override <kind>.<name> { … }` body.
/// Handles `//` comments, quoted strings, and nested `{}`, `()`, `[]` values without colliding with legacy
/// `uw_syntax` keywords (`faction`, `item`, `text`, `option`, `on`).
pub fn parse_record_fields(body: &str) -> Result<Vec<RecordField>, String> {
    let mut out = Vec::new();
    let bytes = body.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    let mut start = 0;
    let mut in_str = false;
    let mut escape = false;
    let mut depth = 0usize;
    let mut segments: Vec<(usize, usize)> = Vec::new();
    while i < len {
        let b = bytes[i];
        if in_str {
            if escape {
                escape = false;
            } else if b == b'\\' {
                escape = true;
            } else if b == b'"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'/' {
            if depth == 0 {
                segments.push((start, i));
                while i < len && bytes[i] != b'\n' {
                    i += 1;
                }
                if i < len {
                    i += 1;
                }
                start = i;
                continue;
            }
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        match b {
            b'"' => in_str = true,
            b'{' | b'(' | b'[' => depth += 1,
            b'}' | b')' | b']' => depth = depth.saturating_sub(1),
            b'\n' | b';' if depth == 0 => {
                segments.push((start, i));
                start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    if start < len {
        segments.push((start, len));
    }
    for (seg_start, seg_end) in segments {
        let raw = &body[seg_start..seg_end];
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let lead = raw.len() - raw.trim_start().len();
        let field_start = seg_start + lead;
        let field_end = field_start + trimmed.len();
        let name_len = trimmed
            .bytes()
            .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
            .count();
        if name_len == 0 {
            return Err(format!(
                "expected a field name in record override, found `{trimmed}`"
            ));
        }
        let name = trimmed[..name_len].to_owned();
        let value = trimmed[name_len..].trim().to_owned();
        if value.is_empty() {
            return Err(format!("field `{name}` has no value"));
        }
        let name_span = Span {
            start: field_start,
            end: field_start + name_len,
        };
        let field_span = Span {
            start: field_start,
            end: field_end,
        };
        out.push((name, value, name_span, field_span));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn printed_field_and_record_text() {
        assert_eq!(printed_field("  level 22"), Some("level"));
        assert_eq!(printed_field("level 22"), None);
        assert_eq!(printed_field("  level"), None);
        assert_eq!(record_text(&["a".into(), "b".into()]), "a\nb\n");
        assert_eq!(record_text(&[]), "\n");
    }

    #[test]
    fn set_part_replaces_appends_and_rejects_unpacked() {
        assert_eq!(
            set_part("  attributes {strength 10, agility 12}", "agility", "18").as_deref(),
            Some("  attributes {strength 10, agility 18}")
        );
        assert_eq!(
            set_part("  attributes {strength 10}", "agility", "18").as_deref(),
            Some("  attributes {strength 10, agility 18}")
        );
        assert_eq!(set_part("  level 22", "agility", "18"), None);
        assert_eq!(set_part("level {a 1}", "a", "2"), None);
    }

    #[test]
    fn same_shape_checks_kinds_and_nested_lengths() {
        assert!(same_shape(&json!(1), &json!(2)));
        assert!(!same_shape(&json!(1), &json!("x")));
        assert!(same_shape(
            &json!({"list":[1,"a"]}),
            &json!({"list":[9,"b"]})
        ));
        assert!(!same_shape(&json!({"list":[1]}), &json!({"list":[1,2]})));
        assert!(!same_shape(&json!({"list":[1]}), &json!([1])));
        assert!(!same_shape(&json!([1, 2]), &json!([1, "x"])));
    }

    #[test]
    fn py_record_writes_python_source() {
        assert_eq!(py_record(&Json::Null), "None");
        assert_eq!(py_record(&json!(true)), "True");
        assert_eq!(py_record(&json!(false)), "False");
        assert_eq!(py_record(&json!(22)), "22");
        assert_eq!(py_record(&json!("a\"b\nc\\d")), "\"a\\\"b\\nc\\\\d\"");
        assert_eq!(py_record(&json!([1, "x"])), "(1, \"x\")");
        assert_eq!(py_record(&json!([1])), "(1,)");
        assert_eq!(py_record(&json!({"list":[1,2]})), "[1, 2]");
        assert_eq!(py_record(&json!([])), "()");
    }

    #[test]
    fn parse_record_fields_splits_comments_strings_and_nesting() {
        let body = "level 22 // a comment ; still comment\nname \"A;B\"\nagility {strength 10, agility 12}\nitems [1; 2]";
        let fields = parse_record_fields(body).unwrap();
        let got: Vec<(&str, &str)> = fields
            .iter()
            .map(|(n, v, _, _)| (n.as_str(), v.as_str()))
            .collect();
        assert_eq!(
            got,
            vec![
                ("level", "22"),
                ("name", "\"A;B\""),
                ("agility", "{strength 10, agility 12}"),
                // A ';' inside brackets is not a separator (depth > 0).
                ("items", "[1; 2]"),
            ]
        );
        // Spans point at the name / whole trimmed field in the original body.
        let (name, _, name_span, field_span) = &fields[0];
        assert_eq!(&body[name_span.start..name_span.end], name);
        assert_eq!(&body[field_span.start..field_span.end], "level 22");
    }

    #[test]
    fn parse_record_fields_rejects_missing_value_and_bad_name() {
        assert!(
            parse_record_fields("level")
                .unwrap_err()
                .contains("field `level` has no value")
        );
        assert!(
            parse_record_fields("  !oops 1")
                .unwrap_err()
                .contains("expected a field name")
        );
        assert_eq!(
            parse_record_fields("  // only a comment\n").unwrap(),
            Vec::new()
        );
        assert_eq!(parse_record_fields("").unwrap(), Vec::new());
    }
}
