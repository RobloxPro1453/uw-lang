//! Typed record literals (ROADMAP C5.3, DIL_V1 §12.1): the written fields of a `new <kind>.<id>`
//! record are checked against the kit's own record schema (`kit-meta/records/<table>.toml`) before
//! the kit-layout text is handed to the record layer.
//!
//! The schemas are embedded here the same way the other kit vocabulary is embedded in lowering
//! (`registers.toml`, `properties.toml`, the record-layout schemas in `items.rs`): compiling a
//! project never depends on the working directory, and a clean-room release carries the same 27
//! tables as the checkout. Every type word the schema files use is understood: `raw`, `text`,
//! `bool`, `number_raw`, `number_milli`, `ref:<table>`, `flags:<prefix>`, `bits`, `list:<type>`
//! and `tuple:<t1>,<t2>,…`.
//!
//! Unknown field names and wrong field values are build errors in English with a suggestion. The
//! wording follows the rest of the core lowering (`unknown place '…'\n  did you mean …?`).

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::Deserialize;

use crate::ast::{Expr, File, Ident, Span, TextPart};
use crate::Error;

/// The 27 record schemas (`kit-meta/records/*.toml`) as committed, embedded like the other
/// vocabulary tables of the core lowering.
const RECORD_SCHEMAS: &[(&str, &str)] = &[
    ("animations.toml", include_str!("../../../../kit-meta/records/animations.toml")),
    ("dialogs.toml", include_str!("../../../../kit-meta/records/dialogs.toml")),
    ("factions.toml", include_str!("../../../../kit-meta/records/factions.toml")),
    ("info_pages.toml", include_str!("../../../../kit-meta/records/info_pages.toml")),
    ("items.toml", include_str!("../../../../kit-meta/records/items.toml")),
    ("map_icons.toml", include_str!("../../../../kit-meta/records/map_icons.toml")),
    ("menus.toml", include_str!("../../../../kit-meta/records/menus.toml")),
    ("meshes.toml", include_str!("../../../../kit-meta/records/meshes.toml")),
    ("mission_templates.toml", include_str!("../../../../kit-meta/records/mission_templates.toml")),
    ("music.toml", include_str!("../../../../kit-meta/records/music.toml")),
    ("particle_systems.toml", include_str!("../../../../kit-meta/records/particle_systems.toml")),
    ("parties.toml", include_str!("../../../../kit-meta/records/parties.toml")),
    ("party_templates.toml", include_str!("../../../../kit-meta/records/party_templates.toml")),
    ("postfx_params.toml", include_str!("../../../../kit-meta/records/postfx_params.toml")),
    ("presentations.toml", include_str!("../../../../kit-meta/records/presentations.toml")),
    ("quests.toml", include_str!("../../../../kit-meta/records/quests.toml")),
    ("scene_props.toml", include_str!("../../../../kit-meta/records/scene_props.toml")),
    ("scenes.toml", include_str!("../../../../kit-meta/records/scenes.toml")),
    ("scripts.toml", include_str!("../../../../kit-meta/records/scripts.toml")),
    ("simple_triggers.toml", include_str!("../../../../kit-meta/records/simple_triggers.toml")),
    ("skills.toml", include_str!("../../../../kit-meta/records/skills.toml")),
    ("skins.toml", include_str!("../../../../kit-meta/records/skins.toml")),
    ("sounds.toml", include_str!("../../../../kit-meta/records/sounds.toml")),
    ("strings.toml", include_str!("../../../../kit-meta/records/strings.toml")),
    ("tableau_materials.toml", include_str!("../../../../kit-meta/records/tableau_materials.toml")),
    ("triggers.toml", include_str!("../../../../kit-meta/records/triggers.toml")),
    ("troops.toml", include_str!("../../../../kit-meta/records/troops.toml")),
];

#[derive(Debug, Clone, Deserialize)]
struct SchemaDef {
    table: String,
    kind: String,
    #[serde(default)]
    fields: Vec<FieldDef>,
}

#[derive(Debug, Clone, Deserialize)]
struct FieldDef {
    name: String,
    ty: String,
    #[serde(default)]
    parts: Vec<PartDef>,
}

#[derive(Debug, Clone, Deserialize)]
struct PartDef {
    name: String,
    #[serde(default)]
    ty: Option<String>,
}

/// One field type from a record schema, parsed into the words the checker talks about.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Ty {
    Raw,
    Text,
    Bool,
    NumberRaw,
    NumberMilli,
    Ref(String),
    Flags,
    Bits,
    List(Box<Ty>),
    Tuple(Vec<Ty>),
}

fn parse_ty(text: &str) -> Option<Ty> {
    parse_ty_at(text.trim(), 0)
}

fn parse_ty_at(text: &str, depth: usize) -> Option<Ty> {
    if depth > 16 || text.is_empty() {
        return None;
    }
    match text {
        "raw" => return Some(Ty::Raw),
        "text" => return Some(Ty::Text),
        "bool" => return Some(Ty::Bool),
        "number_raw" => return Some(Ty::NumberRaw),
        "number_milli" => return Some(Ty::NumberMilli),
        "bits" => return Some(Ty::Bits),
        _ => {}
    }
    if let Some(table) = text.strip_prefix("ref:") {
        return (!table.is_empty()).then(|| Ty::Ref(table.to_owned()));
    }
    if let Some(prefixes) = text.strip_prefix("flags:") {
        return (!prefixes.is_empty()).then_some(Ty::Flags);
    }
    if let Some(inner) = text.strip_prefix("list:") {
        return parse_ty_at(inner, depth + 1).map(|ty| Ty::List(Box::new(ty)));
    }
    if let Some(rest) = text.strip_prefix("tuple:") {
        let parts: Option<Vec<Ty>> = rest
            .split(',')
            .map(|part| parse_ty_at(part.trim(), depth + 1))
            .collect();
        return parts.filter(|parts| parts.len() >= 2).map(Ty::Tuple);
    }
    None
}

fn schemas() -> &'static BTreeMap<String, SchemaDef> {
    static SCHEMAS: OnceLock<BTreeMap<String, SchemaDef>> = OnceLock::new();
    SCHEMAS.get_or_init(|| {
        let mut map = BTreeMap::new();
        for (name, text) in RECORD_SCHEMAS {
            let schema: SchemaDef = toml::from_str(text)
                .unwrap_or_else(|error| panic!("embedded kit-meta/records/{name}: {error}"));
            map.insert(schema.table.clone(), schema);
        }
        map
    })
}

/// The record word of a Kit table (`factions` → `faction`), from the schemas themselves.
fn kind_of_table(table: &str) -> String {
    if let Some(schema) = schemas().get(table) {
        return schema.kind.clone();
    }
    crate::lower::singular(table)
}

/// Checks every written field of one `new <kind>.<id>` record against its kit schema and
/// reports English errors with a suggestion. The lowering still renders the fields afterward;
/// a rejected field gets no patch because the lowering stops on errors.
pub(super) fn validate_record(
    file: &File,
    kind: &str,
    table: &str,
    body: &[(Ident, Expr)],
    errors: &mut Vec<Error>,
) {
    let Some(schema) = schemas().get(table) else {
        // An atlas-only test table with no committed schema: nothing to type against.
        let _ = (file, kind, body, errors);
        return;
    };
    for (field, value) in body {
        check_field(file, schema, field, value, errors);
    }
}

fn check_field(
    file: &File,
    schema: &SchemaDef,
    field: &Ident,
    value: &Expr,
    errors: &mut Vec<Error>,
) {
    let name = field.text.as_str();
    if name == "id" {
        push(
            errors,
            file,
            field.span,
            format!(
                "the id of a new {} comes from its name (`new {}.<id>`), not from an `id = …` field\n  \
                 remove this line; the record's name is its id",
                schema.kind, schema.kind
            ),
        );
        return;
    }
    if let Some(def) = schema.fields.iter().find(|def| def.name == name) {
        check_value(file, schema, name, value, &def.ty, errors);
        return;
    }
    // A part of a packed `bits` field may be written by its own name (`level = 22`); the record
    // layer folds it into the whole field, so its type is the part's own type.
    if let Some((whole, part)) = schema
        .fields
        .iter()
        .find_map(|def| def.parts.iter().find(|part| part.name == name).map(|part| (def, part)))
    {
        let ty = part.ty.clone().unwrap_or_else(|| "number_raw".to_owned());
        check_value(file, schema, name, value, &ty, errors);
        let _ = whole;
        return;
    }
    // Legacy positional spellings from the pre-schema records (`field_3 = …`) and the old
    // string field name `text`: they stay accepted as raw positional slots so every record
    // dumped before the schemas were typed keeps lowering byte-for-byte; a real schema field
    // name is always checked above.
    if legacy_positional(name)
        || (schema.kind == "string" && name == "text")
    {
        check_raw_value(file, schema, name, value, errors);
        return;
    }
    let mut candidates: Vec<&str> = Vec::new();
    for def in &schema.fields {
        candidates.push(def.name.as_str());
        candidates.extend(def.parts.iter().map(|part| part.name.as_str()));
    }
    let suggestion = uw_diag::suggest(name, candidates.iter().copied());
    let mut message = format!("{} has no field '{name}'", schema.kind);
    match suggestion {
        Some(s) => message.push_str(&format!("\n  did you mean `{s}`?")),
        None => message.push_str(&format!(
            "\n  its fields are: {}",
            schema
                .fields
                .iter()
                .map(|def| def.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
    push(errors, file, field.span, message);
}

/// True for a plain `"0x…"` hex literal text (`face_code = "0x0000…"`, DIL_V1 §1): long numeric
/// codes are written as text and converted by the schema type.
fn plain_text(parts: &[TextPart]) -> Option<String> {
    let mut text = String::new();
    for part in parts {
        match part {
            TextPart::Literal(piece) => text.push_str(piece),
            TextPart::Expr(_) => return None,
        }
    }
    Some(text)
}

fn is_hex_code(parts: &[TextPart]) -> bool {
    let Some(text) = plain_text(parts) else {
        return false;
    };
    let Some(digits) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) else {
        return false;
    };
    !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_hexdigit())
}

fn legacy_positional(name: &str) -> bool {
    let Some(rest) = name.strip_prefix("field_") else {
        return false;
    };
    !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit())
}

fn check_value(
    file: &File,
    schema: &SchemaDef,
    field: &str,
    value: &Expr,
    ty_text: &str,
    errors: &mut Vec<Error>,
) {
    let Some(ty) = parse_ty(ty_text) else {
        // Unknown schema type word: never silently accept or guess; report it once.
        push(
            errors,
            file,
            value.span(),
            format!(
                "{} field '{field}' has the schema type `{ty_text}`, which the record checker does not understand",
                schema.kind
            ),
        );
        return;
    };
    check_ty(file, schema, field, value, &ty, errors);
}

fn check_ty(
    file: &File,
    schema: &SchemaDef,
    path: &str,
    value: &Expr,
    ty: &Ty,
    errors: &mut Vec<Error>,
) {
    match ty {
        Ty::Raw => check_raw_value(file, schema, path, value, errors),
        Ty::Text => match value {
            Expr::Text { parts, .. } => {
                // A text field is a compile-time record value: interpolation expressions cannot
                // run while the record table is built, so only literal pieces are allowed here.
                for part in parts {
                    if let TextPart::Expr(inner) = part {
                        push(
                            errors,
                            file,
                            inner.span(),
                            format!(
                                "{} field '{path}' takes plain text, not a `{{…}}` expression\n  \
                                 write the finished text between quotes, like `\"Guard\"`",
                                schema.kind
                            ),
                        );
                        return;
                    }
                }
            }
            other => {
                let hint = match other {
                    Expr::Number { .. } | Expr::Color { .. } | Expr::Percent { .. } => {
                        "write the text in quotes, like `\"Guard\"`"
                    }
                    Expr::Tuple { .. } => {
                        "a list or tuple is not text: put the text in quotes, like `\"Guard\"`"
                    }
                    Expr::Path(_) => "names are not text: put the name in quotes, like `\"Guard\"`",
                    _ => "write the text in quotes, like `\"Guard\"`",
                };
                type_error(file, schema, path, ty, other, hint, errors);
            }
        },
        Ty::Bool => match value {
            Expr::Bool { .. } => {}
            other => type_error(
                file,
                schema,
                path,
                ty,
                other,
                "write `true` or `false`",
                errors,
            ),
        },
        Ty::NumberRaw => match value {
            Expr::Number { milli, .. } if milli % 1000 == 0 => {}
            Expr::Number { .. } => {
                let at = value.span();
                push(
                    errors,
                    file,
                    at,
                    format!(
                        "{} field '{path}' takes a whole number; found a decimal number\n  \
                         write a whole number like `10`, or use a field that takes a decimal",
                        schema.kind
                    ),
                );
            }
            Expr::Unary { neg: true, expr, .. }
                if matches!(**expr, Expr::Number { milli, .. } if milli % 1000 == 0) => {}
            Expr::Unary { neg: true, expr, .. }
                if matches!(**expr, Expr::Number { .. }) =>
            {
                push(
                    errors,
                    file,
                    value.span(),
                    format!(
                        "{} field '{path}' takes a whole number; found a decimal number\n  \
                         write a whole number like `-10`",
                        schema.kind
                    ),
                );
            }
            // DIL_V1 §1: long numeric codes (face codes) are written as hex text and the
            // field's schema type carries the conversion.
            Expr::Text { parts, .. } if is_hex_code(parts) => {}
            Expr::Path(_) => {}
            Expr::Color { .. } => {}
            other => type_error(
                file,
                schema,
                path,
                ty,
                other,
                "write a whole number without quotes, like `10`",
                errors,
            ),
        },
        Ty::NumberMilli => match value {
            Expr::Number { .. } => {}
            Expr::Unary { neg: true, expr, .. }
                if matches!(**expr, Expr::Number { .. }) => {}
            Expr::Path(_) => {}
            Expr::Color { .. } => {}
            Expr::Percent { .. } | Expr::Rate { .. } | Expr::Duration { .. } => {}
            other => type_error(
                file,
                schema,
                path,
                ty,
                other,
                "write a number without quotes, like `1.5`",
                errors,
            ),
        },
        Ty::Flags => match value {
            Expr::Number { milli, .. } if milli % 1000 == 0 => {}
            Expr::Path(path_expr) if path_expr.parts.len() >= 1 => {}
            Expr::Tuple { items, .. } => {
                for item in items {
                    match item {
                        Expr::Path(_) | Expr::Number { .. } => {}
                        Expr::Call(call)
                            if call.callee.parts.len() == 1
                                && call.callee.parts[0].text == "rest"
                                && call.args.len() == 1
                                && matches!(call.args[0], Expr::Number { .. }) => {}
                        other => {
                            type_error(
                                file,
                                schema,
                                path,
                                &Ty::Flags,
                                other,
                                "write only flag names in the list, like `[tf_hero, tf_mounted]`; a flag with a value uses `rest <number>`",
                                errors,
                            );
                            break;
                        }
                    }
                }
            }
            other => type_error(
                file,
                schema,
                path,
                ty,
                other,
                "write the flags as a list like `[tf_hero, tf_mounted]` or a whole number like `0`",
                errors,
            ),
        },
        Ty::Bits => match value {
            Expr::Number { milli, .. } if milli % 1000 == 0 => {}
            Expr::Path(_) => {}
            Expr::Record { fields, .. } => {
                let def = schema
                    .fields
                    .iter()
                    .find(|def| def.name == path)
                    .or_else(|| {
                        schema
                            .fields
                            .iter()
                            .find(|def| def.parts.iter().any(|part| part.name == path))
                    });
                let Some(def) = def else { return };
                for (part_name, part_value) in fields {
                    let Some(part) = def
                        .parts
                        .iter()
                        .find(|part| part.name == part_name.text)
                    else {
                        let part_suggestion: Vec<&str> =
                            def.parts.iter().map(|part| part.name.as_str()).collect();
                        let hint = uw_diag::suggest(&part_name.text, part_suggestion.iter().copied());
                        let mut message = format!(
                            "{} field '{path}' has no part '{}'",
                            schema.kind, part_name.text
                        );
                        match hint {
                            Some(s) => message.push_str(&format!("\n  did you mean `{s}`?")),
                            None => message.push_str(&format!(
                                "\n  its parts are: {}",
                                part_suggestion.join(", ")
                            )),
                        }
                        push(errors, file, part_name.span, message);
                        continue;
                    };
                    let part_ty = part.ty.clone().unwrap_or_else(|| "number_raw".to_owned());
                    let child_path = format!("{path}.{}", part_name.text);
                    if let Some(child_ty) = parse_ty(&part_ty) {
                        check_ty(file, schema, &child_path, part_value, &child_ty, errors);
                    }
                }
            }
            other => type_error(
                file,
                schema,
                path,
                ty,
                other,
                "write the parts as a field set like `{ strength = 10, level = 5 }`, or a whole number",
                errors,
            ),
        },
        Ty::Ref(table) => match value {
            Expr::Path(path_expr) => {
                let expected = kind_of_table(table);
                let first = path_expr.parts.first().map(|p| p.text.as_str()).unwrap_or("");
                let known = first == expected
                    || first == table
                    || path_expr.parts.len() == 1
                    || first == "none";
                if !known {
                    let last = path_expr.parts.last().map(|p| p.text.clone()).unwrap_or_default();
                    push(
                        errors,
                        file,
                        value.span(),
                        format!(
                            "{} field '{path}' takes a {expected} reference; found `{first}.…`\n  \
                             did you mean `{expected}.{last}`?",
                            schema.kind
                        ),
                    );
                }
            }
            Expr::Number { milli, .. } if *milli % 1000 == 0 => {}
            Expr::Unary { neg: true, expr, .. }
                if matches!(**expr, Expr::Number { milli, .. } if milli % 1000 == 0) => {}
            other => {
                let expected = kind_of_table(table);
                let hint = match other {
                    Expr::Text { parts, .. } => match plain_text(parts) {
                        Some(text) if !text.is_empty()
                            && text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') =>
                        {
                            format!("did you mean `{expected}.{text}`?")
                        }
                        _ => format!("write a {expected} reference like `{expected}.<name>`"),
                    },
                    _ => format!("write a {expected} reference like `{expected}.<name>`"),
                };
                type_error(file, schema, path, ty, other, &hint, errors);
            }
        },
        Ty::List(inner) => match value {
            Expr::Tuple { items, span } => {
                // The parser reads both `[a, b]` and `(a, b)` as `Expr::Tuple`; the source's opening
                // bracket tells a list from a tuple.
                if !file.source.get(span.start..).is_some_and(|s| s.starts_with('[')) {
                    push(
                        errors,
                        file,
                        value.span(),
                        format!(
                            "{} field '{path}' takes a list in `[...]` brackets, not a `(...)` tuple",
                            schema.kind
                        ),
                    );
                    return;
                }
                for (index, item) in items.iter().enumerate() {
                    check_ty(file, schema, &format!("{path}[{index}]"), item, inner, errors);
                }
            }
            other => type_error(
                file,
                schema,
                path,
                ty,
                other,
                "write the list in brackets, like `[a, b]` (or `[]` for an empty list)",
                errors,
            ),
        },
        Ty::Tuple(parts) => match value {
            // A kit tuple may also be written as a named field set (`{ entry = 0, … }`): the
            // record layer's struct text for a nested tuple (spawn records, C5.4). Its fields
            // are checked in tuple order; completeness has its own named check.
            Expr::Record { fields, .. } => {
                const SPAWN_FIELDS: [&str; 6] =
                    ["entry", "spawn_flags", "alter_flags", "ai_flags", "count", "equipment"];
                let named_spawn = schema.table == "mission_templates"
                    && schema.fields.iter().any(|def| {
                        def.name == "spawn_records"
                            && (path == "spawn_records" || path.starts_with("spawn_records["))
                    });
                if named_spawn {
                    for (field_name, field_value) in fields {
                        let Some(index) = SPAWN_FIELDS
                            .iter()
                            .position(|name| *name == field_name.text)
                        else {
                            let hint = uw_diag::suggest(
                                &field_name.text,
                                SPAWN_FIELDS.iter().copied(),
                            );
                            let mut message = format!(
                                "mission_template field '{path}' has no part '{}'",
                                field_name.text
                            );
                            match hint {
                                Some(s) => message.push_str(&format!("\n  did you mean `{s}`?")),
                                None => message.push_str(&format!(
                                    "\n  its parts are: {}",
                                    SPAWN_FIELDS.join(", ")
                                )),
                            }
                            push(errors, file, field_name.span, message);
                            continue;
                        };
                        if let Some(part) = parts.get(index) {
                            check_ty(
                                file,
                                schema,
                                &format!("{path}.{}", field_name.text),
                                field_value,
                                part,
                                errors,
                            );
                        }
                    }
                } else {
                    for (index, (_, field_value)) in fields.iter().enumerate() {
                        if let Some(part) = parts.get(index) {
                            check_ty(
                                file,
                                schema,
                                &format!("{path}.field_{}", index + 1),
                                field_value,
                                part,
                                errors,
                            );
                        }
                    }
                }
            }
            Expr::Tuple { items, .. } => {
                // The kit layout also writes a tuple nested in a list with brackets
                // (`face_textures = [["manface…", …]]`), and the parser spells both as
                // `Expr::Tuple`; element count and each element's type are what is checked.
                if items.len() != parts.len() {
                    push(
                        errors,
                        file,
                        value.span(),
                        format!(
                            "{} field '{path}' takes a tuple in `(...)` of {} values, found {}; write `({})`",
                            schema.kind,
                            parts.len(),
                            items.len(),
                            (0..parts.len()).map(|_| "_").collect::<Vec<_>>().join(", ")
                        ),
                    );
                    return;
                }
                for (index, (item, part)) in items.iter().zip(parts).enumerate() {
                    check_ty(file, schema, &format!("{path}[{index}]"), item, part, errors);
                }
            }
            other => type_error(
                file,
                schema,
                path,
                ty,
                other,
                &format!(
                    "write the tuple in parentheses with {} values: `({})`",
                    parts.len(),
                    (0..parts.len()).map(|_| "_").collect::<Vec<_>>().join(", ")
                ),
                errors,
            ),
        },
    }
}

fn check_raw_value(file: &File, schema: &SchemaDef, path: &str, value: &Expr, errors: &mut Vec<Error>) {
    match value {
        Expr::Aggregate { .. }
        | Expr::Start { .. }
        | Expr::Wait { .. }
        | Expr::After { .. } => {
            push(
                errors,
                file,
                value.span(),
                format!(
                    "{} field '{path}' takes a plain record value, not a computed expression\n  \
                     write a text, a number, a name, a list, a tuple or a field set",
                    schema.kind
                ),
            );
        }
        Expr::Record { fields, .. } => {
            for (name, val) in fields {
                check_raw_value(file, schema, &format!("{path}.{}", name.text), val, errors);
            }
        }
        Expr::Tuple { items, .. } => {
            for (index, item) in items.iter().enumerate() {
                check_raw_value(file, schema, &format!("{path}[{index}]"), item, errors);
            }
        }
        _ => {}
    }
}

fn type_error(
    file: &File,
    schema: &SchemaDef,
    path: &str,
    expected: &Ty,
    found: &Expr,
    hint: &str,
    errors: &mut Vec<Error>,
) {
    push(
        errors,
        file,
        found.span(),
        format!(
            "{} field '{path}' takes {}; found {}\n  {hint}",
            schema.kind,
            ty_label(expected, file),
            found_label(found, file),
        ),
    );
}

fn ty_label(ty: &Ty, _file: &File) -> String {
    match ty {
        Ty::Raw => "a plain record value".to_owned(),
        Ty::Text => "a text (in quotes)".to_owned(),
        Ty::Bool => "`true` or `false`".to_owned(),
        Ty::NumberRaw => "a whole number".to_owned(),
        Ty::NumberMilli => "a number".to_owned(),
        Ty::Ref(table) => {
            let kind = kind_of_table(table);
            format!("a {kind} reference (like `{kind}.<name>`)")
        }
        Ty::Flags => "a flag list (`[...]`) or a whole number".to_owned(),
        Ty::Bits => "a `{ part = value }` field set or a whole number".to_owned(),
        Ty::List(inner) => format!("a list in `[...]` of {}", ty_label(inner, _file)),
        Ty::Tuple(parts) => format!("a tuple in `(...)` of {} values", parts.len()),
    }
}

fn found_label(expr: &Expr, file: &File) -> String {
    match expr {
        Expr::Number { milli, .. } => {
            if milli % 1000 == 0 {
                "a whole number".to_owned()
            } else {
                "a decimal number".to_owned()
            }
        }
        Expr::Percent { .. } | Expr::Rate { .. } | Expr::Duration { .. } => "a number".to_owned(),
        Expr::Color { .. } => "a colour".to_owned(),
        Expr::Text { .. } => "a text".to_owned(),
        Expr::Bool { .. } => "a yes/no value".to_owned(),
        Expr::Tuple { span, .. } => {
            if file.source.get(span.start..).is_some_and(|s| s.starts_with('[')) {
                "a list".to_owned()
            } else {
                "a tuple".to_owned()
            }
        }
        Expr::Record { .. } => "a field set (`{ … }`)".to_owned(),
        Expr::Path(_) => "a name".to_owned(),
        Expr::Call(_) => "a call".to_owned(),
        Expr::Index { .. } | Expr::Unary { .. } | Expr::Binary { .. } => "an expression".to_owned(),
        Expr::Aggregate { .. } | Expr::Start { .. } | Expr::Wait { .. } | Expr::After { .. } => {
            "a computed value".to_owned()
        }
    }
}

fn push(errors: &mut Vec<Error>, file: &File, span: Span, message: String) {
    errors.push(Error {
        code: "",
        file: file.feature.clone(),
        line: span.line,
        message,
        span: (span.end > span.start).then_some((span.start, span.end)),
    });
}

/// The error for an identity template used without an item-level `for` (DIL_V1 §12.1): the
/// template is a compile-time spelling, so a `{…}` left in the record name when the lowering runs
/// means no compile-time loop expanded it.
pub(super) fn unexpanded_template_error(file: &File, id: &Ident, kind: &str) -> Error {
    Error {
        code: "",
        file: file.feature.clone(),
        line: id.span.line,
        message: format!(
            "the {kind} name '{}' still has a `{{…}}` template\n  \
             identity templates like `{kind}.guard_{{i}}` are filled in only inside an item-level `for`; \
             write a plain name or put the record in `for i in 0..n {{ … }}`",
            id.text
        ),
        span: Some((id.span.start, id.span.end)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_27_schemas_load_and_each_type_word_parses() {
        let all = schemas();
        assert_eq!(all.len(), 27);
        for (table, schema) in all {
            assert_eq!(&schema.table, table);
            for field in &schema.fields {
                assert!(parse_ty(&field.ty).is_some(), "{table}.{}: {}", field.name, field.ty);
                for part in &field.parts {
                    if let Some(ty) = &part.ty {
                        assert!(parse_ty(ty).is_some(), "{table}.{}.{}: {ty}", field.name, part.name);
                    }
                }
            }
        }
    }

    #[test]
    fn ref_kinds_come_from_the_schema_table_names() {
        assert_eq!(kind_of_table("factions"), "faction");
        assert_eq!(kind_of_table("party_templates"), "party_template");
        assert_eq!(kind_of_table("particle_systems"), "particle_system");
        assert_eq!(kind_of_table("meshes"), "mesh");
    }

    #[test]
    fn legacy_positional_names_are_recognized_but_real_schema_names_win() {
        assert!(legacy_positional("field_3"));
        assert!(legacy_positional("field_12"));
        assert!(!legacy_positional("field_"));
        assert!(!legacy_positional("field_a"));
    }
}
