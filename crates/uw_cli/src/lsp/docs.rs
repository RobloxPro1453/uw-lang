//! Markdown hover cards and small source-inspection helpers for the LSP.
//!
//! The prose in these cards is either the compiler/kit's own text (`uw explain`, the std sources'
//! own comments, record schema types/sources) or short fixed UI labels; no word list or explanation
//! is copied into the server. The notes of `kit-meta/anlam` are Turkish and are not shown.

use super::catalog::{CoreWord, KeywordInfo, RecordField, RecordSchemaInfo, StdFn, StdModule};

pub(super) fn code_block(body: &str) -> String {
    format!("```uw\n{body}\n```")
}

/// Mirrors the Studio hover's `translateUses` labels.
fn translate_uses(raw: &str) -> String {
    raw.split(',')
        .map(|part| match part.trim().to_ascii_lowercase().as_str() {
            "value" => "can be read".to_owned(),
            "set" => "can be given a value".to_owned(),
            "action" => "does something".to_owned(),
            "condition" => "asks yes or no".to_owned(),
            other => {
                let _ = other;
                part.trim().to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join(" · ")
}

/// Parses `  key: value` lines of `uw explain` output without mistaking the indented listing rows
/// (`    menu_x  ...`) or group headers for metadata.
fn explain_kv(line: &str) -> Option<(String, String)> {
    let rest = line.strip_prefix("  ")?;
    let (key, value) = rest.split_once(':')?;
    let key = key.trim();
    if key.is_empty()
        || !key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '_' | '(' | ')' | '-'))
    {
        return None;
    }
    Some((key.to_ascii_lowercase(), value.trim().to_owned()))
}

/// Formats the plain `uw explain` text into the structured Markdown card Studio shows: a signature
/// block, the kit's own description lines, metadata rows, and what each operation
/// does. Unknown/non-exact answers (match lists) stay plain text.
pub(super) fn format_explain_markdown(raw: &str) -> String {
    // these lines are the Turkish notes of `kit-meta/anlam`
    let theirs = |line: &str| explain_kv(line).is_some_and(|(key, _)| matches!(key.as_str(), "tr" | "kit" | "kit long" | "kit note" | "trap" | "trap fix"));
    let raw = raw.lines().filter(|line| !theirs(line)).collect::<Vec<_>>().join("\n");
    let trimmed = raw.trim();
    let lines: Vec<&str> = trimmed.lines().collect();
    if lines.is_empty() {
        return String::new();
    }
    let header = lines[0].trim();
    if header.contains("is not an exact name") {
        return trimmed.to_owned();
    }
    // only its name was left: what the operation of that name does is known without the game's files
    if lines.len() == 1 {
        let note = uw_core::lower::kit::op_note(header).map(|note| format!("\n\n{note}")).unwrap_or_default();
        return format!("{}{note}", code_block(header));
    }
    let mut what = String::new();
    let mut uses = String::new();
    let mut unit = String::new();
    let mut native_ops = String::new();
    let mut defined = String::new();
    let mut used_by = String::new();
    let mut descriptions: Vec<String> = Vec::new();
    let mut top_refs: Vec<String> = Vec::new();
    let mut structured = false;

    for line in lines.iter().skip(1) {
        let t = line.trim();
        if t.is_empty() || t.starts_with("(uw explain") || t.starts_with('…') {
            continue;
        }
        if let Some((key, value)) = explain_kv(line) {
            match key.as_str() {
                "what" => {
                    what = value;
                    structured = true;
                }
                "uses" => {
                    uses = value;
                    structured = true;
                }
                "unit" => {
                    unit = value;
                    structured = true;
                }
                "set unit" => {
                    unit = if unit.is_empty() { value } else { format!("{unit} / {value}") };
                    structured = true;
                }
                "native" => {
                    native_ops = value;
                    structured = true;
                }
                "defined" => {
                    defined = value;
                    structured = true;
                }
                "used by" => {
                    used_by = value;
                    structured = true;
                }
                // `kit note (troop_get_xp)`: what that operation does
                key if key == "note" || key.starts_with("kit note (") => {
                    let cleaned = value
                        .strip_prefix("(operation)")
                        .map(str::trim)
                        .unwrap_or(value.as_str())
                        .trim()
                        .to_owned();
                    if !cleaned.is_empty()
                        && !descriptions.iter().any(|d| d.eq_ignore_ascii_case(&cleaned))
                    {
                        descriptions.push(cleaned);
                    }
                    structured = true;
                }
                _ => {}
            }
            continue;
        }
        // The short listing rows under `used by` / `leads to` start with four spaces.
        let indent = line.chars().take_while(|c| *c == ' ').count();
        if indent >= 4
            && top_refs.len() < 3
            && !t.is_empty()
            && let Some(first) = t.split_whitespace().next()
            && !first.starts_with('(')
            && !first.starts_with('…')
        {
            top_refs.push(format!("`{first}`"));
        }
    }
    if !structured {
        return trimmed.to_owned();
    }

    let kind_tag = what.replace(" (kit vocabulary)", "");
    let kind_tag = kind_tag.trim();
    let mut blocks: Vec<String> = Vec::new();
    let mut sig = header.to_owned();
    if !kind_tag.is_empty() {
        sig.push_str("  // ");
        sig.push_str(kind_tag);
    }
    blocks.push(code_block(&sig));

    if !descriptions.is_empty() {
        blocks.push(descriptions.iter().take(3).cloned().collect::<Vec<_>>().join("\n\n"));
    }

    let mut meta: Vec<String> = Vec::new();
    if !uses.is_empty() {
        meta.push(format!("**Use:** {}", translate_uses(&uses)));
    }
    if !unit.is_empty() {
        meta.push(format!("**Kind:** `{unit}`"));
    }
    if !native_ops.is_empty() {
        let ops = native_ops
            .split(',')
            .map(|s| format!("`{}`", s.trim()))
            .collect::<Vec<_>>()
            .join(", ");
        meta.push(format!("**In the game:** {ops}"));
    }
    if !defined.is_empty() {
        meta.push(format!("**Defined in Native:** `{defined}`"));
    }
    if !used_by.is_empty() {
        let refs = if top_refs.is_empty() {
            String::new()
        } else {
            format!(" ({})", top_refs.join(", "))
        };
        meta.push(format!("**Used in:** {used_by}{refs}"));
    }
    if !meta.is_empty() {
        blocks.push(meta.join("  \n"));
    }

    blocks.join("\n\n")
}

pub(super) fn std_fn_markdown(module: &str, function: &StdFn) -> String {
    let mut blocks: Vec<String> = Vec::new();
    blocks.push(code_block(&function.signature));
    if !function.doc.is_empty() {
        blocks.push(function.doc.clone());
    }
    if !function.params.is_empty() {
        let params = function
            .params
            .iter()
            .map(|p| format!("- `{p}`"))
            .collect::<Vec<_>>()
            .join("\n");
        blocks.push(format!("**Takes**\n{params}"));
    }
    if !function.ret.is_empty() {
        blocks.push(format!("**Answers:** `{}`", function.ret));
    }
    blocks.push(format!("*Standard library · `std.{module}`*"));
    blocks.join("\n\n")
}

pub(super) fn std_module_markdown(module: &StdModule) -> String {
    let mut blocks: Vec<String> = Vec::new();
    blocks.push(code_block(&format!("import std.{}", module.name)));
    if !module.summary.is_empty() {
        blocks.push(module.summary.clone());
    }
    blocks.push(format!(
        "**Standard library module** — `std.{}`",
        module.name
    ));
    blocks.push(format!("**Holds:** {}", module.items.join(", ")));
    blocks.push(format!(
        "*Write `import std.{}`, then `{}.<function>(...)`*",
        module.name, module.name
    ));
    blocks.join("\n\n")
}

pub(super) fn keyword_markdown(keyword: &KeywordInfo) -> String {
    let is_type = keyword.is_type();
    let status_label = match keyword.status.as_str() {
        "legacy_short" => "short form",
        "context" => "only in its place",
        _ => "always",
    };
    let header = if is_type {
        format!("type {}  // {} · {}", keyword.name, keyword.role, status_label)
    } else {
        format!("{}  // {} · {}", keyword.name, keyword.role, status_label)
    };
    let footer = if is_type {
        "*A kind of UW's own*"
    } else {
        "*A word of UW*"
    };
    [
        code_block(&header),
        format!("**Role:** `{}`", keyword.role),
        format!("**Known:** `{}`", status_label),
        footer.to_owned(),
    ]
    .join("\n\n")
}

pub(super) fn core_word_markdown(word: &CoreWord) -> String {
    let mut blocks: Vec<String> = Vec::new();
    blocks.push(code_block(&word.path));
    if !word.note.is_empty() {
        blocks.push(word.note.clone());
    }
    if !word.long.is_empty() && word.long != word.note {
        blocks.push(word.long.clone());
    }
    let mut meta: Vec<String> = Vec::new();
    if !word.uses.is_empty() {
        meta.push(format!("**Use:** {}", translate_uses(&word.uses.join(", "))));
    }
    if let Some(unit) = &word.unit {
        let mut shown = unit.clone();
        if let Some(set_unit) = &word.set_unit
            && set_unit != unit
        {
            shown.push_str(" / ");
            shown.push_str(set_unit);
        }
        meta.push(format!("**Kind:** `{shown}`"));
    } else if let Some(set_unit) = &word.set_unit {
        meta.push(format!("**Kind:** `{set_unit}`"));
    }
    if !word.natives.is_empty() {
        let ops = word
            .natives
            .iter()
            .map(|n| format!("`{n}`"))
            .collect::<Vec<_>>()
            .join(", ");
        meta.push(format!("**In the game:** {ops}"));
    } else if !word.native.is_empty() {
        meta.push(format!("**In the game:** `{}`", word.native));
    }
    if !word.outputs.is_empty() {
        let outputs = word
            .outputs
            .iter()
            .map(|o| {
                let name = o.get("name").and_then(serde_json::Value::as_str).unwrap_or("?");
                let kind = o.get("kind").and_then(serde_json::Value::as_str).unwrap_or("");
                if kind.is_empty() {
                    format!("`{name}`")
                } else {
                    format!("`{name}: {kind}`")
                }
            })
            .collect::<Vec<_>>()
            .join(", ");
        meta.push(format!("**Gives:** {outputs}"));
    }
    if !word.channels.is_empty() {
        meta.push(format!("**Values in:** {}", word.channels.join(", ")));
    }
    if !word.param_units.is_empty() {
        let pairs: Vec<String> = word
            .params
            .iter()
            .enumerate()
            .map(|(index, param)| {
                let unit = word.param_units.get(index).map(String::as_str).unwrap_or("");
                if unit.is_empty() {
                    format!("`{param}`")
                } else {
                    format!("`{param}: {unit}`")
                }
            })
            .collect();
        if !pairs.is_empty() {
            meta.push(format!("**Takes:** {}", pairs.join(", ")));
        }
    }
    if word.vector {
        meta.push("**Vector:** yes".to_owned());
    }
    if !meta.is_empty() {
        blocks.push(meta.join("  \n"));
    }
    let source = if word.kit { "a word of the game" } else { "the language or its library" };
    if !word.subject.is_empty() && !word.name.is_empty() {
        blocks.push(format!(
            "*`{}.{}` · {source} · `uw words --core`*",
            word.subject, word.name
        ));
    } else {
        blocks.push(format!("*{source} · `uw words --core`*"));
    }
    blocks.join("\n\n")
}

pub(super) fn record_field_markdown(schema: &RecordSchemaInfo, field: &RecordField) -> String {
    let mut blocks: Vec<String> = Vec::new();
    blocks.push(code_block(&format!("{}.{}: {}", schema.kind, field.name, field.ty)));
    blocks.push(format!("**Record:** `{}` · `{}`", schema.kind, schema.table));
    let mut meta: Vec<String> = Vec::new();
    if !field.source.is_empty() {
        meta.push(format!("**From:** `{}`", field.source));
    }
    if let Some(parent) = &field.parent {
        let mut packed = format!("part of `{parent}`");
        if let (Some(shift), Some(width)) = (field.shift, field.width) {
            packed.push_str(&format!(" (bit {shift}..{})", shift + width));
        }
        meta.push(format!("**Packed:** {packed}"));
    }
    if !field.enum_prefixes.is_empty() {
        let prefixes = field
            .enum_prefixes
            .iter()
            .map(|p| format!("`{p}*`"))
            .collect::<Vec<_>>()
            .join(", ");
        meta.push(format!("**Constants:** {prefixes}"));
    }
    if let Some(zero) = &field.zero {
        meta.push(format!("**Nothing is:** `{zero}`"));
    }
    if field.optional {
        meta.push("**May be left out:** yes (it stands at the end)".to_owned());
    }
    if !meta.is_empty() {
        blocks.push(meta.join("  \n"));
    }
    blocks.push("*A field of a record*".to_owned());
    blocks.join("\n\n")
}

/// The contiguous `//` comment block directly above `decl_line0` (0-based) of `text`.
pub(super) fn leading_doc_comment(lines: &[&str], decl_line0: usize) -> Option<String> {
    if decl_line0 == 0 {
        return None;
    }
    let mut collected: Vec<String> = Vec::new();
    let mut idx = decl_line0;
    while idx > 0 {
        idx -= 1;
        let trimmed = lines.get(idx).map(|s| s.trim()).unwrap_or("");
        let Some(rest) = trimmed.strip_prefix("///").or_else(|| trimmed.strip_prefix("//")) else {
            break;
        };
        let clean = rest.trim();
        if !clean.is_empty()
            && !clean.starts_with("===")
            && !clean.starts_with("---")
            && !clean.starts_with("uw ")
        {
            collected.push(clean.to_owned());
        }
        if collected.len() >= 8 {
            break;
        }
    }
    collected.reverse();
    if collected.is_empty() {
        None
    } else {
        Some(collected.join("\n"))
    }
}

fn symbol_kind_label(kind: u32) -> &'static str {
    match kind {
        12 => "function",
        14 => "constant",
        13 => "variable the save keeps",
        5 => "class",
        24 => "event",
        23 => "record or menu",
        6 => "method, option or override",
        8 => "field",
        _ => "name",
    }
}

/// Workspace-symbol hover card: declaration line, leading doc comment, type and source location.
pub(super) fn symbol_markdown(
    sym: &super::DocSym,
    content: &str,
    target: &std::path::Path,
    folder: &std::path::Path,
) -> String {
    let lines: Vec<&str> = content.lines().collect();
    let line = sym.sel_start_line.min(lines.len().saturating_sub(1));
    let source = lines.get(line).map(|l| l.trim()).unwrap_or("");
    let mut blocks: Vec<String> = Vec::new();
    let fence_body = if source.is_empty() { sym.detail.as_str() } else { source };
    blocks.push(code_block(fence_body));
    if let Some(doc) = leading_doc_comment(&lines, sym.start_line.min(line)) {
        blocks.push(doc);
    }
    let mut meta: Vec<String> = Vec::new();
    meta.push(format!("**Kind:** {}", symbol_kind_label(sym.kind)));
    if !sym.detail.is_empty() && sym.detail.as_str() != source {
        meta.push(format!("**More:** `{}`", sym.detail.replace('`', "'")));
    }
    let shown = target
        .strip_prefix(folder)
        .unwrap_or(target)
        .display()
        .to_string()
        .replace('\\', "/");
    meta.push(format!("**Defined in:** `{shown}:{}`", sym.sel_start_line + 1));
    blocks.push(meta.join("  \n"));
    blocks.join("\n\n")
}

fn ident_at(text: &str, start: usize) -> Option<(String, usize)> {
    let chars: Vec<(usize, char)> = text.char_indices().skip(start).collect();
    let mut name = String::new();
    for (_, c) in chars {
        if c.is_alphanumeric() || c == '_' {
            name.push(c);
        } else {
            break;
        }
    }
    if name.is_empty() {
        None
    } else {
        let end = start + name.len();
        Some((name, end))
    }
}

fn params_inside(line: &str, open: usize) -> Vec<String> {
    let chars: Vec<char> = line.chars().collect();
    // `open` is a char index in `line`.
    let mut depth = 0i32;
    let mut close = None;
    for (i, c) in chars.iter().enumerate().skip(open) {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    close = Some(i);
                    break;
                }
            }
            _ => {}
        }
    }
    let Some(close) = close else { return Vec::new() };
    let inner: String = chars[open + 1..close].iter().collect();
    super::intel::split_params(&inner)
}

fn param_name(param: &str) -> &str {
    param
        .trim()
        .split(|c: char| c == ':' || c == '=' || c.is_whitespace())
        .next()
        .unwrap_or("")
}

/// Hover for a local variable, loop variable, function parameter or event handler parameter,
/// scanning upward in the current buffer (works on in-progress edits too). Mirrors Studio's
/// `findLocalBinding`: stops at the enclosing `fn`/`on` header when the name is not its parameter.
pub(super) fn local_binding_hover(text: &str, line: usize, word: &str) -> Option<String> {
    if word.is_empty() || word.contains('.') {
        return None;
    }
    let lines: Vec<&str> = text.lines().collect();
    if line >= lines.len() {
        return None;
    }
    let lowest = line.saturating_sub(140);
    for ln in (lowest..=line).rev() {
        let raw = lines[ln];
        let code = raw.split("//").next().unwrap_or(raw);
        let trimmed = code.trim();
        if trimmed.is_empty() {
            continue;
        }
        // `let name ...` / `let (a, b) = ...`
        if let Some(rest) = trimmed.strip_prefix("let ") {
            let after = rest.trim_start();
            if let Some(tuple) = after.strip_prefix('(') {
                if let Some(end) = tuple.find(')') {
                    for name in tuple[..end]
                        .split(',')
                        .map(|s| s.trim().split(':').next().unwrap_or("").trim())
                    {
                        if name == word {
                            return Some(local_card(trimmed, "Variable, only here (`let`)", ln + 1));
                        }
                    }
                }
            } else if let Some((name, _)) = ident_at(after, 0)
                && name == word
            {
                return Some(local_card(trimmed, "Variable, only here (`let`)", ln + 1));
            }
        }
        // `for name in ...`
        if let Some(rest) = trimmed.strip_prefix("for ") {
            let after = rest.trim_start();
            if let Some((name, _)) = ident_at(after, 0)
                && name == word
            {
                let decl = match trimmed.find('{') {
                    Some(at) => trimmed[..at].trim(),
                    None => trimmed,
                };
                return Some(local_card(decl, "Variable of the loop (`for`)", ln + 1));
            }
        }
        // Function / event / listener headers.
        let header = if let Some(rest) = trimmed.strip_prefix("inline fn ") {
            Some(("fn", rest))
        } else if let Some(rest) = trimmed.strip_prefix("fn ") {
            Some(("fn", rest))
        } else if let Some(rest) = trimmed.strip_prefix("event ") {
            Some(("event", rest))
        } else if trimmed == "on" || trimmed.starts_with("on ") {
            Some(("on", trimmed.trim_start_matches("on").trim_start()))
        } else {
            None
        };
        if let Some((kind, rest)) = header {
            let open = rest.find('(');
            let params = open.map(|at| params_inside(rest, at)).unwrap_or_default();
            for param in &params {
                if param_name(param) == word {
                    let (decl, label) = match kind {
                        "fn" => (format!("(parameter) {param}"), "Given to this function"),
                        "event" => (format!("(value of the event) {param}"), "Value of the event (`event`)"),
                        _ => (format!("(value of the event) {param}"), "Value of the event (`on`)"),
                    };
                    return Some(local_card(&decl, label, ln + 1));
                }
            }
            // Once the scan reaches the enclosing header without a parameter hit, the name
            // cannot be a local of an outer function.
            if ln < line && kind != "event" {
                return None;
            }
        }
    }
    None
}

fn local_card(decl: &str, kind: &str, line_number: usize) -> String {
    format!(
        "{}\n\n**{}**  ·  line `{}`",
        code_block(decl),
        kind,
        line_number
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explain_text_becomes_blocks_without_the_turkish_notes() {
        let raw = "menus #0  ·  \"Camp\"\n  tr:       \"Kamp\"\n  what:     menu (menus #0)\n  defined:  module_game_menus.py:20\n  used by:  2 places (3 mentions)\n    menu_start  jump_to_menu  \"Hi\"\n  kit note (jump_to_menu): Opens the menu.\n  kit:      (operation) Menüyü açar.\n  trap:     tuzak-1 #2: set_relation is a trap\n";
        let md = format_explain_markdown(raw);
        assert!(md.contains("```uw\nmenus #0  ·  \"Camp\""), "{md}");
        assert!(!md.contains("**Use:**"));
        assert!(md.contains("**Defined in Native:** `module_game_menus.py:20`"), "{md}");
        assert!(md.contains("**Used in:** 2 places (3 mentions) (`menu_start`)"), "{md}");
        assert!(!md.contains("tuzak") && !md.contains("Kamp") && !md.contains("Menüyü"), "{md}");
        assert!(md.contains("Opens the menu."), "{md}");
    }

    #[test]
    fn explain_match_list_stays_plain() {
        let raw = "'town_' is not an exact name. Things that match (2):\n  p_town_1  party\n";
        assert_eq!(format_explain_markdown(raw), raw.trim());
    }

    #[test]
    fn local_bindings_hover_let_for_fn_and_on_parameters() {
        let text = "fn greet(name: text, times: number) -> text {\n  let total = 1\n  for item in 0..3 {\n    let msg = name\n    return msg\n  }\n}\non quest_done(q: number) {\n  let x = q\n}\n";
        let md = local_binding_hover(text, 3, "msg").expect("let binding");
        assert!(md.contains("let msg = name"), "{md}");
        assert!(md.contains("Variable, only here (`let`)"), "{md}");
        let md = local_binding_hover(text, 2, "item").expect("for binding");
        assert!(md.contains("for item in 0..3"), "{md}");
        let md = local_binding_hover(text, 4, "name").expect("fn parameter");
        assert!(md.contains("(parameter) name: text"), "{md}");
        let md = local_binding_hover(text, 8, "q").expect("on parameter");
        assert!(md.contains("(value of the event) q: number"), "{md}");
    }

    #[test]
    fn leading_doc_comment_collects_contiguous_slashes() {
        let lines = ["// first line", "/// second line", "fn f() {}", ""];
        assert_eq!(leading_doc_comment(&lines, 2).as_deref(), Some("first line\nsecond line"));
    }
}
