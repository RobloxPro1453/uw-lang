//! Native records as UW record text: every atlas entry is printed
//! as `<kind> <id> { <field> <value> … }` and parsed back to the identical atlas value.
//!
//! Round 1 is RAW: values are written exactly as the atlas holds them (no flag, reference or
//! packed-integer decoding). Field names and their order come from `kit-meta/records/<table>.toml`,
//! whose `source` points at the kit's layout comment for each field.
//!
//! A field may be typed (`ref:<table>`, `flags:<prefix>`, `bits`, `list:<type>`); its value then
//! prints readably and reads back to the identical atlas value, or stays raw when that check fails.

use serde_json::Value as Json;
use uw_atlas::{Atlas, Entry};

// SAL-A15: the schema reader (`Schema`/`Field`/`FlagEnum`/`BitPart` and the
// `Ty`/`parse_ty` type check) moved to `uw_atlas::schema`, keeping its own
// section apart from the SAL-A09 defaults types there. Re-exported here so
// every `uw_decomp::records::{Schema, Field, FlagEnum, BitPart}` path (and
// the in-crate printer/parser below) keeps working unchanged.
pub use uw_atlas::schema::{BitPart, Field, FlagEnum, Schema};
use uw_atlas::schema::{parse_ty, Ty};

use crate::{items, RawArg, RawOp};

pub mod form;

/// One value of a record, as the atlas holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    /// Decimal integer, arbitrary size; may be negative.
    Int(String),
    /// Decimal float, as the atlas wrote it (`0.9`, `1e-05`).
    Float(String),
    /// Text; printed quoted and escaped.
    Str(String),
    /// Bare identifier (`itm_x`, `fac_y`), printed as it is. The JSON literals `null`, `true` and
    /// `false` are carried here too, because the atlas value shape has no other case for them; a
    /// JSON string with the same text stays [`Value::Str`] and is printed quoted.
    Ident(String),
    /// Python list (atlas `{"list": […]}`).
    List(Vec<Value>),
    /// Python tuple (atlas JSON array).
    Tuple(Vec<Value>),
    /// Named values of one typed field: `{a 1, b 2}` (attributes, flags with a `rest`).
    Struct(Vec<(String, Value)>),
    /// An operation block, as the compiler handed it back; only [`parse_with_blocks`] builds one.
    Block(Json),
}

/// Reads an atlas value. `{"list": …}` is a Python list, a JSON array is a Python tuple.
pub fn from_json(v: &Json) -> Value {
    match v {
        Json::Null => Value::Ident("null".into()),
        Json::Bool(b) => Value::Ident(if *b { "true" } else { "false" }.into()),
        Json::Number(n) => {
            // `arbitrary_precision` (declared in this crate's Cargo.toml, not left to feature
            // unification through another crate) keeps the digits the atlas wrote; only the shape decides.
            let text = n.to_string();
            if text.contains(['.', 'e', 'E']) {
                Value::Float(text)
            } else {
                Value::Int(text)
            }
        }
        Json::String(s) => {
            if ident_like(s) {
                Value::Ident(s.clone())
            } else {
                Value::Str(s.clone())
            }
        }
        Json::Array(items) => Value::Tuple(items.iter().map(from_json).collect()),
        Json::Object(map) => match map.get("list") {
            Some(Json::Array(items)) => Value::List(items.iter().map(from_json).collect()),
            // The atlas only writes `{"list": …}`; keep any other object visible as text so a
            // record never turns silently exact.
            _ => Value::Str(v.to_string()),
        },
    }
}

/// Parses number text as JSON, after normalizing the integer part to JSON grammar
/// (`007` → `7`, `01.5` → `1.5`, `0` stays `0`). `None` when the text is not a decimal
/// number at all.
fn json_number(text: &str) -> Option<Json> {
    let (sign, rest) = match text.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", text),
    };
    let split = rest.find(['.', 'e', 'E']).unwrap_or(rest.len());
    let (int_part, tail) = rest.split_at(split);
    if int_part.is_empty() || !int_part.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let int_part = int_part.trim_start_matches('0');
    let int_part = if int_part.is_empty() { "0" } else { int_part };
    serde_json::from_str(&format!("{sign}{int_part}{tail}")).ok()
}

/// Writes a [`Value`] back as atlas JSON; the inverse of [`from_json`].
///
/// A number's text is normalized to JSON grammar first (a user-edited `007` or `01.5` is not
/// valid JSON), and anything that still does not parse becomes a JSON string instead of a
/// panic: the number token reader accepts leading zeros, and a panic on user input is never
/// the right answer.
pub fn to_json(v: &Value) -> Json {
    match v {
        Value::Int(text) | Value::Float(text) => {
            json_number(text).unwrap_or_else(|| Json::String(text.clone()))
        }
        Value::Str(s) => Json::String(s.clone()),
        Value::Ident(s) => match s.as_str() {
            "null" => Json::Null,
            "true" => Json::Bool(true),
            "false" => Json::Bool(false),
            _ => Json::String(s.clone()),
        },
        Value::List(items) => {
            let mut map = serde_json::Map::new();
            map.insert("list".into(), Json::Array(items.iter().map(to_json).collect()));
            Json::Object(map)
        }
        Value::Tuple(items) => Json::Array(items.iter().map(to_json).collect()),
        Value::Struct(pairs) => {
            let mut map = serde_json::Map::new();
            for (name, value) in pairs {
                map.insert(name.clone(), to_json(value));
            }
            Json::Object(map)
        }
        Value::Block(json) => json.clone(),
    }
}

/// Writes an operation block back as atlas JSON; the inverse of [`crate::parse_ops`] up to the
/// spellings that function normalises (list statements, one-element tuple operands).
pub fn ops_to_json(ops: &[RawOp]) -> Json {
    let statements = ops
        .iter()
        .map(|op| {
            let mut parts = Vec::with_capacity(1 + op.args.len());
            parts.push(Json::from(op.code));
            parts.extend(op.args.iter().map(|arg| match arg {
                RawArg::Int(n) => Json::from(*n),
                RawArg::Str(s) => Json::String(s.clone()),
            }));
            Json::Array(parts)
        })
        .collect();
    let mut map = serde_json::Map::new();
    map.insert("list".into(), Json::Array(statements));
    Json::Object(map)
}

/// A string that prints bare and reads back unchanged: `[a-z_][a-z0-9_]*`, not a JSON literal.
fn ident_like(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_ascii_lowercase() || c == '_' => {}
        _ => return false,
    }
    !matches!(s, "null" | "true" | "false") && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}


/// The id a record is printed with: the atlas id without the schema's prefix. Tables whose records
/// have no id in the kit (triggers, simple triggers, skins) use the record's index.
pub fn record_id(schema: &Schema, entry: &Entry) -> String {
    match entry.id.as_deref().or(entry.name.as_deref()) {
        Some(id) if !id.is_empty() => id.strip_prefix(&schema.id_prefix).unwrap_or(id).to_owned(),
        _ => entry.index.to_string(),
    }
}

/// The ref tag of a schema's table (`fac` for factions), if the atlas knows one.
fn ref_tag<'a>(atlas: &'a Atlas, schema: &Schema) -> Option<&'a str> {
    atlas.tables.get(&schema.table)?.ref_tag.as_deref()
}

/// The header a record prints: its project game name (`swadia`) when the atlas has one for the
/// reference `<ref_tag>_<bare id>` (`fac_kingdom_1`), the bare id otherwise (P5b).
fn printed_id(atlas: Option<&Atlas>, schema: &Schema, bare: &str) -> String {
    let Some(atlas) = atlas else { return bare.to_owned() };
    if let Some(name) = nameless(atlas, schema).find_map(|(n, name)| (n == bare).then_some(name)) {
        return name.to_owned();
    }
    let Some(tag) = ref_tag(atlas, schema) else { return bare.to_owned() };
    match atlas.game_name(&format!("{tag}_{bare}")) {
        Some(name) => name.to_owned(),
        None => bare.to_owned(),
    }
}

/// The kit keeps no names for the skins: each is known by its place, and by what it calls itself.
fn nameless<'a>(atlas: &'a Atlas, schema: &Schema) -> impl Iterator<Item = (String, &'a str)> {
    let entries = atlas.tables.get(&schema.table).into_iter().flat_map(|table| &table.entries);
    entries.filter(|entry| entry.id.is_none() && entry.name.is_none()).filter_map(|entry| Some((entry.index.to_string(), entry.value.get(0)?.as_str()?)))
}

/// The bare record id a parsed header names: a project header is the record's game name
/// (`faction swadia`), whose reference (`fac_kingdom_1`) belongs to this table (P5b). A header
/// that is not such a name stays what it is, and the caller reports it as before.
pub fn parsed_id(atlas: Option<&Atlas>, schema: &Schema, header: &str) -> String {
    let Some(atlas) = atlas else { return header.to_owned() };
    if let Some(place) = nameless(atlas, schema).find_map(|(n, name)| (name == header).then_some(n)) {
        return place;
    }
    let Some(reference) = atlas.reference_for(header) else { return header.to_owned() };
    let Some(tag) = ref_tag(atlas, schema) else { return header.to_owned() };
    match reference.strip_prefix(tag).and_then(|rest| rest.strip_prefix('_')) {
        Some(id) => id.to_owned(),
        None => header.to_owned(),
    }
}

/// A bare id reads back as one `word`; anything else (dialog `a:b`, string `x_=_y`) is quoted.
fn is_word(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-' | '+'))
}

/// The values of one record: the fields of its tuple, or the elements of its list.
fn record_values(value: &Json) -> Vec<Value> {
    match from_json(value) {
        Value::Tuple(values) | Value::List(values) => values,
        other => vec![other],
    }
}

/// Prints one atlas entry as record text: `<kind> <id> {`, one `name value` line per field, `}`.
///
/// Values past the schema's fields print as `field_<n>` (`n` is the 1-based position in the record).
/// This raw form does not decode field types; [`print_with_blocks`] does, given the atlas.
pub fn print(schema: &Schema, entry: &Entry) -> String {
    print_record(None, schema, entry, &[], &mut |_| unreachable!("no block paths were given"))
}

/// Prints one atlas entry like [`print`], but every value at a `paths` position prints as an
/// operation block: `ops {`, the block text `print_block` returns indented four more spaces, `}`.
///
/// A path counts list/tuple positions from the record value root, with `{"list": …}` wrappers not
/// counted, the same walk [`crate::extract`] uses. Values at no path keep their raw text. The header
/// prints the project game name (`faction swadia`) when the atlas has names installed (P5b).
pub fn print_with_blocks(
    atlas: &Atlas,
    schema: &Schema,
    entry: &Entry,
    paths: &[Vec<usize>],
    print_block: &mut dyn FnMut(&Json) -> String,
) -> String {
    print_record(Some(atlas), schema, entry, paths, print_block)
}

fn print_record(
    atlas: Option<&Atlas>,
    schema: &Schema,
    entry: &Entry,
    paths: &[Vec<usize>],
    print_block: &mut dyn FnMut(&Json) -> String,
) -> String {
    let bare = record_id(schema, entry);
    let id = printed_id(atlas, schema, &bare);
    let mut out = format!("{} ", schema.kind);
    if is_word(&id) {
        out.push_str(&id);
    } else {
        write_str(&id, &mut out);
    }
    out.push_str(" {\n");
    let fields = record_values(&entry.value).len();
    let seq = items(&entry.value);
    for i in 0..fields {
        let name = match schema.fields.get(i) {
            Some(field) => field.name.clone(),
            None => format!("field_{}", i + 1),
        };
        out.push_str("  ");
        out.push_str(&name);
        out.push(' ');
        let value = seq.and_then(|items| items.get(i)).unwrap_or(&entry.value);
        let under_block = paths.iter().any(|path| path.first() == Some(&i));
        let typed = match (atlas, schema.fields.get(i)) {
            (Some(atlas), Some(field)) if !under_block && field.ty != "raw" => {
                typed_value(atlas, field, &from_json(value))
            }
            _ => None,
        };
        match typed {
            Some(readable) => write_value(&readable, &mut out),
            None => write_json_value(value, &mut vec![i], paths, print_block, 2, &mut out),
        }
        out.push('\n');
    }
    out.push_str("}\n");
    out
}

/// Writes one atlas value, printing the value itself as an `ops { … }` block when `path` names
/// one of `paths` and recursing into lists and tuples otherwise.
fn write_json_value(
    value: &Json,
    path: &mut Vec<usize>,
    paths: &[Vec<usize>],
    print_block: &mut dyn FnMut(&Json) -> String,
    indent: usize,
    out: &mut String,
) {
    if paths.iter().any(|block| block == path) {
        write_block(&print_block(value), indent, out);
        return;
    }
    let (open, close, items) = match value {
        Json::Array(items) => ('(', ')', Some(items)),
        Json::Object(map) => match map.get("list").and_then(Json::as_array) {
            Some(items) => ('[', ']', Some(items)),
            None => (' ', ' ', None),
        },
        _ => (' ', ' ', None),
    };
    let Some(items) = items else {
        write_value(&from_json(value), out);
        return;
    };
    out.push(open);
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        path.push(i);
        write_json_value(item, path, paths, print_block, indent + 2, out);
        path.pop();
    }
    // A one-element tuple prints `(a)`, like [`write_seq`]: `(a,)` is refused by the core
    // reader, and this reader takes `(a)` as a one-tuple all the same.
    out.push(close);
}

/// `ops {`, the block text one level deeper, `}`.
fn write_block(text: &str, indent: usize, out: &mut String) {
    out.push_str("ops {\n");
    for line in text.lines() {
        if !line.is_empty() {
            out.push_str(&" ".repeat(indent + 4));
            out.push_str(line);
        }
        out.push('\n');
    }
    out.push_str(&" ".repeat(indent));
    out.push('}');
}

fn write_value(value: &Value, out: &mut String) {
    match value {
        Value::Int(text) | Value::Float(text) | Value::Ident(text) => out.push_str(text),
        Value::Str(text) => write_str(text, out),
        Value::List(items) => write_seq('[', ']', items, out),
        Value::Tuple(items) => write_seq('(', ')', items, out),
        Value::Struct(pairs) => write_struct(pairs, out),
        // Only `parse_with_blocks` builds one; printing takes blocks from the atlas by path
        // before it converts a value, so this is not reached by `print`.
        Value::Block(json) => out.push_str(&json.to_string()),
    }
}

fn write_struct(pairs: &[(String, Value)], out: &mut String) {
    out.push('{');
    for (i, (name, value)) in pairs.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        out.push_str(name);
        out.push(' ');
        write_value(value, out);
    }
    out.push('}');
}

/// A one-pair `rest` struct prints bare inside a list: `rest 123`, not `{rest 123}`.
fn is_rest_pair(value: &Value) -> Option<&Value> {
    match value {
        Value::Struct(pairs) if pairs.len() == 1 && pairs[0].0 == "rest" => Some(&pairs[0].1),
        _ => None,
    }
}

fn write_seq(open: char, close: char, items: &[Value], out: &mut String) {
    out.push(open);
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        match is_rest_pair(item) {
            Some(rest) => {
                out.push_str("rest ");
                write_value(rest, out);
            }
            None => write_value(item, out),
        }
    }
    // A one-element tuple prints `(a)`: this reader takes `(a)` as a one-tuple, and the core
    // reader refuses the trailing comma of `(a,)` outright.
    out.push(close);
}

fn write_str(text: &str, out: &mut String) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            _ => out.push(c),
        }
    }
    out.push('"');
}

/// Parses record text back into `(id, atlas value)`. Errors name the line. This raw form does not
/// decode field types; [`parse_with_blocks`] does, given the atlas.
pub fn parse(schema: &Schema, text: &str) -> Result<(String, Json), String> {
    parse_record(None, schema, text, None, &mut None)
}

/// Parses record text written by [`print_with_blocks`]: every `ops { … }` block is cut out
/// (strings and nested braces aware) and `compile` turns its inner text back into atlas JSON. A
/// header that is a project game name (`faction swadia`) reads back as the bare record id
/// (`kingdom_1`), which is what the project load and check match records by (P5b).
pub fn parse_with_blocks(
    atlas: &Atlas,
    schema: &Schema,
    text: &str,
    compile: &mut dyn FnMut(&str) -> Result<Json, String>,
) -> Result<(String, Json), String> {
    let mut unsaid = None;
    let read = parse_record(Some(atlas), schema, text, Some(compile), &mut unsaid)?;
    unsaid.map_or(Ok(read), Err)
}

/// [`parse_with_blocks`] of a record that may lack what it needs: then the message about that is the second answer, and
/// what else is wrong in it can be told first.
#[allow(clippy::type_complexity)]
pub fn parse_unfinished(
    atlas: &Atlas,
    schema: &Schema,
    text: &str,
    compile: &mut dyn FnMut(&str) -> Result<Json, String>,
) -> Result<((String, Json), Option<String>), String> {
    let mut unsaid = None;
    parse_record(Some(atlas), schema, text, Some(compile), &mut unsaid).map(|read| (read, unsaid))
}

/// The highest `field_<n>` a record may carry: the schema's own fields plus some slack (the kit
/// keeps a few trailing values that no schema names). Bounded so a typo cannot exhaust memory.
fn max_field_index(schema: &Schema) -> usize {
    schema.fields.len() + 64
}

#[allow(clippy::type_complexity)] // block-compile callback stays explicit in the parser API
fn parse_record<'t, 'c>(
    atlas: Option<&Atlas>,
    schema: &Schema,
    text: &'t str,
    compile: Option<&'c mut dyn FnMut(&str) -> Result<Json, String>>,
    unsaid: &mut Option<String>,
) -> Result<(String, Json), String> {
    let mut p = Parser::new(text, compile);
    p.skip_gaps();
    let kind_line = p.line;
    let kind = p.word();
    if kind != schema.kind {
        return Err(format!(
            "line {kind_line}: expected the record kind `{}`, found `{kind}`",
            schema.kind
        ));
    }
    p.skip_gaps();
    let id_line = p.line;
    let id = if p.peek() == Some('"') {
        p.string(id_line)?
    } else {
        p.word()
    };
    if id.is_empty() {
        return Err(format!("line {id_line}: expected the record id"));
    }
    if let Some(atlas) = atlas.filter(|_| p.compile.is_some())
        && let Some((id, values)) = form::parse_special(&mut p, atlas, schema, &id)?
    {
        let record = if schema.list { Value::List(values) } else { Value::Tuple(values) };
        return Ok((id, to_json(&record)));
    }
    p.skip_gaps();
    if p.peek() != Some('{') {
        let hint = if p.peek() == Some('"') { "; its texts go inside: `name \"…\"`" } else { "" };
        return Err(format!("line {}: expected `{{` after `{} {id}`{hint}", p.line, schema.kind));
    }
    p.bump();
    // A project header is the record's game name (`faction swadia`): the id is its bare record id.
    let id = parsed_id(atlas, schema, &id);

    let mut values: Vec<Option<Value>> = vec![None; schema.fields.len()];
    // flags said by a word of their own: the word, the field, the bits of all of them, and its own
    let mut alone: Vec<(String, usize, u64, u64)> = Vec::new();
    // where the record's triggers go, once one is read
    let mut member_at: Option<usize> = None;
    let mut text_line = 1;
    let close_line;
    loop {
        p.skip_gaps();
        match p.peek() {
            None => return Err(format!("line {}: expected `}}`", p.line)),
            Some('}') => {
                close_line = p.line;
                p.bump();
                break;
            }
            Some(_) => {}
        }
        let field_line = p.line;
        let name = p.word();
        if name.is_empty() {
            return Err(format!("line {field_line}: expected a field name"));
        }
        if name == "text" {
            text_line = field_line;
        }
        let known = schema
            .fields
            .iter()
            .position(|f| f.name == name)
            .or_else(|| schema.fields.iter().position(|f| form::short_name(schema, f) == name));
        // `volume 9`, one of a group of flags
        if let (None, Some(atlas), Some((at, group))) = (known, atlas, form::one_flag(schema, &name)) {
            p.skip_gaps();
            let value = p.value()?;
            let number = |value: &Value| if let Value::Int(n) = value { n.parse::<u64>().ok() } else { None };
            let named = |name: String| number(&constants_to_numbers(atlas, Value::Ident(name)));
            let mask = match &group.mask {
                toml::Value::String(name) => named(name.clone()),
                other => other.as_integer().and_then(|n| u64::try_from(n).ok()),
            };
            let bits = number(&value).and_then(|n| if n == 0 { Some(0) } else { named(format!("{}{n}", group.prefix)) });
            let (Some(mask), Some(bits)) = (mask, bits) else {
                return Err(format!("line {field_line}: `{name}` is a whole number from 0 to 15"));
            };
            if alone.iter().any(|(said, ..)| *said == name) {
                return Err(format!("line {field_line}: field `{name}` appears twice"));
            }
            alone.push((name, at, mask, bits));
            continue;
        }
        let one = known.is_none().then(|| form::one_of_many(schema, &name)).flatten().filter(|_| atlas.is_some());
        let known = known.or(one);
        if let Some(atlas) = atlas.filter(|_| known.is_none()) {
            let next = values.iter().rposition(Option::is_some).map_or(0, |last| last + 1);
            if let Some((index, value, many)) = form::parse_member(&mut p, atlas, schema, &name, member_at.unwrap_or(next))? {
                if index >= values.len() {
                    values.resize(index + 1, None);
                }
                match (&mut values[index], many) {
                    (Some(Value::List(items)), true) => items.push(value),
                    (slot @ None, true) => *slot = Some(Value::List(vec![value])),
                    (slot @ None, false) => *slot = Some(value),
                    _ => return Err(format!("line {field_line}: `{name}` appears twice")),
                }
                member_at = Some(index);
                continue;
            }
        }
        p.skip_gaps();
        if p.peek() == Some('}') {
            return Err(format!("line {field_line}: field `{name}` has no value"));
        }
        let index = match known {
            // one more of the same
            Some(index) if schema.fields[index].again && values[index].is_some() => values.iter().rposition(Option::is_some).map_or(index, |last| last + 1),
            Some(index) => index,
            None => match name.strip_prefix("field_").and_then(|n| n.parse::<usize>().ok()) {
                Some(n) if n >= 1 && n <= max_field_index(schema) => n - 1,
                // A wild index would resize the value vector to it, so refuse it before the resize.
                Some(n) if n >= 1 => {
                    return Err(format!(
                        "line {field_line}: field `{name}` is past the {limit} values a record of \
                         `{}` may have",
                        schema.kind,
                        limit = max_field_index(schema)
                    ))
                }
                _ if atlas.is_some() => {
                    let names = || schema.fields.iter().map(|field| form::short_name(schema, field)).filter(|name| *name != "id");
                    let near = uw_atlas::near::near(&name, names());
                    let there = if near.is_empty() { names().collect() } else { near };
                    let there: Vec<String> = there.iter().map(|name| format!("`{name}`")).collect();
                    return Err(format!("line {field_line}: unknown field `{name}`; there is {}", there.join(", ")));
                }
                _ => return Err(format!("line {field_line}: unknown field `{name}`")),
            },
        };
        let mut value = p.value()?;
        if one.is_some() {
            value = Value::List(vec![value]);
        }
        if let Some(field) = schema.fields.get(index).or(schema.fields.last().filter(|last| last.again)) {
            value = form::without_names(field, value).map_err(|wrong| format!("line {field_line}: `{name}` {wrong}"))?;
        }
        if atlas.is_some_and(uw_atlas::Atlas::speaks)
            && let Some(field) = schema.fields.get(index)
            && let Ok(Ty::List(each)) = parse_ty(&field.ty, field)
            && let Ty::Tuple(parts) = *each
        {
            value = in_parts(&parts, value).map_err(|wrong| format!("line {field_line}: `{name}` {wrong}"))?;
        }
        if let Some(atlas) = atlas {
            let field = schema.fields.get(index);
            let ty = field.filter(|field| field.name != "id" && atlas.speaks()).and_then(|field| Some((field, parse_ty(&field.ty, field).ok()?)));
            // what a player reads; the name of a picture may stand bare
            let read = ty.as_ref().is_some_and(|(field, ty)| matches!(ty, Ty::Text) && ["name", "plural_name"].contains(&form::short_name(schema, field)));
            // the game has a few that are called as they are named (`knight_1_1_wife`)
            if let (true, Value::Ident(said)) = (read, &value)
                && !said.contains('_')
                && (*said != id || !atlas.tables.get(&schema.table).is_some_and(|table| table.entries.iter().any(|entry| entry.name.as_deref() == Some(&id))))
            {
                return Err(format!("line {field_line}: `{name}` is a text, which stands between quotes: `'{said}'`; the name of a constant cannot stand for it"));
            }
            if let Some(wrong) = ty.and_then(|(field, ty)| wrong_kind(atlas, &ty, field, &value)) {
                return Err(format!("line {field_line}: `{name}` {wrong}"));
            }
            if let Some(field) = field.filter(|field| field.ty != "raw") {
                match encode_field(atlas, field, &value) {
                    Some(encoded) => value = encoded,
                    None if atlas.speaks()
                        && let Some(wrong) = parse_ty(&field.ty, field).ok().and_then(|ty| wrong_part(atlas, &ty, field, &value)) =>
                    {
                        return Err(format!("line {field_line}: `{name}` {wrong}"));
                    }
                    None if holds_struct(&value) => {
                        return Err(format!("line {field_line}: a part of `{name}` has a name or a value it cannot have, or is said twice"));
                    }
                    None => {}
                }
            }
            if field.is_none_or(|field| field.name != "id" && field.ty != "text") {
                value = constants_to_numbers(atlas, value);
            }
        }
        if index < values.len() && values[index].is_some() {
            return Err(format!("line {field_line}: field `{name}` appears twice"));
        }
        if index >= values.len() {
            values.resize(index + 1, None);
        }
        values[index] = Some(value);
    }

    if atlas.is_some() && schema.table == "menus" {
        form::menu_text(&mut p, schema, &mut values, text_line)?;
    }
    if let Some(slot @ None) = values.first_mut()
        && schema.fields.first().is_some_and(|field| form::short_name(schema, field) == "id")
        && atlas.is_some()
    {
        *slot = Some(Value::Str(atlas.map_or_else(|| id.clone(), |atlas| nameless(atlas, schema).find_map(|(n, name)| (n == id).then(|| name.to_owned())).unwrap_or_else(|| id.clone()))));
    }
    for (_, at, mask, bits) in alone {
        let all = match &values[at] {
            Some(Value::Int(n)) => n.parse::<u64>().map_err(|_| format!("line {close_line}: these flags are no number"))?,
            _ => 0,
        };
        values[at] = Some(Value::Int((all & !mask | bits).to_string()));
    }
    let last = values.iter().rposition(Option::is_some).unwrap_or(0);
    for (i, slot) in values.iter_mut().enumerate() {
        let Some(field) = schema.fields.get(i).filter(|field| slot.is_none() && (!field.optional || i < last)) else {
            continue;
        };
        *slot = form::default_of(field);
    }
    if atlas.is_some() {
        form::unsaid(schema, &mut values);
        let needed = |(i, slot): (usize, &Option<Value>)| schema.fields.get(i).filter(|field| slot.is_none() && !field.optional);
        let missing: Vec<String> = values.iter().enumerate().filter_map(needed).map(|field| format!("`{}`", form::short_name(schema, field))).collect();
        if !missing.is_empty() {
            *unsaid = Some(format!("line {close_line}: this {} still needs {}; any other one of Native's shows how they look", schema.kind, missing.join(", ")));
            let empty = |(i, slot): (usize, &mut Option<Value>)| *slot = slot.take().or_else(|| schema.fields.get(i).filter(|field| !field.optional).map(|_| Value::Int("0".to_owned())));
            values.iter_mut().enumerate().for_each(empty);
        }
    }
    for (i, slot) in values.iter().enumerate() {
        if slot.is_none() {
            let optional = schema.fields.get(i).is_some_and(|f| f.optional);
            if !optional {
                let name = schema.fields.get(i).map(|f| f.name.as_str()).unwrap_or("?");
                return Err(format!("line {close_line}: missing required field `{name}`"));
            }
        }
    }
    // An optional field may only be absent at the end: a hole before a present field would slide
    // every later value one slot down and build a record with the wrong values.
    let last = values.iter().rposition(Option::is_some).unwrap_or(0);
    if let Some(hole) = values.iter().take(last).position(Option::is_none) {
        let name = schema.fields.get(hole).map(|f| f.name.as_str()).unwrap_or("?");
        return Err(format!(
            "line {close_line}: optional field `{name}` is missing before a later field; only trailing \
             optional fields may be left out"
        ));
    }
    // Absent optional trailing fields are simply not part of the value.
    while matches!(values.last(), Some(None)) {
        values.pop();
    }
    let items: Vec<Value> = values.into_iter().flatten().collect();
    let record = if schema.list { Value::List(items) } else { Value::Tuple(items) };
    Ok((id, to_json(&record)))
}

fn holds_struct(value: &Value) -> bool {
    match value {
        Value::Struct(_) => true,
        Value::List(items) | Value::Tuple(items) => items.iter().any(holds_struct),
        _ => false,
    }
}

/// `mtef_visitor_source|mtef_team_1` where a number goes. A record's own name (`skl_leadership`) stays a name,
/// even when a header has a number of that name too.
fn constants_to_numbers(atlas: &Atlas, value: Value) -> Value {
    let each = |items: Vec<Value>| items.into_iter().map(|item| constants_to_numbers(atlas, item)).collect();
    match value {
        // `s0` is a text register in a block printed raw, though a header has a number `s0` too
        Value::Ident(name) if name.strip_prefix('s').is_some_and(|n| n.parse::<u32>().is_ok()) => Value::Ident(name),
        Value::Ident(name) => match form::constants_value(atlas, &name).filter(|_| atlas.resolve_ref(&name).is_none()) {
            Some(number) => Value::Int(number),
            None => Value::Ident(name),
        },
        Value::List(items) => Value::List(each(items)),
        Value::Tuple(items) => Value::Tuple(each(items)),
        other => other,
    }
}

/// One printed text left at most per failing record kind; enough to see what broke.
const FIRST_FAILURES: usize = 5;

/// How one table's records did, in the style of the operation round-trip measure.
#[derive(Debug, Clone, Default)]
pub struct TableReport {
    pub records: usize,
    pub exact: usize,
    pub failed: usize,
    /// Schema fields with a readable type (`ref:`, `flags:`, `bits`, `list:`).
    pub typed_fields: usize,
    /// Schema fields in all.
    pub fields: usize,
    /// Values printed raw: raw fields, block-path fields and typed fallbacks.
    pub raw_rest: usize,
    /// The first few failures, with the record id.
    pub first_failures: Vec<String>,
}

impl TableReport {
    fn fail(&mut self, message: String) {
        self.failed += 1;
        if self.first_failures.len() < FIRST_FAILURES {
            self.first_failures.push(message);
        }
    }
}

/// Prints and parses every record of the schema's table and counts the exact round-trips.
pub fn roundtrip_table(atlas: &Atlas, schema: &Schema) -> TableReport {
    let mut report = TableReport {
        fields: schema.fields.len(),
        typed_fields: schema.fields.iter().filter(|field| field.ty != "raw").count(),
        ..Default::default()
    };
    let Some(table) = atlas.tables.get(&schema.table) else {
        report.failed += 1;
        report.first_failures.push(format!("no table `{}` in the atlas", schema.table));
        return report;
    };
    for entry in &table.entries {
        report.records += 1;
        let label = record_id(schema, entry);
        report.raw_rest += raw_values(atlas, schema, entry, &[]);
        let text = print_record(Some(atlas), schema, entry, &[], &mut |_| unreachable!("no blocks"));
        match parse_record(Some(atlas), schema, &text, None, &mut None) {
            Ok((id, value)) if id == label && value == entry.value => report.exact += 1,
            Ok(_) => report.fail(format!("{label}: print/parse changed the record value")),
            Err(e) => report.fail(format!("{label}: {e}")),
        }
    }
    report
}

/// How many values of `entry` print raw: raw fields, block-path fields and typed fields whose
/// decode did not encode back exactly.
pub fn raw_values(atlas: &Atlas, schema: &Schema, entry: &Entry, paths: &[Vec<usize>]) -> usize {
    let seq = items(&entry.value);
    let mut count = 0;
    for i in 0..record_values(&entry.value).len() {
        let value = seq.and_then(|items| items.get(i)).unwrap_or(&entry.value);
        let typed = match schema.fields.get(i) {
            Some(field) if field.ty != "raw" && !paths.iter().any(|path| path.first() == Some(&i)) => {
                typed_value(atlas, field, &from_json(value)).is_some()
            }
            _ => false,
        };
        if !typed {
            count += 1;
        }
    }
    count
}

/// Like [`roundtrip_table`], but every operation block at a `blocks` path prints as `ops { … }`
/// through `print_block` and reads back through `compile`. `blocks` may hold other tables'
/// blocks; only those whose table matches the schema are used.
pub fn roundtrip_table_with_blocks(
    atlas: &Atlas,
    schema: &Schema,
    blocks: &[crate::Block],
    print_block: &mut dyn FnMut(&Json) -> String,
    compile: &mut dyn FnMut(&str) -> Result<Json, String>,
) -> TableReport {
    let mut report = TableReport {
        fields: schema.fields.len(),
        typed_fields: schema.fields.iter().filter(|field| field.ty != "raw").count(),
        ..TableReport::default()
    };
    let Some(table) = atlas.tables.get(&schema.table) else {
        report.failed += 1;
        report.first_failures.push(format!("no table `{}` in the atlas", schema.table));
        return report;
    };
    let mut by_entry: std::collections::BTreeMap<usize, Vec<Vec<usize>>> = Default::default();
    for block in blocks.iter().filter(|block| block.table == schema.table) {
        by_entry.entry(block.index).or_default().push(block.path.clone());
    }
    for entry in &table.entries {
        report.records += 1;
        let label = record_id(schema, entry);
        let paths = by_entry.get(&entry.index).map(Vec::as_slice).unwrap_or(&[]);
        report.raw_rest += raw_values(atlas, schema, entry, paths);
        let text = print_with_blocks(atlas, schema, entry, paths, &mut *print_block);
        match parse_with_blocks(atlas, schema, &text, &mut *compile) {
            Ok((id, value)) if id == label => {
                match first_difference(&entry.value, &value, &mut Vec::new(), paths) {
                    None => report.exact += 1,
                    Some(diff) => {
                        report.fail(format!("{label}: print/parse changed the record value: {diff}"));
                    }
                }
            }
            Ok(_) => report.fail(format!("{label}: print/parse read another record id")),
            Err(e) => report.fail(format!("{label}: {e}")),
        }
    }
    report
}

/// `None` when `got` is the same record as `want`, comparing operation blocks at `paths` as
/// operations (the measure `roundtrip_table_with_blocks` uses); otherwise the first difference.
pub fn record_difference(want: &Json, got: &Json, paths: &[Vec<usize>]) -> Option<String> {
    first_difference(want, got, &mut Vec::new(), paths)
}

/// The first value `got` changed from `want`, described for a report; `None` when they are the
/// same record. At a block path the operations must match (the atlas spellings `parse_ops`
/// normalises are compared through it); elsewhere the value and the Python list-versus-tuple
/// shape must be identical.
fn first_difference(
    want: &Json,
    got: &Json,
    path: &mut Vec<usize>,
    paths: &[Vec<usize>],
) -> Option<String> {
    if paths.iter().any(|block| block == path) {
        let (want, got) = (crate::parse_ops(want), crate::parse_ops(got));
        return (want != got).then(|| format!("{path:?}: operations {want:?} became {got:?}"));
    }
    match (want, got) {
        (Json::Array(want_items), Json::Array(got_items)) => {
            first_item_difference(want_items, got_items, path, paths)
        }
        (Json::Object(want_map), Json::Object(got_map)) => match (want_map.get("list"), got_map.get("list")) {
            (Some(Json::Array(want_items)), Some(Json::Array(got_items)))
                if want_map.len() == 1 && got_map.len() == 1 =>
            {
                first_item_difference(want_items, got_items, path, paths)
            }
            _ => (want != got).then(|| format!("{path:?}: {} became {}", preview(want), preview(got))),
        },
        _ => (want != got).then(|| format!("{path:?}: {} became {}", preview(want), preview(got))),
    }
}

fn first_item_difference(
    want: &[Json],
    got: &[Json],
    path: &mut Vec<usize>,
    paths: &[Vec<usize>],
) -> Option<String> {
    if want.len() != got.len() {
        return Some(format!("{path:?}: {} values became {}", want.len(), got.len()));
    }
    for (i, (want, got)) in want.iter().zip(got).enumerate() {
        path.push(i);
        let found = first_difference(want, got, path, paths);
        path.pop();
        if found.is_some() {
            return found;
        }
    }
    None
}

/// JSON text for a failure line, cut short so a huge block does not flood the report.
fn preview(value: &Json) -> String {
    let text = value.to_string();
    if text.chars().count() <= 160 {
        text
    } else {
        format!("{}…", text.chars().take(160).collect::<String>())
    }
}

/// Character reader that keeps the line number, so errors can name it.
#[allow(clippy::type_complexity)] // block-compile callback stays explicit in the parser API
struct Parser<'t, 'c> {
    chars: std::str::Chars<'t>,
    peeked: Option<char>,
    line: usize,
    /// 1-based column of the next character to read.
    col: usize,
    /// Open `[`/`(`/`{` nesting of [`Parser::value`]; capped so a hostile record
    /// text (`[[[[…`) errors instead of overflowing the stack (an abort, not a panic).
    depth: usize,
    /// Reads an `ops { … }` body back; `None` in the plain [`parse`], which has no blocks.
    compile: Option<&'c mut dyn FnMut(&str) -> Result<Json, String>>,
    /// A menu's `on open`, kept until the menu's text is known: the text may say `{center.name}`.
    open: Option<form::Code>,
    /// The moment whose block is being read, with the names given to what the game hands over.
    moment: Option<(String, Vec<String>)>,
}

/// Deepest list/tuple/struct nesting a record value may carry. Real records nest
/// a handful of levels; this is generous headroom, not a format limit anyone hits.
const MAX_VALUE_DEPTH: usize = 256;

impl<'t, 'c> Parser<'t, 'c> {
    #[allow(clippy::type_complexity)] // block-compile callback stays explicit in the parser API
    fn new(text: &'t str, compile: Option<&'c mut dyn FnMut(&str) -> Result<Json, String>>) -> Self {
        Parser { chars: text.chars(), peeked: None, line: 1, col: 1, depth: 0, compile, open: None, moment: None }
    }

    fn peek(&mut self) -> Option<char> {
        if self.peeked.is_none() {
            self.peeked = self.chars.next();
        }
        self.peeked
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek();
        self.peeked = None;
        if c == Some('\n') {
            self.line += 1;
            self.col = 1;
        } else if c.is_some() {
            self.col += 1;
        }
        c
    }

    /// Whitespace, the record separators (`,` `;`) and `//` comments.
    fn skip_gaps(&mut self) {
        while let Some(c) = self.peek() {
            if c.is_whitespace() || c == ',' || c == ';' {
                self.bump();
            } else if c == '/' && self.chars.clone().next() == Some('/') {
                while self.peek().is_some_and(|c| c != '\n') {
                    self.bump();
                }
            } else {
                break;
            }
        }
    }

    /// Whitespace only; a pair inside a list is `rest 123` without a comma.
    fn skip_spaces(&mut self) {
        while let Some(c) = self.peek() {
            if c.is_whitespace() {
                self.bump();
            } else {
                break;
            }
        }
    }

    /// A bare token: a field name, a kind, an id, or a number / identifier value.
    fn word(&mut self) -> String {
        let mut word = String::new();
        while let Some(c) = self.peek() {
            if c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-' | '+') {
                word.push(c);
                self.bump();
            } else {
                break;
            }
        }
        word
    }

    /// A quoted string; the opening quote is next.
    fn string(&mut self, line: usize) -> Result<String, String> {
        self.bump();
        let mut text = String::new();
        loop {
            match self.bump() {
                None => return Err(format!("line {line}: unterminated string")),
                Some('"') => return Ok(text),
                Some('\\') => match self.bump() {
                    Some('"') => text.push('"'),
                    Some('\\') => text.push('\\'),
                    Some('n') => text.push('\n'),
                    Some(c) => return Err(format!("line {}: unknown escape `\\{c}`", self.line)),
                    None => return Err(format!("line {line}: unterminated string")),
                },
                Some(c) => text.push(c),
            }
        }
    }

    fn value(&mut self) -> Result<Value, String> {
        let opens = matches!(self.peek(), Some('[' | '(' | '{'));
        if opens {
            self.depth += 1;
            if self.depth > MAX_VALUE_DEPTH {
                return Err(format!(
                    "line {}: value nested too deeply (over {MAX_VALUE_DEPTH} levels)",
                    self.line
                ));
            }
        }
        let result = self.value_inner();
        if opens {
            self.depth -= 1;
        }
        result
    }

    fn value_inner(&mut self) -> Result<Value, String> {
        let line = self.line;
        match self.peek() {
            None => Err(format!("line {line}: expected a value")),
            Some('"') => Ok(Value::Str(self.string(line)?)),
            Some('[') => {
                self.bump();
                Ok(Value::List(self.items(']')?))
            }
            Some('(') => {
                self.bump();
                Ok(Value::Tuple(self.items(')')?))
            }
            Some('{') => {
                self.bump();
                Ok(Value::Struct(self.pairs()?))
            }
            Some(_) => {
                let mut word = self.word();
                if word.is_empty() {
                    return Err(format!("line {line}: expected a value"));
                }
                while self.peek() == Some('|') {
                    self.bump();
                    word.push('|');
                    word.push_str(&self.word());
                }
                if word == "ops" && self.compile.is_some() {
                    self.skip_gaps();
                    if self.peek() == Some('{') {
                        self.bump();
                        // Where the body starts: a compile error's line/column is relative to it.
                        let (open_line, open_col) = (self.line, self.col);
                        let inner = self.block_text()?;
                        let compile = self.compile.as_mut().expect("checked just above");
                        return compile(&inner)
                            .map(Value::Block)
                            .map_err(|error| shift_position(error, open_line, open_col));
                    }
                }
                Ok(number_or_ident(&word))
            }
        }
    }

    /// The values of a list `[…]` or tuple `(…)`; the opening bracket is already read.
    fn items(&mut self, close: char) -> Result<Vec<Value>, String> {
        let mut items = Vec::new();
        loop {
            self.skip_gaps();
            match self.peek() {
                None => return Err(format!("line {}: expected `{close}`", self.line)),
                Some(c) if c == close => {
                    self.bump();
                    return Ok(items);
                }
                Some(_) => {
                    let value = self.value()?;
                    // A flag `rest` is one pair, written `rest 123` without a comma.
                    if value == Value::Ident("rest".into()) {
                        self.skip_spaces();
                        if !matches!(self.peek(), None | Some(',') | Some(';')) && self.peek() != Some(close) {
                            let rest = self.value()?;
                            items.push(Value::Struct(vec![("rest".into(), rest)]));
                            continue;
                        }
                    }
                    items.push(value);
                }
            }
        }
    }

    /// The pairs of `{name value, …}`; the opening brace is already read.
    fn pairs(&mut self) -> Result<Vec<(String, Value)>, String> {
        let mut pairs = Vec::new();
        loop {
            self.skip_gaps();
            match self.peek() {
                None => return Err(format!("line {}: expected `}}`", self.line)),
                Some('}') => {
                    self.bump();
                    return Ok(pairs);
                }
                Some(_) => {}
            }
            let line = self.line;
            let name = self.word();
            if name.is_empty() {
                return Err(format!("line {line}: expected a field name"));
            }
            self.skip_gaps();
            if self.peek() == Some('}') {
                return Err(format!("line {line}: field `{name}` has no value"));
            }
            let value = self.value()?;
            pairs.push((name, value));
        }
    }

    /// The body of `ops { … }`; the opening brace is already read. Stops at the matching `}`,
    /// ignoring braces inside strings, and returns the text between the braces.
    fn block_text(&mut self) -> Result<String, String> {
        let open_line = self.line;
        let mut text = String::new();
        let mut depth = 0usize;
        let mut quoted = false;
        loop {
            match self.bump() {
                None => return Err(format!("line {open_line}: unterminated `ops {{` block")),
                Some(c) if quoted => {
                    text.push(c);
                    if c == '\\' {
                        // The escaped character is part of the string; keep it verbatim.
                        match self.bump() {
                            Some(escaped) => text.push(escaped),
                            None => {
                                return Err(format!("line {open_line}: unterminated `ops {{` block"));
                            }
                        }
                    } else if c == '"' {
                        quoted = false;
                    }
                }
                Some('"') => {
                    quoted = true;
                    text.push('"');
                }
                Some('{') => {
                    depth += 1;
                    text.push('{');
                }
                Some('}') if depth == 0 => return Ok(text),
                Some('}') => {
                    depth -= 1;
                    text.push('}');
                }
                Some(c) => text.push(c),
            }
        }
    }
}

/// Shifts a `line N[:C]: message` from an `ops` body to the record's own lines and columns. An error
/// on the body's first line also shifts the column (the body starts right after `{`).
fn shift_position(error: String, open_line: usize, open_col: usize) -> String {
    let Some(rest) = error.strip_prefix("line ") else { return error };
    let Some((line, tail)) = rest.split_once(':') else { return error };
    let Ok(line) = line.parse::<usize>() else { return error };
    let line = open_line + line - 1;
    let (column, tail) = match tail.split_once(':') {
        Some((column, tail)) if !column.is_empty() && column.chars().all(|c| c.is_ascii_digit()) => {
            (Some(column.parse::<usize>().unwrap_or(1)), tail)
        }
        _ => (None, tail),
    };
    match column {
        Some(column) if line == open_line => {
            format!("line {line}:{}:{tail}", open_col + column - 1)
        }
        Some(column) => format!("line {line}:{column}:{tail}"),
        None => format!("line {line}:{tail}"),
    }
}

/// A bare token is a decimal number when the whole token is one, an identifier otherwise.
fn number_or_ident(word: &str) -> Value {
    match number(word).or_else(|| form::from_hex(word).map(Value::Int)) {
        Some(value) => value,
        None => Value::Ident(word.to_owned()),
    }
}

fn number(word: &str) -> Option<Value> {
    let b = word.as_bytes();
    let mut i = 0;
    if b.first() == Some(&b'-') {
        i += 1;
    }
    let digits = i;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    if i == digits {
        return None;
    }
    let mut float = false;
    if b.get(i) == Some(&b'.') {
        i += 1;
        let digits = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        if i == digits {
            return None;
        }
        float = true;
    }
    if matches!(b.get(i), Some(b'e' | b'E')) {
        i += 1;
        if matches!(b.get(i), Some(b'+' | b'-')) {
            i += 1;
        }
        let digits = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        if i == digits {
            return None;
        }
        float = true;
    }
    if i != b.len() {
        return None;
    }
    Some(if float { Value::Float(word.to_owned()) } else { Value::Int(word.to_owned()) })
}

/// A readable value for a typed field, checked both ways: `None` (the field prints raw) when the
/// readable form does not encode back to exactly the atlas value.
fn typed_value(atlas: &Atlas, field: &Field, original: &Value) -> Option<Value> {
    let ty = parse_ty(&field.ty, field).ok()?;
    let readable = decode_ty(atlas, &ty, field, original)?;
    let back = encode_ty(atlas, &ty, field, &readable)?;
    (back == *original).then_some(readable)
}

/// Each thing of a list has several parts. One that says only the first of two has nothing special about it:
/// `['my_horn']` is `[('my_horn', 0)]`.
fn in_parts(parts: &[Ty], value: Value) -> Result<Value, String> {
    let short = matches!(parts, [Ty::Text, Ty::NumberRaw]);
    let items = match value {
        Value::List(items) => items,
        Value::Str(_) if short => vec![value],
        other => return Ok(other),
    };
    let whole = |item| match item {
        Value::Str(_) if short => Ok(Value::Tuple(vec![item, Value::Int("0".into())])),
        Value::Ident(name) if short => Err(format!("holds texts, which stand between quotes: `'{name}'`")),
        Value::Int(_) | Value::Float(_) | Value::Str(_) | Value::Ident(_) => Err(format!("is a list, and each thing in it has {} parts in brackets of its own: `[(…, …), (…, …)]`", parts.len())),
        other => Ok(other),
    };
    Ok(Value::List(items.into_iter().map(whole).collect::<Result<_, _>>()?))
}

/// The atlas value a printed readable field reads back to; `None` keeps the parsed value as it is.
fn encode_field(atlas: &Atlas, field: &Field, value: &Value) -> Option<Value> {
    let ty = parse_ty(&field.ty, field).ok()?;
    encode_ty(atlas, &ty, field, value)
}

fn decode_ty(atlas: &Atlas, ty: &Ty, field: &Field, value: &Value) -> Option<Value> {
    match ty {
        // `number_milli` is carried as the atlas wrote it (whole `90` or decimal `0.9` alike):
        // thousandths are the core checker's/lowering's boundary, not the atlas storage form.
        Ty::Raw | Ty::Text | Ty::NumberRaw | Ty::NumberMilli => Some(value.clone()),
        Ty::Bool => match value {
            Value::Int(text) if text == "0" => Some(Value::Ident("false".into())),
            Value::Int(text) if text == "1" => Some(Value::Ident("true".into())),
            Value::Ident(text) if text == "true" || text == "false" => Some(value.clone()),
            _ => None,
        },
        Ty::Ref(table) => decode_ref(atlas, table, field, value),
        Ty::Flags(prefixes) => decode_flags(atlas, field, prefixes, value),
        Ty::Bits => decode_bits(atlas, field, value),
        Ty::List(inner) => match value {
            Value::List(items) => Some(Value::List(decode_items(atlas, inner, field, items)?)),
            Value::Tuple(items) => Some(Value::Tuple(decode_items(atlas, inner, field, items)?)),
            _ => None,
        },
        Ty::Tuple(elems) => match value {
            Value::Tuple(items) if items.len() == elems.len() => {
                Some(Value::Tuple(decode_tuple(atlas, elems, field, items)?))
            }
            Value::List(items) if items.len() == elems.len() => {
                Some(Value::List(decode_tuple(atlas, elems, field, items)?))
            }
            _ => None,
        },
    }
}

fn decode_tuple(atlas: &Atlas, elems: &[Ty], field: &Field, items: &[Value]) -> Option<Vec<Value>> {
    elems.iter().zip(items).map(|(ty, item)| decode_ty(atlas, ty, field, item)).collect()
}

fn encode_ty(atlas: &Atlas, ty: &Ty, field: &Field, value: &Value) -> Option<Value> {
    match ty {
        Ty::Raw | Ty::Text | Ty::NumberRaw => Some(value.clone()),
        Ty::Bool => match value {
            Value::Ident(text) if text == "false" => Some(Value::Int("0".into())),
            Value::Ident(text) if text == "true" => Some(Value::Int("1".into())),
            Value::Int(text) if text == "0" || text == "1" => Some(value.clone()),
            _ => None,
        },
        Ty::NumberMilli => Some(value.clone()),
        // a number written as it is, beside parts that have names
        Ty::Ref(_) | Ty::Flags(_) | Ty::Bits if atlas.speaks() && matches!(value, Value::Int(_)) => Some(value.clone()),
        Ty::Ref(table) => encode_ref(atlas, table, field, value),
        Ty::Flags(prefixes) => encode_flags(atlas, field, prefixes, value),
        Ty::Bits => encode_bits(atlas, field, value),
        Ty::List(inner) => match value {
            Value::List(items) => Some(Value::List(encode_items(atlas, inner, field, items)?)),
            Value::Tuple(items) => Some(Value::Tuple(encode_items(atlas, inner, field, items)?)),
            _ => None,
        },
        Ty::Tuple(elems) => match value {
            Value::Tuple(items) if items.len() == elems.len() => {
                Some(Value::Tuple(encode_tuple(atlas, elems, field, items)?))
            }
            Value::List(items) if items.len() == elems.len() => {
                Some(Value::List(encode_tuple(atlas, elems, field, items)?))
            }
            _ => None,
        },
    }
}

fn encode_tuple(atlas: &Atlas, elems: &[Ty], field: &Field, items: &[Value]) -> Option<Vec<Value>> {
    elems.iter().zip(items).map(|(ty, item)| encode_ty(atlas, ty, field, item)).collect()
}

fn decode_items(atlas: &Atlas, ty: &Ty, field: &Field, items: &[Value]) -> Option<Vec<Value>> {
    items.iter().map(|item| decode_ty(atlas, ty, field, item)).collect()
}

fn encode_items(atlas: &Atlas, ty: &Ty, field: &Field, items: &[Value]) -> Option<Vec<Value>> {
    items.iter().map(|item| encode_ty(atlas, ty, field, item)).collect()
}

/// The integer a field's `none` names, when it holds one.
fn field_none(field: &Field) -> Option<Big> {
    match field.none.as_ref()? {
        toml::Value::Integer(value) if *value >= 0 => Some(Big::from_u64(*value as u64)),
        _ => None,
    }
}

/// A table index to the atlas id of that entry (`3` -> `fac_kingdom_1`); the field's `none` value
/// prints `none` instead.
fn decode_ref(atlas: &Atlas, table: &str, field: &Field, value: &Value) -> Option<Value> {
    let Value::Int(text) = value else { return None };
    if field_none(field).is_some_and(|none| Big::parse(text).is_some_and(|value| value == none)) {
        return Some(Value::Ident("none".into()));
    }
    let index: usize = text.parse().ok()?;
    let entries = &atlas.tables.get(table)?.entries;
    let entry = entries.iter().find(|entry| entry.index == index)?;
    let id = entry.id.as_deref()?;
    if id.is_empty() || !is_word(id) {
        return None;
    }
    // The project's game name when it has one (`fac_kingdom_1` -> `swadia`, P5b).
    Some(Value::Ident(atlas.game_name(id).unwrap_or(id).to_string()))
}

/// An atlas id (or a project's game name for one) of that table back to its index; `none` reads
/// back as the field's `none` value.
fn encode_ref(atlas: &Atlas, table: &str, field: &Field, value: &Value) -> Option<Value> {
    let Value::Ident(id) = value else { return None };
    if id == "none"
        && let Some(none) = field_none(field) {
            return Some(Value::Int(none.to_decimal()));
        }
    let id = atlas.reference_for(id).unwrap_or(id.as_str());
    let entries = &atlas.tables.get(table)?.entries;
    // The core lowering writes a record-ref value as the path the mod wrote
    // (`party_template.hero_party`); the record text therefore also answers to the
    // bare entry name and to the path's last segment, not only the atlas id.
    let short = id.rsplit('.').next().unwrap_or(id);
    let named = atlas.reference_for(short).filter(|_| short != id);
    let entry = entries
        .iter()
        .find(|entry| entry.id.as_deref() == Some(id))
        // `item.plain_heater_shield`: the game's name behind the path
        .or_else(|| named.and_then(|named| entries.iter().find(|entry| entry.id.as_deref() == Some(named))))
        .or_else(|| entries.iter().find(|entry| entry.name.as_deref() == Some(id)))
        .or_else(|| entries.iter().find(|entry| entry.name.as_deref() == Some(short)));
    match entry {
        Some(entry) => Some(Value::Int(entry.index.to_string())),
        // one the project adds; whoever reads the project knows whether it does
        None => atlas.speaks().then(|| form::own_ref(table, short, 0)),
    }
}

/// The integer a JSON constant holds, as a big unsigned integer.
fn json_big(value: &Json) -> Option<Big> {
    match value {
        Json::Number(number) => Big::parse(&number.to_string()),
        _ => None,
    }
}

/// The value of a kit constant by name (the last definition wins, like the atlas lookup).
fn constant_big(atlas: &Atlas, name: &str) -> Option<Big> {
    json_big(&atlas.constant(name)?.value)
}

/// The mask of one `flags` enum group: a TOML integer or a kit constant name.
fn enum_mask(atlas: &Atlas, group: &FlagEnum) -> Option<Big> {
    match &group.mask {
        toml::Value::Integer(value) if *value >= 0 => Some(Big::from_u64(*value as u64)),
        toml::Value::String(name) => constant_big(atlas, name),
        _ => None,
    }
}

fn decode_flags(atlas: &Atlas, field: &Field, prefixes: &[String], value: &Value) -> Option<Value> {
    let Value::Int(text) = value else { return None };
    let number = Big::parse(text)?;
    if number.is_zero() {
        if let Some(name) = &field.zero
            && constant_big(atlas, name).is_some_and(|value| value.is_zero()) {
                return Some(Value::List(vec![Value::Ident(short_flag(atlas, field, prefixes, name))]));
            }
        return Some(Value::List(Vec::new()));
    }
    let mut remaining = number;
    let mut names: Vec<Value> = Vec::new();
    for group in &field.enums {
        let mask = enum_mask(atlas, group)?;
        let masked = remaining.and(&mask);
        if masked.is_zero() {
            continue;
        }
        let mut found: Option<&str> = None;
        let mut count = 0;
        for constant in &atlas.constants {
            if !constant.name.starts_with(&group.prefix) {
                continue;
            }
            let Some(constant_value) = json_big(&constant.value) else { continue };
            // Constants with bits outside the mask (tf_hero under troop_type_mask) do not count.
            if constant_value.and(&mask) != constant_value || constant_value != masked {
                continue;
            }
            count += 1;
            found = Some(&constant.name);
        }
        if count == 1 {
            names.push(Value::Ident(short_flag(atlas, field, prefixes, found.expect("one match"))));
            remaining = remaining.sub(&masked)?;
        }
    }
    // a scimitar's eleven ways to strike and parry have one name
    let whole = remaining.clone();
    while let Some((set, name)) = field.sets.as_deref().filter(|_| atlas.speaks()).and_then(|start| widest_set(atlas, start, &whole, &remaining)) {
        remaining = remaining.sub(&remaining.and(&set))?;
        names.push(Value::Ident(short_flag(atlas, field, prefixes, name)));
    }
    let mut singles: Vec<(Big, String)> = Vec::new();
    for constant in &atlas.constants {
        if !prefixes.iter().any(|prefix| constant.name.starts_with(prefix)) {
            continue;
        }
        let Some(constant_value) = json_big(&constant.value) else { continue };
        if constant_value.single_bit().is_none() || singles.iter().any(|(known, _)| *known == constant_value) {
            continue;
        }
        singles.push((constant_value, constant.name.clone()));
    }
    singles.sort_by(|a, b| a.0.cmp(&b.0));
    for (bit, name) in singles {
        if remaining.and(&bit) == bit {
            remaining = remaining.sub(&bit)?;
            names.push(Value::Ident(short_flag(atlas, field, prefixes, &name)));
        }
    }
    if !remaining.is_zero() {
        names.push(Value::Struct(vec![("rest".into(), Value::Int(remaining.to_decimal()))]));
    }
    Some(Value::List(names))
}

/// The constant beginning with `start` that says the most of what is `left`, and nothing that is not in `whole`.
fn widest_set<'a>(atlas: &'a Atlas, start: &str, whole: &Big, left: &Big) -> Option<(Big, &'a str)> {
    let sets = atlas.constants.iter().filter(|constant| constant.name.starts_with(start)).filter_map(|constant| {
        let value = json_big(&constant.value)?;
        let says = value.and(left).0.iter().map(|limb| limb.count_ones()).sum::<u32>();
        (value.and(whole) == value && says > 1).then_some((says, value, constant.name.as_str()))
    });
    let best = sets.min_by_key(|(says, _, name)| (std::cmp::Reverse(*says), name.len(), *name))?;
    Some((best.1, best.2))
}

/// A flag constant by the name the record text carries: the kit constant itself
/// (`ai_bhvr_hold`, as `decode_flags` prints it) or the core lowering's dotted path
/// for the same constant (`ai.bhvr_hold`, subject and rest joined by `_`).
fn flag_constant(atlas: &Atlas, name: &str) -> Option<Big> {
    constant_big(atlas, name).or_else(|| constant_big(atlas, &name.replace('.', "_")))
}

/// The beginnings a field's flags have: `tf_` of `flags:tf_`, `mtf_` of `flags:mtf_arena_fight,…`.
fn flag_starts<'f>(field: &'f Field, prefixes: &'f [String]) -> impl Iterator<Item = &'f str> {
    let start = |prefix: &'f str| if prefix.ends_with('_') { Some(prefix) } else { prefix.find('_').map(|at| &prefix[..=at]) };
    prefixes.iter().map(String::as_str).chain(field.enums.iter().map(|group| group.prefix.as_str())).chain(field.sets.as_deref()).filter_map(start)
}

/// `tf_hero` in a field that only holds `tf_…` is `hero`, in a text with UW's own names.
fn short_flag(atlas: &Atlas, field: &Field, prefixes: &[String], name: &str) -> String {
    let mut shorts: Vec<&str> = flag_starts(field, prefixes).filter_map(|start| name.strip_prefix(start)).collect();
    shorts.sort_by_key(|short| std::cmp::Reverse(short.len()));
    shorts
        .into_iter()
        .filter(|short| atlas.speaks() && short.starts_with(|c: char| c.is_ascii_alphabetic()))
        .find(|short| field_flag(atlas, field, prefixes, short) == flag_constant(atlas, name))
        .unwrap_or(name)
        .to_owned()
}

/// A flag by the name its field has for it.
fn field_flag(atlas: &Atlas, field: &Field, prefixes: &[String], name: &str) -> Option<Big> {
    let mut whole = flag_starts(field, prefixes).filter(|_| atlas.speaks()).filter_map(|start| constant_big(atlas, &format!("{start}{name}")));
    whole.next().or_else(|| flag_constant(atlas, name))
}

fn encode_flags(atlas: &Atlas, field: &Field, prefixes: &[String], value: &Value) -> Option<Value> {
    match value {
        // A raw integer (an unrecognised shape) stays raw.
        Value::Int(_) => None,
        Value::Ident(name) => Some(Value::Int(field_flag(atlas, field, prefixes, name)?.to_decimal())),
        Value::List(items) => {
            let mut total = Big::zero();
            for item in items {
                match item {
                    Value::Ident(name) => {
                        total = total.or(&field_flag(atlas, field, prefixes, name)?);
                    }
                    Value::Struct(pairs) if pairs.len() == 1 && pairs[0].0 == "rest" => {
                        let Value::Int(text) = &pairs[0].1 else { return None };
                        total = total.add(&Big::parse(text)?);
                    }
                    _ => return None,
                }
            }
            Some(Value::Int(total.to_decimal()))
        }
        _ => None,
    }
}

fn decode_bits(atlas: &Atlas, field: &Field, value: &Value) -> Option<Value> {
    let Value::Int(text) = value else { return None };
    let number = Big::parse(text)?;
    let mut covered = Big::zero();
    let mut pairs = Vec::new();
    for part in &field.parts {
        let mask = Big::one().shl(part.width).sub(&Big::one())?;
        let raw = number.shr(part.shift).and(&mask);
        let readable = decode_part(atlas, field, part, &raw)?;
        pairs.push((part.name.clone(), readable));
        covered = covered.or(&mask.shl(part.shift));
    }
    let rest = number.sub(&number.and(&covered))?;
    if !rest.is_zero() || field.filler.is_some() {
        pairs.push(("rest".into(), Value::Int(rest.to_decimal())));
    }
    Some(Value::Struct(pairs))
}

/// One packed part's readable value. A `flags:` word holds absolute kit constants, so it is
/// shifted back up before decoding; every other part is the extracted number as it is.
fn decode_part(atlas: &Atlas, field: &Field, part: &BitPart, raw: &Big) -> Option<Value> {
    let Some(text) = &part.ty else { return Some(Value::Int(raw.to_decimal())) };
    let ty = parse_ty(text, field).ok()?;
    let number = match &ty {
        Ty::Flags(_) => raw.shl(part.shift),
        Ty::Raw | Ty::Text | Ty::Bool | Ty::NumberRaw | Ty::NumberMilli | Ty::Ref(_) | Ty::Bits | Ty::List(_)
        | Ty::Tuple(_) => raw.clone(),
    };
    decode_ty(atlas, &ty, field, &Value::Int(number.to_decimal()))
}

fn encode_bits(atlas: &Atlas, field: &Field, value: &Value) -> Option<Value> {
    // only flags, and they come first: `flags [mnf_scale_picture]`
    let flags;
    let pairs = match value {
        Value::Struct(pairs) => pairs,
        Value::List(_) if field.parts.first()?.ty.as_deref().is_some_and(|ty| ty.starts_with("flags:")) => {
            flags = vec![(field.parts[0].name.clone(), value.clone())];
            &flags
        }
        _ => return None,
    };
    let mut seen = vec![false; field.parts.len()];
    let mut total = Big::zero();
    // `icon my_icon` of the project's own: its number is not known yet, and it stands in the lowest bits
    let mut own = None;
    for (name, pair_value) in pairs {
        if name == "rest" {
            let Value::Int(text) = pair_value else { return None };
            total = total.add(&Big::parse(text)?);
            continue;
        }
        let index = part_named(field, name)?;
        if seen[index] {
            return None;
        }
        seen[index] = true;
        if let Some(late) = late_part(atlas, field, &field.parts[index], pair_value) {
            own = Some(late);
            continue;
        }
        let held = held_part(&field.parts[index], name, pair_value)?;
        total = total.or(&encode_part(atlas, field, &field.parts[index], &held)?);
    }
    // a part nobody names is 0
    if let Some(filler) = field.filler.as_deref().filter(|_| pairs.iter().all(|(name, _)| name != "rest")) {
        total = total.add(&Big::parse(filler)?);
    }
    match own {
        Some((table, id)) => Some(form::own_ref(&table, &id, total.to_decimal().parse().ok()?)),
        None => Some(Value::Int(total.to_decimal())),
    }
}

/// The part a text means by `name`: its own name, or its unit's (`kilos`).
fn part_named(field: &Field, name: &str) -> Option<usize> {
    field.parts.iter().position(|part| part.name == name || part.unit.as_ref().is_some_and(|unit| unit.name == name))
}

/// The number a part holds for what is written: `pierce` is 1, `kilos 1.75` a weight of 7.
fn held_part(part: &BitPart, name: &str, value: &Value) -> Option<Value> {
    match (value, &part.unit) {
        (Value::Ident(word), _) if !part.names.is_empty() => {
            let at = part.names.iter().position(|name| name == word)?;
            Some(Value::Int(at.to_string()))
        }
        (Value::Int(text) | Value::Float(text), Some(unit)) if unit.name == name => {
            let held = text.parse::<f64>().ok()? * f64::from(unit.per);
            (held >= 0.0 && held.fract() == 0.0 && held < 1e9).then(|| Value::Int((held as u64).to_string()))
        }
        _ => Some(value.clone()),
    }
}

/// Packed parts as people say them: no number that only repeats another, names and known units for the rest.
/// [`encode_bits`] reads them back.
fn said_parts(field: &Field, pairs: Vec<(String, Value)>) -> Vec<(String, Value)> {
    let number = |value: &Value| match value {
        Value::Int(text) => text.parse::<u64>().ok(),
        _ => None,
    };
    let part = |name: &str| field.parts.iter().find(|part| part.name == name);
    let repeats = |name: &str, value: &Value| {
        let step = || Some((part(name)?, part(part(name)?.repeats.as_deref()?)?));
        step().is_some_and(|(this, other)| {
            pairs.iter().any(|(name, _)| *name == other.name) && number(value).is_some_and(|held| held % (1 << (other.shift - this.shift)) == 0)
        })
    };
    let kept: Vec<_> = pairs.iter().filter(|(name, value)| !repeats(name, value)).cloned().collect();
    let said = |(name, value): (String, Value)| {
        let Some((part, held)) = part(&name).zip(number(&value)) else { return (name, value) };
        if let Some(word) = part.names.get(held as usize) {
            return (name, Value::Ident(word.clone()));
        }
        match &part.unit {
            Some(unit) if held % u64::from(unit.per) == 0 => (unit.name.clone(), Value::Int((held / u64::from(unit.per)).to_string())),
            Some(unit) => (unit.name.clone(), Value::Float((held as f64 / f64::from(unit.per)).to_string())),
            None => (name, value),
        }
    };
    kept.into_iter().map(said).collect()
}

/// The record the project adds that a packed part names, when the part stands in the lowest bits.
fn late_part(atlas: &Atlas, field: &Field, part: &BitPart, value: &Value) -> Option<(String, String)> {
    if part.shift != 0 {
        return None;
    }
    let Value::Str(text) = encode_ty(atlas, &parse_ty(part.ty.as_deref()?, field).ok()?, field, value)? else { return None };
    form::owned(&text).map(|(table, id, _)| (table.to_owned(), id.to_owned()))
}

/// The packed number of one part. A `flags:` word is an absolute kit constant value, so it is
/// shifted back down before packing; every other part is the extracted number itself.
fn encode_part(atlas: &Atlas, field: &Field, part: &BitPart, value: &Value) -> Option<Big> {
    let raw = match &part.ty {
        Some(text) => {
            let ty = parse_ty(text, field).ok()?;
            let Value::Int(text) = encode_ty(atlas, &ty, field, value)? else { return None };
            let number = Big::parse(&text)?;
            match &ty {
                Ty::Flags(_) => {
                    let low = Big::one().shl(part.shift).sub(&Big::one())?;
                    if !number.and(&low).is_zero() {
                        return None;
                    }
                    number.shr(part.shift)
                }
                Ty::Raw | Ty::Text | Ty::Bool | Ty::NumberRaw | Ty::NumberMilli | Ty::Ref(_) | Ty::Bits
                | Ty::List(_) | Ty::Tuple(_) => number,
            }
        }
        None => match value {
            Value::Int(text) => Big::parse(text)?,
            _ => return None,
        },
    };
    if !raw.shr(part.width).is_zero() {
        return None;
    }
    Some(raw.shl(part.shift))
}

/// A value that is no such thing at all: a text for a number, a town for a kingdom. Most of them would go into the game
/// as they are, and it would read rubbish.
fn wrong_kind(atlas: &Atlas, ty: &Ty, field: &Field, value: &Value) -> Option<String> {
    let thing = |name: &str| {
        let (table, _) = atlas.resolve_ref(name).filter(|_| name != "none")?;
        Some((format!("`{}` is {}", atlas.game_name(name).unwrap_or(name), crate::merge::a_kind(table)), table.to_owned()))
    };
    let of_part = |part: &BitPart| part.ty.as_deref().and_then(|ty| parse_ty(ty, field).ok());
    match (ty, value) {
        (Ty::Text, Value::Int(said) | Value::Float(said)) if said != "0" => Some(format!("is a text, which stands between quotes: `'{said}'`")),
        (Ty::NumberRaw | Ty::NumberMilli, Value::Str(_)) => Some("is a number, and this is a text".to_owned()),
        (Ty::NumberRaw | Ty::NumberMilli, Value::Ident(name)) => thing(name).map(|(said, _)| format!("is a number, and {said}")),
        (Ty::Bool, Value::Str(_)) => Some("is `true` or `false`".to_owned()),
        (Ty::Ref(table), Value::Str(_)) => Some(format!("takes {}, and this is a text", crate::merge::a_kind(table))),
        (Ty::Ref(table), Value::Ident(name)) if !matches!(encode_ref(atlas, table, field, value), Some(Value::Int(_))) => thing(name).filter(|(_, of)| of != table).map(|(said, _)| format!("takes {}, and {said}", crate::merge::a_kind(table))),
        (Ty::Flags(_) | Ty::Bits, Value::Str(_)) => Some("takes no text".to_owned()),
        (Ty::Bits, Value::Ident(name)) if !matches!(encode_bits(atlas, field, value), Some(Value::Int(_))) => {
            let takes = |part: &BitPart| of_part(part).and_then(|ty| if let Ty::Ref(table) = ty { Some(table) } else { None });
            let tables: Vec<String> = field.parts.iter().filter_map(takes).collect();
            let (said, of) = thing(name).filter(|(_, of)| !tables.is_empty() && !tables.contains(of))?;
            let _ = of;
            Some(format!("takes {}, and {said}", crate::merge::a_kind(&tables[0])))
        }
        (Ty::List(ty), Value::List(items) | Value::Tuple(items)) => items.iter().find_map(|item| wrong_kind(atlas, ty, field, item)),
        (Ty::Tuple(each), Value::List(items) | Value::Tuple(items)) if each.len() == items.len() => each.iter().zip(items).find_map(|(ty, item)| wrong_kind(atlas, ty, field, item)),
        _ => None,
    }
}

/// What is wrong with a value that has no number: the first name in it that means nothing, or a number that is
/// too big. Reads on after ``line 3: `flags` ``.
fn wrong_part(atlas: &Atlas, ty: &Ty, field: &Field, value: &Value) -> Option<String> {
    let there = |near: Vec<&str>| near.iter().map(|name| format!("`{name}`")).collect::<Vec<_>>().join(", ");
    match (ty, value) {
        (Ty::Flags(prefixes), Value::Ident(name)) => {
            if field_flag(atlas, field, prefixes, name).is_some() {
                return None;
            }
            let known = || atlas.constants.iter().flat_map(|constant| flag_starts(field, prefixes).filter_map(|start| constant.name.strip_prefix(start)));
            let near = uw_atlas::near::near(name, known());
            let near = if near.is_empty() { String::new() } else { format!("; it has {}", there(near)) };
            Some(format!("has no `{name}`{near}"))
        }
        (Ty::Bits, Value::Struct(pairs)) => pairs.iter().filter(|(name, _)| name != "rest").find_map(|(name, given)| {
            let names = || field.parts.iter().map(|part| part.unit.as_ref().map_or(part.name.as_str(), |unit| unit.name.as_str()));
            let Some(part) = part_named(field, name).map(|at| &field.parts[at]) else {
                let near = uw_atlas::near::near(name, names());
                return Some(format!("has no `{name}`; it has {}", there(if near.is_empty() { names().collect() } else { near })));
            };
            if let Some(wrong) = part.ty.as_deref().and_then(|ty| parse_ty(ty, field).ok()).and_then(|ty| wrong_part(atlas, &ty, field, given)) {
                return Some(wrong);
            }
            let held = held_part(part, name, given);
            if held.is_some_and(|held| encode_part(atlas, field, part, &held).is_some()) || late_part(atlas, field, part, given).is_some() {
                return None;
            }
            let most = Big::one().shl(part.width).sub(&Big::one())?.to_decimal();
            let number = part.names.is_empty() && part.ty.is_none();
            Some(match (given, &part.unit) {
                (Value::Str(_), _) if number => format!("takes a number for `{name}`, and this is a text"),
                (Value::Ident(said), _) if number => format!("takes a number for `{name}`, and `{said}` is none; write the number itself, no name can stand for it here"),
                _ if !part.names.is_empty() => format!("takes a `{name}` of {}", there(part.names.iter().map(String::as_str).collect())),
                (_, Some(unit)) if unit.name == *name => {
                    let most = most.parse::<f64>().ok()? / f64::from(unit.per);
                    format!("takes `{name}` from 0 to {most}, in steps of {}", 1.0 / f64::from(unit.per))
                }
                _ if part.ty.is_none() => format!("takes a `{name}` from 0 to {most}"),
                _ => format!("cannot have this `{name}`"),
            })
        }),
        (Ty::Bits, Value::List(items)) => {
            let ty = parse_ty(field.parts.first()?.ty.as_deref()?, field).ok()?;
            items.iter().find_map(|item| wrong_part(atlas, &ty, field, item))
        }
        (Ty::Flags(_), Value::List(items)) => items.iter().find_map(|item| wrong_part(atlas, ty, field, item)),
        (Ty::List(ty), Value::List(items) | Value::Tuple(items)) => items.iter().find_map(|item| wrong_part(atlas, ty, field, item)),
        (Ty::Tuple(each), Value::List(items) | Value::Tuple(items)) if each.len() == items.len() => {
            each.iter().zip(items).find_map(|(ty, item)| wrong_part(atlas, ty, field, item))
        }
        _ => None,
    }
}

/// Unsigned arbitrary-precision integer for bit masks and shifts: 32-bit limbs, little-endian.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Big(Vec<u32>);

impl Big {
    fn zero() -> Big {
        Big(Vec::new())
    }

    fn one() -> Big {
        Big(vec![1])
    }

    fn from_u64(value: u64) -> Big {
        let mut limbs = vec![value as u32];
        let high = (value >> 32) as u32;
        if high != 0 {
            limbs.push(high);
        }
        Big::normalise(limbs)
    }

    fn normalise(mut limbs: Vec<u32>) -> Big {
        while limbs.last() == Some(&0) {
            limbs.pop();
        }
        Big(limbs)
    }

    fn parse(text: &str) -> Option<Big> {
        if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        let mut number = Big::zero();
        for byte in text.bytes() {
            number = number.mul_small(10).add_small((byte - b'0') as u32);
        }
        Some(number)
    }

    fn to_decimal(&self) -> String {
        if self.0.is_empty() {
            return "0".into();
        }
        let mut limbs = self.0.clone();
        let mut chunks = Vec::new();
        while !limbs.is_empty() {
            chunks.push(divide_small(&mut limbs, 1_000_000_000));
        }
        let mut out = chunks.pop().unwrap_or(0).to_string();
        for chunk in chunks.iter().rev() {
            out.push_str(&format!("{chunk:09}"));
        }
        out
    }

    fn mul_small(&self, factor: u32) -> Big {
        let mut out = Vec::with_capacity(self.0.len() + 1);
        let mut carry = 0u64;
        for &limb in &self.0 {
            let value = limb as u64 * factor as u64 + carry;
            out.push(value as u32);
            carry = value >> 32;
        }
        if carry != 0 {
            out.push(carry as u32);
        }
        Big::normalise(out)
    }

    fn add_small(&self, add: u32) -> Big {
        let mut out = self.0.clone();
        let mut carry = add as u64;
        let mut i = 0;
        while carry != 0 {
            if i == out.len() {
                out.push(0);
            }
            let value = out[i] as u64 + carry;
            out[i] = value as u32;
            carry = value >> 32;
            i += 1;
        }
        Big::normalise(out)
    }

    fn add(&self, other: &Big) -> Big {
        let len = self.0.len().max(other.0.len());
        let mut out = Vec::with_capacity(len + 1);
        let mut carry = 0u64;
        for i in 0..len {
            let value = self.0.get(i).copied().unwrap_or(0) as u64
                + other.0.get(i).copied().unwrap_or(0) as u64
                + carry;
            out.push(value as u32);
            carry = value >> 32;
        }
        if carry != 0 {
            out.push(carry as u32);
        }
        Big::normalise(out)
    }

    /// `self - other`; `None` when `other` is bigger (bit masks never need negative values).
    fn sub(&self, other: &Big) -> Option<Big> {
        if self.cmp(other) == std::cmp::Ordering::Less {
            return None;
        }
        let mut out = Vec::with_capacity(self.0.len());
        let mut borrow = 0i64;
        for (i, &word) in self.0.iter().enumerate() {
            let mut value = word as i64 - borrow - other.0.get(i).copied().unwrap_or(0) as i64;
            if value < 0 {
                value += 1i64 << 32;
                borrow = 1;
            } else {
                borrow = 0;
            }
            out.push(value as u32);
        }
        Some(Big::normalise(out))
    }

    fn and(&self, other: &Big) -> Big {
        let len = self.0.len().min(other.0.len());
        Big::normalise((0..len).map(|i| self.0[i] & other.0[i]).collect())
    }

    fn or(&self, other: &Big) -> Big {
        let len = self.0.len().max(other.0.len());
        Big::normalise(
            (0..len)
                .map(|i| self.0.get(i).copied().unwrap_or(0) | other.0.get(i).copied().unwrap_or(0))
                .collect(),
        )
    }

    fn shl(&self, bits: u32) -> Big {
        if self.0.is_empty() {
            return Big::zero();
        }
        let words = (bits / 32) as usize;
        let rem = bits % 32;
        let mut out = vec![0u32; words];
        if rem == 0 {
            out.extend_from_slice(&self.0);
        } else {
            let mut carry = 0u32;
            for &limb in &self.0 {
                out.push((limb << rem) | carry);
                carry = limb >> (32 - rem);
            }
            if carry != 0 {
                out.push(carry);
            }
        }
        Big::normalise(out)
    }

    fn shr(&self, bits: u32) -> Big {
        let words = (bits / 32) as usize;
        let rem = bits % 32;
        if words >= self.0.len() {
            return Big::zero();
        }
        let source = &self.0[words..];
        let mut out = Vec::with_capacity(source.len());
        if rem == 0 {
            out.extend_from_slice(source);
        } else {
            for (i, &limb) in source.iter().enumerate() {
                let low = limb >> rem;
                let high = source.get(i + 1).map(|next| next << (32 - rem)).unwrap_or(0);
                out.push(low | high);
            }
        }
        Big::normalise(out)
    }

    fn is_zero(&self) -> bool {
        self.0.is_empty()
    }

    fn cmp(&self, other: &Big) -> std::cmp::Ordering {
        use std::cmp::Ordering;
        match self.0.len().cmp(&other.0.len()) {
            Ordering::Equal => {
                for (a, b) in self.0.iter().rev().zip(other.0.iter().rev()) {
                    match a.cmp(b) {
                        Ordering::Equal => {}
                        other => return other,
                    }
                }
                Ordering::Equal
            }
            other => other,
        }
    }

    /// The bit position when the value is exactly one bit; `None` for zero and multi-bit values.
    fn single_bit(&self) -> Option<u32> {
        let mut found = None;
        for (i, &limb) in self.0.iter().enumerate() {
            let mut rest = limb;
            while rest != 0 {
                if found.is_some() {
                    return None;
                }
                found = Some(i as u32 * 32 + rest.trailing_zeros());
                rest &= rest - 1;
            }
        }
        found
    }
}

/// One digit of a base-1e9 decomposition; strips the leading zero limbs of `limbs`.
fn divide_small(limbs: &mut Vec<u32>, divisor: u32) -> u32 {
    let mut remainder = 0u64;
    for i in (0..limbs.len()).rev() {
        let current = (remainder << 32) | limbs[i] as u64;
        limbs[i] = (current / divisor as u64) as u32;
        remainder = current % divisor as u64;
    }
    while limbs.last() == Some(&0) {
        limbs.pop();
    }
    remainder as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_block_error_moves_to_the_record_position() {
        // The body starts after `{` on line 3, column 9; its own line 1 is the record's line 3.
        assert_eq!(shift_position("line 1:5: error[E0001]: x".into(), 3, 9), "line 3:13: error[E0001]: x");
        assert_eq!(shift_position("line 2:5: error[E0001]: x".into(), 3, 9), "line 4:5: error[E0001]: x");
        assert_eq!(shift_position("unterminated".into(), 3, 9), "unterminated");
    }

    /// A tiny atlas shaped like the real dump, with every value shape the format has to keep:
    /// a tuple, a list, a negative int, a 2^200 int, a float, a string with a quote, an extra
    /// value past the schema and a one-element tuple.
    const TINY: &str = r#"{
      "schema": 1, "kit_hash": "records",
      "ops": [], "hooks": [], "ranges": [],
      "tables": {
        "factions": {"module":"module_factions","var":"factions","id_file":"ID_factions","id_prefix":"fac_","entries":[
          {"index":0,"name":"no_faction","id":"fac_no_faction","dup":null,"line":26,
           "value":[-7,1606938044258990275541962092341162602522202993782792835301376,0.5,
                    "He said \"hi\"\nbye",{"list":[1,2]},[3,"in,ner"],"extra",[56]]},
          {"index":1,"name":"forest_bandits","id":"fac_forest_bandits","dup":null,"line":30,
           "value":[0,1,0.0,"plain",{"list":[]}]}
        ]}
      }
    }"#;

    const SCHEMA: &str = r#"
table = "factions"
kind = "faction"
id_prefix = "fac_"

[[fields]]
name = "signed"
ty = "raw"
source = "module_factions.py:7"

[[fields]]
name = "big"
ty = "raw"
source = "module_factions.py:7"

[[fields]]
name = "ratio"
ty = "raw"
source = "module_factions.py:7"

[[fields]]
name = "title"
ty = "raw"
source = "module_factions.py:7"

[[fields]]
name = "members"
ty = "raw"
source = "module_factions.py:7"

[[fields]]
name = "pair"
ty = "raw"
optional = true
source = "module_factions.py:7"
"#;

    fn atlas() -> Atlas {
        Atlas::from_str(TINY).expect("tiny atlas loads")
    }

    fn schema() -> Schema {
        Schema::from_toml(SCHEMA).expect("schema loads")
    }

    /// List-shaped records, records without an id, and ids that are not one bare word (dialog `a:b`,
    /// string `x_=_y`) all come back exact; the bugs the T-031..T-042 lanes reported.
    #[test]
    fn list_records_unnamed_records_and_odd_ids_round_trip() {
        let atlas = Atlas::from_str(r#"{
          "schema": 1, "kit_hash": "records", "ops": [], "hooks": [], "ranges": [],
          "tables": { "dialogs": {"module":"module_dialogs","var":"dialogs","id_file":"","id_prefix":"","entries":[
            {"index":0,"name":null,"id":"dlga_start:close_window","dup":null,"line":1,"value":{"list":[1,"start"]}},
            {"index":1,"name":null,"id":"str_a_=_b","dup":null,"line":2,"value":{"list":[2,"b"]}},
            {"index":2,"name":null,"id":null,"dup":null,"line":3,"value":{"list":[3,"c"]}}
          ]}}
        }"#).expect("atlas");
        let mut schema = Schema::from_toml(
            "table = \"dialogs\"\nkind = \"dialog\"\nid_prefix = \"\"\nlist = true\n\
             [[fields]]\nname = \"a\"\nty = \"raw\"\nsource = \"x:1\"\n\
             [[fields]]\nname = \"b\"\nty = \"raw\"\nsource = \"x:2\"\n",
        )
        .expect("schema");
        let entries = &atlas.tables["dialogs"].entries;
        assert!(print(&schema, &entries[0]).starts_with("dialog \"dlga_start:close_window\" {"));
        assert!(print(&schema, &entries[2]).starts_with("dialog 2 {"));
        let report = roundtrip_table(&atlas, &schema);
        assert_eq!((report.exact, report.failed), (3, 0), "{:?}", report.first_failures);
        // Without `list = true` the shape is lost and every record fails.
        schema.list = false;
        assert_eq!(roundtrip_table(&atlas, &schema).exact, 0);
    }

    #[test]
    fn values_survive_the_json_conversion() {
        let text = r#"[-7, 1606938044258990275541962092341162602522202993782792835301376, 0.5,
                        "He said \"hi\"\nbye", {"list":[1,2]}, [3,"in,ner"], [[56]], null, true, false]"#;
        let value: Json = serde_json::from_str(text).expect("json");
        assert_eq!(to_json(&from_json(&value)), value);
        // A JSON string that looks like a literal stays a string, not null / true / false.
        let strings: Json = serde_json::from_str(r#"["null","true","false"]"#).expect("json");
        assert_eq!(to_json(&from_json(&strings)), strings);
    }

    #[test]
    fn print_writes_every_value_shape() {
        let atlas = atlas();
        let text = print(&schema(), &atlas.tables["factions"].entries[0]);
        assert_eq!(
            text,
            concat!(
                "faction no_faction {\n",
                "  signed -7\n",
                "  big 1606938044258990275541962092341162602522202993782792835301376\n",
                "  ratio 0.5\n",
                "  title \"He said \\\"hi\\\"\\nbye\"\n",
                "  members [1, 2]\n",
                "  pair (3, \"in,ner\")\n",
                "  field_7 extra\n",
                "  field_8 (56)\n",
                "}\n",
            )
        );
    }

    #[test]
    fn deeply_nested_value_is_an_error_not_a_stack_overflow() {
        // Regression: `value`/`items` recursed per `[`, so a hostile record text
        // aborted the process (stack overflow) instead of returning an error.
        let deep = format!("faction x {{\n  signed {}\n}}\n", "[".repeat(1000));
        let err = parse(&schema(), &deep).expect_err("deep nesting must fail cleanly");
        assert!(err.contains("nested too deeply"), "{err}");
    }

    /// The printed field values are spellings the core reader takes too: the same record body
    /// under a core `new … like …` header parses with `uw_core::parse` (W7-7 audit; the dumped
    /// `<kind> <id>` header itself is the project dialect `project::load` reads, not a core item).
    /// Covers the shapes `print_writes_every_value_shape` shows: negative and huge integers, a
    /// float, escapes, a list, tuples (one-element `(56)` included — `(56,)` was refused).
    #[test]
    fn printed_values_parse_as_a_core_new_record() {
        let atlas = atlas();
        let entry = &atlas.tables["factions"].entries[0];
        let text = print(&schema(), entry);
        let wrapped = text.replacen("faction no_faction {", "new faction no_faction like no_faction {", 1);
        let parsed = uw_core::parse("probe", "probe.uw", &wrapped);
        assert!(parsed.is_ok(), "core reader: {:?}\n{wrapped}", parsed.err());
    }

    #[test]
    fn parse_reads_the_printed_text_back() {
        let atlas = atlas();
        let entry = &atlas.tables["factions"].entries[0];
        let (id, value) = parse(&schema(), &print(&schema(), entry)).expect("parses");
        assert_eq!(id, "no_faction");
        assert_eq!(value, entry.value);
    }

    #[test]
    fn roundtrip_counts_two_exact_records() {
        let report = roundtrip_table(&atlas(), &schema());
        assert_eq!((report.records, report.exact, report.failed), (2, 2, 0), "{:?}", report.first_failures);
    }

    /// One troop whose fields exercise every readable type, plus the constants they name.
    const TYPED: &str = r#"{
      "schema": 1, "kit_hash": "typed", "ops": [], "hooks": [], "ranges": [],
      "constants": [
        {"name":"tf_male","value":0,"module":"header_troops","line":10},
        {"name":"tf_female","value":1,"module":"header_troops","line":11},
        {"name":"tf_undead","value":2,"module":"header_troops","line":12},
        {"name":"troop_type_mask","value":15,"module":"header_troops","line":13},
        {"name":"tf_hero","value":16,"module":"header_troops","line":14},
        {"name":"tf_mounted","value":1024,"module":"header_troops","line":19}
      ],
      "tables": {
        "factions": {"module":"module_factions","var":"factions","id_file":"ID_factions","id_prefix":"fac_","entries":[
          {"index":0,"name":"no_faction","id":"fac_no_faction","dup":null,"line":1,"value":[0]},
          {"index":1,"name":"kingdom_1","id":"fac_kingdom_1","dup":null,"line":2,"value":[0]}
        ]},
        "troops": {"module":"module_troops","var":"troops","id_file":"ID_troops","id_prefix":"trp_","entries":[
          {"index":0,"name":"knight","id":"trp_knight","dup":null,"line":1,
           "value":{"list":["Knight","Knights",1041,0,0,1,{"list":[]},107374184469,{"list":[0,1]}]}}
        ]}
      }
    }"#;

    fn typed_schema() -> Schema {
        let raw = |name: &str, source: &str| {
            format!("[[fields]]\nname = \"{name}\"\nty = \"raw\"\nsource = \"{source}\"\n")
        };
        let text = format!(
            "table = \"troops\"\nkind = \"troop\"\nid_prefix = \"trp_\"\nlist = true\n\
             {}\
             {}\
             [[fields]]\nname = \"flags\"\nty = \"flags:tf_\"\nenums = [{{ mask = \"troop_type_mask\", prefix = \"tf_\" }}]\nzero = \"tf_male\"\nsource = \"header_troops.py:9\"\n\
             {} {} \
             [[fields]]\nname = \"faction\"\nty = \"ref:factions\"\nsource = \"module_troops.py:19\"\n\
             {}\
             [[fields]]\nname = \"attributes\"\nty = \"bits\"\nsource = \"module_troops.py:21\"\n\
             [[fields.parts]]\nname = \"str\"\nshift = 0\nwidth = 8\nsource = \"header_troops.py:90\"\n\
             [[fields.parts]]\nname = \"agi\"\nshift = 8\nwidth = 8\nsource = \"header_troops.py:119\"\n\
             [[fields.parts]]\nname = \"level\"\nshift = 32\nwidth = 8\nsource = \"header_troops.py:208\"\n\
             [[fields]]\nname = \"allies\"\nty = \"list:ref:factions\"\nsource = \"module_troops.py:20\"\n",
            raw("name", "module_troops.py:14"),
            raw("plural_name", "module_troops.py:15"),
            raw("scene", "module_troops.py:17"),
            raw("reserved", "module_troops.py:18"),
            raw("inventory", "module_troops.py:20"),
        );
        Schema::from_toml(&text).expect("typed schema loads")
    }

    fn typed_atlas() -> Atlas {
        Atlas::from_str(TYPED).expect("typed atlas loads")
    }

    #[test]
    fn typed_fields_print_readably_and_read_back_to_the_atlas_value() {
        let atlas = typed_atlas();
        let schema = typed_schema();
        let entry = &atlas.tables["troops"].entries[0];
        let text = print_with_blocks(&atlas, &schema, entry, &[], &mut |_| unreachable!("no blocks"));
        assert_eq!(
            text,
            concat!(
                "troop knight {\n",
                "  name \"Knight\"\n",
                "  plural_name \"Knights\"\n",
                "  flags [tf_female, tf_hero, tf_mounted]\n",
                "  scene 0\n",
                "  reserved 0\n",
                "  faction fac_kingdom_1\n",
                "  inventory []\n",
                "  attributes {str 21, agi 8, level 25}\n",
                "  allies [fac_no_faction, fac_kingdom_1]\n",
                "}\n",
            )
        );
        let mut compile = |text: &str| serde_json::from_str(text).map_err(|error: serde_json::Error| error.to_string());
        let (id, value) = parse_with_blocks(&atlas, &schema, &text, &mut compile).expect("typed text parses");
        assert_eq!(id, "knight");
        assert_eq!(value, entry.value);
        let report = roundtrip_table(&atlas, &schema);
        assert_eq!((report.records, report.exact, report.failed), (1, 1, 0), "{:?}", report.first_failures);
        assert_eq!((report.typed_fields, report.fields, report.raw_rest), (4, 9, 5));
    }

    #[test]
    fn a_ref_none_value_prints_none_and_reads_back_as_that_value() {
        let atlas = Atlas::from_str(
            r#"{
              "schema": 1, "kit_hash": "none", "ops": [], "hooks": [], "ranges": [],
              "tables": {
                "menus": {"module":"module_game_menus","var":"game_menus","id_file":"ID_menus","id_prefix":"menu_","entries":[
                  {"index":0,"name":"start_game_0","id":"menu_start_game_0","dup":null,"line":1,"value":[]},
                  {"index":1,"name":"reports","id":"menu_reports","dup":null,"line":2,"value":[]}
                ]}
              }
            }"#,
        )
        .expect("tiny atlas loads");
        let schema = Schema::from_toml(
            "table = \"menus\"\nkind = \"menu\"\nid_prefix = \"menu_\"\n\
             [[fields]]\nname = \"menu\"\nty = \"ref:menus\"\nnone = 0\nsource = \"module_parties.py:14\"\n",
        )
        .expect("schema loads");
        let field = &schema.fields[0];
        assert_eq!(typed_value(&atlas, field, &Value::Int("0".into())), Some(Value::Ident("none".into())));
        assert_eq!(typed_value(&atlas, field, &Value::Int("1".into())), Some(Value::Ident("menu_reports".into())));
        assert_eq!(encode_field(&atlas, field, &Value::Ident("none".into())), Some(Value::Int("0".into())));

        // Without `none` the same 0 is the real first menu.
        let mut plain = schema.clone();
        plain.fields[0].none = None;
        assert_eq!(
            typed_value(&atlas, &plain.fields[0], &Value::Int("0".into())),
            Some(Value::Ident("menu_start_game_0".into()))
        );
    }

    #[test]
    fn unknown_bits_go_to_rest_and_a_bad_ref_stays_an_int() {
        let atlas = typed_atlas();
        let schema = typed_schema();
        let field = |name: &str| schema.fields.iter().find(|field| field.name == name).expect("field");

        // flags: the whole packed value, with bits no kit constant names.
        let flags = (1u64 << 40) + 1041;
        let readable = typed_value(&atlas, field("flags"), &Value::Int(flags.to_string())).expect("typed flags");
        assert_eq!(
            readable,
            Value::List(vec![
                Value::Ident("tf_female".into()),
                Value::Ident("tf_hero".into()),
                Value::Ident("tf_mounted".into()),
                Value::Struct(vec![("rest".into(), Value::Int((1u64 << 40).to_string()))]),
            ])
        );
        assert_eq!(
            encode_field(&atlas, field("flags"), &readable),
            Some(Value::Int(flags.to_string()))
        );
        // Zero is the kit's zero constant.
        assert_eq!(
            typed_value(&atlas, field("flags"), &Value::Int("0".into())),
            Some(Value::List(vec![Value::Ident("tf_male".into())]))
        );

        // bits: one value outside every part lands in `rest <n>`.
        let attributes = 107374184469u64 + (1u64 << 40);
        let readable = typed_value(&atlas, field("attributes"), &Value::Int(attributes.to_string())).expect("bits");
        let Value::Struct(pairs) = &readable else { panic!("bits is a struct: {readable:?}") };
        assert_eq!(pairs.last(), Some(&("rest".to_string(), Value::Int((1u64 << 40).to_string()))));
        assert_eq!(
            encode_field(&atlas, field("attributes"), &readable),
            Some(Value::Int(attributes.to_string()))
        );

        // A mask written as a TOML integer means the same as a kit constant name.
        let group = FlagEnum { mask: toml::Value::Integer(15), prefix: "tf_".into(), said: None };
        assert_eq!(enum_mask(&atlas, &group), Some(Big::from_u64(15)));

        // ref: a negative, too big or non-integer value stays a plain integer.
        for raw in ["-1", "99", "not_an_int"] {
            assert_eq!(typed_value(&atlas, field("faction"), &Value::Int(raw.into())), None, "{raw}");
            assert_eq!(encode_field(&atlas, field("faction"), &Value::Int(raw.into())), None, "{raw}");
        }
        assert_eq!(
            typed_value(&atlas, field("faction"), &Value::Int("1".into())),
            Some(Value::Ident("fac_kingdom_1".into()))
        );

        // list keeps its shape: a tuple reads back as a tuple.
        let tuple = Value::Tuple(vec![Value::Int("0".into()), Value::Int("1".into())]);
        assert_eq!(
            typed_value(&atlas, field("allies"), &tuple),
            Some(Value::Tuple(vec![
                Value::Ident("fac_no_faction".into()),
                Value::Ident("fac_kingdom_1".into()),
            ]))
        );
    }

    #[test]
    fn a_struct_value_prints_inline_and_parses_back() {
        let value = Value::Struct(vec![
            ("a".into(), Value::Int("1".into())),
            ("b".into(), Value::Int("2".into())),
        ]);
        let mut out = String::new();
        write_value(&value, &mut out);
        assert_eq!(out, "{a 1, b 2}");
        let mut parser = Parser::new(&out, None);
        assert_eq!(parser.value().expect("struct parses"), value);
    }

    #[test]
    fn a_missing_optional_trailing_field_is_allowed_and_a_required_one_is_not() {
        let schema = schema();
        let (id, value) =
            parse(&schema, "faction forest_bandits {\n  signed 0\n  big 1\n  ratio 0.0\n  title \"plain\"\n  members []\n}\n")
                .expect("optional tail may be absent");
        assert_eq!(id, "forest_bandits");
        assert_eq!(value, serde_json::json!([0, 1, 0.0, "plain", {"list": []}]));
        let err = parse(&schema, "faction x {\n  big 1\n  ratio 1.5\n  title \"t\"\n  members []\n  pair (1,)\n}\n")
            .expect_err("a required field cannot be missing");
        assert!(err.contains("line 7") && err.contains("signed"), "{err}");
    }

    /// A hole left before a later field would shift every later value one slot down and build a
    /// valid-looking record with the wrong values, so the parser names the missing field instead.
    #[test]
    fn a_hole_before_a_later_field_is_an_error_naming_the_field() {
        let schema = Schema::from_toml(
            "table = \"factions\"\nkind = \"faction\"\nid_prefix = \"fac_\"\n\
             [[fields]]\nname = \"first\"\nty = \"raw\"\nsource = \"module_factions.py:7\"\n\
             [[fields]]\nname = \"middle\"\nty = \"raw\"\noptional = true\nsource = \"module_factions.py:8\"\n\
             [[fields]]\nname = \"last\"\nty = \"raw\"\nsource = \"module_factions.py:9\"\n",
        )
        .expect("schema loads");
        let err = parse(&schema, "faction x {\n  first 1\n  last 3\n}\n")
            .expect_err("a missing middle field must not shift the later values");
        assert!(err.contains("middle"), "{err}");
        // The same text with every field present keeps its values.
        let (id, value) =
            parse(&schema, "faction x {\n  first 1\n  middle 2\n  last 3\n}\n").expect("all fields");
        assert_eq!(id, "x");
        assert_eq!(value, serde_json::json!([1, 2, 3]));
    }

    #[test]
    fn a_field_index_past_the_schema_is_capped_and_a_huge_one_is_a_clean_error() {
        let schema = schema();
        // A record may carry values past the schema (`field_7`); the parser takes only a few.
        let (_, value) = parse(&schema, "faction x {\n  signed 1\n  big 2\n  ratio 3\n  title \"t\"\n  members []\n  pair (1,)\n  field_7 7\n}\n")
            .expect("a value just past the schema parses");
        assert_eq!(value, serde_json::json!([1, 2, 3, "t", {"list": []}, [1], 7]));
        // A wild index would make the value vector that long, so it is refused before the resize.
        let err = parse(&schema, "faction x {\n  field_1000 1\n}\n").expect_err("a wild index is refused");
        assert!(err.contains("field_1000") && err.contains("line 2"), "{err}");
        let err = parse(&schema, "faction x {\n  field_999999999 1\n}\n").expect_err("a huge index is refused");
        assert!(err.contains("field_999999999"), "{err}");
    }

    #[test]
    fn parse_errors_name_the_line() {
        let schema = schema();
        let err = parse(&schema, "faction x {\n  signed -7\n  big\n}\n").expect_err("no value");
        assert!(err.contains("line 3") && err.contains("`big`"), "{err}");
        let err = parse(&schema, "faction x {\n  nope 1\n}\n").expect_err("unknown field");
        assert!(err.contains("line 2: unknown field `nope`"), "{err}");
        let err = parse(&schema, "troop x {\n}\n").expect_err("wrong kind");
        assert!(err.contains("line 1") && err.contains("`faction`"), "{err}");
    }

    #[test]
    fn schema_rejects_a_type_other_than_raw() {
        let text = SCHEMA.replacen("ty = \"raw\"", "ty = \"int\"", 1);
        let err = Schema::from_toml(&text).expect_err("only raw in round 1");
        assert!(err.contains("`signed`") && err.contains("raw"), "{err}");
    }

    #[test]
    fn pilot_schema_has_the_seven_kit_fields() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../kit-meta/records/factions.toml");
        let schema = Schema::from_path(path).expect("factions schema loads");
        assert_eq!((schema.table.as_str(), schema.kind.as_str(), schema.id_prefix.as_str()),
                   ("factions", "faction", "fac_"));
        let names: Vec<&str> = schema.fields.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(
            names,
            ["id", "name", "faction_flags", "coherence", "relations", "ranks", "faction_color"]
        );
        // Since P5 (T-062) some fields are typed; every field still cites the kit.
        assert!(schema.fields.iter().all(|f| f.source.contains(".py:")));
        assert!(schema.fields.last().expect("color").optional);
    }

    #[test]
    fn real_atlas_factions_round_trip() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/uw-staging/atlas.json");
        if !std::path::Path::new(path).exists() {
            eprintln!("skipped: no atlas at {path}");
            return;
        }
        let atlas = Atlas::from_path(path).expect("full atlas loads");
        let schema = Schema::from_path(concat!(env!("CARGO_MANIFEST_DIR"), "/../../kit-meta/records/factions.toml"))
            .expect("factions schema loads");
        let report = roundtrip_table(&atlas, &schema);
        assert_eq!(report.records, 34);
        assert_eq!(report.exact, 34);
        assert_eq!(report.failed, 0, "{:?}", report.first_failures);
    }

    /// One menu with a top-level enter block and an option with an empty condition block and a
    /// consequence block.
    const MENUS: &str = r#"{
      "schema": 1, "kit_hash": "records", "ops": [], "hooks": [], "ranges": [],
      "tables": {
        "menus": {"module":"module_game_menus","var":"game_menus","id_file":"ID_menus","id_prefix":"menu_","entries":[
          {"index":0,"name":"start","id":"menu_start","dup":null,"line":10,
           "value":["start",0,"Start","none",{"list":[[2052],[1106,"@hi"]]},{"list":[
             ["go",{"list":[]},"Go",{"list":[[2060,"mnu_town"]]}]
           ]}]}
        ]}
      }
    }"#;

    fn menus_schema() -> Schema {
        Schema::from_toml(
            "table = \"menus\"\nkind = \"menu\"\nid_prefix = \"menu_\"\n\
             [[fields]]\nname = \"id\"\nty = \"raw\"\nsource = \"module_game_menus.py:20\"\n\
             [[fields]]\nname = \"flags\"\nty = \"raw\"\nsource = \"module_game_menus.py:20\"\n\
             [[fields]]\nname = \"text\"\nty = \"raw\"\nsource = \"module_game_menus.py:20\"\n\
             [[fields]]\nname = \"mesh\"\nty = \"raw\"\nsource = \"module_game_menus.py:20\"\n\
             [[fields]]\nname = \"operations\"\nty = \"raw\"\nsource = \"module_game_menus.py:20\"\n\
             [[fields]]\nname = \"options\"\nty = \"raw\"\nsource = \"module_game_menus.py:20\"\n",
        )
        .expect("menus schema loads")
    }

    /// A fake printer/compiler pair: a block's atlas JSON prints as compact JSON (braces and
    /// quoted text included) and reads back through `serde_json`.
    #[test]
    fn blocks_print_as_ops_and_parse_back() {
        let atlas = Atlas::from_str(MENUS).expect("tiny atlas loads");
        let schema = menus_schema();
        let entry = &atlas.tables["menus"].entries[0];
        let paths = vec![vec![4], vec![5, 0, 3]];
        let mut print_block = |block: &Json| block.to_string();
        let text = print_with_blocks(&atlas, &schema, entry, &paths, &mut print_block);
        assert!(text.contains("  operations ops {"), "{text}");
        assert!(text.contains("  options [(go, [], \"Go\", ops {"), "{text}");
        assert_eq!(text.matches("ops {").count(), 2, "{text}");

        let mut compile = |text: &str| serde_json::from_str(text).map_err(|e| e.to_string());
        let (id, value) = parse_with_blocks(&atlas, &schema, &text, &mut compile).expect("parses");
        assert_eq!(id, "start");
        assert_eq!(value, entry.value);

        // The same pair through `extract::all` (which also finds the empty condition block).
        let mut print_block = |block: &Json| block.to_string();
        let mut compile = |text: &str| serde_json::from_str(text).map_err(|e| e.to_string());
        let report = roundtrip_table_with_blocks(
            &atlas,
            &schema,
            &crate::extract::all(&atlas),
            &mut print_block,
            &mut compile,
        );
        assert_eq!((report.records, report.exact, report.failed), (1, 1, 0), "{:?}", report.first_failures);
    }

    /// The block body ends at its matching `}`, not at a brace inside a nested `if` or a string.
    #[test]
    fn an_ops_body_ends_at_its_matching_brace_and_ignores_strings() {
        let schema = Schema::from_toml(
            "table = \"menus\"\nkind = \"menu\"\nid_prefix = \"menu_\"\n\
             [[fields]]\nname = \"operations\"\nty = \"raw\"\nsource = \"x:1\"\n",
        )
        .expect("schema loads");
        let mut seen = String::new();
        let mut compile = |text: &str| {
            seen = text.to_string();
            Ok(serde_json::json!({"list": [[4]]}))
        };
        let text = "menu start {\n  operations ops {\n    if x { y() }\n    text \"} { \\\" }\"\n  }\n}\n";
        let atlas = Atlas::from_str(MENUS).expect("tiny atlas loads");
        let (id, value) = parse_with_blocks(&atlas, &schema, text, &mut compile).expect("parses");
        assert_eq!(id, "start");
        assert!(seen.contains("if x { y() }"), "{seen}");
        assert!(seen.trim_end().ends_with("text \"} { \\\" }\""), "{seen}");
        assert_eq!(value, serde_json::json!([{"list": [[4]]}]));
    }

    /// `ops_to_json` is read back by `parse_ops` as the same operations.
    #[test]
    fn ops_to_json_is_read_back_by_parse_ops() {
        let block: Json =
            serde_json::from_str(r#"{"list":[[31,"$x",3],4,[2147483679,":a","trp_player"]]}"#).expect("json");
        let ops = crate::parse_ops(&block).expect("a block");
        assert_eq!(crate::parse_ops(&ops_to_json(&ops)), Some(ops.clone()));
        // A plain-array block spelling: the normalised operations survive the trip.
        let array: Json = serde_json::from_str(r#"[[4],[31,1,0]]"#).expect("json");
        let ops = crate::parse_ops(&array).expect("a block");
        assert_eq!(crate::parse_ops(&ops_to_json(&ops)), Some(ops));
    }

    /// W8-10: `list:` type wrappers and record values recurse per level;
    /// 10000-deep inputs are one error now, not a stack overflow on a 2 MiB
    /// stack. (The value cap already existed; this pins both.)
    #[test]
    fn deep_list_type_and_value_are_errors_not_stack_overflows() {
        fn on_small_stack<R: Send + 'static>(f: impl FnOnce() -> R + Send + 'static) -> R {
            std::thread::Builder::new().stack_size(2 * 1024 * 1024).spawn(f).expect("spawns").join().expect("must not panic")
        }
        let ty = format!("{}raw", "list:".repeat(10_000));
        let toml = format!(
            "table = \"factions\"\nkind = \"faction\"\nid_prefix = \"fac_\"\n[[fields]]\nname = \"x\"\nty = \"{ty}\"\nsource = \"x:1\"\n"
        );
        let err = on_small_stack(move || Schema::from_toml(&toml)).expect_err("deep list: type is refused");
        assert!(err.contains("nested too deeply"), "{err}");

        let deep = format!("{}1{}", "[".repeat(10_000), "]".repeat(10_000));
        let text = format!("faction f {{\n signed {deep}\n}}");
        let schema = schema();
        let err = on_small_stack(move || parse(&schema, &text)).expect_err("deep value is refused");
        assert!(err.contains("over 256 levels"), "{err}");
    }

    /// An item's packed numbers as people say them, and back to the very same number.
    #[test]
    fn packed_parts_are_said_in_words_and_read_back() {
        let schema = Schema::from_toml(include_str!("../../../kit-meta/records/items.toml")).expect("schema loads");
        let field = schema.fields.iter().find(|field| field.name == "item_stats").expect("item_stats");
        let atlas = Atlas::from_str(TINY).expect("tiny atlas loads");
        let int = |n: u64| Value::Int(n.to_string());
        let said = |pairs: &[(&str, u64)]| -> String {
            let pairs: Vec<_> = pairs.iter().map(|(name, n)| ((*name).to_owned(), int(*n))).collect();
            let said = said_parts(field, pairs.clone());
            assert_eq!(encode_bits(&atlas, field, &Value::Struct(said.clone())), encode_bits(&atlas, field, &Value::Struct(pairs)));
            said.iter()
                .map(|(name, value)| match value {
                    Value::Int(text) | Value::Float(text) | Value::Ident(text) => format!("{name} {text}"),
                    other => panic!("{other:?}"),
                })
                .collect::<Vec<_>>()
                .join(", ")
        };
        let sword = [("weight", 7), ("hit_points", 33792), ("swing_damage", 33), ("thrust_damage", 22), ("thrust_damage_type", 1)];
        assert_eq!(said(&sword), "kilos 1.75, swing_damage 33, thrust_damage 22, thrust_damage_type pierce");
        assert_eq!(said(&[("weight", 8), ("hit_points", 700)]), "kilos 2, hit_points 700");
        // not a copy of the damage alone: it stays
        assert_eq!(said(&[("hit_points", 1124), ("swing_damage", 1)]), "hit_points 1124, swing_damage 1");
        let wrong = |name: &str, value: Value| wrong_part(&atlas, &Ty::Bits, field, &Value::Struct(vec![(name.to_owned(), value)])).unwrap_or_default();
        assert_eq!(wrong("kilos", Value::Float("1.8".into())), "takes `kilos` from 0 to 63.75, in steps of 0.25");
        assert_eq!(wrong("swing_damage_type", Value::Ident("sharp".into())), "takes a `swing_damage_type` of `cut`, `pierce`, `blunt`");
        assert_eq!(wrong("weight", int(7)), "");
    }

    /// One name for the many flags of a scimitar, and only in a text with UW's own names.
    #[test]
    fn flags_that_belong_together_have_one_name() {
        let schema = Schema::from_toml(include_str!("../../../kit-meta/records/items.toml")).expect("schema loads");
        let field = schema.fields.iter().find(|field| field.name == "item_capabilities").expect("item_capabilities");
        let constant = |name: &str, value: u32| format!(r#"{{"name":"{name}","value":{value},"module":"header_items.py","line":1}}"#);
        let constants = [
            ("itcf_shoot_mask", 0xf000), ("itcf_carry_mask", 0xf0000), ("itcf_reload_mask", 0xf00000), ("itcf_carry_axe_back", 0x20000),
            ("itcf_slash", 1), ("itcf_parry", 2), ("itcf_thrust", 4), ("itc_scimitar", 3), ("itc_longsword", 7),
        ]
        .map(|(name, value)| constant(name, value));
        let mut json: Json = serde_json::from_str(TINY).expect("json");
        json["constants"] = serde_json::from_str(&format!("[{}]", constants.join(","))).expect("json");
        let mut atlas = Atlas::from_str(&json.to_string()).expect("atlas loads");
        let shown = |atlas: &Atlas, value: u32| {
            let value = Value::Int(value.to_string());
            let shown = typed_value(atlas, field, &value).expect("known flags");
            assert_eq!(encode_field(atlas, field, &shown), Some(value));
            let Value::List(names) = shown else { panic!("{shown:?}") };
            names.iter().map(|name| if let Value::Ident(name) = name { name.clone() } else { format!("{name:?}") }).collect::<Vec<_>>().join(" ")
        };
        assert_eq!(shown(&atlas, 0x20007), "itcf_carry_axe_back itcf_slash itcf_parry itcf_thrust");
        atlas.speak(&|_| false);
        assert_eq!(shown(&atlas, 0x20007), "carry_axe_back longsword");
        assert_eq!(shown(&atlas, 3), "scimitar");
        assert_eq!(shown(&atlas, 5), "slash thrust");
    }

    #[test]
    fn real_atlas_blocks_survive_ops_to_json() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/uw-staging/atlas.json");
        if !std::path::Path::new(path).exists() {
            eprintln!("skipped: no atlas at {path}");
            return;
        }
        let atlas = Atlas::from_path(path).expect("full atlas loads");
        let blocks = crate::extract::all(&atlas);
        assert!(!blocks.is_empty());
        for block in &blocks {
            assert_eq!(
                crate::parse_ops(&ops_to_json(&block.ops)),
                Some(block.ops.clone()),
                "{}",
                block.label
            );
        }
    }
}
