//! Semantic tokens for `.uw` buffers: keywords/types, functions, variables/parameters, project
//! records/classes, and the compiler's engine vocabulary (`uw words --core`, the std sources and
//! atlas kit identifiers). Every classification comes from the parser/lexer and those catalogs;
//! there is no copied word list.

use std::collections::{BTreeMap, BTreeSet};

use super::catalog::{self, CoreWord};
use super::{DocSym, ImportBinding};

pub(super) const TOKEN_TYPES: &[&str] = &[
    "keyword",
    "type",
    "function",
    "variable",
    "parameter",
    "property",
    "struct",
    "class",
    "enumMember",
    "event",
    "namespace",
    "method",
];
pub(super) const TOKEN_MODIFIERS: &[&str] = &["declaration", "readonly", "defaultLibrary"];

const KEYWORD: u32 = 0;
const TYPE: u32 = 1;
const FUNCTION: u32 = 2;
const VARIABLE: u32 = 3;
const PARAMETER: u32 = 4;
const PROPERTY: u32 = 5;
const STRUCT: u32 = 6;
const CLASS: u32 = 7;
const ENUM_MEMBER: u32 = 8;
const EVENT: u32 = 9;
const NAMESPACE: u32 = 10;
const METHOD: u32 = 11;

const DECLARATION: u32 = 1 << 0;
const READONLY: u32 = 1 << 1;
const DEFAULT_LIBRARY: u32 = 1 << 2;

fn core_semantic(word: &CoreWord) -> (u32, u32) {
    if word.positions.iter().any(|p| p == "event") {
        (EVENT, DEFAULT_LIBRARY)
    } else if word.positions.iter().any(|p| p == "call")
        || (!word.params.is_empty() && !word.on_object)
    {
        (FUNCTION, DEFAULT_LIBRARY)
    } else {
        (PROPERTY, DEFAULT_LIBRARY)
    }
}

fn symbol_semantic(kind: u32) -> (u32, u32) {
    match kind {
        12 => (FUNCTION, 0),
        14 => (VARIABLE, READONLY),
        13 => (VARIABLE, 0),
        8 => (PROPERTY, 0),
        5 => (CLASS, 0),
        6 => (METHOD, 0),
        23 => (STRUCT, 0),
        24 => (EVENT, 0),
        _ => (VARIABLE, 0),
    }
}

#[derive(Default)]
struct Bindings {
    locals: BTreeSet<String>,
    params: BTreeSet<String>,
    /// (line0, start char col) -> token type + modifier bits
    decls: BTreeMap<(usize, usize), (u32, u32)>,
}

fn is_ident_start(c: char) -> bool {
    c.is_alphabetic() || c == '_'
}

fn is_ident_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn skip_ws(chars: &[char], mut i: usize) -> usize {
    while i < chars.len() && chars[i].is_whitespace() {
        i += 1;
    }
    i
}

fn take_ident(chars: &[char], i: usize) -> (String, usize) {
    let mut j = i;
    while j < chars.len() && is_ident_char(chars[j]) {
        j += 1;
    }
    (chars[i..j].iter().collect(), j)
}

fn keyword_at(chars: &[char], i: usize, word: &str) -> bool {
    let end = i + word.chars().count();
    if end > chars.len() {
        return false;
    }
    let text: String = chars[i..end].iter().collect();
    text == word && (end == chars.len() || !is_ident_char(chars[end]))
}

fn record_decl(bindings: &mut Bindings, line0: usize, col: usize, kind: u32) {
    bindings.decls.insert((line0, col), (kind, DECLARATION));
}

fn scan_params(bindings: &mut Bindings, line0: usize, chars: &[char]) {
    let mut open = None;
    let mut depth = 0i32;
    let mut close = None;
    for (i, &c) in chars.iter().enumerate() {
        match c {
            '(' => {
                if open.is_none() {
                    open = Some(i);
                }
                depth += 1;
            }
            ')' if open.is_some() => {
                depth -= 1;
                if depth == 0 {
                    close = Some(i);
                    break;
                }
            }
            _ => {}
        }
    }
    let (Some(open), Some(close)) = (open, close) else { return };
    let mut i = open + 1;
    let mut param_start = true;
    while i < close {
        let c = chars[i];
        if c == ',' {
            param_start = true;
            i += 1;
            continue;
        }
        if param_start && is_ident_start(c) {
            let (name, end) = take_ident(chars, i);
            if !name.is_empty() {
                bindings.params.insert(name);
                record_decl(bindings, line0, i, PARAMETER);
            }
            param_start = false;
            i = end;
            continue;
        }
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        // Inside a parameter's type (`fn(number, number) -> number`) do not treat inner
        // identifiers as parameters.
        if c == '(' || c == '<' || c == '[' {
            let mut inner = 0i32;
            while i < close {
                match chars[i] {
                    '(' | '<' | '[' => inner += 1,
                    ')' | '>' | ']' => inner -= 1,
                    _ => {}
                }
                i += 1;
                if inner == 0 {
                    break;
                }
            }
            continue;
        }
        i += 1;
    }
}

fn scan_bindings(text: &str) -> Bindings {
    let mut bindings = Bindings::default();
    for (line0, raw) in text.lines().enumerate() {
        let code = raw.split("//").next().unwrap_or(raw);
        let chars: Vec<char> = code.chars().collect();
        let i = skip_ws(&chars, 0);
        if i >= chars.len() {
            continue;
        }
        if keyword_at(&chars, i, "let") {
            let j = skip_ws(&chars, i + 3);
            if j < chars.len() && chars[j] == '(' {
                let mut k = j + 1;
                let mut expect = true;
                while k < chars.len() && chars[k] != ')' {
                    let c = chars[k];
                    if c == ',' {
                        expect = true;
                        k += 1;
                        continue;
                    }
                    if expect && is_ident_start(c) {
                        let (name, end) = take_ident(&chars, k);
                        bindings.locals.insert(name);
                        record_decl(&mut bindings, line0, k, VARIABLE);
                        expect = false;
                        k = end;
                        continue;
                    }
                    k += 1;
                }
            } else if j < chars.len() && is_ident_start(chars[j]) {
                let (name, _end) = take_ident(&chars, j);
                bindings.locals.insert(name);
                record_decl(&mut bindings, line0, j, VARIABLE);
            }
            continue;
        }
        if keyword_at(&chars, i, "for") {
            let j = skip_ws(&chars, i + 3);
            if j < chars.len() && is_ident_start(chars[j]) {
                let (name, _end) = take_ident(&chars, j);
                bindings.locals.insert(name);
                record_decl(&mut bindings, line0, j, VARIABLE);
            }
            continue;
        }
        let trimmed: String = chars[i..].iter().collect();
        let is_header = trimmed.starts_with("fn ")
            || trimmed.starts_with("inline fn ")
            || trimmed.starts_with("override ")
            || trimmed.starts_with("event ")
            || trimmed == "on"
            || trimmed.starts_with("on ");
        if is_header && code.contains('(') {
            scan_params(&mut bindings, line0, &chars[i..]);
        }
    }
    bindings
}

struct ImportSpan {
    path_start: usize,
    path_end: usize,
    alias: Option<(usize, usize)>,
}

fn import_ranges(line: &str) -> Option<ImportSpan> {
    let info = super::import_line_info(line)?;
    let chars: Vec<char> = line.chars().collect();
    let mut j = info.end;
    while j < chars.len() && chars[j].is_whitespace() {
        j += 1;
    }
    let mut alias = None;
    if j + 2 <= chars.len() && chars[j..j + 2] == ['a', 's'] {
        let start = skip_ws(&chars, j + 2);
        if start < chars.len() && is_ident_start(chars[start]) {
            let (_, end) = take_ident(&chars, start);
            alias = Some((start, end));
        }
    }
    Some(ImportSpan { path_start: info.start, path_end: info.end, alias })
}

pub(super) fn compute(
    text: &str,
    current_symbols: &[DocSym],
    imports: &BTreeMap<String, ImportBinding>,
    imported_symbols: &BTreeMap<String, Vec<DocSym>>,
) -> Vec<u32> {
    let (tokens, _, _) = uw_core::lex::lex("doc", text);
    let positions: Vec<(usize, usize, usize)> = tokens
        .iter()
        .map(|token| {
            let start = token.span.start.min(text.len());
            let end = token.span.end.min(text.len()).max(start + 1).min(text.len());
            let (line, col) = uw_core::error::line_col(text, start);
            let length = text.get(start..end).map_or(0, |s| s.chars().take_while(|c| *c != '\n').count());
            (line.saturating_sub(1), col.saturating_sub(1), length)
        })
        .collect();

    let mut bindings = scan_bindings(text);
    let mut symbol_by_name: BTreeMap<String, u32> = BTreeMap::new();
    let mut symbol_by_key: BTreeMap<String, u32> = BTreeMap::new();
    fn add_symbol(
        sym: &DocSym,
        bindings: &mut Bindings,
        by_name: &mut BTreeMap<String, u32>,
        by_key: &mut BTreeMap<String, u32>,
    ) {
        if !sym.name.is_empty() && !sym.name.chars().any(char::is_whitespace) {
            by_name.entry(sym.name.clone()).or_insert(sym.kind);
            by_key.entry(sym.name.clone()).or_insert(sym.kind);
        }
        for key in &sym.keys {
            if !key.is_empty() && !key.chars().any(char::is_whitespace) {
                by_name.entry(key.clone()).or_insert(sym.kind);
                by_key.entry(key.clone()).or_insert(sym.kind);
            }
        }
        let ident = super::symbol_ident(sym);
        if !ident.is_empty() && !ident.chars().any(char::is_whitespace) {
            by_name.entry(ident.to_owned()).or_insert(sym.kind);
        }
        let (token_type, mods) = symbol_semantic(sym.kind);
        bindings
            .decls
            .entry((sym.sel_start_line, sym.sel_start_col))
            .or_insert((token_type, mods | DECLARATION));
        for child in &sym.children {
            add_symbol(child, bindings, by_name, by_key);
        }
    }
    for sym in current_symbols {
        add_symbol(sym, &mut bindings, &mut symbol_by_name, &mut symbol_by_key);
    }

    let import_lines: BTreeMap<usize, ImportSpan> = text
        .lines()
        .enumerate()
        .filter_map(|(line0, line)| import_ranges(line).map(|ranges| (line0, ranges)))
        .collect();

    let mut assigned: BTreeMap<usize, (u32, u32)> = BTreeMap::new();
    let mut set = |index: usize, token_type: u32, mods: u32| {
        assigned.entry(index).or_insert((token_type, mods));
    };

    let mut i = 0usize;
    while i < tokens.len() {
        let uw_core::lex::Tok::Word(first_word) = &tokens[i].tok else {
            i += 1;
            continue;
        };
        // Collect a dotted chain `a.b.c` (no line breaks between parts).
        let mut chain_indices = vec![i];
        let mut chain_words = vec![first_word.clone()];
        let mut cursor = i;
        loop {
            let dot = cursor + 1;
            let word = cursor + 2;
            let is_dot = tokens.get(dot).is_some_and(|t| matches!(t.tok, uw_core::lex::Tok::Dot));
            let next_word = tokens.get(word).and_then(|t| match &t.tok {
                uw_core::lex::Tok::Word(w) => Some(w.clone()),
                _ => None,
            });
            if is_dot
                && let Some(next) = next_word
            {
                chain_indices.push(word);
                chain_words.push(next);
                cursor = word;
                continue;
            }
            break;
        }
        let chain_end = cursor;

        // Import lines: the module path and alias bind names, they are not uses.
        let (first_line, first_col, _) = positions[i];
        let on_import_path = import_lines.get(&first_line).is_some_and(|span| {
            (span.path_start..span.path_end).contains(&first_col)
                || span.alias.is_some_and(|(a, b)| (a..b).contains(&first_col))
        });
        if on_import_path {
            let is_alias = import_lines
                .get(&first_line)
                .and_then(|span| span.alias)
                .is_some_and(|(a, b)| (a..b).contains(&first_col));
            let mods = if is_alias { DECLARATION } else { 0 };
            set(i, NAMESPACE, mods);
            i = chain_end + 1;
            continue;
        }

        if chain_words.len() == 1 {
            let word = &chain_words[0];
            let next_is_paren = tokens
                .get(i + 1)
                .is_some_and(|t| matches!(t.tok, uw_core::lex::Tok::LParen));
            let (line0, start_col, _) = positions[i];
            let classified = if let Some((token_type, mods)) = bindings.decls.get(&(line0, start_col)) {
                Some((*token_type, *mods))
            } else if let Some(keyword) = catalog::keyword(word) {
                if keyword.is_type() {
                    Some((TYPE, 0))
                } else {
                    Some((KEYWORD, 0))
                }
            } else if bindings.params.contains(word) {
                Some((PARAMETER, 0))
            } else if bindings.locals.contains(word) {
                Some((VARIABLE, 0))
            } else if let Some(kind) = symbol_by_name.get(word) {
                Some(symbol_semantic(*kind))
            } else if imports.contains_key(word) {
                Some((NAMESPACE, 0))
            } else if let Some(core) = catalog::core_word(word) {
                Some(core_semantic(core))
            } else if catalog::kit_identifiers().contains(word) {
                Some((ENUM_MEMBER, DEFAULT_LIBRARY))
            } else if next_is_paren {
                Some((FUNCTION, 0))
            } else if word.chars().next().is_some_and(char::is_uppercase) {
                Some((TYPE, 0))
            } else {
                None
            };
            if let Some((token_type, mods)) = classified {
                set(i, token_type, mods);
            }
            i += 1;
            continue;
        }

        let full = chain_words.join(".");
        let first = chain_words[0].as_str();
        let last_index = *chain_indices.last().unwrap_or(&i);
        let previous = i.checked_sub(1).and_then(|p| match &tokens[p].tok {
            uw_core::lex::Tok::Word(w) => Some(w.as_str()),
            _ => None,
        });
        if matches!(previous, Some("new" | "override" | "extend")) {
            set(chain_indices[0], STRUCT, 0);
            for (k, &idx) in chain_indices.iter().enumerate().skip(1) {
                let mods = if previous == Some("new") && idx == last_index {
                    DECLARATION
                } else {
                    0
                };
                let _ = k;
                set(idx, STRUCT, mods);
            }
            i = chain_end + 1;
            continue;
        }
        if let Some(binding) = imports.get(first) {
            if let Some(syms) = imported_symbols.get(first) {
                let rest = chain_words[1..].join(".");
                if let Some(sym) = syms.iter().find(|sym| {
                    sym.keys.iter().any(|k| k == &rest || k == &full)
                        || sym.name == rest
                        || sym.name == full
                }) {
                    set(chain_indices[0], NAMESPACE, 0);
                    for &idx in &chain_indices[1..chain_indices.len().saturating_sub(1)] {
                        set(idx, NAMESPACE, 0);
                    }
                    let (token_type, mods) = symbol_semantic(sym.kind);
                    set(last_index, token_type, mods);
                    i = chain_end + 1;
                    continue;
                }
                set(chain_indices[0], NAMESPACE, 0);
                i = chain_end + 1;
                continue;
            }
            let canonical = super::canonical_import_word(&binding.module_path, &chain_words[1..].join("."));
            if catalog::std_function(&canonical).is_some() {
                set(chain_indices[0], NAMESPACE, 0);
                for &idx in &chain_indices[1..chain_indices.len().saturating_sub(1)] {
                    set(idx, NAMESPACE, 0);
                }
                set(last_index, FUNCTION, DEFAULT_LIBRARY);
            } else {
                set(chain_indices[0], NAMESPACE, 0);
            }
            i = chain_end + 1;
            continue;
        }
        if let Some(core) = catalog::core_word(&full) {
            let (token_type, mods) = core_semantic(core);
            for (k, &idx) in chain_indices.iter().enumerate() {
                if k + 1 == chain_indices.len() {
                    set(idx, token_type, mods);
                } else {
                    set(idx, NAMESPACE, 0);
                }
            }
            i = chain_end + 1;
            continue;
        }
        if let Some((_, function)) = catalog::std_function(&full) {
            let _ = function;
            for &idx in &chain_indices[..chain_indices.len().saturating_sub(1)] {
                set(idx, NAMESPACE, 0);
            }
            set(last_index, FUNCTION, DEFAULT_LIBRARY);
            i = chain_end + 1;
            continue;
        }
        if catalog::std_module(&full).is_some() {
            for &idx in &chain_indices {
                set(idx, NAMESPACE, 0);
            }
            i = chain_end + 1;
            continue;
        }
        if let Some(kind) = symbol_by_key.get(&full).copied() {
            for &idx in &chain_indices[..chain_indices.len().saturating_sub(1)] {
                set(idx, NAMESPACE, 0);
            }
            let (token_type, mods) = symbol_semantic(kind);
            set(last_index, token_type, mods);
            i = chain_end + 1;
            continue;
        }
        // Unknown chain: the first segment can still be a local/parameter/symbol, the rest are
        // member accesses (property) so the editor colours them apart from plain identifiers.
        let (first_line0, first_start, _) = positions[i];
        let first_single = if let Some((t, m)) = bindings.decls.get(&(first_line0, first_start)) {
            Some((*t, *m))
        } else if bindings.params.contains(first) {
            Some((PARAMETER, 0))
        } else if bindings.locals.contains(first) {
            Some((VARIABLE, 0))
        } else {
            symbol_by_name.get(first).map(|kind| symbol_semantic(*kind))
        };
        if let Some((token_type, mods)) = first_single {
            set(chain_indices[0], token_type, mods);
            for &idx in &chain_indices[1..] {
                set(idx, PROPERTY, 0);
            }
        }
        i = chain_end + 1;
    }

    let mut data = Vec::new();
    let mut prev_line = 0usize;
    let mut prev_start = 0usize;
    for (index, &(token_type, mods)) in &assigned {
        let Some(&(line, start, length)) = positions.get(*index) else { continue };
        if length == 0 {
            continue;
        }
        let delta_line = line.saturating_sub(prev_line);
        let delta_start = if delta_line == 0 {
            start.saturating_sub(prev_start)
        } else {
            start
        };
        data.push(delta_line as u32);
        data.push(delta_start as u32);
        data.push(length as u32);
        data.push(token_type);
        data.push(mods);
        prev_line = line;
        prev_start = start;
    }
    data
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decode(data: &[u32]) -> Vec<(u32, u32, u32, &'static str, u32)> {
        let mut out = Vec::new();
        let mut line = 0u32;
        let mut start = 0u32;
        for chunk in data.chunks(5) {
            if chunk.len() < 5 {
                break;
            }
            line += chunk[0];
            start = if chunk[0] == 0 { start + chunk[1] } else { chunk[1] };
            out.push((line, start, chunk[2], TOKEN_TYPES[chunk[3] as usize], chunk[4]));
        }
        out
    }

    #[test]
    fn semantic_tokens_classify_keywords_functions_locals_records_and_engine_words() {
        let text = "import std.math as m\nfn greet(name: text, times: number) -> text {\n  let total = m.clamp(1, 2, 3)\n  menu.camp\n  agent.health = 5\n  return greet(name, total)\n}\nnew party.harbor like town_1 {\n  name = \"Harbor\"\n}\n";
        let symbols = super::super::extract_document_symbols(text);
        let imports = super::super::import_bindings(std::path::Path::new("."), text);
        let empty = BTreeMap::new();
        let data = compute(text, &symbols, &imports, &empty);
        let tokens = decode(&data);
        // `fn` keyword on line 1.
        assert!(tokens.iter().any(|t| t.0 == 1 && t.3 == "keyword"), "{tokens:?}");
        // `greet` declaration and call are functions; declaration carries the modifier bit.
        assert!(
            tokens.iter().any(|t| t.0 == 1 && t.3 == "function" && t.4 & DECLARATION != 0),
            "{tokens:?}"
        );
        assert!(
            tokens.iter().any(|t| t.0 == 5 && t.3 == "function" && t.4 & DECLARATION == 0),
            "call site greet: {tokens:?}"
        );
        // `total` local variable, `name` parameter.
        assert!(tokens.iter().any(|t| t.0 == 2 && t.3 == "variable"), "{tokens:?}");
        assert!(tokens.iter().any(|t| t.0 == 1 && t.3 == "parameter"), "{tokens:?}");
        // `math.clamp` through alias `m`: namespace + stdlib function.
        assert!(
            tokens.iter().any(|t| t.0 == 2 && t.3 == "function" && t.4 & DEFAULT_LIBRARY != 0),
            "std function through alias: {tokens:?}"
        );
        // `menu.camp` project record declaration/reference is a struct.
        assert!(tokens.iter().any(|t| t.3 == "struct"), "{tokens:?}");
        // `number`/`text` builtin types.
        assert!(tokens.iter().any(|t| t.0 == 1 && t.3 == "type"), "{tokens:?}");
    }
}
