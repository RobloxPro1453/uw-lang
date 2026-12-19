//! Markdown hover cards and small source-inspection helpers for the LSP.
//!
//! The prose in these cards is either the compiler/kit's own text (`uw explain`, the std sources'
//! own comments, `kit-meta/anlam` notes and traps, record schema types/sources) or short fixed UI
//! labels; no word list or explanation is copied into the server.

use super::catalog::{CoreWord, KeywordInfo, RecordField, RecordSchemaInfo, StdFn, StdModule};

pub(super) fn code_block(body: &str) -> String {
    format!("```uw\n{body}\n```")
}

/// Mirrors the Studio hover's `translateUses` labels.
fn translate_uses(raw: &str) -> String {
    raw.split(',')
        .map(|part| match part.trim().to_ascii_lowercase().as_str() {
            "value" => "Okuma".to_owned(),
            "set" => "Yazma".to_owned(),
            "action" => "Eylem".to_owned(),
            "condition" => "Koşul".to_owned(),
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
/// block, the kit's own description lines, metadata rows, and a prominent trap callout for every
/// tooltip. Unknown/non-exact answers (match lists) stay plain text.
pub(super) fn format_explain_markdown(raw: &str) -> String {
    let trimmed = raw.trim();
    let lines: Vec<&str> = trimmed.lines().collect();
    if lines.is_empty() {
        return String::new();
    }
    let header = lines[0].trim();
    if header.contains("is not an exact name") {
        return trimmed.to_owned();
    }
    let mut what = String::new();
    let mut tr_name = String::new();
    let mut uses = String::new();
    let mut unit = String::new();
    let mut native_ops = String::new();
    let mut defined = String::new();
    let mut used_by = String::new();
    let mut descriptions: Vec<String> = Vec::new();
    let mut traps: Vec<String> = Vec::new();
    let mut trap_fixes: Vec<String> = Vec::new();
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
                "tr" => {
                    tr_name = value;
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
                "trap" => {
                    traps.push(value);
                    structured = true;
                }
                "trap fix" => {
                    trap_fixes.push(value);
                    structured = true;
                }
                "kit note" | "kit" | "kit long" | "note" => {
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
    let comment = if !tr_name.is_empty() {
        tr_name.as_str()
    } else {
        kind_tag
    };
    let mut blocks: Vec<String> = Vec::new();
    let mut sig = header.to_owned();
    if !comment.is_empty() {
        sig.push_str("  // ");
        sig.push_str(comment);
    }
    blocks.push(code_block(&sig));

    if !descriptions.is_empty() {
        blocks.push(descriptions.iter().take(3).cloned().collect::<Vec<_>>().join("\n\n"));
    }

    let mut meta: Vec<String> = Vec::new();
    if !uses.is_empty() {
        meta.push(format!("**Erişim:** {}", translate_uses(&uses)));
    }
    if !unit.is_empty() {
        meta.push(format!("**Tür / Birim:** `{unit}`"));
    }
    if !native_ops.is_empty() {
        let ops = native_ops
            .split(',')
            .map(|s| format!("`{}`", s.trim()))
            .collect::<Vec<_>>()
            .join(", ");
        meta.push(format!("**Warband Motoru:** {ops}"));
    }
    if !defined.is_empty() {
        meta.push(format!("**Native Tanım:** `{defined}`"));
    }
    if !used_by.is_empty() {
        let refs = if top_refs.is_empty() {
            String::new()
        } else {
            format!(" ({})", top_refs.join(", "))
        };
        meta.push(format!("**Kullanım:** {used_by}{refs}"));
    }
    if !meta.is_empty() {
        blocks.push(meta.join("  \n"));
    }

    if !traps.is_empty() {
        let mut callouts: Vec<String> = Vec::new();
        for (index, trap) in traps.iter().enumerate() {
            let mut line = format!("> **⚠ Motor Tuzağı:** {trap}");
            if let Some(fix) = trap_fixes.get(index)
                && !fix.is_empty()
            {
                line.push_str(&format!("\n> **Çözüm:** {fix}"));
            }
            callouts.push(line);
        }
        blocks.push(callouts.join("\n\n"));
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
        blocks.push(format!("**Parametreler**\n{params}"));
    }
    if !function.ret.is_empty() {
        blocks.push(format!("**Dönüş:** `{}`", function.ret));
    }
    blocks.push(format!("*Standart Kütüphane · `std.{module}`*"));
    blocks.join("\n\n")
}

pub(super) fn std_module_markdown(module: &StdModule) -> String {
    let mut blocks: Vec<String> = Vec::new();
    blocks.push(code_block(&format!("import std.{}", module.name)));
    if !module.summary.is_empty() {
        blocks.push(module.summary.clone());
    }
    blocks.push(format!(
        "**Standart Kütüphane Modülü** — `std.{}`",
        module.name
    ));
    blocks.push(format!("**İçerik:** {}", module.items.join(", ")));
    blocks.push(format!(
        "*Kullanım: `import std.{}` ardından `{}.<fonksiyon>(...)`*",
        module.name, module.name
    ));
    blocks.join("\n\n")
}

pub(super) fn keyword_markdown(keyword: &KeywordInfo) -> String {
    let is_type = keyword.is_type();
    let status_label = match keyword.status.as_str() {
        "legacy_short" => "kısa yazım",
        "context" => "bağlam kelimesi",
        _ => "çekirdek",
    };
    let header = if is_type {
        format!("type {}  // rol: {} · {}", keyword.name, keyword.role, status_label)
    } else {
        format!("{}  // rol: {} · {}", keyword.name, keyword.role, status_label)
    };
    let footer = if is_type {
        "*Yerleşik Tür · UW v1*"
    } else {
        "*Dil Anahtar Kelimesi · UW v1*"
    };
    [
        code_block(&header),
        format!("**Rol:** `{}`", keyword.role),
        format!("**Durum:** `{}`", status_label),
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
        meta.push(format!("**Erişim:** {}", translate_uses(&word.uses.join(", "))));
    }
    if let Some(unit) = &word.unit {
        let mut shown = unit.clone();
        if let Some(set_unit) = &word.set_unit
            && set_unit != unit
        {
            shown.push_str(" / ");
            shown.push_str(set_unit);
        }
        meta.push(format!("**Tür / Birim:** `{shown}`"));
    } else if let Some(set_unit) = &word.set_unit {
        meta.push(format!("**Tür / Birim:** `{set_unit}`"));
    }
    if !word.natives.is_empty() {
        let ops = word
            .natives
            .iter()
            .map(|n| format!("`{n}`"))
            .collect::<Vec<_>>()
            .join(", ");
        meta.push(format!("**Warband Motoru:** {ops}"));
    } else if !word.native.is_empty() {
        meta.push(format!("**Warband Motoru:** `{}`", word.native));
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
        meta.push(format!("**Çıktılar:** {outputs}"));
    }
    if !word.channels.is_empty() {
        meta.push(format!("**Kanallar:** {}", word.channels.join(", ")));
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
            meta.push(format!("**Parametreler:** {}", pairs.join(", ")));
        }
    }
    if word.vector {
        meta.push("**Vektör:** evet".to_owned());
    }
    if !meta.is_empty() {
        blocks.push(meta.join("  \n"));
    }
    let source = if word.kit { "kit sözlüğü" } else { "dil / standart kütüphane" };
    if !word.subject.is_empty() && !word.name.is_empty() {
        blocks.push(format!(
            "*`{}.{}` · {source} · `uw words --core`*",
            word.subject, word.name
        ));
    } else {
        blocks.push(format!("*{source} · `uw words --core`*"));
    }
    if !word.traps.is_empty() {
        let callouts = word
            .traps
            .iter()
            .map(|t| format!("> **⚠ Motor Tuzağı:** {t}"))
            .collect::<Vec<_>>()
            .join("\n\n");
        blocks.push(callouts);
    }
    blocks.join("\n\n")
}

pub(super) fn record_field_markdown(schema: &RecordSchemaInfo, field: &RecordField) -> String {
    let mut blocks: Vec<String> = Vec::new();
    blocks.push(code_block(&format!("{}.{}: {}", schema.kind, field.name, field.ty)));
    blocks.push(format!("**Kayıt:** `{}` · `{}`", schema.kind, schema.table));
    let mut meta: Vec<String> = Vec::new();
    if !field.source.is_empty() {
        meta.push(format!("**Kaynak:** `{}`", field.source));
    }
    if let Some(parent) = &field.parent {
        let mut packed = format!("`{parent}` alanının dilimi");
        if let (Some(shift), Some(width)) = (field.shift, field.width) {
            packed.push_str(&format!(" (bit {shift}..{})", shift + width));
        }
        meta.push(format!("**Paket:** {packed}"));
    }
    if !field.enum_prefixes.is_empty() {
        let prefixes = field
            .enum_prefixes
            .iter()
            .map(|p| format!("`{p}*`"))
            .collect::<Vec<_>>()
            .join(", ");
        meta.push(format!("**Sabit grupları:** {prefixes}"));
    }
    if let Some(zero) = &field.zero {
        meta.push(format!("**Sıfır değeri:** `{zero}`"));
    }
    if field.optional {
        meta.push("**İsteğe bağlı:** evet (son alanlar yazılmayabilir)".to_owned());
    }
    if !meta.is_empty() {
        blocks.push(meta.join("  \n"));
    }
    blocks.push("*Kayıt Şeması · `kit-meta/records`*".to_owned());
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
        12 => "Fonksiyon",
        14 => "Sabit",
        13 => "Kalıcı Değişken",
        5 => "Veri Sınıfı",
        24 => "Olay / Dinleyici",
        23 => "Kayıt / Menü",
        6 => "Method / Seçenek / Override",
        8 => "Alan",
        _ => "Sembol",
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
    meta.push(format!("**Tür:** {}", symbol_kind_label(sym.kind)));
    if !sym.detail.is_empty() && sym.detail.as_str() != source {
        meta.push(format!("**Ayrıntı:** `{}`", sym.detail.replace('`', "'")));
    }
    let shown = target
        .strip_prefix(folder)
        .unwrap_or(target)
        .display()
        .to_string()
        .replace('\\', "/");
    meta.push(format!("**Tanım:** `{shown}:{}`", sym.sel_start_line + 1));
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
                            return Some(local_card(trimmed, "Yerel değişken (`let`)", ln + 1));
                        }
                    }
                }
            } else if let Some((name, _)) = ident_at(after, 0)
                && name == word
            {
                return Some(local_card(trimmed, "Yerel değişken (`let`)", ln + 1));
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
                return Some(local_card(decl, "Döngü değişkeni (`for`)", ln + 1));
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
                        "fn" => (format!("(parametre) {param}"), "Fonksiyon parametresi"),
                        "event" => (format!("(olay değeri) {param}"), "Olay parametresi (`event`)"),
                        _ => (format!("(olay değeri) {param}"), "Olay parametresi (`on`)"),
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
        "{}\n\n**{}**  ·  Satır `{}`",
        code_block(decl),
        kind,
        line_number
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explain_text_becomes_blocks_with_trap_callout() {
        let raw = "menus #0  ·  \"Camp\"\n  tr:       \"Kamp\"\n  what:     menu (menus #0)\n  defined:  module_game_menus.py:20\n  used by:  2 places (3 mentions)\n    menu_start  jump_to_menu  \"Hi\"\n  kit:      (operation) Opens the menu.\n  trap:     tuzak-1 #2: set_relation is a trap\n";
        let md = format_explain_markdown(raw);
        assert!(md.contains("```uw\nmenus #0  ·  \"Camp\""), "{md}");
        assert!(!md.contains("**Erişim:**"));
        assert!(md.contains("**Native Tanım:** `module_game_menus.py:20`"), "{md}");
        assert!(md.contains("**Kullanım:** 2 places (3 mentions) (`menu_start`)"), "{md}");
        assert!(md.contains("> **⚠ Motor Tuzağı:** tuzak-1 #2: set_relation is a trap"), "{md}");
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
        assert!(md.contains("Yerel değişken (`let`)"), "{md}");
        let md = local_binding_hover(text, 2, "item").expect("for binding");
        assert!(md.contains("for item in 0..3"), "{md}");
        let md = local_binding_hover(text, 4, "name").expect("fn parameter");
        assert!(md.contains("(parametre) name: text"), "{md}");
        let md = local_binding_hover(text, 8, "q").expect("on parameter");
        assert!(md.contains("(olay değeri) q: number"), "{md}");
    }

    #[test]
    fn leading_doc_comment_collects_contiguous_slashes() {
        let lines = ["// first line", "/// second line", "fn f() {}", ""];
        assert_eq!(leading_doc_comment(&lines, 2).as_deref(), Some("first line\nsecond line"));
    }
}
